-- No framework: entities, state checks, the firewall, honeypots and movement still run.
Valkyr.frameworks = Valkyr.frameworks or {}
Valkyr.frameworks.standalone = {
  detect = function() return true end,
  start = function() Valkyr.log('standalone mode: no money or item hooks') end,
}
