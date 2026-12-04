---
title: Início rápido
description: Instale o valkyr, suba o servidor com uma config gerada, envie seus primeiros eventos e leia um veredito, em uns cinco minutos.
---

## 1. Instale

Escolha uma opção. Todas entregam os mesmos dois programas, `valkyr` e `valkyr-server`, mais a biblioteca C.

- **App de instalação.** Baixe o `valkyr-setup` para o seu sistema no [release mais recente](https://github.com/kwy404/valkyr/releases/latest). Ele instala só para o seu usuário, sem privilégios de administrador, e confere cada arquivo contra o manifesto assinado.
- **Pacote nativo.** MSI no Windows, pkg ou dmg no macOS, AppImage, deb ou rpm no Linux. Veja [Downloads](home:#download).
- **Arquivo compactado.** Um zip ou tar.gz por alvo, para servidores e CI.
- **Container.** `docker pull ghcr.io/kwy404/valkyr-server:latest`.
- **A partir do código.** `cargo build --release -p valkyr-server` em um checkout do repositório.

Confira o download com o `SHA256SUMS` do mesmo release:

```sh
sha256sum -c SHA256SUMS --ignore-missing
```

## 2. Gere uma config e suba o servidor

@include site/snippets/quickstart.sh title=terminal lang=bash

`valkyr init` gera um `valkyr.toml` comentado com API keys aleatórias novas: uma para o servidor de jogo (`ingest`), uma para acesso de leitura, uma para um jurado, uma para moderação e uma chave de admin. Mantenha o arquivo em sigilo.

O endpoint de health não precisa de chave:

```json
{"status":"ok"}
```

## 3. Envie eventos do seu servidor de jogo

O servidor de jogo envia lotes de eventos de uma partida. Use a chave `ingest` do `valkyr.toml`:

```sh
curl -s http://127.0.0.1:7420/v1/matches/m1/events \
  -H "Authorization: Bearer $VALKYR_INGEST_KEY" \
  -H "Content-Type: application/json" \
  -d '{"events":[{"type":"frame","player":7,"seq":1,"client_time_ms":0,"server_time_ms":30,"position":{"x":0,"y":0,"z":0},"yaw":0,"pitch":0,"on_ground":true,"jump":false}]}'
```

A resposta lista os vereditos que o lote produziu. Cada veredito traz a regra, um resumo de uma linha, as evidências com os valores observados e os limites, a confiança do jogador e a ação recomendada.

::: tip Use uma bridge
Para um jogo existente, você não escreve isso. Instale a bridge da sua plataforma pela seção Jogos; ela envia os eventos e aplica as ações por você.
:::

## 4. Veja o que o valkyr acha

```sh
curl -s http://127.0.0.1:7420/v1/players/7/trust    -H "Authorization: Bearer $VALKYR_READ_KEY"
curl -s http://127.0.0.1:7420/v1/players/7/verdicts -H "Authorization: Bearer $VALKYR_READ_KEY"
```

As bridges consultam `GET /v1/actions` para saber quais jogadores avisar, kickar ou banir, ou você pode receber as mesmas decisões como [webhooks](doc:webhooks).

## 5. Ative as punições aos poucos

Comece só registrando. Observe os vereditos por alguns dias, compare com o que os seus moderadores veem e então deixe a bridge agir em `kick` e, mais tarde, em `restrict`. Banimentos permanentes ficam desligados a menos que você defina um limiar para eles em [`engine.trust.policy`](doc:configuration#trust-and-policy).

## Teste sem um jogo

O simulador roda partidas inteiras com jogadores honestos e trapaceiros e imprime o relatório:

```sh
valkyr simulate --seed 1 --matches 20
```
