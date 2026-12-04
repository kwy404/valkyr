<p align="center"><img src="../../docs/art/headers/fivem-rp.svg" alt="GTA V roleplay (FiveM)" width="100%"></p>

# Valkyr: GTA V roleplay (FiveM)

[English](README.md) | [Português](README.pt.md) | **Español** | [日本語](README.ja.md)

La suite completa de protección para roleplay en FiveM: firewall de eventos con honeypots, comprobaciones de entidades y estado, ganchos de economía para ESX, QBCore, Qbox, ox_core y vRP, reflejo de txAdmin y alertas en portugués en Discord.

<img src="../../docs/art/icons/platform-lua.svg" width="20" height="20" alt=""> Método: Lua resource with framework adapters  
<img src="../../docs/art/icons/cat-roleplay.svg" width="20" height="20" alt=""> Categoría: Roleplay  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Estado: **Sintaxis o compilación verificada en local**

## Hecho con Kastor
El almacenamiento usa [Kastor](https://github.com/kwy404/kastor) (`kastor-orm` 0.2.0 en npm), el ORM TypeScript del mismo autor, con un esquema TypeScript simple y migraciones SQL legibles. Es opcional.

Frameworks: `ESX`, `QBCore`, `Qbox`, `ox_core`, `vRP`, `vRPex`, `txAdmin`

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> Cómo funciona

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `roleplay/fivem-rp`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `resources/[valkyr]/valkyr-rp (add `ensure valkyr-rp` after your framework)`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `resources/[valkyr]/valkyr-rp/config.lua`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## Requisitos

- Un servidor Valkyr en ejecución (cualquier host al que llegue el servidor del juego).
- FiveM server build 6000 o posterior
- One of ESX, QBCore, Qbox, ox_core, vRP, vRPex (or none: standalone)
- OneSync activado

## Instalación

1. Obtén la carpeta `roleplay/fivem-rp` de este repositorio.
2. Instala `roleplay/fivem-rp` en `resources/[valkyr]/valkyr-rp (add 'ensure valkyr-rp' after your framework)` en el servidor.
3. Inicia primero el servidor Valkyr (`valkyr-server`), anota su URL y la clave de ingest, y luego inicia o reinicia el servidor del juego una vez para que se cree `resources/[valkyr]/valkyr-rp/config.lua`.
4. Edita `resources/[valkyr]/valkyr-rp/config.lua`: define `base_url` y `api_key`, y `signing_secret` si usas firma. Deja `enforce` apagado los primeros días.
5. Reinicia el servidor del juego (o recarga el plugin) para aplicar los ajustes.

## Configuración

`resources/[valkyr]/valkyr-rp/config.lua`

| Opción | Por defecto | Significado |
|---|---|---|
| `base_url` | `http://127.0.0.1:7420` | Dirección del servidor Valkyr. |
| `api_key` | `change-me` | Clave de ingest (Bearer) del servidor Valkyr. |
| `signing_secret` | `(empty)` | Si se define, cada petición lleva el header Valkyr-Signature HMAC-SHA256. |
| `match_id` | `default` | Nombre de la partida Valkyr en la que reporta este servidor. Usa uno por servidor o ronda. |
| `batch_size` | `50` | Eventos por petición. |
| `flush_interval_ms` | `500` | Espera máxima antes de enviar un lote parcial. |
| `frame_hz` | `4` | Ticks de movimiento por jugador por segundo. |
| `max_events_per_second` | `60` | Límite por jugador de eventos que no son movimiento. |
| `max_queue` | `5000` | Cola acotada; los eventos más antiguos se descartan y se cuentan cuando se llena. |
| `max_attempts` | `5` | Reintentos para errores de red, 429 y 5xx (nunca para otros 4xx). |
| `retry_base_ms` | `500` | Retraso del primer reintento, se duplica en cada intento. |
| `timeout_ms` | `5000` | Timeout HTTP. |
| `poll_interval_ms` | `2000` | Frecuencia de consulta del feed de acciones de veredicto. |
| `min_action` | `review` | Menor acción de veredicto que se ejecuta: log, review, shadow_queue, kick, restrict, ban. |
| `enforce` | `false` | false: solo registrar y avisar a admins. true: aplicar expulsiones y bans. |
| `allow_ban` | `false` | false: un veredicto de ban se convierte en expulsión. true: banea. |
| `restrict_minutes` | `1440` | Duración del ban temporal de un veredicto restrict. |
| `ping_warn_ms` | `250` | Un ping por encima de esto se informa como señal de calidad de conexión. |
| `locale` | `pt` | Idioma de las alertas y mensajes en el juego: pt, en, es. |
| `framework` | `auto` | Adaptador de framework: auto detecta el que corre, o fuerza uno por nombre. |
| `valkyr.*` | `see table above` | Las mismas opciones de conexión y envío de la tabla del SDK (url, clave, firma, lotes, reintentos, polling). |
| `local_enforce` | `false` | Aplicar expulsiones localmente ante hallazgos locales fuertes (honeypots, modelos prohibidos) antes de un veredicto Valkyr. |
| `discord.webhook` | `(empty)` | URL del webhook de Discord para alertas. Vacío desactiva Discord. |
| `firewall.events` | `{}` | Reglas por evento: esquema de argumentos, tasa, cooldown, distancia, roles permitidos. Mira ejemplos en el config. |
| `firewall.honeypots` | `list` | Nombres de eventos que ningún cliente honesto llama. Un acierto es una señal fuerte. |
| `state.blacklist` | `lists` | Vehículos, objetos, peds, armas y explosiones prohibidos (tipos o modelos). |
| `economy.*` | `sane caps` | Límites de ganancia por evento y por minuto, tope de pago por trabajo, tasa y cantidad de objetos, objetos prohibidos. |

## Eventos enviados a Valkyr

- <img src="../../docs/art/icons/event-join.svg" width="20" height="20" alt=""> Entrada y salida con id de cuenta estable
- <img src="../../docs/art/icons/event-move.svg" width="20" height="20" alt=""> Ticks de movimiento con tasa limitada
- <img src="../../docs/art/icons/event-shot.svg" width="20" height="20" alt=""> Disparos, impactos y daño
- <img src="../../docs/art/icons/event-kill.svg" width="20" height="20" alt=""> Muertes y bajas
- <img src="../../docs/art/icons/event-chat.svg" width="20" height="20" alt=""> Volumen de chat para señales de spam (el texto nunca sale del servidor)
- <img src="../../docs/art/icons/event-ping.svg" width="20" height="20" alt=""> Ping y pérdida de paquetes
- <img src="../../docs/art/icons/event-firewall.svg" width="20" height="20" alt=""> Firewall de eventos del servidor: esquemas, límites, distancia, registro de llamadas bloqueadas
- <img src="../../docs/art/icons/event-honeypot.svg" width="20" height="20" alt=""> Eventos señuelo que ningún cliente honesto llama
- <img src="../../docs/art/icons/event-rp_economy.svg" width="20" height="20" alt=""> Ganchos de dinero, banco, objetos, pagos de trabajo y vehículos: duplicados, inyección, pagos imposibles
- <img src="../../docs/art/icons/event-state.svg" width="20" height="20" alt=""> Comprobaciones de estado: teletransporte, noclip, godmode, vida y chaleco, espectar
- <img src="../../docs/art/icons/event-entities.svg" width="20" height="20" alt=""> Comprobaciones de entidades: límites de spawn, explosiones, fuego, modelos prohibidos, arma no poseída
- <img src="../../docs/art/icons/event-discord.svg" width="20" height="20" alt=""> Alertas por webhook de Discord (portugués por defecto)
- <img src="../../docs/art/icons/event-txadmin.svg" width="20" height="20" alt=""> Reflejo de bans y avisos de txAdmin

## Acciones de veredicto

- <img src="../../docs/art/icons/action-log.svg" width="20" height="20" alt=""> `log`: registrar
- <img src="../../docs/art/icons/action-review.svg" width="20" height="20" alt=""> `review`: marcar para revisión
- <img src="../../docs/art/icons/action-shadow_queue.svg" width="20" height="20" alt=""> `shadow_queue`: cola sombra (marcar o mover a otro bucket)
- <img src="../../docs/art/icons/action-kick.svg" width="20" height="20" alt=""> `kick`: expulsar
- <img src="../../docs/art/icons/action-restrict.svg" width="20" height="20" alt=""> `restrict`: ban temporal
- <img src="../../docs/art/icons/action-ban.svg" width="20" height="20" alt=""> `ban`: ban (solo con allow_ban activo, si no expulsa)

## Verificar que funciona

1. Busca una línea `[Valkyr]` en la consola del servidor al iniciar.
2. Entra con una cuenta de prueba y muévete: `GET <base_url>/v1/health` debe responder y el match id de tu configuración debe aparecer en el log del servidor Valkyr con eventos aceptados.
3. Activa `enforce` solo cuando los veredictos vistos en el log sean los esperados.

## Problemas comunes

- **No aparece nada en Valkyr** Revisa `base_url` (alcanzable desde el servidor del juego, sin barra final) y que el servidor Valkyr esté en marcha. Busca peticiones fallidas en la consola del juego.
- **HTTP 401 o 403** La `api_key` no coincide con la clave de ingest del servidor Valkyr, o `signing_secret` difiere del servidor. Copia ambos de nuevo sin espacios.
- **Firma rechazada pasado un tiempo** El reloj del servidor se desvió más de cinco minutos del servidor Valkyr. Activa la sincronización horaria (NTP) en ambas máquinas.
- **Los veredictos salen en el log pero nadie es expulsado** `enforce` está apagado (por defecto) o el veredicto está por debajo de `min_action`. Activa `enforce` tras revisar el log.
- **Un veredicto de ban solo expulsó al jugador** Eso es `allow_ban=false`, el valor seguro por defecto. Usa `allow_ban=true` cuando confíes en el motor en tu servidor.
- **El plugin no carga** Revisa los requisitos de arriba (versiones del loader y del juego) y lee el primer error de la consola: nombra la dependencia que falta.
- **Demasiados eventos o CPU alta** Baja `frame_hz` (4 es suficiente) o sube `batch_size`. La cola está acotada y descarta los eventos más antiguos en vez de ralentizar el juego.

## Límites

- Solo en el servidor: no se instala ni se lee nada en las máquinas de los jugadores.
- Reemplaza la integración fivem básica del repositorio principal. No ejecutes las dos en el mismo servidor.
- Los eventos de otros resources se monitorean, no se bloquean: sus handlers siguen corriendo si no comprueban la cancelación.
- txAdmin no tiene API pública de ban para resources: sus bans y avisos se reflejan en Discord, y los bans de aquí usan la lista propia del paquete.
- vRP y vRPex no tienen un evento estable para cambios de dinero: los saldos se consultan y se comparan con los eventos enganchados.
- El servidor no informa el contacto con el suelo, así que la detección de noclip por flotación está apagada.
- Los veredictos solo se registran hasta activar enforce (por defecto apagado).

## Estado

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Sintaxis o compilación verificada en local
