using System;
using System.Collections.Concurrent;
using System.IO;
using System.Threading.Tasks;
using Cysharp.Threading.Tasks;
using OpenMod.API.Plugins;
using Steamworks;
using OpenMod.Unturned.Plugins;
using SDG.Unturned;
using UnityEngine;
using Valkyr;

[assembly: PluginMetadata("Valkyr", Author = "kwy404", DisplayName = "Valkyr", Description = "Streams server events to Valkyr and applies verdicts")]

namespace ValkyrUnturned
{
    /// <summary>OpenMod plugin for dedicated Unturned servers. Uses the SDG server API only.</summary>
    public class ValkyrPlugin : OpenModUnturnedPlugin
    {
        ValkyrClient client;
        readonly ConcurrentQueue<Verdict> verdicts = new ConcurrentQueue<Verdict>();
        System.Threading.Timer tick;

        public ValkyrPlugin(IServiceProvider sp) : base(sp) { }

        static ulong Id(SteamPlayer p) { return p.playerID.steamID.m_SteamID; }

        protected override Task OnLoadAsync()
        {
            string path = Path.Combine(WorkingDirectory, "valkyr.cfg");
            Directory.CreateDirectory(WorkingDirectory);
            if (!File.Exists(path)) File.WriteAllText(path, ValkyrConfig.Template);
            client = new ValkyrClient(ValkyrConfig.Load(path), s => Console.WriteLine("[Valkyr] " + s));
            client.OnVerdict += (v, enforce) => verdicts.Enqueue(v);
            client.Start();
            Provider.onEnemyConnected += OnJoin;
            ChatManager.onChatted += OnChat;
            PlayerLife.onPlayerDied += OnDied;
            int ms = (int)(1000.0 / Math.Max(1.0, client.Config.FrameHz));
            // The timer thread only schedules; UniTask hops to the Unity main thread.
            tick = new System.Threading.Timer(_ => RunOnMain(Tick), null, ms, ms);
            return Task.CompletedTask;
        }

        async void RunOnMain(Action a) { await UniTask.SwitchToMainThread(); a(); }

        void OnJoin(SteamPlayer p) { Vector3 v = p.player.transform.position; client.Spawn(Id(p), v.x, v.y, v.z, 0); }

        void OnChat(SteamPlayer p, EChatMode mode, ref Color color, ref bool rich, string text, ref bool visible)
        {
            if (p != null && !text.StartsWith("/")) client.Chat(Id(p), text.Length);
        }

        void OnDied(PlayerLife life, EDeathCause cause, ELimb limb, CSteamID killer)
        {
            SteamPlayer sp = life.player.channel.owner;
            client.Death(Id(sp));
            if (killer != CSteamID.Nil && killer != sp.playerID.steamID) client.Kill(killer.m_SteamID);
        }

        void Tick()
        {
            foreach (SteamPlayer sp in Provider.clients)
            {
                Vector3 v = sp.player.transform.position;
                client.Frame(Id(sp), v.x, v.y, v.z, sp.player.look.yaw, sp.player.look.pitch, sp.player.movement.isGrounded, false);
                client.Ping(Id(sp), (int)(sp.ping * 1000), 0);
            }
            Verdict d;
            while (verdicts.TryDequeue(out d)) Apply(d);
        }

        void Apply(Verdict v)
        {
            foreach (SteamPlayer sp in Provider.clients)
            {
                if (Id(sp) != v.Player) continue;
                Console.WriteLine("[Valkyr] verdict " + v.Action + " for " + sp.playerID.characterName + ": " + v.Reason);
                if (!client.Config.Enforce) return;
                if (v.Action == "ban" && client.Config.AllowBan) Provider.requestBanPlayer(CSteamID.Nil, sp.playerID.steamID, 0, "valkyr", SteamBlacklist.PERMANENT);
                else if (v.Action == "restrict") Provider.requestBanPlayer(CSteamID.Nil, sp.playerID.steamID, 0, "valkyr restrict", (uint)(client.Config.RestrictMinutes * 60));
                if (v.Action == "kick" || v.Action == "restrict" || v.Action == "ban") Provider.kick(sp.playerID.steamID, "Removed by the anti-cheat system");
            }
        }

        protected override Task OnUnloadAsync()
        {
            Provider.onEnemyConnected -= OnJoin;
            ChatManager.onChatted -= OnChat;
            PlayerLife.onPlayerDied -= OnDied;
            if (tick != null) tick.Dispose();
            if (client != null) { client.EndMatch(); client.Dispose(); }
            return Task.CompletedTask;
        }
    }
}
