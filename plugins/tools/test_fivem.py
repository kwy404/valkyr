"""Smoke test: loads the fivem-rp server scripts under Lua with mocked CitizenFX natives."""
import os
import sys
from lupa import LuaRuntime

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "roleplay", "fivem-rp").replace("\\", "/")
SHARED = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "shared", "lua").replace("\\", "/")

lua = LuaRuntime(unpack_returned_tuples=True)
lua.execute("ROOT=%r; SHARED=%r" % (ROOT, SHARED))
lua.execute(r"""
handlers, threads, cmds, kicked, posts, kvp = {}, {}, {}, {}, {}, {}
timer = 5000
function GetCurrentResourceName() return 'valkyr_rp' end
function LoadResourceFile(res, path)
  local f = io.open(path:match('^lib/') and (SHARED .. '/' .. path:gsub('^lib/', '') ) or (ROOT .. '/' .. path), 'rb')
  if not f then return nil end
  local s = f:read('a'); f:close(); return s
end
function GetGameTimer() return timer end
function CreateThread(fn) threads[#threads+1] = fn end
function Wait() end
function SetTimeout() end
function RegisterNetEvent(n) end
function AddEventHandler(n, fn) handlers[n] = handlers[n] or {}; table.insert(handlers[n], fn) end
function RegisterCommand(n, fn) cmds[n] = fn end
function CancelEvent() canceled = true end
function exports(n, fn) _G['export_' .. n] = fn end
function GetPlayers() return { '1' } end
function GetPlayerName() return 'Tester' end
function GetPlayerPed() return 0 end
function GetPlayerPing() return 40 end
function GetHashKey(s) return #s end
function IsPlayerAceAllowed() return false end
function GetPlayerIdentifierByType(src, k) if k == 'license' then return 'license:abc' end end
function DropPlayer(src, why) kicked[#kicked+1] = why end
function TriggerClientEvent() end
function SetPlayerRoutingBucket() end
function PerformHttpRequest(url, cb, method, body, headers) posts[#posts+1] = {url=url, method=method, body=body, headers=headers}; cb(200, '{"accepted":1,"verdicts":[]}') end
function GetResourceKvpString(k) return kvp[k] end
function SetResourceKvp(k, v) kvp[k] = v end
function GetResourceState() return 'missing' end
json = { encode = function(t) return require('valkyr_core').encode(t) end, decode = function(s) return require('valkyr_core').decode(s) end }
package.path = package.path .. ';' .. SHARED .. '/?.lua'
os_time = os.time
local order = {'config','server/locale','server/main','server/discord','server/bans','server/economy','server/firewall','server/entities','server/txadmin','server/frameworks/esx','server/frameworks/qbcore','server/frameworks/qbox','server/frameworks/oxcore','server/frameworks/vrp','server/frameworks/standalone','server/boot'}
for _, name in ipairs(order) do
  local f = assert(io.open(ROOT .. '/' .. name .. '.lua', 'rb')); local src = f:read('a'); f:close()
  assert(load(src, '@' .. name))()
end
-- honeypot hit
for _, h in ipairs(handlers['valkyr_rp:bait:giveMoney']) do source = 1; h() end
-- economy: gain above the per-event cap
Valkyr.economy_event(1, 'cash', 90000, 90000, 'job police payout')
-- state: teleport
Valkyr.id_of(1)
local S = Valkyr.state
S:observe(1, {t=0, pos={x=0,y=0,z=0}, health=200, max_health=200, armor=0, on_ground=true})
FOUND = S:observe(1, {t=1000, pos={x=900,y=0,z=0}, health=200, max_health=200, armor=0, on_ground=true})
Valkyr.client:flush()
""")
assert lua.eval("#kicked") == 0, "local_enforce is false by default: nobody is kicked"
assert lua.eval("Valkyr.firewall.blocked") == 1
assert lua.eval("FOUND[1].rule") == "state.teleport"
posts = lua.eval("posts")
assert len(posts) >= 1 and "/v1/matches/fivem-main/events" in posts[1]["url"], "events not sent"
body = posts[1]["body"]
assert '"rp:honeypot"' in body and '"resource":"cash"' in body, body
print("fivem-rp smoke test OK")
