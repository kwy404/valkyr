---
title: SDK de cliente
description: valkyr-client, el SDK de cliente opcional en modo usuario: heartbeats de sesión firmados, atestación de la build y pistas de integridad.
---

`valkyr-client` es opcional. Vive dentro del cliente de tu juego, se ejecuta en modo usuario, no necesita permisos de administrador y no instala nada. Le da al servidor tres cosas que el servidor no puede medir por sí mismo:

1. **Una sesión firmada.** Claves Ed25519 nuevas por sesión, rotadas según un calendario y que responden a nonces del servidor, así que los heartbeats no se pueden falsificar ni repetir.
2. **Atestación de la build.** El hash de la build del juego y un hash raíz sobre los propios archivos del juego, comparados con las builds que permites.
3. **Pistas de integridad.** Un depurador conectado, breakpoints de hardware, una biblioteca precargada, saltos del reloj de pared, cambios en memoria de la sección de código del juego.

El servidor nunca confía en él más que en su propia evidencia: las señales del cliente entran como alertas `client.*`, y un veredicto construido solo con ellas se limita a `review`.

## El handshake

El cliente saluda, el servidor responde con un desafío, el cliente envía un heartbeat firmado, el servidor lo verifica y reporta los problemas. En un juego real, el JSON viaja por tu propio canal de red hasta el servidor de juego, que lo reenvía a valkyr-server (`POST /v1/sessions` y `POST /v1/sessions/{session_id}/heartbeat`).

@include crates/valkyr-client/examples/heartbeat.rs lines=14-82 title=heartbeat.rs lang=rust

Ejecútalo con `cargo run -p valkyr-client --example heartbeat`.

## Exactamente lo que se envía

Esta tabla forma parte de la documentación del crate y se incluye aquí tal como está escrita:

@include crates/valkyr-client/src/lib.rs lines=29-50 strip=//! title=valkyr-client/src/lib.rs lang=text

No se recopila nada más: ni identificadores de hardware, ni nombres de usuario, ni listas de procesos, ni listas de archivos fuera del manifiesto, ni capturas de pantalla. Consulta [Privacidad](doc:privacy).

## Ajustes de sesión

@gen config crates/valkyr-server/src/config.rs ClientSection prefix=client

## Desde otros lenguajes

La ABI de C expone la misma sesión de cliente (`valkyr_client_new`, `valkyr_client_hello_json`, `valkyr_client_handle_challenge_json`, `valkyr_client_heartbeat_json`) y las funciones del manifiesto. Consulta las páginas de [C](doc:sdk-c), [C++](doc:sdk-cpp) y [C#](doc:sdk-csharp).
