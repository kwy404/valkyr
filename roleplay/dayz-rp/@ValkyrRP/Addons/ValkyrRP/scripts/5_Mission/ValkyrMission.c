// Server mission hooks: joins, position sampling, state checks, flush and poll timers.
modded class MissionServer
{
	override void OnInit()
	{
		super.OnInit();
		ValkyrConfig cfg = ValkyrConfig.Get();
		GetGame().GetCallQueue(CALL_CATEGORY_SYSTEM).CallLater(ValkyrBridge.Flush, 500, true);
		GetGame().GetCallQueue(CALL_CATEGORY_SYSTEM).CallLater(ValkyrBridge.Poll, 2000, true);
		GetGame().GetCallQueue(CALL_CATEGORY_SYSTEM).CallLater(this.ValkyrSample, cfg.frameMs, true);
		Print("[valkyr] started, enforce=" + cfg.enforce + ", localEnforce=" + cfg.localEnforce);
	}

	override void InvokeOnConnect(PlayerBase player, PlayerIdentity identity)
	{
		super.InvokeOnConnect(player, identity);
		if (!identity) return;
		string id = identity.GetPlainId();
		vector p = player.GetPosition();
		ValkyrBridge.Push(ValkyrRP.Fmt(id, "spawn", ",\"position\":{\"x\":" + p[0] + ",\"y\":" + p[1] + ",\"z\":" + p[2] + "},\"team\":0"));
		ValkyrRP.s_Grace.Set(id, GetGame().GetTickTime() + 15.0);
	}

	void ValkyrSample()
	{
		ValkyrConfig cfg = ValkyrConfig.Get();
		array<Man> players = new array<Man>;
		GetGame().GetPlayers(players);
		float now = GetGame().GetTickTime();
		foreach (Man m : players)
		{
			PlayerBase p = PlayerBase.Cast(m);
			if (!p || !p.GetIdentity() || !p.IsAlive()) continue;
			string id = p.GetIdentity().GetPlainId();
			vector pos = p.GetPosition();
			int seq = 0;
			ValkyrBridge.s_Seq.Find(id, seq);
			ValkyrBridge.s_Seq.Set(id, seq + 1);
			float yaw = p.GetOrientation()[0];
			ValkyrBridge.Push(ValkyrRP.Fmt(id, "frame", ",\"seq\":" + seq + ",\"client_time_ms\":" + Math.Round(now * 1000) + ",\"position\":{\"x\":" + pos[0] + ",\"y\":" + pos[1] + ",\"z\":" + pos[2] + "},\"yaw\":" + yaw + ",\"pitch\":0,\"on_ground\":true,\"jump\":false"));
			if (ValkyrRP.IsAdmin(id)) continue;
			vector last;
			float lastT;
			float grace;
			ValkyrRP.s_Grace.Find(id, grace);
			if (ValkyrRP.s_LastPos.Find(id, last) && ValkyrRP.s_LastTime.Find(id, lastT) && now > grace)
			{
				float dt = Math.Max(now - lastT, 0.1);
				float dist = vector.Distance(last, pos);
				bool inVehicle = p.GetCommand_Vehicle() != null;
				float limit = cfg.maxSpeed;
				if (inVehicle) limit = limit * 4.0;
				if (dist > cfg.teleportMinDist && dist / dt > limit)
					ValkyrRP.Report(p, "state.teleport", 0.9, Math.Round(dist) + " m in " + dt + " s");
			}
			if (!p.GetAllowDamage())
				ValkyrRP.Report(p, "state.godmode_flag", 0.9, "damage disabled outside admin mode");
			ValkyrRP.s_LastPos.Set(id, pos);
			ValkyrRP.s_LastTime.Set(id, now);
		}
	}
}
