-- Valkyr RP configuration. Everything here is read on the server; the client only receives
-- client/baits.lua. Restart the resource after editing.
Config = {}

Config.locale = 'pt' -- 'pt', 'en' or 'es': language of Discord alerts, kick messages, admin chat

Config.valkyr = {
  base_url = 'http://127.0.0.1:7420',
  api_key = 'change-me',          -- ingest key of the Valkyr server (roles ingest + read)
  signing_secret = '',            -- optional: adds Valkyr-Signature to every request
  match_id = 'fivem-main',
  batch_size = 50,
  flush_interval_ms = 500,
  frame_hz = 4,                   -- position ticks per player and second
  max_events_per_second = 60,
  max_queue = 5000,
  max_attempts = 5,
  retry_base_ms = 500,
  poll_interval_ms = 2000,
  min_action = 'review',
  enforce = false,                -- false: verdicts are logged and sent to Discord, nobody is removed
  allow_ban = false,              -- true: a ban verdict bans, otherwise it kicks
  restrict_minutes = 1440,
  ping_warn_ms = 250,
}

-- 'auto' picks the first running of: qbox, qbcore, esx, ox, vrp. Or force one:
-- 'esx', 'qbcore', 'qbox', 'ox', 'vrp', 'vrpex', 'standalone'
Config.framework = 'auto'

-- false: findings from the firewall, entity and state checks are logged, sent to Discord and
-- streamed to Valkyr, but nobody is kicked by them. true: strong findings kick or ban locally.
Config.local_enforce = false
Config.honeypot_action = 'ban'    -- 'log', 'kick' or 'ban' (applies when local_enforce = true)
Config.alert_min_severity = 0.7   -- Discord alert threshold, 0..1
Config.kick_min_severity = 0.9    -- local kick threshold (local_enforce = true)
Config.admin_ace = 'valkyr.admin' -- admins with this ace are exempt from state checks and see alerts

Config.discord = {
  webhook = '',                   -- Discord webhook URL, empty disables alerts
  username = 'Valkyr',
  min_interval_ms = 2000,         -- one message per interval, the rest is queued (max 50)
  mention = '',                   -- for example '<@&123456789012345678>'
}

Config.shadow_bucket = 4242       -- shadow_queue verdicts move the player to this routing bucket (enforce only)

Config.firewall = {
  strict = false,                 -- true blocks events that have no rule (only for guarded events)
  strikes_limit = 5,              -- blocked calls inside the window before the player is reported
  strike_window_ms = 60000,
  -- Rules for events you guard with exports.valkyr_rp:Guard(name, handler) or that appear in monitor.
  -- args: {t='number'|'string'|'boolean'|'table'|'any', min, max, int, max_len, pattern, one_of, optional}
  -- near: {x,y,z,r} the player must stand within r meters of the point (needs OneSync)
  events = {
    ['shop:buy'] = {
      args = { { t = 'string', max_len = 32, pattern = '^[%w_]+$' }, { t = 'number', int = true, min = 1, max = 20 } },
      rate = { max = 3, per_ms = 2000 },
      near = nil, -- {x = 25.7, y = -1347.3, z = 29.5, r = 12.0}
    },
    ['job:payout'] = {
      args = { { t = 'number', min = 1, max = 1500 } },
      rate = { max = 1, per_ms = 30000 },
    },
  },
  -- Events of other resources that are watched (not blocked: other resources still run their handler).
  -- A blocked call is logged, counted as a strike and reported. Adjust to the events your scripts use.
  monitor = {
    ['esx:giveInventoryItem'] = { rate = { max = 6, per_ms = 5000 } },
    ['esx:removeInventoryItem'] = { rate = { max = 6, per_ms = 5000 } },
    ['QBCore:Server:AddItem'] = { rate = { max = 4, per_ms = 5000 } },
    ['QBCore:Server:RemoveItem'] = { rate = { max = 6, per_ms = 5000 } },
    ['qb-garbagejob:server:payout'] = { rate = { max = 2, per_ms = 60000 } },
  },
  -- Decoy events: no script of yours registers them and no honest client calls them. Their names
  -- also appear in client/baits.lua so menus that scan client scripts or brute force names hit them.
  honeypots = {
    'valkyr_rp:bait:giveMoney', 'valkyr_rp:bait:setJob', 'valkyr_rp:bait:spawnItem',
    'valkyr_rp:bait:setAdmin', 'valkyr_rp:bait:giveWeapon',
  },
}

Config.state = {
  max_speed_foot = 11.0, max_speed_vehicle = 95.0, teleport_min_dist = 30.0, grace_ms = 4000,
  noclip_ticks = 4, godmode_hits = 3,
  spawn_per_minute = { vehicle = 6, object = 20, ped = 4 },
  spawn_concurrent = { vehicle = 3, object = 25, ped = 5 },
  explosion_per_minute = 6, fire_per_minute = 20,
  -- model names (as strings) or joaat hashes written as strings, per kind
  blacklist = {
    vehicle = { 'rhino', 'lazer', 'hydra', 'oppressor', 'oppressor2', 'khanjali', 'apc', 'savage', 'buzzard', 'valkyrie', 'akula' },
    object = { 'prop_air_bigradar', 'prop_gas_tank_01a' },
    ped = { 'a_f_y_topless_01' },
    explosion = { '2', '7', '9', '16', '22', '25', '29', '31', '34' }, -- grenade launcher, tanks, planes, bomb, rocket types
    weapon = { 'WEAPON_RAILGUN', 'WEAPON_MINIGUN', 'WEAPON_RPG', 'WEAPON_HOMINGLAUNCHER', 'WEAPON_GRENADELAUNCHER' },
  },
  exempt_blacklist_for_admins = true,
}

Config.economy = {
  -- impossible payout limits: one payment and a rolling minute, by account
  max_gain_per_event = { cash = 25000, bank = 250000, default = 25000 },
  max_gain_per_minute = { cash = 60000, bank = 400000, default = 60000 },
  -- limits per job (payout reasons that contain the job name): per event
  job_payout_cap = { police = 3000, ambulance = 3000, mechanic = 2500, taxi = 1500, garbage = 1200, trucker = 4000 },
  max_items_per_minute = 60,       -- items added to one player per minute
  max_item_count_per_event = 500,
  blacklisted_items = { 'weapon_rpg', 'weapon_minigun', 'weapon_railgun', 'money_bag_admin' },
  balance_poll_ms = 5000,          -- unexplained balance jumps (money injection through unhooked paths)
  unexplained_gain = 5000,         -- jump size that counts as injection
}

-- Standalone / vRP adapters read these functions (names as exposed by your base).
Config.vrp = {
  proxy_name = 'vRP',              -- Proxy.getInterface name
  user_id_fn = 'getUserId',        -- vRP.getUserId(source)
  wallet_fn = 'getMoney',          -- vRP.getMoney(user_id)
  bank_fn = 'getBankMoney',        -- vRP.getBankMoney(user_id)
  inventory_fn = 'getInventory',   -- vRP.getInventory(user_id) -> table of [item] = {amount = n}
  poll_ms = 3000,
}
