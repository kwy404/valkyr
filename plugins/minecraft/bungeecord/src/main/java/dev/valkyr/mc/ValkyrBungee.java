package dev.valkyr.mc;

import dev.valkyr.sdk.Signing;
import dev.valkyr.sdk.Valkyr;
import dev.valkyr.sdk.ValkyrConfig;
import net.md_5.bungee.api.ProxyServer;
import net.md_5.bungee.api.chat.TextComponent;
import net.md_5.bungee.api.connection.ProxiedPlayer;
import net.md_5.bungee.api.event.ChatEvent;
import net.md_5.bungee.api.event.PostLoginEvent;
import net.md_5.bungee.api.plugin.Listener;
import net.md_5.bungee.api.plugin.Plugin;
import net.md_5.bungee.event.EventHandler;

import java.io.File;
import java.nio.file.Files;
import java.util.concurrent.TimeUnit;

/** BungeeCord and Waterfall. Proxy side signals: joins, chat rate, ping. Verdicts kick network wide. */
public final class ValkyrBungee extends Plugin implements Listener, Valkyr.Listener {
    private Valkyr valkyr;

    static long id(ProxiedPlayer p) { return Signing.fnv1a64(p.getUniqueId().toString()); }

    @Override public void onEnable() {
        try {
            File f = new File(getDataFolder(), "valkyr.properties");
            if (!f.exists()) { getDataFolder().mkdirs(); Files.write(f.toPath(), ValkyrConfig.TEMPLATE.getBytes("UTF-8")); }
            valkyr = new Valkyr(ValkyrConfig.load(f.toPath()), this, s -> getLogger().info(s));
            valkyr.start();
        } catch (Exception e) { getLogger().severe("Valkyr disabled: " + e); return; }
        getProxy().getPluginManager().registerListener(this, this);
        getProxy().getScheduler().schedule(this, () -> {
            for (ProxiedPlayer p : getProxy().getPlayers()) valkyr.ping(id(p), p.getPing(), 0);
        }, 5, 5, TimeUnit.SECONDS);
    }
    @Override public void onDisable() { if (valkyr != null) valkyr.stop(); }
    @EventHandler public void join(PostLoginEvent e) { valkyr.economy(id(e.getPlayer()), "joins", 1, 0, "proxy"); }
    @EventHandler public void chat(ChatEvent e) {
        if (e.getSender() instanceof ProxiedPlayer && !e.isCommand()) valkyr.chat(id((ProxiedPlayer) e.getSender()), e.getMessage().length());
    }
    @Override public void onVerdict(Valkyr.Verdict v, boolean enforce) {
        for (ProxiedPlayer p : ProxyServer.getInstance().getPlayers()) {
            if (id(p) != v.player) continue;
            getLogger().info("verdict " + v.action + " for " + p.getName() + ": " + v.reason);
            if (enforce && (v.action.equals("kick") || v.action.equals("restrict") || v.action.equals("ban")))
                p.disconnect(new TextComponent("Removed by the anti-cheat system"));
        }
    }
}
