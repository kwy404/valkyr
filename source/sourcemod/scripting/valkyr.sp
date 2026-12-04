/**
 * Valkyr for SourceMod: Team Fortress 2, Left 4 Dead 2, Counter-Strike: Source, Day of Defeat: Source,
 * Half-Life 2: Deathmatch and CS:GO (legacy). Server side plugin: nothing is sent to or read from clients.
 * Needs the SteamWorks extension (HTTP). Config: addons/sourcemod/configs/valkyr.cfg
 */
#pragma semicolon 1
#pragma newdecls required

#include <sourcemod>
#include <sdktools>
#include <sdkhooks>
#include <steamworks>
#include "include/valkyr_sha256.inc"

#define PLUGIN_VERSION "0.1.0"
#define QMAX 256
#define EVMAX 420

public Plugin myinfo =
{
	name = "Valkyr",
	author = "kwy404",
	description = "Streams server events to a Valkyr anti-cheat server and applies verdicts",
	version = PLUGIN_VERSION,
	url = "https://github.com/kwy404/valkyr"
};

ConVar g_BaseUrl, g_ApiKey, g_Secret, g_Match, g_Enforce, g_AllowBan, g_FrameHz, g_MinAction, g_RestrictMin, g_BatchSize, g_MaxEps;
char g_Queue[QMAX][EVMAX];
int g_QHead, g_QCount, g_Dropped, g_Sent, g_Cursor;
int g_Seq[MAXPLAYERS + 1];
float g_LastFrame[MAXPLAYERS + 1];
int g_Budget[MAXPLAYERS + 1], g_BudgetSec[MAXPLAYERS + 1];
int g_Kills[MAXPLAYERS + 1], g_Deaths[MAXPLAYERS + 1], g_Chats[MAXPLAYERS + 1];

int Rank(const char[] a)
{
	char names[7][16] = {"none", "log", "review", "shadow_queue", "kick", "restrict", "ban"};
	for (int i = 0; i < 7; i++) if (StrEqual(a, names[i])) return i;
	return 0;
}

public void OnPluginStart()
{
	g_BaseUrl = CreateConVar("valkyr_base_url", "http://127.0.0.1:7420", "Valkyr server URL");
	g_ApiKey = CreateConVar("valkyr_api_key", "change-me", "Ingest key", FCVAR_PROTECTED);
	g_Secret = CreateConVar("valkyr_signing_secret", "", "Optional HMAC secret", FCVAR_PROTECTED);
	g_Match = CreateConVar("valkyr_match_id", "sourcemod-main", "Match id");
	g_Enforce = CreateConVar("valkyr_enforce", "0", "0 log and tell admins only, 1 apply kicks and bans");
	g_AllowBan = CreateConVar("valkyr_allow_ban", "0", "1 lets a ban verdict ban, otherwise it kicks");
	g_FrameHz = CreateConVar("valkyr_frame_hz", "4", "Position ticks per player and second", _, true, 1.0, true, 20.0);
	g_MinAction = CreateConVar("valkyr_min_action", "review", "Lowest verdict action acted on");
	g_RestrictMin = CreateConVar("valkyr_restrict_minutes", "1440", "Ban length of restrict verdicts");
	g_BatchSize = CreateConVar("valkyr_batch_size", "20", "Events per request", _, true, 1.0, true, 40.0);
	g_MaxEps = CreateConVar("valkyr_max_events_per_second", "40", "Per player event cap");
	AutoExecConfig(true, "valkyr");

	HookEvent("player_death", Event_Death);
	HookEvent("player_spawn", Event_Spawn);
	HookEvent("player_hurt", Event_Hurt);
	HookEvent("weapon_fire", Event_Fire, EventHookMode_Post);
	HookEvent("round_end", Event_RoundEnd, EventHookMode_PostNoCopy);
	AddCommandListener(Cmd_Say, "say");
	AddCommandListener(Cmd_Say, "say_team");
	CreateTimer(0.5, Timer_Flush, _, TIMER_REPEAT);
	CreateTimer(2.0, Timer_Poll, _, TIMER_REPEAT);
	CreateTimer(1.0 / g_FrameHz.FloatValue, Timer_Frames, _, TIMER_REPEAT);
	RegAdminCmd("valkyr_status", Cmd_Status, ADMFLAG_GENERIC, "Shows the Valkyr queue");
}

public Action Cmd_Status(int client, int args)
{
	ReplyToCommand(client, "[Valkyr] sent %d, dropped %d, queued %d, enforce %d", g_Sent, g_Dropped, g_QCount, g_Enforce.IntValue);
	return Plugin_Handled;
}

// ---- ids ----

bool PlayerId(int client, char out[24])
{
	if (client < 1 || !IsClientInGame(client) || IsFakeClient(client)) return false;
	return GetClientAuthId(client, AuthId_SteamID64, out, sizeof(out));
}

int FindByPlayerId(const char[] id)
{
	char buf[24];
	for (int i = 1; i <= MaxClients; i++) if (PlayerId(i, buf) && StrEqual(buf, id)) return i;
	return 0;
}

void NowMs(char out[20])
{
	FormatEx(out, sizeof(out), "%d%03d", GetTime(), RoundToFloor(FloatFraction(GetEngineTime()) * 1000.0));
}

bool Allow(int client)
{
	int sec = GetTime();
	if (g_BudgetSec[client] != sec) { g_BudgetSec[client] = sec; g_Budget[client] = 0; }
	return ++g_Budget[client] <= g_MaxEps.IntValue;
}

// ---- queue ----

void Push(const char[] ev)
{
	if (g_QCount >= QMAX) { g_QHead = (g_QHead + 1) % QMAX; g_QCount--; g_Dropped++; }
	strcopy(g_Queue[(g_QHead + g_QCount) % QMAX], EVMAX, ev);
	g_QCount++;
}

void PushEconomy(int client, const char[] resource, int balance, const char[] reason)
{
	char id[24], ts[20], ev[EVMAX];
	if (!PlayerId(client, id) || !Allow(client)) return;
	NowMs(ts);
	FormatEx(ev, sizeof(ev), "{\"type\":\"economy\",\"player\":%s,\"server_time_ms\":%s,\"resource\":\"%s\",\"delta\":1,\"balance\":%d,\"reason\":\"%s\"}", id, ts, resource, balance, reason);
	Push(ev);
}

// ---- game events ----

public void Event_Spawn(Event event, const char[] name, bool dontBroadcast)
{
	int client = GetClientOfUserId(event.GetInt("userid"));
	char id[24], ts[20], ev[EVMAX];
	if (!PlayerId(client, id)) return;
	float p[3];
	GetClientAbsOrigin(client, p);
	NowMs(ts);
	// Source: z is up. Valkyr: y is up.
	FormatEx(ev, sizeof(ev), "{\"type\":\"spawn\",\"player\":%s,\"server_time_ms\":%s,\"position\":{\"x\":%.2f,\"y\":%.2f,\"z\":%.2f},\"team\":%d}", id, ts, p[0], p[2], p[1], GetClientTeam(client));
	Push(ev);
}

public void Event_Death(Event event, const char[] name, bool dontBroadcast)
{
	int victim = GetClientOfUserId(event.GetInt("userid"));
	int attacker = GetClientOfUserId(event.GetInt("attacker"));
	if (victim > 0) { g_Deaths[victim]++; PushEconomy(victim, "deaths", g_Deaths[victim], ""); }
	if (attacker > 0 && attacker != victim) { g_Kills[attacker]++; PushEconomy(attacker, "kills", g_Kills[attacker], ""); }
}

public void Event_Hurt(Event event, const char[] name, bool dontBroadcast)
{
	int victim = GetClientOfUserId(event.GetInt("userid"));
	int attacker = GetClientOfUserId(event.GetInt("attacker"));
	char aid[24], vid[24], ts[20], ev[EVMAX];
	if (attacker < 1 || attacker == victim || !PlayerId(attacker, aid) || !Allow(attacker)) return;
	bool head = event.GetInt("hitgroup", 0) == 1;
	NowMs(ts);
	if (victim > 0 && PlayerId(victim, vid))
		FormatEx(ev, sizeof(ev), "{\"type\":\"shot\",\"player\":%s,\"server_time_ms\":%s,\"client_time_ms\":%s,\"weapon\":0,\"yaw\":0,\"pitch\":0,\"target\":%s,\"bone\":\"%s\",\"latency_ms\":%d}", aid, ts, ts, vid, head ? "head" : "body", RoundToFloor(GetClientAvgLatency(attacker, NetFlow_Outgoing) * 1000.0));
	else
		FormatEx(ev, sizeof(ev), "{\"type\":\"shot\",\"player\":%s,\"server_time_ms\":%s,\"client_time_ms\":%s,\"weapon\":0,\"yaw\":0,\"pitch\":0,\"latency_ms\":0}", aid, ts, ts);
	Push(ev);
}

public void Event_Fire(Event event, const char[] name, bool dontBroadcast)
{
	int client = GetClientOfUserId(event.GetInt("userid"));
	char id[24], ts[20], ev[EVMAX];
	if (!PlayerId(client, id) || !Allow(client)) return;
	float ang[3];
	GetClientEyeAngles(client, ang);
	NowMs(ts);
	FormatEx(ev, sizeof(ev), "{\"type\":\"shot\",\"player\":%s,\"server_time_ms\":%s,\"client_time_ms\":%s,\"weapon\":0,\"yaw\":%.2f,\"pitch\":%.2f,\"latency_ms\":%d}", id, ts, ts, ang[1], ang[0], RoundToFloor(GetClientAvgLatency(client, NetFlow_Outgoing) * 1000.0));
	Push(ev);
}

public Action Cmd_Say(int client, const char[] command, int argc)
{
	if (client > 0)
	{
		char text[192];
		GetCmdArgString(text, sizeof(text));
		g_Chats[client]++;
		char reason[16];
		FormatEx(reason, sizeof(reason), "len=%d", strlen(text));
		PushEconomy(client, "chat_messages", g_Chats[client], reason);
	}
	return Plugin_Continue;
}

public void Event_RoundEnd(Event event, const char[] name, bool dontBroadcast)
{
	char ts[20], ev[96];
	NowMs(ts);
	FormatEx(ev, sizeof(ev), "{\"type\":\"match_end\",\"server_time_ms\":%s}", ts);
	Push(ev);
}

public void OnClientDisconnect(int client)
{
	g_Seq[client] = 0; g_Kills[client] = 0; g_Deaths[client] = 0; g_Chats[client] = 0; g_LastFrame[client] = 0.0;
}

public Action Timer_Frames(Handle timer)
{
	char id[24], ts[20], ev[EVMAX];
	for (int i = 1; i <= MaxClients; i++)
	{
		if (!IsClientInGame(i) || !IsPlayerAlive(i) || !PlayerId(i, id)) continue;
		float p[3], ang[3];
		GetClientAbsOrigin(i, p);
		GetClientEyeAngles(i, ang);
		NowMs(ts);
		FormatEx(ev, sizeof(ev), "{\"type\":\"frame\",\"player\":%s,\"seq\":%d,\"client_time_ms\":%s,\"server_time_ms\":%s,\"position\":{\"x\":%.2f,\"y\":%.2f,\"z\":%.2f},\"yaw\":%.2f,\"pitch\":%.2f,\"on_ground\":%s,\"jump\":false}", id, g_Seq[i]++, ts, ts, p[0], p[2], p[1], ang[1], ang[0], (GetEntityFlags(i) & FL_ONGROUND) ? "true" : "false");
		Push(ev);
	}
	return Plugin_Continue;
}

// ---- network ----

void Post(const char[] path, const char[] body, SteamWorksHTTPDataReceived cb)
{
	char url[256], base[200], key[96], auth[112], ts[24], secret[96];
	g_BaseUrl.GetString(base, sizeof(base));
	g_ApiKey.GetString(key, sizeof(key));
	g_Secret.GetString(secret, sizeof(secret));
	FormatEx(url, sizeof(url), "%s%s", base, path);
	FormatEx(auth, sizeof(auth), "Bearer %s", key);
	Handle req = SteamWorks_CreateHTTPRequest(k_EHTTPMethodPOST, url);
	if (req == INVALID_HANDLE) { g_Dropped++; return; }
	SteamWorks_SetHTTPRequestHeaderValue(req, "Authorization", auth);
	SteamWorks_SetHTTPRequestRawPostBody(req, "application/json", body, strlen(body));
	if (secret[0])
	{
		FormatEx(ts, sizeof(ts), "%d000", GetTime());
		char signed_msg[6144], mac[65], hdr[110];
		FormatEx(signed_msg, sizeof(signed_msg), "%s.%s", ts, body);
		VkHmacHex(secret, signed_msg, strlen(signed_msg), mac);
		FormatEx(hdr, sizeof(hdr), "t=%s,v1=%s", ts, mac);
		SteamWorks_SetHTTPRequestHeaderValue(req, "Valkyr-Signature", hdr);
	}
	SteamWorks_SetHTTPRequestNetworkActivityTimeout(req, 5);
	SteamWorks_SetHTTPCallbacks(req, cb);
	SteamWorks_SendHTTPRequest(req);
}

public Action Timer_Flush(Handle timer)
{
	if (g_QCount == 0) return Plugin_Continue;
	char body[6000] = "{\"events\":[";
	char path[96], match[48];
	g_Match.GetString(match, sizeof(match));
	int n = 0, max = g_BatchSize.IntValue;
	while (g_QCount > 0 && n < max && strlen(body) + EVMAX < sizeof(body) - 8)
	{
		if (n > 0) StrCat(body, sizeof(body), ",");
		StrCat(body, sizeof(body), g_Queue[g_QHead]);
		g_QHead = (g_QHead + 1) % QMAX;
		g_QCount--;
		n++;
	}
	StrCat(body, sizeof(body), "]}");
	FormatEx(path, sizeof(path), "/v1/matches/%s/events", match);
	Post(path, body, OnEvents);
	return Plugin_Continue;
}

public void OnEvents(Handle req, bool failure, bool requestSuccessful, EHTTPStatusCode code, any data)
{
	if (failure || !requestSuccessful || view_as<int>(code) >= 500 || view_as<int>(code) == 429)
	{
		g_Dropped++;
		// retry policy: a failed batch is not re-queued; the worker keeps the game thread free and the
		// next batch carries current state. Raise valkyr_batch_size or fix the link if this keeps growing.
	}
	else
	{
		g_Sent++;
		SteamWorks_GetHTTPResponseBodyCallback(req, OnBody);
	}
	delete req;
}

public Action Timer_Poll(Handle timer)
{
	char url[256], base[200], key[96], auth[112];
	g_BaseUrl.GetString(base, sizeof(base));
	g_ApiKey.GetString(key, sizeof(key));
	FormatEx(url, sizeof(url), "%s/v1/actions?since=%d", base, g_Cursor);
	FormatEx(auth, sizeof(auth), "Bearer %s", key);
	Handle req = SteamWorks_CreateHTTPRequest(k_EHTTPMethodGET, url);
	if (req == INVALID_HANDLE) return Plugin_Continue;
	SteamWorks_SetHTTPRequestHeaderValue(req, "Authorization", auth);
	SteamWorks_SetHTTPRequestNetworkActivityTimeout(req, 5);
	SteamWorks_SetHTTPCallbacks(req, OnPoll);
	SteamWorks_SendHTTPRequest(req);
	return Plugin_Continue;
}

public void OnPoll(Handle req, bool failure, bool requestSuccessful, EHTTPStatusCode code, any data)
{
	if (!failure && requestSuccessful && code == k_EHTTPStatusCode200OK) SteamWorks_GetHTTPResponseBodyCallback(req, OnBody);
	delete req;
}

// Reads `"key":value` after pos; value is digits or a quoted string.
int JsonField(const char[] data, const char[] key, int from, char[] out, int outlen)
{
	char needle[32];
	FormatEx(needle, sizeof(needle), "\"%s\":", key);
	int pos = StrContains(data[from], needle);
	if (pos == -1) return -1;
	pos += from + strlen(needle);
	if (data[pos] == '"') pos++;
	int n = 0;
	while (data[pos] != 0 && data[pos] != '"' && data[pos] != ',' && data[pos] != '}' && n < outlen - 1) out[n++] = data[pos++];
	out[n] = 0;
	return pos;
}

public void OnBody(const char[] data)
{
	// Both {"verdicts":[{"player":..,"action":..}]} and {"actions":[{"id":..,"player":..}]} carry player and action.
	int from = 0;
	char player[24], action[16], reason[96], idstr[16];
	while ((from = StrContains(data[from], "\"player\":") == -1 ? -1 : from + StrContains(data[from], "\"player\":")) != -1)
	{
		int end = JsonField(data, "player", from, player, sizeof(player));
		int a = JsonField(data, "action", end, action, sizeof(action));
		if (a == -1) break;
		JsonField(data, "reason", a, reason, sizeof(reason));
		if (JsonField(data, "id", from > 12 ? from - 12 : 0, idstr, sizeof(idstr)) != -1)
		{
			int id = StringToInt(idstr);
			if (id > g_Cursor) g_Cursor = id;
		}
		ApplyVerdict(player, action, reason);
		from = a;
	}
}

void ApplyVerdict(const char[] player, const char[] action, const char[] reason)
{
	char minAction[16];
	g_MinAction.GetString(minAction, sizeof(minAction));
	if (Rank(action) < Rank(minAction)) return;
	int client = FindByPlayerId(player);
	if (client == 0) return;
	LogMessage("verdict %s for %N: %s", action, client, reason);
	for (int i = 1; i <= MaxClients; i++)
		if (IsClientInGame(i) && CheckCommandAccess(i, "valkyr_notify", ADMFLAG_GENERIC)) PrintToChat(i, "[Valkyr] %N: %s (%s)", client, action, reason);
	if (!g_Enforce.BoolValue) return;
	if (StrEqual(action, "kick")) KickClient(client, "Removed by the anti-cheat system");
	else if (StrEqual(action, "restrict")) BanClient(client, g_RestrictMin.IntValue, BANFLAG_AUTHID, "valkyr restrict", "Removed by the anti-cheat system");
	else if (StrEqual(action, "ban"))
	{
		if (g_AllowBan.BoolValue) BanClient(client, 0, BANFLAG_AUTHID, "valkyr ban", "Banned by the anti-cheat system");
		else KickClient(client, "Removed by the anti-cheat system");
	}
	else if (StrEqual(action, "shadow_queue")) PrintToServer("[Valkyr] shadow_queue: tag %N in your matchmaking plugin", client);
}
