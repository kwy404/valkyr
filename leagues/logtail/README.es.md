<p align="center"><img src="../../docs/art/headers/quake3.svg" alt="Quake III Arena and ioquake3 mods" width="100%"></p>

# Valkyr: Quake III Arena and ioquake3 mods

[English](README.md) | [Português](README.pt.md) | **Español** | [日本語](README.ja.md)

Lee games.log, convierte conexiones, bajas y chat en eventos y aplica veredictos por RCON. No se instala nada en el juego.

<img src="../../docs/art/icons/platform-python.svg" width="20" height="20" alt=""> Método: log tailer with RCON verdicts (preset quake3)  
<img src="../../docs/art/icons/cat-source.svg" width="20" height="20" alt=""> Categoría: Source, GoldSrc y shooters clásicos  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Estado: **Las pruebas pasan en local**

Also: ARK: Survival Evolved and Ascended.

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> Cómo funciona

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `leagues/logtail`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `any machine that can read the log file`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `logtail.example.json copied to logtail.json`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## Requisitos

- Un servidor Valkyr en ejecución (cualquier host al que llegue el servidor del juego).
- Python 3.8 o posterior
- g_log set to a file and an rconpassword on the game server

## Instalación

1. Obtén la carpeta `leagues/logtail` de este repositorio (o compílala: `python -m unittest discover -s tests`).
2. Instala `leagues/logtail` en `any machine that can read the log file` en el servidor.
3. Inicia primero el servidor Valkyr (`valkyr-server`), anota su URL y la clave de ingest, y luego inicia o reinicia el servidor del juego una vez para que se cree `logtail.example.json copied to logtail.json`.
4. Edita `logtail.example.json copied to logtail.json`: define `base_url` y `api_key`, y `signing_secret` si usas firma. Deja `enforce` apagado los primeros días.
5. Reinicia el servidor del juego (o recarga el plugin) para aplicar los ajustes.

## Configuración

`logtail.example.json copied to logtail.json`

| Opción | Por defecto | Significado |
|---|---|---|
| `preset` | `quake3` | Reglas y estilo de RCON incluidos: quake3 o ark. También puedes dar tu propia lista `rules` de {regex, type}. |
| `log_file` | `(required)` | El log del servidor a seguir (games.log en ioquake3). |
| `rcon.host / port / password / kind` | `127.0.0.1 / 27960 / - / from preset` | Dónde se aplican los veredictos: RCON quake (UDP) o source (TCP). Plantillas de comando: `kick`, `ban`. |
| `valkyr.*` | `see example` | base_url, api_key, signing_secret, match_id, min_action, enforce, allow_ban. |

## Eventos enviados a Valkyr

- <img src="../../docs/art/icons/event-join.svg" width="20" height="20" alt=""> Entrada y salida con id de cuenta estable
- <img src="../../docs/art/icons/event-kill.svg" width="20" height="20" alt=""> Muertes y bajas
- <img src="../../docs/art/icons/event-chat.svg" width="20" height="20" alt=""> Volumen de chat para señales de spam (el texto nunca sale del servidor)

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
- Basado en el log del servidor y RCON: sin posiciones ni puntería, solo lo que imprime el log.
- Los veredictos solo se registran hasta activar enforce (por defecto apagado).

## Estado

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Las pruebas pasan en local
