---
title: Webhooks
description: Eventos de webhook assinados para vereditos, ações, revisões, banimentos, recursos e sinais do guard, e como verificá-los em Node, Python, Go e C#.
---

O valkyr-server pode enviar cada decisão para os seus próprios serviços: um bot de moderação, um relay para um canal de chat ou o backend do seu jogo. Adicione uma entrada `[[webhooks]]` por receptor:

```toml
[[webhooks]]
name = "moderation"
url = "http://127.0.0.1:9000/valkyr"
secret = "a long random string"
events = ["verdict", "action", "review.closed", "ban.created", "appeal.filed"]
min_action = "review"
format = "json"   # or "discord"
```

Só URLs `http://` são entregues nativamente. Para um receptor https, rode um pequeno relay local ou um proxy reverso e aponte a `url` para ele.

## Tipos de evento

`verdict`, `action`, `review.closed`, `kick`, `warning`, `ban.created`, `ban.activated`, `ban.updated`, `ban.revoked`, `ban.expired`, `wave.executed`, `appeal.filed`, `appeal.decided` e `guard.signal`. Cada um tem um JSON Schema em `docs/schemas/` e uma entrada na [referência da API](doc:api).

Um evento `verdict` tem esta cara:

@gen webhook-example verdict

## Headers

| Header | Valor |
|---|---|
| `Valkyr-Event` | O tipo do evento. |
| `Valkyr-Delivery` | Um id único; as novas tentativas reutilizam o mesmo id, então você pode descartar duplicatas. |
| `Valkyr-Signature` | `t=<unix ms>,v1=<hex HMAC-SHA256(secret, "<t>.<raw body>")>` |

## Verifique a assinatura

Calcule o HMAC sobre o timestamp, um ponto e os bytes brutos do corpo, compare em tempo constante e rejeite timestamps com mais de cinco minutos de diferença do seu relógio. Verifique antes de fazer o parse do JSON.

@gen webhook-verify

As versões em Node e Python foram executadas contra assinaturas do valkyr-server; as versões em Go e C# seguem os mesmos passos, mas não foram compiladas aqui.

Você também pode conferir uma entrega capturada pela linha de comando:

```sh
valkyr verify-webhook --secret "$SECRET" --signature "t=...,v1=..." --body-file body.json
```

## Novas tentativas

Erros de rede e respostas `5xx` e `429` são tentadas de novo com backoff exponencial: `retry_base_ms`, depois o dobro disso, até `max_attempts`. Outras respostas `4xx` são definitivas. Responda rápido com um 2xx e faça o trabalho lento depois.
