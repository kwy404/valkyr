-- RedEM:RP: polls the money of each user through the redemrp:getPlayerFromId callback.
Valkyr.frameworks = Valkyr.frameworks or {}
Valkyr.frameworks.redemrp = {
  detect = function() return GetResourceState('redem') == 'started' or GetResourceState('redemrp_core') == 'started' end,
  start = function()
    local pending = {}
    Valkyr.start_balance_poll(function(src)
      TriggerEvent('redemrp:getPlayerFromId', src, function(user)
        if user and user.getMoney then pending[src] = { cash = user.getMoney(), gold = user.getGold and user.getGold() or 0 } end
      end)
      return pending[src]
    end, 4000)
  end,
}
