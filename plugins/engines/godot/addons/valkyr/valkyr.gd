# Autoload "Valkyr". Server side only: does nothing unless the instance is a dedicated server
# (--headless) or you call Valkyr.start() yourself. Godot 4.x.
extends Node

signal verdict(player: String, action: String, reason: String, enforce: bool)

var base_url := "http://127.0.0.1:7420"
var api_key := "change-me"
var signing_secret := ""
var match_id := "godot-main"
var frame_hz := 4.0
var batch_size := 50
var max_queue := 5000
var max_attempts := 5
var min_action := "review"
var enforce := false
var dropped := 0

var _queue: Array = []
var _cursor := 0
var _busy := false
var _last_frame := {}
var _seq := {}
var _flush_t := 0.0
var _poll_t := 0.0
const ACTIONS := ["none", "log", "review", "shadow_queue", "kick", "restrict", "ban"]

func _ready() -> void:
	_load_config("user://valkyr.cfg")
	if DisplayServer.get_name() == "headless":
		start()
	else:
		set_process(false)

func start() -> void:
	set_process(true)

func _load_config(path: String) -> void:
	var cf := ConfigFile.new()
	if cf.load(path) != OK:
		cf.set_value("valkyr", "base_url", base_url)
		cf.set_value("valkyr", "api_key", api_key)
		cf.set_value("valkyr", "signing_secret", signing_secret)
		cf.set_value("valkyr", "match_id", match_id)
		cf.set_value("valkyr", "frame_hz", frame_hz)
		cf.set_value("valkyr", "min_action", min_action)
		cf.set_value("valkyr", "enforce", enforce)
		cf.save(path)
		return
	base_url = cf.get_value("valkyr", "base_url", base_url)
	api_key = cf.get_value("valkyr", "api_key", api_key)
	signing_secret = cf.get_value("valkyr", "signing_secret", signing_secret)
	match_id = cf.get_value("valkyr", "match_id", match_id)
	frame_hz = float(cf.get_value("valkyr", "frame_hz", frame_hz))
	min_action = cf.get_value("valkyr", "min_action", min_action)
	enforce = bool(cf.get_value("valkyr", "enforce", enforce))

## Stable account id -> u64 as a decimal string (FNV-1a 64). Use the Steam id as is when you have one.
static func player_id(account: String) -> String:
	var h := -3750763034362895579  # 0xcbf29ce484222325 as a signed int64
	for b in account.to_utf8_buffer():
		h = (h ^ b) * 0x100000001b3  # int64 arithmetic wraps like uint64
	return _u64(h)

static func _u64(v: int) -> String:
	if v >= 0:
		return str(v)
	var q: int = ((v >> 1) & 0x7FFFFFFFFFFFFFFF) / 5  # (v >>> 1) / 5 == unsigned v / 10
	var r: int = v - q * 10
	return str(q) + str(r)

func push(ev: Dictionary) -> void:
	if _queue.size() >= max_queue:
		_queue.pop_front()
		dropped += 1
	_queue.append(ev)

func frame(player: String, pos: Vector3, yaw: float, pitch: float, on_ground: bool) -> void:
	var now := Time.get_ticks_msec()
	if now - int(_last_frame.get(player, -100000)) < int(1000.0 / frame_hz):
		return
	_last_frame[player] = now
	var s: int = int(_seq.get(player, 0))
	_seq[player] = s + 1
	var t := int(Time.get_unix_time_from_system() * 1000.0)
	push({"type": "frame", "player": player, "seq": s, "client_time_ms": t, "server_time_ms": t,
		"position": {"x": pos.x, "y": pos.y, "z": pos.z}, "yaw": yaw, "pitch": pitch,
		"on_ground": on_ground, "jump": false})

func shot(player: String, weapon: int, yaw: float, pitch: float, target := "", bone := "") -> void:
	var t := int(Time.get_unix_time_from_system() * 1000.0)
	var ev := {"type": "shot", "player": player, "server_time_ms": t, "client_time_ms": t, "weapon": weapon,
		"yaw": yaw, "pitch": pitch, "latency_ms": 0}
	if target != "":
		ev["target"] = target
		ev["bone"] = bone
	push(ev)

func economy(player: String, resource: String, delta: float, balance: float, reason := "") -> void:
	push({"type": "economy", "player": player, "server_time_ms": int(Time.get_unix_time_from_system() * 1000.0),
		"resource": resource, "delta": delta, "balance": balance, "reason": reason})

func chat(player: String, length: int) -> void:
	economy(player, "chat_messages", 1, 0, "len=%d" % length)

func _process(delta: float) -> void:
	_flush_t += delta
	_poll_t += delta
	if _flush_t >= 0.5:
		_flush_t = 0.0
		_flush()
	if _poll_t >= 2.0:
		_poll_t = 0.0
		_poll()

func _headers(body: String) -> PackedStringArray:
	var h := PackedStringArray(["Authorization: Bearer " + api_key, "Content-Type: application/json"])
	if signing_secret != "":
		var t := str(int(Time.get_unix_time_from_system() * 1000.0))
		var c := Crypto.new()
		var mac := c.hmac_digest(HashingContext.HASH_SHA256, signing_secret.to_utf8_buffer(), (t + "." + body).to_utf8_buffer())
		h.append("Valkyr-Signature: t=%s,v1=%s" % [t, mac.hex_encode()])
	return h

func _flush() -> void:
	if _busy or _queue.is_empty():
		return
	var n := mini(batch_size, _queue.size())
	var batch := _queue.slice(0, n)
	_queue = _queue.slice(n)
	_send(batch, 1)

func _send(batch: Array, attempt: int) -> void:
	_busy = true
	var body := JSON.stringify({"events": batch})
	var req := HTTPRequest.new()
	add_child(req)
	req.request_completed.connect(func(result, code, _h, resp: PackedByteArray):
		req.queue_free()
		if (result != HTTPRequest.RESULT_SUCCESS or code >= 500 or code == 429):
			if attempt < max_attempts:
				await get_tree().create_timer(0.5 * pow(2, attempt - 1)).timeout
				_send(batch, attempt + 1)
				return
			dropped += batch.size()
		elif code == 200:
			_handle(resp.get_string_from_utf8(), "verdicts")
		_busy = false)
	req.request(base_url + "/v1/matches/" + match_id + "/events", _headers(body), HTTPClient.METHOD_POST, body)

func _poll() -> void:
	var req := HTTPRequest.new()
	add_child(req)
	req.request_completed.connect(func(result, code, _h, resp: PackedByteArray):
		req.queue_free()
		if result == HTTPRequest.RESULT_SUCCESS and code == 200:
			_handle(resp.get_string_from_utf8(), "actions"))
	req.request(base_url + "/v1/actions?since=%d" % _cursor, PackedStringArray(["Authorization: Bearer " + api_key]))

func _handle(text: String, key: String) -> void:
	# ids above 2^53 would lose precision as floats, so quote them before parsing
	var rx := RegEx.create_from_string("\"player\":\\s*(\\d+)")
	text = rx.sub(text, "\"player\":\"$1\"", true)
	var data = JSON.parse_string(text)
	if typeof(data) != TYPE_DICTIONARY or not data.has(key):
		return
	for v in data[key]:
		var action := str(v.get("action", "none"))
		if ACTIONS.find(action) < ACTIONS.find(min_action):
			continue
		if v.has("id"):
			_cursor = maxi(_cursor, int(v["id"]))
		verdict.emit(str(int(v.get("player", 0))), action, str(v.get("reason", "")), enforce)
