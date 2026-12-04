# valkyr guard

Client side and kernel side layers of the valkyr anti cheat: protection
tiers, real time user mode detection, the local agent, the tray companion
app and the optional kernel sensors for Windows and Linux. The crates are
laid out to merge into the main valkyr repository (see `MERGE.md`).

| Crate | What |
|---|---|
| `valkyr-tiers` | game policy, player consent, admission, server side tier gate |
| `valkyr-scan` | tier 2 real time detection, signed packs, signed finding stream and its server verifier |
| `valkyr-agent` | local service: arms the kernel sensor, verifies its batches, serves the companion app |
| `valkyr-ipc` | authenticated local channel between agent and companion app |
| `valkyr-tray` | tray companion app: status, history, privacy, tier 3 consent (en, pt, es, ja) |
| `valkyr-sensor-proto` | `no_std` decisions and wire formats shared by the kernel sensors and the agent |
| `valkyr-driver-identity` | per studio driver identity: render the INF, check the release key |
| `valkyr-guard-kmdf` | Windows KMDF kernel sensor (WDK build) |
| `valkyr-guard-ebpf` | Linux eBPF sensor (nightly and bpf-linker) |

Documents:

* `docs/protection-tiers.md`: the three tiers and the game policy
* `docs/realtime-detection.md`: tier 2 signals, packs and the stream
* `docs/kernel-sensor.md`: tier 3 on Windows and Linux
* `docs/macos-endpoint-security.md`: tier 3 on macOS (design)
* `docs/threat-model.md`: what is and is not caught, including DMA and hypervisors
* `docs/privacy.md`: every signal and whether it leaves the computer
* `docs/sign-and-ship.md`: how a studio signs and ships its own driver and app
* `docs/companion-app.md`: the tray app and its stack

The project publishes source and unsigned builds only.

Build and test (needs the main valkyr repository checked out next to this
one as `../valkyr`):

```sh
cargo test --workspace
```
