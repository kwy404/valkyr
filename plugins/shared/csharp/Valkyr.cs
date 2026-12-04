// Valkyr server side core for C# hosts (Unity dedicated server, TShock, BepInEx, OpenMod, Torch,
// 7 Days to Die). C# 7.3, no dependencies beyond the base class library. MIT OR Apache-2.0.
// Protocol: docs/PROTOCOL.md. Keep this file identical in every package (tools/sync.py).
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Net;
using System.Security.Cryptography;
using System.Text;
using System.Threading;

namespace Valkyr
{
    /// <summary>Settings, loaded from a key=value file (snake_case keys, same as the Java integrations).</summary>
    public sealed class ValkyrConfig
    {
        public string BaseUrl = "http://127.0.0.1:7420";
        public string ApiKey = "";
        public string SigningSecret = "";
        public string MatchId = "default";
        public int BatchSize = 50;
        public int FlushIntervalMs = 500;
        public double FrameHz = 4;
        public int MaxEventsPerSecond = 60;
        public int MaxQueue = 5000;
        public int MaxAttempts = 5;
        public int RetryBaseMs = 500;
        public int TimeoutMs = 5000;
        public int PollIntervalMs = 2000;
        public string MinAction = "review";
        public bool Enforce = false;
        public bool AllowBan = false;
        public int RestrictMinutes = 1440;
        public int PingWarnMs = 250;

        public const string Template =
            "# Valkyr integration settings. Restart the server after editing.\n" +
            "base_url=http://127.0.0.1:7420\n" +
            "api_key=change-me\n" +
            "# Optional. When set every request carries a Valkyr-Signature header.\n" +
            "signing_secret=\n" +
            "match_id=default\n" +
            "batch_size=50\n" +
            "flush_interval_ms=500\n" +
            "# Position ticks per player and second.\n" +
            "frame_hz=4\n" +
            "max_events_per_second=60\n" +
            "max_queue=5000\n" +
            "max_attempts=5\n" +
            "retry_base_ms=500\n" +
            "timeout_ms=5000\n" +
            "poll_interval_ms=2000\n" +
            "# Lowest verdict action that is acted on: log, review, shadow_queue, kick, restrict, ban\n" +
            "min_action=review\n" +
            "# false: verdicts are only logged and announced to admins. true: kicks and bans are applied.\n" +
            "enforce=false\n" +
            "allow_ban=false\n" +
            "restrict_minutes=1440\n" +
            "ping_warn_ms=250\n";

        public static ValkyrConfig Parse(string text)
        {
            var kv = new Dictionary<string, string>();
            foreach (var raw in text.Split('\n'))
            {
                var line = raw.Trim();
                if (line.Length == 0 || line[0] == '#') continue;
                int i = line.IndexOf('=');
                if (i > 0) kv[line.Substring(0, i).Trim()] = line.Substring(i + 1).Trim();
            }
            var c = new ValkyrConfig();
            Func<string, string, string> s = (k, d) => kv.ContainsKey(k) ? kv[k] : d;
            Func<string, int, int> n = (k, d) => kv.ContainsKey(k) ? int.Parse(kv[k], CultureInfo.InvariantCulture) : d;
            Func<string, bool, bool> b = (k, d) => kv.ContainsKey(k) ? kv[k].ToLowerInvariant() == "true" : d;
            c.BaseUrl = s("base_url", c.BaseUrl);
            c.ApiKey = s("api_key", c.ApiKey);
            c.SigningSecret = s("signing_secret", c.SigningSecret);
            c.MatchId = s("match_id", c.MatchId);
            c.BatchSize = n("batch_size", c.BatchSize);
            c.FlushIntervalMs = n("flush_interval_ms", c.FlushIntervalMs);
            if (kv.ContainsKey("frame_hz")) c.FrameHz = double.Parse(kv["frame_hz"], CultureInfo.InvariantCulture);
            c.MaxEventsPerSecond = n("max_events_per_second", c.MaxEventsPerSecond);
            c.MaxQueue = n("max_queue", c.MaxQueue);
            c.MaxAttempts = n("max_attempts", c.MaxAttempts);
            c.RetryBaseMs = n("retry_base_ms", c.RetryBaseMs);
            c.TimeoutMs = n("timeout_ms", c.TimeoutMs);
            c.PollIntervalMs = n("poll_interval_ms", c.PollIntervalMs);
            c.MinAction = s("min_action", c.MinAction);
            c.Enforce = b("enforce", false);
            c.AllowBan = b("allow_ban", false);
            c.RestrictMinutes = n("restrict_minutes", c.RestrictMinutes);
            c.PingWarnMs = n("ping_warn_ms", c.PingWarnMs);
            return c;
        }

        /// <summary>Loads the file, writing the template first when it does not exist.</summary>
        public static ValkyrConfig Load(string path)
        {
            if (!File.Exists(path))
            {
                var dir = Path.GetDirectoryName(path);
                if (!string.IsNullOrEmpty(dir)) Directory.CreateDirectory(dir);
                File.WriteAllText(path, Template, new UTF8Encoding(false));
            }
            return Parse(File.ReadAllText(path, Encoding.UTF8));
        }
    }

    /// <summary>One verdict. Player is the Valkyr id.</summary>
    public sealed class Verdict
    {
        public ulong Player;
        public string Action = "none";
        public string Reason = "";
        public double Probability;
        public override string ToString() { return Player + " " + Action + " (" + Reason + ")"; }
    }

    public static class Signing
    {
        /// <summary>FNV-1a 64 over UTF-8: the id for account strings.</summary>
        public static ulong Fnv1a64(string text)
        {
            ulong h = 0xcbf29ce484222325UL;
            foreach (var b in Encoding.UTF8.GetBytes(text))
            {
                h ^= b;
                unchecked { h *= 0x100000001b3UL; }
            }
            return h;
        }

        static string Mac(string secret, long tMs, byte[] body)
        {
            using (var h = new HMACSHA256(Encoding.UTF8.GetBytes(secret)))
            {
                var prefix = Encoding.ASCII.GetBytes(tMs.ToString(CultureInfo.InvariantCulture) + ".");
                var all = new byte[prefix.Length + body.Length];
                Buffer.BlockCopy(prefix, 0, all, 0, prefix.Length);
                Buffer.BlockCopy(body, 0, all, prefix.Length, body.Length);
                var d = h.ComputeHash(all);
                var sb = new StringBuilder();
                foreach (var x in d) sb.Append(x.ToString("x2"));
                return sb.ToString();
            }
        }

        public static string SignHeader(string secret, long tMs, byte[] body)
        {
            return "t=" + tMs.ToString(CultureInfo.InvariantCulture) + ",v1=" + Mac(secret, tMs, body);
        }

        public static bool Verify(string secret, string header, byte[] body, long nowMs, long toleranceMs)
        {
            if (header == null) return false;
            long t = 0;
            bool haveT = false;
            var macs = new List<string>();
            foreach (var part in header.Split(','))
            {
                int i = part.IndexOf('=');
                if (i < 0) continue;
                var k = part.Substring(0, i).Trim();
                var v = part.Substring(i + 1).Trim();
                if (k == "t") haveT = long.TryParse(v, out t);
                else if (k == "v1") macs.Add(v.ToLowerInvariant());
            }
            if (!haveT || macs.Count == 0 || Math.Abs(nowMs - t) > toleranceMs) return false;
            var want = Mac(secret, t, body);
            foreach (var m in macs)
            {
                if (m.Length != want.Length) continue;
                int diff = 0;
                for (int i = 0; i < m.Length; i++) diff |= m[i] ^ want[i];
                if (diff == 0) return true;
            }
            return false;
        }
    }

    /// <summary>Tiny JSON writer and parser. Integers parse to ulong, long or double.</summary>
    public static class MiniJson
    {
        public static string Write(object o)
        {
            var sb = new StringBuilder();
            Write(sb, o);
            return sb.ToString();
        }

        static void Write(StringBuilder sb, object o)
        {
            if (o == null) sb.Append("null");
            else if (o is bool) sb.Append((bool)o ? "true" : "false");
            else if (o is string) Str(sb, (string)o);
            else if (o is double) { var d = (double)o; sb.Append(double.IsNaN(d) || double.IsInfinity(d) ? "0" : d.ToString("R", CultureInfo.InvariantCulture)); }
            else if (o is float) sb.Append(((float)o).ToString("R", CultureInfo.InvariantCulture));
            else if (o is IDictionary<string, object>)
            {
                sb.Append('{');
                bool first = true;
                foreach (var e in (IDictionary<string, object>)o)
                {
                    if (!first) sb.Append(',');
                    first = false;
                    Str(sb, e.Key);
                    sb.Append(':');
                    Write(sb, e.Value);
                }
                sb.Append('}');
            }
            else if (o is System.Collections.IEnumerable)
            {
                sb.Append('[');
                bool first = true;
                foreach (var x in (System.Collections.IEnumerable)o)
                {
                    if (!first) sb.Append(',');
                    first = false;
                    Write(sb, x);
                }
                sb.Append(']');
            }
            else if (o is IFormattable) sb.Append(((IFormattable)o).ToString(null, CultureInfo.InvariantCulture));
            else Str(sb, o.ToString());
        }

        static void Str(StringBuilder sb, string s)
        {
            sb.Append('"');
            foreach (var c in s)
            {
                switch (c)
                {
                    case '"': sb.Append("\\\""); break;
                    case '\\': sb.Append("\\\\"); break;
                    case '\n': sb.Append("\\n"); break;
                    case '\r': sb.Append("\\r"); break;
                    case '\t': sb.Append("\\t"); break;
                    default:
                        if (c < 0x20) sb.Append("\\u").Append(((int)c).ToString("x4"));
                        else sb.Append(c);
                        break;
                }
            }
            sb.Append('"');
        }

        public static object Parse(string s)
        {
            int p = 0;
            var v = Value(s, ref p);
            Ws(s, ref p);
            if (p != s.Length) throw new FormatException("trailing data at " + p);
            return v;
        }

        static void Ws(string s, ref int p) { while (p < s.Length && char.IsWhiteSpace(s[p])) p++; }

        static object Value(string s, ref int p)
        {
            Ws(s, ref p);
            if (p >= s.Length) throw new FormatException("unexpected end");
            char c = s[p];
            if (c == '{')
            {
                p++;
                var m = new Dictionary<string, object>();
                Ws(s, ref p);
                if (s[p] == '}') { p++; return m; }
                while (true)
                {
                    Ws(s, ref p);
                    var k = ParseString(s, ref p);
                    Ws(s, ref p);
                    if (s[p++] != ':') throw new FormatException("expected : at " + p);
                    m[k] = Value(s, ref p);
                    Ws(s, ref p);
                    char d = s[p++];
                    if (d == '}') return m;
                    if (d != ',') throw new FormatException("expected , or } at " + p);
                }
            }
            if (c == '[')
            {
                p++;
                var l = new List<object>();
                Ws(s, ref p);
                if (s[p] == ']') { p++; return l; }
                while (true)
                {
                    l.Add(Value(s, ref p));
                    Ws(s, ref p);
                    char d = s[p++];
                    if (d == ']') return l;
                    if (d != ',') throw new FormatException("expected , or ] at " + p);
                }
            }
            if (c == '"') return ParseString(s, ref p);
            if (string.CompareOrdinal(s, p, "true", 0, 4) == 0) { p += 4; return true; }
            if (string.CompareOrdinal(s, p, "false", 0, 5) == 0) { p += 5; return false; }
            if (string.CompareOrdinal(s, p, "null", 0, 4) == 0) { p += 4; return null; }
            int st = p;
            while (p < s.Length && "+-0123456789.eE".IndexOf(s[p]) >= 0) p++;
            var num = s.Substring(st, p - st);
            if (num.Length == 0) throw new FormatException("bad value at " + st);
            ulong u; long l2;
            if (num.IndexOfAny(new[] { '.', 'e', 'E' }) < 0)
            {
                if (ulong.TryParse(num, NumberStyles.None, CultureInfo.InvariantCulture, out u)) return u;
                if (long.TryParse(num, NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture, out l2)) return l2;
            }
            return double.Parse(num, CultureInfo.InvariantCulture);
        }

        static string ParseString(string s, ref int p)
        {
            if (s[p++] != '"') throw new FormatException("expected string at " + p);
            var sb = new StringBuilder();
            while (true)
            {
                char c = s[p++];
                if (c == '"') return sb.ToString();
                if (c == '\\')
                {
                    char e = s[p++];
                    switch (e)
                    {
                        case 'n': sb.Append('\n'); break;
                        case 'r': sb.Append('\r'); break;
                        case 't': sb.Append('\t'); break;
                        case 'b': sb.Append('\b'); break;
                        case 'f': sb.Append('\f'); break;
                        case 'u': sb.Append((char)Convert.ToInt32(s.Substring(p, 4), 16)); p += 4; break;
                        default: sb.Append(e); break;
                    }
                }
                else sb.Append(c);
            }
        }
    }

    /// <summary>
    /// Batches, signs and sends events and polls verdicts on one background thread. Event methods
    /// only touch memory and are safe to call from the game thread. OnVerdict runs on the worker
    /// thread: queue the action back to the game thread before touching game state.
    /// </summary>
    public sealed class ValkyrClient : IDisposable
    {
        static readonly string[] Actions = { "none", "log", "review", "shadow_queue", "kick", "restrict", "ban" };
        public static int Rank(string a) { int i = Array.IndexOf(Actions, a); return i < 0 ? 0 : i; }

        /// <summary>(method, url, headers, body) to (status, text). Replaceable for tests.</summary>
        public delegate KeyValuePair<int, string> Transport(string method, string url, IDictionary<string, string> headers, byte[] body);

        readonly ValkyrConfig cfg;
        readonly Action<string> log;
        readonly Func<long> clock;
        readonly Transport transport;
        readonly object gate = new object();
        readonly List<Dictionary<string, object>> queue = new List<Dictionary<string, object>>();
        readonly Dictionary<ulong, ulong> seq = new Dictionary<ulong, ulong>();
        readonly Dictionary<ulong, long> lastFrame = new Dictionary<ulong, long>();
        readonly Dictionary<ulong, long[]> budget = new Dictionary<ulong, long[]>();
        readonly Dictionary<string, long> counters = new Dictionary<string, long>();
        readonly HashSet<string> seen = new HashSet<string>();
        ulong cursor;
        Timer flushTimer, pollTimer;
        int busy;
        public long Dropped;
        public long Sent;

        /// <summary>Called for every verdict at or above min_action (worker thread).</summary>
        public event Action<Verdict, bool> OnVerdict;

        public ValkyrConfig Config { get { return cfg; } }

        public ValkyrClient(ValkyrConfig cfg, Action<string> log = null, Func<long> clock = null, Transport transport = null)
        {
            this.cfg = cfg;
            this.log = log ?? (s => { });
            this.clock = clock ?? (() => DateTimeOffset.UtcNow.ToUnixTimeMilliseconds());
            this.transport = transport ?? Http;
        }

        public void Start()
        {
            if (flushTimer != null) return;
            flushTimer = new Timer(_ => Tick(true), null, cfg.FlushIntervalMs, cfg.FlushIntervalMs);
            pollTimer = new Timer(_ => Tick(false), null, cfg.PollIntervalMs, cfg.PollIntervalMs);
        }

        void Tick(bool flush)
        {
            if (Interlocked.Exchange(ref busy, 1) == 1) return;
            try { if (flush) Flush(); else Poll(); }
            catch (Exception e) { log("valkyr: " + e.Message); }
            finally { Interlocked.Exchange(ref busy, 0); }
        }

        public void Dispose()
        {
            if (flushTimer != null) { flushTimer.Dispose(); flushTimer = null; }
            if (pollTimer != null) { pollTimer.Dispose(); pollTimer = null; }
            try { Flush(); } catch (Exception e) { log("valkyr: " + e.Message); }
        }

        // ---- events ----

        static Dictionary<string, object> Ev(string type)
        {
            return new Dictionary<string, object> { { "type", type } };
        }

        static Dictionary<string, object> Vec(double x, double y, double z)
        {
            return new Dictionary<string, object> { { "x", x }, { "y", y }, { "z", z } };
        }

        void Push(Dictionary<string, object> e)
        {
            lock (gate)
            {
                if (queue.Count >= cfg.MaxQueue) { queue.RemoveAt(0); Dropped++; }
                queue.Add(e);
            }
        }

        bool Allow(ulong player)
        {
            long sec = clock() / 1000;
            lock (gate)
            {
                long[] b;
                if (!budget.TryGetValue(player, out b) || b[0] != sec) { b = new long[] { sec, 0 }; budget[player] = b; }
                b[1]++;
                return b[1] <= cfg.MaxEventsPerSecond;
            }
        }

        public void Spawn(ulong player, double x, double y, double z, uint team)
        {
            var e = Ev("spawn");
            e["player"] = player; e["server_time_ms"] = clock(); e["position"] = Vec(x, y, z); e["team"] = team;
            Push(e);
        }

        /// <summary>Position tick. Returns false when rate limited.</summary>
        public bool Frame(ulong player, double x, double y, double z, double yaw, double pitch, bool onGround, bool jump)
        {
            long now = clock();
            ulong s;
            lock (gate)
            {
                long last;
                if (lastFrame.TryGetValue(player, out last) && now - last < 1000.0 / cfg.FrameHz) return false;
                lastFrame[player] = now;
                ulong q;
                seq.TryGetValue(player, out q);
                s = q;
                seq[player] = q + 1;
            }
            var e = Ev("frame");
            e["player"] = player; e["seq"] = s; e["client_time_ms"] = now; e["server_time_ms"] = now;
            e["position"] = Vec(x, y, z); e["yaw"] = yaw; e["pitch"] = pitch; e["on_ground"] = onGround; e["jump"] = jump;
            Push(e);
            return true;
        }

        /// <summary>target 0 means none. bone: "head", "body", "limb" or null.</summary>
        public void Shot(ulong player, uint weapon, double yaw, double pitch, ulong target, string bone, uint latencyMs)
        {
            if (!Allow(player)) return;
            long now = clock();
            var e = Ev("shot");
            e["player"] = player; e["server_time_ms"] = now; e["client_time_ms"] = now; e["weapon"] = weapon;
            e["yaw"] = yaw; e["pitch"] = pitch; e["latency_ms"] = latencyMs;
            if (target != 0) e["target"] = target;
            if (bone != null) e["bone"] = bone;
            Push(e);
        }

        public void Ability(ulong player, uint ability)
        {
            if (!Allow(player)) return;
            var e = Ev("ability");
            e["player"] = player; e["server_time_ms"] = clock(); e["ability"] = ability;
            Push(e);
        }

        public void Economy(ulong player, string resource, double delta, double balance, string reason)
        {
            if (!Allow(player)) return;
            var e = Ev("economy");
            e["player"] = player; e["server_time_ms"] = clock(); e["resource"] = resource; e["delta"] = delta;
            e["balance"] = balance; e["reason"] = reason ?? "";
            Push(e);
        }

        void Counter(ulong player, string resource, string reason)
        {
            long n;
            lock (gate)
            {
                var k = player + ":" + resource;
                long c;
                counters.TryGetValue(k, out c);
                n = c + 1;
                counters[k] = n;
            }
            Economy(player, resource, 1, n, reason);
        }

        public void Kill(ulong killer) { Counter(killer, "kills", ""); }
        public void Death(ulong victim) { Counter(victim, "deaths", ""); }
        /// <summary>Only the length is sent, never the text.</summary>
        public void Chat(ulong player, int length) { Counter(player, "chat_messages", "len=" + length); }

        /// <summary>action: "create", "transfer" or "destroy". from and to are 0 for none.</summary>
        public void Item(ulong item, string action, ulong from, ulong to)
        {
            var e = Ev("item");
            e["server_time_ms"] = clock(); e["item"] = item; e["action"] = action;
            if (from != 0) e["from"] = from;
            if (to != 0) e["to"] = to;
            Push(e);
        }

        public void Sound(ulong player, double x, double y, double z, double radius)
        {
            if (!Allow(player)) return;
            var e = Ev("sound");
            e["player"] = player; e["server_time_ms"] = clock(); e["position"] = Vec(x, y, z); e["radius"] = radius;
            Push(e);
        }

        public void Ping(ulong player, int pingMs, double lossPct)
        {
            var sig = new List<string>();
            if (pingMs > cfg.PingWarnMs) sig.Add("high_ping");
            if (lossPct > 5) sig.Add("packet_loss");
            if (sig.Count == 0 || !Allow(player)) return;
            var e = Ev("client");
            e["player"] = player; e["server_time_ms"] = clock(); e["problems"] = new List<string>(); e["signals"] = sig;
            Push(e);
        }

        public void EndMatch()
        {
            var e = Ev("match_end");
            e["server_time_ms"] = clock();
            Push(e);
            Flush();
            var r = Request("POST", "/v1/matches/" + Uri.EscapeDataString(cfg.MatchId) + "/end", Encoding.UTF8.GetBytes("{}"));
            if (r != null) HandleVerdicts(MiniJson.Parse(r));
        }

        // ---- delivery ----

        string Request(string method, string path, byte[] body)
        {
            var h = new Dictionary<string, string>
            {
                { "Authorization", "Bearer " + cfg.ApiKey },
                { "Content-Type", "application/json" },
            };
            if (body != null && cfg.SigningSecret.Length > 0)
                h["Valkyr-Signature"] = Signing.SignHeader(cfg.SigningSecret, clock(), body);
            var url = cfg.BaseUrl.TrimEnd('/') + path;
            int delay = cfg.RetryBaseMs;
            for (int attempt = 1; attempt <= cfg.MaxAttempts; attempt++)
            {
                try
                {
                    var r = transport(method, url, h, body);
                    if (r.Key < 300) return r.Value;
                    if (r.Key != 429 && r.Key < 500) { log("valkyr http " + r.Key + ": " + r.Value); return null; }
                }
                catch (Exception e)
                {
                    if (attempt == cfg.MaxAttempts) log("valkyr request failed: " + e.Message);
                }
                if (attempt < cfg.MaxAttempts) { Thread.Sleep(delay); delay *= 2; }
            }
            return null;
        }

        public void Flush()
        {
            while (true)
            {
                List<Dictionary<string, object>> batch;
                lock (gate)
                {
                    int n = Math.Min(cfg.BatchSize, queue.Count);
                    if (n == 0) return;
                    batch = queue.GetRange(0, n);
                    queue.RemoveRange(0, n);
                }
                var body = MiniJson.Write(new Dictionary<string, object> { { "events", batch } });
                var r = Request("POST", "/v1/matches/" + Uri.EscapeDataString(cfg.MatchId) + "/events", Encoding.UTF8.GetBytes(body));
                if (r == null) { Dropped += batch.Count; continue; }
                Sent += batch.Count;
                HandleVerdicts(MiniJson.Parse(r));
            }
        }

        public void Poll()
        {
            var r = Request("GET", "/v1/actions?since=" + cursor, null);
            if (r == null) return;
            var root = MiniJson.Parse(r) as Dictionary<string, object>;
            if (root == null) return;
            object acts;
            if (root.TryGetValue("actions", out acts))
            {
                var list = acts as List<object>;
                if (list != null)
                    foreach (var a in list)
                    {
                        var am = (Dictionary<string, object>)a;
                        if (am["id"] is ulong && (ulong)am["id"] > cursor) cursor = (ulong)am["id"];
                        object reason;
                        am.TryGetValue("reason", out reason);
                        Dispatch(new Verdict { Player = (ulong)am["player"], Action = (string)am["action"], Reason = reason as string ?? "" });
                    }
            }
            object c;
            if (root.TryGetValue("cursor", out c) && c is ulong && (ulong)c > cursor) cursor = (ulong)c;
        }

        void HandleVerdicts(object root)
        {
            var m = root as Dictionary<string, object>;
            object vs;
            if (m == null || !m.TryGetValue("verdicts", out vs)) return;
            var list = vs as List<object>;
            if (list == null) return;
            foreach (var o in list)
            {
                var vm = (Dictionary<string, object>)o;
                object reason, prob;
                vm.TryGetValue("reason", out reason);
                vm.TryGetValue("probability", out prob);
                Dispatch(new Verdict
                {
                    Player = (ulong)vm["player"],
                    Action = (string)vm["action"],
                    Reason = reason as string ?? "",
                    Probability = prob is double ? (double)prob : 0,
                });
            }
        }

        void Dispatch(Verdict v)
        {
            if (Rank(v.Action) < Rank(cfg.MinAction)) return;
            var key = v.Player + ":" + v.Action + ":" + v.Reason;
            lock (gate)
            {
                if (!seen.Add(key)) return;
                if (seen.Count > 4096) seen.Clear();
            }
            var h = OnVerdict;
            if (h == null) return;
            try { h(v, cfg.Enforce); } catch (Exception e) { log("valkyr verdict handler: " + e.Message); }
        }

        KeyValuePair<int, string> Http(string method, string url, IDictionary<string, string> headers, byte[] body)
        {
            var req = (HttpWebRequest)WebRequest.Create(url);
            req.Method = method;
            req.Timeout = cfg.TimeoutMs;
            req.ReadWriteTimeout = cfg.TimeoutMs;
            foreach (var kv in headers)
            {
                if (kv.Key == "Content-Type") req.ContentType = kv.Value;
                else req.Headers[kv.Key] = kv.Value;
            }
            if (body != null)
            {
                req.ContentLength = body.Length;
                using (var s = req.GetRequestStream()) s.Write(body, 0, body.Length);
            }
            try
            {
                using (var resp = (HttpWebResponse)req.GetResponse())
                using (var rd = new StreamReader(resp.GetResponseStream(), Encoding.UTF8))
                    return new KeyValuePair<int, string>((int)resp.StatusCode, rd.ReadToEnd());
            }
            catch (WebException we)
            {
                var resp = we.Response as HttpWebResponse;
                if (resp == null) throw;
                using (resp)
                using (var rd = new StreamReader(resp.GetResponseStream(), Encoding.UTF8))
                    return new KeyValuePair<int, string>((int)resp.StatusCode, rd.ReadToEnd());
            }
        }
    }
}
