// valkyr bridge for Rust game servers running Oxide/uMod (server side plugin).
//
// UNTESTED EXAMPLE: written from the Oxide documentation, not compiled or
// run. Install as oxide/plugins/ValkyrBridge.cs on the operator's own
// server; Oxide compiles it at load time. Config: oxide/config/ValkyrBridge.json.
//
// Rust (the game) runs on Unity: positions are meters with Y up and the
// yaw of a look rotation is 0 along +Z and 90 along +X, which matches
// valkyr. Unity euler pitch is positive looking down, so it is negated.

using System;
using System.Collections.Generic;
using Newtonsoft.Json;
using Newtonsoft.Json.Linq;
using Oxide.Core.Libraries;
using UnityEngine;

namespace Oxide.Plugins
{
    [Info("Valkyr Bridge", "valkyr contributors", "0.1.0")]
    [Description("Streams server side player state to a valkyr-server and applies its actions")]
    public class ValkyrBridge : RustPlugin
    {
        private class PluginConfig
        {
            public string ServerUrl = "http://127.0.0.1:7420";
            public string ApiKey = "";
            public string MatchIdPrefix = "rust";
            public float FrameIntervalSeconds = 0.1f;
            public float BatchIntervalSeconds = 0.5f;
            public float PollIntervalSeconds = 2f;
            public List<string> KickOnActions = new List<string> { "kick", "restrict", "ban" };
            public string KickMessage = "Removed by the server anti-cheat.";
            // Weapon short prefab name to the id declared in the valkyr-server
            // combat config (weapons[].id). Unknown weapons use 0.
            public Dictionary<string, uint> WeaponIds = new Dictionary<string, uint>
            {
                ["rifle.ak.entity"] = 1, ["lr300.entity"] = 2, ["bolt_rifle.entity"] = 3,
            };
        }

        private PluginConfig config;
        private readonly List<object> queue = new List<object>();
        private readonly Dictionary<ulong, ulong> seq = new Dictionary<ulong, ulong>();
        private string matchId;
        private long cursor;
        private bool sending;
        private bool polling;
        private readonly DateTime start = DateTime.UtcNow;

        protected override void LoadDefaultConfig() => config = new PluginConfig();
        protected override void LoadConfig()
        {
            base.LoadConfig();
            config = Config.ReadObject<PluginConfig>() ?? new PluginConfig();
            SaveConfig();
        }
        protected override void SaveConfig() => Config.WriteObject(config);

        private ulong NowMs() => (ulong)(DateTime.UtcNow - start).TotalMilliseconds;

        private static object Vec(Vector3 v) => new { x = v.x, y = v.y, z = v.z };

        private static double Wrap(double a)
        {
            a %= 360.0;
            if (a > 180.0) a -= 360.0;
            if (a <= -180.0) a += 360.0;
            return a;
        }

        private void OnServerInitialized()
        {
            matchId = config.MatchIdPrefix + "-" + DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            timer.Every(config.FrameIntervalSeconds, CollectFrames);
            timer.Every(config.BatchIntervalSeconds, Flush);
            timer.Every(config.PollIntervalSeconds, Poll);
        }

        private void CollectFrames()
        {
            ulong now = NowMs();
            foreach (var p in BasePlayer.activePlayerList)
            {
                if (p == null || p.IsDead() || p.IsSleeping()) continue;
                // Look direction of the server side eyes (verify for your Oxide version).
                Vector3 euler = p.eyes.rotation.eulerAngles;
                ulong n;
                seq.TryGetValue(p.userID, out n);
                seq[p.userID] = ++n;
                queue.Add(new
                {
                    type = "frame", player = (ulong)p.userID, seq = n,
                    client_time_ms = now, server_time_ms = now,
                    position = Vec(p.transform.position),
                    yaw = Wrap(euler.y), pitch = -Wrap(euler.x),
                    on_ground = p.IsOnGround(), jump = false,
                });
            }
        }

        private void OnPlayerRespawned(BasePlayer p) => QueueSpawn(p);
        private void OnPlayerConnected(BasePlayer p) => QueueSpawn(p);

        private void QueueSpawn(BasePlayer p)
        {
            seq[p.userID] = 0;
            queue.Add(new
            {
                type = "spawn", player = (ulong)p.userID, server_time_ms = NowMs(),
                position = Vec(p.transform.position), team = (uint)p.currentTeam,
            });
        }

        private void OnPlayerAttack(BasePlayer attacker, HitInfo info)
        {
            if (attacker == null || info == null || attacker.IsNpc) return;
            Vector3 euler = attacker.eyes.rotation.eulerAngles;
            var victim = info.HitEntity as BasePlayer;
            string bone = null;
            if (victim != null && info.boneArea != (HitArea)0)
            {
                bone = info.boneArea == HitArea.Head ? "head"
                    : (info.boneArea == HitArea.Chest || info.boneArea == HitArea.Stomach) ? "body" : "limb";
            }
            var shot = new Dictionary<string, object>
            {
                ["type"] = "shot", ["player"] = (ulong)attacker.userID,
                ["client_time_ms"] = NowMs(), ["server_time_ms"] = NowMs(),
                ["weapon"] = WeaponId(info),
                ["yaw"] = Wrap(euler.y), ["pitch"] = -Wrap(euler.x),
            };
            if (victim != null && !victim.IsNpc) shot["target"] = (ulong)victim.userID;
            if (bone != null) shot["bone"] = bone;
            queue.Add(shot);
        }

        private uint WeaponId(HitInfo info)
        {
            uint id;
            string name = info.Weapon != null ? info.Weapon.ShortPrefabName : null;
            return name != null && config.WeaponIds.TryGetValue(name, out id) ? id : 0u;
        }

        private Dictionary<string, string> Headers() => new Dictionary<string, string>
        {
            ["Content-Type"] = "application/json",
            ["Authorization"] = "Bearer " + config.ApiKey,
        };

        private void Flush()
        {
            if (sending || queue.Count == 0) return;
            var batch = queue.GetRange(0, Math.Min(queue.Count, 5000));
            queue.RemoveRange(0, batch.Count);
            sending = true;
            string url = config.ServerUrl.TrimEnd('/') + "/v1/matches/" + Uri.EscapeDataString(matchId) + "/events";
            webrequest.Enqueue(url, JsonConvert.SerializeObject(new { events = batch }), (code, body) =>
            {
                sending = false;
                if (code != 200) PrintWarning($"valkyr: events rejected ({code}): {body}");
            }, this, RequestMethod.POST, Headers());
        }

        private void Poll()
        {
            if (polling) return;
            polling = true;
            string url = config.ServerUrl.TrimEnd('/') + "/v1/actions?since=" + cursor + "&limit=100";
            webrequest.Enqueue(url, null, (code, body) =>
            {
                polling = false;
                if (code != 200 || string.IsNullOrEmpty(body)) return;
                var root = JObject.Parse(body);
                foreach (var a in root["actions"] ?? new JArray())
                {
                    if ((string)a["match_id"] != matchId) continue;
                    if (!config.KickOnActions.Contains((string)a["action"])) continue;
                    var p = BasePlayer.FindByID((ulong)a["player"]);
                    if (p != null) p.Kick(config.KickMessage);
                }
                if (root["cursor"] != null && root["cursor"].Type == JTokenType.Integer) cursor = (long)root["cursor"];
            }, this, RequestMethod.GET, Headers());
        }

        private void Unload()
        {
            string url = config.ServerUrl.TrimEnd('/') + "/v1/matches/" + Uri.EscapeDataString(matchId) + "/end";
            webrequest.Enqueue(url, "{}", (code, body) => { }, this, RequestMethod.POST, Headers());
        }
    }
}
