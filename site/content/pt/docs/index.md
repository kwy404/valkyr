---
title: Documentação do valkyr
nav: Visão geral
description: Tudo para rodar o valkyr, conectar um jogo, ler vereditos e agir sobre eles. Servidor primeiro, open source, camadas de cliente e kernel opcionais.
---

O valkyr é um anti-cheat open source que roda ao lado do seu servidor de jogo. O servidor já sabe onde cada jogador está, para onde olha, quando atira e o que compra. O valkyr lê essa telemetria, confere contra a física, os limites humanos e as estatísticas, e transforma o que encontra em vereditos explicáveis. Nada precisa rodar com privilégios de administrador na máquina do jogador.

## Como as peças se encaixam

| Peça | O que é | Onde roda |
|---|---|---|
| `valkyr-core` | O engine de detecção: regras, modelos e o registro de confiança. Uma biblioteca Rust sem I/O. | No mesmo processo, ou dentro do `valkyr-server` |
| `valkyr-server` | Serviço HTTP em volta do engine: API keys, webhooks, júri de revisão, banimentos e recursos, armazenamento. | Na sua máquina, ao lado do servidor de jogo |
| CLI `valkyr` | `init`, `run`, `simulate`, `verify-webhook`, `review`. | Onde quer que você opere o servidor |
| `valkyr-client` | SDK de cliente opcional: heartbeats de sessão assinados e alguns indícios de integridade. Modo usuário. | Dentro do cliente do jogo |
| `valkyr-ffi` | C ABI com `valkyr.h`, usada pelos bindings de C, C++, C# e Godot. | No mesmo processo |
| Bridges | Plugins de servidor para jogos existentes: Minecraft, FiveM, Rust, CS2 e muitos outros. | Dentro do servidor de jogo |

## Por onde começar

- **Mantém um servidor de comunidade?** Leia o [Início rápido](doc:quick-start) e depois escolha o seu jogo em Jogos, na barra lateral.
- **Está criando o seu próprio jogo?** Leia [Conceitos](doc:concepts) e [Seu próprio jogo](doc:your-own-game), depois o SDK da sua engine.
- **Está avaliando o valkyr?** Leia [Detectores](doc:detectors), o [modelo de ML](doc:ml-model) e o [modelo de ameaças](doc:threat-model) para saber o que ele consegue e o que não consegue pegar.
- **Vai operar o valkyr?** [Configuração](doc:configuration), [API HTTP](doc:api), [Webhooks](doc:webhooks) e [Banimentos e recursos](doc:bans-appeals).

::: note Status
O valkyr é jovem. O engine, o servidor, o simulador e os bindings são testados neste repositório; a maioria das bridges de jogos está marcada como não testada até que alguém as rode em um servidor real. Cada página diz quais partes foram verificadas e como.
:::

## Princípios

- **O servidor é a autoridade.** Sinais do cliente são indícios. Eles aumentam um pouco a suspeita e nunca decidem sozinhos.
- **Toda flag é explicável.** Ela informa a regra, os valores medidos e os limites com que foram comparados.
- **Nenhum evento isolado bane ninguém.** Ações de punição exigem evidências de várias regras independentes, a evidência decai e banimentos permanentes ficam desligados a menos que você os ative.
- **Determinístico.** O engine nunca lê um relógio nem uma fonte aleatória, então uma gravação reproduz os mesmos vereditos em qualquer máquina.
