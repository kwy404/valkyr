-- QBCore (qb-core). Uses the OnMoneyChange and OnJobUpdate server events and wraps AddItem and
-- RemoveItem on each player after QBCore:Server:PlayerLoaded.
Valkyr.frameworks = Valkyr.frameworks or {}

local function start_qb(QBCore, qbox, prefix)
  prefix = prefix or 'QBCore'
  AddEventHandler(prefix .. ':Server:OnMoneyChange', function(src, account, amount, action, reason)
    local P = QBCore.Functions.GetPlayer(src)
    local bal = P and P.PlayerData.money[account] or 0
    local delta = amount
    if action == 'remove' then delta = -amount elseif action == 'set' then delta = amount - bal end
    Valkyr.economy_event(src, account, delta, bal, reason or 'qb')
  end)
  AddEventHandler(prefix .. ':Server:OnJobUpdate', function(src, job)
    Valkyr.job_event(src, job and job.name, job and job.grade and job.grade.level)
  end)
  AddEventHandler(prefix .. ':Server:PlayerLoaded', function(Player)
    local src = Player.PlayerData.source
    Valkyr.authorize_move(src, 15000)
    local o_add, o_rem = Player.Functions.AddItem, Player.Functions.RemoveItem
    Player.Functions.AddItem = function(item, amount, ...)
      Valkyr.item_event(src, item, amount, 'add', 'qb')
      return o_add(item, amount, ...)
    end
    Player.Functions.RemoveItem = function(item, amount, ...)
      Valkyr.item_event(src, item, amount, 'remove', 'qb')
      return o_rem(item, amount, ...)
    end
  end)
  Valkyr.owned_weapons = function(src)
    local P = QBCore.Functions.GetPlayer(src)
    if not P then return nil end
    local set = { [tostring(GetHashKey('WEAPON_UNARMED') & 0xFFFFFFFF)] = true }
    for _, it in pairs(P.PlayerData.items or {}) do
      if it and it.name and it.name:sub(1, 7):lower() == 'weapon_' then set[tostring(GetHashKey(it.name) & 0xFFFFFFFF)] = true end
    end
    return set
  end
  Valkyr.start_balance_poll(function(src)
    local P = QBCore.Functions.GetPlayer(src)
    return P and { cash = P.PlayerData.money.cash, bank = P.PlayerData.money.bank } or nil
  end)
end

Valkyr.frameworks.qbcore = {
  detect = function() return GetResourceState('qb-core') == 'started' end,
  start = function() start_qb(exports['qb-core']:GetCoreObject(), false) end,
}
Valkyr.start_qb = start_qb
