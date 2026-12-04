# valkyr from C++ (and Unreal Engine)

`valkyr.hpp` is a header only C++17 wrapper over `valkyr.h`:

* `valkyr::Engine`, `valkyr::ClientSession`, `valkyr::ProtectedI64`,
  `valkyr::ProtectedF64`: move only RAII owners of the C handles.
* Strings in and out are `std::string`; library strings are copied and
  freed for you.
* No exceptions: failures return `std::nullopt`, `false` or a negative
  `VALKYR_ERR_*` code, and `valkyr::last_error()` gives the message. This
  keeps it usable in Unreal, which builds with exceptions disabled.

## Example

```sh
# Windows (x64 Native Tools prompt)
cl /std:c++17 /EHsc /I ..\..\crates\valkyr-ffi\include /I . example.cpp ..\..\target\release\valkyr_ffi.dll.lib
# Linux
g++ -std=c++17 -I../../crates/valkyr-ffi/include -I. example.cpp \
    ../../target/release/libvalkyr_ffi.a -lpthread -ldl -lm -o example_cpp
```

Status: compiled with MSVC (`/std:c++17 /W4 /WX`) and run by
`cargo test -p valkyr-ffi --test c_examples`. The Unreal notes below were
not built inside an Unreal project (untested).

## Unreal Engine notes (untested)

### Where to call it

Detection belongs on the **dedicated server**. Create one `valkyr::Engine`
per match, for example in your `AGameModeBase` subclass (`InitGame` or
`BeginPlay`), which only exists on the server. Feed it from:

* `APlayerController::PlayerTick` or the server RPC that receives client
  movement (after your movement component validated it): one `frame` per
  player per server tick, with the client timestamp from the move data.
* Your server side weapon code: one `shot` per accepted shot.
* `AGameModeBase::RestartPlayer` / `HandleStartingNewPlayer`: a `spawn`
  event (as JSON through `Engine::ingest`) with the team.

Guard the code with `if (GetNetMode() == NM_DedicatedServer)` or
`HasAuthority()`, and do not ship the engine in client builds.

### Units and axes

Unreal is centimeters and Z up, with yaw 0 along +X (forward) and 90 along
+Y (right), pitch positive up. valkyr is meters and Y up, yaw 0 along +Z
and 90 along +X. Map:

```
valkyr.x = Unreal.Y / 100
valkyr.y = Unreal.Z / 100
valkyr.z = Unreal.X / 100
valkyr yaw   = Unreal yaw     (forward maps to forward, right to right)
valkyr pitch = Unreal pitch
```

`valkyr::from_unreal_cm`, `valkyr::yaw_from_unreal` and
`valkyr::pitch_from_unreal` implement this. Use the pawn's feet location
(`GetActorLocation()` minus the capsule half height) and the control
rotation (`GetControlRotation()`).

### Linking (Build.cs snippet)

Put `valkyr.h`, `valkyr.hpp` and the library into a third party module,
for example `Source/ThirdParty/Valkyr/{include,lib/Win64,lib/Linux}`, and
reference it from your game module:

```csharp
// YourGame.Build.cs
using System.IO;
using UnrealBuildTool;

public class YourGame : ModuleRules
{
    public YourGame(ReadOnlyTargetRules Target) : base(Target)
    {
        PCHUsageMode = PCHUsageMode.UseExplicitOrSharedPCHs;
        PublicDependencyModuleNames.AddRange(new[] { "Core", "CoreUObject", "Engine" });

        string Valkyr = Path.Combine(ModuleDirectory, "..", "ThirdParty", "Valkyr");
        PublicIncludePaths.Add(Path.Combine(Valkyr, "include"));
        if (Target.Platform == UnrealTargetPlatform.Win64)
        {
            string Lib = Path.Combine(Valkyr, "lib", "Win64");
            PublicAdditionalLibraries.Add(Path.Combine(Lib, "valkyr_ffi.dll.lib"));
            PublicDelayLoadDLLs.Add("valkyr_ffi.dll");
            RuntimeDependencies.Add("$(BinaryOutputDir)/valkyr_ffi.dll", Path.Combine(Lib, "valkyr_ffi.dll"));
        }
        else if (Target.Platform == UnrealTargetPlatform.Linux)
        {
            // Static linking avoids shipping a .so next to the server binary.
            PublicAdditionalLibraries.Add(Path.Combine(Valkyr, "lib", "Linux", "libvalkyr_ffi.a"));
        }
    }
}
```

With `PublicDelayLoadDLLs`, load the DLL before the first call (for example
`FPlatformProcess::GetDllHandle` in your module's `StartupModule`). Build
the Rust library with the same CRT as Unreal (the default MSVC target uses
the dynamic CRT, which matches Unreal's `/MD`).
