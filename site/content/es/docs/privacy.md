---
title: Privacidad
description: Qué recopila valkyr, dónde se guarda, qué nunca sale de la máquina del jugador y cuánto tiempo se conserva. Para jugadores y dueños de servidores.
---

valkyr está hecho para juzgar lo que un servidor de juego ya sabe, no para mirar dentro de las computadoras de los jugadores.

## Para los jugadores

- **La mayor parte de valkyr se ejecuta en el servidor de juego.** Lee tu movimiento, tu puntería, tus disparos y la economía dentro del juego, los mismos datos que el servidor necesita para hacer funcionar el juego.
- **No se instala nada en tu computadora**, ni por parte de valkyr-server ni de los puentes para juegos. Nada se ejecuta con permisos de administrador.
- **Si un juego incluye el SDK de cliente opcional,** este envía una lista corta y fija de señales, detallada abajo, y nada más.
- **Sin ids de hardware, sin nombres de usuario, sin listas de procesos, sin capturas de pantalla.** Ni desde el servidor ni desde el SDK de cliente.
- **Puedes preguntar por qué.** Cada veredicto nombra la regla, los números y los límites. Un jugador baneado puede apelar.

## Qué guarda el servidor

| Dato | Dónde | Por cuánto tiempo |
|---|---|---|
| Ids de jugador elegidos por el juego | Almacenamiento del dueño del servidor | Mientras el jugador tenga confianza, registros de moderación o casos abiertos |
| La confianza y la evidencia que la respalda | Igual | La evidencia decae con una vida media; los registros se conservan hasta que se eliminan |
| Bans, advertencias, expulsiones, apelaciones | Igual | Hasta que el operador los revoca o los elimina |
| Registro de auditoría | Igual | Según la política de retención del operador |
| Vínculos entre cuentas (opcional) | Igual, como hashes con sal | `retention_days`, 180 por defecto |

El dueño del servidor ejecuta valkyr en sus propias máquinas. El proyecto valkyr no recibe nada: no hay telemetría, ni servidor de licencias, ni servicio en la nube.

## Los vínculos entre cuentas son opcionales

Vincular cuentas (para comprobar smurfs y evasión de bans) está desactivado por defecto. Cuando un juego lo activa, los identificadores se guardan solo como hashes mezclados con una sal secreta por despliegue, las cuentas que no se ven durante `retention_days` se olvidan y el juego decide qué tipos de identificador envía.

## El SDK de cliente

Cuando un juego usa [valkyr-client](doc:client-sdk), esta es la lista completa de lo que puede contener un heartbeat, tomada de la documentación del crate:

@include crates/valkyr-client/src/lib.rs lines=29-50 strip=//! title=what the client sends lang=text

Dos señales son opcionales: hashes de nombres de archivo de módulos inesperados y hashes de los títulos de ventanas que cubren el juego. Los títulos en sí nunca se envían y los hashes llevan una sal por sesión, así que no se pueden seguir de una sesión a otra.

## La capa guard opcional y el nivel de kernel

La capa separada valkyr-guard y su sensor de kernel opcional vigilan el proceso del juego en busca de manipulaciones. Los nombres locales (rutas de módulos, nombres de procesos, clases de ventana) nunca salen de la máquina en texto claro: un hallazgo lleva un id del paquete firmado o un hash con sal por sesión. El nivel de kernel necesita el consentimiento del jugador y está desactivado salvo que el juego lo pida.

## Para los dueños de servidores

Tú eres el responsable de los datos que guarda tu servidor valkyr. Informa a tus jugadores de que usas un anti-cheat, qué observa y cómo pueden apelar. Mantén en privado las claves, las sales y la contraseña de la base de datos, y elige para el registro de auditoría una política de retención que cumpla con la ley que te aplica.
