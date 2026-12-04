package dev.valkyr.sdk;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.ThreadFactory;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;
import java.util.function.LongSupplier;

/**
 * Batches, signs and sends events to a valkyr-server and polls verdicts. All network work runs on
 * one daemon thread; the event methods only touch memory and are safe to call from the game thread.
 * The verdict listener is called on that worker thread: hop back to the game thread before acting.
 */
public final class Valkyr {
    public static final String[] ACTIONS = {"none", "log", "review", "shadow_queue", "kick", "restrict", "ban"};

    public static int rank(String action) {
        for (int i = 0; i < ACTIONS.length; i++) if (ACTIONS[i].equals(action)) return i;
        return 0;
    }

    /** One decision of the server. */
    public static final class Verdict {
        public final long player;
        public final String action;
        public final String reason;
        public final double probability;

        public Verdict(long player, String action, String reason, double probability) {
            this.player = player;
            this.action = action;
            this.reason = reason;
            this.probability = probability;
        }

        @Override
        public String toString() {
            return Long.toUnsignedString(player) + " " + action + " (" + reason + ")";
        }
    }

    /** Verdict listener; enforce is the config flag at the time of the call. */
    public interface Listener {
        void onVerdict(Verdict v, boolean enforce);
    }

    /** Transport, replaceable for tests. Returns {Integer status, String body}. */
    public interface Transport {
        Object[] send(String method, String url, Map<String, String> headers, byte[] body) throws Exception;
    }

    private final ValkyrConfig cfg;
    private final Listener listener;
    private final Consumer<String> log;
    private final LongSupplier clock;
    private final Transport transport;
    private final Object lock = new Object();
    private final List<Map<String, Object>> queue = new ArrayList<Map<String, Object>>();
    private final Map<Long, Long> seq = new HashMap<Long, Long>();
    private final Map<Long, Long> lastFrame = new HashMap<Long, Long>();
    private final Map<Long, long[]> budget = new HashMap<Long, long[]>();
    private final Map<String, Long> counters = new HashMap<String, Long>();
    private final Set<String> seen = new HashSet<String>();
    private long cursor;
    private volatile long dropped;
    private volatile long sent;
    private ScheduledExecutorService pool;

    public Valkyr(ValkyrConfig cfg, Listener listener, Consumer<String> log) {
        this(cfg, listener, log, System::currentTimeMillis, null);
    }

    public Valkyr(ValkyrConfig cfg, Listener listener, Consumer<String> log, LongSupplier clock, Transport transport) {
        this.cfg = cfg;
        this.listener = listener;
        this.log = log != null ? log : s -> { };
        this.clock = clock;
        this.transport = transport != null ? transport : this::http;
    }

    public long dropped() { return dropped; }

    public long sent() { return sent; }

    public boolean enforce() { return cfg.enforce; }

    public ValkyrConfig config() { return cfg; }

    public synchronized void start() {
        if (pool != null) return;
        pool = Executors.newScheduledThreadPool(1, new ThreadFactory() {
            public Thread newThread(Runnable r) {
                Thread t = new Thread(r, "valkyr");
                t.setDaemon(true);
                return t;
            }
        });
        pool.scheduleWithFixedDelay(() -> {
            try { flush(); } catch (Throwable t) { log.accept("flush: " + t); }
        }, cfg.flushIntervalMs, cfg.flushIntervalMs, TimeUnit.MILLISECONDS);
        pool.scheduleWithFixedDelay(() -> {
            try { poll(); } catch (Throwable t) { log.accept("poll: " + t); }
        }, cfg.pollIntervalMs, cfg.pollIntervalMs, TimeUnit.MILLISECONDS);
    }

    public synchronized void stop() {
        if (pool != null) {
            pool.shutdownNow();
            pool = null;
        }
        flush();
    }

    // ---- events ----

    private static Map<String, Object> ev(String type) {
        Map<String, Object> m = new LinkedHashMap<String, Object>();
        m.put("type", type);
        return m;
    }

    private static Map<String, Object> vec(double x, double y, double z) {
        Map<String, Object> m = new LinkedHashMap<String, Object>();
        m.put("x", x);
        m.put("y", y);
        m.put("z", z);
        return m;
    }

    private void push(Map<String, Object> e) {
        synchronized (lock) {
            if (queue.size() >= cfg.maxQueue) {
                queue.remove(0);
                dropped++;
            }
            queue.add(e);
        }
    }

    private boolean allow(long player) {
        long sec = clock.getAsLong() / 1000;
        synchronized (lock) {
            long[] b = budget.get(player);
            if (b == null || b[0] != sec) {
                b = new long[] {sec, 0};
                budget.put(player, b);
            }
            b[1]++;
            return b[1] <= cfg.maxEventsPerSecond;
        }
    }

    public void spawn(long player, double x, double y, double z, int team) {
        Map<String, Object> e = ev("spawn");
        e.put("player", Json.u64(player));
        e.put("server_time_ms", clock.getAsLong());
        e.put("position", vec(x, y, z));
        e.put("team", team);
        push(e);
    }

    /** Position tick; returns false when rate limited. */
    public boolean frame(long player, double x, double y, double z, double yaw, double pitch, boolean onGround, boolean jump) {
        long now = clock.getAsLong();
        long s;
        synchronized (lock) {
            Long last = lastFrame.get(player);
            if (last != null && now - last < 1000.0 / cfg.frameHz) return false;
            lastFrame.put(player, now);
            Long q = seq.get(player);
            s = q == null ? 0 : q;
            seq.put(player, s + 1);
        }
        Map<String, Object> e = ev("frame");
        e.put("player", Json.u64(player));
        e.put("seq", s);
        e.put("client_time_ms", now);
        e.put("server_time_ms", now);
        e.put("position", vec(x, y, z));
        e.put("yaw", yaw);
        e.put("pitch", pitch);
        e.put("on_ground", onGround);
        e.put("jump", jump);
        push(e);
        return true;
    }

    /** target is 0 for none; bone is "head", "body", "limb" or null. */
    public void shot(long player, int weapon, double yaw, double pitch, long target, String bone, int latencyMs) {
        if (!allow(player)) return;
        long now = clock.getAsLong();
        Map<String, Object> e = ev("shot");
        e.put("player", Json.u64(player));
        e.put("server_time_ms", now);
        e.put("client_time_ms", now);
        e.put("weapon", weapon);
        e.put("yaw", yaw);
        e.put("pitch", pitch);
        e.put("latency_ms", latencyMs);
        if (target != 0) e.put("target", Json.u64(target));
        if (bone != null) e.put("bone", bone);
        push(e);
    }

    public void ability(long player, int ability) {
        if (!allow(player)) return;
        Map<String, Object> e = ev("ability");
        e.put("player", Json.u64(player));
        e.put("server_time_ms", clock.getAsLong());
        e.put("ability", ability);
        push(e);
    }

    public void economy(long player, String resource, double delta, double balance, String reason) {
        if (!allow(player)) return;
        Map<String, Object> e = ev("economy");
        e.put("player", Json.u64(player));
        e.put("server_time_ms", clock.getAsLong());
        e.put("resource", resource);
        e.put("delta", delta);
        e.put("balance", balance);
        e.put("reason", reason == null ? "" : reason);
        push(e);
    }

    private void counter(long player, String resource, String reason) {
        long n;
        synchronized (lock) {
            String k = player + ":" + resource;
            Long c = counters.get(k);
            n = (c == null ? 0 : c) + 1;
            counters.put(k, n);
        }
        economy(player, resource, 1, n, reason);
    }

    public void kill(long killer) { counter(killer, "kills", ""); }

    public void death(long victim) { counter(victim, "deaths", ""); }

    /** Only the length is sent, never the text. */
    public void chat(long player, int length) { counter(player, "chat_messages", "len=" + length); }

    /** action: "create", "transfer" or "destroy"; from and to are 0 for none. */
    public void item(long item, String action, long from, long to) {
        Map<String, Object> e = ev("item");
        e.put("server_time_ms", clock.getAsLong());
        e.put("item", Json.u64(item));
        e.put("action", action);
        if (from != 0) e.put("from", Json.u64(from));
        if (to != 0) e.put("to", Json.u64(to));
        push(e);
    }

    public void sound(long player, double x, double y, double z, double radius) {
        if (!allow(player)) return;
        Map<String, Object> e = ev("sound");
        e.put("player", Json.u64(player));
        e.put("server_time_ms", clock.getAsLong());
        e.put("position", vec(x, y, z));
        e.put("radius", radius);
        push(e);
    }

    public void ping(long player, int pingMs, double lossPct) {
        List<String> sig = new ArrayList<String>();
        if (pingMs > cfg.pingWarnMs) sig.add("high_ping");
        if (lossPct > 5) sig.add("packet_loss");
        if (sig.isEmpty() || !allow(player)) return;
        Map<String, Object> e = ev("client");
        e.put("player", Json.u64(player));
        e.put("server_time_ms", clock.getAsLong());
        e.put("problems", new ArrayList<String>());
        e.put("signals", sig);
        push(e);
    }

    public void endMatch() {
        Map<String, Object> e = ev("match_end");
        e.put("server_time_ms", clock.getAsLong());
        push(e);
        flush();
        Object[] r = request("POST", "/v1/matches/" + cfg.matchId + "/end", "{}".getBytes(StandardCharsets.UTF_8));
        if (r != null) handleVerdicts(Json.parse((String) r[1]));
    }

    // ---- delivery ----

    private Object[] request(String method, String path, byte[] body) {
        Map<String, String> h = new LinkedHashMap<String, String>();
        h.put("Authorization", "Bearer " + cfg.apiKey);
        h.put("Content-Type", "application/json");
        if (body != null && !cfg.signingSecret.isEmpty()) {
            h.put("Valkyr-Signature", Signing.signHeader(cfg.signingSecret, clock.getAsLong(), body));
        }
        String url = cfg.baseUrl.replaceAll("/+$", "") + path;
        long delay = cfg.retryBaseMs;
        for (int attempt = 1; attempt <= cfg.maxAttempts; attempt++) {
            try {
                Object[] r = transport.send(method, url, h, body);
                int status = (Integer) r[0];
                if (status < 300) return r;
                if (status != 429 && status < 500) {
                    log.accept("valkyr http " + status + ": " + r[1]);
                    return null;
                }
            } catch (Exception e) {
                if (attempt == cfg.maxAttempts) log.accept("valkyr request failed: " + e);
            }
            if (attempt < cfg.maxAttempts) {
                try {
                    Thread.sleep(delay);
                } catch (InterruptedException ie) {
                    Thread.currentThread().interrupt();
                    return null;
                }
                delay *= 2;
            }
        }
        return null;
    }

    public void flush() {
        while (true) {
            List<Map<String, Object>> batch;
            synchronized (lock) {
                int n = Math.min(cfg.batchSize, queue.size());
                if (n == 0) return;
                batch = new ArrayList<Map<String, Object>>(queue.subList(0, n));
                queue.subList(0, n).clear();
            }
            Map<String, Object> body = new LinkedHashMap<String, Object>();
            body.put("events", batch);
            Object[] r = request("POST", "/v1/matches/" + cfg.matchId + "/events",
                Json.write(body).getBytes(StandardCharsets.UTF_8));
            if (r == null) {
                dropped += batch.size();
                continue;
            }
            sent += batch.size();
            handleVerdicts(Json.parse((String) r[1]));
        }
    }

    public void poll() {
        Object[] r = request("GET", "/v1/actions?since=" + Long.toUnsignedString(cursor), null);
        if (r == null) return;
        Object root = Json.parse((String) r[1]);
        if (!(root instanceof Map)) return;
        Map<?, ?> m = (Map<?, ?>) root;
        Object acts = m.get("actions");
        if (acts instanceof List) {
            for (Object a : (List<?>) acts) {
                Map<?, ?> am = (Map<?, ?>) a;
                Object id = am.get("id");
                if (id instanceof Long && (Long) id > cursor) cursor = (Long) id;
                Object reason = am.get("reason");
                dispatch(new Verdict((Long) am.get("player"), (String) am.get("action"),
                    reason == null ? "" : (String) reason, 0));
            }
        }
        Object c = m.get("cursor");
        if (c instanceof Long && (Long) c > cursor) cursor = (Long) c;
    }

    private void handleVerdicts(Object root) {
        if (!(root instanceof Map)) return;
        Object vs = ((Map<?, ?>) root).get("verdicts");
        if (!(vs instanceof List)) return;
        for (Object o : (List<?>) vs) {
            Map<?, ?> m = (Map<?, ?>) o;
            Object p = m.get("probability");
            Object reason = m.get("reason");
            dispatch(new Verdict((Long) m.get("player"), (String) m.get("action"),
                reason == null ? "" : (String) reason, p instanceof Number ? ((Number) p).doubleValue() : 0));
        }
    }

    private void dispatch(Verdict v) {
        if (rank(v.action) < rank(cfg.minAction)) return;
        String key = v.player + ":" + v.action + ":" + v.reason;
        synchronized (lock) {
            if (!seen.add(key)) return;
            if (seen.size() > 4096) seen.clear();
        }
        try {
            if (listener != null) listener.onVerdict(v, cfg.enforce);
        } catch (RuntimeException e) {
            log.accept("verdict listener: " + e);
        }
    }

    private Object[] http(String method, String url, Map<String, String> headers, byte[] body) throws Exception {
        HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
        c.setRequestMethod(method);
        c.setConnectTimeout(cfg.timeoutMs);
        c.setReadTimeout(cfg.timeoutMs);
        for (Map.Entry<String, String> e : headers.entrySet()) c.setRequestProperty(e.getKey(), e.getValue());
        if (body != null) {
            c.setDoOutput(true);
            try (OutputStream o = c.getOutputStream()) {
                o.write(body);
            }
        }
        int status = c.getResponseCode();
        InputStream in = status >= 400 ? c.getErrorStream() : c.getInputStream();
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        if (in != null) {
            byte[] buf = new byte[4096];
            int n;
            while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
            in.close();
        }
        c.disconnect();
        return new Object[] {status, new String(out.toByteArray(), StandardCharsets.UTF_8)};
    }
}
