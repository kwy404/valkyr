// RPC firewall and kill counters on the player class.
class ValkyrRP
{
	static ref map<string, ref array<float>> s_Rpc = new map<string, ref array<float>>;
	static ref map<string, vector> s_LastPos = new map<string, vector>;
	static ref map<string, float> s_LastTime = new map<string, float>;
	static ref map<string, float> s_Grace = new map<string, float>;

	static bool IsAdmin(string id)
	{
		return ValkyrConfig.Get().adminIds.Find(id) != -1;
	}

	static string Fmt(string id, string type, string tail)
	{
		return "{\"type\":\"" + type + "\",\"player\":" + id + ",\"server_time_ms\":" + Math.Round(GetGame().GetTickTime() * 1000) + tail + "}";
	}

	static void Report(PlayerBase p, string rule, float severity, string detail)
	{
		if (!p || !p.GetIdentity()) return;
		string id = p.GetIdentity().GetPlainId();
		Print("[valkyr] " + p.GetIdentity().GetName() + " " + rule + " " + severity + " " + detail);
		ValkyrBridge.Push(Fmt(id, "client", ",\"problems\":[],\"signals\":[\"rp:" + rule + "\"]"));
		if (severity >= 0.7)
		{
			array<Man> players = new array<Man>;
			GetGame().GetPlayers(players);
			foreach (Man m : players)
			{
				PlayerBase a = PlayerBase.Cast(m);
				if (a && a.GetIdentity() && IsAdmin(a.GetIdentity().GetPlainId()))
					GetGame().RPCSingleParam(a, ERPCs.RPC_USER_ACTION_MESSAGE, new Param1<string>("[Valkyr] " + p.GetIdentity().GetName() + " (" + rule + "): " + detail), true, a.GetIdentity());
			}
		}
		if (ValkyrConfig.Get().localEnforce && severity >= 0.9 && !IsAdmin(id))
			GetGame().DisconnectPlayer(p.GetIdentity());
	}

	static void Apply(string playerId, string action)
	{
		array<Man> players = new array<Man>;
		GetGame().GetPlayers(players);
		foreach (Man m : players)
		{
			PlayerBase p = PlayerBase.Cast(m);
			if (!p || !p.GetIdentity() || p.GetIdentity().GetPlainId() != playerId) continue;
			Print("[valkyr] verdict " + action + " for " + p.GetIdentity().GetName());
			if (ValkyrConfig.Get().enforce && (action == "kick" || action == "restrict" || action == "ban"))
				GetGame().DisconnectPlayer(p.GetIdentity());
		}
	}
}

modded class PlayerBase
{
	override void OnRPC(PlayerIdentity sender, int rpc_type, ParamsReadContext ctx)
	{
		if (sender && GetGame().IsServer())
		{
			string id = sender.GetPlainId();
			ValkyrConfig cfg = ValkyrConfig.Get();
			if (cfg.baitRpcs.Find(rpc_type) != -1)
			{
				ValkyrRP.Report(this, "honeypot", 1.0, "rpc " + rpc_type);
				return;
			}
			if (!ValkyrRP.IsAdmin(id))
			{
				array<float> times;
				if (!ValkyrRP.s_Rpc.Find(id, times))
				{
					times = new array<float>;
					ValkyrRP.s_Rpc.Insert(id, times);
				}
				float now = GetGame().GetTickTime();
				times.Insert(now);
				while (times.Count() > 0 && now - times.Get(0) > 1.0) times.RemoveOrdered(0);
				if (times.Count() > cfg.rpcPerSecond)
				{
					ValkyrRP.Report(this, "firewall.rpc_rate", 0.7, times.Count() + " RPCs in a second");
					times.Clear();
					return;
				}
			}
		}
		super.OnRPC(sender, rpc_type, ctx);
	}

	override void EEKilled(Object killer)
	{
		super.EEKilled(killer);
		if (!GetGame().IsServer() || !GetIdentity()) return;
		string vid = GetIdentity().GetPlainId();
		ValkyrBridge.Push(ValkyrRP.Fmt(vid, "economy", ",\"resource\":\"deaths\",\"delta\":1,\"balance\":1,\"reason\":\"\""));
		PlayerBase k = PlayerBase.Cast(killer);
		if (!k) k = PlayerBase.Cast(EntityAI.Cast(killer).GetHierarchyRootPlayer());
		if (k && k != this && k.GetIdentity())
			ValkyrBridge.Push(ValkyrRP.Fmt(k.GetIdentity().GetPlainId(), "economy", ",\"resource\":\"kills\",\"delta\":1,\"balance\":1,\"reason\":\"\""));
	}
}
