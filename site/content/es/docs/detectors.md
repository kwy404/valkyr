---
title: Detectores
description: Cada regla que incluye valkyr-core, agrupada por familia, con su peso de evidencia y el resumen que escribe. Generado desde el código Rust.
---

Cada detector es un id de regla como `movement.speed`. Las tablas de abajo se generan desde el código al compilar el sitio: la regla, su peso de evidencia por defecto (la razón de verosimilitud logarítmica de `trust.rs`) y el formato del resumen que escribe en una alerta, con los números mostrados como N.

::: note Los pesos son valores por defecto
Los pesos y umbrales se pueden configurar por juego en `valkyr.toml`. Consulta [Configuración](doc:configuration).
:::

## Movimiento y vista

Límites físicos y de entrada: velocidad con tolerancia para la latencia, teletransportes, vuelo y noclip a través de colliders, tiempos de salto, scripts de bunny hop, pitch fuera del rango válido y spin bots.

@gen rules crates/valkyr-core/src/movement.rs

## Combate

Cadencia de fuego y tiempos de recarga según la tabla de armas, impactos a través de muros, impactos fuera de alcance y silent aim, donde el objetivo declarado está lejos de donde miraba el jugador.

@gen rules crates/valkyr-core/src/combat.rs

## Puntería

Saltos de mira que ninguna muñeca produce, trigger bots que disparan en el tick en que aparece un objetivo, tiempos de reacción inhumanos y los modelos aprendidos. El modelo logístico `aim.model` evalúa estadísticas por enfrentamiento; el modelo de secuencias `aim.seq` lee el movimiento de la vista en bruto. Consulta [Modelo de ML](doc:ml-model).

@gen rules crates/valkyr-core/src/aim.rs

@gen rules crates/valkyr-core/src/seq.rs

## Ventaja de información

Los wallhacks se notan en un jugador que sigue o apunta de antemano a enemigos que no puede ver, mucho más a menudo de lo que explicaría el azar. Los señuelos son entidades falsas que el servidor muestra a un solo jugador; mirar o disparar a uno es una evidencia fuerte.

@gen rules crates/valkyr-core/src/info.rs

## Red y tiempos

Paquetes repetidos, speed hacks que aceleran el reloj del cliente, relojes que van hacia atrás, fake lag usado para teletransportarse y macros con tiempos regulares de máquina.

@gen rules crates/valkyr-core/src/network.rs

## Economía

Invariantes del dinero y de los objetos: saldos negativos, valores por encima de un tope, ganancias más rápidas de lo que el juego permite, objetos duplicados y saldos del cliente y del servidor que no coinciden.

@gen rules crates/valkyr-core/src/economy.rs

## Verdad del servidor

El cliente declara un valor (munición, vida, tiempo de recarga) y el servidor tiene el real. Una discrepancia o un valor imposible genera una alerta.

@gen rules crates/valkyr-core/src/state.rs

## Cuentas

Comprobaciones opcionales entre partidas: cuentas smurf cuya habilidad salta muy por encima de su historial, y evasión de bans mediante huellas de juego de un jugador baneado. Los vínculos entre cuentas solo se guardan si los activas.

@gen rules crates/valkyr-core/src/evasion.rs

## Señales del cliente

Cuando usas [valkyr-client](doc:client-sdk) o la capa valkyr-guard, sus señales entran como reglas `client.*`. Son pistas: un veredicto construido solo con señales del cliente se limita a `review`.

## Culling, señuelos y honeypots

La detección no es la única defensa. valkyr también ayuda al servidor a enviar menos:

- **El culling** decide qué enemigos podría ver u oír un jugador, para que el servidor nunca envíe el resto. Un wallhack no puede mostrar lo que el cliente nunca recibió.
- **El difuminado de posiciones** agrega ruido a los enemigos lejanos que solo se oyen.
- **Los honeypots** colocan señuelos donde solo un tramposo miraría.
