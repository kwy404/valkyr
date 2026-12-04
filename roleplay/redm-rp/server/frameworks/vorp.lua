-- VORP core: wraps addCurrency and removeCurrency of the selected character.
Valkyr.frameworks = Valkyr.frameworks or {}
local ACC = { [0] = 'money', [1] = 'gold', [2] = 'rol' }

Valkyr.frameworks.vorp = {
  detect = function() return GetResourceState('vorp_core') == 'started' end,
  start = function()
    local core = exports.vorp_core:GetCore()
    AddEventHandler('vorp:SelectedCharacter', function(src, char)
      Valkyr.authorize_move(src, 15000)
      char = char or (core.getUser(src) and core.getUser(src).getUsedCharacter)
      if not char or char.__valkyr then return end
      char.__valkyr = true
      local o_add, o_rem = char.addCurrency, char.removeCurrency
      local function bal(t) return ({ [0] = char.money, [1] = char.gold, [2] = char.rol })[t] or 0 end
      char.addCurrency = function(t, amount)
        o_add(t, amount)
        Valkyr.economy_event(src, ACC[t] or tostring(t), amount, bal(t), 'vorp')
      end
      char.removeCurrency = function(t, amount)
        o_rem(t, amount)
        Valkyr.economy_event(src, ACC[t] or tostring(t), -amount, bal(t), 'vorp')
      end
    end)
    Valkyr.start_balance_poll(function(src)
      local u = core.getUser(src)
      local c = u and u.getUsedCharacter
      return c and { money = c.money, gold = c.gold } or nil
    end)
  end,
}
