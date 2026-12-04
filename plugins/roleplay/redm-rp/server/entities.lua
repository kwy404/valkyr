-- Entity creation, explosions, fire and weapon damage, from the server side (OneSync).
local st = Valkyr.state

local function owner_src(entity)
  local o = NetworkGetEntityOwner(entity)
  if o and o > 0 then return o end
  return nil
end

local KIND = { [1] = 'ped', [2] = 'vehicle', [3] = 'object' }

AddEventHandler('entityCreating', function(entity)
  local src = owner_src(entity)
  if not src then return end
  -- only entities scripts create (population type 7 is mission/script created)
  if GetEntityPopulationType(entity) ~= 7 then return end
  local kind = KIND[GetEntityType(entity)]
  if not kind then return end
  local model = GetEntityModel(entity) & 0xFFFFFFFF
  local admin = Valkyr.is_admin(src)
  local findings = st:spawn(src, kind, model, Valkyr.now_ms())
  local block = false
  for _, f in ipairs(findings) do
    if not (admin and Config.state.exempt_blacklist_for_admins) then
      Valkyr.report(src, f.rule, f.severity, f.summary, 'entity')
      if f.severity >= 0.7 then block = true end
    end
  end
  if block then CancelEvent() end
end)

AddEventHandler('entityRemoved', function(entity)
  local src = owner_src(entity)
  local kind = KIND[GetEntityType(entity)]
  if src and kind then st:despawn(src, kind) end
end)

AddEventHandler('explosionEvent', function(sender, ev)
  if Valkyr.is_admin(sender) then return end
  for _, f in ipairs(st:explosion(sender, ev.explosionType, Valkyr.now_ms())) do
    Valkyr.report(sender, f.rule, f.severity, f.summary, 'entity')
    CancelEvent()
  end
end)

AddEventHandler('fireEvent', function(sender)
  if Valkyr.is_admin(sender) then return end
  for _, f in ipairs(st:fire(sender, Valkyr.now_ms())) do
    Valkyr.report(sender, f.rule, f.severity, f.summary, 'entity')
    CancelEvent()
  end
end)

-- Weapons the server gave: adapters fill Valkyr.owned_weapons(src) -> set of weapon hashes (strings).
Valkyr.owned_weapons = function() return nil end

AddEventHandler('weaponDamageEvent', function(sender, data)
  local id = Valkyr.id_of(sender)
  if not id then return end
  local weapon = tostring((data.weaponType or 0) & 0xFFFFFFFF)
  local ped = GetPlayerPed(sender)
  local rot = (ped and ped ~= 0) and GetEntityRotation(ped) or { x = 0, z = 0 }
  local target
  if data.hitGlobalId then
    local ent = NetworkGetEntityFromNetworkId(data.hitGlobalId)
    if ent and ent ~= 0 then
      for _, p in ipairs(GetPlayers()) do
        if GetPlayerPed(tonumber(p)) == ent then target = Valkyr.id_of(tonumber(p)) break end
      end
      if target then st:damage_taken(tonumber(Valkyr.srcs[target]), data.weaponDamage or 1) end
    end
  end
  Valkyr.client:shot(id, {
    weapon = tonumber(weapon) % 1000000, yaw = rot.z, pitch = rot.x, target = target,
    latency_ms = GetPlayerPing(sender),
  })
  if not Valkyr.is_admin(sender) then
    for _, f in ipairs(st:weapon_fired(sender, weapon, Valkyr.owned_weapons(sender))) do
      Valkyr.report(sender, f.rule, f.severity, f.summary, 'entity')
      if f.severity >= 0.9 then CancelEvent() end
    end
  end
end)
