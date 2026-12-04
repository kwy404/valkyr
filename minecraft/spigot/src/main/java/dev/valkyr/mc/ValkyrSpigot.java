package dev.valkyr.mc;

import dev.valkyr.sdk.Signing;
import dev.valkyr.sdk.Valkyr;
import dev.valkyr.sdk.ValkyrConfig;
import org.bukkit.Bukkit;
import org.bukkit.BanList;
import org.bukkit.command.Command;
import org.bukkit.command.CommandSender;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.Listener;
import org.bukkit.event.entity.EntityDamageByEntityEvent;
import org.bukkit.event.entity.PlayerDeathEvent;
import org.bukkit.event.player.AsyncPlayerChatEvent;
import org.bukkit.event.player.PlayerJoinEvent;
import org.bukkit.event.player.PlayerQuitEvent;
import org.bukkit.plugin.java.JavaPlugin;

import java.io.File;
import java.nio.file.Files;
import java.util.Date;

/** Bukkit and Spigot API only, so it also runs on Paper, Purpur and Folia-less forks. Server side. */
public final class ValkyrSpigot extends JavaPlugin implements Listener, Valkyr.Listener {
    private Valkyr valkyr;

    static long id(Player p) { return Signing.fnv1a64(p.getUniqueId().toString()); }

    @Override public void onEnable() {
        try {
            File f = new File(getDataFolder(), "valkyr.properties");
            if (!f.exists()) { getDataFolder().mkdirs(); Files.write(f.toPath(), ValkyrConfig.TEMPLATE.getBytes("UTF-8")); }
            valkyr = new Valkyr(ValkyrConfig.load(f.toPath()), this, s -> getLogger().info(s));
            valkyr.start();
        } catch (Exception e) { getLogger().severe("Valkyr disabled: " + e); return; }
        Bukkit.getPluginManager().registerEvents(this, this);
        long period = Math.max(1, Math.round(20.0 / Math.max(1.0, valkyr.config().frameHz)));
        Bukkit.getScheduler().runTaskTimer(this, () -> {
            for (Player p : Bukkit.getOnlinePlayers()) {
                org.bukkit.Location l = p.getLocation();
                valkyr.frame(id(p), l.getX(), l.getY(), l.getZ(), l.getYaw(), l.getPitch(), p.isOnGround(), false);
                valkyr.ping(id(p), p.getPing(), 0);
            }
        }, period, period);
    }

    @Override public void onDisable() { if (valkyr != null) { valkyr.endMatch(); valkyr.stop(); } }

    @EventHandler public void join(PlayerJoinEvent e) {
        org.bukkit.Location l = e.getPlayer().getLocation();
        valkyr.spawn(id(e.getPlayer()), l.getX(), l.getY(), l.getZ(), 0);
    }
    @EventHandler public void quit(PlayerQuitEvent e) { /* the engine ages players out; nothing to send */ }
    @EventHandler public void chat(AsyncPlayerChatEvent e) { valkyr.chat(id(e.getPlayer()), e.getMessage().length()); }
    @EventHandler public void hit(EntityDamageByEntityEvent e) {
        if (!(e.getDamager() instanceof Player)) return;
        Player a = (Player) e.getDamager();
        long target = e.getEntity() instanceof Player ? id((Player) e.getEntity()) : 0L;
        org.bukkit.Location l = a.getLocation();
        valkyr.shot(id(a), 0, l.getYaw(), l.getPitch(), target, "body", Math.max(0, a.getPing()));
    }
    @EventHandler public void death(PlayerDeathEvent e) {
        valkyr.death(id(e.getEntity()));
        if (e.getEntity().getKiller() != null) valkyr.kill(id(e.getEntity().getKiller()));
    }

    @Override public void onVerdict(Valkyr.Verdict v, boolean enforce) {
        Bukkit.getScheduler().runTask(this, () -> {
            Player target = null;
            for (Player p : Bukkit.getOnlinePlayers()) if (id(p) == v.player) target = p;
            if (target == null) return;
            getLogger().info("verdict " + v.action + " for " + target.getName() + ": " + v.reason);
            for (Player op : Bukkit.getOnlinePlayers())
                if (op.hasPermission("valkyr.admin")) op.sendMessage("[Valkyr] " + target.getName() + ": " + v.action);
            if (!enforce) return;
            ValkyrConfig c = valkyr.config();
            switch (v.action) {
                case "kick": target.kickPlayer("Removed by the anti-cheat system"); break;
                case "restrict":
                    Bukkit.getBanList(BanList.Type.NAME).addBan(target.getName(), "valkyr restrict", new Date(System.currentTimeMillis() + c.restrictMinutes * 60000L), "valkyr");
                    target.kickPlayer("Removed by the anti-cheat system"); break;
                case "ban":
                    if (c.allowBan) { Bukkit.getBanList(BanList.Type.NAME).addBan(target.getName(), "valkyr ban", null, "valkyr"); }
                    target.kickPlayer("Removed by the anti-cheat system"); break;
                case "shadow_queue": getLogger().info("shadow_queue: tag " + target.getName() + " in your matchmaking plugin"); break;
                default: break;
            }
        });
    }

    @Override public boolean onCommand(CommandSender s, Command c, String l, String[] a) {
        s.sendMessage("[Valkyr] sent " + valkyr.sent() + ", dropped " + valkyr.dropped() + ", enforce " + valkyr.enforce());
        return true;
    }
}
