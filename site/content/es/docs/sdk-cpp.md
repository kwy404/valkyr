---
title: C++ y Unreal Engine
description: valkyr.hpp, el wrapper de C++17 de solo encabezado sobre la ABI de C, con notas para llamarlo desde un servidor dedicado de Unreal Engine.
---

`bindings/cpp/valkyr.hpp` es un wrapper de C++17 de solo encabezado sobre `valkyr.h`:

- `valkyr::Engine`, `valkyr::ClientSession`, `valkyr::ProtectedI64` y `valkyr::ProtectedF64` son dueños RAII, solo movibles, de los handles de C.
- Las cadenas de entrada y salida son `std::string`; las cadenas de la biblioteca se copian y se liberan por ti.
- Sin excepciones: los fallos devuelven `std::nullopt`, `false` o un código negativo `VALKYR_ERR_*`, y `valkyr::last_error()` da el mensaje. Así se puede usar en Unreal, que compila con las excepciones desactivadas.

## Ejemplo

@include bindings/cpp/example.cpp lines=18-44 title=example.cpp lang=cpp

Compílalo:

```sh
# Windows (x64 Native Tools prompt)
cl /std:c++17 /EHsc /I ..\..\crates\valkyr-ffi\include /I . example.cpp ..\..\target\release\valkyr_ffi.dll.lib
# Linux
g++ -std=c++17 -I../../crates/valkyr-ffi/include -I. example.cpp ../../target/release/libvalkyr_ffi.a -lpthread -ldl -lm -o example_cpp
```

::: note Estado
El wrapper y el ejemplo compilan con MSVC (`/std:c++17 /W4 /WX`) y se ejecutan en `cargo test -p valkyr-ffi --test c_examples`. Las notas de Unreal de abajo no se compilaron dentro de un proyecto de Unreal.
:::

## Unreal Engine

La detección corresponde al servidor dedicado. Crea un `valkyr::Engine` por partida, por ejemplo en tu subclase de `AGameModeBase`, y aliméntalo desde:

- el RPC del servidor que recibe el movimiento del cliente, después de que tu componente de movimiento lo validó: un `frame` por jugador y por tick del servidor;
- tu código de armas del lado del servidor: un `shot` por disparo aceptado;
- `RestartPlayer` o `HandleStartingNewPlayer`: un evento `spawn` con el equipo.

Protege el código con `GetNetMode() == NM_DedicatedServer` o `HasAuthority()` y no incluyas el motor en las builds de cliente.

### Unidades y ejes

Unreal usa centímetros y Z hacia arriba, con yaw 0 a lo largo de +X. valkyr usa metros e Y hacia arriba, con yaw 0 a lo largo de +Z y 90 a lo largo de +X.

@include bindings/cpp/README.md lines=52-56 title=mapping lang=text

`valkyr::from_unreal_cm`, `valkyr::yaw_from_unreal` y `valkyr::pitch_from_unreal` implementan esta conversión.

### Enlazado

@include bindings/cpp/README.md lines=71-97 title=YourGame.Build.cs lang=csharp

Con `PublicDelayLoadDLLs`, carga la DLL antes de la primera llamada, por ejemplo con `FPlatformProcess::GetDllHandle` en el `StartupModule` de tu módulo.
