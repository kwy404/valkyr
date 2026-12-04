using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.IO;
using Sandbox.Engine.Multiplayer;
using Sandbox.ModAPI;
using Torch;
using Torch.API;
using Valkyr;
using VRage.Game.ModAPI;
using VRageMath;

namespace ValkyrTorch
{
    /// <summary>Torch server plugin. Sends position ticks and joins from the dedicated server.</summary>
    public class ValkyrPlugin : TorchPluginBase
    {
        ValkyrClient client;
        readonly ConcurrentQueue<Verdict> verdicts = new ConcurrentQueue<Verdict>();
        readonly HashSet<ulong> known = new HashSet<ulong>();
        int tick;

        public override void Init(ITorchBase torch)
        {
            base.Init(torch);
            string path = Path.Combine(StoragePath, "valkyr.cfg");
            if (!File.Exists(path)) File.WriteAllText(path, ValkyrConfig.Template);
            client = new ValkyrClient(ValkyrConfig.Load(path), s => Console.WriteLine("[Valkyr] " + s));
            client.OnVerdict += (v, enforce) => verdicts.Enqueue(v);
            client.Start();
        }

        public override void Update()
        {
            if (client == null || MyAPIGateway.Players == null) return;
            int every = Math.Max(1, (int)Math.Round(60.0 / Math.Max(1.0, client.Config.FrameHz)));
            if (++tick % every == 0)
            {
                var players = new List<IMyPlayer>();
                MyAPIGateway.Players.GetPlayers(players);
                foreach (IMyPlayer p in players)
                {
                    if (p.IsBot) continue;
                    Vector3D v = p.GetPosition();
                    if (known.Add(p.SteamUserId)) client.Spawn(p.SteamUserId, v.X, v.Y, v.Z, 0);
                    // Units are metres. There is no ground in space, so on_ground is sent as false.
                    client.Frame(p.SteamUserId, v.X, v.Y, v.Z, 0, 0, false, false);
                }
            }
            Verdict d;
            while (verdicts.TryDequeue(out d)) Apply(d);
        }

        void Apply(Verdict v)
        {
            Console.WriteLine("[Valkyr] verdict " + v.Action + " for " + v.Player + ": " + v.Reason);
            if (!client.Config.Enforce) return;
            if (v.Action == "ban" && client.Config.AllowBan) MyMultiplayer.Static.BanClient(v.Player, true);
            if (v.Action == "kick" || v.Action == "restrict" || v.Action == "ban") MyMultiplayer.Static.KickClient(v.Player);
        }

        public override void Dispose()
        {
            if (client != null) { client.EndMatch(); client.Dispose(); }
            base.Dispose();
        }
    }
}
