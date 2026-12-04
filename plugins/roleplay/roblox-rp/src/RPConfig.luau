-- Roblox roleplay protections. All checks run on the server.
return {
	locale = "pt", -- messages sent to admins: pt, en, es
	local_enforce = false, -- true: strong findings kick locally, false: log and tell admins only
	kick_min_severity = 0.9,
	discord_webhook = "", -- Discord only accepts webhook calls through a proxy: HttpService cannot call discord.com directly
	firewall = {
		strikes_limit = 5,
		strike_window_ms = 60000,
		strict = false,
		-- rules for RemoteEvents you connect through RP.connect(remote, name, handler)
		events = {
			BuyItem = { args = { { t = "string", max_len = 32, pattern = "^[%w_]+$" }, { t = "number", int = true, min = 1, max = 20 } }, rate = { max = 3, per_ms = 2000 } },
			CollectPayout = { args = {}, rate = { max = 1, per_ms = 30000 } },
		},
		-- Decoy RemoteEvents created in ReplicatedStorage. Executors list them; honest clients never fire them.
		honeypots = { "AdminCommand", "GiveCash", "SetLeaderstat", "GiveTool", "BanPlayer" },
	},
	state = {
		max_walkspeed = 32, -- anything above is flagged (default Roblox walk speed is 16)
		max_jump_power = 120,
		max_speed_foot = 40, -- studs per second between samples
		teleport_min_dist = 120,
		fly_ticks = 8, -- freefall with no vertical speed for this many samples
		noclip_raycast = true, -- a move that passes through a collidable part
		blacklisted_tools = { "AdminTool", "BanHammer" },
		max_tools_per_minute = 20,
	},
	economy = {
		accounts = { "Cash", "Coins", "Gold" }, -- leaderstats names watched
		max_gain_per_event = 5000,
		max_gain_per_minute = 20000,
		job_payout_cap = {},
	},
}
