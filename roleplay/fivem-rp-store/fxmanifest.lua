fx_version 'cerulean'
game 'gta5'

name 'valkyr-store'
description 'Optional database for valkyr_rp (ESX, QBCore, vRP): ban cache, trust cache, offline queue. Uses the Kastor ORM.'
author 'kwy404'
version '0.1.0'

node_version '22'

server_script 'server.js'

-- Nothing here is required: valkyr_rp runs without this resource (bans stay in the KVP file).
