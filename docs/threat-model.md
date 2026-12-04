# Threat model

What valkyr can and cannot stop, written for operators and players. A
cheat author reading this learns nothing they do not already know; an
operator who believes their anti cheat is stronger than it is makes worse
decisions.

## Principles

* The server decides. Only tier 1 can act against a player, and it acts on
  evidence it can explain. Client and kernel findings are capped hints.
* Anything running on the player's machine can be modified by its owner.
  Client side checks raise the cost of cheating; they do not make it
  impossible.
* The kernel tier exists to raise the bar further for players who accept
  it, not to make tier 1 unnecessary.

## Attackers and what catches them

| Attacker | Tier 2 user mode | Tier 3 kernel | Tier 1 server |
|---|---|---|---|
| Public user mode tool (Cheat Engine, ReClass, x64dbg) | likely: process, window, handle and debugger signals | likely: handle rights stripped, so the tool cannot read or write | yes, if the cheat changes behavior |
| Injected DLL (LoadLibrary, remote thread) | likely: new module, foreign or LoadLibrary thread | likely: remote thread report | yes |
| Manual mapped DLL | possible: unbacked executable memory, PE header, patterns | possible: remote thread report if one is created | yes |
| Hooks and patches in the game | likely: section hashes, prologues, import and export tables | no extra | yes |
| External ESP reading memory from another process | possible: handle holder (not on 24H2) | likely: read rights stripped | partly: ESP leaves fewer traces in telemetry |
| Kernel driver cheat (own driver, test signing) | weak: driver list, test signing visible | possible: driver load report | yes, if behavior changes |
| BYOVD: signed vulnerable driver loaded to get kernel access | possible: known driver list | possible: known driver list, at load time only | yes |
| Hypervisor cheat | no: VM hint only, low weight | no | yes, behavior only |
| DMA hardware (PCIe card reading memory) | no | no | yes, behavior only |
| Second machine, video capture, computer vision aimbot | no | no | yes, behavior only |
| Input devices that emulate a mouse | no | no | yes, behavior only |
| Account sharing, boosting, collusion | no | no | yes |

"Likely" means the default build catches the public versions; private
variants will evade any specific signal.

## Honest limits

* DMA and hypervisor cheats read memory without touching the OS the
  sensors watch. Nothing in tiers 2 or 3 sees them. Only server side
  analysis of play does, and only when the cheat changes how a player
  plays (aim, information use, reaction times).
* A kernel cheat that loads before the sensor, or through a vulnerable
  signed driver, runs at the same privilege as the sensor and can disable
  or blind it. The sensor does not hide or protect itself; that would need
  the same techniques as the cheats it looks for.
* Windows 11 24H2 hides kernel object addresses from user mode, which
  disables the user mode handle table scan. Tier 3 covers the same case
  by stripping rights instead.
* The report signing key of the kernel sensor is compiled into the driver
  binary. An attacker with kernel access can extract it and forge reports.
  The key authenticates the channel between driver and agent against user
  mode tampering only; the server treats kernel summaries as hints for the
  same reason. Each studio uses its own key, so one leaked key does not
  affect other games.
* The per session stream key of tier 2 lives in the game process. A cheat
  in the process can sign its own findings. The stream design makes
  dropping, replaying, reordering and freezing visible to the server, and
  the heartbeat challenge proves liveness; it cannot prove that the
  scanner reports the truth.
* Signature packs only catch what they list. Packs are signed and
  monotonic, so they cannot be rolled back, but a cheat that renames
  itself avoids the name entries.

## What is not a goal

* Hiding the anti cheat, encrypting its code, or virtualizing it.
* Scanning files on disk outside the game's own modules, screenshots,
  browser data, or anything not related to the game process.
* Running when no protected game runs.
