---
title: Detectores
description: Todas as regras do valkyr-core, agrupadas por família, com o peso de evidência e o resumo que cada uma escreve. Geradas a partir do código Rust.
---

Cada detector é um id de regra como `movement.speed`. As tabelas abaixo são geradas a partir do código no momento do build: a regra, o peso de evidência padrão (a razão de log verossimilhança de `trust.rs`) e o formato do resumo que ela escreve em uma flag, com os números mostrados como N.

::: note Os pesos são padrões
Pesos e limiares podem ser configurados por jogo no `valkyr.toml`. Veja [Configuração](doc:configuration).
:::

## Movimento e visão

Limites de física e de input: velocidade com tolerância para latência, teleportes, fly e noclip através de colisores, timing de pulo, scripts de bunny hop, pitch fora da faixa válida e spin bots.

@gen rules crates/valkyr-core/src/movement.rs

## Combate

Cadência de tiro e cooldowns da tabela de armas, acertos através de paredes, acertos fora do alcance e silent aim, quando o alvo informado está longe de onde o jogador estava olhando.

@gen rules crates/valkyr-core/src/combat.rs

## Mira

Snaps que nenhum pulso produz, triggerbots que atiram no tick em que um alvo aparece, tempos de reação desumanos e os modelos aprendidos. O `aim.model` logístico avalia estatísticas por confronto; o modelo de sequência `aim.seq` lê o movimento de visão bruto. Veja [Modelo de ML](doc:ml-model).

@gen rules crates/valkyr-core/src/aim.rs

@gen rules crates/valkyr-core/src/seq.rs

## Vantagem de informação

Wallhacks aparecem como um jogador que acompanha ou pré-mira inimigos que não consegue ver, com muito mais frequência do que o acaso explicaria. Iscas são entidades falsas que o servidor mostra para um único jogador; olhar para uma delas ou atirar nela é uma evidência forte.

@gen rules crates/valkyr-core/src/info.rs

## Rede e timing

Pacotes reenviados, speed hacks que aceleram o relógio do cliente, relógios que andam para trás, fake lag usado para teleportar e macros com timing regular de máquina.

@gen rules crates/valkyr-core/src/network.rs

## Economia

Invariantes de dinheiro e itens: saldos negativos, valores acima de um teto, ganhos mais rápidos do que o jogo permite, itens duplicados e saldos do cliente e do servidor que não batem.

@gen rules crates/valkyr-core/src/economy.rs

## Verdade do servidor

O cliente informa um valor (munição, vida, cooldown) e o servidor guarda o valor real. Uma divergência ou um valor impossível gera uma flag.

@gen rules crates/valkyr-core/src/state.rs

## Contas

Checagens opt in entre partidas: contas smurf cuja habilidade salta muito acima do histórico, e evasão de banimento pelas impressões digitais de gameplay de um jogador banido. Vínculos entre contas só são armazenados quando você os ativa.

@gen rules crates/valkyr-core/src/evasion.rs

## Sinais do cliente

Quando você usa o [valkyr-client](doc:client-sdk) ou a camada valkyr-guard, os sinais deles entram como regras `client.*`. Eles são indícios: um veredito construído só com sinais do cliente fica limitado a `review`.

## Culling, iscas e honeypots

Detecção não é a única defesa. O valkyr também ajuda o servidor a enviar menos:

- **Culling** decide quais inimigos um jogador poderia ver ou ouvir, para que o servidor nunca envie o resto. Um wallhack não consegue mostrar o que o cliente nunca recebeu.
- **Embaralhamento de posição** adiciona ruído a inimigos distantes que só são ouvidos.
- **Honeypots** colocam iscas onde só um trapaceiro olharia.
