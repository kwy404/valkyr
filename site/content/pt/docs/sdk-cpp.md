---
title: C++ e Unreal Engine
description: valkyr.hpp, o wrapper C++17 header only sobre a C ABI, com notas para chamá-lo a partir de um servidor dedicado da Unreal Engine.
---

`bindings/cpp/valkyr.hpp` é um wrapper C++17 header only sobre o `valkyr.h`:

- `valkyr::Engine`, `valkyr::ClientSession`, `valkyr::ProtectedI64` e `valkyr::ProtectedF64` são donos RAII, só de movimento, dos handles C.
- Strings de entrada e saída são `std::string`; as strings da biblioteca são copiadas e liberadas para você.
- Sem exceções: falhas retornam `std::nullopt`, `false` ou um código negativo `VALKYR_ERR_*`, e `valkyr::last_error()` devolve a mensagem. Isso mantém o wrapper utilizável na Unreal, que compila com exceções desativadas.

## Exemplo

@include bindings/cpp/example.cpp lines=18-44 title=example.cpp lang=cpp

Para compilar:

```sh
# Windows (x64 Native Tools prompt)
cl /std:c++17 /EHsc /I ..\..\crates\valkyr-ffi\include /I . example.cpp ..\..\target\release\valkyr_ffi.dll.lib
# Linux
g++ -std=c++17 -I../../crates/valkyr-ffi/include -I. example.cpp ../../target/release/libvalkyr_ffi.a -lpthread -ldl -lm -o example_cpp
```

::: note Status
O wrapper e o exemplo compilam com MSVC (`/std:c++17 /W4 /WX`) e rodam em `cargo test -p valkyr-ffi --test c_examples`. As notas sobre a Unreal abaixo não foram compiladas dentro de um projeto Unreal.
:::

## Unreal Engine

A detecção fica no servidor dedicado. Crie um `valkyr::Engine` por partida, por exemplo na sua subclasse de `AGameModeBase`, e alimente a partir de:

- o RPC do servidor que recebe o movimento do cliente, depois que o seu componente de movimento validou: um `frame` por jogador a cada tick do servidor;
- o código de armas no lado do servidor: um `shot` por tiro aceito;
- `RestartPlayer` ou `HandleStartingNewPlayer`: um evento `spawn` com o time.

Proteja o código com `GetNetMode() == NM_DedicatedServer` ou `HasAuthority()` e não inclua o engine nos builds de cliente.

### Unidades e eixos

A Unreal usa centímetros e Z para cima, com yaw 0 ao longo de +X. O valkyr usa metros e Y para cima, com yaw 0 ao longo de +Z e 90 ao longo de +X.

@include bindings/cpp/README.md lines=52-56 title=mapping lang=text

`valkyr::from_unreal_cm`, `valkyr::yaw_from_unreal` e `valkyr::pitch_from_unreal` implementam essa conversão.

### Linkagem

@include bindings/cpp/README.md lines=71-97 title=YourGame.Build.cs lang=csharp

Com `PublicDelayLoadDLLs`, carregue a DLL antes da primeira chamada, por exemplo com `FPlatformProcess::GetDllHandle` no `StartupModule` do seu módulo.
