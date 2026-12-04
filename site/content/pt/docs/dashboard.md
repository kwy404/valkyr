---
title: Painel
description: valkyr-dashboard, o painel do operador para partidas ao vivo, confiança, revisão, banimentos, regras, integrações e webhooks, em uma página estática.
---

O valkyr-dashboard é o painel do operador para o valkyr-server: uma página estática que você hospeda ao lado do servidor ou abre direto do disco. Ele conversa com a API HTTP usando uma chave `read` (e uma chave `moderator` para moderação), não guarda nada em servidores próprios e funciona em inglês, português, espanhol e japonês, nos temas escuro e claro.

<div class="browser"><div class="browser-bar"><span class="lights" aria-hidden="true"><i></i><i></i><i></i></span><span class="browser-url">valkyr-dashboard / overview</span></div><div class="browser-view"><img class="only-dark" src="../assets/screens/overview-dark.webp" alt="Visão geral do valkyr-dashboard com jogadores online, partidas ao vivo, detecções por minuto e alertas" width="1200" height="1250" loading="lazy"><img class="only-light" src="../assets/screens/overview-light.webp" alt="Visão geral do valkyr-dashboard no tema claro" width="1200" height="1250" loading="lazy"></div></div>

## Telas

| Tela | O que você faz nela |
|---|---|
| Visão geral | Jogadores online, partidas ao vivo, detecções por minuto, a distribuição de confiança e os alertas mais recentes. |
| Partidas ao vivo | Toda partida em andamento com seus jogadores e as flags mais recentes. |
| Fila de revisão | Casos com o pacote de evidências, as janelas de replay e os votos do júri. |
| Perfil do jogador | Confiança ao longo do tempo, cada veredito com sua regra e números, contas vinculadas e situação. |
| Banimentos e recursos | Banimentos com escopo, ondas de banimento e recursos aguardando decisão. |
| Detecções e regras | Cada regra, seu peso e com que frequência disparou. |
| Camadas de proteção | Quais camadas o seu jogo exige e quantos jogadores rodam cada uma. |
| Integrações | Servidores de jogo e bridges conectados. |
| Webhooks e alertas | Webhooks assinados por tipo de evento com histórico de entregas. |
| API keys e equipe | Chaves, papéis e jurados. |

As capturas de tela na página inicial mostram o painel com os dados de demonstração embutidos.

## Atualizações ao vivo

`GET /v1/stream` envia server sent events para novos vereditos, ações, registros de moderação e sinais do guard, então o painel se atualiza sem polling. Um cliente lento perde os eventos mais antigos e recebe um evento `stream.dropped`, em vez de deixar o servidor mais lento.

@gen config crates/valkyr-server/src/config.rs StreamSection prefix=stream
