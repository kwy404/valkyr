-- Discord webhook alerts, queued and rate limited. Portuguese by default (Config.locale).
local queue = {}
local sending = false

local function pump()
  if sending or #queue == 0 then return end
  sending = true
  local body = table.remove(queue, 1)
  PerformHttpRequest(Config.discord.webhook, function() end, 'POST', body, { ['Content-Type'] = 'application/json' })
  SetTimeout(Config.discord.min_interval_ms, function()
    sending = false
    pump()
  end)
end

local function post(embed)
  if not Config.discord.webhook or Config.discord.webhook == '' then return end
  if #queue >= 50 then table.remove(queue, 1) end
  local content = (Config.discord.mention ~= '' and embed.color_high) and Config.discord.mention or nil
  embed.color_high = nil
  queue[#queue + 1] = Valkyr.V.encode({
    username = Config.discord.username, content = content, embeds = Valkyr.V.array({ embed }),
  })
  pump()
end

function Valkyr.discord_alert(src, rule, severity, detail, source_key, act_key)
  local name = GetPlayerName(src) or tostring(src)
  post({
    title = L('alert_title'),
    color = severity >= 0.9 and 15158332 or 15105570,
    color_high = severity >= 0.9,
    fields = Valkyr.V.array({
      { name = L('field_player'), value = name .. ' (' .. tostring(src) .. ')', inline = true },
      { name = L('field_rule'), value = rule, inline = true },
      { name = L('field_severity'), value = string.format('%.2f', severity), inline = true },
      { name = L('field_action'), value = L(act_key or 'act_logged'), inline = true },
      { name = L('field_source'), value = L(source_key or 'src_valkyr'), inline = true },
      { name = L('field_detail'), value = tostring(detail):sub(1, 900), inline = false },
    }),
  })
end

function Valkyr.discord_text(title, text)
  post({ title = title, color = 3447003, description = tostring(text):sub(1, 1800) })
end
