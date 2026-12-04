using System;
using System.Collections.Concurrent;
using System.IO;
using Terraria;
using TerrariaApi.Server;
using TShockAPI;
using Valkyr;

namespace ValkyrTShock
{
    [ApiVersion(2, 1)]
    public class ValkyrPlugin : TerrariaPlugin
    {
        public override string Name { get { return "Valkyr"; } }
        public override string Author { get { return "kwy404"; } }
        public override string Description { get { return "Streams server events to Valkyr and applies verdicts"; } }
        public override Version Version { get { return new Version(0, 1, 0); } }

        ValkyrClient client;
        readonly ConcurrentQueue<Verdict> verdicts = new ConcurrentQueue<Verdict>();
        int tick;

        public ValkyrPlugin(Main game) : base(game) { }

        static ulong Id(TSPlayer p) { return Signing.Fnv1a64(p.UUID ?? p.Name); }

        public override void Initialize()
        {
            string path = Path.Combine(TShock.SavePath, "valkyr.cfg");
            if (!File.Exists(path)) File.WriteAllText(path, ValkyrConfig.Template);
            client = new ValkyrClient(ValkyrConfig.Load(path), s => TShock.Log.ConsoleInfo("[Valkyr] " + s));
            client.OnVerdict += (v, enforce) => verdicts.Enqueue(v);
            client.Start();
            ServerApi.Hooks.GameUpdate.Register(this, OnUpdate);
            ServerApi.Hooks.NetGreetPlayer.Register(this, OnGreet);
            ServerApi.Hooks.ServerChat.Register(this, OnChat);
            ServerApi.Hooks.ServerLeave.Register(this, OnLeave);
            GetDataHandlers.KillMe += OnKillMe;
        }

        void OnGreet(GreetPlayerEventArgs e)
        {
            TSPlayer p = TShock.Players[e.Who];
            if (p != null) client.Spawn(Id(p), p.X / 16.0, 0, p.Y / 16.0, (uint)p.Team);
        }

        void OnLeave(LeaveEventArgs e) { }

        void OnChat(ServerChatEventArgs e)
        {
            TSPlayer p = TShock.Players[e.Who];
            if (p != null && !e.Text.StartsWith(TShock.Config.Settings.CommandSpecifier)) client.Chat(Id(p), e.Text.Length);
        }

        void OnKillMe(object sender, GetDataHandlers.KillMeEventArgs e)
        {
            client.Death(Id(e.Player));
            if (e.PlayerDeathReason._sourcePlayerIndex >= 0 && e.PlayerDeathReason._sourcePlayerIndex < 255)
            {
                TSPlayer killer = TShock.Players[e.PlayerDeathReason._sourcePlayerIndex];
                if (killer != null) client.Kill(Id(killer));
            }
        }

        void OnUpdate(EventArgs e)
        {
            int every = Math.Max(1, (int)Math.Round(60.0 / Math.Max(1.0, client.Config.FrameHz)));
            if (++tick % every == 0)
            {
                foreach (TSPlayer p in TShock.Players)
                {
                    if (p == null || !p.Active) continue;
                    // Terraria is 2D: x right, y down in pixels (16 px per tile, about 1 m). Valkyr x/z map to x/y.
                    client.Frame(Id(p), p.X / 16.0, 0, p.Y / 16.0, 0, 0, p.TPlayer.velocity.Y == 0, false);
                }
            }
            Verdict v;
            while (verdicts.TryDequeue(out v)) Apply(v);
        }

        void Apply(Verdict v)
        {
            foreach (TSPlayer p in TShock.Players)
            {
                if (p == null || !p.Active || Id(p) != v.Player) continue;
                TShock.Log.ConsoleInfo("[Valkyr] verdict " + v.Action + " for " + p.Name + ": " + v.Reason);
                if (!client.Config.Enforce) return;
                if (v.Action == "ban" && client.Config.AllowBan) Commands.HandleCommand(TSPlayer.Server, "/ban add " + p.Name + " valkyr");
                else if (v.Action == "restrict") Commands.HandleCommand(TSPlayer.Server, "/ban add " + p.Name + " valkyr restrict " + client.Config.RestrictMinutes + "m");
                if (v.Action == "kick" || v.Action == "restrict" || v.Action == "ban") p.Disconnect("Removed by the anti-cheat system");
            }
        }

        protected override void Dispose(bool disposing)
        {
            if (disposing && client != null)
            {
                ServerApi.Hooks.GameUpdate.Deregister(this, OnUpdate);
                ServerApi.Hooks.NetGreetPlayer.Deregister(this, OnGreet);
                ServerApi.Hooks.ServerChat.Deregister(this, OnChat);
                ServerApi.Hooks.ServerLeave.Deregister(this, OnLeave);
                GetDataHandlers.KillMe -= OnKillMe;
                client.EndMatch(); client.Dispose();
            }
            base.Dispose(disposing);
        }
    }
}
