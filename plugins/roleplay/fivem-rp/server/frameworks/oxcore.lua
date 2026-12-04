-- ox_core with ox_inventory. Item and money movements (money is an ox_inventory item) come from
-- the swapItems and createItem hooks; ids come from the license identifier.
Valkyr.frameworks = Valkyr.frameworks or {}

Valkyr.frameworks.ox = {
  detect = function() return GetResourceState('ox_core') == 'started' end,
  start = function()
    if GetResourceState('ox_inventory') ~= 'started' then
      Valkyr.log('ox_core found without ox_inventory: only joins, entities and the firewall are active')
      return
    end
    exports.ox_inventory:registerHook('swapItems', function(payload)
      local src = payload.source
      local name = payload.fromSlot and payload.fromSlot.name
      local count = payload.count or 0
      if src and name then
        local to_player = type(payload.toInventory) == 'number'
        local from_player = type(payload.fromInventory) == 'number'
        if to_player and not from_player then Valkyr.item_event(src, name, count, 'add', 'ox:' .. tostring(payload.action)) end
        if from_player and not to_player then Valkyr.item_event(src, name, count, 'remove', 'ox:' .. tostring(payload.action)) end
        if name == 'money' and to_player and not from_player then
          Valkyr.economy_event(src, 'cash', count, 0, 'ox:' .. tostring(payload.action))
        end
      end
      return true
    end, {})
    exports.ox_inventory:registerHook('createItem', function(payload)
      Valkyr.log('createItem ' .. tostring(payload.item and payload.item.name))
      return true
    end, {})
    AddEventHandler('ox:playerLoaded', function(src) Valkyr.authorize_move(src, 15000) end)
    AddEventHandler('ox:setActiveGroup', function(src, group, grade) Valkyr.job_event(src, group, grade) end)
  end,
}
