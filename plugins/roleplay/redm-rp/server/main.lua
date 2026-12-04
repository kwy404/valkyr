-- Bootstrap: libraries, Valkyr client, id map, reporting, verdict handling, tick loops.
local res = GetCurrentResourceName()

local function use(name)
  local src = LoadResourceFile(res, 'lib/' .. name .. '.lua')
  assert(src, 'missing lib/' .. name .. '.lua')
  return assert(load(src, '@' .. res .. '/lib/' .. name .. '.lua'))()
end

local V = use('valkyr_core')
local H = use('sha256_native')
local F = use('rp_firewall')
local S = use('rp_state')

Valkyr = { V = V, H = H }
local ids = {}      -- src -> valkyr id (decimal string)
local srcs = {}     -- valkyr id -> src
Valkyr.ids, Valkyr.srcs = ids, srcs

local function now_ms() return GetGameTimer() + (Valkyr.epoch or 0) end
Valkyr.epoch = os.time() * 1000 - GetGameTimer()
Valkyr.now_ms = now_ms

local function log(msg) print('^5[valkyr]^7 ' .. msg) end
Valkyr.log = log

function Valkyr.identifier(src, kind)
  return GetPlayerIdentifierByType(src, kind or 'license')
end

function Valkyr.id_of(src)
  if ids[src] then return ids[src] end
  local lic = GetPlayerIdentifierByType(src, 'license') or GetPlayerIdentifierByType(src, 'license2')
  if not lic then return nil end
  local id = H.fnv1a64(lic)
  ids[src], srcs[id] = id, src
  return id
end

function Valkyr.is_admin(src)
  return src and src > 0 and IsPlayerAceAllowed(src, Config.admin_ace)
end

local o = {}
for k, v in pairs(Config.valkyr) do o[k] = v end
o.now_ms = now_ms
o.log = log
o.hmac = H.hmac
o.after = function(ms, fn) SetTimeout(ms, fn) end
o.http = function(method, url, headers, body, cb)
  PerformHttpRequest(url, function(status, text) cb(status or 0, text or '') end, method, body or '', headers)
end
o.on_verdict = function(v, ctx) Valkyr.on_verdict(v, ctx) end
Valkyr.client = V.new(o)

Valkyr.firewall = F.new({
  now_ms = now_ms, log = log,
  strikes_limit = Config.firewall.strikes_limit, strike_window_ms = Config.firewall.strike_window_ms,
  strict = Config.firewall.strict,
  player_pos = function(src)
    local ped = GetPlayerPed(src)
    if not ped or ped == 0 then return nil end
    local c = GetEntityCoords(ped)
    return { x = c.x, y = c.y, z = c.z }
  end,
  on_block = function(info) Valkyr.blocked_log(info) end,
  on_strikes = function(src, info) Valkyr.report(src, 'firewall.strikes', 0.9, 'repeated blocked calls, last: ' .. info.event .. ' ' .. info.reason, 'firewall') end,
  on_honeypot = function(src, name) Valkyr.honeypot(src, name) end,
})

local sc = {}
for k, v in pairs(Config.state) do sc[k] = v end
local bl = { vehicle = {}, object = {}, ped = {}, explosion = {}, weapon = {} }
for kind, list in pairs(Config.state.blacklist or {}) do
  for _, m in ipairs(list) do
    bl[kind][tostring(m)] = true
    if kind ~= 'explosion' and not tonumber(m) then
      bl[kind][tostring(GetHashKey(m) & 0xFFFFFFFF)] = true
    end
  end
end
sc.blacklist = bl
sc.now_ms = now_ms
Valkyr.state = S.new(sc)

-- ---------- reporting ----------

local strikes = {}

--- Central sink: log, Discord, Valkyr signal, local action. source is a Locale key suffix.
function Valkyr.report(src, rule, severity, detail, source)
  local id = Valkyr.id_of(src)
  local name = GetPlayerName(src) or tostring(src)
  log(string.format('%s (%s) %s %.2f %s', name, tostring(src), rule, severity, detail))
  if id then Valkyr.client:client_signal(id, { 'rp:' .. rule }) end
  local act = 'act_logged'
  if Config.local_enforce and not Valkyr.is_admin(src) and severity >= Config.kick_min_severity then
    if rule == 'honeypot' and Config.honeypot_action == 'ban' then
      Valkyr.ban(src, 'honeypot', 0)
      act = 'act_banned'
    elseif rule ~= 'honeypot' or Config.honeypot_action ~= 'log' then
      DropPlayer(src, L('kick'))
      act = 'act_kicked'
    end
  end
  if severity >= Config.alert_min_severity then
    Valkyr.discord_alert(src, rule, severity, detail, 'src_' .. (source or 'valkyr'), act)
    Valkyr.notify_admins(string.format(L('admin_msg'), name, rule, detail))
  end
end

function Valkyr.notify_admins(msg)
  for _, p in ipairs(GetPlayers()) do
    local s = tonumber(p)
    if Valkyr.is_admin(s) then TriggerClientEvent('chat:addMessage', s, { args = { msg } }) end
  end
end

-- ---------- verdicts from the Valkyr server ----------

function Valkyr.on_verdict(v, ctx)
  local src = srcs[tostring(v.player)]
  local reason = tostring(v.reason or '')
  local name = src and GetPlayerName(src) or tostring(v.player)
  local act = 'act_review'
  if v.action == 'shadow_queue' then act = 'act_shadow'
  elseif v.action == 'kick' then act = ctx.enforce and 'act_kicked' or 'act_logged'
  elseif v.action == 'restrict' then act = ctx.enforce and 'act_restricted' or 'act_logged'
  elseif v.action == 'ban' then act = ctx.enforce and (ctx.allow_ban and 'act_banned' or 'act_kicked') or 'act_logged' end
  log(string.format('verdict %s for %s: %s', v.action, name, reason))
  if src then
    Valkyr.discord_alert(src, 'verdict:' .. v.action, tonumber(v.probability) or 0.9, reason, 'src_valkyr', act)
    Valkyr.notify_admins(string.format(L('admin_msg'), name, v.action, reason))
  end
  if not (ctx.enforce and src) then return end
  if v.action == 'shadow_queue' then
    SetPlayerRoutingBucket(src, Config.shadow_bucket)
  elseif v.action == 'kick' then
    DropPlayer(src, L('kick'))
  elseif v.action == 'restrict' then
    Valkyr.ban(src, 'valkyr: ' .. reason, ctx.restrict_minutes)
  elseif v.action == 'ban' then
    if ctx.allow_ban then Valkyr.ban(src, 'valkyr: ' .. reason, 0) else DropPlayer(src, L('kick')) end
  end
end

-- ---------- join, leave, chat, loops ----------

AddEventHandler('playerJoining', function()
  local src = source
  local id = Valkyr.id_of(src)
  if not id then return end
  local ped = GetPlayerPed(src)
  local c = (ped and ped ~= 0) and GetEntityCoords(ped) or { x = 0, y = 0, z = 0 }
  Valkyr.client:spawn(id, { x = c.x, y = c.y, z = c.z }, 0)
  Valkyr.state:authorize_move(src, now_ms(), 15000)
end)

AddEventHandler('playerDropped', function()
  local src = source
  local id = ids[src]
  Valkyr.firewall:forget(src)
  Valkyr.state:forget(src)
  if id then srcs[id] = nil end
  ids[src] = nil
  strikes[src] = nil
end)

AddEventHandler('chatMessage', function(src, _, message)
  local id = Valkyr.id_of(src)
  if id and message then Valkyr.client:chat(id, #message) end
end)

AddEventHandler('baseevents:onPlayerKilled', function(killer)
  local victim = source
  local vid, kid = Valkyr.id_of(victim), killer and Valkyr.id_of(killer)
  if vid then Valkyr.client:death(vid) end
  if kid and killer ~= victim then Valkyr.client:kill(kid) end
end)

-- Called by entities.lua / other modules after a legitimate server controlled move.
function Valkyr.authorize_move(src, ms) Valkyr.state:authorize_move(src, now_ms(), ms) end
exports('Report', function(src, rule, severity, detail) Valkyr.report(src, rule, severity or 0.8, detail or '', 'firewall') end)

CreateThread(function()
  while true do
    Wait(250)
    Valkyr.client:tick()
  end
end)

-- Snapshot loop: state checks and position ticks to Valkyr.
CreateThread(function()
  local tick_ms = math.floor(1000 / math.max(1, Config.valkyr.frame_hz))
  while true do
    Wait(tick_ms)
    local t = now_ms()
    for _, p in ipairs(GetPlayers()) do
      local src = tonumber(p)
      local ped = GetPlayerPed(src)
      local id = Valkyr.id_of(src)
      if id and ped and ped ~= 0 then
        local c = GetEntityCoords(ped)
        local rot = GetEntityRotation(ped)
        local veh = GetVehiclePedIsIn(ped, false)
        local vel = GetEntityVelocity(ped)
        local snap = {
          t = t, pos = { x = c.x, y = c.y, z = c.z }, health = GetEntityHealth(ped), max_health = GetEntityMaxHealth(ped),
          armor = GetPedArmour and GetPedArmour(ped) or 0, in_vehicle = veh ~= 0,
          -- no server native tells ground contact, so noclip by hover stays off (on_ground = nil)
          invincible = GetPlayerInvincible and GetPlayerInvincible(src) or false,
          admin = Valkyr.is_admin(src),
        }
        for _, f in ipairs(Valkyr.state:observe(src, snap)) do
          Valkyr.report(src, f.rule, f.severity, f.summary, 'state')
        end
        Valkyr.client:frame(id, snap.pos, rot.z, rot.x, math.abs(vel.z) < 0.3, false)
        if t % 5000 < tick_ms then Valkyr.client:ping(id, GetPlayerPing(src), 0) end
      end
    end
  end
end)

exports('Guard', function(name, handler) return Valkyr.guard(name, handler) end)

RegisterCommand('valkyr_status', function(src)
  if src ~= 0 and not Valkyr.is_admin(src) then return end
  local c = Valkyr.client
  local msg = L('status', c.sent, c.dropped, Valkyr.firewall.blocked)
  if src == 0 then print(msg) else TriggerClientEvent('chat:addMessage', src, { args = { msg } }) end
end, false)

AddEventHandler('onResourceStop', function(r)
  if r == res then Valkyr.client:end_match() end
end)
