---
title: Rust
description: Use o valkyr-core direto de um servidor de jogo em Rust: crie um engine, envie eventos, leia vereditos e confiança, grave e reproduza partidas.
---

O `valkyr-core` é uma biblioteca Rust simples, sem I/O, sem relógio e sem código unsafe. Adicione ao seu servidor:

```sh
cargo add valkyr-core --git https://github.com/kwy404/valkyr
```

## Envie eventos, leia vereditos

O exemplo da documentação da crate: um jogador que percorre 1 m a cada 50 ms (20 m/s) recebe uma flag de velocidade.

@include crates/valkyr-core/src/lib.rs lines=21-38 strip=//! title=main.rs lang=rust

`Engine::ingest` retorna os vereditos que o evento produziu. Cada `Verdict` tem as flags (regra, severidade, resumo, evidências), a confiança do jogador e a ação recomendada.

## O que enviar

Use o estado do próprio servidor: posições depois que o seu código de movimento rodou, ângulos de visão do input validado, tiros com a latência que você mediu. Veja [Conceitos](doc:concepts) para os tipos de evento e [Seu próprio jogo](doc:your-own-game) para o conjunto mínimo.

## Configuração

`Config::default()` está ajustado para um shooter típico com velocidade de caminhada em torno de 7 m/s. Todos os campos podem ser alterados; a página de [Configuração](doc:configuration#engine) lista todos eles.

## Gravação e replay

Como o engine é determinístico, uma `Recording` de uma partida reproduz os mesmos vereditos em qualquer lugar. Anexe gravações a casos de revisão, ou reproduza depois de mudar um limiar para ver o que teria acontecido.

## Bevy e outras engines

Chame o engine a partir de um system que rode depois da resolução de movimento e combate, uma vez por tick, com o estado autoritativo. Mantenha o engine em uma única thread; ele é leve o bastante para rodar inline nas taxas de tick de servidor.
