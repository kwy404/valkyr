---
title: C++ and Unreal Engine
description: valkyr.hpp, the header only C++17 wrapper over the C ABI, with notes for calling it from an Unreal Engine dedicated server.
---

`bindings/cpp/valkyr.hpp` is a header only C++17 wrapper over `valkyr.h`:

- `valkyr::Engine`, `valkyr::ClientSession`, `valkyr::ProtectedI64` and `valkyr::ProtectedF64` are move only RAII owners of the C handles.
- Strings in and out are `std::string`; library strings are copied and freed for you.
- No exceptions: failures return `std::nullopt`, `false` or a negative `VALKYR_ERR_*` code, and `valkyr::last_error()` gives the message. This keeps it usable in Unreal, which builds with exceptions disabled.

## Example

@include bindings/cpp/example.cpp lines=18-44 title=example.cpp lang=cpp

Build it:

```sh
# Windows (x64 Native Tools prompt)
cl /std:c++17 /EHsc /I ..\..\crates\valkyr-ffi\include /I . example.cpp ..\..\target\release\valkyr_ffi.dll.lib
# Linux
g++ -std=c++17 -I../../crates/valkyr-ffi/include -I. example.cpp ../../target/release/libvalkyr_ffi.a -lpthread -ldl -lm -o example_cpp
```

::: note Status
The wrapper and example compile with MSVC (`/std:c++17 /W4 /WX`) and run in `cargo test -p valkyr-ffi --test c_examples`. The Unreal notes below were not built inside an Unreal project.
:::

## Unreal Engine

Detection belongs on the dedicated server. Create one `valkyr::Engine` per match, for example in your `AGameModeBase` subclass, and feed it from:

- the server RPC that receives client movement, after your movement component validated it: one `frame` per player per server tick;
- your server side weapon code: one `shot` per accepted shot;
- `RestartPlayer` or `HandleStartingNewPlayer`: a `spawn` event with the team.

Guard the code with `GetNetMode() == NM_DedicatedServer` or `HasAuthority()` and do not ship the engine in client builds.

### Units and axes

Unreal is centimeters and Z up, with yaw 0 along +X. valkyr is meters and Y up, with yaw 0 along +Z and 90 along +X.

@include bindings/cpp/README.md lines=52-56 title=mapping lang=text

`valkyr::from_unreal_cm`, `valkyr::yaw_from_unreal` and `valkyr::pitch_from_unreal` implement this.

### Linking

@include bindings/cpp/README.md lines=71-97 title=YourGame.Build.cs lang=csharp

With `PublicDelayLoadDLLs`, load the DLL before the first call, for example with `FPlatformProcess::GetDllHandle` in your module's `StartupModule`.
