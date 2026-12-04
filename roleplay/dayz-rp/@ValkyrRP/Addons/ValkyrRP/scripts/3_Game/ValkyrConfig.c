// Settings, saved to $profile:ValkyrRP/config.json on first start.
class ValkyrConfig
{
	string relayUrl = "http://127.0.0.1:7421";   // the relay adds the key and the signature (relay/relay.js)
	string matchId = "dayz-main";
	string language = "pt";                      // pt, en, es
	bool enforce = false;                        // false: log and tell admins, true: kick
	bool localEnforce = false;                   // true: honeypot and strong findings kick at once
	int frameMs = 2000;                          // position sample interval
	float maxSpeed = 18.0;                       // m/s on foot between samples (sprint is about 6)
	float teleportMinDist = 60.0;
	int rpcPerSecond = 40;                       // RPCs per player and second before a strike
	ref array<int> baitRpcs = {7770001, 7770002}; // RPC ids only a cheat tool would send
	ref array<string> adminIds = {};             // SteamID64 exempt from checks
	ref array<string> blacklistedTypes = {"Land_Wreck_Heli_Cargo", "ExplosiveCase"};

	static ref ValkyrConfig s_Instance;

	static ValkyrConfig Get()
	{
		if (!s_Instance)
		{
			s_Instance = new ValkyrConfig();
			string dir = "$profile:ValkyrRP";
			string file = dir + "/config.json";
			if (!FileExist(dir)) MakeDirectory(dir);
			if (FileExist(file)) JsonFileLoader<ValkyrConfig>.JsonLoadFile(file, s_Instance);
			else JsonFileLoader<ValkyrConfig>.JsonSaveFile(file, s_Instance);
		}
		return s_Instance;
	}
}

class ValkyrHttp : RestCallback
{
	override void OnSuccess(string data, int dataSize)
	{
		ValkyrBridge.OnReply(data);
	}

	override void OnError(int errorCode)
	{
		Print("[valkyr] request failed: " + errorCode);
	}
}

// Queue and delivery. The relay adds Authorization and Valkyr-Signature; batching and rate limits live here.
class ValkyrBridge
{
	static ref array<string> s_Queue = new array<string>;
	static ref map<string, int> s_Seq = new map<string, int>;
	static ref ValkyrHttp s_Cb = new ValkyrHttp();
	static int s_Cursor;
	static int s_Dropped;

	static string Now()
	{
		return "" + GetGame().GetTickTime();
	}

	static void Push(string ev)
	{
		if (s_Queue.Count() >= 2000)
		{
			s_Queue.RemoveOrdered(0);
			s_Dropped++;
		}
		s_Queue.Insert(ev);
	}

	static void Flush()
	{
		if (s_Queue.Count() == 0) return;
		string body = "{\"events\":[";
		int n = Math.Min(s_Queue.Count(), 40);
		for (int i = 0; i < n; i++)
		{
			if (i > 0) body += ",";
			body += s_Queue.Get(i);
		}
		body += "]}";
		for (int j = 0; j < n; j++) s_Queue.RemoveOrdered(0);
		ValkyrConfig cfg = ValkyrConfig.Get();
		RestContext ctx = GetRestApi().GetRestContext(cfg.relayUrl);
		ctx.SetHeader("application/json");
		ctx.POST(s_Cb, "/v1/matches/" + cfg.matchId + "/events", body);
	}

	static void Poll()
	{
		RestContext ctx = GetRestApi().GetRestContext(ValkyrConfig.Get().relayUrl);
		ctx.SetHeader("application/json");
		ctx.GET(s_Cb, "/v1/actions?since=" + s_Cursor);
	}

	static void OnReply(string data)
	{
		// verdicts: {"verdicts":[{"player":123,"action":"kick",...}]} or {"actions":[{"id":5,"player":...}]}
		int from = 0;
		while (true)
		{
			int idPos = data.IndexOfFrom(from, "\"id\":");
			if (idPos == -1) break;
			int start = idPos + 5;
			int end = data.IndexOfFrom(start, ",");
			if (end == -1) break;
			int id = data.Substring(start, end - start).ToInt();
			if (id > s_Cursor) s_Cursor = id;
			from = end;
		}
		from = 0;
		while (true)
		{
			int pPos = data.IndexOfFrom(from, "\"player\":");
			if (pPos == -1) break;
			int ps = pPos + 9;
			int pe = data.IndexOfFrom(ps, ",");
			if (pe == -1) break;
			string player = data.Substring(ps, pe - ps);
			int aPos = data.IndexOfFrom(pe, "\"action\":\"");
			if (aPos == -1) break;
			int as = aPos + 10;
			int ae = data.IndexOfFrom(as, "\"");
			string action = data.Substring(as, ae - as);
			ValkyrRP.Apply(player, action);
			from = ae;
		}
	}
}
