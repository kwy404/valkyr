-- Valkyr for DarkRP (server only). Named aaa_ so it loads before other addons and can wrap net.Receive.
if not SERVER then return end

local Cfg = include('valkyr/config.lua')
local V = include('valkyr/valkyr_core.lua')
local F = include('valkyr/rp_firewall.lua')
local S = include('valkyr/rp_state.lua')

local epoch = os.time() * 1000 - SysTime() * 1000
local function now_ms() return math.floor(epoch + SysTime() * 1000) end
local function log(m) MsgN('[valkyr] ' .. m) end

local function hex2bin(h) return (h:gsub('..', function(c) return string.char(tonumber(c, 16)) end)) end
local function xorstr(s, k) return (s:gsub('.', function(c) return string.char(bit.bxor(c:byte(), k)) end)) end
local function hmac(key, msg)
  if #key > 64 then key = hex2bin(util.SHA256(key)) end
  key = key .. string.rep('\0', 64 - #key)
  return util.SHA256(xorstr(key, 0x5c) .. hex2bin(util.SHA256(xorstr(key, 0x36) .. msg)))
end

local byid = {}
local function pid(ply) local id = ply:SteamID64() or ('bot' .. ply:EntIndex()) byid[id] = ply return id end
local function admin(ply) return IsValid(ply) and Cfg.admin_check(ply) end

local L = ({
  pt = { kick = 'Voce foi removido pelo sistema anti-cheat.', admin = '[Valkyr] %s (%s): %s' },
  en = { kick = 'You were removed by the anti-cheat system.', admin = '[Valkyr] %s (%s): %s' },
  es = { kick = 'Fuiste expulsado por el sistema anti-cheat.', admin = '[Valkyr] %s (%s): %s' },
})[Cfg.locale] or {}

local o = table.Copy(Cfg.valkyr)
o.now_ms, o.log, o.hmac = now_ms, log, hmac
o.after = function(ms, fn) timer.Simple(ms / 1000, fn) end
o.http = function(method, url, headers, body, cb)
  local ok = HTTP({
    url = url, method = method, headers = headers, body = body, type = 'application/json',
    success = function(code, text) cb(code, text) end,
    failed = function(reason) cb(0, tostring(reason)) end,
  })
  if not ok then cb(0, 'HTTP() refused') end
end
o.on_verdict = function(v, ctx) Valkyr_ApplyVerdict(v, ctx) end
local client = V.new(o)

local function tell_admins(msg)
  for _, p in ipairs(player.GetAll()) do if admin(p) then p:ChatPrint(msg) end end
end

local function ban(ply, reason, minutes) ply:Ban(minutes or 0, false) ply:Kick(reason) end

local function report(ply, rule, sev, detail)
  if not IsValid(ply) then return end
  log(string.format('%s %s %.2f %s', ply:Nick(), rule, sev, detail))
  client:client_signal(pid(ply), { 'rp:' .. rule })
  if Cfg.local_enforce and not admin(ply) and sev >= Cfg.kick_min_severity then
    if rule == 'honeypot' and Cfg.honeypot_action == 'ban' then ban(ply, 'honeypot', 0)
    elseif rule ~= 'honeypot' or Cfg.honeypot_action ~= 'log' then ply:Kick(L.kick) end
  end
  if sev >= 0.7 then tell_admins(string.format(L.admin, ply:Nick(), rule, detail)) end
end

function Valkyr_ApplyVerdict(v, ctx)
  local ply = byid[tostring(v.player)]
  if not IsValid(ply) then return end
  tell_admins(string.format(L.admin, ply:Nick(), v.action, v.reason or ''))
  if not ctx.enforce then return end
  if v.action == 'kick' then ply:Kick(L.kick)
  elseif v.action == 'restrict' then ban(ply, L.kick, ctx.restrict_minutes)
  elseif v.action == 'ban' then if ctx.allow_ban then ban(ply, L.kick, 0) else ply:Kick(L.kick) end
  elseif v.action == 'shadow_queue' then ply:SetNWBool('valkyr_shadow', true) end
end

-- Firewall: net messages
local fw = F.new({
  now_ms = now_ms, log = log, strikes_limit = Cfg.firewall.strikes_limit, strike_window_ms = Cfg.firewall.strike_window_ms,
  player_pos = function(p) local v = p:GetPos() return { x = v.x, y = v.y, z = v.z } end,
  on_strikes = function(p, info) report(p, 'firewall.strikes', 0.9, 'repeated blocked net messages, last ' .. info.event .. ' ' .. info.reason) end,
  on_honeypot = function(p, name) report(p, 'honeypot', 1.0, name) end,
})
for name, spec in pairs(Cfg.firewall.net) do fw:rule(name, { args = {}, rate = spec.rate }) end
for _, n in ipairs(Cfg.firewall.honeypots) do
  fw:honeypot(n)
  util.AddNetworkString(n)
end

local orig_receive = net.Receive
local seen_rate = {}
net.Receive = function(name, fn)
  return orig_receive(name, function(len, ply)
    if IsValid(ply) then
      local spec = Cfg.firewall.net[name]
      if spec and spec.max_bits and len > spec.max_bits then
        fw:_block(ply, name, 'payload ' .. len .. ' bits above ' .. spec.max_bits, 0.7)
        return
      end
      local rule_ok = true
      if fw.rules[name] then rule_ok = fw:check(ply, name)
      else
        local r = Cfg.firewall.default_net_rate
        local k = ply:EntIndex() .. '|' .. name
        local b = seen_rate[k]
        local t = now_ms()
        if not b or t - b.t0 >= r.per_ms then b = { t0 = t, n = 0 } seen_rate[k] = b end
        b.n = b.n + 1
        if b.n > r.max then fw:_block(ply, name, 'net rate above ' .. r.max .. '/' .. r.per_ms .. 'ms', 0.6) rule_ok = false end
      end
      if not rule_ok then return end
    end
    return fn(len, ply)
  end)
end
for _, n in ipairs(Cfg.firewall.honeypots) do
  orig_receive(n, function(_, ply) if IsValid(ply) then fw:hit(ply, n) end end)
end

-- State
local sc = table.Copy(Cfg.state)
local bl = { vehicle = {}, object = {}, ped = {}, explosion = {}, weapon = {} }
for k, list in pairs(Cfg.state.blacklist) do for _, m in ipairs(list) do bl[k][tostring(m)] = true end end
sc.blacklist, sc.now_ms = bl, now_ms
local st = S.new(sc)

-- Economy
local tracked, window, E = {}, {}, Cfg.economy
local function econ(ply, account, delta, balance, reason)
  local id = pid(ply)
  client:economy(id, account, delta, balance, (reason or ''):sub(1, 64))
  tracked[ply] = balance
  if delta <= 0 then return end
  if delta > E.max_gain_per_event then report(ply, 'economy.gain_event', 0.9, account .. ' +' .. delta .. ' (' .. (reason or '') .. ')') end
  for job, cap in pairs(E.job_payout_cap) do
    if (reason or ''):lower():find(job, 1, true) and delta > cap then report(ply, 'economy.job_payout', 0.9, job .. ' paid ' .. delta .. ', cap ' .. cap) end
  end
  local t, w, sum, keep = now_ms(), window[ply] or {}, 0, {}
  w[#w + 1] = { t, delta }
  for _, e in ipairs(w) do if t - e[1] < 60000 then keep[#keep + 1] = e sum = sum + e[2] end end
  window[ply] = keep
  if sum > E.max_gain_per_minute then report(ply, 'economy.gain_minute', 0.9, '+' .. sum .. ' in a minute') window[ply] = {} end
end

hook.Add('playerWalletChanged', 'valkyr', function(ply, amount, wallet)
  if IsValid(ply) then econ(ply, 'money', amount, wallet, 'darkrp') end
end)
hook.Add('OnPlayerChangedTeam', 'valkyr', function(ply, before, after)
  log(string.format('job %s -> %s for %s', tostring(team.GetName(before)), tostring(team.GetName(after)), ply:Nick()))
  st:authorize_move(pid(ply), now_ms(), 3000)
end)

local function spawn_check(kind)
  return function(ply, model)
    if admin(ply) then return end
    local f = st:spawn(pid(ply), kind, model or '', now_ms())
    local block = false
    for _, x in ipairs(f) do report(ply, x.rule, x.severity, x.summary) if x.severity >= 0.7 then block = true end end
    if block then return false end
  end
end
hook.Add('PlayerSpawnProp', 'valkyr', spawn_check('object'))
hook.Add('PlayerSpawnVehicle', 'valkyr', spawn_check('vehicle'))
hook.Add('PlayerSpawnNPC', 'valkyr', spawn_check('ped'))
hook.Add('PlayerGiveSWEP', 'valkyr', function(ply, class)
  if admin(ply) then return end
  for _, x in ipairs(st:weapon_fired(pid(ply), class, nil)) do report(ply, x.rule, x.severity, x.summary) return false end
end)

hook.Add('PlayerInitialSpawn', 'valkyr', function(ply)
  client:spawn(pid(ply), { x = 0, y = 0, z = 0 }, ply:Team())
  st:authorize_move(pid(ply), now_ms(), 15000)
end)
hook.Add('PlayerSpawn', 'valkyr', function(ply) st:authorize_move(pid(ply), now_ms(), 4000) end)
hook.Add('PlayerDisconnected', 'valkyr', function(ply) byid[pid(ply)] = nil st:forget(pid(ply)) fw:forget(ply) tracked[ply], window[ply] = nil, nil end)
hook.Add('PlayerSay', 'valkyr', function(ply, text) client:chat(pid(ply), #text) end)
hook.Add('PlayerDeath', 'valkyr', function(victim, _, attacker)
  client:death(pid(victim))
  if IsValid(attacker) and attacker:IsPlayer() and attacker ~= victim then client:kill(pid(attacker)) end
end)
hook.Add('EntityTakeDamage', 'valkyr', function(target, dmg)
  local a = dmg:GetAttacker()
  if IsValid(a) and a:IsPlayer() and target:IsPlayer() then
    client:shot(pid(a), { weapon = 0, target = pid(target), latency_ms = a:Ping() })
    st:damage_taken(pid(target), dmg:GetDamage())
  end
end)

timer.Create('valkyr_tick', 0.25, 0, function() client:tick() end)
timer.Create('valkyr_snap', 1 / Cfg.valkyr.frame_hz, 0, function()
  local t = now_ms()
  for _, ply in ipairs(player.GetAll()) do
    local id = pid(ply)
    local p = ply:GetPos()
    local snap = {
      t = t, pos = { x = p.x, y = p.y, z = p.z }, health = ply:Health(), max_health = ply:GetMaxHealth(), armor = ply:Armor(),
      in_vehicle = ply:InVehicle(), on_ground = ply:IsOnGround(), free_fall = false, invincible = ply:HasGodMode(),
      spectating = ply:GetObserverMode() ~= OBS_MODE_NONE, admin = admin(ply),
    }
    for _, f in ipairs(st:observe(id, snap)) do report(ply, f.rule, f.severity, f.summary) end
    if not snap.admin and ply:GetMoveType() == MOVETYPE_NOCLIP then report(ply, 'state.noclip', 0.9, 'MOVETYPE_NOCLIP without staff rights') end
    client:frame(id, snap.pos, ply:EyeAngles().y, ply:EyeAngles().p, snap.on_ground, false)
    client:ping(id, ply:Ping(), 0)
    local money = ply.getDarkRPVar and ply:getDarkRPVar('money')
    if money then
      local prev = tracked[ply]
      tracked[ply] = money
      if prev and money - prev >= E.unexplained_gain then
        client:economy(id, 'money', 0, money, 'unexplained')
        report(ply, 'economy.unexplained', 0.85, 'money jumped ' .. prev .. ' -> ' .. money .. ' with no hook')
      end
    end
  end
end)

hook.Add('ShutDown', 'valkyr', function() client:end_match() end)
log('DarkRP integration started, enforce=' .. tostring(Cfg.valkyr.enforce) .. ', local_enforce=' .. tostring(Cfg.local_enforce))
