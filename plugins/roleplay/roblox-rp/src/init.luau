--!nocheck
-- Valkyr for Roblox: server ModuleScript. Streams joins, movement, combat, economy and chat counters to a
-- Valkyr server through HttpService and applies verdicts with Player:Kick and the BanAsync API.
local HttpService = game:GetService("HttpService")
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")

local Core = require(script.Core)
local Sha = require(script.Sha256)
local Config = require(script.Config)

local Valkyr = {}
Valkyr.Core = Core
Valkyr.Config = Config

local byId = {} -- id string -> Player
local client

local function nowMs()
	return DateTime.now().UnixTimestampMillis
end

local function isAdmin(player)
	return table.find(Config.admin_user_ids, player.UserId) ~= nil
end
Valkyr.isAdmin = isAdmin

local function log(msg)
	print("[valkyr] " .. msg)
end

local function applyVerdict(v, ctx)
	local player = byId[tostring(v.player)]
	log(("verdict %s for %s: %s"):format(v.action, player and player.Name or tostring(v.player), tostring(v.reason)))
	if not player then
		return
	end
	for _, p in ipairs(Players:GetPlayers()) do
		if isAdmin(p) then
			-- hook for your own admin UI; default is the output log
			log("notify admin " .. p.Name)
		end
	end
	if not ctx.enforce then
		return
	end
	if v.action == "kick" then
		player:Kick("Removed by the anti-cheat system.")
	elseif v.action == "restrict" or (v.action == "ban" and ctx.allow_ban) then
		local duration = v.action == "ban" and -1 or ctx.restrict_minutes * 60
		local ok, err = pcall(function()
			Players:BanAsync({
				UserIds = { player.UserId },
				Duration = duration,
				DisplayReason = "Banned by the anti-cheat system.",
				PrivateReason = "valkyr: " .. tostring(v.reason),
				ApplyToUniverse = false,
			})
		end)
		if not ok then
			log("BanAsync failed: " .. tostring(err))
			player:Kick("Removed by the anti-cheat system.")
		end
	elseif v.action == "ban" then
		player:Kick("Removed by the anti-cheat system.")
	end
end

--- Starts streaming. Call once from a Script in ServerScriptService.
function Valkyr.start()
	local o = table.clone(Config)
	o.now_ms = nowMs
	o.log = log
	o.hmac = Sha.hmac
	o.after = function(ms, fn)
		task.delay(ms / 1000, fn)
	end
	o.http = function(method, url, headers, body, cb)
		task.spawn(function()
			local ok, res = pcall(function()
				return HttpService:RequestAsync({ Url = url, Method = method, Headers = headers, Body = body })
			end)
			if ok and res then
				cb(res.StatusCode, res.Body)
			else
				cb(0, tostring(res))
			end
		end)
	end
	o.on_verdict = applyVerdict
	client = Core.new(o)
	Valkyr.client = client

	local function track(player)
		local id = tostring(player.UserId)
		byId[id] = player
		local function spawned(char)
			local root = char:WaitForChild("HumanoidRootPart", 10)
			if root then
				client:spawn(id, { x = root.Position.X, y = root.Position.Y, z = root.Position.Z }, 0)
			end
		end
		player.CharacterAdded:Connect(spawned)
		if player.Character then
			task.spawn(spawned, player.Character)
		end
		player.Chatted:Connect(function(msg)
			client:chat(id, #msg)
		end)
	end
	Players.PlayerAdded:Connect(track)
	for _, p in ipairs(Players:GetPlayers()) do
		track(p)
	end
	Players.PlayerRemoving:Connect(function(player)
		byId[tostring(player.UserId)] = nil
	end)

	local acc = 0
	RunService.Heartbeat:Connect(function(dt)
		acc += dt
		if acc < 0.25 then
			return
		end
		acc = 0
		client:tick()
		for _, player in ipairs(Players:GetPlayers()) do
			local char = player.Character
			local root = char and char:FindFirstChild("HumanoidRootPart")
			if root then
				local look = root.CFrame.LookVector
				local yaw = math.deg(math.atan2(look.X, look.Z))
				local hum = char:FindFirstChildOfClass("Humanoid")
				local grounded = hum and hum.FloorMaterial ~= Enum.Material.Air or false
				client:frame(tostring(player.UserId), { x = root.Position.X, y = root.Position.Y, z = root.Position.Z }, yaw, 0, grounded, false)
				client:ping(tostring(player.UserId), player:GetNetworkPing() * 1000, 0)
			end
		end
	end)
	game:BindToClose(function()
		client:end_match()
	end)
	return client
end

--- Economy hook: Valkyr.economy(player, "cash", +100, newBalance, "quest reward")
function Valkyr.economy(player, account, delta, balance, reason)
	client:economy(tostring(player.UserId), account, delta, balance, reason)
end

--- Combat hook: Valkyr.shot(shooter, {weapon = 1, target = victimPlayer})
function Valkyr.shot(player, info)
	client:shot(tostring(player.UserId), {
		weapon = info.weapon or 0,
		yaw = info.yaw or 0,
		pitch = info.pitch or 0,
		target = info.target and tostring(info.target.UserId) or nil,
		bone = info.bone,
		latency_ms = math.floor(player:GetNetworkPing() * 1000),
	})
end

function Valkyr.kill(killer, victim)
	if victim then
		client:death(tostring(victim.UserId))
	end
	if killer and killer ~= victim then
		client:kill(tostring(killer.UserId))
	end
end

return Valkyr
