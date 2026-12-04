-- Server event firewall for roleplay platforms (FiveM, RedM, MTA:SA, GTA style script hosts).
-- Clients trigger server events with arguments the server never validated. This module checks the
-- arguments against a schema, rate limits per player and event, checks distance and origin, serves
-- honeypot events only cheat menus call, and keeps a log of blocked calls.
-- Portable Lua 5.1+. MIT OR Apache-2.0. Keep identical in every package (tools/sync.py).
local F = {}
F.__index = F

--- o: now_ms(), log(msg), on_block(info), on_strikes(src, info), player_pos(src) -> {x,y,z}|nil,
--- strikes_limit (default 5), strike_window_ms (default 60000), max_log (default 200).
function F.new(o)
  return setmetatable({
    o = o, rules = {}, honey = {}, buckets = {}, last = {}, strikes = {}, ring = {}, blocked = 0,
  }, F)
end

--- spec.args: list of {t=type, ...}; type is number, string, boolean, table or any.
---   number: min, max, int=true   string: max_len, pattern, one_of={...}   table: max_keys, max_depth
---   optional=true on an argument allows nil.
--- spec.rate: {max=, per_ms=}    spec.cooldown_ms    spec.near: {x,y,z,r} or function(src) -> same
--- spec.allow(src) -> bool for role checks.
function F:rule(name, spec)
  spec.args = spec.args or {}
  spec.rate = spec.rate or { max = 10, per_ms = 1000 }
  self.rules[name] = spec
end

function F:honeypot(name) self.honey[name] = true end
function F:is_honeypot(name) return self.honey[name] == true end

local function depth_ok(t, max_depth, max_keys)
  local keys = 0
  local function walk(v, d)
    if d > max_depth then return false end
    for _, x in pairs(v) do
      keys = keys + 1
      if keys > max_keys then return false end
      if type(x) == "table" and not walk(x, d + 1) then return false end
      if type(x) == "function" or type(x) == "userdata" then return false end
    end
    return true
  end
  return walk(t, 1)
end

local function check_arg(spec, v, i)
  if v == nil then
    if spec.optional then return true end
    return false, "arg" .. i .. " missing"
  end
  local t = spec.t or "any"
  if t ~= "any" and type(v) ~= t then return false, "arg" .. i .. " is " .. type(v) .. ", want " .. t end
  if t == "number" then
    if v ~= v or v == math.huge or v == -math.huge then return false, "arg" .. i .. " not finite" end
    if spec.int and v ~= math.floor(v) then return false, "arg" .. i .. " not an integer" end
    if spec.min and v < spec.min then return false, "arg" .. i .. " below " .. spec.min end
    if spec.max and v > spec.max then return false, "arg" .. i .. " above " .. spec.max end
  elseif t == "string" then
    if #v > (spec.max_len or 256) then return false, "arg" .. i .. " too long" end
    if spec.pattern and not v:find(spec.pattern) then return false, "arg" .. i .. " pattern" end
    if spec.one_of then
      local ok = false
      for _, x in ipairs(spec.one_of) do if x == v then ok = true break end end
      if not ok then return false, "arg" .. i .. " not allowed" end
    end
  elseif t == "table" then
    if not depth_ok(v, spec.max_depth or 4, spec.max_keys or 64) then return false, "arg" .. i .. " table too large" end
  elseif t == "any" and type(v) == "table" then
    if not depth_ok(v, 4, 128) then return false, "arg" .. i .. " table too large" end
  end
  return true
end

function F:_block(src, name, reason, severity)
  self.blocked = self.blocked + 1
  local now = self.o.now_ms()
  local info = { src = src, event = name, reason = reason, severity = severity or 0.5, at = now }
  local max = self.o.max_log or 200
  self.ring[#self.ring + 1] = info
  if #self.ring > max then table.remove(self.ring, 1) end
  if self.o.log then self.o.log(string.format("blocked %s from %s: %s", name, tostring(src), reason)) end
  if self.o.on_block then self.o.on_block(info) end
  local limit, win = self.o.strikes_limit or 5, self.o.strike_window_ms or 60000
  local s = self.strikes[src]
  if not s or now - s.first > win then s = { first = now, n = 0 }; self.strikes[src] = s end
  s.n = s.n + 1
  if s.n >= limit and self.o.on_strikes then
    s.n = 0
    self.o.on_strikes(src, info)
  end
  return false, reason
end

--- Checks one call. Returns true, or false and the reason (the call was logged and counted).
function F:check(src, name, ...)
  if self.honey[name] then return self:hit(src, name) end
  local spec = self.rules[name]
  if not spec then
    if self.o.strict then return self:_block(src, name, "unknown event", 0.4) end
    return true
  end
  local now = self.o.now_ms()
  local n = select("#", ...)
  if n > #spec.args + 1 then return self:_block(src, name, "too many arguments (" .. n .. ")", 0.6) end
  for i, a in ipairs(spec.args) do
    local ok, why = check_arg(a, (select(i, ...)), i)
    if not ok then return self:_block(src, name, why, 0.7) end
  end
  local key = tostring(src) .. "|" .. name
  local b = self.buckets[key]
  if not b or now - b.t0 >= spec.rate.per_ms then b = { t0 = now, n = 0 }; self.buckets[key] = b end
  b.n = b.n + 1
  if b.n > spec.rate.max then return self:_block(src, name, "rate limit " .. spec.rate.max .. "/" .. spec.rate.per_ms .. "ms", 0.6) end
  if spec.cooldown_ms then
    local l = self.last[key]
    if l and now - l < spec.cooldown_ms then return self:_block(src, name, "cooldown", 0.5) end
    self.last[key] = now
  end
  if spec.allow and not spec.allow(src) then return self:_block(src, name, "not allowed for this player", 0.8) end
  if spec.near then
    local zone = type(spec.near) == "function" and spec.near(src) or spec.near
    local pos = self.o.player_pos and self.o.player_pos(src)
    if zone and pos then
      local dx, dy, dz = pos.x - zone.x, pos.y - zone.y, pos.z - zone.z
      if dx * dx + dy * dy + dz * dz > zone.r * zone.r then
        return self:_block(src, name, "too far from the action point", 0.8)
      end
    end
  end
  return true
end

--- A decoy event was called. Only code that scans client scripts or brute forces names does that.
function F:hit(src, name)
  self:_block(src, name, "honeypot", 1.0)
  if self.o.on_honeypot then self.o.on_honeypot(src, name) end
  return false, "honeypot"
end

--- Returns a handler that checks first: fw:wrap("shop:buy", function(src, item, count) ... end)
function F:wrap(name, handler)
  return function(src, ...)
    if self:check(src, name, ...) then return handler(src, ...) end
  end
end

function F:forget(src)
  self.strikes[src] = nil
  local prefix = tostring(src) .. "|"
  for k in pairs(self.buckets) do if k:sub(1, #prefix) == prefix then self.buckets[k] = nil; self.last[k] = nil end end
end

function F:recent(n)
  local out = {}
  for i = math.max(1, #self.ring - (n or 20) + 1), #self.ring do out[#out + 1] = self.ring[i] end
  return out
end

return F
