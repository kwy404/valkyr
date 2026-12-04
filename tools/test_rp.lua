-- Executed by tools/test_lua.py (package.path already includes shared/lua).
local F = require("rp_firewall")
local S = require("rp_state")

local clock, blocked, strikes, hits = 1000, {}, 0, 0
local fw = F.new({
  now_ms = function() return clock end,
  on_block = function(i) blocked[#blocked + 1] = i end,
  on_strikes = function() strikes = strikes + 1 end,
  on_honeypot = function() hits = hits + 1 end,
  strikes_limit = 3,
  player_pos = function() return { x = 100, y = 0, z = 0 } end,
})
fw:rule("shop:buy", {
  args = { { t = "string", one_of = { "bread", "water" } }, { t = "number", int = true, min = 1, max = 10 } },
  rate = { max = 2, per_ms = 1000 },
  near = { x = 0, y = 0, z = 0, r = 5 },
})
fw:rule("job:pay", { args = { { t = "number", min = 0, max = 500 } }, rate = { max = 2, per_ms = 1000 } })
fw:honeypot("bait:addMoney")

assert(fw:check(1, "job:pay", 100))
assert(not fw:check(1, "job:pay", 100000))            -- above max
assert(not fw:check(1, "job:pay", "100"))             -- wrong type
assert(not fw:check(1, "job:pay", 0 / 0))             -- NaN
assert(not fw:check(1, "job:pay", 5, "extra", "x"))   -- too many arguments
assert(not fw:check(2, "shop:buy", "bread", 1))       -- player is 100 m away
assert(not fw:check(2, "shop:buy", "gold", 1))        -- not in one_of
assert(#blocked >= 6)
assert(strikes >= 1)                                  -- 3 strikes in the window
assert(not fw:check(3, "bait:addMoney", 999999))      -- honeypot
assert(hits == 1)
assert(fw:check(4, "job:pay", 10) and fw:check(4, "job:pay", 10))
assert(not fw:check(4, "job:pay", 10))                -- rate limited (3rd in 1 s)
clock = clock + 1500
assert(fw:check(4, "job:pay", 10))                    -- bucket reset
local wrapped = fw:wrap("job:pay", function(src, n) return n * 2 end)
assert(wrapped(5, 20) == 40)

local st = S.new({ now_ms = function() return clock end, blacklist = { vehicle = { rhino = true } } })
local function snap(t, x, extra)
  local s = { t = t, pos = { x = x, y = 0, z = 0 }, health = 200, max_health = 200, armor = 0, on_ground = true }
  for k, v in pairs(extra or {}) do s[k] = v end
  return s
end
assert(#st:observe(1, snap(0, 0)) == 0)
local f = st:observe(1, snap(1000, 400))                  -- 400 m in 1 s on foot
assert(f[1] and f[1].rule == "state.teleport")
st:authorize_move(1, 2000)
assert(#st:observe(1, snap(2500, 5000)) == 0)             -- inside the grace window
assert(#st:observe(2, snap(0, 0, { invincible = true })) == 1)
assert(#st:observe(3, snap(0, 0, { armor = 250 })) == 1)
-- noclip: level movement, no ground, not falling
local res
for i = 0, 6 do
  res = st:observe(4, { t = i * 1000, pos = { x = i * 6, y = 0, z = 50 }, on_ground = false, health = 200, max_health = 200 })
end
local seen = false
for i = 0, 6 do end
st:forget(4)
local n = 0
for i = 0, 6 do
  for _, x in ipairs(st:observe(4, { t = 10000 + i * 1000, pos = { x = i * 6, y = 0, z = 50 }, on_ground = false, health = 200, max_health = 200 })) do
    if x.rule == "state.noclip" then n = n + 1 end
  end
end
assert(n >= 1)
-- godmode by delta
st:forget(5)
st:observe(5, snap(0, 0))
local gm = 0
for i = 1, 4 do
  st:damage_taken(5, 20)
  for _, x in ipairs(st:observe(5, snap(i * 1000, 0))) do if x.rule == "state.godmode_delta" then gm = gm + 1 end end
end
assert(gm >= 1)
-- spawns, models, explosions, weapons
assert(st:spawn(6, "vehicle", "rhino", 0)[1].rule == "entity.blacklisted_model")
local last
for i = 1, 8 do last = st:spawn(7, "vehicle", "adder", i * 100) end
assert(#last >= 1)
for i = 1, 8 do last = st:explosion(8, 2, i * 100) end
assert(last[1].rule == "entity.explosion_rate")
assert(st:weapon_fired(9, "WEAPON_RPG", { WEAPON_PISTOL = true })[1].rule == "weapon.not_owned")
assert(#st:weapon_fired(9, "WEAPON_PISTOL", { WEAPON_PISTOL = true }) == 0)
