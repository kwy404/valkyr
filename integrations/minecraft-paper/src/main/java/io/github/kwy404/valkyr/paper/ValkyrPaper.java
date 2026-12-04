package io.github.kwy404.valkyr.paper;

import com.destroystokyo.paper.event.player.PlayerJumpEvent;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import net.kyori.adventure.text.Component;
import org.bukkit.Bukkit;
import org.bukkit.Location;
import org.bukkit.entity.Entity;
import org.bukkit.entity.Player;
import org.bukkit.entity.Projectile;
import org.bukkit.event.EventHandler;
import org.bukkit.event.EventPriority;
import org.bukkit.event.Listener;
import org.bukkit.event.block.BlockBreakEvent;
import org.bukkit.event.entity.EntityDamageByEntityEvent;
import org.bukkit.event.player.PlayerJoinEvent;
import org.bukkit.event.player.PlayerMoveEvent;
import org.bukkit.event.player.PlayerQuitEvent;
import org.bukkit.event.player.PlayerRespawnEvent;
import org.bukkit.event.player.PlayerTeleportEvent;
import org.bukkit.plugin.java.JavaPlugin;

import java.net.URI;
import java.net.URLEncoder;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.concurrent.atomic.AtomicBoolean;

/**
 * Streams server side player state to a valkyr-server and applies the
 * enforcement actions it queues. Runs only on the operator's own Paper
 * server; it reads nothing on players' machines.
 *
 * Threads: Bukkit events run on the main thread and only enqueue small
 * JSON strings. Sending and polling run on Bukkit's async scheduler with
 * java.net.http.HttpClient. Kicks and chat notices are scheduled back on
 * the main thread.
 */
public final class ValkyrPaper extends JavaPlugin implements Listener {
    private final ConcurrentLinkedQueue<String> queue = new ConcurrentLinkedQueue<>();
    private final Map<UUID, Long> seq = new ConcurrentHashMap<>();
    private final Map<Long, UUID> online = new ConcurrentHashMap<>();
    private final Set<UUID> jumped = ConcurrentHashMap.newKeySet();
    private final AtomicBoolean sending = new AtomicBoolean();
    private final AtomicBoolean polling = new AtomicBoolean();
    private final long startNanos = System.nanoTime();
    private HttpClient http;
    private String serverUrl;
    private String apiKey;
    private String matchId;
    private long cursor;
    private int blockBreakAbility;
    private int meleeWeapon;
    private int projectileWeapon;
    private List<String> kickOn;
    private List<String> notifyOn;

    @Override
    public void onEnable() {
        saveDefaultConfig();
        serverUrl = trimSlash(getConfig().getString("server-url", "http://127.0.0.1:7420"));
        apiKey = getConfig().getString("api-key", "");
        matchId = getConfig().getString("match-id-prefix", "minecraft") + "-" + (System.currentTimeMillis() / 1000);
        blockBreakAbility = getConfig().getInt("block-break-ability-id", 0);
        meleeWeapon = getConfig().getInt("melee-weapon-id", 1);
        projectileWeapon = getConfig().getInt("projectile-weapon-id", 2);
        kickOn = getConfig().getStringList("kick-on-actions");
        notifyOn = getConfig().getStringList("notify-on-actions");
        http = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(3)).build();

        getServer().getPluginManager().registerEvents(this, this);
        long batch = Math.max(1, getConfig().getLong("batch-interval-ticks", 5));
        long poll = Math.max(1, getConfig().getLong("poll-interval-ticks", 40));
        Bukkit.getScheduler().runTaskTimerAsynchronously(this, this::flush, batch, batch);
        Bukkit.getScheduler().runTaskTimerAsynchronously(this, this::poll, poll, poll);
        for (Player p : Bukkit.getOnlinePlayers()) {
            track(p);
            spawn(p, p.getLocation());
        }
        getLogger().info("valkyr match id " + matchId);
    }

    @Override
    public void onDisable() {
        // Last batch and match end, blocking with a short timeout.
        flush();
        try {
            http.send(request("/v1/matches/" + enc(matchId) + "/end", "{}"), HttpResponse.BodyHandlers.discarding());
        } catch (Exception e) {
            getLogger().warning("valkyr: ending match failed: " + e.getMessage());
        }
    }

    // ------------------------------------------------------------ helpers

    /** valkyr player ids are unsigned 64 bit: fold the UUID into one. */
    static long playerId(UUID id) {
        return id.getMostSignificantBits() ^ id.getLeastSignificantBits();
    }

    static String pid(UUID id) {
        return Long.toUnsignedString(playerId(id));
    }

    /** Minecraft yaw: 0 is +Z (south), growing clockwise toward -X (west). */
    static double valkyrYaw(float minecraftYaw) {
        return wrap(-minecraftYaw);
    }

    /** Minecraft pitch is positive looking down; valkyr positive looking up. */
    static double valkyrPitch(float minecraftPitch) {
        return -minecraftPitch;
    }

    static double wrap(double deg) {
        double a = deg % 360.0;
        if (a > 180.0) a -= 360.0;
        if (a <= -180.0) a += 360.0;
        return a;
    }

    private long nowMs() {
        return (System.nanoTime() - startNanos) / 1_000_000L;
    }

    private static String vec(Location l) {
        return String.format(Locale.ROOT, "{\"x\":%.4f,\"y\":%.4f,\"z\":%.4f}", l.getX(), l.getY(), l.getZ());
    }

    private static String trimSlash(String s) {
        return s.endsWith("/") ? s.substring(0, s.length() - 1) : s;
    }

    private static String enc(String s) {
        return URLEncoder.encode(s, StandardCharsets.UTF_8).replace("+", "%20");
    }

    private void track(Player p) {
        online.put(playerId(p.getUniqueId()), p.getUniqueId());
    }

    private void spawn(Player p, Location at) {
        seq.put(p.getUniqueId(), 0L);
        queue.add(String.format(Locale.ROOT,
                "{\"type\":\"spawn\",\"player\":%s,\"server_time_ms\":%d,\"position\":%s,\"team\":0}",
                pid(p.getUniqueId()), nowMs(), vec(at)));
    }

    // ------------------------------------------------------------- events

    @EventHandler(priority = EventPriority.MONITOR)
    public void onJoin(PlayerJoinEvent e) {
        track(e.getPlayer());
        spawn(e.getPlayer(), e.getPlayer().getLocation());
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onQuit(PlayerQuitEvent e) {
        UUID id = e.getPlayer().getUniqueId();
        online.remove(playerId(id));
        seq.remove(id);
        jumped.remove(id);
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onRespawn(PlayerRespawnEvent e) {
        spawn(e.getPlayer(), e.getRespawnLocation());
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onTeleport(PlayerTeleportEvent e) {
        // A server authorized teleport resets movement history.
        if (e.getTo() != null) spawn(e.getPlayer(), e.getTo());
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onJump(PlayerJumpEvent e) {
        jumped.add(e.getPlayer().getUniqueId());
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onMove(PlayerMoveEvent e) {
        Player p = e.getPlayer();
        Location to = e.getTo();
        UUID id = p.getUniqueId();
        long n = seq.merge(id, 1L, Long::sum);
        long now = nowMs();
        // The client clock is not available to plugins; server time stands in.
        queue.add(String.format(Locale.ROOT,
                "{\"type\":\"frame\",\"player\":%s,\"seq\":%d,\"client_time_ms\":%d,\"server_time_ms\":%d,"
                        + "\"position\":%s,\"yaw\":%.3f,\"pitch\":%.3f,\"on_ground\":%b,\"jump\":%b}",
                pid(id), n, now, now, vec(to), valkyrYaw(to.getYaw()), valkyrPitch(to.getPitch()),
                p.isOnGround(), jumped.remove(id)));
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onDamage(EntityDamageByEntityEvent e) {
        Entity damager = e.getDamager();
        Player attacker = null;
        int weapon = meleeWeapon;
        if (damager instanceof Player p) {
            attacker = p;
        } else if (damager instanceof Projectile proj && proj.getShooter() instanceof Player p) {
            attacker = p;
            weapon = projectileWeapon;
        }
        if (attacker == null) return;
        Location l = attacker.getLocation();
        long now = nowMs();
        String target = e.getEntity() instanceof Player victim ? ",\"target\":" + pid(victim.getUniqueId()) : "";
        // Projectiles were aimed when launched, so view checks on them are
        // weaker; the shot still counts for rate and target statistics.
        queue.add(String.format(Locale.ROOT,
                "{\"type\":\"shot\",\"player\":%s,\"client_time_ms\":%d,\"server_time_ms\":%d,\"weapon\":%d,"
                        + "\"yaw\":%.3f,\"pitch\":%.3f,\"latency_ms\":%d%s}",
                pid(attacker.getUniqueId()), now, now, weapon, valkyrYaw(l.getYaw()), valkyrPitch(l.getPitch()),
                Math.max(0, attacker.getPing() / 2), target));
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onBlockBreak(BlockBreakEvent e) {
        if (blockBreakAbility <= 0) return;
        // Optional: block breaks as a cooldown limited ability, so the
        // valkyr-server ability cooldown check catches impossible break rates.
        queue.add(String.format(Locale.ROOT,
                "{\"type\":\"ability\",\"player\":%s,\"server_time_ms\":%d,\"ability\":%d}",
                pid(e.getPlayer().getUniqueId()), nowMs(), blockBreakAbility));
    }

    // --------------------------------------------------------------- http

    private HttpRequest request(String path, String body) {
        HttpRequest.Builder b = HttpRequest.newBuilder(URI.create(serverUrl + path))
                .timeout(Duration.ofSeconds(5))
                .header("Authorization", "Bearer " + apiKey);
        if (body == null) return b.GET().build();
        return b.header("Content-Type", "application/json")
                .POST(HttpRequest.BodyPublishers.ofString(body, StandardCharsets.UTF_8)).build();
    }

    /** Runs on an async scheduler thread. */
    private void flush() {
        if (queue.isEmpty() || !sending.compareAndSet(false, true)) return;
        try {
            StringBuilder sb = new StringBuilder("{\"events\":[");
            int n = 0;
            String ev;
            while (n < 5000 && (ev = queue.poll()) != null) {
                if (n++ > 0) sb.append(',');
                sb.append(ev);
            }
            sb.append("]}");
            HttpResponse<String> res = http.send(
                    request("/v1/matches/" + enc(matchId) + "/events", sb.toString()),
                    HttpResponse.BodyHandlers.ofString());
            if (res.statusCode() != 200) {
                getLogger().warning("valkyr: events rejected with HTTP " + res.statusCode() + ": " + res.body());
            }
        } catch (Exception e) {
            getLogger().warning("valkyr: sending events failed: " + e.getMessage());
        } finally {
            sending.set(false);
        }
    }

    /** Runs on an async scheduler thread; actions are applied on the main thread. */
    private void poll() {
        if (!polling.compareAndSet(false, true)) return;
        try {
            HttpResponse<String> res = http.send(request("/v1/actions?since=" + cursor + "&limit=100", null),
                    HttpResponse.BodyHandlers.ofString());
            if (res.statusCode() != 200) return;
            JsonObject root = JsonParser.parseString(res.body()).getAsJsonObject();
            List<JsonObject> actions = new ArrayList<>();
            for (JsonElement a : root.getAsJsonArray("actions")) actions.add(a.getAsJsonObject());
            if (root.has("cursor") && !root.get("cursor").isJsonNull()) cursor = root.get("cursor").getAsLong();
            if (!actions.isEmpty()) Bukkit.getScheduler().runTask(this, () -> actions.forEach(this::apply));
        } catch (Exception e) {
            getLogger().warning("valkyr: polling actions failed: " + e.getMessage());
        } finally {
            polling.set(false);
        }
    }

    /** Main thread. */
    private void apply(JsonObject a) {
        String action = a.has("action") ? a.get("action").getAsString() : "";
        String reason = a.has("reason") ? a.get("reason").getAsString() : "";
        String match = a.has("match_id") ? a.get("match_id").getAsString() : matchId;
        // The action queue is shared by every server using this valkyr-server.
        if (!match.equals(matchId)) return;
        long id = Long.parseUnsignedLong(a.get("player").getAsString());
        UUID uuid = online.get(id);
        Player p = uuid == null ? null : Bukkit.getPlayer(uuid);
        if (p == null) return;
        if (notifyOn.contains(action)) {
            Component msg = Component.text("[valkyr] " + p.getName() + ": " + action + ". " + reason);
            for (Player admin : Bukkit.getOnlinePlayers()) {
                if (admin.hasPermission("valkyr.notify")) admin.sendMessage(msg);
            }
            getLogger().info("valkyr action " + action + " for " + p.getName() + ": " + reason);
        }
        if (kickOn.contains(action)) {
            p.kick(Component.text(getConfig().getString("kick-message", "Removed by the server anti-cheat.")));
        }
    }
}
