---
title: Rust
description: Usa valkyr-core directamente desde un servidor de juego en Rust: crea un motor, envía eventos, lee veredictos y confianza, graba y repite partidas.
---

`valkyr-core` es una biblioteca de Rust simple, sin E/S, sin reloj y sin código unsafe. Agrégala a tu servidor:

```sh
cargo add valkyr-core --git https://github.com/kwy404/valkyr
```

## Envía eventos, lee veredictos

El ejemplo de la documentación del crate: un jugador que recorre 1 m cada 50 ms (20 m/s) recibe una alerta de velocidad.

@include crates/valkyr-core/src/lib.rs lines=21-38 strip=//! title=main.rs lang=rust

`Engine::ingest` devuelve los veredictos que produjo el evento. Cada `Verdict` tiene las alertas (regla, severidad, resumen, evidencia), la confianza del jugador y la acción recomendada.

## Qué enviar

Usa el estado propio del servidor: posiciones después de que corrió tu código de movimiento, ángulos de vista de la entrada validada, disparos con la latencia que mediste. Consulta [Conceptos](doc:concepts) para los tipos de evento y [Tu propio juego](doc:your-own-game) para el conjunto mínimo.

## Configuración

`Config::default()` está ajustado para un shooter típico con velocidades al caminar de unos 7 m/s. Cada campo se puede cambiar; la página de [Configuración](doc:configuration#engine) los lista todos.

## Grabar y repetir

Como el motor es determinista, una `Recording` de una partida se repite con los mismos veredictos en cualquier lugar. Adjunta grabaciones a los casos de revisión, o repítelas después de cambiar un umbral para ver qué habría pasado.

## Bevy y otros motores

Llama al motor desde un sistema que se ejecute después de resolver el movimiento y el combate, una vez por tick, con el estado autoritativo. Mantén el motor en un solo hilo; es lo bastante liviano para ejecutarse en línea a las tasas de tick de un servidor.
