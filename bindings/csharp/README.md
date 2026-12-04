# valkyr from C# (Unity, .NET)

`Valkyr.cs` is a single file P/Invoke wrapper over `valkyr.h`:

* `Engine`, `ClientSession`, `ProtectedLong`, `ProtectedDouble`: each owns a
  `SafeHandle` and frees the native object on `Dispose` (with the finalizer
  as a fallback).
* Errors throw `ValkyrException` with the library's message.
* Strings are marshaled as UTF-8 by hand, so .NET Framework, .NET and Mono
  behave the same.
* `Native` exposes the raw entry points if you prefer them.

## Status

| File | Status |
|---|---|
| `Valkyr.cs` | compiled with the Roslyn `csc` of Visual Studio 2022 against .NET Framework 4.8.1 (x64) and run with `tests/SmokeTest.cs`: all checks pass |
| `tests/SmokeTest.cs` | console smoke test (see below) |
| `ValkyrServerExample.cs` | untested example: needs `UnityEngine`, not compiled here |

No .NET SDK (`dotnet build`) was available where this was written; the
wrapper sticks to C# 7.3 features so Unity's compiler accepts it.

Run the smoke test on Windows:

```sh
cargo build -p valkyr-ffi
csc -nologo -platform:x64 -out:SmokeTest.exe Valkyr.cs tests/SmokeTest.cs
copy ..\..\target\debug\valkyr_ffi.dll .
SmokeTest.exe
```

## Unity

Use it on the **server**: a dedicated server build (`UNITY_SERVER`) or a
headless server. Detection on the client would let the cheater decide.

1. `cargo build -p valkyr-ffi --release` for each server platform.
2. Copy `Valkyr.cs` (and optionally `ValkyrServerExample.cs`) into
   `Assets/`.
3. Copy the native library into `Assets/Plugins/x86_64/`:
   `valkyr_ffi.dll` (Windows) or `libvalkyr_ffi.so` (Linux), and enable it
   only for the server platforms in the plugin inspector.
4. Create one `Engine` per match and feed it from `FixedUpdate` with the
   positions your server simulation produced (see the example).

Coordinates: Unity is already meters and Y up, and its euler yaw
(`eulerAngles.y`) is 0 along +Z and 90 along +X, the same as valkyr. Only
the pitch differs: Unity's euler `x` is positive when looking down and runs
0..360, so use `Coords.PitchFromUnityEulerX` (it wraps and negates).

Out of scope: static linking for IL2CPP on iOS (`DllImport("__Internal")`)
and other console or mobile targets. The wrapper uses `DllImport("valkyr_ffi")`
for dynamic libraries only.

The `ClientSession` and protected values can also run in the Unity client
(Windows, Linux, macOS standalone players); remember that anything on the
player's machine can be bypassed, so treat its signals as hints for the
server and never as verdicts.
