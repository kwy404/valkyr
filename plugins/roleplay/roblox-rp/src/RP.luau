--!nocheck
-- Roleplay layer on top of Valkyr: RemoteEvent firewall, honeypot remotes, humanoid and movement
-- checks, leaderstats and tool watchers.
local Players = game:GetService("Players")
local ReplicatedStorage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
local Workspace = game:GetService("Workspace")

local Firewall = require(script.Parent.Firewall)
local State = require(script.Parent.State)
local Cfg = require(script.Parent.RPConfig)

local RP = {}
local Valkyr

local MSG = {
	pt = { kick = "Removido pelo sistema anti-cheat.", admin = "[Valkyr] %s (%s): %s" },
	en = { kick = "Removed by the anti-cheat system.", admin = "[Valkyr] %s (%s): %s" },
	es = { kick = "Expulsado por el sistema anti-cheat.", admin = "[Valkyr] %s (%s): %s" },
}
local function L(k)
	return (MSG[Cfg.locale] or MSG.en)[k]
end

local function nowMs()
	return DateTime.now().UnixTimestampMillis
end

local function report(player, rule, severity, detail)
	print(("[valkyr] %s %s %.2f %s"):format(player.Name, rule, severity, detail))
	if Valkyr.client then
		Valkyr.client:client_signal(tostring(player.UserId), { "rp:" .. rule })
	end
	if Cfg.local_enforce and not Valkyr.isAdmin(player) and severity >= Cfg.kick_min_severity then
		player:Kick(L("kick"))
	end
end
RP.report = report

local fw = Firewall.new({
	now_ms = nowMs,
	log = print,
	strikes_limit = Cfg.firewall.strikes_limit,
	strike_window_ms = Cfg.firewall.strike_window_ms,
	strict = Cfg.firewall.strict,
	player_pos = function(player)
		local c = player.Character
		local r = c and c:FindFirstChild("HumanoidRootPart")
		return r and { x = r.Position.X, y = r.Position.Y, z = r.Position.Z } or nil
	end,
	on_strikes = function(player, info)
		report(player, "firewall.strikes", 0.9, "repeated blocked calls, last: " .. info.event .. " " .. info.reason)
	end,
	on_honeypot = function(player, name)
		report(player, "honeypot", 1.0, name)
	end,
})
RP.firewall = fw
for name, spec in pairs(Cfg.firewall.events) do
	fw:rule(name, spec)
end

--- Connects a RemoteEvent with the firewall in front: handler(player, ...) only runs for valid calls.
function RP.connect(remote, name, handler)
	return remote.OnServerEvent:Connect(function(player, ...)
		if fw:check(player, name, ...) then
			handler(player, ...)
		end
	end)
end

--- Same for a RemoteFunction.
function RP.invoke(remote, name, handler)
	remote.OnServerInvoke = function(player, ...)
		if fw:check(player, name, ...) then
			return handler(player, ...)
		end
		return nil
	end
end

local st = State.new({ now_ms = nowMs, max_speed_foot = Cfg.state.max_speed_foot, teleport_min_dist = Cfg.state.teleport_min_dist })

local function ensureHoneypots()
	for _, name in ipairs(Cfg.firewall.honeypots) do
		fw:honeypot(name)
		local r = ReplicatedStorage:FindFirstChild(name)
		if not r then
			r = Instance.new("RemoteEvent")
			r.Name = name
			r.Parent = ReplicatedStorage
		end
		r.OnServerEvent:Connect(function(player)
			fw:hit(player, name)
		end)
	end
end

local lastPos = {}
local flyTicks = {}
local toolTimes = {}

local function watchPlayer(player)
	local id = tostring(player.UserId)
	-- leaderstats
	local window = {}
	local function watchStat(stat)
		local ok = false
		for _, a in ipairs(Cfg.economy.accounts) do
			if a == stat.Name then ok = true end
		end
		if not ok or not stat:IsA("ValueBase") then
			return
		end
		local last = stat.Value
		stat.Changed:Connect(function(value)
			local delta = value - last
			last = value
			Valkyr.economy(player, stat.Name, delta, value, "leaderstats")
			if delta > Cfg.economy.max_gain_per_event then
				report(player, "economy.gain_event", 0.9, ("%s +%d"):format(stat.Name, delta))
			end
			if delta > 0 then
				local t = nowMs()
				table.insert(window, { t, delta })
				local sum = 0
				for i = #window, 1, -1 do
					if t - window[i][1] >= 60000 then
						table.remove(window, i)
					else
						sum += window[i][2]
					end
				end
				if sum > Cfg.economy.max_gain_per_minute then
					report(player, "economy.gain_minute", 0.9, ("%s +%d in a minute"):format(stat.Name, sum))
					table.clear(window)
				end
			end
		end)
	end
	local function onLeaderstats(folder)
		for _, c in ipairs(folder:GetChildren()) do
			watchStat(c)
		end
		folder.ChildAdded:Connect(watchStat)
	end
	local ls = player:FindFirstChild("leaderstats")
	if ls then
		onLeaderstats(ls)
	end
	player.ChildAdded:Connect(function(c)
		if c.Name == "leaderstats" then
			onLeaderstats(c)
		end
	end)
	-- tools
	local function watchBackpack(bp)
		bp.ChildAdded:Connect(function(tool)
			for _, b in ipairs(Cfg.state.blacklisted_tools) do
				if tool.Name == b and not Valkyr.isAdmin(player) then
					report(player, "economy.blacklisted_item", 0.95, tool.Name)
				end
			end
			local t = nowMs()
			local l = toolTimes[player] or {}
			toolTimes[player] = l
			table.insert(l, t)
			while #l > 0 and t - l[1] >= 60000 do
				table.remove(l, 1)
			end
			if #l > Cfg.state.max_tools_per_minute then
				report(player, "economy.item_rate", 0.8, #l .. " tools in a minute")
				toolTimes[player] = {}
			end
			Valkyr.client:economy(id, "item:" .. tool.Name:lower(), 1, 0, "tool")
		end)
	end
	local bp = player:FindFirstChildOfClass("Backpack")
	if bp then
		watchBackpack(bp)
	end
	player.ChildAdded:Connect(function(c)
		if c:IsA("Backpack") then
			watchBackpack(c)
		end
	end)
	player.CharacterAdded:Connect(function()
		st:authorize_move(id, nowMs(), 6000)
		lastPos[player] = nil
	end)
end

local rayParams = RaycastParams.new()
rayParams.FilterType = Enum.RaycastFilterType.Exclude

local function checkPlayer(player, t)
	local char = player.Character
	local hum = char and char:FindFirstChildOfClass("Humanoid")
	local root = char and char:FindFirstChild("HumanoidRootPart")
	if not hum or not root or Valkyr.isAdmin(player) then
		return
	end
	local id = tostring(player.UserId)
	local pos = { x = root.Position.X, y = root.Position.Y, z = root.Position.Z }
	for _, f in ipairs(st:observe(id, { t = t, pos = pos, health = hum.Health, max_health = hum.MaxHealth, in_vehicle = hum.SeatPart ~= nil, admin = false })) do
		report(player, f.rule, f.severity, f.summary)
	end
	if hum.WalkSpeed > Cfg.state.max_walkspeed then
		report(player, "state.walkspeed", 0.85, "WalkSpeed " .. hum.WalkSpeed)
	end
	if hum.UseJumpPower and hum.JumpPower > Cfg.state.max_jump_power then
		report(player, "state.jumppower", 0.8, "JumpPower " .. hum.JumpPower)
	end
	-- fly: freefall without any vertical movement
	local state = hum:GetState()
	if state == Enum.HumanoidStateType.Freefall and math.abs(root.AssemblyLinearVelocity.Y) < 0.5 then
		flyTicks[player] = (flyTicks[player] or 0) + 1
		if flyTicks[player] >= Cfg.state.fly_ticks then
			report(player, "state.fly", 0.85, "hovering in freefall")
			flyTicks[player] = 0
		end
	else
		flyTicks[player] = 0
	end
	-- noclip: the straight path between samples crosses a collidable part
	if Cfg.state.noclip_raycast and lastPos[player] and t > (st.p[id] and st.p[id].grace_until or 0) then
		rayParams.FilterDescendantsInstances = { char }
		local from = lastPos[player]
		local delta = root.Position - from
		if delta.Magnitude > 2 and delta.Magnitude < Cfg.state.teleport_min_dist then
			local hit = Workspace:Raycast(from, delta, rayParams)
			if hit and hit.Instance.CanCollide and not hit.Instance:IsDescendantOf(Workspace.Terrain) then
				report(player, "state.noclip", 0.7, "path crosses " .. hit.Instance:GetFullName())
			end
		end
	end
	lastPos[player] = root.Position
end

function RP.start(valkyr)
	Valkyr = valkyr
	ensureHoneypots()
	for _, p in ipairs(Players:GetPlayers()) do
		watchPlayer(p)
	end
	Players.PlayerAdded:Connect(watchPlayer)
	Players.PlayerRemoving:Connect(function(p)
		fw:forget(p)
		st:forget(tostring(p.UserId))
		lastPos[p], flyTicks[p], toolTimes[p] = nil, nil, nil
	end)
	-- monitor mode: remotes that exist at start get a rate counter (log and strike, no blocking)
	for _, d in ipairs(ReplicatedStorage:GetDescendants()) do
		if d:IsA("RemoteEvent") and Cfg.firewall.events[d.Name] == nil and not table.find(Cfg.firewall.honeypots, d.Name) then
			d.OnServerEvent:Connect(function(player, ...)
				fw:check(player, d.Name, ...)
			end)
		end
	end
	local acc = 0
	RunService.Heartbeat:Connect(function(dt)
		acc += dt
		if acc < 0.5 then
			return
		end
		acc = 0
		local t = nowMs()
		for _, p in ipairs(Players:GetPlayers()) do
			checkPlayer(p, t)
		end
	end)
end

return RP
