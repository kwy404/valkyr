-- valkyr bridge for FiveM (server side only, requires OneSync).
--
-- UNTESTED EXAMPLE. Only server_script is declared in fxmanifest.lua, so
-- nothing here is sent to or run on players' machines.
--
-- Convars (server.cfg):
--   set valkyr_url "http://127.0.0.1:7420"
--   set valkyr_key "replace-with-an-ingest-key"
--   set valkyr_prefix "fivem-server1"
--
-- GTA V is meters and Z up; heading 0 faces +Y (north) and grows
-- counterclockwise (90 faces -X, west). valkyr is meters, Y up, yaw 0
-- along +Z and 90 along +X. So valkyr (x, y, z) = (X, Z, Y) and valkyr
-- yaw = -heading (wrapped). The server does not know the camera pitch,
-- so pitch is sent as 0 and view based checks do not apply.

local url = GetConvar('valkyr_url', 'http://127.0.0.1:7420')
local key = GetConvar('valkyr_key', '')
local matchId = GetConvar('valkyr_prefix', 'fivem') .. '-' .. os.time()
local queue, seq, ids = {}, {}, {}
local cursor, sending, polling = 0, false, false
local headers = { ['Content-Type'] = 'application/json', ['Authorization'] = 'Bearer ' .. key }

local function nowMs() return GetGameTimer() end

local function wrap(a)
    a = a % 360.0
    if a > 180.0 then a = a - 360.0 end
    return a
end

-- valkyr player id: the first 15 hex digits of the license identifier
-- (60 bits, a Lua 5.4 integer). The temporary server id changes per join.
local function playerId(src)
    if ids[src] then return ids[src] end
    local lic = GetPlayerIdentifierByType(src, 'license')
    if not lic then return nil end
    local hex = lic:match('license:(%x+)')
    if not hex then return nil end
    ids[src] = math.tointeger(tonumber(hex:sub(1, 15), 16))
    return ids[src]
end

local function vec(c) return { x = c.x, y = c.z, z = c.y } end

local function spawn(src)
    local id = playerId(src)
    local ped = GetPlayerPed(src)
    if not id or ped == 0 then return end
    seq[src] = 0
    queue[#queue + 1] = { type = 'spawn', player = id, server_time_ms = nowMs(),
        position = vec(GetEntityCoords(ped)), team = 0 }
end

-- Call this from your own spawn manager after a respawn or teleport:
--   exports.valkyr:Spawned(source)
exports('Spawned', spawn)

AddEventHandler('playerJoining', function() local src = source; SetTimeout(1000, function() spawn(src) end) end)
AddEventHandler('playerDropped', function() ids[source], seq[source] = nil, nil end)

-- Frames from the server side entity state, 10 per second.
CreateThread(function()
    while true do
        Wait(100)
        local t = nowMs()
        for _, s in ipairs(GetPlayers()) do
            local src = tonumber(s)
            local id = playerId(src)
            local ped = GetPlayerPed(src)
            if id and ped ~= 0 then
                seq[src] = (seq[src] or 0) + 1
                queue[#queue + 1] = { type = 'frame', player = id, seq = seq[src],
                    client_time_ms = t, server_time_ms = t,
                    position = vec(GetEntityCoords(ped)), yaw = wrap(-GetEntityHeading(ped)), pitch = 0.0,
                    -- The server has no reliable ground state for peds: report on ground
                    -- unless the ped is in the air according to its velocity.
                    on_ground = math.abs(GetEntityVelocity(ped).z) < 0.5, jump = false }
            end
        end
    end
end)

-- Hits reported by the game's own damage sync (verify field names for your build).
AddEventHandler('weaponDamageEvent', function(sender, data)
    local id = playerId(sender)
    if not id then return end
    local ped = GetPlayerPed(sender)
    local shot = { type = 'shot', player = id, client_time_ms = nowMs(), server_time_ms = nowMs(),
        weapon = (data.weaponType or 0) & 0xFFFFFFFF, yaw = wrap(-GetEntityHeading(ped)), pitch = 0.0,
        latency_ms = math.floor(GetPlayerPing(sender) / 2) }
    local victimEntity = data.hitGlobalId and NetworkGetEntityFromNetworkId(data.hitGlobalId) or 0
    if victimEntity ~= 0 and IsPedAPlayer(victimEntity) then
        local owner = NetworkGetEntityOwner(victimEntity)
        shot.target = playerId(owner)
    end
    queue[#queue + 1] = shot
end)

CreateThread(function()
    while true do
        Wait(250)
        if not sending and #queue > 0 then
            local batch, rest = {}, {}
            for i, e in ipairs(queue) do
                if i <= 5000 then batch[#batch + 1] = e else rest[#rest + 1] = e end
            end
            queue = rest
            sending = true
            PerformHttpRequest(url .. '/v1/matches/' .. matchId .. '/events', function(code, body)
                sending = false
                if code ~= 200 then print(('[valkyr] events rejected: %s %s'):format(code, body or '')) end
            end, 'POST', json.encode({ events = batch }), headers)
        end
    end
end)

CreateThread(function()
    while true do
        Wait(2000)
        if not polling then
            polling = true
            PerformHttpRequest(url .. '/v1/actions?since=' .. cursor .. '&limit=100', function(code, body)
                polling = false
                if code ~= 200 or not body then return end
                local data = json.decode(body)
                for _, a in ipairs(data.actions or {}) do
                    if a.match_id == matchId and (a.action == 'kick' or a.action == 'restrict' or a.action == 'ban') then
                        for src, id in pairs(ids) do
                            if id == a.player then DropPlayer(tostring(src), 'Removed by the server anti-cheat') end
                        end
                    end
                end
                cursor = data.cursor or cursor
            end, 'GET', '', headers)
        end
    end
end)

AddEventHandler('onResourceStop', function(name)
    if name ~= GetCurrentResourceName() then return end
    PerformHttpRequest(url .. '/v1/matches/' .. matchId .. '/end', function() end, 'POST', '{}', headers)
end)
