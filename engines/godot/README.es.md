<p align="center"><img src="../../docs/art/headers/godot.svg" alt="Godot 4" width="100%"></p>

# Valkyr: Godot 4

[English](README.md) | [Português](README.pt.md) | **Español** | [日本語](README.ja.md)

Un autoload que agrupa, firma y envía eventos desde un servidor Godot 4 headless y emite una señal por cada veredicto.

<img src="../../docs/art/icons/platform-gd.svg" width="20" height="20" alt=""> Método: Editor addon, GDScript autoload  
<img src="../../docs/art/icons/cat-engine.svg" width="20" height="20" alt=""> Categoría: Motores de juego  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Estado: **Sin probar en un servidor real (trabajo de CI configurado)**

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> Cómo funciona

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `engines/godot`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `res://addons/valkyr (enable it in Project Settings, Plugins)`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `user://valkyr.cfg (ConfigFile, section [valkyr])`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## Requisitos

- Un servidor Valkyr en ejecución (cualquier host al que llegue el servidor del juego).
- Godot 4.2 o posterior
- A headless dedicated server export

## Instalación

1. Obtén la carpeta `engines/godot` de este repositorio.
2. Instala `engines/godot/addons/valkyr` en `res://addons/valkyr (enable it in Project Settings, Plugins)` en el servidor.
3. Inicia primero el servidor Valkyr (`valkyr-server`), anota su URL y la clave de ingest, y luego inicia o reinicia el servidor del juego una vez para que se cree `user://valkyr.cfg (ConfigFile, section [valkyr])`.
4. Edita `user://valkyr.cfg (ConfigFile, section [valkyr])`: define `base_url` y `api_key`, y `signing_secret` si usas firma. Deja `enforce` apagado los primeros días.
5. Reinicia el servidor del juego (o recarga el plugin) para aplicar los ajustes.

## Configuración

`user://valkyr.cfg (ConfigFile, section [valkyr])`

| Opción | Por defecto | Significado |
|---|---|---|
| `base_url` | `http://127.0.0.1:7420` | Dirección del servidor Valkyr. |
| `api_key` | `change-me` | Clave de ingest (Bearer) del servidor Valkyr. |
| `signing_secret` | `(empty)` | Si se define, cada petición lleva el header Valkyr-Signature HMAC-SHA256. |
| `match_id` | `default` | Nombre de la partida Valkyr en la que reporta este servidor. Usa uno por servidor o ronda. |
| `frame_hz` | `4` | Ticks de movimiento por jugador por segundo. |
| `min_action` | `review` | Menor acción de veredicto que se ejecuta: log, review, shadow_queue, kick, restrict, ban. |
| `enforce` | `false` | false: solo registrar y avisar a admins. true: aplicar expulsiones y bans. |

## Eventos enviados a Valkyr

- <img src="../../docs/art/icons/event-join.svg" width="20" height="20" alt=""> Entrada y salida con id de cuenta estable
- <img src="../../docs/art/icons/event-move.svg" width="20" height="20" alt=""> Ticks de movimiento con tasa limitada
- <img src="../../docs/art/icons/event-shot.svg" width="20" height="20" alt=""> Disparos, impactos y daño
- <img src="../../docs/art/icons/event-kill.svg" width="20" height="20" alt=""> Muertes y bajas
- <img src="../../docs/art/icons/event-economy.svg" width="20" height="20" alt=""> Economía e inventario
- <img src="../../docs/art/icons/event-chat.svg" width="20" height="20" alt=""> Volumen de chat para señales de spam (el texto nunca sale del servidor)
- <img src="../../docs/art/icons/event-ping.svg" width="20" height="20" alt=""> Ping y pérdida de paquetes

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
- Los veredictos solo se registran hasta activar enforce (por defecto apagado).

## Estado

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Sin probar en un servidor real (trabajo de CI configurado)
