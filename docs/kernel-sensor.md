# Kernel sensor (tier 3)

Optional, off by default, opt in per player through the consent screen of
the companion app, removable in one click. The game policy decides whether
a game uses it (`kernel = "off" | "optional" | "required"`). It is armed
only while a protected game runs and disarms itself when the game exits.

All decisions live in `valkyr-sensor-proto`, a `no_std` crate unit tested
on every platform: which access rights are stripped, which drivers are
reported, the command format, the batch format and its signature. The
kernel crates are thin glue around it.

## Windows: `valkyr-guard-kmdf`

KMDF 1.33 non PnP driver written in Rust with `windows-drivers-rs`
(`wdk`, `wdk-sys`, `wdk-build`, `wdk-panic`). Demand start: the agent
service starts it when a protected game launches and stops it afterwards.

What it does while armed:

| Mechanism | API | Effect |
|---|---|---|
| Handle filter | `ObRegisterCallbacks`, process and thread types, create and duplicate | strips `PROCESS_VM_READ`, `PROCESS_VM_WRITE`, `PROCESS_VM_OPERATION`, `PROCESS_CREATE_THREAD`, `PROCESS_DUP_HANDLE`, `PROCESS_SUSPEND_RESUME`, and `THREAD_GET_CONTEXT`, `THREAD_SET_CONTEXT`, `THREAD_SUSPEND_RESUME`, from handles other processes open to the game; kernel handles, the game itself, System, protected processes light and the agent are left alone; each strip is reported |
| Remote threads | `PsSetCreateThreadNotifyRoutine` | reports threads created in the game by another process |
| Driver loads | `PsSetLoadImageNotifyRoutine` | reports kernel images that load unsigned (test signing) or match the known abused list |
| Game exit | `PsSetCreateProcessNotifyRoutineEx` | disarms when the protected process ends |
| Report channel | control device, 3 IOCTLs | Ed25519 signed batches pulled by the agent |

What it never does: hook or patch anything, touch PatchGuard protected
structures, hide itself or any process, read files, read game memory, or
use the network.

### IRQL

| Entry point | IRQL |
|---|---|
| `DriverEntry`, unload | `PASSIVE_LEVEL` |
| object pre operation callback | `PASSIVE_LEVEL` (documented `<= APC_LEVEL`) |
| process, thread, image notify routines | `PASSIVE_LEVEL` |
| I/O control (queue with passive execution level) | `PASSIVE_LEVEL` |
| shared state spin lock held | `DISPATCH_LEVEL` |

Each function states its IRQL in its doc comment. Code under the spin lock
only copies fixed size records.

### Memory

No pool allocation anywhere. The event ring (256 events), the batch scratch
buffer and the signing key live in the driver image's non paged data. When
the ring is full new events are dropped and counted; the count goes into
the next batch, so the server sees that something was lost.

### I/O validation

* The control device uses the SDDL from the studio identity
  (`D:P(A;;GA;;;SY)(A;;GA;;;BA)`): only SYSTEM and administrators.
* Buffered I/O only; the driver never touches user addresses.
* Unknown control codes fail with `STATUS_INVALID_DEVICE_REQUEST`.
* Input and output sizes are checked against the minimum and the maximum
  each operation needs.
* Commands are parsed by `valkyr_sensor_proto::command`, which checks the
  magic, version, operation, lengths and every field.
* The queue is sequential, so batches are signed outside the spin lock
  without extra synchronization.

### Build

Needs the WDK (with its headers and `Inf2Cat`), LLVM (for bindgen) and
`rc.exe`. CI does this in `.github/workflows/driver.yml` on
`windows-latest`.

```powershell
cd crates/valkyr-guard-kmdf
$env:VALKYR_DRIVER_IDENTITY = "path\to\your\identity.toml"   # default: the example
cargo build --release
./package.ps1 -Identity $env:VALKYR_DRIVER_IDENTITY -TestSign
```

The output folder holds `<service>.sys`, `<service>.inf`, `<service>.cat`
and, with `-TestSign`, the test certificate.

### Test signing on a test machine

Use a VM or a spare machine, never a daily machine.

```powershell
bcdedit /set testsigning on          # then reboot
Import-Certificate -FilePath valkyr-guard-test.cer -CertStoreLocation Cert:\LocalMachine\Root
Import-Certificate -FilePath valkyr-guard-test.cer -CertStoreLocation Cert:\LocalMachine\TrustedPublisher
rundll32.exe setupapi.dll,InstallHinfSection DefaultInstall.NTamd64 132 .\<service>.inf
sc.exe start <service>
```

The INF is a primitive driver INF, the same one the agent installs from.
Remove with `sc.exe stop <service>`, then the same command with
`DefaultUninstall.NTamd64`, then `bcdedit /set testsigning off`. Secure Boot must be off
for test signing. Release signing is in `sign-and-ship.md`.

## Linux: `valkyr-guard-ebpf`

Built with aya (`aya-ebpf` for the programs, `aya` in the agent).

| Program | Type | Effect |
|---|---|---|
| `ptrace_access_check` | BPF LSM | denies attach mode access (`PTRACE_ATTACH`, `PTRACE_SEIZE`, `process_vm_readv`, `process_vm_writev`, opening `/proc/<pid>/mem`) to the game from any process that is not the game or the agent; read mode checks used by `ps` and `top` pass |
| `sys_enter_ptrace` | tracepoint | reports attach attempts |
| `sys_enter_process_vm_readv`, `_writev` | tracepoint | reports cross process memory access |

The BPF LSM needs `lsm=...,bpf` on the kernel command line. Without it,
only the tracepoints load: the sensor reports but blocks nothing, and the
agent tells the server so (`blocking = false`).

The LSM program needs the offset of `task_struct.tgid`, which differs per
kernel. The agent reads it from `/sys/kernel/btf/vmlinux` with a small
BTF parser (`valkyr-agent/src/sensor/btf.rs`, unit tested) and writes it
to the `CONFIG` map; offset 0 means unknown and the LSM program allows.

Build (Linux only): nightly Rust with `rust-src`, `bpf-linker`, then
`cargo build --release` in `crates/valkyr-guard-ebpf`. The agent embeds
the object with `--features ebpf` and `VALKYR_EBPF_OBJECT`. CI:
`.github/workflows/ebpf.yml`.

## macOS

See `macos-endpoint-security.md`.

## Uninstall

The companion app's "Remove kernel sensor" button asks the agent to stop
the service and run the INF `DefaultUninstall` section (Windows), or unload
the programs (Linux). The consent record is cleared at the same time.
