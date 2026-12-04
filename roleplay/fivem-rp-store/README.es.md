<p align="center"><img src="../../docs/art/headers/fivem-rp-store.svg" alt="GTA V roleplay database (FiveM, ESX, QBCore, vRP)" width="100%"></p>

# Valkyr: GTA V roleplay database (FiveM, ESX, QBCore, vRP)

[English](README.md) | [Português](README.pt.md) | **Español** | [日本語](README.ja.md)

Un complemento opcional de fivem-rp: guarda la caché de baneos y la caché de confianza en la base de datos que tu servidor ya usa (MySQL o MariaDB mediante la convar de oxmysql), con migraciones SQL legibles. Sin él, o sin base de datos, fivem-rp funciona igual que antes.

<img src="../../docs/art/icons/platform-js.svg" width="20" height="20" alt=""> Método: Optional JS resource using the Kastor ORM  
<img src="../../docs/art/icons/cat-roleplay.svg" width="20" height="20" alt=""> Categoría: Roleplay  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Estado: **Sintaxis o compilación verificada en local**

## Hecho con Kastor
El almacenamiento usa [Kastor](https://github.com/kwy404/kastor) (`kastor-orm` 0.2.0 en npm), el ORM TypeScript del mismo autor, con un esquema TypeScript simple y migraciones SQL legibles. Es opcional.

Frameworks: `ESX`, `QBCore`, `vRP`, `MySQL`, `MariaDB`, `Kastor`

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> Cómo funciona

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `roleplay/fivem-rp-store`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `resources/[valkyr]/valkyr-store (add `ensure valkyr-store` before `ensure valkyr-rp`, then run `npm install` inside the folder)`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `convar valkyr_store_url in server.cfg (defaults to mysql_connection_string)`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## Requisitos

- Un servidor Valkyr en ejecución (cualquier host al que llegue el servidor del juego).
- FiveM server build 6000 o posterior
- valkyr-rp (fivem-rp) installed
- Node 22 runtime (FiveM node_version 22)
- A MySQL or MariaDB database is optional

## Instalación

1. Obtén la carpeta `roleplay/fivem-rp-store` de este repositorio.
2. Instala `roleplay/fivem-rp-store` en `resources/[valkyr]/valkyr-store (add 'ensure valkyr-store' before 'ensure valkyr-rp', then run 'npm install' inside the folder)` en el servidor.
3. Inicia primero el servidor Valkyr (`valkyr-server`), anota su URL y la clave de ingest, y luego inicia o reinicia el servidor del juego una vez para que se cree `convar valkyr_store_url in server.cfg (defaults to mysql_connection_string)`.
4. Edita `convar valkyr_store_url in server.cfg (defaults to mysql_connection_string)`: define `base_url` y `api_key`, y `signing_secret` si usas firma. Deja `enforce` apagado los primeros días.
5. Reinicia el servidor del juego (o recarga el plugin) para aplicar los ajustes.

## Configuración

`convar valkyr_store_url in server.cfg (defaults to mysql_connection_string)`

| Opción | Por defecto | Significado |
|---|---|---|
| `valkyr_store_url` | `(mysql_connection_string)` | Cadena de conexión del store. Vacía, usa la convar mysql_connection_string de oxmysql, en sus dos formatos. |
| `exports` | `AddBan, PeekBan, ActiveBan, RemoveBan, SaveTrust, GetTrust, QueuePush, QueueTake, QueueDone` | Exports de servidor de valkyr-store. fivem-rp los llama cuando el recurso está iniciado y los ignora en caso contrario. |

## Eventos enviados a Valkyr

- <img src="../../docs/art/icons/event-join.svg" width="20" height="20" alt=""> Entrada y salida con id de cuenta estable
- <img src="../../docs/art/icons/event-kill.svg" width="20" height="20" alt=""> Muertes y bajas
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

- La ruta SQLite está probada con una base de datos real. Los adaptadores MySQL, MariaDB y Postgres y sus migraciones se generan y revisan, pero no se ejecutaron en un servidor real.
- La cola offline está disponible para código Node mediante el SDK. El cliente Lua de fivem-rp no la usa, solo se conectan las cachés de baneos y confianza.

## Estado

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Sintaxis o compilación verificada en local
