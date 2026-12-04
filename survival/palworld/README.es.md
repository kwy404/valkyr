<p align="center"><img src="../../docs/art/headers/palworld.svg" alt="Palworld" width="100%"></p>

# Valkyr: Palworld

[English](README.md) | [Português](README.pt.md) | **Español** | [日本語](README.ja.md)

Usa la API REST oficial del servidor dedicado: posiciones, ping y niveles una vez por segundo, con kick y ban por la misma API. No se toca ningún archivo del juego.

<img src="../../docs/art/icons/platform-python.svg" width="20" height="20" alt=""> Método: poller using the official REST API (no mod)  
<img src="../../docs/art/icons/cat-survival.svg" width="20" height="20" alt=""> Categoría: Juegos de supervivencia  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Estado: **Las pruebas pasan en local**

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> Cómo funciona

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `survival/palworld`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `any machine that can reach the REST port (keep it private)`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `palworld.example.json copied to palworld.json`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## Requisitos

- Un servidor Valkyr en ejecución (cualquier host al que llegue el servidor del juego).
- Palworld dedicated server with RESTAPIEnabled=True and an AdminPassword
- Python 3.8 o posterior

## Instalación

1. Obtén la carpeta `survival/palworld` de este repositorio (o compílala: `python -m unittest discover -s tests`).
2. Instala `survival/palworld` en `any machine that can reach the REST port (keep it private)` en el servidor.
3. Inicia primero el servidor Valkyr (`valkyr-server`), anota su URL y la clave de ingest, y luego inicia o reinicia el servidor del juego una vez para que se cree `palworld.example.json copied to palworld.json`.
4. Edita `palworld.example.json copied to palworld.json`: define `base_url` y `api_key`, y `signing_secret` si usas firma. Deja `enforce` apagado los primeros días.
5. Reinicia el servidor del juego (o recarga el plugin) para aplicar los ajustes.

## Configuración

`palworld.example.json copied to palworld.json`

| Opción | Por defecto | Significado |
|---|---|---|
| `palworld.host / port` | `127.0.0.1 / 8212` | La API REST del servidor dedicado (RESTAPIPort en PalWorldSettings.ini). Manténla fuera de internet público. |
| `palworld.admin_password` | `(required)` | El AdminPassword del servidor (HTTP basic auth, usuario admin). |
| `poll_seconds` | `1` | Segundos entre consultas de la lista de jugadores. |
| `valkyr.*` | `see example` | base_url, api_key, signing_secret, match_id, frame_hz, min_action, enforce, allow_ban. |

## Eventos enviados a Valkyr

- <img src="../../docs/art/icons/event-join.svg" width="20" height="20" alt=""> Entrada y salida con id de cuenta estable
- <img src="../../docs/art/icons/event-move.svg" width="20" height="20" alt=""> Ticks de movimiento con tasa limitada
- <img src="../../docs/art/icons/event-economy.svg" width="20" height="20" alt=""> Economía e inventario
- <img src="../../docs/art/icons/event-ping.svg" width="20" height="20" alt=""> Ping y pérdida de paquetes

## Acciones de veredicto

- <img src="../../docs/art/icons/action-log.svg" width="20" height="20" alt=""> `log`: registrar
- <img src="../../docs/art/icons/action-review.svg" width="20" height="20" alt=""> `review`: marcar para revisión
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
- El servidor no expone puntería ni disparos aquí: solo movimiento, entradas y economía.
- La plataforma no informa disparos al servidor aquí, así que los detectores de aimbot no tienen datos.
- Los veredictos solo se registran hasta activar enforce (por defecto apagado).
- Revisa los términos de servicio actuales del juego sobre mods en servidores antes de desplegar.

## Estado

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Las pruebas pasan en local
