-- txAdmin integration: mirrors bans and warnings into Discord (and the log), ends the Valkyr match
-- on a scheduled restart so end of match analysis runs. txAdmin keeps its own ban list; verdict
-- bans of this resource are kept in valkyr_bans (see bans.lua).
AddEventHandler('txAdmin:events:playerBanned', function(data)
  if type(data) ~= 'table' then return end
  local msg = L('txadmin_ban', tostring(data.targetName), tostring(data.author), tostring(data.reason))
  Valkyr.log(msg)
  Valkyr.discord_text(L('alert_title'), msg)
end)

AddEventHandler('txAdmin:events:playerWarned', function(data)
  if type(data) ~= 'table' then return end
  local msg = L('txadmin_warn', tostring(data.targetName), tostring(data.author), tostring(data.reason))
  Valkyr.log(msg)
  Valkyr.discord_text(L('alert_title'), msg)
end)

AddEventHandler('txAdmin:events:scheduledRestart', function(data)
  if type(data) == 'table' and (data.secondsRemaining or 999) <= 30 then
    Valkyr.client:end_match()
  end
end)

AddEventHandler('txAdmin:events:serverShuttingDown', function()
  Valkyr.client:end_match()
end)
