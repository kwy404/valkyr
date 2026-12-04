-- Valkyr for Garry's Mod DarkRP. Edit and restart the map or server.
return {
  locale = 'pt',
  valkyr = {
    base_url = 'http://127.0.0.1:7420', api_key = 'change-me', signing_secret = '', match_id = 'darkrp-main',
    batch_size = 50, flush_interval_ms = 500, frame_hz = 4, max_events_per_second = 60, max_queue = 5000,
    max_attempts = 5, retry_base_ms = 500, poll_interval_ms = 2000, min_action = 'review',
    enforce = false, allow_ban = false, restrict_minutes = 1440, ping_warn_ms = 250,
  },
  local_enforce = false, honeypot_action = 'ban', kick_min_severity = 0.9,
  discord_webhook = '', -- Discord rejects GMod HTTP: point this at your own relay if you want alerts
  admin_check = function(ply) return ply:IsSuperAdmin() end,
  firewall = {
    strikes_limit = 5, strike_window_ms = 60000,
    -- net messages: rate per player and the largest payload in bits. Names without a rule are only counted.
    net = {
      ['darkrp_shop_buy'] = { rate = { max = 3, per_ms = 2000 }, max_bits = 512 },
      ['darkrp_payout'] = { rate = { max = 1, per_ms = 30000 }, max_bits = 64 },
    },
    default_net_rate = { max = 40, per_ms = 1000 },
    -- decoy net strings: registered on the server, never sent by an honest client
    honeypots = { 'valkyr_bait_givemoney', 'valkyr_bait_setrank', 'valkyr_bait_spawnweapon', 'DarkRP_AdminGiveMoney' },
  },
  state = {
    spawn_per_minute = { object = 30, vehicle = 4, ped = 6 },
    blacklist = { object = { 'models/props_c17/oildrum001_explosive.mdl' }, vehicle = {}, ped = {}, explosion = {}, weapon = { 'weapon_physgun_admin' } },
  },
  economy = {
    max_gain_per_event = 50000, max_gain_per_minute = 150000, unexplained_gain = 20000,
    job_payout_cap = { cook = 2000, mayor = 5000 },
  },
}
