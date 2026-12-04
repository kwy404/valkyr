-- Qbox (qbx_core). Keeps the qb compatible events, so it reuses the QBCore adapter with the
-- Qbox player getter.
Valkyr.frameworks = Valkyr.frameworks or {}

Valkyr.frameworks.qbox = {
  detect = function() return GetResourceState('qbx_core') == 'started' end,
  start = function()
    local shim = { Functions = { GetPlayer = function(src) return exports.qbx_core:GetPlayer(src) end } }
    Valkyr.start_qb(shim, true)
  end,
}
