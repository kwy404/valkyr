---
title: Revisão da comunidade
description: Como funciona o júri de revisão do valkyr: distribuição de casos, votos ocultos, precisão dos jurados, supermaioria e detecção de conluio.
---

Alguns casos não são claros o bastante para uma máquina. O valkyr-server pode colocá-los diante de um júri de jogadores de confiança, como muitas comunidades já fazem à mão, só que com toda a contabilidade feita para você.

## Como um caso anda

1. Um caso é aberto com um pacote de evidências: as flags, a explicação de confiança e quaisquer ids de replay que o seu jogo anexar. Os casos são abertos pelo seu jogo ou pelos seus moderadores com `POST /v1/review/cases`, e para todo recurso quando `appeal_jury` está ativo.
2. O quadro designa um júri de `jurors_per_case` jurados, de forma pseudoaleatória mas determinística, pulando jurados que já têm `max_open_cases_per_juror` casos abertos.
3. Os jurados votam `cheating`, `clean` ou `unsure`. Os votos ficam ocultos até o caso ser encerrado, para que ninguém siga a maioria.
4. Quando `min_votes` votos chegam, o caso pode ser encerrado. Um veredito precisa de uma `supermajority` ponderada.

## Pesos e precisão

Cada voto é ponderado pela confiança que o seu jogo dá ao jurado e pela precisão medida do jurado. A precisão é aprendida com casos de resposta conhecida e com vereditos decisivos. Jurados novos têm `accuracy_grace` casos antes de a precisão contar; jurados abaixo de `min_juror_accuracy` deixam de ser designados.

## Conluio

O quadro reporta pares de jurados que votam juntos repetidamente contra a maioria (pelo menos `collusion_min_shared` casos em comum), um sinal comum de brigading. Veja `GET /v1/review/collusion`.

## Para jurados

Os jurados usam uma chave com o papel `review`, vinculada ao id de jurado deles. Tanto a página embutida em `/review` quanto a CLI funcionam:

```sh
valkyr review list --juror 1
valkyr review show 42 --juror 1
valkyr review vote 42 cheating --juror 1
```

## Configurações

@gen config crates/valkyr-server/src/config.rs ReviewSection prefix=review
