-- Valkyr settings. Roblox only allows HTTP from servers with Game Settings > Security > Allow HTTP
-- Requests enabled. HttpService cannot reach localhost or private addresses: put the Valkyr server on a
-- public host (behind TLS), and keep the key secret: only server scripts can read this module.
return {
	base_url = "https://valkyr.example.com",
	api_key = "change-me",
	signing_secret = "",
	match_id = "roblox-main",
	batch_size = 50,
	flush_interval_ms = 1000,
	frame_hz = 2,
	max_events_per_second = 30,
	max_queue = 3000,
	max_attempts = 5,
	retry_base_ms = 1000,
	poll_interval_ms = 3000,
	min_action = "review",
	enforce = false, -- false: verdicts are logged and sent to admins, nobody is removed
	allow_ban = false,
	restrict_minutes = 1440,
	ping_warn_ms = 250,
	admin_user_ids = {}, -- exempt from checks and notified of verdicts
}
