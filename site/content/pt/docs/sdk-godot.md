---
title: Godot
description: valkyr_bridge.gd, uma bridge em GDScript puro que roda em um servidor headless do Godot 4 e conversa com o valkyr-server via HTTP.
---

`bindings/godot/valkyr_bridge.gd` é GDScript puro para um servidor dedicado do Godot 4 (um export headless). Ele conversa via HTTP com um `valkyr-server` rodando ao lado:

- os eventos entram em uma fila e são enviados em lotes para `POST /v1/matches/{match_id}/events`;
- as ações de punição são consultadas em `GET /v1/actions` e emitidas como o sinal `action_received(player, action, reason)`;
- `end_match()` encerra a partida.

Isso dispensa um build nativo por plataforma e mantém a detecção em um processo separado, que um servidor de jogo travando não consegue derrubar.

::: warn Não testado
O Godot não estava disponível onde a bridge foi escrita, então o script ainda não foi executado. Relatos e correções são bem-vindos.
:::

## Uso

1. Rode o `valkyr-server` na mesma máquina com uma API key que tenha o papel `ingest`.
2. Adicione o `valkyr_bridge.gd` a um nó da cena do servidor, ou como autoload, e defina `server_url`, `api_key` e `match_id`.
3. Reporte os frames e reaja às ações:

@include bindings/godot/README.md fence=gdscript title=server.gd lang=gdscript

## Coordenadas

O Godot usa metros e Y para cima como o valkyr, mas um nó com `rotation.y = 0` olha ao longo de -Z, enquanto o yaw 0 do valkyr olha ao longo de +Z. A bridge faz a conversão: o yaw do valkyr é `rad_to_deg(rotation.y) + 180`, ajustado para a faixa de -180 a 180, e o pitch é `rad_to_deg(camera.rotation.x)`. As posições passam sem alteração.

## A bridge

@include bindings/godot/valkyr_bridge.gd title=valkyr_bridge.gd lang=gdscript
