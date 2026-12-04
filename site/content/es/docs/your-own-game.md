---
title: Tu propio juego
description: Conecta a valkyr un juego propio: qué eventos enviar, cómo elegir entre ejecutarlo en el proceso o por HTTP y cómo actuar ante los veredictos.
---

Si escribes el servidor del juego, tú decides cómo ve valkyr la partida. Hay dos formas de ejecutarlo, y ambas usan el mismo motor.

## En el proceso o como servicio

| | En el proceso | Como servicio |
|---|---|---|
| Cómo | Enlaza `valkyr-core` (Rust) o `valkyr-ffi` (ABI de C) en tu servidor | Ejecuta `valkyr-server` y envía eventos por HTTP |
| Latencia | Microsegundos, sin red | Una solicitud HTTP local por lote |
| Extras | Tú construyes el almacenamiento, la revisión y los webhooks | Claves de API, jurado de revisión, bans, apelaciones, webhooks, almacenamiento, panel |
| Ideal para | Motores con un servidor nativo y presupuestos de tick estrictos | Todo lo demás, y cualquier cosa con más de un servidor |

La mayoría de los juegos deberían empezar con el servicio: un detector que se cae no puede tumbar tu servidor de juego, y las funciones de moderación vienen incluidas.

## Lo mínimo que hay que enviar

1. **Frames** de cada jugador, unas cuantas veces por segundo (de 4 a 32 Hz está bien): posición, yaw, pitch, contacto con el suelo y entrada de salto, con la hora del servidor.
2. **Disparos** con los ángulos de vista en el momento de disparar, el objetivo y el hueso declarados, y la latencia.
3. **Geometría del mundo** una vez por partida, para poder comprobar la línea de visión.
4. **Fin de partida**, para que se cierren las estadísticas por partida.

Agrega economía, objetos, habilidades y sonidos cuando tu juego los tenga; cada uno habilita más detectores. Consulta [Conceptos](doc:concepts) para la lista de eventos y la [API HTTP](doc:api) para cada campo.

## Elige tu motor

- **Unity**: el [SDK de C#](doc:sdk-csharp) en una build de servidor dedicado.
- **Unreal Engine**: el [wrapper de C++](doc:sdk-cpp) en el módulo de tu servidor.
- **Godot**: el [puente de Godot](doc:sdk-godot) en un servidor headless.
- **Servidores en Rust** (Bevy y otros): [valkyr-core directamente](doc:sdk-rust).
- **Cualquier otra cosa**: la [API de C](doc:sdk-c), o HTTP simple desde cualquier lenguaje.

## Actúa según los veredictos

Consulta `GET /v1/actions?since=<cursor>` desde el servidor de juego, o recibe [webhooks](doc:webhooks). Cada acción nombra al jugador, la acción (`review`, `shadow_queue`, `kick`, `restrict`, `ban`) y la evidencia que la respalda. Tu servidor decide qué significa una expulsión o una restricción en tu juego.

::: warn Empieza en modo de solo registro
Deja que valkyr funcione en silencio durante unos días. Mira los veredictos que habría producido, ajusta los umbrales si tu juego es más rápido o más lento de lo que suponen los valores por defecto, y solo entonces actúa sobre ellos.
:::

## Opcional: el SDK de cliente

Si distribuyes tu propio cliente, [valkyr-client](doc:client-sdk) agrega heartbeats de sesión firmados, atestación de la build y algunas pistas de integridad, todo en modo usuario. No es obligatorio, y el servidor nunca confía en él más que en la evidencia del lado del servidor.
