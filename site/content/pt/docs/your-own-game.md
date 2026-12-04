---
title: Seu próprio jogo
description: Conecte ao valkyr um jogo que você mesmo desenvolve: quais eventos enviar, como escolher entre in process e HTTP e como agir sobre os vereditos.
---

Se é você quem escreve o servidor do jogo, é você quem escolhe como o valkyr enxerga a partida. Há duas formas de rodá-lo, e as duas usam o mesmo engine.

## No mesmo processo ou como serviço

| | No mesmo processo | Como serviço |
|---|---|---|
| Como | Linke o `valkyr-core` (Rust) ou o `valkyr-ffi` (C ABI) no seu servidor | Rode o `valkyr-server` e envie eventos via HTTP |
| Latência | Microssegundos, sem rede | Uma requisição HTTP local por lote |
| Extras | Você mesmo constrói armazenamento, revisão e webhooks | API keys, júri de revisão, banimentos, recursos, webhooks, armazenamento, painel |
| Ideal para | Engines com servidor nativo e orçamento de tick apertado | Todo o resto, e qualquer coisa com mais de um servidor |

A maioria dos jogos deveria começar pelo serviço: um detector que trava não derruba o seu servidor de jogo, e os recursos de moderação vêm de graça.

## O mínimo a enviar

1. **Frames** de cada jogador, algumas vezes por segundo (de 4 a 32 Hz está bom): posição, yaw, pitch, contato com o chão e input de pulo, com o tempo do servidor.
2. **Tiros** com os ângulos de visão no momento do disparo, o alvo e o osso informados, e a latência.
3. **Geometria do mundo** uma vez por partida, para que a linha de visão possa ser checada.
4. **Fim da partida**, para fechar as estatísticas por partida.

Adicione economia, itens, habilidades e sons quando o seu jogo tiver; cada um libera mais detectores. Veja [Conceitos](doc:concepts) para a lista de eventos e a [API HTTP](doc:api) para todos os campos.

## Escolha a sua engine

- **Unity**: o [SDK de C#](doc:sdk-csharp) em um build de servidor dedicado.
- **Unreal Engine**: o [wrapper de C++](doc:sdk-cpp) no módulo do seu servidor.
- **Godot**: a [bridge do Godot](doc:sdk-godot) em um servidor headless.
- **Servidores em Rust** (Bevy e outros): o [valkyr-core direto](doc:sdk-rust).
- **Qualquer outra coisa**: a [API C](doc:sdk-c), ou HTTP simples a partir de qualquer linguagem.

## Aja sobre os vereditos

Consulte `GET /v1/actions?since=<cursor>` a partir do servidor de jogo, ou receba [webhooks](doc:webhooks). Cada ação informa o jogador, a ação (`review`, `shadow_queue`, `kick`, `restrict`, `ban`) e as evidências por trás dela. O seu servidor decide o que um kick ou uma restrição significa no seu jogo.

::: warn Comece no modo só de registro
Deixe o valkyr rodar em silêncio por alguns dias. Veja os vereditos que ele teria produzido, ajuste os limiares se o seu jogo for mais rápido ou mais lento do que os padrões supõem, e só então aja sobre eles.
:::

## Opcional: o SDK de cliente

Se você distribui o seu próprio cliente, o [valkyr-client](doc:client-sdk) adiciona heartbeats de sessão assinados, atestado do build e alguns indícios de integridade, tudo em modo usuário. Ele não é obrigatório, e o servidor nunca confia nele mais do que nas evidências do lado do servidor.
