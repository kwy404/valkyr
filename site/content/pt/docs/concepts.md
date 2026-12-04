---
title: Conceitos
description: Eventos, flags, evidências, confiança e vereditos. Como o valkyr transforma telemetria bruta em uma decisão que você consegue explicar ao jogador.
---

## Eventos

O servidor de jogo descreve o que aconteceu na forma de eventos. Os principais:

| Evento | O que ele diz |
|---|---|
| `frame` | A posição, os ângulos de visão, o contato com o chão e o input de pulo de um jogador em um tick do servidor. |
| `shot` | Um tiro com seus ângulos de visão, o alvo que ele afirma acertar, o osso e a latência. |
| `ability`, `item`, `economy` | Uso de habilidades, coleta e gasto de itens, mudanças de dinheiro. |
| `sound`, `spawn`, `profile` | Sons que um jogador poderia ouvir, spawns e estatísticas de longo prazo do jogador. |
| `decoy` | Uma entidade falsa que o servidor mostrou só para um jogador, para pegar wallhacks. |
| `match_end` | Encerra uma partida e suas estatísticas. |

A geometria do mundo (paredes e outros colisores) é enviada uma vez por partida com `PUT /v1/matches/{match_id}/world`; ela alimenta as checagens de linha de visão e de culling.

## Flags e evidências

Um detector que vê algo errado levanta uma **flag**. Uma flag tem um id de regra como `movement.speed`, uma severidade entre 0 e 1, um resumo curto e uma lista de itens de **evidência**: o que foi medido, o valor observado, o limite e a unidade. Uma flag nunca age sozinha.

## Confiança

Todo jogador começa com uma pequena probabilidade a priori de trapacear (2 por cento por padrão). Cada flag soma uma razão de log verossimilhança, o peso de evidência da regra escalado pela severidade da flag. A evidência decai com uma meia vida (30 minutos por padrão), flags repetidas da mesma regra saturam, e regras correlacionadas são agrupadas para que cinco sinais de mira não contem como cinco testemunhas.

@gen llr

## Vereditos e ações

A probabilidade posterior escolhe uma ação da sua política. Os padrões:

| Ação | A partir de | O que significa |
|---|---|---|
| `log` | 0.1 | Guarda a evidência. |
| `review` | 0.6 | Envia o caso para os moderadores ou para o júri. |
| `shadow_queue` | 0.85 | Coloca o jogador para jogar com outros suspeitos. |
| `kick` | 0.97 | Remove o jogador da partida. |
| `restrict` | 0.995 | Banimento temporário, 1440 minutos por padrão. |
| `ban` | off | Banimento permanente, só quando você define um limiar. |

Ações de punição (kick e acima) também exigem evidências de pelo menos duas regras ou grupos independentes (`min_rules_for_enforcement`). Um veredito construído só com sinais do cliente fica limitado a `review`.

## Explicações

Todo relatório de confiança e todo veredito traz uma explicação: quanto de log odds cada regra e cada grupo contribuiu. É isso que você mostra ao jogador que pergunta por quê, e é o que um jurado lê antes de votar.

## Determinismo

O engine tira o tempo dos eventos que você envia e nunca lê um relógio nem um gerador de números aleatórios. Grave uma partida, reproduza em qualquer lugar e você obtém os mesmos vereditos. O simulador e as tabelas de avaliação da página inicial dependem disso.
