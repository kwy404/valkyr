---
title: Godot
description: valkyr_bridge.gd, un puente en GDScript puro que se ejecuta en un servidor headless de Godot 4 y se comunica con valkyr-server por HTTP.
---

`bindings/godot/valkyr_bridge.gd` es GDScript puro para un servidor dedicado de Godot 4 (una exportación headless). Se comunica por HTTP con un `valkyr-server` que corre a su lado:

- los eventos se ponen en cola y se envían en lotes a `POST /v1/matches/{match_id}/events`;
- las acciones de sanción se consultan en `GET /v1/actions` y se emiten como la señal `action_received(player, action, reason)`;
- `end_match()` cierra la partida.

Así no hace falta una compilación nativa por plataforma y la detección queda en un proceso separado que un servidor de juego que se cae no puede tumbar.

::: warn Sin probar
Godot no estaba disponible donde se escribió el puente, así que el script no se ha ejecutado. Los reportes y correcciones son bienvenidos.
:::

## Uso

1. Ejecuta `valkyr-server` en la misma máquina con una clave de API que tenga el rol `ingest`.
2. Agrega `valkyr_bridge.gd` a un nodo de la escena del servidor, o como autoload, y configura `server_url`, `api_key` y `match_id`.
3. Reporta frames y actúa según las acciones:

@include bindings/godot/README.md fence=gdscript title=server.gd lang=gdscript

## Coordenadas

Godot usa metros e Y hacia arriba como valkyr, pero un nodo con `rotation.y = 0` mira hacia -Z, mientras que el yaw 0 de valkyr mira hacia +Z. El puente hace la conversión: el yaw de valkyr es `rad_to_deg(rotation.y) + 180`, ajustado al rango de -180 a 180, y el pitch es `rad_to_deg(camera.rotation.x)`. Las posiciones se pasan sin cambios.

## El puente

@include bindings/godot/valkyr_bridge.gd title=valkyr_bridge.gd lang=gdscript
