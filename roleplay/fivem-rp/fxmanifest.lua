fx_version 'cerulean'
game 'gta5'
lua54 'yes'

name 'valkyr_rp'
description 'Valkyr server side anti-cheat for GTA V roleplay: event firewall, state checks, framework hooks, txAdmin and Discord'
author 'kwy404'
version '0.1.0'

shared_script 'config.lua'

server_scripts {
  'server/locale.lua',
  'server/main.lua',
  'server/discord.lua',
  'server/bans.lua',
  'server/store.lua',
  'server/economy.lua',
  'server/firewall.lua',
  'server/entities.lua',
  'server/txadmin.lua',
  'server/frameworks/esx.lua',
  'server/frameworks/qbcore.lua',
  'server/frameworks/qbox.lua',
  'server/frameworks/oxcore.lua',
  'server/frameworks/vrp.lua',
  'server/frameworks/standalone.lua',
  'server/boot.lua',
}

-- Bait strings only: this file is never executed on a legitimate client.
client_script 'client/baits.lua'

