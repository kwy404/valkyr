-- Valkyr RP server script for MTA:SA (Lua 5.1).
local function load_lib(name)
  local f = fileOpen('lib/' .. name .. '.lua')
  assert(f, 'missing lib/' .. name .. '.lua')
  local src = fileRead(f, fileGetSize(f))
  fileClose(f)
  return assert(loadstring(src, name))()
end
local V, F, S = load_lib('valkyr_core'), load_lib('rp_firewall'), load_lib('rp_state')

local epoch = getRealTime().timestamp * 1000 - getTickCount()
local function now_ms() return epoch + getTickCount() end
local function log(m) outputServerLog('[valkyr] ' .. m) end

-- HMAC-SHA256 through the built in hash(): digests are hex, so rebuild the raw bytes for the outer hash.
local function hex2bin(h) return (h:gsub('..', function(c) return string.char(tonumber(c, 16)) end)) end
local function xorstr(s, k) return (s:gsub('.', function(c) return string.char(bitXor(c:byte(), k)) end)) end
local function hmac(key, msg)
  if #key > 64 then key = hex2bin(hash('sha256', key):lower()) end
  key = key .. string.rep('\0', 64 - #key)
  local inner = hex2bin(hash('sha256', xorstr(key, 0x36) .. msg):lower())
  return hash('sha256', xorstr(key, 0x5c) .. inner):lower()
end

local ids, byid = {}, {}
local function pid(p)
  if ids[p] then return ids[p] end
  local serial = getPlayerSerial(p)
  local id = V.id52(hash('sha256', 'mta:' .. serial):lower())
  ids[p], byid[id] = id, p
  return id
end
local function is_admin(p)
  local acc = getPlayerAccount(p)
  return acc and not isGuestAccount(acc) and isObjectInACLGroup('user.' .. getAccountName(acc), aclGetGroup(Config.admin_acl)) or false
end
local function pos(p) local x, y, z = getElementPosition(p) return { x = x, y = y, z = z } end

local o = {}
for k, v in pairs(Config.valkyr) do o[k] = v end
o.now_ms, o.log, o.hmac = now_ms, log, hmac
o.after = function(ms, fn) setTimer(fn, math.max(ms, 50), 1) end
o.http = function(method, url, headers, body, cb)
  local ok = fetchRemote(url, { method = method, headers = headers, postData = body, queueName = 'valkyr', connectionAttempts = 1, connectTimeout = 5000 },
    function(data, info)
      local status = (type(info) == 'table' and info.statusCode) or (type(info) == 'number' and info == 0 and 200) or 0
      if type(info) == 'table' and not info.success and (not info.statusCode or info.statusCode == 0) then status = 0 end
      cb(status, data or '')
    end)
  if not ok then cb(0, '') end
end
local client
o.on_verdict = function(v, ctx) Valkyr_onVerdict(v, ctx) end
client = V.new(o)

-- Discord (portuguese by default)
local dq, dbusy = {}, false
local function pump()
  if dbusy or #dq == 0 or Config.discord.webhook == '' then return end
  dbusy = true
  fetchRemote(Config.discord.webhook, { method = 'POST', headers = { ['Content-Type'] = 'application/json' }, postData = table.remove(dq, 1) }, function() end)
  setTimer(function() dbusy = false pump() end, Config.discord.min_interval_ms, 1)
end
local function alert(p, rule, sev, detail, src, act)
  if Config.discord.webhook == '' then return end
  if #dq >= 50 then table.remove(dq, 1) end
  dq[#dq + 1] = V.encode({ username = Config.discord.username, content = (sev >= 0.9 and Config.discord.mention ~= '') and Config.discord.mention or nil,
    embeds = V.array({ { title = L('alert_title'), color = sev >= 0.9 and 15158332 or 15105570, fields = V.array({
      { name = L('field_player'), value = getPlayerName(p), inline = true }, { name = L('field_rule'), value = rule, inline = true },
      { name = L('field_severity'), value = string.format('%.2f', sev), inline = true }, { name = L('field_action'), value = L(act or 'act_logged'), inline = true },
      { name = L('field_source'), value = L(src or 'src_valkyr'), inline = true }, { name = L('field_detail'), value = tostring(detail):sub(1, 900) } }) } }) })
  pump()
end

-- Bans: MTA has its own ban list (addBan), so verdict bans use it.
local function ban(p, reason, minutes)
  addBan(nil, nil, getPlayerSerial(p), nil, reason, minutes and minutes > 0 and minutes * 60 or 0)
  kickPlayer(p, nil, reason)
end

local function notify_admins(msg)
  for _, p in ipairs(getElementsByType('player')) do if is_admin(p) then outputChatBox(msg, p, 255, 160, 0) end end
end

local function report(p, rule, sev, detail, src)
  log(string.format('%s %s %.2f %s', getPlayerName(p), rule, sev, detail))
  client:client_signal(pid(p), { 'rp:' .. rule })
  local act = 'act_logged'
  if Config.local_enforce and not is_admin(p) and sev >= Config.kick_min_severity then
    if rule == 'honeypot' and Config.honeypot_action == 'ban' then ban(p, 'honeypot', 0) act = 'act_banned'
    elseif rule ~= 'honeypot' or Config.honeypot_action ~= 'log' then kickPlayer(p, nil, L('kick')) act = 'act_kicked' end
  end
  if sev >= Config.alert_min_severity then
    alert(p, rule, sev, detail, 'src_' .. (src or 'valkyr'), act)
    notify_admins(string.format(L('admin_msg'), getPlayerName(p), rule, detail))
  end
end

function Valkyr_onVerdict(v, ctx)
  local p = byid[tostring(v.player)]
  if not p or not isElement(p) then return end
  local act = 'act_review'
  if v.action == 'shadow_queue' then act = 'act_shadow'
  elseif v.action == 'kick' then act = ctx.enforce and 'act_kicked' or 'act_logged'
  elseif v.action == 'restrict' then act = ctx.enforce and 'act_restricted' or 'act_logged'
  elseif v.action == 'ban' then act = ctx.enforce and (ctx.allow_ban and 'act_banned' or 'act_kicked') or 'act_logged' end
  alert(p, 'verdict:' .. v.action, tonumber(v.probability) or 0.9, v.reason or '', 'src_valkyr', act)
  notify_admins(string.format(L('admin_msg'), getPlayerName(p), v.action, v.reason or ''))
  if not ctx.enforce then return end
  if v.action == 'shadow_queue' then setElementDimension(p, 4242)
  elseif v.action == 'kick' then kickPlayer(p, nil, L('kick'))
  elseif v.action == 'restrict' then ban(p, 'valkyr: ' .. (v.reason or ''), ctx.restrict_minutes)
  elseif v.action == 'ban' then if ctx.allow_ban then ban(p, 'valkyr: ' .. (v.reason or ''), 0) else kickPlayer(p, nil, L('kick')) end end
end

-- Firewall through the preEvent debug hook
local fw = F.new({
  now_ms = now_ms, log = log, strikes_limit = Config.firewall.strikes_limit, strike_window_ms = Config.firewall.strike_window_ms,
  strict = Config.firewall.strict, player_pos = pos,
  on_strikes = function(p, info) report(p, 'firewall.strikes', 0.9, 'repeated blocked calls, last: ' .. info.event .. ' ' .. info.reason, 'firewall') end,
  on_honeypot = function(p, name) report(p, 'honeypot', 1.0, name, 'honeypot') end,
})
for n, s in pairs(Config.firewall.events) do fw:rule(n, s) end
for _, n in ipairs(Config.firewall.honeypots) do
  fw:honeypot(n)
  addEvent(n, true)
  addEventHandler(n, root, function() end)
end
local watched = {}
for n in pairs(Config.firewall.events) do watched[#watched + 1] = n end
for _, n in ipairs(Config.firewall.honeypots) do watched[#watched + 1] = n end
addDebugHook('preEvent', function(_, eventName, _, eventClient, _, _, ...)
  if not eventClient or not isElement(eventClient) or getElementType(eventClient) ~= 'player' then return end
  if is_admin(eventClient) and not fw:is_honeypot(eventName) then return end
  if not fw:check(eventClient, eventName, ...) then return 'skip' end
end, watched)

-- Protected element data: a client write is reverted.
local protected = {}
for _, k in ipairs(Config.firewall.protected_data) do protected[k] = true end
addEventHandler('onElementDataChange', root, function(key, old)
  if client and protected[key] and isElement(client) and getElementType(client) == 'player' and not is_admin(client) then
    setElementData(source, key, old)
    report(client, 'firewall.element_data', 0.9, 'client wrote protected data ' .. tostring(key), 'firewall')
  end
end)

-- State
local st = S.new({ now_ms = now_ms, blacklist = (function()
  local bl = {}
  for kind, list in pairs(Config.state.blacklist) do bl[kind] = {} for _, m in ipairs(list) do bl[kind][tostring(m)] = true end end
  return bl
end)() })
local tracked, window, items = {}, {}, {}
local function cap(t, a) return t[a] or t.default end
local function econ_change(p, account, delta, balance, reason)
  local id = pid(p)
  client:economy(id, account, delta, balance, (reason or ''):sub(1, 64))
  tracked[p] = tracked[p] or {}
  tracked[p][account] = balance
  if delta <= 0 then return end
  local ec = Config.economy
  if delta > cap(ec.max_gain_per_event, account) then report(p, 'economy.gain_event', 0.9, account .. ' +' .. delta .. ' (' .. (reason or '') .. ')', 'economy') end
  for job, limit in pairs(ec.job_payout_cap) do
    if (reason or ''):lower():find(job, 1, true) and delta > limit then report(p, 'economy.job_payout', 0.9, job .. ' paid ' .. delta .. ', cap ' .. limit, 'economy') end
  end
  local now = now_ms()
  window[p] = window[p] or {}
  local w, sum, keep = window[p][account] or {}, 0, {}
  w[#w + 1] = { now, delta }
  for _, e in ipairs(w) do if now - e[1] < 60000 then keep[#keep + 1] = e sum = sum + e[2] end end
  window[p][account] = keep
  if sum > cap(ec.max_gain_per_minute, account) then report(p, 'economy.gain_minute', 0.9, account .. ' +' .. sum .. ' in a minute', 'economy') window[p][account] = {} end
end
function reportMoney(p, account, delta, balance, reason) econ_change(p, account, delta, balance, reason) end
function reportItem(p, item, count, action)
  client:economy(pid(p), 'item:' .. tostring(item):lower(), action == 'add' and count or -count, 0, '')
  if action ~= 'add' or is_admin(p) then return end
  for _, b in ipairs(Config.economy.blacklisted_items) do if tostring(item):lower() == b then report(p, 'economy.blacklisted_item', 0.95, item, 'economy') end end
  local l = items[p] or {}
  items[p] = l
  l[#l + 1] = now_ms()
  while #l > 0 and now_ms() - l[1] >= 60000 do table.remove(l, 1) end
  if #l > Config.economy.max_items_per_minute then report(p, 'economy.item_rate', 0.8, #l .. ' item additions in a minute', 'economy') items[p] = {} end
end
function guard(name, handler) return fw:wrap(name, handler) end

-- Events
addEventHandler('onPlayerJoin', root, function() client:spawn(pid(source), pos(source), 0) st:authorize_move(pid(source), now_ms(), 15000) end)
addEventHandler('onPlayerSpawn', root, function() st:authorize_move(pid(source), now_ms(), 5000) end)
addEventHandler('onPlayerQuit', root, function()
  local id = ids[source]
  if id then byid[id] = nil st:forget(id) end
  ids[source], tracked[source], window[source], items[source] = nil, nil, nil, nil
  fw:forget(source)
end)
addEventHandler('onPlayerChat', root, function(msg) client:chat(pid(source), #msg) end)
addEventHandler('onPlayerWasted', root, function(_, killer)
  client:death(pid(source))
  if killer and isElement(killer) and getElementType(killer) == 'player' and killer ~= source then client:kill(pid(killer)) end
end)
addEventHandler('onPlayerDamage', root, function(attacker, weapon, bodypart, loss)
  if attacker and isElement(attacker) and getElementType(attacker) == 'player' then
    client:shot(pid(attacker), { weapon = weapon or 0, target = pid(source), bone = bodypart == 9 and 'head' or nil, latency_ms = getPlayerPing(attacker) })
    st:damage_taken(pid(source), loss or 1)
  end
end)

setTimer(function() client:tick() end, 250, 0)
setTimer(function()
  local t = now_ms()
  for _, p in ipairs(getElementsByType('player')) do
    local id = pid(p)
    local hp = getElementHealth(p)
    local snap = {
      t = t, pos = pos(p), health = hp, max_health = 100, armor = getPedArmor(p), in_vehicle = isPedInVehicle(p),
      on_ground = isPedOnGround(p), free_fall = isElementInWater(p) or doesPedHaveJetPack(p), admin = is_admin(p),
    }
    for _, f in ipairs(st:observe(id, snap)) do report(p, f.rule, f.severity, f.summary, 'state') end
    -- blacklisted weapon in hand
    local w = getPedWeapon(p)
    if w and w > 0 and not is_admin(p) then
      for _, f in ipairs(st:weapon_fired(id, tostring(w), nil)) do report(p, f.rule, f.severity, f.summary, 'entity') end
    end
    client:frame(id, snap.pos, getPedRotation(p), 0, snap.on_ground, false)
    client:ping(id, getPlayerPing(p), 0)
    local money = getPlayerMoney(p)
    local prev = tracked[p] and tracked[p].cash
    tracked[p] = tracked[p] or {}
    tracked[p].cash = money
    if prev and money - prev >= Config.economy.unexplained_gain then
      client:economy(id, 'cash', 0, money, 'unexplained')
      report(p, 'economy.unexplained', 0.85, 'cash jumped ' .. prev .. ' -> ' .. money .. ' with no hook', 'economy')
    end
  end
end, math.floor(1000 / Config.valkyr.frame_hz), 0)

addEventHandler('onResourceStop', resourceRoot, function() client:end_match() end)
log('started, enforce=' .. tostring(Config.valkyr.enforce) .. ', local_enforce=' .. tostring(Config.local_enforce))
