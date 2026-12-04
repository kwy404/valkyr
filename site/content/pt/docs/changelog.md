---
title: Changelog
description: O que mudou no valkyr, do mais recente ao mais antigo. O projeto ainda não marcou um release; esta lista mostra o trabalho na main.
---

O valkyr ainda não marcou um release. Tudo abaixo está na `main` e fará parte da 0.1.0.

## Não lançado

### Engine

- Detectores de movimento, visão, combate, mira, vantagem de informação, timing de rede, economia e checagens do estado verdadeiro do servidor.
- Registro bayesiano de confiança com decaimento de evidências, saturação, regras correlacionadas agrupadas e explicações por veredito.
- Modelo logístico de mira e o modelo de mira de sequência `aim.seq`, uma pequena rede convolucional 1D com calibração e explicações por oclusão.
- Auxiliares de culling, culling de som, embaralhamento de posição, iscas e posicionamento de honeypots.
- Checagens de conta opt in: detecção de smurf, vínculos entre contas e evasão de banimento por impressões digitais de gameplay.
- Gravação e replay determinísticos.

### Servidor

- valkyr-server com a API HTTP v1, API keys com papéis, rate limits e chaves de idempotência.
- Webhooks assinados para vereditos, ações, revisões, moderação e sinais do guard.
- Júri de revisão da comunidade com precisão dos jurados e detecção de conluio.
- Avisos, kicks, banimentos com escopo, shadow bans, ondas de banimento e recursos.
- Sinais assinados do valkyr-guard, um stream de eventos ao vivo, armazenamento em SQLite e PostgreSQL.

### Bindings, integrações e ferramentas

- C ABI com `valkyr.h`, e bindings para C++, C# e Godot.
- Bridges no lado do servidor para jogos existentes.
- Simulador de partidas determinístico e avaliação, publicados em `docs/data/`.
- `valkyr-train`, um treinador com seed para o modelo de sequência.
- App de instalação, pacotes nativos, arquivos compactados e uma imagem de container no fluxo de release.
