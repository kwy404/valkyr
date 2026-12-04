package dev.valkyr.mc;

import com.google.inject.Inject;
import com.velocitypowered.api.event.Subscribe;
import com.velocitypowered.api.event.connection.DisconnectEvent;
import com.velocitypowered.api.event.connection.PostLoginEvent;
import com.velocitypowered.api.event.player.PlayerChatEvent;
import com.velocitypowered.api.event.proxy.ProxyInitializeEvent;
import com.velocitypowered.api.event.proxy.ProxyShutdownEvent;
import com.velocitypowered.api.plugin.Plugin;
import com.velocitypowered.api.plugin.annotation.DataDirectory;
import com.velocitypowered.api.proxy.Player;
import com.velocitypowered.api.proxy.ProxyServer;
import dev.valkyr.sdk.Signing;
import dev.valkyr.sdk.Valkyr;
import dev.valkyr.sdk.ValkyrConfig;
import net.kyori.adventure.text.Component;
import org.slf4j.Logger;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.concurrent.TimeUnit;

/** Proxy side: joins, chat rate and ping per player, and verdicts applied across the whole network. */
@Plugin(id = "valkyr", name = "Valkyr", version = "0.1.0", authors = {"kwy404"}, description = "Valkyr anti-cheat bridge")
public final class ValkyrVelocity implements Valkyr.Listener {
    private final ProxyServer proxy;
    private final Logger logger;
    private final Path dir;
    private Valkyr valkyr;

    @Inject public ValkyrVelocity(ProxyServer proxy, Logger logger, @DataDirectory Path dir) { this.proxy = proxy; this.logger = logger; this.dir = dir; }

    static long id(Player p) { return Signing.fnv1a64(p.getUniqueId().toString()); }

    @Subscribe public void init(ProxyInitializeEvent e) throws Exception {
        Files.createDirectories(dir);
        Path f = dir.resolve("valkyr.properties");
        if (!Files.exists(f)) Files.write(f, ValkyrConfig.TEMPLATE.getBytes("UTF-8"));
        valkyr = new Valkyr(ValkyrConfig.load(f), this, logger::info);
        valkyr.start();
        proxy.getScheduler().buildTask(this, () -> { for (Player p : proxy.getAllPlayers()) valkyr.ping(id(p), (int) p.getPing(), 0); })
            .repeat(5, TimeUnit.SECONDS).schedule();
    }
    @Subscribe public void shutdown(ProxyShutdownEvent e) { if (valkyr != null) valkyr.stop(); }
    @Subscribe public void join(PostLoginEvent e) { valkyr.economy(id(e.getPlayer()), "joins", 1, 0, "proxy"); }
    @Subscribe public void chat(PlayerChatEvent e) { valkyr.chat(id(e.getPlayer()), e.getMessage().length()); }
    @Subscribe public void leave(DisconnectEvent e) { }

    @Override public void onVerdict(Valkyr.Verdict v, boolean enforce) {
        for (Player p : proxy.getAllPlayers()) {
            if (id(p) != v.player) continue;
            logger.info("verdict {} for {}: {}", v.action, p.getUsername(), v.reason);
            if (!enforce) return;
            if (v.action.equals("kick") || v.action.equals("restrict") || v.action.equals("ban"))
                p.disconnect(Component.text("Removed by the anti-cheat system"));
            // Proxy bans belong to your ban plugin (LiteBans, Velocity bans): wire it here if you run one.
        }
    }
}
