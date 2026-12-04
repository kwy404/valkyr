-- Picks and starts the framework adapter once the other resources are up.
CreateThread(function()
  Wait(3000)
  local wanted = Config.framework
  local order = Config.framework_order or { 'qbox', 'qbcore', 'esx', 'ox', 'vrp', 'standalone' }
  local pick
  if wanted ~= 'auto' then
    pick = Valkyr.frameworks[wanted]
  else
    for _, name in ipairs(order) do
      local fw = Valkyr.frameworks[name]
      if fw and fw.detect() then pick = fw wanted = name break end
    end
  end
  if not pick then Valkyr.log('framework ' .. tostring(wanted) .. ' not found, running standalone') pick = Valkyr.frameworks.standalone end
  local ok, err = pcall(pick.start)
  if not ok then Valkyr.log('framework adapter failed: ' .. tostring(err)) end
  Valkyr.log('started, framework ' .. tostring(wanted) .. ', enforce=' .. tostring(Config.valkyr.enforce) .. ', local_enforce=' .. tostring(Config.local_enforce))
end)
