---
title: C# y Unity
description: Valkyr.cs, el wrapper P/Invoke de un solo archivo para .NET y Unity, y un MonoBehaviour de ejemplo para un servidor dedicado de Unity.
---

`bindings/csharp/Valkyr.cs` es un wrapper P/Invoke de un solo archivo sobre `valkyr.h`:

- `Engine`, `ClientSession`, `ProtectedLong` y `ProtectedDouble` tienen cada uno un `SafeHandle` y liberan el objeto nativo en `Dispose`, con el finalizador como respaldo.
- Los errores lanzan `ValkyrException` con el mensaje de la biblioteca.
- Las cadenas se convierten a UTF-8 a mano, así que .NET Framework, .NET y Mono se comportan igual.
- `Native` expone los puntos de entrada sin envoltorio si los prefieres.

Se limita a C# 7.3 para que el compilador de Unity lo acepte.

::: note Estado
`Valkyr.cs` se compiló con el compilador Roslyn contra .NET Framework 4.8.1 y pasa su prueba básica. El ejemplo de Unity de abajo necesita `UnityEngine` y no se compiló aquí.
:::

## Servidor dedicado de Unity

Pon `Valkyr.cs` y el ejemplo en `Assets/`, y la biblioteca nativa en `Assets/Plugins/x86_64/` (`valkyr_ffi.dll` en Windows, `libvalkyr_ffi.so` en servidores Linux). Envía solo el estado que el servidor posee o validó.

@include bindings/csharp/ValkyrServerExample.cs lines=41-75 title=ValkyrServerExample.cs lang=csharp

Unity ya usa metros e Y hacia arriba, y su yaw en ángulos de Euler coincide con el de valkyr (0 a lo largo de +Z, 90 a lo largo de +X). Solo cambia el signo del pitch: el eje x de Euler en Unity es positivo al mirar hacia abajo; `Coords.PitchFromUnityEulerX` lo convierte.

## Prueba básica

```sh
cargo build -p valkyr-ffi
csc -nologo -platform:x64 -out:SmokeTest.exe Valkyr.cs tests/SmokeTest.cs
copy ..\..\target\debug\valkyr_ffi.dll .
SmokeTest.exe
```

## Sin código nativo

Si prefieres no cargar una biblioteca nativa en el servidor de juego, ejecuta `valkyr-server` junto a él y envía los eventos por HTTP, como hace el [puente de Godot](doc:sdk-godot). El SDK de .NET del proyecto de integraciones envuelve esa API.
