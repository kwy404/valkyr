---
title: Modelo de ameaças
description: O que o valkyr pega, o que não pega e por quê. Uma lista honesta de ataques contra um anti-cheat que começa pelo servidor.
---

A linha principal do valkyr é o servidor: ele só consegue julgar o que o servidor vê. Esta página mostra o que isso significa na prática.

## O que ele pega bem

| Ataque | Por que aparece |
|---|---|
| Speed hacks, teleportes, fly, noclip | As posições quebram a física que o servidor conhece. |
| Aimbots descarados e spin bots | Movimento de visão que nenhuma mão produz; snaps em um tick. |
| Triggerbots | Tiros no tick em que um alvo aparece, de novo e de novo. |
| Rapid fire, sem cooldown | A tabela de armas diz o que é possível. |
| Silent aim, acertos através de paredes | O acerto informado não bate com a visão nem com a linha de visão. |
| Exploits de economia e itens | Dinheiro e itens obedecem a invariantes que o servidor mantém. |
| Ataques de replay e de timing | Números de sequência e relógios não fecham. |

A tabela de avaliação na página inicial mostra as taxas de detecção e os falsos positivos de cada um deles na simulação.

## O que ele pega em parte

| Ataque | Limite |
|---|---|
| Aimbots humanizados | Pegos ao longo de muitos confrontos, raramente em um só. Na simulação atual, cerca de um em cinco chega a revisão ou a algo mais forte dentro de uma partida. |
| Wallhacks | Só as estatísticas não pegam quase nenhum na simulação atual. O culling é a defesa principal: ele remove a maior parte dos dados de que um wallhack precisa. |
| Radar e ESP | As iscas pegam jogadores que reagem a entidades que só o cheat mostra, mas só parte das vezes. |
| Smurfs e evasão de banimento | Checagens de conta opt in; elas sugerem, não provam. |

## O que ele não pega

- **Cheats só de informação usados com disciplina.** Um radar em uma segunda tela com mira honesta quase não deixa rastro na telemetria.
- **Cheats de hardware** (placas DMA, dispositivos externos de mira) que produzem input com aparência humana. A camada de kernel opcional e a camada de cliente podem notar alguns; o servidor sozinho não consegue.
- **Qualquer coisa que o seu servidor não envia.** Se o jogo nunca reporta tiros, nenhuma regra de tiro pode disparar.

## Ataques contra o próprio valkyr

| Ataque | Defesa |
|---|---|
| Eventos forjados por um cliente | Só o servidor de jogo tem uma chave `ingest`. Os clientes nunca falam diretamente com o valkyr-server. |
| Heartbeats de cliente forjados ou reenviados | Chaves de sessão Ed25519, rotação de chaves, nonces do servidor e números de sequência. |
| Matar o scanner de cliente | Silêncio, um relógio congelado e varreduras paradas já são sinais por si só. |
| Webhooks forjados | Assinatura HMAC-SHA256 com timestamp e tolerância de cinco minutos. |
| Abuso da API | Papéis e rate limits por chave, limites de tamanho do corpo, chaves de idempotência. |
| Conluio no júri | Designação aleatória de jurados, acompanhamento da precisão e detecção de conluio. |

## Falsos positivos

O objetivo do design é que um jogador honesto nunca leve kick por causa de um único detector. Ações de punição exigem evidências de duas regras ou grupos independentes, a evidência decai, sinais do cliente ficam limitados a revisão e banimentos permanentes ficam desligados a menos que você os ative. A simulação publicada conta as partidas de jogadores honestos que chegaram a revisão ou a uma ação mais forte:

@gen eval-honest

E a taxa de detecção por cheat, nas mesmas partidas:

@gen eval-cheats

::: warn Simulação não é realidade
Os números vêm de um simulador com jogadores modelados. Jogadores reais, latência real e cheats reais vão ser diferentes. Rode o valkyr no modo só de registro nos seus servidores antes de confiar nele.
:::
