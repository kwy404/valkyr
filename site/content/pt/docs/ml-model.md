---
title: Modelo de ML
description: Os dois modelos de mira aprendidos do valkyr-core, o que leem, como foram treinados e avaliados e como o registro de confiança os combina com as regras.
---

O valkyr tem dois modelos de mira aprendidos. Os dois rodam em Rust puro dentro do `valkyr-core`, os dois são determinísticos e os dois produzem flags com evidências, como qualquer outra regra.

## aim.model: regressão logística sobre estatísticas de confronto

Para cada confronto (um alvo fica visível, o jogador mira, talvez atire), o engine calcula features de resumo: velocidade angular de pico, a rapidez com que o erro até o alvo diminui, overshoot, tempo até o primeiro tiro e outras. Uma regressão logística transforma isso em uma probabilidade.

@gen model-numbers

As features e seus pesos:

@gen model-features

## aim.seq: um modelo de sequência sobre o movimento de visão bruto

Estatísticas de resumo perdem o formato do movimento. O `aim.seq` lê o movimento diretamente.

1. **Cada tick do servidor vira uma linha** de 15 entradas: taxas de yaw e pitch, velocidade e aceleração angulares, a distância até a grade do mouse, o ângulo com sinal até o inimigo visível mais próximo em cada eixo, o total e a taxa dele, o ângulo em unidades do tamanho do inimigo, a visibilidade, se a visão está sobre o alvo, o tempo desde que o inimigo apareceu, tiros e acertos informados.
2. **Uma janela em volta de cada confronto.** 64 ticks antes e 16 depois de cada tiro ou aquisição de alvo.
3. **Uma pequena rede convolucional temporal 1D** avalia a janela. A arquitetura, os pesos, a normalização e a calibração ficam em um único arquivo JSON versionado.
4. **Calibrado, agregado, nunca sozinho.** As pontuações das janelas são calibradas com Platt scaling ajustado em dados separados, limitadas e agregadas por jogador e partida. A regra precisa de um número mínimo de janelas antes de poder disparar.
5. **Explicado.** A evidência lista as principais janelas e as entradas que mais pesaram: quanto a pontuação cai quando uma entrada é trocada pela média do treino.

### Resultados em dados separados

O treinador `valkyr-train` monta o conjunto de dados a partir de partidas simuladas com seed, treina, escolhe o limiar de agregação em uma divisão de validação e avalia em seeds que nunca viu.

@gen seq-fp

## O ensemble

`aim.model`, `aim.seq`, `stats.outlier`, `aim.outlier` e `aim.reaction` medem todos os mesmos confrontos. Contá-los como cinco testemunhas independentes seria errado, então o registro de confiança os agrupa: o sinal mais forte mais metade de cada um dos outros, limitado a 4.5 log odds. O grupo conta como uma única fonte para fins de punição, então um kick ainda exige um segundo tipo de evidência, diferente, como movimento, informação ou economia.

## O que os modelos não conseguem ver

- Um cheat que só dá informação (um radar em uma segunda tela) com mira perfeitamente humana.
- Assistências tão fracas que ficam dentro da distribuição dos jogadores honestos. Elas também dão pouca vantagem.
- Qualquer coisa fora da telemetria que o seu servidor envia.

É por isso que as regras, o culling e as iscas importam tanto quanto os modelos. Veja o [modelo de ameaças](doc:threat-model).

## Retreinamento

O `tools/valkyr-train` usa seed e é reproduzível:

```sh
cargo run -p valkyr-train --release -- --seed 20261204
```

Casos revisados pelo júri podem voltar como rótulos, e um monitor de drift compara as distribuições de features ao vivo com a referência do treino.
