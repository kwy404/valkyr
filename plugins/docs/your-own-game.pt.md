<p align="center"><img src="art/headers/own-game.svg" alt="" width="100%"></p>

# Seu próprio jogo

[English](your-own-game.en.md) | **Português** | [Español](your-own-game.es.md) | [日本語](your-own-game.ja.md)

Escolha a engine ou SDK do seu servidor. Cada guia mostra como instalar, enviar os eventos mínimos e agir sobre vereditos. Todos os guias são somente server side.

Ids são números de 64 bits sem sinal (Steam ids como estão, ou FNV-1a 64 da sua string de conta). O formato está em docs/PROTOCOL.md.

## <img src="art/icons/platform-csharp.svg" width="20" height="20" alt=""> Unity

<img src="art/icons/step-install.svg" width="20" height="20" alt=""> `engines/unity`

Adicione `engines/unity` pelo Package Manager (Add package from disk). Coloque um componente `ValkyrServer` em um GameObject da cena do servidor dedicado.

**Integração mínima de eventos**

```csharp
var v = ValkyrServer.Instance;
ulong id = ValkyrServer.Id(accountId);       // or the Steam id as ulong
v.Tick(accountId, transform.position, yaw, pitch, grounded);  // call at your own rate, capped by frame_hz
v.Client.Shot(id, weaponId, yaw, pitch, targetId, "head", latencyMs);
v.Client.Economy(id, "gold", +50, newBalance, "quest reward");
```

**Agindo sobre vereditos**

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

Copie `engines/unreal/Valkyr` para `<Project>/Plugins/Valkyr`, regenere os arquivos do projeto e compile o target Server. O subsystem só existe em servidores dedicados.

**Integração mínima de eventos**

```cpp
UValkyrSubsystem* V = GetGameInstance()->GetSubsystem<UValkyrSubsystem>();
const FString Id = UValkyrSubsystem::PlayerId(SteamIdOrAccount);
V->Frame(Id, Pawn->GetActorLocation(), Rot.Yaw, Rot.Pitch, bOnGround);
V->Shot(Id, WeaponId, Rot.Yaw, Rot.Pitch, TargetId, TEXT("body"));
V->Economy(Id, TEXT("gold"), 50.f, NewBalance, TEXT("quest"));
```

**Agindo sobre vereditos**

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

Copie `engines/godot/addons/valkyr` para `res://addons/valkyr` e ative o plugin; ele registra o autoload `Valkyr` e inicia sozinho em servidores headless.

**Integração mínima de eventos**

```gdscript
var id := Valkyr.player_id(account)             # or the Steam id string
Valkyr.frame(id, player.global_position, yaw, pitch, player.is_on_floor())
Valkyr.shot(id, weapon_id, yaw, pitch, target_id, "head")
Valkyr.economy(id, "gold", 50, new_balance, "quest")
```

**Agindo sobre vereditos**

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

Adicione `valkyr-bevy = { path = "engines/bevy" }` ao Cargo.toml e `app.add_plugins(ValkyrPlugin(ValkyrConfig::default()))` no app do servidor.

**Integração mínima de eventos**

```rust
fn report(mut out: EventWriter<ValkyrEvent>, q: Query<(&Account, &Transform)>) {
    for (a, t) in &q {
        let player = valkyr_bevy::player_id(&a.0);   // FNV-1a 64, or the Steam id
        out.send(ValkyrEvent::Frame { player, pos: t.translation.to_array(), yaw: 0.0, pitch: 0.0, on_ground: true });
    }
}
```

**Agindo sobre vereditos**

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

Compile com `rojo build -o valkyr.rbxm` (ou copie `src/` para ServerScriptService), ative Allow HTTP Requests e edite `Config`.

**Integração mínima de eventos**

```lua
local Valkyr = require(game.ServerScriptService.Valkyr)
Valkyr.start()                     -- joins, characters, chat are wired for you
Valkyr.economy(player, "coins", 50, newBalance, "quest reward")
Valkyr.shot(shooter, { weapon = 1, target = victimPlayer, bone = "head" })
Valkyr.kill(killer, victim)
```

**Agindo sobre vereditos**

```lua
-- The module applies verdicts itself when Config.enforce is true:
-- kick: player:Kick(). ban: Players:BanAsync() when Config.allow_ban is true.
-- To change the policy, edit applyVerdict in src/init.luau.
```

## <img src="art/icons/platform-js.svg" width="20" height="20" alt=""> Node.js

<img src="art/icons/step-install.svg" width="20" height="20" alt=""> `sdk/node`

`npm install ./sdk/node` (ou copie `valkyr.js`). Sem dependências.

**Integração mínima de eventos**

```javascript
const { ValkyrClient, fnv1a64 } = require('valkyr');
const valkyr = new ValkyrClient({ baseUrl: 'http://127.0.0.1:7420', apiKey: 'change-me', matchId: 'my-game', onVerdict });
valkyr.start();
const id = fnv1a64(account);                   // BigInt; Steam ids work as they are
valkyr.frame(id, { x, y, z }, yaw, pitch, onGround, false);
valkyr.shot(id, { weapon: 1, yaw, pitch, target: otherId, bone: 'head', latencyMs: 40 });
```

**Agindo sobre vereditos**

```javascript
function onVerdict(v, ctx) {
  if (!ctx.enforce) return console.log('valkyr', v.player, v.action);
  if (v.action === 'kick' || v.action === 'ban') disconnect(String(v.player), 'Removed by the anti-cheat system');
}
```

## <img src="art/icons/platform-python.svg" width="20" height="20" alt=""> Python

<img src="art/icons/step-install.svg" width="20" height="20" alt=""> `sdk/python`

Copie `sdk/python/valkyr.py` para junto do servidor, ou `pip install ./sdk/python`.

**Integração mínima de eventos**

```python
from valkyr import ValkyrClient, fnv1a64

valkyr = ValkyrClient(base_url='http://127.0.0.1:7420', api_key='change-me', match_id='my-game', on_verdict=on_verdict)
valkyr.start()
pid = fnv1a64(account)
valkyr.frame(pid, {'x': x, 'y': y, 'z': z}, yaw, pitch, on_ground=True)
valkyr.shot(pid, weapon=1, yaw=yaw, pitch=pitch, target=other_id, bone='head', latency_ms=40)
```

**Agindo sobre vereditos**

```python
def on_verdict(v, ctx):
    # called on the worker thread: hand off to your game loop
    if ctx['enforce'] and v['action'] in ('kick', 'restrict', 'ban'):
        game_queue.put(('kick', v['player']))
```

## <img src="art/icons/platform-go.svg" width="20" height="20" alt=""> Go

<img src="art/icons/step-install.svg" width="20" height="20" alt=""> `sdk/go`

Adicione `replace dev.valkyr/sdk => ./sdk/go` ao go.mod e `go get dev.valkyr/sdk`.

**Integração mínima de eventos**

```go
c := valkyr.New(valkyr.Options{BaseURL: "http://127.0.0.1:7420", APIKey: "change-me", MatchID: "my-game", OnVerdict: onVerdict})
c.Start()
defer c.Stop()
id := valkyr.Fnv1a64(account)
c.Frame(id, valkyr.Vec3{X: x, Y: y, Z: z}, yaw, pitch, true, false)
```

**Agindo sobre vereditos**

```go
func onVerdict(v valkyr.Verdict, enforce bool) {
	if enforce && (v.Action == "kick" || v.Action == "ban") {
		kick(v.Player, "Removed by the anti-cheat system")
	}
}
```

## <img src="art/icons/platform-java.svg" width="20" height="20" alt=""> Java

<img src="art/icons/step-install.svg" width="20" height="20" alt=""> `sdk/java`

Inclua `sdk/java` no build Gradle (`srcDir`) ou copie `src/main/java`. Compatível com Java 8.

**Integração mínima de eventos**

```java
ValkyrConfig cfg = ValkyrConfig.load(Paths.get("valkyr.properties"));
Valkyr valkyr = new Valkyr(cfg, (v, enforce) -> onVerdict(v, enforce), System.out::println);
valkyr.start();
long id = Signing.fnv1a64(account);
valkyr.frame(id, x, y, z, yaw, pitch, onGround, false);
valkyr.shot(id, 1, yaw, pitch, targetId, "head", 40);
```

**Agindo sobre vereditos**

```java
void onVerdict(Valkyr.Verdict v, boolean enforce) {
    if (enforce && (v.action.equals("kick") || v.action.equals("ban"))) {
        runOnGameThread(() -> kick(v.player, "Removed by the anti-cheat system"));
    }
}
```

## <img src="art/icons/platform-csharp.svg" width="20" height="20" alt=""> .NET

<img src="art/icons/step-install.svg" width="20" height="20" alt=""> `sdk/dotnet`

Adicione `shared/csharp/Valkyr.cs` ao projeto (C# 7.3, de .NET Framework 4.x até .NET 8).

**Integração mínima de eventos**

```csharp
var cfg = ValkyrConfig.Load("valkyr.cfg");
var valkyr = new ValkyrClient(cfg, Console.WriteLine);
valkyr.OnVerdict += (v, enforce) => Handle(v, enforce);
valkyr.Start();
ulong id = Signing.Fnv1a64(account);
valkyr.Frame(id, x, y, z, yaw, pitch, onGround, false);
```

**Agindo sobre vereditos**

```csharp
void Handle(Verdict v, bool enforce)
{
    if (enforce && (v.Action == "kick" || v.Action == "ban")) gameThread.Post(() => Kick(v.Player));
}
```

## <img src="art/icons/platform-cpp.svg" width="20" height="20" alt=""> C ABI

<img src="art/icons/step-install.svg" width="20" height="20" alt=""> `../valkyr/crates/valkyr-ffi`

Linke `valkyr_ffi` do repositório principal (`crates/valkyr-ffi/include/valkyr.h`). Isto roda o motor de detecção dentro do processo do seu servidor em vez de chamar um servidor Valkyr.

**Integração mínima de eventos**

```c
ValkyrEngine *eng = valkyr_engine_new(NULL);          /* default config */
valkyr_engine_frame(eng, player_id, seq, client_ms, server_ms, x, y, z, yaw, pitch, on_ground, 0);
valkyr_engine_shot(eng, player_id, client_ms, server_ms, weapon, yaw, pitch, 1, target_id, bone, latency_ms);
```

**Agindo sobre vereditos**

```c
char *json = valkyr_engine_last_verdicts_json(eng);     /* JSON array of verdicts */
/* parse "action" and "player", act per your policy, then: */
valkyr_string_free(json);
valkyr_engine_free(eng);
```
