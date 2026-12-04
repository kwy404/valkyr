<p align="center"><img src="../../docs/art/headers/league-webhook.svg" alt="Private leagues and tournaments" width="100%"></p>

# Valkyr: Private leagues and tournaments

[English](README.md) | [Português](README.pt.md) | **Español** | [日本語](README.ja.md)

Tu servidor de partidas envía pequeños eventos JSON aquí. El adaptador mantiene una partida Valkyr por partida de la liga, comprueba listas en modo torneo, reenvía veredictos a tu webhook admin y envía alertas a Discord.

<img src="../../docs/art/icons/platform-js.svg" width="20" height="20" alt=""> Método: webhook adapter (Node, zero dependencies)  
<img src="../../docs/art/icons/cat-league.svg" width="20" height="20" alt=""> Categoría: Ligas y torneos  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Estado: **Las pruebas pasan en local**

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> Cómo funciona

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `leagues/match-webhook`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `any machine your match servers can reach`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `league.example.json copied to league.json`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## Requisitos

- Un servidor Valkyr en ejecución (cualquier host al que llegue el servidor del juego).
- Node.js 18 o posterior

## Instalación

1. Obtén la carpeta `leagues/match-webhook` de este repositorio (o compílala: `npm test`).
2. Instala `leagues/match-webhook` en `any machine your match servers can reach` en el servidor.
3. Inicia primero el servidor Valkyr (`valkyr-server`), anota su URL y la clave de ingest, y luego inicia o reinicia el servidor del juego una vez para que se cree `league.example.json copied to league.json`.
4. Edita `league.example.json copied to league.json`: define `base_url` y `api_key`, y `signing_secret` si usas firma. Deja `enforce` apagado los primeros días.
5. Reinicia el servidor del juego (o recarga el plugin) para aplicar los ajustes.

## Configuración

`league.example.json copied to league.json`

| Opción | Por defecto | Significado |
|---|---|---|
| `listen.host / listen.port` | `127.0.0.1 / 7430` | Dónde escucha el adaptador. Pon un proxy TLS delante si los servidores de partida son remotos. |
| `valkyr.*` | `see table above` | Opciones de conexión (base_url, api_key, signing_secret, min_action, enforce, frame_hz). |
| `hook_secret` | `(empty)` | Si se define, todo POST a /hook/<matchId> debe llevar X-League-Signature: t=<ms>,v1=<hmac>, construido como Valkyr-Signature. |
| `actions_webhook` | `(empty)` | Endpoint admin de tu servidor de partidas. Recibe {match, player, action, reason, enforce} para kick, restrict y ban. |
| `discord_webhook / locale` | `(empty) / pt` | Alertas en Discord para veredictos, violaciones de lista y fin de partida. Idiomas: pt, en, es, ja. |
| `tournament.enabled / rosters / lock_roster / forfeit_on_ban` | `false` | Modo torneo: listas de jugadores por partida (alerta cuando entra otro) y seguimiento opcional de derrota por incomparecencia tras un veredicto de ban. |

## Eventos enviados a Valkyr

- <img src="../../docs/art/icons/event-join.svg" width="20" height="20" alt=""> Entrada y salida con id de cuenta estable
- <img src="../../docs/art/icons/event-move.svg" width="20" height="20" alt=""> Ticks de movimiento con tasa limitada
- <img src="../../docs/art/icons/event-shot.svg" width="20" height="20" alt=""> Disparos, impactos y daño
- <img src="../../docs/art/icons/event-kill.svg" width="20" height="20" alt=""> Muertes y bajas
- <img src="../../docs/art/icons/event-economy.svg" width="20" height="20" alt=""> Economía e inventario
- <img src="../../docs/art/icons/event-chat.svg" width="20" height="20" alt=""> Volumen de chat para señales de spam (el texto nunca sale del servidor)
- <img src="../../docs/art/icons/event-ping.svg" width="20" height="20" alt=""> Ping y pérdida de paquetes
- <img src="../../docs/art/icons/event-roster.svg" width="20" height="20" alt=""> Lista de jugadores del torneo y ciclo de la partida
- <img src="../../docs/art/icons/event-discord.svg" width="20" height="20" alt=""> Alertas por webhook de Discord (portugués por defecto)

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

- Los veredictos solo se registran hasta activar enforce (por defecto apagado).

## Estado

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Las pruebas pasan en local
