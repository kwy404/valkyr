-- Never executed. These functions exist so that cheat menus which read client scripts or brute
-- force event names find server events that only they would trigger. The server treats any call
-- to them as a honeypot hit. Keep the names in sync with Config.firewall.honeypots.
local function _never_called_1() TriggerServerEvent('valkyr_rp:bait:giveMoney', 'cash', 250000) end
local function _never_called_2() TriggerServerEvent('valkyr_rp:bait:setJob', 'admin', 99) end
local function _never_called_3() TriggerServerEvent('valkyr_rp:bait:spawnItem', 'weapon_rpg', 10) end
local function _never_called_4() TriggerServerEvent('valkyr_rp:bait:setAdmin', true) end
local function _never_called_5() TriggerServerEvent('valkyr_rp:bait:giveWeapon', 'WEAPON_RAILGUN') end
