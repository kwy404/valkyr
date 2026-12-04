/*
 * Valkyr for AMX Mod X: Counter-Strike 1.6, Condition Zero, Half-Life Deathmatch, Day of Defeat, Team Fortress Classic
 * and most GoldSrc mods. Server side plugin. Needs the GripPlugin module (grip) from AMXX 1.9 or later.
 * Limit: AMXX has no HMAC primitive, so Valkyr-Signature is not sent. Keep the Valkyr server on localhost or a
 * private link, or put the DayZ-style relay (roleplay/dayz-rp/relay) in front when you need signing.
 */
#include <amxmodx>
#include <amxmisc>
#include <fakemeta>
#include <hamsandwich>
#include <grip>

#define PLUGIN  "Valkyr"
#define VERSION "0.1.0"
#define AUTHOR  "kwy404"
#define QMAX 120
#define EVLEN 300

new g_url[128], g_key[64], g_match[48], g_minAction[16];
new g_enforce, g_allowBan, g_cursor, g_dropped, g_sent;
new Float:g_frameHz;
new g_queue[QMAX][EVLEN], g_head, g_count;
new g_seq[33];
new g_kills[33], g_deaths[33], g_chats[33];
new const g_actions[][] = { "none", "log", "review", "shadow_queue", "kick", "restrict", "ban" };

rank(const a[])
{
	for (new i = 0; i < sizeof g_actions; i++) if (equal(a, g_actions[i])) return i;
	return 0;
}

public plugin_init()
{
	register_plugin(PLUGIN, VERSION, AUTHOR);
	new cfg[128];
	get_localinfo("amxx_configsdir", cfg, charsmax(cfg));
	format(cfg, charsmax(cfg), "%s/valkyr.cfg", cfg);
	g_url = "http://127.0.0.1:7420"; g_key = "change-me"; g_match = "amxx-main"; g_minAction = "review"; g_frameHz = 4.0;
	if (!file_exists(cfg)) write_file(cfg, "; Valkyr settings. Restart the server after editing.^nbase_url=http://127.0.0.1:7420^napi_key=change-me^nmatch_id=amxx-main^nframe_hz=4^nmin_action=review^nenforce=0^nallow_ban=0^n");
	new line[160], k[32], v[128], n = 0, len;
	while (read_file(cfg, n++, line, charsmax(line), len))
	{
		if (!len || line[0] == ';') continue;
		strtok2(line, k, charsmax(k), v, charsmax(v), '=');
		trim(v);
		if (equal(k, "base_url")) copy(g_url, charsmax(g_url), v);
		else if (equal(k, "api_key")) copy(g_key, charsmax(g_key), v);
		else if (equal(k, "match_id")) copy(g_match, charsmax(g_match), v);
		else if (equal(k, "min_action")) copy(g_minAction, charsmax(g_minAction), v);
		else if (equal(k, "frame_hz")) g_frameHz = str_to_float(v);
		else if (equal(k, "enforce")) g_enforce = str_to_num(v);
		else if (equal(k, "allow_ban")) g_allowBan = str_to_num(v);
	}
	RegisterHam(Ham_Killed, "player", "OnKilled", 1);
	RegisterHam(Ham_TakeDamage, "player", "OnDamage", 1);
	register_clcmd("say", "OnSay");
	register_clcmd("say_team", "OnSay");
	set_task(0.5, "Flush", .flags = "b");
	set_task(2.0, "Poll", .flags = "b");
	set_task(1.0 / (g_frameHz < 1.0 ? 1.0 : g_frameHz), "Frames", .flags = "b");
}

// SteamID64 as a decimal string: 76561197960265728 + (Y * 2 + X) for STEAM_0:X:Y. Digit-wise add, no 64-bit math.
steamId64(id, out[], len)
{
	new auth[34], x, y, add;
	get_user_authid(id, auth, charsmax(auth));
	if (containi(auth, "STEAM_") != 0) { formatex(out, len, "%d", 1000000 + id); return false; }
	x = auth[8] - '0';
	y = str_to_num(auth[10]);
	add = y * 2 + x;
	new base[] = "76561197960265728", digits[20], carry = 0, i, d, bl = 17;
	for (i = bl - 1; i >= 0; i--)
	{
		d = base[i] - '0' + carry + (add % 10);
		add /= 10;
		carry = d / 10;
		digits[i] = '0' + (d % 10);
	}
	// carry out of the top digit cannot happen for real ids
	digits[bl] = 0;
	copy(out, len, digits);
	return true;
}

push(const ev[])
{
	if (g_count >= QMAX) { g_head = (g_head + 1) % QMAX; g_count--; g_dropped++; }
	copy(g_queue[(g_head + g_count) % QMAX], EVLEN - 1, ev);
	g_count++;
}

nowMs(out[], len) formatex(out, len, "%d000", get_systime());

public Frames()
{
	new players[32], num, id, sid[24], ts[20], ev[EVLEN], Float:o[3], Float:a[3];
	get_players(players, num, "ach");
	nowMs(ts, charsmax(ts));
	for (new i = 0; i < num; i++)
	{
		id = players[i];
		steamId64(id, sid, charsmax(sid));
		pev(id, pev_origin, o);
		pev(id, pev_v_angle, a);
		// GoldSrc units are about 1/52 m (1 unit = 0.0192 m). z is up here, y is up in Valkyr.
		formatex(ev, charsmax(ev), "{^"type^":^"frame^",^"player^":%s,^"seq^":%d,^"client_time_ms^":%s,^"server_time_ms^":%s,^"position^":{^"x^":%.2f,^"y^":%.2f,^"z^":%.2f},^"yaw^":%.2f,^"pitch^":%.2f,^"on_ground^":%s,^"jump^":false}",
			sid, g_seq[id]++, ts, ts, o[0] * 0.0192, o[2] * 0.0192, o[1] * 0.0192, a[1], a[0], (pev(id, pev_flags) & FL_ONGROUND) ? "true" : "false");
		push(ev);
	}
}

econ(id, const res[], bal)
{
	new sid[24], ts[20], ev[EVLEN];
	steamId64(id, sid, charsmax(sid));
	nowMs(ts, charsmax(ts));
	formatex(ev, charsmax(ev), "{^"type^":^"economy^",^"player^":%s,^"server_time_ms^":%s,^"resource^":^"%s^",^"delta^":1,^"balance^":%d,^"reason^":^"^"}", sid, ts, res, bal);
	push(ev);
}

public OnKilled(victim, attacker)
{
	if (is_user_connected(victim)) econ(victim, "deaths", ++g_deaths[victim]);
	if (is_user_connected(attacker) && attacker != victim) econ(attacker, "kills", ++g_kills[attacker]);
}

public OnDamage(victim, inflictor, attacker, Float:damage, bits)
{
	if (!is_user_connected(attacker) || attacker == victim) return HAM_IGNORED;
	new sid[24], tid[24], ts[20], ev[EVLEN], Float:a[3], weap, body;
	get_user_attacker(victim, weap, body);
	steamId64(attacker, sid, charsmax(sid));
	steamId64(victim, tid, charsmax(tid));
	pev(attacker, pev_v_angle, a);
	nowMs(ts, charsmax(ts));
	formatex(ev, charsmax(ev), "{^"type^":^"shot^",^"player^":%s,^"server_time_ms^":%s,^"client_time_ms^":%s,^"weapon^":%d,^"yaw^":%.2f,^"pitch^":%.2f,^"target^":%s,^"bone^":^"%s^",^"latency_ms^":%d}",
		sid, ts, ts, get_user_weapon(attacker), a[1], a[0], tid, (body == HIT_HEAD) ? "head" : "body", get_user_ping_ms(attacker));
	push(ev);
	return HAM_IGNORED;
}

get_user_ping_ms(id) { new ping, loss; get_user_ping(id, ping, loss); return ping; }

public OnSay(id)
{
	new text[192];
	read_args(text, charsmax(text));
	econ(id, "chat_messages", ++g_chats[id]);
	return PLUGIN_CONTINUE;
}

public client_disconnected(id) { g_seq[id] = 0; g_kills[id] = 0; g_deaths[id] = 0; g_chats[id] = 0; }

public Flush()
{
	if (!g_count) return;
	new body[4096], path[200], n = 0;
	copy(body, charsmax(body), "{^"events^":[");
	while (g_count > 0 && n < 12 && strlen(body) + EVLEN < charsmax(body) - 4)
	{
		if (n) add(body, charsmax(body), ",");
		add(body, charsmax(body), g_queue[g_head]);
		g_head = (g_head + 1) % QMAX; g_count--; n++;
	}
	add(body, charsmax(body), "]}");
	formatex(path, charsmax(path), "%s/v1/matches/%s/events", g_url, g_match);
	new GripRequestOptions:opt = grip_create_default_options();
	new auth[80];
	formatex(auth, charsmax(auth), "Bearer %s", g_key);
	grip_options_add_header(opt, "Authorization", auth);
	grip_options_add_header(opt, "Content-Type", "application/json");
	grip_request(path, grip_body_from_string(body), GripRequestTypePost, "OnReply", opt);
	grip_destroy_options(opt);
}

public Poll()
{
	new path[200], auth[80];
	formatex(path, charsmax(path), "%s/v1/actions?since=%d", g_url, g_cursor);
	new GripRequestOptions:opt = grip_create_default_options();
	formatex(auth, charsmax(auth), "Bearer %s", g_key);
	grip_options_add_header(opt, "Authorization", auth);
	grip_request(path, Empty_GripBody, GripRequestTypeGet, "OnReply", opt);
	grip_destroy_options(opt);
}

public OnReply()
{
	if (grip_get_response_state() != GripResponseStateSuccessful) { g_dropped++; return; }
	if (grip_get_response_status_code() != GripHTTPStatusOk) return;
	g_sent++;
	new text[3072];
	grip_get_response_body_string(text, charsmax(text));
	new pos = 0, player[24], action[16], from;
	while ((from = containi(text[pos], "^"player^":")) != -1)
	{
		pos += from + 9;
		new n = 0;
		if (text[pos] == '"') pos++;
		while (text[pos] && text[pos] != ',' && text[pos] != '"' && text[pos] != '}' && n < 23) player[n++] = text[pos++];
		player[n] = 0;
		new a = containi(text[pos], "^"action^":^"");
		if (a == -1) break;
		pos += a + 10;
		n = 0;
		while (text[pos] && text[pos] != '"' && n < 15) action[n++] = text[pos++];
		action[n] = 0;
		Apply(player, action);
	}
}

Apply(const player[], const action[])
{
	if (rank(action) < rank(g_minAction)) return;
	new players[32], num, sid[24];
	get_players(players, num, "ch");
	for (new i = 0; i < num; i++)
	{
		steamId64(players[i], sid, charsmax(sid));
		if (!equal(sid, player)) continue;
		new name[32];
		get_user_name(players[i], name, charsmax(name));
		log_amx("verdict %s for %s", action, name);
		if (!g_enforce) return;
		if (equal(action, "kick") || equal(action, "restrict") || (equal(action, "ban") && !g_allowBan))
			server_cmd("kick #%d ^"Removed by the anti-cheat system^"", get_user_userid(players[i]));
		else if (equal(action, "ban"))
			server_cmd("amx_banip #%d 0 ^"valkyr^"", get_user_userid(players[i]));
	}
}
