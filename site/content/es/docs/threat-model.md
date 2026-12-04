---
title: Modelo de amenazas
description: Qué detecta valkyr, qué no y por qué. Una lista honesta de ataques contra un anti-cheat que prioriza el lado del servidor.
---

La línea principal de valkyr es el servidor: solo puede juzgar lo que el servidor ve. Esta página explica qué significa eso en la práctica.

## Lo que detecta bien

| Ataque | Por qué se nota |
|---|---|
| Speed hacks, teletransportes, vuelo, noclip | Las posiciones rompen la física que conoce el servidor. |
| Aimbots descarados y spin bots | Un movimiento de vista que ninguna mano produce; saltos en un solo tick. |
| Trigger bots | Disparos en el tick en que aparece un objetivo, una y otra vez. |
| Fuego rápido, sin tiempo de recarga | La tabla de armas dice qué es posible. |
| Silent aim, impactos a través de muros | El impacto declarado no coincide con la vista ni con la línea de visión. |
| Exploits de economía y objetos | El dinero y los objetos obedecen invariantes que mantiene el servidor. |
| Ataques de repetición y de tiempos | Los números de secuencia y los relojes no cuadran. |

La tabla de evaluación de la página de inicio muestra las tasas de detección y los falsos positivos de cada uno de estos en simulación.

## Lo que detecta en parte

| Ataque | Límite |
|---|---|
| Aimbots humanizados | Se detectan a lo largo de muchos enfrentamientos, rara vez en uno. En la simulación actual, aproximadamente uno de cada cinco llega a revisión o más dentro de una partida. |
| Wallhacks | Las estadísticas solas no detectan casi ninguno en la simulación actual. El culling es la defensa principal: elimina la mayor parte de los datos que necesita un wallhack. |
| Radar y ESP | Los señuelos atrapan a los jugadores que reaccionan a entidades que solo la trampa muestra, pero solo algunas veces. |
| Smurfs y evasión de bans | Comprobaciones de cuentas opcionales; sugieren, no prueban. |

## Lo que no detecta

- **Trampas que solo dan información, usadas con disciplina.** Un radar en una segunda pantalla con puntería legítima casi no deja nada en la telemetría.
- **Trampas de hardware** (tarjetas DMA, dispositivos de puntería externos) que producen una entrada de aspecto humano. El nivel de kernel opcional y la capa de cliente pueden notar algunas; el servidor solo, no.
- **Todo lo que tu servidor no envía.** Si el juego nunca reporta disparos, ninguna regla de disparos puede dispararse.

## Ataques contra el propio valkyr

| Ataque | Defensa |
|---|---|
| Eventos falsificados desde un cliente | Solo el servidor de juego tiene una clave `ingest`. Los clientes nunca hablan directamente con valkyr-server. |
| Heartbeats de cliente falsificados o repetidos | Claves de sesión Ed25519, rotación de claves, nonces del servidor y números de secuencia. |
| Matar el escáner de cliente | El silencio, un reloj congelado y las pasadas detenidas son señales en sí mismas. |
| Webhooks falsificados | Firma HMAC-SHA256 con marca de tiempo y una tolerancia de cinco minutos. |
| Abuso de la API | Roles y límites de solicitudes por clave, límites de tamaño del cuerpo, claves de idempotencia. |
| Colusión del jurado | Asignación aleatoria de los miembros del jurado, seguimiento de su precisión y detección de colusión. |

## Falsos positivos

El objetivo del diseño es que a un jugador legítimo nunca lo expulse un solo detector. Las acciones de sanción necesitan evidencia de dos reglas o grupos independientes, la evidencia decae, las señales del cliente se limitan a revisión y los bans permanentes están desactivados salvo que los actives. La simulación publicada cuenta las partidas de jugadores legítimos que llegaron a revisión o a una acción más fuerte:

@gen eval-honest

Y la tasa de detección por trampa, en las mismas partidas:

@gen eval-cheats

::: warn La simulación no es la realidad
Los números vienen de un simulador con jugadores modelados. Los jugadores reales, la latencia real y las trampas reales serán distintos. Ejecuta valkyr en modo de solo registro en tus servidores antes de confiar en él.
:::
