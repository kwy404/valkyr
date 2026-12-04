---
title: SDK de cliente
description: valkyr-client, o SDK de cliente opcional em modo usuário: heartbeats de sessão assinados, atestado do build e alguns indícios de integridade.
---

O `valkyr-client` é opcional. Ele fica dentro do cliente do seu jogo, roda em modo usuário, não precisa de privilégios de administrador e não instala nada. Ele entrega ao servidor três coisas que o servidor não consegue medir sozinho:

1. **Uma sessão assinada.** Chaves Ed25519 novas a cada sessão, trocadas periodicamente, respondendo a nonces do servidor, para que os heartbeats não possam ser forjados nem reenviados.
2. **Atestado do build.** O hash do build do jogo e um hash raiz sobre os arquivos do próprio jogo, conferidos contra os builds que você permite.
3. **Indícios de integridade.** Um debugger conectado, breakpoints de hardware, uma biblioteca pré-carregada, saltos no relógio do sistema, a seção de código do jogo mudando na memória.

O servidor nunca confia nele mais do que nas próprias evidências: sinais do cliente entram como flags `client.*`, e um veredito construído só com eles fica limitado a `review`.

## O handshake

O cliente diz olá, o servidor responde com um desafio, o cliente envia um heartbeat assinado, o servidor verifica e reporta problemas. Em um jogo real, o JSON viaja pelo seu próprio canal de rede até o servidor de jogo, que repassa para o valkyr-server (`POST /v1/sessions` e `POST /v1/sessions/{session_id}/heartbeat`).

@include crates/valkyr-client/examples/heartbeat.rs lines=14-82 title=heartbeat.rs lang=rust

Rode com `cargo run -p valkyr-client --example heartbeat`.

## Exatamente o que é enviado

Esta tabela faz parte da documentação da crate e aparece aqui como foi escrita:

@include crates/valkyr-client/src/lib.rs lines=29-50 strip=//! title=valkyr-client/src/lib.rs lang=text

Nada mais é coletado: nenhum identificador de hardware, nenhum nome de usuário, nenhuma lista de processos, nenhuma lista de arquivos fora do manifesto, nenhuma captura de tela. Veja [Privacidade](doc:privacy).

## Configurações de sessão

@gen config crates/valkyr-server/src/config.rs ClientSection prefix=client

## A partir de outras linguagens

A C ABI expõe a mesma sessão de cliente (`valkyr_client_new`, `valkyr_client_hello_json`, `valkyr_client_handle_challenge_json`, `valkyr_client_heartbeat_json`) e os auxiliares de manifesto. Veja as páginas de [C](doc:sdk-c), [C++](doc:sdk-cpp) e [C#](doc:sdk-csharp).
