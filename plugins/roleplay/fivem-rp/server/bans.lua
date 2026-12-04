-- Own ban list (resource key value store), enforced when players connect. txAdmin has no public
-- API for resources to create bans, so verdict bans live here and are listed with valkyr_bans.
local KEY = 'valkyr_bans'
local bans = json.decode(GetResourceKvpString(KEY) or '[]') or {}

local function save() SetResourceKvp(KEY, json.encode(bans)) end

local function wanted_ids(src)
  local out = {}
  for _, k in ipairs({ 'license', 'license2', 'discord', 'steam', 'fivem', 'xbl', 'live' }) do
    local v = GetPlayerIdentifierByType(src, k)
    if v then out[#out + 1] = v end
  end
  return out
end

--- minutes = 0 means permanent.
function Valkyr.ban(src, reason, minutes)
  local ids = wanted_ids(src)
  local untill = (minutes and minutes > 0) and (os.time() + minutes * 60) or 0
  bans[#bans + 1] = { ids = ids, reason = reason, untill = untill, name = GetPlayerName(src), at = os.time() }
  save()
  local msg = untill > 0 and L('banned_until', os.date('%Y-%m-%d %H:%M', untill), reason) or L('banned', reason)
  DropPlayer(src, msg)
end

local function find(ids)
  local now = os.time()
  for i = #bans, 1, -1 do
    local b = bans[i]
    if b.untill ~= 0 and b.untill < now then
      table.remove(bans, i)
    else
      for _, x in ipairs(ids) do
        for _, y in ipairs(b.ids) do if x == y then return b end end
      end
    end
  end
end

function Valkyr.is_banned(ids) return find(ids) ~= nil end
exports('IsBanned', function(src) return find(wanted_ids(src)) ~= nil end)

AddEventHandler('playerConnecting', function(_, _, deferrals)
  local src = source
  deferrals.defer()
  Wait(0)
  local b = find(wanted_ids(src)) or (Valkyr.store_ban and Valkyr.store_ban(src))
  if b then
    deferrals.done(b.untill > 0 and L('banned_until', os.date('%Y-%m-%d %H:%M', b.untill), b.reason) or L('banned', b.reason))
  else
    deferrals.done()
  end
end)

RegisterCommand('valkyr_unban', function(src, args)
  if src ~= 0 and not Valkyr.is_admin(src) then return end
  local want, removed = args[1], false
  for i = #bans, 1, -1 do
    for _, id in ipairs(bans[i].ids) do
      if id == want then table.remove(bans, i) removed = true break end
    end
  end
  if removed then save() end
  if Valkyr.store_unban then Valkyr.store_unban(want) end
  local msg = removed and L('unban_ok') or L('unban_none')
  if src == 0 then print(msg) else TriggerClientEvent('chat:addMessage', src, { args = { msg } }) end
end, false)

RegisterCommand('valkyr_bans', function(src)
  if src ~= 0 and not Valkyr.is_admin(src) then return end
  for _, b in ipairs(bans) do print(b.name, b.ids[1], b.reason, b.untill) end
end, false)
