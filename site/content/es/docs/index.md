---
title: Documentación de valkyr
nav: Introducción
description: Todo lo que necesitas para ejecutar valkyr, conectar un juego, leer veredictos y actuar. El servidor primero, código abierto, cliente y kernel opcionales.
---

valkyr es un anti-cheat de código abierto que se ejecuta junto a tu servidor de juego. El servidor ya sabe dónde está cada jugador, hacia dónde mira, cuándo dispara y qué compra. valkyr lee esa telemetría, la contrasta con la física, los límites humanos y la estadística, y convierte lo que encuentra en veredictos explicables. No hace falta ejecutar nada con permisos de administrador en la máquina del jugador.

## Cómo encajan las piezas

| Pieza | Qué es | Dónde se ejecuta |
|---|---|---|
| `valkyr-core` | El motor de detección: reglas, modelos y el registro de confianza. Una biblioteca de Rust sin E/S. | Dentro del proceso, o dentro de `valkyr-server` |
| `valkyr-server` | Servicio HTTP alrededor del motor: claves de API, webhooks, jurado de revisión, bans y apelaciones, almacenamiento. | Tu máquina, junto al servidor de juego |
| CLI `valkyr` | `init`, `run`, `simulate`, `verify-webhook`, `review`. | Donde sea que operes el servidor |
| `valkyr-client` | SDK de cliente opcional: heartbeats de sesión firmados y algunas pistas de integridad. Modo usuario. | Dentro del cliente del juego |
| `valkyr-ffi` | ABI de C con `valkyr.h`, usada por los bindings de C, C++, C# y Godot. | Dentro del proceso |
| Puentes | Plugins de servidor para juegos existentes: Minecraft, FiveM, Rust, CS2 y muchos más. | Dentro del servidor de juego |

## Por dónde empezar

- **¿Administras un servidor comunitario?** Lee el [Inicio rápido](doc:quick-start) y luego elige tu juego en la sección Juegos de la barra lateral.
- **¿Desarrollas tu propio juego?** Lee [Conceptos](doc:concepts) y [Tu propio juego](doc:your-own-game), y luego el SDK de tu motor.
- **¿Estás evaluando valkyr?** Lee [Detectores](doc:detectors), el [modelo de ML](doc:ml-model) y el [modelo de amenazas](doc:threat-model) para saber qué puede detectar y qué no.
- **¿Lo vas a operar?** [Configuración](doc:configuration), [API HTTP](doc:api), [Webhooks](doc:webhooks) y [Bans y apelaciones](doc:bans-appeals).

::: note Estado
valkyr es joven. El motor, el servidor, el simulador y los bindings están probados en este repositorio; la mayoría de los puentes para juegos están marcados como sin probar hasta que alguien los ejecute en un servidor real. Cada página indica qué partes se verificaron y cómo.
:::

## Principios

- **El servidor es la autoridad.** Las señales del cliente son pistas. Suben un poco la sospecha y nunca deciden por sí solas.
- **Cada alerta se puede explicar.** Nombra la regla, los valores medidos y los límites con los que se compararon.
- **Ningún evento aislado banea a nadie.** Las acciones de sanción necesitan evidencia de varias reglas independientes, la evidencia decae y los bans permanentes están desactivados salvo que los actives.
- **Determinista.** El motor nunca lee un reloj ni una fuente aleatoria, así que una grabación se repite con los mismos veredictos en cualquier máquina.
