<p align="center"><img src="../../docs/art/headers/spaceengineers.svg" alt="Space Engineers (Torch)" width="100%"></p>

# Valkyr: Space Engineers (Torch)

[English](README.md) | [Português](README.pt.md) | **Español** | [日本語](README.ja.md)

Un plugin de servidor Torch que envía entradas y ticks de posición, con kick y ban mediante Torch.

<img src="../../docs/art/icons/platform-csharp.svg" width="20" height="20" alt=""> Método: Torch plugin (C#)  
<img src="../../docs/art/icons/cat-survival.svg" width="20" height="20" alt=""> Categoría: Juegos de supervivencia  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Estado: **Sin probar en un servidor real (trabajo de CI configurado)**

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> Cómo funciona

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `survival/spaceengineers-torch`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `Torch/Plugins/ (zip with manifest.xml)`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `Torch instance storage: valkyr.cfg`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## Requisitos

- Un servidor Valkyr en ejecución (cualquier host al que llegue el servidor del juego).
- Space Engineers dedicated server with Torch
- .NET SDK para compilar

## Instalación

1. Obtén la carpeta `survival/spaceengineers-torch` de este repositorio (o compílala: `dotnet build -c Release`).
2. Instala `survival/spaceengineers-torch/bin/ValkyrTorch.dll + manifest.xml` en `Torch/Plugins/ (zip with manifest.xml)` en el servidor.
3. Inicia primero el servidor Valkyr (`valkyr-server`), anota su URL y la clave de ingest, y luego inicia o reinicia el servidor del juego una vez para que se cree `Torch instance storage: valkyr.cfg`.
4. Edita `Torch instance storage: valkyr.cfg`: define `base_url` y `api_key`, y `signing_secret` si usas firma. Deja `enforce` apagado los primeros días.
5. Reinicia el servidor del juego (o recarga el plugin) para aplicar los ajustes.

## Configuración

`Torch instance storage: valkyr.cfg`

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

## Eventos enviados a Valkyr

- <img src="../../docs/art/icons/event-join.svg" width="20" height="20" alt=""> Entrada y salida con id de cuenta estable
- <img src="../../docs/art/icons/event-move.svg" width="20" height="20" alt=""> Ticks de movimiento con tasa limitada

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
- El servidor no expone puntería ni disparos aquí: solo movimiento, entradas y economía.
- La plataforma no informa disparos al servidor aquí, así que los detectores de aimbot no tienen datos.
- Los veredictos solo se registran hasta activar enforce (por defecto apagado).
- Escrito a partir de la API pública del loader sin build aquí: espera ajustar algunos nombres en la primera compilación.
- Compila contra las DLL del juego o del loader de tu instalación; no se redistribuyen aquí.

## Estado

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Sin probar en un servidor real (trabajo de CI configurado)
