using System.Collections.Concurrent;
using System.IO;
using BepInEx;
using UnityEngine;
using Valkyr;

namespace ValkyrValheim
{
    /// <summary>Install on the dedicated server only (BepInEx/plugins). The server knows each peer's reference
    /// position, not its aim, so this integration sends position ticks, joins and ping; yaw and pitch are 0.</summary>
    [BepInPlugin("dev.valkyr.server", "Valkyr", "0.1.0")]
    public class ValkyrPlugin : BaseUnityPlugin
    {
        ValkyrClient client;
        readonly ConcurrentQueue<Verdict> verdicts = new ConcurrentQueue<Verdict>();
        float acc;
        readonly System.Collections.Generic.HashSet<ulong> known = new System.Collections.Generic.HashSet<ulong>();

        static ulong Id(ZNetPeer p) { return Signing.Fnv1a64(p.m_socket.GetHostName()); } // SteamID64 string on Steam servers

        void Awake()
        {
            if (!ZNet.instance || !ZNet.instance.IsServer()) { /* clients never run this */ }
            string path = Path.Combine(Paths.ConfigPath, "valkyr.cfg");
            if (!File.Exists(path)) File.WriteAllText(path, ValkyrConfig.Template);
            client = new ValkyrClient(ValkyrConfig.Load(path), s => Logger.LogInfo(s));
            client.OnVerdict += (v, enforce) => verdicts.Enqueue(v);
            client.Start();
        }

        void Update()
        {
            if (ZNet.instance == null || !ZNet.instance.IsServer()) return;
            acc += Time.deltaTime;
            if (acc >= 1.0f / (float)client.Config.FrameHz)
            {
                acc = 0;
                foreach (ZNetPeer peer in ZNet.instance.GetPeers())
                {
                    if (peer == null || peer.m_socket == null) continue;
                    ulong id = Id(peer);
                    Vector3 p = peer.m_refPos;
                    if (known.Add(id)) client.Spawn(id, p.x, p.y, p.z, 0);
                    client.Frame(id, p.x, p.y, p.z, 0, 0, true, false);
                }
            }
            Verdict v;
            while (verdicts.TryDequeue(out v)) Apply(v);
        }

        void Apply(Verdict v)
        {
            foreach (ZNetPeer peer in ZNet.instance.GetPeers())
            {
                if (peer == null || peer.m_socket == null || Id(peer) != v.Player) continue;
                Logger.LogInfo("verdict " + v.Action + " for " + peer.m_playerName + ": " + v.Reason);
                if (!client.Config.Enforce) return;
                if (v.Action == "ban" && client.Config.AllowBan) ZNet.instance.Ban(peer.m_socket.GetHostName());
                if (v.Action == "kick" || v.Action == "restrict" || v.Action == "ban") ZNet.instance.Disconnect(peer);
            }
        }

        void OnDestroy() { if (client != null) { client.EndMatch(); client.Dispose(); } }
    }
}
