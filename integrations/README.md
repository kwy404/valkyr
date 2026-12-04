# Integrations

Server side bridges that stream game state from a game server to a
valkyr-server (HTTP API v1) and apply the actions it queues.

**Server side only.** Every integration here runs on the operator's own
game server (a community, private or self hosted server, or a custom game's
own server code). None of them runs on players' machines, injects into or
reads the memory of a game client, or interacts with, replaces or works
around any game's own anti-cheat. Server operators must follow the rules
each game or platform sets for server operators and custom content.

| Game or platform | Folder | Language | Status |
|---|---|---|---|
| Any engine with a C ABI | `../bindings/c`, `../bindings/cpp` | C, C++17 | compiled and tested (MSVC, run by `cargo test -p valkyr-ffi`) |
| Unity, .NET | `../bindings/csharp` | C# | `Valkyr.cs` compiled and tested (.NET Framework 4.8.1 smoke test); Unity example untested |
| Godot 4 | `../bindings/godot` | GDScript | untested example |
| Counter-Strike 2 (CounterStrikeSharp) | `cs2-counterstrikesharp` | C# (.NET 8) | untested example (unit conversion compiled and tested) |
| Minecraft (Paper) | `minecraft-paper` | Java 21 | untested example (not compiled) |
| Rust (Oxide/uMod) | `rust-oxide` | C# | untested example |
| Garry's Mod | `garrysmod` | Lua | untested example |
| FiveM | `fivem` | Lua | untested example |
| Dota 2 custom games | `dota2-custom-games` | Lua (VScript) | untested example; custom games only, not regular matchmaking |
| Anything with HTTP | `http-bridge` | any | protocol description and curl examples |

"Untested example" means the code was written against the documented APIs
of the platform but has not been compiled or run against the real game
server. Expect to adjust API names; each README lists the ones to verify.

## Common conventions

* valkyr units: meters, Y up, yaw 0 along +Z and 90 along +X, pitch
  positive up. Each README documents the conversion for its game.
* Player ids are unsigned 64 bit integers (SteamID64, account ids, or a
  fold of the platform's stable id).
* Events are batched; actions are polled from `GET /v1/actions` and applied
  on the game's main thread.
* valkyr suggests actions; kicks are applied automatically only for the
  action names you list, and nothing bans permanently unless you
  configure it.

## Trademarks

Names of games and platforms belong to their owners and are used only to
describe compatibility; valkyr is not affiliated with or endorsed by them.
