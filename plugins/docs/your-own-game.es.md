<p align="center"><img src="art/headers/own-game.svg" alt="" width="100%"></p>

# Tu propio juego

[English](your-own-game.en.md) | [Português](your-own-game.pt.md) | **Español** | [日本語](your-own-game.ja.md)

Elige el motor o SDK de tu servidor. Cada guía muestra cómo instalarlo, enviar los eventos mínimos y actuar sobre los veredictos. Todas las guías son solo server side.

Los ids son números de 64 bits sin signo (Steam ids tal cual, o FNV-1a 64 de tu cadena de cuenta). El formato está en docs/PROTOCOL.md.

## <img src="art/icons/platform-csharp.svg" width="20" height="20" alt=""> Unity

<img src="art/icons/step-install.svg" width="20" height="20" alt=""> `engines/unity`

Añade `engines/unity` con el Package Manager (Add package from disk). Pon un componente `ValkyrServer` en un GameObject de la escena del servidor dedicado.

**Integración mínima de eventos**

```csharp
var v = ValkyrServer.Instance;
ulong id = ValkyrServer.Id(accountId);       // or the Steam id as ulong
v.Tick(accountId, transform.position, yaw, pitch, grounded);  // call at your own rate, capped by frame_hz
v.Client.Shot(id, weaponId, yaw, pitch, targetId, "head", latencyMs);
v.Client.Economy(id, "gold", +50, newBalance, "quest reward");
```

**Actuando sobre veredictos**

```csharp
ValkyrServer.Instance.VerdictReceived += (verdict, cfg) =>
{
    var conn = FindConnection(verdict.Player);      // map the u64 id back to your connection
    if (!cfg.Enforce || conn == null) return;
    if (verdict.Action == "kick" || verdict.Action == "ban") conn.Disconnect("Removed by the anti-cheat system");
};
```

## <img src="art/icons/platform-cpp.svg" width="20" height="20" alt=""> Unreal Engine

<img src="art/icons/step-install.svg" width="20" height="20" alt=""> `engines/unreal`

Copia `engines/unreal/Valkyr` a `<Project>/Plugins/Valkyr`, regenera los archivos del proyecto y compila el target Server. El subsystem solo existe en servidores dedicados.

**Integración mínima de eventos**

```cpp
UValkyrSubsystem* V = GetGameInstance()->GetSubsystem<UValkyrSubsystem>();
const FString Id = UValkyrSubsystem::PlayerId(SteamIdOrAccount);
V->Frame(Id, Pawn->GetActorLocation(), Rot.Yaw, Rot.Pitch, bOnGround);
V->Shot(Id, WeaponId, Rot.Yaw, Rot.Pitch, TargetId, TEXT("body"));
V->Economy(Id, TEXT("gold"), 50.f, NewBalance, TEXT("quest"));
```

**Actuando sobre veredictos**

```cpp
V->OnVerdict.AddDynamic(this, &AMyGameMode::HandleVerdict);

void AMyGameMode::HandleVerdict(const FString& PlayerId, const FString& Action, const FString& Reason, bool bEnforce)
{
    if (!bEnforce) return;
    if (APlayerController* PC = FindControllerByPlayerId(PlayerId))
        if (Action == TEXT("kick") || Action == TEXT("ban")) GameSession->KickPlayer(PC, FText::FromString(TEXT("Removed by the anti-cheat system")));
}
```

## <img src="art/icons/platform-gd.svg" width="20" height="20" alt=""> Godot 4

<img src="art/icons/step-install.svg" width="20" height="20" alt=""> `engines/godot`

Copia `engines/godot/addons/valkyr` a `res://addons/valkyr` y activa el plugin; registra el autoload `Valkyr` y arranca solo en servidores headless.

**Integración mínima de eventos**

```gdscript
var id := Valkyr.player_id(account)             # or the Steam id string
Valkyr.frame(id, player.global_position, yaw, pitch, player.is_on_floor())
Valkyr.shot(id, weapon_id, yaw, pitch, target_id, "head")
Valkyr.economy(id, "gold", 50, new_balance, "quest")
```

**Actuando sobre veredictos**

```gdscript
func _ready():
	Valkyr.verdict.connect(_on_verdict)

func _on_verdict(player: String, action: String, reason: String, enforce: bool):
	if not enforce:
		return
	if action in ["kick", "restrict", "ban"]:
		multiplayer.multiplayer_peer.disconnect_peer(peer_for(player))
```

## <img src="art/icons/platform-rust.svg" width="20" height="20" alt=""> Bevy

<img src="art/icons/step-install.svg" width="20" height="20" alt=""> `engines/bevy`

Añade `valkyr-bevy = { path = "engines/bevy" }` a Cargo.toml y `app.add_plugins(ValkyrPlugin(ValkyrConfig::default()))` en la app del servidor.

**Integración mínima de eventos**

```rust
fn report(mut out: EventWriter<ValkyrEvent>, q: Query<(&Account, &Transform)>) {
    for (a, t) in &q {
        let player = valkyr_bevy::player_id(&a.0);   // FNV-1a 64, or the Steam id
        out.send(ValkyrEvent::Frame { player, pos: t.translation.to_array(), yaw: 0.0, pitch: 0.0, on_ground: true });
    }
}
```

**Actuando sobre veredictos**

```rust
fn apply(mut verdicts: EventReader<ValkyrVerdict>, mut commands: Commands) {
    for v in verdicts.read() {
        if v.enforce && matches!(v.action.as_str(), "kick" | "restrict" | "ban") {
            // map v.player back to your connection and disconnect it
        }
    }
}
```

## <img src="art/icons/platform-lua.svg" width="20" height="20" alt=""> Roblox

<img src="art/icons/step-install.svg" width="20" height="20" alt=""> `engines/roblox`

Compila con `rojo build -o valkyr.rbxm` (o copia `src/` a ServerScriptService), activa Allow HTTP Requests y edita `Config`.

**Integración mínima de eventos**

```lua
local Valkyr = require(game.ServerScriptService.Valkyr)
Valkyr.start()                     -- joins, characters, chat are wired for you
Valkyr.economy(player, "coins", 50, newBalance, "quest reward")
Valkyr.shot(shooter, { weapon = 1, target = victimPlayer, bone = "head" })
Valkyr.kill(killer, victim)
```

**Actuando sobre veredictos**

```lua
-- The module applies verdicts itself when Config.enforce is true:
-- kick: player:Kick(). ban: Players:BanAsync() when Config.allow_ban is true.
-- To change the policy, edit applyVerdict in src/init.luau.
```

## <img src="art/icons/platform-js.svg" width="20" height="20" alt=""> Node.js

<img src="art/icons/step-install.svg" width="20" height="20" alt=""> `sdk/node`

`npm install ./sdk/node` (o copia `valkyr.js`). Sin dependencias.

**Integración mínima de eventos**

```javascript
const { ValkyrClient, fnv1a64 } = require('valkyr');
const valkyr = new ValkyrClient({ baseUrl: 'http://127.0.0.1:7420', apiKey: 'change-me', matchId: 'my-game', onVerdict });
valkyr.start();
const id = fnv1a64(account);                   // BigInt; Steam ids work as they are
valkyr.frame(id, { x, y, z }, yaw, pitch, onGround, false);
valkyr.shot(id, { weapon: 1, yaw, pitch, target: otherId, bone: 'head', latencyMs: 40 });
```

**Actuando sobre veredictos**

```javascript
function onVerdict(v, ctx) {
  if (!ctx.enforce) return console.log('valkyr', v.player, v.action);
  if (v.action === 'kick' || v.action === 'ban') disconnect(String(v.player), 'Removed by the anti-cheat system');
}
```

## <img src="art/icons/platform-python.svg" width="20" height="20" alt=""> Python

<img src="art/icons/step-install.svg" width="20" height="20" alt=""> `sdk/python`

Copia `sdk/python/valkyr.py` junto a tu servidor, o `pip install ./sdk/python`.

**Integración mínima de eventos**

```python
from valkyr import ValkyrClient, fnv1a64

valkyr = ValkyrClient(base_url='http://127.0.0.1:7420', api_key='change-me', match_id='my-game', on_verdict=on_verdict)
valkyr.start()
pid = fnv1a64(account)
valkyr.frame(pid, {'x': x, 'y': y, 'z': z}, yaw, pitch, on_ground=True)
valkyr.shot(pid, weapon=1, yaw=yaw, pitch=pitch, target=other_id, bone='head', latency_ms=40)
```

**Actuando sobre veredictos**

```python
def on_verdict(v, ctx):
    # called on the worker thread: hand off to your game loop
    if ctx['enforce'] and v['action'] in ('kick', 'restrict', 'ban'):
        game_queue.put(('kick', v['player']))
```

## <img src="art/icons/platform-go.svg" width="20" height="20" alt=""> Go

<img src="art/icons/step-install.svg" width="20" height="20" alt=""> `sdk/go`

Añade `replace dev.valkyr/sdk => ./sdk/go` a go.mod y `go get dev.valkyr/sdk`.

**Integración mínima de eventos**

```go
c := valkyr.New(valkyr.Options{BaseURL: "http://127.0.0.1:7420", APIKey: "change-me", MatchID: "my-game", OnVerdict: onVerdict})
c.Start()
defer c.Stop()
id := valkyr.Fnv1a64(account)
c.Frame(id, valkyr.Vec3{X: x, Y: y, Z: z}, yaw, pitch, true, false)
```

**Actuando sobre veredictos**

```go
func onVerdict(v valkyr.Verdict, enforce bool) {
	if enforce && (v.Action == "kick" || v.Action == "ban") {
		kick(v.Player, "Removed by the anti-cheat system")
	}
}
```

## <img src="art/icons/platform-java.svg" width="20" height="20" alt=""> Java

<img src="art/icons/step-install.svg" width="20" height="20" alt=""> `sdk/java`

Incluye `sdk/java` en tu build de Gradle (`srcDir`) o copia `src/main/java`. Compatible con Java 8.

**Integración mínima de eventos**

```java
ValkyrConfig cfg = ValkyrConfig.load(Paths.get("valkyr.properties"));
Valkyr valkyr = new Valkyr(cfg, (v, enforce) -> onVerdict(v, enforce), System.out::println);
valkyr.start();
long id = Signing.fnv1a64(account);
valkyr.frame(id, x, y, z, yaw, pitch, onGround, false);
valkyr.shot(id, 1, yaw, pitch, targetId, "head", 40);
```

**Actuando sobre veredictos**

```java
void onVerdict(Valkyr.Verdict v, boolean enforce) {
    if (enforce && (v.action.equals("kick") || v.action.equals("ban"))) {
        runOnGameThread(() -> kick(v.player, "Removed by the anti-cheat system"));
    }
}
```

## <img src="art/icons/platform-csharp.svg" width="20" height="20" alt=""> .NET

<img src="art/icons/step-install.svg" width="20" height="20" alt=""> `sdk/dotnet`

Añade `shared/csharp/Valkyr.cs` a tu proyecto (C# 7.3, de .NET Framework 4.x hasta .NET 8).

**Integración mínima de eventos**

```csharp
var cfg = ValkyrConfig.Load("valkyr.cfg");
var valkyr = new ValkyrClient(cfg, Console.WriteLine);
valkyr.OnVerdict += (v, enforce) => Handle(v, enforce);
valkyr.Start();
ulong id = Signing.Fnv1a64(account);
valkyr.Frame(id, x, y, z, yaw, pitch, onGround, false);
```

**Actuando sobre veredictos**

```csharp
void Handle(Verdict v, bool enforce)
{
    if (enforce && (v.Action == "kick" || v.Action == "ban")) gameThread.Post(() => Kick(v.Player));
}
```

## <img src="art/icons/platform-cpp.svg" width="20" height="20" alt=""> C ABI

<img src="art/icons/step-install.svg" width="20" height="20" alt=""> `../valkyr/crates/valkyr-ffi`

Enlaza `valkyr_ffi` del repositorio principal (`crates/valkyr-ffi/include/valkyr.h`). Esto ejecuta el motor de detección dentro del proceso de tu servidor en vez de llamar a un servidor Valkyr.

**Integración mínima de eventos**

```c
ValkyrEngine *eng = valkyr_engine_new(NULL);          /* default config */
valkyr_engine_frame(eng, player_id, seq, client_ms, server_ms, x, y, z, yaw, pitch, on_ground, 0);
valkyr_engine_shot(eng, player_id, client_ms, server_ms, weapon, yaw, pitch, 1, target_id, bone, latency_ms);
```

**Actuando sobre veredictos**

```c
char *json = valkyr_engine_last_verdicts_json(eng);     /* JSON array of verdicts */
/* parse "action" and "player", act per your policy, then: */
valkyr_string_free(json);
valkyr_engine_free(eng);
```
