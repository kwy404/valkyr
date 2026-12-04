-- Valkyr portable Lua core: JSON, client (batching, rate limit, retry, signing, polling).
-- Runs on Lua 5.1 to 5.5, LuaJIT and Luau. No engine calls: the host injects http, now_ms, after, hmac.
-- MIT OR Apache-2.0. Protocol: docs/PROTOCOL.md. Keep identical in every package (tools/sync.py).
local V = {}

-- ---------- ids and JSON ----------

local U64 = {}
U64.__index = U64

--- Wraps a decimal string so it is written as a bare integer (ids above 2^53 stay exact).
function V.u64(s)
  if type(s) == "number" then s = string.format("%.0f", s) end
  return setmetatable({ s = tostring(s) }, U64)
end

local ARRAY = {}
--- Marks a table as a JSON array (needed for empty arrays).
function V.array(t)
  return setmetatable(t or {}, ARRAY)
end

local escapes = { ['"'] = '\\"', ["\\"] = "\\\\", ["\n"] = "\\n", ["\r"] = "\\r", ["\t"] = "\\t" }
local function esc(s)
  return '"' .. s:gsub('[%c"\\]', function(c)
    return escapes[c] or string.format("\\u%04x", c:byte())
  end) .. '"'
end

local function num(n)
  if n ~= n or n == math.huge or n == -math.huge then return "0" end
  if n == math.floor(n) and math.abs(n) < 1e15 then return string.format("%d", n) end
  return string.format("%.14g", n)
end

local function enc(v, out)
  local t = type(v)
  if t == "nil" then out[#out + 1] = "null"
  elseif t == "boolean" then out[#out + 1] = v and "true" or "false"
  elseif t == "number" then out[#out + 1] = num(v)
  elseif t == "string" then out[#out + 1] = esc(v)
  elseif t == "table" then
    local mt = getmetatable(v)
    if mt == U64 then out[#out + 1] = v.s
    elseif mt == ARRAY or (#v > 0 and next(v, #v) == nil) then
      out[#out + 1] = "["
      for i = 1, #v do
        if i > 1 then out[#out + 1] = "," end
        enc(v[i], out)
      end
      out[#out + 1] = "]"
    else
      out[#out + 1] = "{"
      local first = true
      local keys = {}
      for k in pairs(v) do keys[#keys + 1] = tostring(k) end
      table.sort(keys)
      for _, k in ipairs(keys) do
        local val = v[k]
        if val == nil then val = v[tonumber(k)] end
        if not first then out[#out + 1] = "," end
        first = false
        out[#out + 1] = esc(k) .. ":"
        enc(val, out)
      end
      out[#out + 1] = "}"
    end
  else
    out[#out + 1] = "null"
  end
end

function V.encode(v)
  local out = {}
  enc(v, out)
  return table.concat(out)
end

local function skip(s, i)
  local _, e = s:find("^[ \t\r\n]*", i)
  return e + 1
end

local dec

local function dec_str(s, i)
  local out, j = {}, i + 1
  while true do
    local c = s:sub(j, j)
    if c == "" then error("unterminated string") end
    if c == '"' then return table.concat(out), j + 1 end
    if c == "\\" then
      local e = s:sub(j + 1, j + 1)
      if e == "u" then
        local cp = tonumber(s:sub(j + 2, j + 5), 16)
        if cp < 128 then out[#out + 1] = string.char(cp)
        elseif cp < 2048 then out[#out + 1] = string.char(192 + math.floor(cp / 64), 128 + cp % 64)
        else out[#out + 1] = string.char(224 + math.floor(cp / 4096), 128 + math.floor(cp / 64) % 64, 128 + cp % 64) end
        j = j + 6
      else
        local map = { n = "\n", r = "\r", t = "\t", b = "\b", f = "\f" }
        out[#out + 1] = map[e] or e
        j = j + 2
      end
    else
      out[#out + 1] = c
      j = j + 1
    end
  end
end

dec = function(s, i)
  i = skip(s, i)
  local c = s:sub(i, i)
  if c == "{" then
    local t = {}
    i = skip(s, i + 1)
    if s:sub(i, i) == "}" then return t, i + 1 end
    while true do
      i = skip(s, i)
      local k
      k, i = dec_str(s, i)
      i = skip(s, i)
      if s:sub(i, i) ~= ":" then error("expected : at " .. i) end
      t[k], i = dec(s, i + 1)
      i = skip(s, i)
      local d = s:sub(i, i)
      i = i + 1
      if d == "}" then return t, i end
      if d ~= "," then error("expected , or } at " .. i) end
    end
  elseif c == "[" then
    local t = setmetatable({}, ARRAY)
    i = skip(s, i + 1)
    if s:sub(i, i) == "]" then return t, i + 1 end
    while true do
      local v
      v, i = dec(s, i)
      t[#t + 1] = v
      i = skip(s, i)
      local d = s:sub(i, i)
      i = i + 1
      if d == "]" then return t, i end
      if d ~= "," then error("expected , or ] at " .. i) end
    end
  elseif c == '"' then
    return dec_str(s, i)
  elseif s:sub(i, i + 3) == "true" then return true, i + 4
  elseif s:sub(i, i + 4) == "false" then return false, i + 5
  elseif s:sub(i, i + 3) == "null" then return nil, i + 4
  else
    local m = s:match("^-?%d+%.?%d*[eE]?[+-]?%d*", i)
    if not m or m == "" then error("bad json at " .. i) end
    local digits = m:gsub("^-", "")
    -- long integers stay decimal strings so ids are exact
    if #digits >= 16 and not m:find("[%.eE]") then return m, i + #m end
    return tonumber(m), i + #m
  end
end

--- Decodes JSON. Integers with 16 or more digits come back as strings.
function V.decode(s)
  local v, i = dec(s, 1)
  i = skip(s, i)
  if i <= #s then error("trailing data at " .. i) end
  return v
end

-- ---------- ids ----------

--- 52 bit id from the hex of a SHA-256 of an account string (for platforms without int64).
function V.id52(sha256_hex)
  return string.format("%.0f", tonumber(sha256_hex:sub(1, 13), 16))
end

local ACTIONS = { none = 0, log = 1, review = 2, shadow_queue = 3, kick = 4, restrict = 5, ban = 6 }
V.ACTIONS = ACTIONS
function V.rank(a) return ACTIONS[a] or 0 end

-- ---------- client ----------

local DEFAULTS = {
  base_url = "http://127.0.0.1:7420", api_key = "", signing_secret = "", match_id = "default",
  batch_size = 50, flush_interval_ms = 500, frame_hz = 4, max_events_per_second = 60, max_queue = 5000,
  max_attempts = 5, retry_base_ms = 500, poll_interval_ms = 2000, min_action = "review",
  enforce = false, allow_ban = false, restrict_minutes = 1440, ping_warn_ms = 250,
}

local Client = {}
Client.__index = Client

--- opts: the DEFAULTS keys plus on_verdict(v, ctx), log(msg), http(method, url, headers, body, cb),
--- now_ms(), after(ms, fn), hmac(secret, message) -> lowercase hex.
function V.new(opts)
  local o = {}
  for k, d in pairs(DEFAULTS) do
    if opts[k] ~= nil then o[k] = opts[k] else o[k] = d end
  end
  o.on_verdict, o.log, o.http, o.now_ms, o.after, o.hmac = opts.on_verdict, opts.log or function() end,
    opts.http, opts.now_ms, opts.after, opts.hmac
  local c = setmetatable({
    o = o, queue = {}, head = 1, dropped = 0, sent = 0, cursor = 0, inflight = false,
    seq = {}, last_frame = {}, budget = {}, counters = {}, seen = {}, seen_n = 0,
    last_flush = 0, last_poll = 0,
  }, Client)
  return c
end

function Client:_push(ev)
  local n = #self.queue - self.head + 1
  if n >= self.o.max_queue then
    self.queue[self.head] = false
    self.head = self.head + 1
    self.dropped = self.dropped + 1
  end
  self.queue[#self.queue + 1] = ev
end

function Client:_allow(player)
  local sec = math.floor(self.o.now_ms() / 1000)
  local b = self.budget[player]
  if not b or b.sec ~= sec then b = { sec = sec, n = 0 }; self.budget[player] = b end
  b.n = b.n + 1
  return b.n <= self.o.max_events_per_second
end

local function pos(p) return { x = p.x + 0.0, y = p.y + 0.0, z = p.z + 0.0 } end

--- player ids are decimal strings.
function Client:spawn(player, p, team)
  self:_push({ type = "spawn", player = V.u64(player), server_time_ms = self.o.now_ms(), position = pos(p), team = team or 0 })
end

function Client:frame(player, p, yaw, pitch, on_ground, jump)
  local now = self.o.now_ms()
  if self.last_frame[player] and now - self.last_frame[player] < 1000 / self.o.frame_hz then return false end
  self.last_frame[player] = now
  local s = self.seq[player] or 0
  self.seq[player] = s + 1
  self:_push({
    type = "frame", player = V.u64(player), seq = s, client_time_ms = now, server_time_ms = now,
    position = pos(p), yaw = yaw or 0, pitch = pitch or 0, on_ground = on_ground and true or false, jump = jump and true or false,
  })
  return true
end

function Client:shot(player, t)
  if not self:_allow(player) then return end
  local now = self.o.now_ms()
  local ev = {
    type = "shot", player = V.u64(player), server_time_ms = now, client_time_ms = now, weapon = t.weapon or 0,
    yaw = t.yaw or 0, pitch = t.pitch or 0, latency_ms = t.latency_ms or 0,
  }
  if t.target then ev.target = V.u64(t.target) end
  if t.bone then ev.bone = t.bone end
  self:_push(ev)
end

function Client:ability(player, id)
  if self:_allow(player) then
    self:_push({ type = "ability", player = V.u64(player), server_time_ms = self.o.now_ms(), ability = id })
  end
end

function Client:economy(player, resource, delta, balance, reason)
  if self:_allow(player) then
    self:_push({ type = "economy", player = V.u64(player), server_time_ms = self.o.now_ms(), resource = resource,
      delta = delta, balance = balance, reason = reason or "" })
  end
end

function Client:counter(player, resource, reason)
  local k = player .. ":" .. resource
  local n = (self.counters[k] or 0) + 1
  self.counters[k] = n
  self:economy(player, resource, 1, n, reason)
end

function Client:kill(killer) self:counter(killer, "kills", "") end
function Client:death(victim) self:counter(victim, "deaths", "") end
function Client:chat(player, len) self:counter(player, "chat_messages", "len=" .. tostring(len)) end

function Client:item(item_id, action, from, to)
  local ev = { type = "item", server_time_ms = self.o.now_ms(), item = V.u64(item_id), action = action }
  if from then ev.from = V.u64(from) end
  if to then ev.to = V.u64(to) end
  self:_push(ev)
end

function Client:sound(player, p, radius)
  if self:_allow(player) then
    self:_push({ type = "sound", player = V.u64(player), server_time_ms = self.o.now_ms(), position = pos(p), radius = radius })
  end
end

function Client:profile(player, fields)
  local ev = { type = "profile", player = V.u64(player), server_time_ms = self.o.now_ms() }
  for k, v in pairs(fields or {}) do ev[k] = v end
  self:_push(ev)
end

--- Hints for the engine: problems (protocol) and signals (suspicious behaviour).
function Client:client_signal(player, signals, problems)
  self:_push({ type = "client", player = V.u64(player), server_time_ms = self.o.now_ms(),
    problems = V.array(problems or {}), signals = V.array(signals) })
end

function Client:ping(player, ping_ms, loss_pct)
  local s = {}
  if ping_ms > self.o.ping_warn_ms then s[#s + 1] = "high_ping" end
  if (loss_pct or 0) > 5 then s[#s + 1] = "packet_loss" end
  if #s > 0 and self:_allow(player) then self:client_signal(player, s) end
end

function Client:_request(method, path, body, cb, attempt, delay)
  attempt = attempt or 1
  delay = delay or self.o.retry_base_ms
  local o = self.o
  local headers = { ["Authorization"] = "Bearer " .. o.api_key, ["Content-Type"] = "application/json" }
  if body and o.signing_secret ~= "" and o.hmac then
    local t = o.now_ms()
    headers["Valkyr-Signature"] = string.format("t=%.0f,v1=%s", t, o.hmac(o.signing_secret, string.format("%.0f", t) .. "." .. body))
  end
  local url = o.base_url:gsub("/+$", "") .. path
  o.http(method, url, headers, body, function(status, text)
    status = tonumber(status) or 0
    if status >= 200 and status < 300 then return cb(true, text) end
    local retry = status == 0 or status == 429 or status >= 500
    if retry and attempt < o.max_attempts then
      return o.after(delay, function() self:_request(method, path, body, cb, attempt + 1, delay * 2) end)
    end
    o.log("valkyr http " .. tostring(status) .. ": " .. tostring(text))
    cb(false, text)
  end)
end

function Client:_verdicts(text)
  local ok, d = pcall(V.decode, text)
  if not ok or type(d) ~= "table" then return end
  for _, v in ipairs(d.verdicts or {}) do self:_dispatch(v) end
end

function Client:_dispatch(v)
  if V.rank(v.action) < V.rank(self.o.min_action) then return end
  local key = tostring(v.player) .. ":" .. tostring(v.action) .. ":" .. tostring(v.reason or v.server_time_ms or "")
  if self.seen[key] then return end
  self.seen[key] = true
  self.seen_n = self.seen_n + 1
  if self.seen_n > 4096 then self.seen, self.seen_n = {}, 0 end
  if self.o.on_verdict then
    local ok, err = pcall(self.o.on_verdict, v, {
      enforce = self.o.enforce, allow_ban = self.o.allow_ban, restrict_minutes = self.o.restrict_minutes })
    if not ok then self.o.log("verdict handler: " .. tostring(err)) end
  end
end

--- Sends queued events in batches, one request in flight.
function Client:flush()
  if self.inflight then return end
  local n = #self.queue - self.head + 1
  if n <= 0 then return end
  local take = math.min(n, self.o.batch_size)
  local batch = {}
  for i = 0, take - 1 do
    local ev = self.queue[self.head + i]
    if ev then batch[#batch + 1] = ev end
    self.queue[self.head + i] = false
  end
  self.head = self.head + take
  if self.head > 1024 then -- compact
    local nq = {}
    for i = self.head, #self.queue do nq[#nq + 1] = self.queue[i] end
    self.queue, self.head = nq, 1
  end
  if #batch == 0 then return end
  self.inflight = true
  local body = V.encode({ events = V.array(batch) })
  self:_request("POST", "/v1/matches/" .. self.o.match_id .. "/events", body, function(ok, text)
    self.inflight = false
    if ok then
      self.sent = self.sent + #batch
      self:_verdicts(text)
      self:flush()
    else
      self.dropped = self.dropped + #batch
    end
  end)
end

function Client:poll()
  self:_request("GET", "/v1/actions?since=" .. string.format("%.0f", self.cursor), nil, function(ok, text)
    if not ok then return end
    local good, d = pcall(V.decode, text)
    if not good or type(d) ~= "table" then return end
    for _, a in ipairs(d.actions or {}) do
      if type(a.id) == "number" and a.id > self.cursor then self.cursor = a.id end
      self:_dispatch({ player = a.player, action = a.action, reason = a.reason })
    end
    if type(d.cursor) == "number" and d.cursor > self.cursor then self.cursor = d.cursor end
  end)
end

function Client:end_match()
  self:_push({ type = "match_end", server_time_ms = self.o.now_ms() })
  self:flush()
  self:_request("POST", "/v1/matches/" .. self.o.match_id .. "/end", "{}", function(ok, text)
    if ok then self:_verdicts(text) end
  end)
end

--- Call every 100 to 250 ms from the host scheduler.
function Client:tick()
  local now = self.o.now_ms()
  local pending = #self.queue - self.head + 1
  if pending >= self.o.batch_size or (pending > 0 and now - self.last_flush >= self.o.flush_interval_ms) then
    self.last_flush = now
    self:flush()
  end
  if now - self.last_poll >= self.o.poll_interval_ms then
    self.last_poll = now
    self:poll()
  end
end

return V
