---
title: Panel
description: valkyr-dashboard, el panel del operador para partidas en vivo, confianza, revisión, bans, reglas, integraciones y webhooks, en una página estática.
---

valkyr-dashboard es el panel del operador de valkyr-server: una página estática que alojas junto al servidor o abres desde el disco. Se comunica con la API HTTP con una clave `read` (y una clave `moderator` para la moderación), no guarda nada en servidores propios y está disponible en inglés, portugués, español y japonés, en modo oscuro y claro.

<div class="browser"><div class="browser-bar"><span class="lights" aria-hidden="true"><i></i><i></i><i></i></span><span class="browser-url">valkyr-dashboard / overview</span></div><div class="browser-view"><img class="only-dark" src="../assets/screens/overview-dark.webp" alt="Resumen de valkyr-dashboard con jugadores en línea, partidas en vivo, detecciones por minuto y alertas" width="1200" height="1250" loading="lazy"><img class="only-light" src="../assets/screens/overview-light.webp" alt="Resumen de valkyr-dashboard con el tema claro" width="1200" height="1250" loading="lazy"></div></div>

## Pantallas

| Pantalla | Qué haces ahí |
|---|---|
| Resumen | Jugadores en línea, partidas en vivo, detecciones por minuto, la distribución de confianza y las alertas más recientes. |
| Partidas en vivo | Cada partida en curso con sus jugadores y las últimas alertas. |
| Cola de revisión | Casos con su paquete de evidencia, ventanas de repetición y votos del jurado. |
| Perfil del jugador | La confianza a lo largo del tiempo, cada veredicto con su regla y sus números, cuentas vinculadas y situación. |
| Bans y apelaciones | Bans con alcance, oleadas de bans y apelaciones que esperan una decisión. |
| Detecciones y reglas | Cada regla, su peso y con qué frecuencia se disparó. |
| Niveles de protección | Qué niveles pide tu juego y cuántos jugadores usan cada uno. |
| Integraciones | Servidores de juego y puentes conectados. |
| Webhooks y alertas | Webhooks firmados por tipo de evento con historial de entregas. |
| Claves de API y equipo | Claves, roles y miembros del jurado. |

Las capturas de la página de inicio muestran el panel con sus datos de demostración integrados.

## Actualizaciones en vivo

`GET /v1/stream` envía server sent events con nuevos veredictos, acciones, registros de moderación y señales de guard, así que el panel se actualiza sin consultas periódicas. Un cliente lento pierde los eventos más antiguos y recibe un evento `stream.dropped` en lugar de ralentizar el servidor.

@gen config crates/valkyr-server/src/config.rs StreamSection prefix=stream
