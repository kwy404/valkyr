-- Server event firewall wiring: guarded events, watched events, honeypots, blocked call log.
local fw = Valkyr.firewall
local blocked_log = {}

function Valkyr.blocked_log(info)
  blocked_log[#blocked_log + 1] = info
  if #blocked_log > 200 then table.remove(blocked_log, 1) end
end

for name, spec in pairs(Config.firewall.events) do fw:rule(name, spec) end
for name, spec in pairs(Config.firewall.monitor) do fw:rule(name, spec) end

--- Wraps a handler of your own event: exports.valkyr_rp:Guard('shop:buy', function(src, item, count) end)
--- Returns the function to pass to AddEventHandler. Unchecked calls never reach the handler.
function Valkyr.guard(name, handler)
  return fw:wrap(name, handler)
end

-- Honeypots: any call is a hit.
for _, name in ipairs(Config.firewall.honeypots) do
  fw:honeypot(name)
  RegisterNetEvent(name)
  AddEventHandler(name, function()
    fw:hit(source, name)
  end)
end

function Valkyr.honeypot(src, name)
  Valkyr.report(src, 'honeypot', 1.0, name, 'honeypot')
end

-- Watched third party events: logged, counted, never executed by us.
for name in pairs(Config.firewall.monitor) do
  RegisterNetEvent(name)
  AddEventHandler(name, function(...)
    local src = source
    if src and src > 0 and not fw:check(src, name, ...) then
      CancelEvent() -- scripts that honour WasEventCanceled() skip the call
    end
  end)
end

RegisterCommand('valkyr_blocked', function(src)
  if src ~= 0 and not Valkyr.is_admin(src) then return end
  for _, b in ipairs(fw:recent(20)) do
    local line = string.format('%s %s: %s (%s)', tostring(b.src), b.event, b.reason, GetPlayerName(b.src) or '?')
    if src == 0 then print(line) else TriggerClientEvent('chat:addMessage', src, { args = { line } }) end
  end
end, false)
