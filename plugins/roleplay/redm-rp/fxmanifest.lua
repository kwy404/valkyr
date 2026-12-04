fx_version 'cerulean'
game 'rdr3'
rdr3_warning 'I acknowledge that this is a prerelease build of RedM, and I am aware my resources *will* become incompatible once RedM ships.'
lua54 'yes'

name 'valkyr_rp_redm'
description 'Valkyr server side anti-cheat for RedM roleplay: event firewall, state checks, VORP, RSG and RedEM:RP hooks, Discord'
author 'kwy404'
version '0.1.0'

shared_script 'config.lua'

server_scripts {
  'server/locale.lua',
  'server/main.lua',
  'server/discord.lua',
  'server/bans.lua',
  'server/economy.lua',
  'server/firewall.lua',
  'server/entities.lua',
  'server/txadmin.lua',
  'server/frameworks/qbcore.lua',
  'server/frameworks/vorp.lua',
  'server/frameworks/rsg.lua',
  'server/frameworks/redemrp.lua',
  'server/frameworks/standalone.lua',
  'server/boot.lua',
}

client_script 'client/baits.lua'
