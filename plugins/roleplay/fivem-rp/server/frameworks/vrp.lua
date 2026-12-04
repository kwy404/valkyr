-- vRP and vRPex (popular in Brazil). These bases are proxy based and differ per fork, so the
-- adapter does not patch them: it polls wallet, bank and inventory through the Proxy interface
-- and turns changes into Valkyr events. Function names come from Config.vrp.
Valkyr.frameworks = Valkyr.frameworks or {}

local function start_vrp()
  local Proxy = module and module('vrp', 'lib/Proxy') or nil
  if not Proxy then
    Valkyr.log('vrp: module("vrp", "lib/Proxy") is not available in this resource; add vrp/lib/utils.lua to server_scripts')
    return
  end
  local cfg = Config.vrp
  local vRP = Proxy.getInterface(cfg.proxy_name)
  local last_inv = {}
  local function uid(src) return vRP[cfg.user_id_fn](src) end

  AddEventHandler('vRP:playerSpawn', function(user_id, src, first_spawn)
    if src then Valkyr.authorize_move(src, 15000) end
  end)

  CreateThread(function()
    while true do
      Wait(cfg.poll_ms)
      for _, p in ipairs(GetPlayers()) do
        local src = tonumber(p)
        local ok, user_id = pcall(uid, src)
        if ok and user_id then
          local okw, wallet = pcall(vRP[cfg.wallet_fn], user_id)
          local okb, bank = pcall(vRP[cfg.bank_fn], user_id)
          if okw and wallet then Valkyr.poll_balance(src, 'cash', wallet) end
          if okb and bank then Valkyr.poll_balance(src, 'bank', bank) end
          local oki, inv = pcall(vRP[cfg.inventory_fn], user_id)
          if oki and type(inv) == 'table' then
            local prev = last_inv[src]
            if prev then
              for item, data in pairs(inv) do
                local amount = type(data) == 'table' and (data.amount or data.Amount) or data
                local before = prev[item] or 0
                if type(amount) == 'number' and amount > before then Valkyr.item_event(src, item, amount - before, 'add', 'vrp:poll') end
              end
            end
            local snap = {}
            for item, data in pairs(inv) do
              snap[item] = type(data) == 'table' and (data.amount or data.Amount) or data
            end
            last_inv[src] = snap
          end
        end
      end
    end
  end)
  AddEventHandler('playerDropped', function() last_inv[source] = nil end)
end

Valkyr.frameworks.vrp = {
  detect = function() return GetResourceState('vrp') == 'started' end,
  start = start_vrp,
}
Valkyr.frameworks.vrpex = Valkyr.frameworks.vrp
