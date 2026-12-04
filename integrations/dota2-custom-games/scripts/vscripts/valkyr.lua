-- valkyr bridge for Dota 2 custom games (VScript, server side).
--
-- UNTESTED EXAMPLE. Only for custom games: the script runs in the custom
-- game's server VM. Regular matchmaking has no operator run servers, so it
-- cannot be used there.
--
-- Usage from addon_game_mode.lua:
--   local Valkyr = require("valkyr")
--   function Activate()
--       Valkyr:Start({ url = "http://your-valkyr-host:7420", key = "ingest-key", prefix = "mygame" })
--   end
--
-- Source 2 units, Z up. valkyr (x, y, z) = (X, Z, Y) * 0.0254, yaw = 90 -
-- source yaw. Dota is top down, so pitch is 0 and aim checks do not apply;
-- movement speed, teleport and ability cooldown checks do.

local Valkyr = {}
local M = 0.0254

local function wrap(a)
    a = a % 360
    if a > 180 then a = a - 360 end
    return a
end

local function nowMs() return math.floor(GameRules:GetGameTime() * 1000) end

local function vec(p)
    return string.format('{"x":%.4f,"y":%.4f,"z":%.4f}', p.x * M, p.z * M, p.y * M)
end

function Valkyr:Start(cfg)
    self.url = cfg.url
    self.key = cfg.key or ""
    self.match = (cfg.prefix or "dota") .. "-" .. tostring(math.floor(Time()))
    self.abilityIds = cfg.ability_ids or {}  -- ability name -> id declared in the valkyr-server config
    self.queue, self.seq, self.cursor = {}, {}, 0
    ListenToGameEvent("dota_player_used_ability", Dynamic_Wrap(Valkyr, "OnAbility"), self)
    ListenToGameEvent("npc_spawned", Dynamic_Wrap(Valkyr, "OnSpawned"), self)
    GameRules:GetGameModeEntity():SetThink("Tick", self, "valkyr_tick", 0.1)
    self.nextSend, self.nextPoll = 0, 0
end

function Valkyr:Push(s) self.queue[#self.queue + 1] = s end

-- Steam account ids are 32 bit and print exactly with %d.
local function pid(playerId) return string.format("%d", PlayerResource:GetSteamAccountID(playerId)) end

function Valkyr:OnSpawned(ev)
    local unit = EntIndexToHScript(ev.entindex)
    if not unit or not unit:IsRealHero() then return end
    local playerId = unit:GetPlayerOwnerID()
    if playerId < 0 then return end
    self.seq[playerId] = 0
    self:Push(string.format('{"type":"spawn","player":%s,"server_time_ms":%d,"position":%s,"team":%d}',
        pid(playerId), nowMs(), vec(unit:GetAbsOrigin()), unit:GetTeamNumber()))
end

function Valkyr:OnAbility(ev)
    local id = self.abilityIds[ev.abilityname]
    if not id or not ev.PlayerID then return end
    self:Push(string.format('{"type":"ability","player":%s,"server_time_ms":%d,"ability":%d}',
        pid(ev.PlayerID), nowMs(), id))
end

function Valkyr:Tick()
    local t = nowMs()
    for playerId = 0, DOTA_MAX_PLAYERS - 1 do
        if PlayerResource:IsValidPlayerID(playerId) then
            local hero = PlayerResource:GetSelectedHeroEntity(playerId)
            if hero and hero:IsAlive() then
                self.seq[playerId] = (self.seq[playerId] or 0) + 1
                local f = hero:GetForwardVector()
                local yaw = math.deg(math.atan2(f.y, f.x))
                self:Push(string.format('{"type":"frame","player":%s,"seq":%d,"client_time_ms":%d,'
                    .. '"server_time_ms":%d,"position":%s,"yaw":%.3f,"pitch":0,"on_ground":true,"jump":false}',
                    pid(playerId), self.seq[playerId], t, t, vec(hero:GetAbsOrigin()), wrap(90 - yaw)))
            end
        end
    end
    if Time() >= self.nextSend then self.nextSend = Time() + 0.5; self:Send() end
    if Time() >= self.nextPoll then self.nextPoll = Time() + 3; self:Poll() end
    return 0.1
end

function Valkyr:Request(method, path, body, done)
    local req = CreateHTTPRequestScriptVM(method, self.url .. path)
    req:SetHTTPRequestHeaderValue("Authorization", "Bearer " .. self.key)
    if body then req:SetHTTPRequestRawPostBody("application/json", body) end
    req:Send(function(res) if done then done(res.StatusCode, res.Body) end end)
end

function Valkyr:Send()
    if self.sending or #self.queue == 0 then return end
    local batch = self.queue
    self.queue = {}
    self.sending = true
    self:Request("POST", "/v1/matches/" .. self.match .. "/events",
        '{"events":[' .. table.concat(batch, ",") .. "]}", function(code, body)
            self.sending = false
            if code ~= 200 then print("[valkyr] events rejected: " .. tostring(code) .. " " .. tostring(body)) end
        end)
end

function Valkyr:Poll()
    self:Request("GET", "/v1/actions?since=" .. self.cursor .. "&limit=100", nil, function(code, body)
        if code ~= 200 or not body then return end
        local data = json.decode(body)  -- verify: the json library available to your VScript VM
        if not data then return end
        for _, a in ipairs(data.actions or {}) do
            if a.match_id == self.match and (a.action == "kick" or a.action == "restrict" or a.action == "ban") then
                for playerId = 0, DOTA_MAX_PLAYERS - 1 do
                    if PlayerResource:IsValidPlayerID(playerId)
                        and PlayerResource:GetSteamAccountID(playerId) == a.player then
                        -- Verify for your game mode; DisconnectClient is the documented way
                        -- to remove a player from a custom game.
                        DisconnectClient(playerId, true)
                    end
                end
            end
        end
        self.cursor = data.cursor or self.cursor
    end)
end

return Valkyr
