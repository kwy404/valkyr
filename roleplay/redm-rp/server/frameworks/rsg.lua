-- RSG core (QBCore derived): same events with the RSGCore prefix.
Valkyr.frameworks = Valkyr.frameworks or {}
Valkyr.frameworks.rsg = {
  detect = function() return GetResourceState('rsg-core') == 'started' end,
  start = function() Valkyr.start_qb(exports['rsg-core']:GetCoreObject(), false, 'RSGCore') end,
}
