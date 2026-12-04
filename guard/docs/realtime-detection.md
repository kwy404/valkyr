# Real time detection (tier 2, `valkyr-scan`)

`valkyr-scan` runs inside the game process next to `valkyr-client`. It
watches the process for tampering, injection and external tools, and
streams what it finds to the game server as signed, typed findings. It
never bans, kicks or blocks anything; the server weighs the findings with
everything else it knows (see `protection-tiers.md`).

Design rules:

* Pure logic (PE parsing, hook classification, pattern search, pack and
  stream formats, the scheduler) is separate from the OS probes and unit
  tested on every platform. `sys/` is the only module with `unsafe` code.
* Local names (module paths, process names, window classes) never leave
  the machine in clear text. A finding carries either a pack entry id
  (`cheat_engine`) or a salted hash subject (`h:<hex>`), salted per
  session so it cannot be joined across sessions.
* The tier 3 sensor, when armed, makes several of these signals stronger
  (handle stripping, remote thread reports, driver loads from the kernel)
  but tier 2 works without it.

## Schedule

| Pass | Base interval | What |
|---|---|---|
| baseline | once at start | module map, section hashes, import and export tables, prologues of watched exports |
| fast | 5 s | new modules and their trust, foreign threads, prologues, debug registers, exception count, debugger |
| deep | 30 s, 40 percent jitter | chunked section hashes (256 KiB chunks, 32 MiB budget, own module first then shuffled), import and export tables, unbacked executable memory and pack patterns, processes, handles, windows, drivers, input share, pack age, platform extras |

The jitter and the shuffled chunk order make it hard to restore patched
bytes just before a known check time.

## Signals

Every signal maps to a stable `valkyr_core` rule id `client.scan.<name>`.
Weight is the default when the pack gives none; the cap is the highest
severity the server accepts whatever the client claims.

| Signal | Rule | Weight | Cap | Platforms |
|---|---|---|---|---|
| Code section changed | `code_modified` | 0.5 | 0.6 | all |
| Read only data changed | `rodata_modified` | 0.4 | 0.6 | all |
| Scanner code changed | `scanner_tampered` | 0.5 | 0.6 | all |
| Inline hook on a watched export | `inline_hook` | 0.45 | 0.6 | Windows |
| Import table entry patched | `import_patched` | 0.45 | 0.6 | Windows |
| Export table entry patched | `export_patched` | 0.45 | 0.6 | Windows |
| Hardware breakpoint set | `hardware_breakpoint` | 0.4 | 0.6 | Windows |
| Unexpected exceptions (VEH tricks) | `unexpected_exception` | 0.2 | 0.35 | Windows |
| Unsigned module loaded | `unsigned_module` | 0.15 | 0.3 | Windows, macOS |
| Module from a temp or download folder | `suspicious_module_path` | 0.15 | 0.3 | all |
| PE image in memory not backed by a file | `manual_mapped_image` | 0.5 | 0.6 | Windows |
| Executable memory not backed by a file | `unbacked_executable` | 0.1 | 0.2 | all |
| Pack byte pattern found | `pattern_match` | 0.5 | 0.6 | all |
| Thread starting outside any module | `foreign_thread` | 0.35 | 0.6 | Windows |
| Thread starting at LoadLibrary | `loadlibrary_thread` | 0.5 | 0.6 | Windows |
| Other process holds a memory handle | `memory_handle_holder` | 0.2 | 0.35 | Windows, Linux |
| Known tool process running | `known_tool` | 0.5 | 0.6 | all |
| Known tool window | `known_tool_window` | 0.3 | 0.6 | Windows |
| Known abused driver loaded | `known_driver` | 0.5 | 0.6 | Windows, Linux |
| Debugger attached | `debugger_attached` | 0.4 | 0.6 | all |
| Transparent topmost overlay | `overlay` | 0.2 | 0.3 | Windows |
| Injected (synthetic) input share | `synthetic_input` | 0.3 | 0.6 | Windows (game feeds input) |
| Virtual machine hint | `virtual_machine` | 0.02 | 0.02 | Windows |
| Preload injection | `preload` | 0.15 | 0.3 | Linux, macOS |
| Tracer attached | `tracer` | 0.35 | 0.6 | Linux |
| Other process writes our memory file | `proc_mem_writer` | 0.45 | 0.6 | Linux |
| BPF programs loaded | `bpf_program` | 0.1 | 0.2 | Linux |
| Own code signature invalid | `code_signature_invalid` | 0.35 | 0.6 | macOS |
| Signature pack out of date | `pack_stale` | 0.05 | 0.05 | all |

Many players run a VM, an overlay (Discord, Steam), a macro tool or a
remapper for good reasons. Those signals have low caps on purpose and are
meant to add context, not to accuse.

## Signature packs

Packs list known tools (process names, window classes), abused drivers,
benign handle holders (csrss, lsass, Steam), byte patterns and the exports
whose prologues are watched. See `crates/valkyr-scan/packs/example-pack.json`.

Wire format:

```
"VKPK" | format u8 = 1 | version u64 LE | body length u32 LE | JSON body | Ed25519 signature (64)
signature over "valkyr-scan-pack-v1\0" + header + body
```

`Pack::open` checks the signature against the pinned studio keys, the
format, the entry limits and every id; `Pack::is_expired` tells the
scanner when to report `pack_stale`. `PackSlot` only accepts a strictly newer version,
so an old pack cannot be replayed to remove an entry. Packs are delivered
by the game's own update channel; the scanner does no network I/O.

## Finding stream

```
client                                      server
FindingStream::new(session)                 
hello(pack_version, pack_digest) ---------> StreamVerifier::open(hello, session)
                <--------- heartbeat challenge nonce (remember_nonce)
on_challenge(nonce)
seal(findings, passes) -- Envelope -------> ingest(envelope, player, now)
                                            tick(player, now) every few seconds
```

Each batch body carries `seq`, the SHA-256 of the previous body, the echo
of a recent server nonce, the client clock, the pass counter, the pack
version and the number of findings dropped by the 128 per batch limit. It
is signed with a per session Ed25519 key announced in the signed hello.

The verifier rejects a bad signature, a wrong session, a replayed or out of
order `seq`, a broken chain, an unknown nonce, an oversize body and too
many findings. `tick` raises flags when batches stop arriving (silent),
when the client clock runs at under half speed (frozen, a suspended
scanner), when the pass counter stops moving (stalled) and when findings
were dropped. Findings are turned into `valkyr_core` flags with the
severity capped per signal.

## Integration

```rust
use valkyr_scan::{Scanner, ScanPolicy, FindingStream, sys::SystemProbes};

let mut probes = SystemProbes::new();
let mut scanner = Scanner::new(ScanPolicy::default(), pack, session_salt);
let mut stream = FindingStream::new(&session_id)?;
send(stream.hello(pack_version, pack_digest));
let first = scanner.baseline(&mut probes);
send(stream.seal(first, scanner.passes()));
loop {
    // from the game's own tick or a low priority thread
    if let Some(findings) = scanner.poll(&mut probes, now_ms()) {
        send(stream.seal(findings, scanner.passes()));
    }
}
```

Server side, one `StreamVerifier` per session, fed from the same
connection as the heartbeats.

## Known limits

* Everything here runs at the same privilege as the cheat it looks for. A
  kernel, hypervisor or DMA cheat can hide from all of it; see
  `threat-model.md`.
* The system handle table scan returns nothing when the OS hides kernel
  object addresses from user mode (Windows 11 24H2 without the debug
  privilege). The signal is then simply absent, not negative.
* Modules in the system directory are treated as System trust without a
  per file signature check, because most are catalog signed and checking
  every catalog is slow. A cheat dropped there needs administrator rights.
* JIT games (scripting engines, .NET) produce unbacked executable memory;
  set `ScanPolicy::jit`. Games with an exception based anti tamper layer
  should set `exception_min = None`.
* APC injection is not visible from user mode; the kernel sensor reports
  the thread it ends up running on only when it creates one.
* Linux and macOS support is best effort and has fewer signals.
