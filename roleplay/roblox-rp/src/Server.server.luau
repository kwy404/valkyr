-- Example entry point: put this Script next to the Valkyr module in ServerScriptService.
local Valkyr = require(script.Parent)
Valkyr.start()
require(script.Parent.RP).start(Valkyr)
