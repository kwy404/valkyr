package dev.valkyr.sdk;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Properties;

/** Settings of one integration. Loaded from valkyr.properties (snake_case keys). */
public final class ValkyrConfig {
    public String baseUrl = "http://127.0.0.1:7420";
    public String apiKey = "";
    public String signingSecret = "";
    public String matchId = "default";
    public int batchSize = 50;
    public int flushIntervalMs = 500;
    public double frameHz = 4;
    public int maxEventsPerSecond = 60;
    public int maxQueue = 5000;
    public int maxAttempts = 5;
    public int retryBaseMs = 500;
    public int timeoutMs = 5000;
    public int pollIntervalMs = 2000;
    public String minAction = "review";
    public boolean enforce = false;
    public boolean allowBan = false;
    public int restrictMinutes = 1440;
    public int pingWarnMs = 250;

    public static final String TEMPLATE =
        "# Valkyr integration settings. Restart the server after editing.\n"
        + "base_url=http://127.0.0.1:7420\n"
        + "api_key=change-me\n"
        + "# Optional. When set every request carries a Valkyr-Signature header.\n"
        + "signing_secret=\n"
        + "match_id=default\n"
        + "batch_size=50\n"
        + "flush_interval_ms=500\n"
        + "# Position ticks per player and second.\n"
        + "frame_hz=4\n"
        + "max_events_per_second=60\n"
        + "max_queue=5000\n"
        + "max_attempts=5\n"
        + "retry_base_ms=500\n"
        + "timeout_ms=5000\n"
        + "poll_interval_ms=2000\n"
        + "# Lowest verdict action that is acted on: log, review, shadow_queue, kick, restrict, ban\n"
        + "min_action=review\n"
        + "# false: verdicts are only logged and announced to admins. true: kicks and bans are applied.\n"
        + "enforce=false\n"
        + "allow_ban=false\n"
        + "restrict_minutes=1440\n"
        + "ping_warn_ms=250\n";

    private static String s(Properties p, String k, String d) { return p.getProperty(k, d).trim(); }

    public static ValkyrConfig from(Properties p) {
        ValkyrConfig c = new ValkyrConfig();
        c.baseUrl = s(p, "base_url", c.baseUrl);
        c.apiKey = s(p, "api_key", c.apiKey);
        c.signingSecret = s(p, "signing_secret", c.signingSecret);
        c.matchId = s(p, "match_id", c.matchId);
        c.batchSize = Integer.parseInt(s(p, "batch_size", "" + c.batchSize));
        c.flushIntervalMs = Integer.parseInt(s(p, "flush_interval_ms", "" + c.flushIntervalMs));
        c.frameHz = Double.parseDouble(s(p, "frame_hz", "" + c.frameHz));
        c.maxEventsPerSecond = Integer.parseInt(s(p, "max_events_per_second", "" + c.maxEventsPerSecond));
        c.maxQueue = Integer.parseInt(s(p, "max_queue", "" + c.maxQueue));
        c.maxAttempts = Integer.parseInt(s(p, "max_attempts", "" + c.maxAttempts));
        c.retryBaseMs = Integer.parseInt(s(p, "retry_base_ms", "" + c.retryBaseMs));
        c.timeoutMs = Integer.parseInt(s(p, "timeout_ms", "" + c.timeoutMs));
        c.pollIntervalMs = Integer.parseInt(s(p, "poll_interval_ms", "" + c.pollIntervalMs));
        c.minAction = s(p, "min_action", c.minAction);
        c.enforce = Boolean.parseBoolean(s(p, "enforce", "false"));
        c.allowBan = Boolean.parseBoolean(s(p, "allow_ban", "false"));
        c.restrictMinutes = Integer.parseInt(s(p, "restrict_minutes", "" + c.restrictMinutes));
        c.pingWarnMs = Integer.parseInt(s(p, "ping_warn_ms", "" + c.pingWarnMs));
        return c;
    }

    /** Loads the file, writing the template first when it does not exist. */
    public static ValkyrConfig load(Path file) throws IOException {
        if (!Files.exists(file)) {
            if (file.getParent() != null) Files.createDirectories(file.getParent());
            try (OutputStream o = Files.newOutputStream(file)) {
                o.write(TEMPLATE.getBytes(StandardCharsets.UTF_8));
            }
        }
        Properties p = new Properties();
        try (InputStream in = Files.newInputStream(file)) {
            p.load(in);
        }
        return from(p);
    }
}
