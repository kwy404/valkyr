---
title: Webhooks
description: Eventos de webhook firmados para veredictos, acciones, revisiones, bans, apelaciones y señales de guard, y cómo verificarlos en Node, Python, Go y C#.
---

valkyr-server puede enviar cada decisión a tus propios servicios: un bot de moderación, un reenvío a un canal de chat o el backend de tu juego. Agrega una entrada `[[webhooks]]` por receptor:

```toml
[[webhooks]]
name = "moderation"
url = "http://127.0.0.1:9000/valkyr"
secret = "a long random string"
events = ["verdict", "action", "review.closed", "ban.created", "appeal.filed"]
min_action = "review"
format = "json"   # or "discord"
```

Solo las URL `http://` se entregan de forma nativa. Para un receptor https, ejecuta un pequeño reenviador local o un proxy inverso y apunta `url` hacia él.

## Tipos de evento

`verdict`, `action`, `review.closed`, `kick`, `warning`, `ban.created`, `ban.activated`, `ban.updated`, `ban.revoked`, `ban.expired`, `wave.executed`, `appeal.filed`, `appeal.decided` y `guard.signal`. Cada uno tiene un JSON Schema en `docs/schemas/` y una entrada en la [referencia de la API](doc:api).

Un evento `verdict` se ve así:

@gen webhook-example verdict

## Encabezados

| Encabezado | Valor |
|---|---|
| `Valkyr-Event` | El tipo de evento. |
| `Valkyr-Delivery` | Un id único; los reintentos lo reutilizan, así que puedes descartar duplicados. |
| `Valkyr-Signature` | `t=<unix ms>,v1=<hex HMAC-SHA256(secret, "<t>.<raw body>")>` |

## Verifica la firma

Calcula el HMAC sobre la marca de tiempo, un punto y los bytes crudos del cuerpo, compara en tiempo constante y rechaza las marcas de tiempo que se alejen más de cinco minutos de tu reloj. Verifica antes de interpretar el JSON.

@gen webhook-verify

Las versiones de Node y Python se ejecutaron contra firmas de valkyr-server; las de Go y C# siguen los mismos pasos pero no se compilaron aquí.

También puedes verificar una entrega capturada desde la línea de comandos:

```sh
valkyr verify-webhook --secret "$SECRET" --signature "t=...,v1=..." --body-file body.json
```

## Reintentos

Los errores de red y las respuestas `5xx` y `429` se reintentan con espera exponencial: `retry_base_ms`, luego el doble, hasta `max_attempts`. Las demás respuestas `4xx` son definitivas. Responde rápido con un 2xx y haz el trabajo lento después.
