// valkyr bridge for CounterStrikeSharp.
//
// Runs inside the operator's own CS2 dedicated server (community or private
// server) as a CounterStrikeSharp plugin. It only reads game state that the
// server already owns (player pawns, game events) and sends it to a
// valkyr-server the operator runs. It never touches players' machines and
// does not interact with VAC or any other anti-cheat.
//
// UNTESTED EXAMPLE: written against the CounterStrikeSharp API as
// documented, but not compiled here (no .NET SDK or CounterStrikeSharp
// package available). API names marked "verify" are the ones the author is
// least sure about.

using System.Collections.Concurrent;
using System.Diagnostics;
using System.Net.Http.Headers;
using System.Text;
using System.Text.Json;
using System.Text.Json.Serialization;
using CounterStrikeSharp.API;
using CounterStrikeSharp.API.Core;
using CounterStrikeSharp.API.Core.Attributes.Registration;
using CounterStrikeSharp.API.Modules.Admin;
using CounterStrikeSharp.API.Modules.Timers;
using Microsoft.Extensions.Logging;

namespace Valkyr.CS2;

/// <summary>Plugin configuration, stored by CounterStrikeSharp in
/// configs/plugins/ValkyrCS2/ValkyrCS2.json.</summary>
public class ValkyrConfig : BasePluginConfig
{
    [JsonPropertyName("ServerUrl")] public string ServerUrl { get; set; } = "http://127.0.0.1:7420";
    [JsonPropertyName("ApiKey")] public string ApiKey { get; set; } = "";
    [JsonPropertyName("MatchIdPrefix")] public string MatchIdPrefix { get; set; } = "cs2";
    [JsonPropertyName("BatchIntervalSeconds")] public float BatchIntervalSeconds { get; set; } = 0.25f;
    [JsonPropertyName("PollIntervalSeconds")] public float PollIntervalSeconds { get; set; } = 2.0f;
    [JsonPropertyName("FrameEveryNTicks")] public int FrameEveryNTicks { get; set; } = 2;
    [JsonPropertyName("FootstepRadiusMeters")] public double FootstepRadiusMeters { get; set; } = 25.0;
    [JsonPropertyName("GunshotRadiusMeters")] public double GunshotRadiusMeters { get; set; } = 60.0;
    [JsonPropertyName("KickOnActions")] public List<string> KickOnActions { get; set; } = new() { "kick", "restrict", "ban" };
    [JsonPropertyName("NotifyAdminsOnActions")] public List<string> NotifyAdminsOnActions { get; set; } = new() { "review", "shadow_queue", "kick", "restrict", "ban" };
    [JsonPropertyName("AdminPermission")] public string AdminPermission { get; set; } = "@css/generic";
    /// <summary>Weapon class name to the numeric id declared in the
    /// valkyr-server combat config (weapons[].id). Unknown weapons use 0.</summary>
    [JsonPropertyName("WeaponIds")] public Dictionary<string, uint> WeaponIds { get; set; } = new()
    {
        ["weapon_ak47"] = 1, ["weapon_m4a1"] = 2, ["weapon_m4a1_silencer"] = 3, ["weapon_awp"] = 4,
        ["weapon_deagle"] = 5, ["weapon_glock"] = 6, ["weapon_usp_silencer"] = 7, ["weapon_hkp2000"] = 8,
        ["weapon_ssg08"] = 9, ["weapon_famas"] = 10, ["weapon_galilar"] = 11, ["weapon_mp9"] = 12,
        ["weapon_mac10"] = 13, ["weapon_p250"] = 14, ["weapon_tec9"] = 15, ["weapon_fiveseven"] = 16,
    };
}

public class ValkyrPlugin : BasePlugin, IPluginConfig<ValkyrConfig>
{
    public override string ModuleName => "valkyr bridge";
    public override string ModuleVersion => "0.1.0";
    public override string ModuleAuthor => "valkyr contributors";
    public override string ModuleDescription => "Streams server side player state to a valkyr-server and applies its actions";

    public ValkyrConfig Config { get; set; } = new();

    private static readonly HttpClient Http = new() { Timeout = TimeSpan.FromSeconds(5) };
    private readonly Stopwatch _clock = Stopwatch.StartNew();
    private readonly ConcurrentQueue<object> _events = new();
    private readonly ConcurrentQueue<JsonElement> _actions = new();
    private readonly Dictionary<ulong, ulong> _seq = new();
    private readonly HashSet<ulong> _jumped = new();
    // Shots fired this tick per shooter; player_hurt in the same tick fills
    // in target and bone, the next tick moves them to the send queue.
    private readonly Dictionary<ulong, List<Dictionary<string, object?>>> _pendingShots = new();
    private string _matchId = "";
    private long _cursor;
    private int _sending;
    private int _polling;
    private int _tick;

    public void OnConfigParsed(ValkyrConfig config)
    {
        Config = config;
    }

    public override void Load(bool hotReload)
    {
        NewMatch(Server.MapName);
        RegisterListener<Listeners.OnTick>(OnTick);
        RegisterListener<Listeners.OnMapStart>(map => NewMatch(map));
        // Each game server sharing one valkyr-server needs its own
        // MatchIdPrefix, because actions are filtered by it.
        RegisterListener<Listeners.OnMapEnd>(() => _ = EndMatchAsync(_matchId));
        AddTimer(Config.BatchIntervalSeconds, () => _ = FlushAsync(), TimerFlags.REPEAT);
        AddTimer(Config.PollIntervalSeconds, () => _ = PollAsync(), TimerFlags.REPEAT);
    }

    private ulong NowMs() => (ulong)_clock.ElapsedMilliseconds;

    private void NewMatch(string map)
    {
        _matchId = $"{Config.MatchIdPrefix}-{map}-{DateTimeOffset.UtcNow.ToUnixTimeSeconds()}";
        _seq.Clear();
        Logger.LogInformation("valkyr match id {MatchId}", _matchId);
    }

    private static bool IsHuman(CCSPlayerController? p) =>
        p != null && p.IsValid && !p.IsBot && !p.IsHLTV && p.SteamID != 0;

    private static object Vec(double[] v) => new { x = v[0], y = v[1], z = v[2] };

    // ---------------------------------------------------------------- tick

    private void OnTick()
    {
        // Apply polled actions on the game thread.
        while (_actions.TryDequeue(out var a))
        {
            ApplyAction(a);
        }

        // Shots from the previous tick are complete now.
        foreach (var list in _pendingShots.Values)
        {
            foreach (var shot in list) _events.Enqueue(shot);
        }
        _pendingShots.Clear();

        if (++_tick % Math.Max(1, Config.FrameEveryNTicks) != 0) return;
        ulong now = NowMs();
        foreach (var p in Utilities.GetPlayers())
        {
            if (!IsHuman(p) || !p.PawnIsAlive) continue;
            var pawn = p.PlayerPawn.Value;
            if (pawn == null || pawn.AbsOrigin == null) continue;
            var o = pawn.AbsOrigin;
            var eye = pawn.EyeAngles; // QAngle: X pitch, Y yaw (verify)
            ulong id = p.SteamID;
            _seq[id] = _seq.TryGetValue(id, out var s) ? s + 1 : 1;
            bool onGround = (pawn.Flags & 1u) != 0; // FL_ONGROUND is bit 0 in Source (verify)
            bool jumped = _jumped.Remove(id);
            _events.Enqueue(new
            {
                type = "frame",
                player = id,
                seq = _seq[id],
                // CS2 does not expose the client clock to plugins; the
                // server time stands in, which disables client clock checks.
                client_time_ms = now,
                server_time_ms = now,
                position = Vec(Units.Position(o.X, o.Y, o.Z)),
                yaw = Units.Yaw(eye.Y),
                pitch = Units.Pitch(eye.X),
                on_ground = onGround,
                jump = jumped,
            });
        }
    }

    // -------------------------------------------------------------- events

    [GameEventHandler]
    public HookResult OnPlayerSpawn(EventPlayerSpawn ev, GameEventInfo info)
    {
        var p = ev.Userid;
        if (IsHuman(p))
        {
            // The pawn is placed after the event: read it next frame.
            Server.NextFrame(() => QueueSpawn(p!));
        }
        return HookResult.Continue;
    }

    [GameEventHandler]
    public HookResult OnRoundStart(EventRoundStart ev, GameEventInfo info)
    {
        // Players are moved to spawn points: reset movement history.
        Server.NextFrame(() =>
        {
            foreach (var p in Utilities.GetPlayers())
            {
                if (IsHuman(p) && p.PawnIsAlive) QueueSpawn(p);
            }
        });
        return HookResult.Continue;
    }

    private void QueueSpawn(CCSPlayerController p)
    {
        if (!p.IsValid) return;
        var o = p.PlayerPawn.Value?.AbsOrigin;
        if (o == null) return;
        _seq[p.SteamID] = 0;
        _events.Enqueue(new
        {
            type = "spawn",
            player = p.SteamID,
            server_time_ms = NowMs(),
            position = Vec(Units.Position(o.X, o.Y, o.Z)),
            team = (uint)p.TeamNum,
        });
    }

    [GameEventHandler]
    public HookResult OnPlayerJump(EventPlayerJump ev, GameEventInfo info)
    {
        if (IsHuman(ev.Userid)) _jumped.Add(ev.Userid!.SteamID);
        return HookResult.Continue;
    }

    [GameEventHandler]
    public HookResult OnWeaponFire(EventWeaponFire ev, GameEventInfo info)
    {
        var p = ev.Userid;
        if (!IsHuman(p)) return HookResult.Continue;
        var pawn = p!.PlayerPawn.Value;
        if (pawn == null) return HookResult.Continue;
        ulong now = NowMs();
        var eye = pawn.EyeAngles;
        Config.WeaponIds.TryGetValue(ev.Weapon ?? "", out var weaponId);
        var shot = new Dictionary<string, object?>
        {
            ["type"] = "shot",
            ["player"] = p.SteamID,
            ["client_time_ms"] = now,
            ["server_time_ms"] = now,
            ["weapon"] = weaponId,
            ["yaw"] = Units.Yaw(eye.Y),
            ["pitch"] = Units.Pitch(eye.X),
            // Latency from the engine's own measurement (verify the name).
            ["latency_ms"] = (uint)(p.Ping / 2),
        };
        if (!_pendingShots.TryGetValue(p.SteamID, out var list))
        {
            list = new List<Dictionary<string, object?>>();
            _pendingShots[p.SteamID] = list;
        }
        list.Add(shot);

        if (!ev.Silenced && pawn.AbsOrigin != null)
        {
            var o = pawn.AbsOrigin;
            _events.Enqueue(new
            {
                type = "sound",
                player = p.SteamID,
                server_time_ms = now,
                position = Vec(Units.Position(o.X, o.Y, o.Z)),
                radius = Config.GunshotRadiusMeters,
            });
        }
        return HookResult.Continue;
    }

    [GameEventHandler]
    public HookResult OnPlayerHurt(EventPlayerHurt ev, GameEventInfo info)
    {
        var attacker = ev.Attacker;
        var victim = ev.Userid;
        // Only humans get frames, so only hits on humans can be validated.
        if (!IsHuman(attacker) || !IsHuman(victim)) return HookResult.Continue;
        if (!_pendingShots.TryGetValue(attacker!.SteamID, out var list)) return HookResult.Continue;
        // Attach the hit to the newest shot of this tick that has no target
        // yet (grenade and fire damage have no shot and are ignored).
        for (int i = list.Count - 1; i >= 0; i--)
        {
            if (list[i].ContainsKey("target")) continue;
            list[i]["target"] = victim!.SteamID;
            var bone = Units.Bone(ev.Hitgroup);
            if (bone != null) list[i]["bone"] = bone;
            break;
        }
        return HookResult.Continue;
    }

    [GameEventHandler]
    public HookResult OnFootstep(EventPlayerFootstep ev, GameEventInfo info)
    {
        var p = ev.Userid;
        var o = IsHuman(p) ? p!.PlayerPawn.Value?.AbsOrigin : null;
        if (o == null) return HookResult.Continue;
        _events.Enqueue(new
        {
            type = "sound",
            player = p!.SteamID,
            server_time_ms = NowMs(),
            position = Vec(Units.Position(o.X, o.Y, o.Z)),
            radius = Config.FootstepRadiusMeters,
        });
        return HookResult.Continue;
    }

    // ---------------------------------------------------------------- http

    private HttpRequestMessage Request(HttpMethod method, string path, string? json = null)
    {
        var req = new HttpRequestMessage(method, Config.ServerUrl.TrimEnd('/') + path);
        req.Headers.Authorization = new AuthenticationHeaderValue("Bearer", Config.ApiKey);
        if (json != null) req.Content = new StringContent(json, Encoding.UTF8, "application/json");
        return req;
    }

    private async Task FlushAsync()
    {
        if (_events.IsEmpty || Interlocked.Exchange(ref _sending, 1) == 1) return;
        try
        {
            var batch = new List<object>();
            while (batch.Count < 5000 && _events.TryDequeue(out var e)) batch.Add(e);
            var json = JsonSerializer.Serialize(new { events = batch });
            var path = $"/v1/matches/{Uri.EscapeDataString(_matchId)}/events";
            using var res = await Http.SendAsync(Request(HttpMethod.Post, path, json));
            if (!res.IsSuccessStatusCode)
            {
                Logger.LogWarning("valkyr: events rejected with HTTP {Status}", (int)res.StatusCode);
            }
        }
        catch (Exception e)
        {
            Logger.LogWarning("valkyr: sending events failed: {Message}", e.Message);
        }
        finally
        {
            Interlocked.Exchange(ref _sending, 0);
        }
    }

    private async Task PollAsync()
    {
        if (Interlocked.Exchange(ref _polling, 1) == 1) return;
        try
        {
            using var res = await Http.SendAsync(Request(HttpMethod.Get, $"/v1/actions?since={_cursor}&limit=100"));
            if (!res.IsSuccessStatusCode) return;
            using var doc = JsonDocument.Parse(await res.Content.ReadAsStringAsync());
            foreach (var a in doc.RootElement.GetProperty("actions").EnumerateArray())
            {
                _actions.Enqueue(a.Clone());
            }
            if (doc.RootElement.TryGetProperty("cursor", out var c) && c.ValueKind == JsonValueKind.Number)
            {
                _cursor = c.GetInt64();
            }
        }
        catch (Exception e)
        {
            Logger.LogWarning("valkyr: polling actions failed: {Message}", e.Message);
        }
        finally
        {
            Interlocked.Exchange(ref _polling, 0);
        }
    }

    private async Task EndMatchAsync(string matchId)
    {
        await FlushAsync();
        try
        {
            using var res = await Http.SendAsync(Request(HttpMethod.Post, $"/v1/matches/{Uri.EscapeDataString(matchId)}/end", "{}"));
        }
        catch (Exception e)
        {
            Logger.LogWarning("valkyr: ending match failed: {Message}", e.Message);
        }
    }

    // ------------------------------------------------------------- actions

    private void ApplyAction(JsonElement a)
    {
        string action = a.TryGetProperty("action", out var act) ? act.GetString() ?? "" : "";
        string reason = a.TryGetProperty("reason", out var r) ? r.GetString() ?? "" : "";
        string match = a.TryGetProperty("match_id", out var m) ? m.GetString() ?? "" : "";
        if (!a.TryGetProperty("player", out var pl) || !pl.TryGetUInt64(out var steamId)) return;
        // The action queue is shared by every match on the valkyr server.
        if (match.Length > 0 && !match.StartsWith(Config.MatchIdPrefix + "-")) return;

        var target = Utilities.GetPlayers().FirstOrDefault(p => IsHuman(p) && p.SteamID == steamId);
        if (target == null) return;

        if (Config.NotifyAdminsOnActions.Contains(action))
        {
            string msg = $" [valkyr] {target.PlayerName} ({steamId}): {action}. {reason}";
            foreach (var admin in Utilities.GetPlayers())
            {
                if (IsHuman(admin) && AdminManager.PlayerHasPermissions(admin, Config.AdminPermission))
                {
                    admin.PrintToChat(msg);
                }
            }
            Logger.LogInformation("valkyr action {Action} for {SteamId}: {Reason}", action, steamId, reason);
        }
        if (Config.KickOnActions.Contains(action))
        {
            // kickid takes the user id; the reason is shown to the player.
            Server.ExecuteCommand($"kickid {target.UserId} \"Removed by server anti-cheat review\"");
        }
    }
}
