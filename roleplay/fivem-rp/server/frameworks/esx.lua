-- ESX (es_extended, ESX Legacy). Wraps the money, item and weapon methods of every xPlayer after
-- esx:playerLoaded, so each change carries its reason, and reads accounts for the balance poll.
Valkyr.frameworks = Valkyr.frameworks or {}

Valkyr.frameworks.esx = {
  detect = function() return GetResourceState('es_extended') == 'started' end,
  start = function()
    local ESX = exports['es_extended']:getSharedObject()
    local function wrap(xPlayer)
      local src = xPlayer.source
      local function account_balance(name)
        local a = xPlayer.getAccount and xPlayer.getAccount(name)
        return a and a.money or 0
      end
      local o_add, o_rem, o_set = xPlayer.addAccountMoney, xPlayer.removeAccountMoney, xPlayer.setAccountMoney
      xPlayer.addAccountMoney = function(name, money, reason)
        o_add(name, money, reason)
        Valkyr.economy_event(src, name, money, account_balance(name), reason or 'esx')
      end
      xPlayer.removeAccountMoney = function(name, money, reason)
        o_rem(name, money, reason)
        Valkyr.economy_event(src, name, -money, account_balance(name), reason or 'esx')
      end
      xPlayer.setAccountMoney = function(name, money, reason)
        local before = account_balance(name)
        o_set(name, money, reason)
        Valkyr.economy_event(src, name, money - before, money, reason or 'esx:set')
      end
      local o_item, o_ritem = xPlayer.addInventoryItem, xPlayer.removeInventoryItem
      xPlayer.addInventoryItem = function(item, count, ...)
        Valkyr.item_event(src, item, count, 'add', 'esx')
        return o_item(item, count, ...)
      end
      xPlayer.removeInventoryItem = function(item, count, ...)
        Valkyr.item_event(src, item, count, 'remove', 'esx')
        return o_ritem(item, count, ...)
      end
      if xPlayer.addWeapon then
        local o_w = xPlayer.addWeapon
        xPlayer.addWeapon = function(name, ammo)
          Valkyr.log('weapon given ' .. tostring(name) .. ' to ' .. src)
          return o_w(name, ammo)
        end
      end
    end

    AddEventHandler('esx:playerLoaded', function(src, xPlayer)
      xPlayer = xPlayer or ESX.GetPlayerFromId(src)
      if xPlayer then wrap(xPlayer) end
      Valkyr.authorize_move(src, 15000)
    end)
    -- players already loaded when this resource restarted
    for _, xPlayer in pairs(ESX.GetExtendedPlayers and ESX.GetExtendedPlayers() or {}) do wrap(xPlayer) end

    AddEventHandler('esx:setJob', function(src, job) Valkyr.job_event(src, job and job.name, job and job.grade) end)

    Valkyr.owned_weapons = function(src)
      local xPlayer = ESX.GetPlayerFromId(src)
      if not xPlayer then return nil end
      local set = {}
      for _, w in ipairs(xPlayer.getLoadout and xPlayer.getLoadout() or {}) do
        set[tostring(GetHashKey(w.name) & 0xFFFFFFFF)] = true
      end
      set[tostring(GetHashKey('WEAPON_UNARMED') & 0xFFFFFFFF)] = true
      return set
    end

    Valkyr.start_balance_poll(function(src)
      local xPlayer = ESX.GetPlayerFromId(src)
      if not xPlayer then return nil end
      local out = {}
      for _, a in ipairs(xPlayer.getAccounts and xPlayer.getAccounts() or {}) do out[a.name] = a.money end
      return out
    end)
  end,
}
