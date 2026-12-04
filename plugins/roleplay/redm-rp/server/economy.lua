-- Economy guard: money, bank, items, job payouts. Framework adapters call these functions.
local E = Config.economy
local tracked = {}  -- src -> account -> balance
local window = {}   -- src -> account -> list of {t, amount}
local items = {}    -- src -> list of timestamps

local function cap(tbl, account) return tbl[account] or tbl.default end

local function lower_contains(s, needle) return s:lower():find(needle, 1, true) ~= nil end

--- A change the framework applied. delta can be negative. balance is the balance afterwards.
function Valkyr.economy_event(src, account, delta, balance, reason)
  local id = Valkyr.id_of(src)
  if not id then return end
  reason = reason or ''
  tracked[src] = tracked[src] or {}
  tracked[src][account] = balance
  Valkyr.client:economy(id, account, delta, balance, reason:sub(1, 64))
  if delta <= 0 then return end
  if balance < 0 then Valkyr.report(src, 'economy.negative', 0.7, account .. ' balance ' .. balance, 'economy') end
  if delta > cap(E.max_gain_per_event, account) then
    Valkyr.report(src, 'economy.gain_event', 0.9, string.format('%s +%d (%s)', account, delta, reason), 'economy')
  end
  for job, limit in pairs(E.job_payout_cap) do
    if lower_contains(reason, job) and delta > limit then
      Valkyr.report(src, 'economy.job_payout', 0.9, string.format('%s paid %d, cap %d (%s)', job, delta, limit, reason), 'economy')
    end
  end
  local now = Valkyr.now_ms()
  window[src] = window[src] or {}
  local w = window[src][account] or {}
  window[src][account] = w
  w[#w + 1] = { now, delta }
  local sum, keep = 0, {}
  for _, e in ipairs(w) do
    if now - e[1] < 60000 then keep[#keep + 1] = e; sum = sum + e[2] end
  end
  window[src][account] = keep
  if sum > cap(E.max_gain_per_minute, account) then
    Valkyr.report(src, 'economy.gain_minute', 0.9, string.format('%s +%d in a minute', account, sum), 'economy')
    window[src][account] = {}
  end
end

--- Items the framework added or removed. action is 'add' or 'remove'.
function Valkyr.item_event(src, item, count, action, reason)
  local id = Valkyr.id_of(src)
  if not id then return end
  item = tostring(item):lower()
  count = tonumber(count) or 1
  Valkyr.client:economy(id, 'item:' .. item, action == 'add' and count or -count, 0, reason)
  if action ~= 'add' then return end
  if not Valkyr.is_admin(src) then
    for _, b in ipairs(E.blacklisted_items) do
      if item == b:lower() then Valkyr.report(src, 'economy.blacklisted_item', 0.95, item .. ' x' .. count, 'economy') end
    end
  end
  if count > E.max_item_count_per_event then
    Valkyr.report(src, 'economy.item_count', 0.85, item .. ' x' .. count, 'economy')
  end
  local now = Valkyr.now_ms()
  local l = items[src] or {}
  items[src] = l
  l[#l + 1] = now
  while #l > 0 and now - l[1] >= 60000 do table.remove(l, 1) end
  if #l > E.max_items_per_minute then
    Valkyr.report(src, 'economy.item_rate', 0.8, #l .. ' item additions in a minute', 'economy')
    items[src] = {}
  end
end

--- Job change, kept for the audit trail and for payout caps.
function Valkyr.job_event(src, job, grade)
  local id = Valkyr.id_of(src)
  if id then Valkyr.client:profile(id, { team = nil }) end
  Valkyr.log(string.format('job %s grade %s for %s', tostring(job), tostring(grade), tostring(src)))
end

--- Balance read by the poller. A jump no hook explained is money injected through another path.
function Valkyr.poll_balance(src, account, real)
  local id = Valkyr.id_of(src)
  tracked[src] = tracked[src] or {}
  local prev = tracked[src][account]
  tracked[src][account] = real
  if prev == nil or not id then return end
  if real - prev >= E.unexplained_gain then
    Valkyr.client:economy(id, account, 0, real, 'unexplained')
    Valkyr.report(src, 'economy.unexplained', 0.85, string.format('%s jumped %d -> %d with no hook', account, prev, real), 'economy')
  elseif real < 0 then
    Valkyr.report(src, 'economy.negative', 0.7, account .. ' balance ' .. real, 'economy')
  end
end

AddEventHandler('playerDropped', function()
  local src = source
  tracked[src], window[src], items[src] = nil, nil, nil
end)

--- Adapters register a reader: fn(src) -> {cash = n, bank = n} and the loop polls it.
function Valkyr.start_balance_poll(read, every_ms)
  CreateThread(function()
    while true do
      Wait(every_ms or E.balance_poll_ms)
      for _, p in ipairs(GetPlayers()) do
        local src = tonumber(p)
        local ok, accounts = pcall(read, src)
        if ok and type(accounts) == 'table' then
          for account, real in pairs(accounts) do Valkyr.poll_balance(src, account, real) end
        end
      end
    end
  end)
end
