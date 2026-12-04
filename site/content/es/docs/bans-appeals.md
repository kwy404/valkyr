---
title: Bans y apelaciones
description: Advertencias, expulsiones, bans temporales y permanentes con alcance, shadow bans, oleadas y apelaciones en valkyr-server, con su API y webhooks.
---

valkyr recomienda, tú decides. El registro de confianza produce acciones; la capa de moderación de valkyr-server las convierte, o convierte las decisiones de tus moderadores, en registros que los jugadores pueden ver y apelar.

## El flujo

1. **Veredicto.** El motor llega a una acción según tu política. Va al flujo de acciones (`GET /v1/actions`) y a los webhooks `verdict` y `action`.
2. **Revisión.** Los casos dudosos (`review`) van a los moderadores o al [jurado comunitario](doc:community-review).
3. **Sanción.** Se crea un registro de advertencia, expulsión o ban, por la política (`[bans] auto`) o por un moderador.
4. **Apelación.** El jugador presenta una declaración; decide un moderador o un jurado.

Cada paso escribe en el registro de auditoría y dispara un webhook.

## Registros

| Registro | Endpoint | Webhook |
|---|---|---|
| Advertencia | `POST /v1/warnings` | `warning` |
| Expulsión | `POST /v1/kicks` | `kick` |
| Ban | `POST /v1/bans`, `GET /v1/bans`, `GET` y `DELETE /v1/bans/{ban_id}` | `ban.created`, `ban.activated`, `ban.updated`, `ban.revoked`, `ban.expired` |
| Apelación | `POST /v1/bans/{ban_id}/appeals`, `GET /v1/appeals`, `POST /v1/appeals/{appeal_id}/decision` | `appeal.filed`, `appeal.decided` |
| Oleada de bans | `GET /v1/waves`, `POST /v1/waves/run` | `wave.executed` |
| Situación | `GET /v1/players/{player}/standing` | |

Los endpoints de moderación necesitan una clave con el rol `moderator`. Cada ban lleva la evidencia que lo originó: ids de regla, resúmenes y la explicación de confianza de ese momento.

## Alcances

Un ban solo se aplica en su alcance:

- `global` se aplica en todas partes;
- `game:<id>`, `server:<id>` y `league:<id>` se aplican cuando el servidor de juego pide ese alcance.

Un servidor de juego consulta la situación de un jugador con los alcances a los que pertenece, por ejemplo `?scope=game:arena,server:eu-1,league:spring`. Así, un solo valkyr-server puede moderar toda una red, con bans de servidor, de juego y de liga lado a lado.

## Bans automáticos

`[bans] auto` define el ban más fuerte que la política puede crear sin intervención humana:

| Valor | Efecto |
|---|---|
| `off` | Las decisiones de la política nunca crean bans. Igual llegan a los webhooks y a la cola de acciones. |
| `shadow` | Como máximo un shadow ban: el jugador sigue jugando, emparejado con otros sospechosos. |
| `temporary` | Como máximo un ban temporal (el valor por defecto). La duración es `auto_duration_secs`, o `restrict_minutes` de la política. |
| `permanent` | Se permiten bans permanentes sin intervención humana. No se recomienda. |

## Oleadas de bans

Banear en el momento en que se detecta una trampa le dice a su autor qué cambio fue descubierto. Las oleadas retrasan el efecto:

| `wave_mode` | Efecto |
|---|---|
| `off` | Cada ban se aplica de inmediato. |
| `interval` | Los bans en cola se aplican juntos cada `wave_interval_secs`, más una variación aleatoria de hasta `wave_jitter_secs`. |
| `delay` | Cada ban en cola se aplica `wave_delay_secs` (más la variación) después de crearse. |

Los bans en cola solo son visibles para los moderadores hasta que se activan.

## Apelaciones

Un jugador baneado puede presentar una apelación con una declaración de hasta `max_statement_chars` caracteres. Con `appeal_jury = true`, cada apelación también abre un caso en el jurado. La decisión (confirmado o revocado) dispara `appeal.decided`; un ban revocado se anula y la evidencia del jugador se conserva en el registro de auditoría.

@gen config crates/valkyr-server/src/config.rs BansSection prefix=bans
