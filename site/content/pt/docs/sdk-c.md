---
title: C
description: A C ABI do valkyr: valkyr.h, como compilar a biblioteca, as chamadas do engine e da sessão de cliente, tratamento de erros e posse da memória.
---

A interface C é o `crates/valkyr-ffi/include/valkyr.h`, implementado pela crate `valkyr-ffi`. Ela é a base dos bindings de C++, C# e Godot, e de qualquer linguagem com FFI para C.

## Compile a biblioteca

```sh
cargo build -p valkyr-ffi --release
```

| Plataforma | Dinâmica | Estática |
|---|---|---|
| Windows (MSVC) | `valkyr_ffi.dll` e `valkyr_ffi.dll.lib` | `valkyr_ffi.lib` mais as bibliotecas de sistema listadas em `valkyr.h` |
| Linux | `libvalkyr_ffi.so` | `libvalkyr_ffi.a` mais `-lpthread -ldl -lm` |
| macOS | `libvalkyr_ffi.dylib` | `libvalkyr_ffi.a` |

Os arquivos compactados e os instaladores dos releases já trazem a biblioteca e o header.

## Exemplo

Um servidor dedicado envia um jogador se movendo a 20 m/s, imprime o primeiro veredito e a confiança do jogador:

@include bindings/c/example.c lines=23-94 title=example.c lang=c

A suíte de testes compila e roda este arquivo (`cargo test -p valkyr-ffi --test c_examples`).

## Regras da ABI

- **Erros nunca derrubam o processo.** As funções retornam `NULL` ou um código negativo `VALKYR_ERR_*`; `valkyr_last_error()` devolve a mensagem da thread que chamou.
- **Strings que você recebe, você libera** com `valkyr_string_free`. Strings que você passa são emprestadas só durante a chamada.
- **Handles não são thread safe.** Use um engine por thread, ou proteja com o seu próprio lock.
- **Versão da ABI.** Compare `valkyr_abi_version()` com `VALKYR_ABI_VERSION` na inicialização, como o exemplo faz.

## Principais pontos de entrada

| Função | Para que serve |
|---|---|
| `valkyr_engine_new`, `valkyr_engine_free` | Cria um engine a partir de uma config JSON (ou `NULL` para os padrões) e o libera. |
| `valkyr_engine_set_world_json` | Colisores para a linha de visão. |
| `valkyr_engine_frame`, `valkyr_engine_shot` | Caminhos rápidos para os dois eventos mais frequentes. |
| `valkyr_engine_ingest_json` | Qualquer evento em JSON. |
| `valkyr_engine_last_verdicts_json` | Vereditos da última chamada. |
| `valkyr_engine_trust`, `valkyr_engine_trust_json`, `valkyr_engine_evidence_json` | Confiança e evidências de um jogador. |
| `valkyr_engine_cull_json`, `valkyr_cull_json` | Quais entidades podem ser enviadas a um observador. |
| `valkyr_engine_recording_start`, `valkyr_engine_recording_take_json` | Grava uma partida para replay. |
| `valkyr_client_*` | A sessão de cliente do [valkyr-client](doc:client-sdk). |
| `valkyr_manifest_*` | Gera e verifica o manifesto de arquivos. |
