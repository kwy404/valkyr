using System;
using System.Collections.Concurrent;
using System.IO;
using Valkyr;

namespace ValkyrMod
{
    /// <summary>7 Days to Die dedicated server code mod (A21 and later, ModEvents API). Put the folder in Mods/.
    /// A server-only code mod needs no client download. Check the game's current terms for hosted-server mods.</summary>
    public class ValkyrMod : IModApi
    {
        static ValkyrClient client;
        static readonly ConcurrentQueue<Verdict> verdicts = new ConcurrentQueue<Verdict>();
        static int tick;

        static ulong Id(ClientInfo c) { return Signing.Fnv1a64(c.PlatformId != null ? c.PlatformId.CombinedString : c.playerName); }

        public void InitMod(Mod modInstance)
        {
            string path = Path.Combine(modInstance.Path, "valkyr.cfg");
            if (!File.Exists(path)) File.WriteAllText(path, ValkyrConfig.Template);
            client = new ValkyrClient(ValkyrConfig.Load(path), s => Log.Out("[Valkyr] " + s));
            client.OnVerdict += (v, enforce) => verdicts.Enqueue(v);
            client.Start();
            ModEvents.PlayerSpawnedInWorld.RegisterHandler(OnSpawn);
            ModEvents.ChatMessage.RegisterHandler(OnChat);
            ModEvents.EntityKilled.RegisterHandler(OnKilled);
            ModEvents.GameUpdate.RegisterHandler(OnUpdate);
            ModEvents.GameShutdown.RegisterHandler(OnShutdown);
        }

        static void OnSpawn(ref ModEvents.SPlayerSpawnedInWorldData d)
        {
            if (d.ClientInfo == null) return;
            client.Spawn(Id(d.ClientInfo), d.Position.x, d.Position.y, d.Position.z, 0);
        }

        static bool OnChat(ref ModEvents.SChatMessageData d)
        {
            if (d.ClientInfo != null && d.Message != null && !d.Message.StartsWith("/")) client.Chat(Id(d.ClientInfo), d.Message.Length);
            return true;
        }

        static void OnKilled(ref ModEvents.SEntityKilledData d)
        {
            var victim = d.KilledEntitiy as EntityPlayer;
            var killer = d.KillingEntity as EntityPlayer;
            if (victim != null) { var c = ConnectionManager.Instance.Clients.ForEntityId(victim.entityId); if (c != null) client.Death(Id(c)); }
            if (killer != null) { var c = ConnectionManager.Instance.Clients.ForEntityId(killer.entityId); if (c != null) client.Kill(Id(c)); }
        }

        static void OnUpdate(ref ModEvents.SGameUpdateData d)
        {
            if (client == null) return;
            int every = Math.Max(1, (int)Math.Round(30.0 / Math.Max(1.0, client.Config.FrameHz)));
            if (++tick % every == 0)
            {
                foreach (ClientInfo c in ConnectionManager.Instance.Clients.List)
                {
                    EntityPlayer p;
                    if (c.entityId < 0 || !GameManager.Instance.World.Players.dict.TryGetValue(c.entityId, out p)) continue;
                    client.Frame(Id(c), p.position.x, p.position.y, p.position.z, p.rotation.y, p.rotation.x, p.onGround, false);
                }
            }
            Verdict v;
            while (verdicts.TryDequeue(out v)) Apply(v);
        }

        static void Apply(Verdict v)
        {
            foreach (ClientInfo c in ConnectionManager.Instance.Clients.List)
            {
                if (Id(c) != v.Player) continue;
                Log.Out("[Valkyr] verdict " + v.Action + " for " + c.playerName + ": " + v.Reason);
                if (!client.Config.Enforce) return;
                string cmd = null;
                if (v.Action == "ban" && client.Config.AllowBan) cmd = "ban add " + c.entityId + " 10 years \"valkyr\"";
                else if (v.Action == "restrict") cmd = "ban add " + c.entityId + " " + client.Config.RestrictMinutes + " minutes \"valkyr\"";
                else if (v.Action == "kick" || v.Action == "ban") cmd = "kick " + c.entityId + " \"Removed by the anti-cheat system\"";
                if (cmd != null) SdtdConsole.Instance.ExecuteSync(cmd, null);
            }
        }

        static void OnShutdown(ref ModEvents.SGameShutdownData d) { if (client != null) { client.EndMatch(); client.Dispose(); } }
    }
}
