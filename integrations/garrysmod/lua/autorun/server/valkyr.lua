-- valkyr bridge for Garry's Mod (server side only).
--
-- UNTESTED EXAMPLE. Lives in lua/autorun/server/ so it only ever runs on
-- the operator's own server. Configure with console variables:
--   valkyr_url     (default http://127.0.0.1:7420)
--   valkyr_key     (valkyr-server key with the "ingest" role)
--   valkyr_prefix  (match id prefix, unique per server)
--
-- Source units are inches, Z up, yaw 0 along +X and 90 along +Y, pitch
-- positive looking down. valkyr: meters, Y up, yaw 0 along +Z and 90 along
-- +X, pitch positive up. valkyr (x, y, z) = (X, Z, Y) * 0.0254,
-- yaw = 90 - yaw, pitch = -pitch.

if not SERVER then return end

local cv_url = CreateConVar("valkyr_url", "http://127.0.0.1:7420", FCVAR_ARCHIVE + FCVAR_PROTECTED)
local cv_key = CreateConVar("valkyr_key", "", FCVAR_ARCHIVE + FCVAR_PROTECTED)
local cv_prefix = CreateConVar("valkyr_prefix", "gmod", FCVAR_ARCHIVE)

local M = 0.0254
local queue = {}
local seq = {}
local cursor = 0
local sending, polling = false, false
local match_id = cv_prefix:GetString() .. "-" .. os.time()
local pending_shot = {}

local function now_ms()
    return math.floor(SysTime() * 1000)
end

local function wrap(a)
    a = a % 360
    if a > 180 then a = a - 360 end
    return a
end

-- JSON is written by hand so player ids (32 bit Steam account ids) and
-- times stay integers.
local function num(v) return string.format("%.4f", v) end
local function vec(p)
    return string.format('{"x":%s,"y":%s,"z":%s}', num(p.x * M), num(p.z * M), num(p.y * M))
end
local function pid(ply) return string.format("%d", ply:AccountID()) end

local function push(s) queue[#queue + 1] = s end

local function spawn(ply)
    seq[ply] = 0
    push(string.format('{"type":"spawn","player":%s,"server_time_ms":%d,"position":%s,"team":%d}',
        pid(ply), now_ms(), vec(ply:GetPos()), ply:Team()))
end

hook.Add("PlayerSpawn", "valkyr_spawn", function(ply)
    if ply:IsBot() then return end
    timer.Simple(0, function() if IsValid(ply) then spawn(ply) end end)
end)

timer.Create("valkyr_frames", 0.05, 0, function()
    local t = now_ms()
    for _, ply in ipairs(player.GetHumans()) do
        if ply:Alive() then
            seq[ply] = (seq[ply] or 0) + 1
            local ang = ply:EyeAngles()
            push(string.format('{"type":"frame","player":%s,"seq":%d,"client_time_ms":%d,"server_time_ms":%d,'
                .. '"position":%s,"yaw":%s,"pitch":%s,"on_ground":%s,"jump":%s}',
                pid(ply), seq[ply], t, t, vec(ply:GetPos()), num(wrap(90 - ang.y)), num(-wrap(ang.p)),
                tostring(ply:IsOnGround()), tostring(ply:KeyDown(IN_JUMP))))
        end
    end
end)

-- Shots: one per bullet batch; a hit in the same tick fills target and bone.
hook.Add("EntityFireBullets", "valkyr_shots", function(ent, data)
    if not (IsValid(ent) and ent:IsPlayer() and not ent:IsBot()) then return end
    local ang = ent:EyeAngles()
    pending_shot[ent] = { t = now_ms(), yaw = wrap(90 - ang.y), pitch = -wrap(ang.p) }
end)

local bones = { [HITGROUP_HEAD] = "head", [HITGROUP_CHEST] = "body", [HITGROUP_STOMACH] = "body",
    [HITGROUP_LEFTARM] = "limb", [HITGROUP_RIGHTARM] = "limb", [HITGROUP_LEFTLEG] = "limb",
    [HITGROUP_RIGHTLEG] = "limb" }

hook.Add("ScalePlayerDamage", "valkyr_hits", function(victim, hitgroup, dmg)
    local att = dmg:GetAttacker()
    local s = IsValid(att) and pending_shot[att]
    if s and not victim:IsBot() then
        s.target = pid(victim)
        s.bone = bones[hitgroup]
    end
end)

hook.Add("Tick", "valkyr_flush_shots", function()
    for ply, s in pairs(pending_shot) do
        if IsValid(ply) then
            local extra = ""
            if s.target then extra = extra .. ',"target":' .. s.target end
            if s.bone then extra = extra .. ',"bone":"' .. s.bone .. '"' end
            push(string.format('{"type":"shot","player":%s,"client_time_ms":%d,"server_time_ms":%d,'
                .. '"weapon":0,"yaw":%s,"pitch":%s,"latency_ms":%d%s}',
                pid(ply), s.t, s.t, num(s.yaw), num(s.pitch), math.floor(ply:Ping() / 2), extra))
        end
    end
    pending_shot = {}
end)

hook.Add("PlayerFootstep", "valkyr_steps", function(ply, pos)
    if ply:IsBot() then return end
    push(string.format('{"type":"sound","player":%s,"server_time_ms":%d,"position":%s,"radius":20}',
        pid(ply), now_ms(), vec(pos)))
end)

local function headers()
    return { Authorization = "Bearer " .. cv_key:GetString() }
end

timer.Create("valkyr_send", 0.25, 0, function()
    if sending or #queue == 0 then return end
    local batch = {}
    for i = 1, math.min(#queue, 5000) do batch[i] = queue[i] end
    local rest = {}
    for i = #batch + 1, #queue do rest[#rest + 1] = queue[i] end
    queue = rest
    sending = true
    HTTP({
        url = cv_url:GetString() .. "/v1/matches/" .. match_id .. "/events",
        method = "POST", type = "application/json", headers = headers(),
        body = '{"events":[' .. table.concat(batch, ",") .. "]}",
        success = function(code, body)
            sending = false
            if code ~= 200 then print("[valkyr] events rejected: " .. code .. " " .. body) end
        end,
        failed = function(reason) sending = false print("[valkyr] send failed: " .. reason) end,
    })
end)

timer.Create("valkyr_poll", 2, 0, function()
    if polling then return end
    polling = true
    HTTP({
        url = cv_url:GetString() .. "/v1/actions?since=" .. cursor .. "&limit=100",
        method = "GET", headers = headers(),
        success = function(code, body)
            polling = false
            if code ~= 200 then return end
            local data = util.JSONToTable(body)
            if not data then return end
            for _, a in ipairs(data.actions or {}) do
                if a.match_id == match_id and (a.action == "kick" or a.action == "restrict" or a.action == "ban") then
                    for _, ply in ipairs(player.GetHumans()) do
                        if ply:AccountID() == a.player then
                            ply:Kick("Removed by the server anti-cheat")
                        end
                    end
                end
            end
            cursor = data.cursor or cursor
        end,
        failed = function() polling = false end,
    })
end)

hook.Add("ShutDown", "valkyr_end", function()
    HTTP({ url = cv_url:GetString() .. "/v1/matches/" .. match_id .. "/end", method = "POST",
        type = "application/json", body = "{}", headers = headers() })
end)
