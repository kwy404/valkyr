package dev.valkyr.mc;

import dev.valkyr.sdk.Signing;
import dev.valkyr.sdk.Valkyr;
import dev.valkyr.sdk.ValkyrConfig;
import net.fabricmc.api.DedicatedServerModInitializer;
import net.fabricmc.fabric.api.entity.event.v1.ServerLivingEntityEvents;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents;
import net.fabricmc.fabric.api.message.v1.ServerMessageEvents;
import net.fabricmc.fabric.api.networking.v1.ServerPlayConnectionEvents;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.entity.damage.DamageSource;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.network.ServerPlayerEntity;
import net.minecraft.text.Text;

import java.nio.file.Files;
import java.nio.file.Path;

public final class ValkyrFabric implements DedicatedServerModInitializer, Valkyr.Listener {
    private Valkyr valkyr;
    private MinecraftServer server;
    private int tick;

    static long id(ServerPlayerEntity p) { return Signing.fnv1a64(p.getUuidAsString()); }

    @Override public void onInitializeServer() {
        try {
            Path f = FabricLoader.getInstance().getConfigDir().resolve("valkyr.properties");
            if (!Files.exists(f)) Files.write(f, ValkyrConfig.TEMPLATE.getBytes("UTF-8"));
            valkyr = new Valkyr(ValkyrConfig.load(f), this, s -> System.out.println("[Valkyr] " + s));
            valkyr.start();
        } catch (Exception e) { System.err.println("[Valkyr] disabled: " + e); return; }
        final int every = Math.max(1, (int) Math.round(20.0 / Math.max(1.0, valkyr.config().frameHz)));
        ServerLifecycleEvents.SERVER_STARTED.register(s -> server = s);
        ServerLifecycleEvents.SERVER_STOPPING.register(s -> { valkyr.endMatch(); valkyr.stop(); });
        ServerPlayConnectionEvents.JOIN.register((h, sender, s) -> {
            ServerPlayerEntity p = h.player;
            valkyr.spawn(id(p), p.getX(), p.getY(), p.getZ(), 0);
        });
        ServerTickEvents.END_SERVER_TICK.register(s -> {
            if (++tick % every != 0) return;
            for (ServerPlayerEntity p : s.getPlayerManager().getPlayerList())
                valkyr.frame(id(p), p.getX(), p.getY(), p.getZ(), p.getYaw(), p.getPitch(), p.isOnGround(), false);
        });
        ServerMessageEvents.CHAT_MESSAGE.register((msg, sender, params) -> valkyr.chat(id(sender), msg.getContent().getString().length()));
        ServerLivingEntityEvents.ALLOW_DAMAGE.register((entity, source, amount) -> {
            if (source.getAttacker() instanceof ServerPlayerEntity) {
                ServerPlayerEntity a = (ServerPlayerEntity) source.getAttacker();
                long target = entity instanceof ServerPlayerEntity ? id((ServerPlayerEntity) entity) : 0L;
                valkyr.shot(id(a), 0, a.getYaw(), a.getPitch(), target, "body", 0);
            }
            return true;
        });
        ServerLivingEntityEvents.AFTER_DEATH.register((entity, source) -> {
            if (entity instanceof ServerPlayerEntity) valkyr.death(id((ServerPlayerEntity) entity));
            if (source.getAttacker() instanceof ServerPlayerEntity) valkyr.kill(id((ServerPlayerEntity) source.getAttacker()));
        });
    }

    @Override public void onVerdict(Valkyr.Verdict v, boolean enforce) {
        MinecraftServer s = server;
        if (s == null) return;
        s.execute(() -> {
            for (ServerPlayerEntity p : s.getPlayerManager().getPlayerList()) {
                if (id(p) != v.player) continue;
                System.out.println("[Valkyr] verdict " + v.action + " for " + p.getName().getString() + ": " + v.reason);
                if (!enforce) return;
                String name = p.getGameProfile().getName();
                if (v.action.equals("ban") && valkyr.config().allowBan) s.getCommandManager().executeWithPrefix(s.getCommandSource(), "ban " + name + " valkyr");
                else if (v.action.equals("restrict")) s.getCommandManager().executeWithPrefix(s.getCommandSource(), "ban " + name + " valkyr restrict (lift manually after " + valkyr.config().restrictMinutes + " min)");
                if (v.action.equals("kick") || v.action.equals("restrict") || v.action.equals("ban")) p.networkHandler.disconnect(Text.literal("Removed by the anti-cheat system"));
            }
        });
    }
}
