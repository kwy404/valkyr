package dev.valkyr.mc;

import dev.valkyr.sdk.Signing;
import dev.valkyr.sdk.Valkyr;
import dev.valkyr.sdk.ValkyrConfig;
import net.minecraft.network.chat.Component;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerPlayer;
import net.neoforged.api.distmarker.Dist;
import net.neoforged.bus.api.SubscribeEvent;
import net.neoforged.fml.common.Mod;
import net.neoforged.fml.loading.FMLPaths;
import net.neoforged.neoforge.common.NeoForge;
import net.neoforged.neoforge.event.ServerChatEvent;
import net.neoforged.neoforge.event.entity.living.LivingDeathEvent;
import net.neoforged.neoforge.event.entity.living.LivingDamageEvent;
import net.neoforged.neoforge.event.entity.player.PlayerEvent;
import net.neoforged.neoforge.event.server.ServerStartedEvent;
import net.neoforged.neoforge.event.server.ServerStoppingEvent;
import net.neoforged.neoforge.event.tick.ServerTickEvent;

import java.nio.file.Files;
import java.nio.file.Path;

/** NeoForge 1.21.x dedicated server mod. The mod is declared server side only. */
@Mod(value = "valkyr", dist = Dist.DEDICATED_SERVER)
public final class ValkyrNeoForge implements Valkyr.Listener {
    private Valkyr valkyr;
    private volatile MinecraftServer server;
    private int tick;

    static long id(ServerPlayer p) { return Signing.fnv1a64(p.getStringUUID()); }

    public ValkyrNeoForge() {
        try {
            Path f = FMLPaths.CONFIGDIR.get().resolve("valkyr.properties");
            if (!Files.exists(f)) Files.write(f, ValkyrConfig.TEMPLATE.getBytes("UTF-8"));
            valkyr = new Valkyr(ValkyrConfig.load(f), this, s -> System.out.println("[Valkyr] " + s));
            valkyr.start();
            NeoForge.EVENT_BUS.register(this);
        } catch (Exception e) { System.err.println("[Valkyr] disabled: " + e); }
    }

    @SubscribeEvent public void started(ServerStartedEvent e) { server = e.getServer(); }
    @SubscribeEvent public void stopping(ServerStoppingEvent e) { valkyr.endMatch(); valkyr.stop(); }
    @SubscribeEvent public void join(PlayerEvent.PlayerLoggedInEvent e) {
        if (e.getEntity() instanceof ServerPlayer p) valkyr.spawn(id(p), p.getX(), p.getY(), p.getZ(), 0);
    }
    @SubscribeEvent public void tick(ServerTickEvent.Post e) {
        int every = Math.max(1, (int) Math.round(20.0 / Math.max(1.0, valkyr.config().frameHz)));
        if (++tick % every != 0) return;
        for (ServerPlayer p : e.getServer().getPlayerList().getPlayers())
            valkyr.frame(id(p), p.getX(), p.getY(), p.getZ(), p.getYRot(), p.getXRot(), p.onGround(), false);
    }
    @SubscribeEvent public void chat(ServerChatEvent e) { valkyr.chat(id(e.getPlayer()), e.getRawText().length()); }
    @SubscribeEvent public void hit(LivingDamageEvent.Post e) {
        if (e.getSource().getEntity() instanceof ServerPlayer a) {
            long target = e.getEntity() instanceof ServerPlayer t ? id(t) : 0L;
            valkyr.shot(id(a), 0, a.getYRot(), a.getXRot(), target, "body", 0);
        }
    }
    @SubscribeEvent public void death(LivingDeathEvent e) {
        if (e.getEntity() instanceof ServerPlayer p) valkyr.death(id(p));
        if (e.getSource().getEntity() instanceof ServerPlayer k) valkyr.kill(id(k));
    }

    @Override public void onVerdict(Valkyr.Verdict v, boolean enforce) {
        MinecraftServer s = server;
        if (s == null) return;
        s.execute(() -> {
            for (ServerPlayer p : s.getPlayerList().getPlayers()) {
                if (id(p) != v.player) continue;
                System.out.println("[Valkyr] verdict " + v.action + " for " + p.getGameProfile().getName() + ": " + v.reason);
                if (!enforce) return;
                String name = p.getGameProfile().getName();
                if (v.action.equals("ban") && valkyr.config().allowBan) s.getCommands().performPrefixedCommand(s.createCommandSourceStack(), "ban " + name + " valkyr");
                if (v.action.equals("kick") || v.action.equals("restrict") || v.action.equals("ban")) p.connection.disconnect(Component.literal("Removed by the anti-cheat system"));
            }
        });
    }
}
