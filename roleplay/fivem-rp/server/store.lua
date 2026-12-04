-- Optional bridge to the valkyr-store resource (Kastor ORM, MySQL/MariaDB through the oxmysql convar).
-- Everything here is a no-op when valkyr-store is not started, so valkyr_rp runs the same without it.
local H = Valkyr.H

local function up() return GetResourceState('valkyr-store') == 'started' end

local function call(name, ...)
  if not up() then return nil end
  local ok, res = pcall(function(...) return exports['valkyr-store'][name](exports['valkyr-store'], ...) end, ...)
  if not ok then return nil end
  return res
end

local function id_for(src)
  local lic = GetPlayerIdentifierByType(src, 'license') or GetPlayerIdentifierByType(src, 'license2')
  return lic and H.fnv1a64(lic) or nil
end

-- Ban cache: every ban is mirrored into the database, and connecting players are checked against it.
local base_ban = Valkyr.ban
function Valkyr.ban(src, reason, minutes)
  local id = id_for(src)
  if id then call('AddBan', id, reason, minutes or 0, 'valkyr') end
  return base_ban(src, reason, minutes)
end

function Valkyr.store_ban(src)
  local id = id_for(src)
  if not id then return nil end
  local b = call('PeekBan', id)
  if not b then return nil end
  return { reason = b.reason, untill = b.expires or 0 }
end

function Valkyr.store_unban(identifier)
  if type(identifier) == 'string' and identifier:find('^license2?:') then call('RemoveBan', H.fnv1a64(identifier)) end
end

-- Trust cache: the latest verdict per player.
local base_verdict = Valkyr.on_verdict
function Valkyr.on_verdict(v, ctx)
  call('SaveTrust', tostring(v.player), tonumber(v.trust), tonumber(v.probability), tostring(v.action))
  return base_verdict(v, ctx)
end
