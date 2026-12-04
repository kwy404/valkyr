-- Valkyr RP for MTA:SA. Restart the resource after editing.
Config = {
  locale = 'pt', -- 'pt', 'en' or 'es'
  valkyr = {
    base_url = 'http://127.0.0.1:7420', api_key = 'change-me', signing_secret = '', match_id = 'mta-main',
    batch_size = 50, flush_interval_ms = 500, frame_hz = 4, max_events_per_second = 60, max_queue = 5000,
    max_attempts = 5, retry_base_ms = 500, poll_interval_ms = 2000, min_action = 'review',
    enforce = false, allow_ban = false, restrict_minutes = 1440, ping_warn_ms = 250,
  },
  local_enforce = false,            -- true: strong findings kick or ban locally
  honeypot_action = 'ban',
  alert_min_severity = 0.7, kick_min_severity = 0.9,
  admin_acl = 'Admin',              -- ACL group exempt from checks (isObjectInACLGroup)
  discord = { webhook = '', username = 'Valkyr', min_interval_ms = 2000, mention = '' },
  firewall = {
    strikes_limit = 5, strike_window_ms = 60000, strict = false,
    -- Every client triggered event is seen through addDebugHook('preEvent'); a call that fails its rule
    -- is skipped (the handler never runs). Events without a rule pass unless strict = true.
    events = {
      ['shop:buy'] = { args = { { t = 'string', max_len = 32, pattern = '^[%w_]+$' }, { t = 'number', int = true, min = 1, max = 20 } }, rate = { max = 3, per_ms = 2000 } },
      ['job:payout'] = { args = { { t = 'number', min = 1, max = 1500 } }, rate = { max = 1, per_ms = 30000 } },
    },
    honeypots = { 'valkyr:bait:giveMoney', 'valkyr:bait:setAdmin', 'valkyr:bait:spawnItem', 'valkyr:bait:giveWeapon' },
    -- Element data keys clients must never write (setElementData with sync=true from a client).
    protected_data = { 'money', 'bank', 'job', 'admin', 'inventory', 'level' },
  },
  state = {
    blacklist = { vehicle = {}, object = {}, ped = {}, explosion = {}, weapon = { '35', '36', '37', '38' } }, -- rocket launchers, minigun
  },
  economy = {
    max_gain_per_event = { default = 25000 }, max_gain_per_minute = { default = 60000 },
    job_payout_cap = { police = 3000, mechanic = 2500, taxi = 1500 },
    max_items_per_minute = 60, max_item_count_per_event = 500, blacklisted_items = { 'weapon_rpg' },
    balance_poll_ms = 5000, unexplained_gain = 5000,
  },
}
