-- Entity and state checks for roleplay platforms: teleport, noclip, godmode, health and armor
-- limits, spectate abuse, spawn limits, blacklisted models, explosions, fire, weapons not owned.
-- Pure functions over snapshots the host collects, so they are testable and engine independent.
-- Portable Lua 5.1+. MIT OR Apache-2.0. Keep identical in every package (tools/sync.py).
local S = {}
S.__index = S

local DEFAULTS = {
  max_speed_foot = 11.0,       -- m/s, sprint with a speed boost
  max_speed_vehicle = 95.0,    -- m/s
  teleport_slack = 1.6,
  teleport_min_dist = 30.0,    -- m, jumps below this are never flagged
  grace_ms = 4000,             -- after spawn or an authorized teleport
  noclip_ticks = 4,
  godmode_hits = 3,            -- damage events without a health drop
  max_health_over = 0.5,
  max_armor = 100,
  spawn_per_minute = { vehicle = 6, object = 20, ped = 4 },
  spawn_concurrent = { vehicle = 3, object = 25, ped = 5 },
  explosion_per_minute = 6,
  fire_per_minute = 20,
  blacklist = { vehicle = {}, object = {}, ped = {}, explosion = {}, weapon = {} },
}

local function merge(dst, src)
  for k, v in pairs(src or {}) do
    if type(v) == "table" and type(dst[k]) == "table" then merge(dst[k], v) else dst[k] = v end
  end
  return dst
end

local function copy(t)
  local o = {}
  for k, v in pairs(t) do o[k] = type(v) == "table" and copy(v) or v end
  return o
end

function S.new(cfg)
  return setmetatable({ cfg = merge(copy(DEFAULTS), cfg), p = {}, now_ms = (cfg and cfg.now_ms) or os.time }, S)
end

local function st(self, player)
  local s = self.p[player]
  if not s then
    s = { hits = 0, noclip = 0, spawns = {}, live = { vehicle = 0, object = 0, ped = 0 }, boom = {}, fire = {}, grace_until = 0 }
    self.p[player] = s
  end
  return s
end

function S:forget(player) self.p[player] = nil end

local function finding(rule, sev, summary) return { rule = rule, severity = sev, summary = summary } end

local function prune(list, now, win)
  while #list > 0 and now - list[1] >= win do table.remove(list, 1) end
end

--- A spawn, respawn or teleport the server allowed. Resets movement history.
function S:authorize_move(player, now, extra_ms)
  local s = st(self, player)
  s.grace_until = now + (extra_ms or self.cfg.grace_ms)
  s.prev = nil
  s.noclip = 0
end

--- The player took damage that the server saw (weapon event, fall, explosion).
function S:damage_taken(player, amount)
  local s = st(self, player)
  if amount and amount > 0 then s.pending_damage = (s.pending_damage or 0) + 1 end
end

--- snap: t (ms), pos {x,y,z}, health, max_health, armor, in_vehicle, on_ground, free_fall (falling,
--- parachute, swimming, ladder: anything that legitimately leaves the ground), invincible (the
--- platform flag, nil when unknown), spectating, admin, noclip_ok (staff in a tool).
--- Returns a list of findings {rule, severity, summary}.
function S:observe(player, snap)
  local c, s, out = self.cfg, st(self, player), {}
  local prev = s.prev
  if snap.admin or snap.noclip_ok then
    s.prev = snap
    return out
  end
  if snap.invincible then
    out[#out + 1] = finding("state.godmode_flag", 0.9, "invincibility flag set outside admin mode")
  end
  if snap.max_health and snap.health and snap.health > snap.max_health + c.max_health_over then
    out[#out + 1] = finding("state.health_over_max", 0.8, string.format("health %.1f above max %.1f", snap.health, snap.max_health))
  end
  if snap.armor and snap.armor > c.max_armor then
    out[#out + 1] = finding("state.armor_over_max", 0.8, string.format("armor %.1f above %d", snap.armor, c.max_armor))
  end
  if snap.spectating then
    out[#out + 1] = finding("state.spectate", 0.7, "spectating without staff rights")
  end
  if prev and snap.t > prev.t and snap.t > s.grace_until then
    local dt = (snap.t - prev.t) / 1000
    local dx, dy, dz = snap.pos.x - prev.pos.x, snap.pos.y - prev.pos.y, snap.pos.z - prev.pos.z
    local dist = math.sqrt(dx * dx + dy * dy + dz * dz)
    local limit = (snap.in_vehicle and c.max_speed_vehicle or c.max_speed_foot) * c.teleport_slack
    if dist > c.teleport_min_dist and dist / dt > limit then
      out[#out + 1] = finding("state.teleport", 0.9, string.format("moved %.0f m in %.2f s (%.0f m/s)", dist, dt, dist / dt))
    end
    -- noclip: needs on_ground == false from the host (nil means the host cannot tell, rule off)
    local horiz = math.sqrt(dx * dx + dy * dy) / dt
    if not snap.in_vehicle and snap.on_ground == false and not snap.free_fall and horiz > 2.5 and math.abs(dz) < 0.3 then
      s.noclip = s.noclip + 1
      if s.noclip >= c.noclip_ticks then
        out[#out + 1] = finding("state.noclip", 0.85, string.format("level flight on foot for %d ticks at %.1f m/s", s.noclip, horiz))
        s.noclip = 0
      end
    else
      s.noclip = 0
    end
    -- godmode by delta: damage events keep arriving while health never drops
    if snap.health and prev.health then
      if snap.health < prev.health then
        s.hits = 0
        s.pending_damage = 0
      elseif (s.pending_damage or 0) > 0 then
        s.hits = s.hits + s.pending_damage
        s.pending_damage = 0
        if s.hits >= c.godmode_hits then
          out[#out + 1] = finding("state.godmode_delta", 0.85, s.hits .. " damage events without a health drop")
          s.hits = 0
        end
      end
    end
  end
  s.prev = snap
  return out
end

--- Entity creation by a player. kind: vehicle, object, ped. model: name or hash as a string.
function S:spawn(player, kind, model, now)
  local c, s, out = self.cfg, st(self, player), {}
  local bl = c.blacklist[kind] or {}
  if bl[tostring(model)] then
    out[#out + 1] = finding("entity.blacklisted_model", 0.95, kind .. " model " .. tostring(model) .. " is blacklisted")
  end
  local list = s.spawns[kind]
  if not list then list = {}; s.spawns[kind] = list end
  prune(list, now, 60000)
  list[#list + 1] = now
  if #list > (c.spawn_per_minute[kind] or 10) then
    out[#out + 1] = finding("entity.spawn_rate", 0.8, kind .. " spawns: " .. #list .. " in a minute")
  end
  s.live[kind] = (s.live[kind] or 0) + 1
  if s.live[kind] > (c.spawn_concurrent[kind] or 10) then
    out[#out + 1] = finding("entity.spawn_live", 0.7, s.live[kind] .. " live " .. kind .. " entities from one player")
  end
  return out
end

function S:despawn(player, kind)
  local s = st(self, player)
  if (s.live[kind] or 0) > 0 then s.live[kind] = s.live[kind] - 1 end
end

function S:explosion(player, etype, now)
  local c, s, out = self.cfg, st(self, player), {}
  if c.blacklist.explosion[tostring(etype)] then
    out[#out + 1] = finding("entity.blacklisted_explosion", 0.95, "explosion type " .. tostring(etype) .. " is blacklisted")
  end
  prune(s.boom, now, 60000)
  s.boom[#s.boom + 1] = now
  if #s.boom > c.explosion_per_minute then
    out[#out + 1] = finding("entity.explosion_rate", 0.9, #s.boom .. " explosions in a minute")
  end
  return out
end

function S:fire(player, now)
  local c, s, out = self.cfg, st(self, player), {}
  prune(s.fire, now, 60000)
  s.fire[#s.fire + 1] = now
  if #s.fire > c.fire_per_minute then
    out[#out + 1] = finding("entity.fire_rate", 0.8, #s.fire .. " fires in a minute")
  end
  return out
end

--- owned: set of weapon names or hashes (as strings) the player holds according to the server.
function S:weapon_fired(player, weapon, owned)
  local out = {}
  local w = tostring(weapon)
  if self.cfg.blacklist.weapon[w] then
    out[#out + 1] = finding("weapon.blacklisted", 0.95, "weapon " .. w .. " is blacklisted")
  elseif owned and not owned[w] then
    out[#out + 1] = finding("weapon.not_owned", 0.85, "fired " .. w .. " which the server never gave")
  end
  return out
end

return S
