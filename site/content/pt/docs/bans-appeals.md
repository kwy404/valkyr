---
title: Banimentos e recursos
description: Avisos, kicks, banimentos temporários e permanentes com escopo, shadow bans, ondas de banimento e recursos no valkyr-server, com APIs e webhooks.
---

O valkyr recomenda, você decide. O registro de confiança produz ações; a camada de moderação do valkyr-server transforma essas ações, ou as decisões dos seus moderadores, em registros que os jogadores podem ver e contestar.

## O pipeline

1. **Veredito.** O engine chega a uma ação a partir da sua política. Ela vai para o feed de ações (`GET /v1/actions`) e para os webhooks `verdict` e `action`.
2. **Revisão.** Casos incertos (`review`) vão para os moderadores ou para o [júri da comunidade](doc:community-review).
3. **Punição.** Um aviso, um kick ou um registro de banimento é criado, pela política (`[bans] auto`) ou por um moderador.
4. **Recurso.** O jogador envia uma declaração; um moderador ou um júri decide.

Cada etapa grava no log de auditoria e dispara um webhook.

## Registros

| Registro | Endpoint | Webhook |
|---|---|---|
| Aviso | `POST /v1/warnings` | `warning` |
| Kick | `POST /v1/kicks` | `kick` |
| Banimento | `POST /v1/bans`, `GET /v1/bans`, `GET` e `DELETE /v1/bans/{ban_id}` | `ban.created`, `ban.activated`, `ban.updated`, `ban.revoked`, `ban.expired` |
| Recurso | `POST /v1/bans/{ban_id}/appeals`, `GET /v1/appeals`, `POST /v1/appeals/{appeal_id}/decision` | `appeal.filed`, `appeal.decided` |
| Onda de banimento | `GET /v1/waves`, `POST /v1/waves/run` | `wave.executed` |
| Situação | `GET /v1/players/{player}/standing` | |

Os endpoints de moderação precisam de uma chave com o papel `moderator`. Todo banimento carrega as evidências que levaram a ele: ids das regras, resumos e a explicação de confiança daquele momento.

## Escopos

Um banimento vale apenas no seu escopo:

- `global` vale em todo lugar;
- `game:<id>`, `server:<id>` e `league:<id>` valem quando o servidor de jogo pede aquele escopo.

Um servidor de jogo consulta a situação de um jogador com os escopos a que pertence, por exemplo `?scope=game:arena,server:eu-1,league:spring`. Assim, um único valkyr-server pode moderar uma rede inteira, com banimentos de servidor, de jogo e de liga lado a lado.

## Banimentos automáticos

`[bans] auto` define o banimento mais forte que a política pode criar sem uma pessoa envolvida:

| Valor | Efeito |
|---|---|
| `off` | Decisões da política nunca criam banimentos. Elas ainda chegam aos webhooks e à fila de ações. |
| `shadow` | No máximo um shadow ban: o jogador continua jogando, pareado com outros suspeitos. |
| `temporary` | No máximo um banimento temporário (o padrão). A duração é `auto_duration_secs`, ou `restrict_minutes` da política. |
| `permanent` | Banimentos permanentes permitidos sem uma pessoa envolvida. Não recomendado. |

## Ondas de banimento

Banir no momento em que um cheat é detectado diz ao autor qual mudança foi pega. As ondas atrasam o efeito:

| `wave_mode` | Efeito |
|---|---|
| `off` | Todo banimento vale imediatamente. |
| `interval` | Banimentos na fila passam a valer juntos a cada `wave_interval_secs`, mais uma variação aleatória de até `wave_jitter_secs`. |
| `delay` | Cada banimento na fila passa a valer `wave_delay_secs` (mais a variação) depois de ser criado. |

Banimentos na fila só ficam visíveis para os moderadores até serem ativados.

## Recursos

Um jogador banido pode abrir um recurso com uma declaração de até `max_statement_chars` caracteres. Com `appeal_jury = true`, todo recurso também abre um caso no júri. A decisão (mantido ou revertido) dispara `appeal.decided`; um banimento revertido é revogado, e as evidências do jogador continuam no log de auditoria.

@gen config crates/valkyr-server/src/config.rs BansSection prefix=bans
