// Valkyr for open.mp and SA-MP roleplay servers (server side filterscript).
// Needs: open.mp or SA-MP 0.3.7 includes, pawn-requests (HTTP) and includes/valkyr_sha256.inc.
// Load as filterscript. Edit the config block below, recompile with pawncc.
#include <open.mp>
#include <requests>
#include "../includes/valkyr_sha256"

// ---------------- config ----------------
#define VK_BASE_URL        "http://127.0.0.1:7420"
#define VK_API_KEY         "change-me"
#define VK_SIGNING_SECRET  ""            // optional, adds Valkyr-Signature
#define VK_MATCH_ID        "samp-main"
#define VK_ENFORCE         false         // false: log and tell admins, true: kick/ban
#define VK_ALLOW_BAN       false
#define VK_LOCAL_ENFORCE   false         // true: strong local findings kick
#define VK_LANG_PT         1             // 1: kick message in Portuguese, 0: English
#define VK_MAX_SPEED_FOOT  14.0          // units per second between samples (sprint is about 8)
#define VK_MAX_SPEED_VEH   140.0
#define VK_TELEPORT_MIN    40.0
#define VK_FRAME_MS        250
#define VK_FLUSH_MS        500
#define VK_POLL_MS         2000
#define VK_CMD_RATE_MS     400           // commands closer than this count as a strike
#define VK_SHOT_MAX_RANGE  120.0
// ----------------------------------------

#define VK_QMAX   64
#define VK_EVMAX  360

static Vk_Queue[VK_QMAX][VK_EVMAX];
static Vk_QHead, Vk_QCount, Vk_Dropped;
static Vk_Id[MAX_PLAYERS][24];
static Vk_Seq[MAX_PLAYERS];
static Float:Vk_LastPos[MAX_PLAYERS][3];
static Vk_LastTick[MAX_PLAYERS];
static Vk_GraceUntil[MAX_PLAYERS];
static Vk_LastCmd[MAX_PLAYERS];
static Vk_Strikes[MAX_PLAYERS];
static Vk_ShownDialog[MAX_PLAYERS];
static Vk_Owned[MAX_PLAYERS][47];
static Vk_Money[MAX_PLAYERS];
static Vk_CursorId;
static RequestsClient:Vk_Client;
static Vk_BaseSec, Vk_BaseTick;

// ---------- time ----------
Vk_NowMs(out[16])
{
	new el = GetTickCount() - Vk_BaseTick;
	format(out, 16, "%d%03d", Vk_BaseSec + el / 1000, el % 1000);
}

// ---------- queue ----------
Vk_Push(const ev[])
{
	if (Vk_QCount >= VK_QMAX) { Vk_QHead = (Vk_QHead + 1) % VK_QMAX; Vk_QCount--; Vk_Dropped++; }
	new idx = (Vk_QHead + Vk_QCount) % VK_QMAX;
	strcopy(Vk_Queue[idx], ev, VK_EVMAX);
	Vk_QCount++;
}

Vk_Report(playerid, const rule[], const detail[], bool:strong = false)
{
	new name[MAX_PLAYER_NAME], line[200], ts[16], ev[VK_EVMAX];
	GetPlayerName(playerid, name, sizeof name);
	printf("[valkyr] %s %s %s", name, rule, detail);
	Vk_NowMs(ts);
	format(ev, sizeof ev, "{\"type\":\"client\",\"player\":%s,\"server_time_ms\":%s,\"problems\":[],\"signals\":[\"rp:%s\"]}", Vk_Id[playerid], ts, rule);
	Vk_Push(ev);
	format(line, sizeof line, "[Valkyr] %s (%s): %s", name, rule, detail);
	for (new i = 0; i < MAX_PLAYERS; i++) if (IsPlayerConnected(i) && IsPlayerAdmin(i)) SendClientMessage(i, 0xFFA000FF, line);
	if (strong && VK_LOCAL_ENFORCE && !IsPlayerAdmin(playerid))
	{
#if VK_LANG_PT
		SendClientMessage(playerid, 0xFF0000FF, "Voce foi removido pelo sistema anti-cheat.");
#else
		SendClientMessage(playerid, 0xFF0000FF, "You were removed by the anti-cheat system.");
#endif
		Kick(playerid);
	}
}

// ---------- events ----------
public OnFilterScriptInit()
{
	Vk_BaseSec = gettime();
	Vk_BaseTick = GetTickCount();
	Vk_Client = RequestsClient(VK_BASE_URL);
	SetTimer("Vk_Flush", VK_FLUSH_MS, true);
	SetTimer("Vk_Poll", VK_POLL_MS, true);
	SetTimer("Vk_Sample", VK_FRAME_MS, true);
	for (new i = 0; i < MAX_PLAYERS; i++) if (IsPlayerConnected(i)) Vk_Join(i);
	print("[valkyr] started");
	return 1;
}

Vk_Join(playerid)
{
	new name[MAX_PLAYER_NAME], serial[41], src[96], dig[32], hex[65];
	GetPlayerName(playerid, name, sizeof name);
	gpci(playerid, serial, sizeof serial);
	format(src, sizeof src, "samp:%s:%s", name, serial);
	Vk_Sha256(src, strlen(src), dig);
	Vk_Hex(dig, hex);
	Vk_HexToDec(hex, 12, Vk_Id[playerid]);
	Vk_Seq[playerid] = 0;
	Vk_GraceUntil[playerid] = GetTickCount() + 15000;
	Vk_Strikes[playerid] = 0;
	Vk_ShownDialog[playerid] = -1;
	Vk_Money[playerid] = GetPlayerMoney(playerid);
	for (new w = 0; w < 47; w++) Vk_Owned[playerid][w] = 0;
	new ts[16], ev[VK_EVMAX];
	Vk_NowMs(ts);
	format(ev, sizeof ev, "{\"type\":\"spawn\",\"player\":%s,\"server_time_ms\":%s,\"position\":{\"x\":0,\"y\":0,\"z\":0},\"team\":0}", Vk_Id[playerid], ts);
	Vk_Push(ev);
}

public OnPlayerConnect(playerid) { Vk_Join(playerid); return 1; }
public OnPlayerDisconnect(playerid, reason) { Vk_Id[playerid][0] = 0; return 1; }
public OnPlayerSpawn(playerid) { Vk_GraceUntil[playerid] = GetTickCount() + 4000; return 1; }

public OnPlayerText(playerid, text[])
{
	new ts[16], ev[VK_EVMAX];
	Vk_NowMs(ts);
	format(ev, sizeof ev, "{\"type\":\"economy\",\"player\":%s,\"server_time_ms\":%s,\"resource\":\"chat_messages\",\"delta\":1,\"balance\":%d,\"reason\":\"len=%d\"}", Vk_Id[playerid], ts, ++Vk_Seq[playerid], strlen(text));
	Vk_Push(ev);
	return 1;
}

public OnPlayerDeath(playerid, killerid, WEAPON:reason)
{
	// a fake death flood is the classic kill spam cheat: strike on deaths closer than 1.5 s
	static lastDeath[MAX_PLAYERS];
	if (GetTickCount() - lastDeath[playerid] < 1500) Vk_Report(playerid, "state.death_spam", "deaths closer than 1.5 s");
	lastDeath[playerid] = GetTickCount();
	return 1;
}

public OnPlayerWeaponShot(playerid, WEAPON:weaponid, BULLET_HIT_TYPE:hittype, hitid, Float:fX, Float:fY, Float:fZ)
{
	new Float:px, Float:py, Float:pz, ts[16], ev[VK_EVMAX], target[24];
	GetPlayerPos(playerid, px, py, pz);
	if (!IsPlayerAdmin(playerid) && _:weaponid > 0 && _:weaponid < 47 && !Vk_Owned[playerid][_:weaponid] && _:weaponid != 0)
		Vk_Report(playerid, "weapon.not_owned", "fired a weapon the server never gave", true);
	if (hittype == BULLET_HIT_TYPE_PLAYER && IsPlayerConnected(hitid))
	{
		new Float:d = GetPlayerDistanceFromPoint(hitid, px, py, pz);
		if (d > VK_SHOT_MAX_RANGE) Vk_Report(playerid, "state.shot_range", "hit a player beyond weapon range");
		strcopy(target, Vk_Id[hitid], sizeof target);
	}
	Vk_NowMs(ts);
	if (target[0]) format(ev, sizeof ev, "{\"type\":\"shot\",\"player\":%s,\"server_time_ms\":%s,\"client_time_ms\":%s,\"weapon\":%d,\"yaw\":0,\"pitch\":0,\"target\":%s,\"latency_ms\":%d}", Vk_Id[playerid], ts, ts, _:weaponid, target, GetPlayerPing(playerid));
	else format(ev, sizeof ev, "{\"type\":\"shot\",\"player\":%s,\"server_time_ms\":%s,\"client_time_ms\":%s,\"weapon\":%d,\"yaw\":0,\"pitch\":0,\"latency_ms\":%d}", Vk_Id[playerid], ts, ts, _:weaponid, GetPlayerPing(playerid));
	Vk_Push(ev);
	return 1;
}

public OnPlayerCommandText(playerid, cmdtext[])
{
	if (GetTickCount() - Vk_LastCmd[playerid] < VK_CMD_RATE_MS && ++Vk_Strikes[playerid] >= 5) { Vk_Report(playerid, "firewall.command_rate", cmdtext); Vk_Strikes[playerid] = 0; }
	Vk_LastCmd[playerid] = GetTickCount();
	// honeypot commands: never advertised, only scanners and cheat menus type them
	if (!strcmp(cmdtext, "/valkyr_bait_admin", true) || !strcmp(cmdtext, "/givemoneyall", true) || !strcmp(cmdtext, "/setadmin_me", true))
	{
		Vk_Report(playerid, "honeypot", cmdtext, true);
		return 1;
	}
	return 0;
}

// Dialog spoofing: a response for a dialog the server never showed.
public OnDialogResponse(playerid, dialogid, response, listitem, inputtext[])
{
	if (dialogid != Vk_ShownDialog[playerid]) { Vk_Report(playerid, "firewall.dialog_spoof", "dialog response without a shown dialog", true); return 1; }
	Vk_ShownDialog[playerid] = -1;
	return 0; // let the gamemode handle it
}

public OnRconLoginAttempt(ip[], password[], success)
{
	if (!success) printf("[valkyr] failed rcon login from %s", ip);
	return 1;
}

// ---------- hooks for the gamemode ----------
// ALS style hooks: include this filterscript's helper functions in the gamemode instead if you want
// them to run there. In a filterscript they only see calls made by this script, so for the gamemode
// copy the hooks block of includes/valkyr_hooks.inc.

forward Vk_Authorize(playerid, ms);
public Vk_Authorize(playerid, ms) { Vk_GraceUntil[playerid] = GetTickCount() + ms; return 1; }

forward Vk_Economy(playerid, const account[], delta, balance);
public Vk_Economy(playerid, const account[], delta, balance)
{
	new ts[16], ev[VK_EVMAX];
	Vk_NowMs(ts);
	format(ev, sizeof ev, "{\"type\":\"economy\",\"player\":%s,\"server_time_ms\":%s,\"resource\":\"%s\",\"delta\":%d,\"balance\":%d,\"reason\":\"gm\"}", Vk_Id[playerid], ts, account, delta, balance);
	Vk_Push(ev);
	Vk_Money[playerid] = balance;
	if (delta > 100000) Vk_Report(playerid, "economy.gain_event", account, true);
	return 1;
}

forward Vk_GaveWeapon(playerid, weaponid);
public Vk_GaveWeapon(playerid, weaponid) { if (weaponid > 0 && weaponid < 47) Vk_Owned[playerid][weaponid] = 1; return 1; }

forward Vk_DialogShown(playerid, dialogid);
public Vk_DialogShown(playerid, dialogid) { Vk_ShownDialog[playerid] = dialogid; return 1; }

// ---------- sampling ----------
forward Vk_Sample();
public Vk_Sample()
{
	for (new i = 0; i < MAX_PLAYERS; i++)
	{
		if (!IsPlayerConnected(i) || IsPlayerNPC(i) || Vk_Id[i][0] == 0) continue;
		new Float:x, Float:y, Float:z, Float:hp, Float:ar, ts[16], ev[VK_EVMAX], now = GetTickCount();
		GetPlayerPos(i, x, y, z);
		GetPlayerHealth(i, hp);
		GetPlayerArmour(i, ar);
		Vk_NowMs(ts);
		if (!IsPlayerAdmin(i))
		{
			if (hp > 100.0) Vk_Report(i, "state.health_over_max", "health above 100", true);
			if (ar > 100.0) Vk_Report(i, "state.armor_over_max", "armour above 100", true);
			if (now > Vk_GraceUntil[i] && Vk_LastTick[i] != 0)
			{
				new Float:dt = float(now - Vk_LastTick[i]) / 1000.0;
				new Float:dx = x - Vk_LastPos[i][0], Float:dy = y - Vk_LastPos[i][1], Float:dz = z - Vk_LastPos[i][2];
				new Float:dist = floatsqroot(dx * dx + dy * dy + dz * dz);
				new Float:limit = IsPlayerInAnyVehicle(i) ? VK_MAX_SPEED_VEH : VK_MAX_SPEED_FOOT;
				if (dist > VK_TELEPORT_MIN && dist / dt > limit * 1.6) Vk_Report(i, "state.teleport", "moved too far between samples", true);
			}
			new Money = GetPlayerMoney(i);
			if (Money - Vk_Money[i] >= 50000) Vk_Report(i, "economy.unexplained", "money jumped with no hook", true);
			Vk_Money[i] = Money;
		}
		Vk_LastPos[i][0] = x; Vk_LastPos[i][1] = y; Vk_LastPos[i][2] = z;
		Vk_LastTick[i] = now;
		format(ev, sizeof ev, "{\"type\":\"frame\",\"player\":%s,\"seq\":%d,\"client_time_ms\":%s,\"server_time_ms\":%s,\"position\":{\"x\":%.2f,\"y\":%.2f,\"z\":%.2f},\"yaw\":0,\"pitch\":0,\"on_ground\":true,\"jump\":false}", Vk_Id[i], Vk_Seq[i]++, ts, ts, x, y, z);
		Vk_Push(ev);
	}
	return 1;
}

// ---------- network ----------
// HTTP shim: pawn-requests. If your version names these differently, adjust only this function.
Vk_Post(const path[], const body[])
{
	new sig[65], t[16], full[96], hdr[200];
	Vk_NowMs(t);
	if (strlen(VK_SIGNING_SECRET) > 0)
	{
		format(full, sizeof full, "%s.", t);
		new buf[VK_HMAC_MAX], n = strlen(full);
		for (new i = 0; i < n; i++) buf[i] = full[i];
		new bl = strlen(body);
		for (new i = 0; i < bl && n + i < VK_HMAC_MAX; i++) buf[n + i] = body[i];
		Vk_HmacHex(VK_SIGNING_SECRET, buf, n + bl, sig);
		format(hdr, sizeof hdr, "t=%s,v1=%s", t, sig);
		RequestHeaders:h = RequestHeaders("Authorization", "Bearer " VK_API_KEY, "Content-Type", "application/json", "Valkyr-Signature", hdr);
		Request(Vk_Client, path, HTTP_METHOD_POST, "Vk_OnEvents", body, h);
	}
	else
	{
		RequestHeaders:h = RequestHeaders("Authorization", "Bearer " VK_API_KEY, "Content-Type", "application/json");
		Request(Vk_Client, path, HTTP_METHOD_POST, "Vk_OnEvents", body, h);
	}
}

forward Vk_Flush();
public Vk_Flush()
{
	if (Vk_QCount == 0) return 1;
	new body[4096] = "{\"events\":[", n = 0;
	while (Vk_QCount > 0 && n < 10)
	{
		if (n > 0) strcat(body, ",");
		strcat(body, Vk_Queue[Vk_QHead]);
		Vk_QHead = (Vk_QHead + 1) % VK_QMAX;
		Vk_QCount--;
		n++;
	}
	strcat(body, "]}");
	Vk_Post("/v1/matches/" VK_MATCH_ID "/events", body);
	return 1;
}

forward Vk_OnEvents(Request:id, E_HTTP_STATUS:status, data[], dataLen);
public Vk_OnEvents(Request:id, E_HTTP_STATUS:status, data[], dataLen)
{
	if (_:status >= 500 || _:status == 0) printf("[valkyr] events request failed: %d (events dropped)", _:status);
	return 1;
}

forward Vk_Poll();
public Vk_Poll()
{
	new path[48];
	format(path, sizeof path, "/v1/actions?since=%d", Vk_CursorId);
	RequestHeaders:h = RequestHeaders("Authorization", "Bearer " VK_API_KEY);
	Request(Vk_Client, path, HTTP_METHOD_GET, "Vk_OnActions", "", h);
	return 1;
}

// Finds `"key":` after position from and copies the value (digits, or a quoted string) into out.
Vk_JsonField(const data[], const key[], from, out[], outlen)
{
	new needle[32], pos;
	format(needle, sizeof needle, "\"%s\":", key);
	pos = strfind(data, needle, false, from);
	if (pos == -1) return -1;
	pos += strlen(needle);
	if (data[pos] == '"') pos++;
	new n = 0;
	while (data[pos] && data[pos] != '"' && data[pos] != ',' && data[pos] != '}' && n < outlen - 1) out[n++] = data[pos++];
	out[n] = 0;
	return pos;
}

forward Vk_OnActions(Request:id, E_HTTP_STATUS:status, data[], dataLen);
public Vk_OnActions(Request:id, E_HTTP_STATUS:status, data[], dataLen)
{
	if (_:status != 200) return 1;
	new from = 0, idstr[16], player[24], action[16], reason[96];
	while ((from = strfind(data, "{\"id\":", false, from)) != -1)
	{
		Vk_JsonField(data, "id", from, idstr, sizeof idstr);
		Vk_JsonField(data, "player", from, player, sizeof player);
		Vk_JsonField(data, "action", from, action, sizeof action);
		Vk_JsonField(data, "reason", from, reason, sizeof reason);
		from += 6;
		new cid = strval(idstr);
		if (cid > Vk_CursorId) Vk_CursorId = cid;
		for (new p = 0; p < MAX_PLAYERS; p++)
		{
			if (!IsPlayerConnected(p) || strcmp(Vk_Id[p], player) != 0) continue;
			new msg[160], name[MAX_PLAYER_NAME];
			GetPlayerName(p, name, sizeof name);
			format(msg, sizeof msg, "[Valkyr] %s: %s (%s)", name, action, reason);
			for (new a = 0; a < MAX_PLAYERS; a++) if (IsPlayerConnected(a) && IsPlayerAdmin(a)) SendClientMessage(a, 0xFFA000FF, msg);
			if (VK_ENFORCE)
			{
				if (!strcmp(action, "kick")) Kick(p);
				else if (!strcmp(action, "restrict") || (!strcmp(action, "ban") && VK_ALLOW_BAN)) Ban(p);
				else if (!strcmp(action, "ban")) Kick(p);
			}
		}
	}
	return 1;
}
