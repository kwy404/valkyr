# Privacy: every signal

This page lists everything valkyr looks at, where it runs and whether it
leaves the computer. The companion app shows the same list in four
languages (`crates/valkyr-tray/i18n`), built from
`crates/valkyr-agent/src/privacy.rs`; a test fails if a scan signal family
has no row there.

Rules for every signal:

* Local names (module paths, process names, window classes, driver names)
  are compared on the computer. A match is sent as the id of the signed
  list entry (for example `cheat_engine`); anything else only as a hash
  salted per session, which cannot be joined across sessions.
* Window titles, file contents, key presses and screen contents are never
  read.
* Nothing runs when no protected game runs.
* The client never bans; the server decides with every finding capped.

## Tier 1: server

| Row | What | Sent |
|---|---|---|
| `server.gameplay` | positions, shots and actions the game already sends to play | already on the server |

## Tier 2: heartbeats (`valkyr-client`)

| Row | What | Sent |
|---|---|---|
| `heartbeat.keys` | per session random keys, not tied to the machine or account | yes |
| `heartbeat.build_hash` | hash of the game build | yes |
| `heartbeat.manifest_root` | one hash over the game's listed files | yes |
| `heartbeat.code_hash` | hash of the game code in memory | yes |
| `heartbeat.clock` | whether the game clock runs at normal speed | yes |
| `heartbeat.debug_signals` | debugger attached, breakpoints set, VM noted | yes |
| `heartbeat.modules` | count and salted hashes of unexpected libraries | yes, when the game enables it |
| `heartbeat.overlays` | salted title hash and four flags of windows over the game | yes, when the game enables it |

## Tier 2: real time scan (`valkyr-scan`)

| Row | Signals | What is sent |
|---|---|---|
| `scan.integrity` | `code_modified`, `rodata_modified`, `scanner_tampered`, `inline_hook`, `import_patched`, `export_patched` | which section, table or watched function changed, with byte counts |
| `scan.injection` | `unsigned_module`, `suspicious_module_path`, `manual_mapped_image`, `unbacked_executable`, `pattern_match`, `foreign_thread`, `loadlibrary_thread`, `preload` | counts and sizes; module names as salted hashes; pattern matches as pack ids |
| `scan.tools` | `known_tool`, `known_tool_window`, `known_driver`, `overlay`, `bpf_program` | the pack entry id of a match; overlay window style flags; count of BPF programs |
| `scan.access` | `memory_handle_holder`, `debugger_attached`, `hardware_breakpoint`, `unexpected_exception`, `tracer`, `proc_mem_writer`, `code_signature_invalid` | pack id or salted hash of the holder, the access rights, yes or no answers, counts |
| `scan.input` | `synthetic_input` | share of input events marked as injected; never keys or positions |
| `scan.environment` | `virtual_machine` | yes or no, lowest weight |
| `scan.liveness` | stream metadata, `pack_stale` | sequence number, client clock, pass count, pack version, dropped count |

## Tier 3: kernel sensor (opt in)

| Row | What | Sent |
|---|---|---|
| `kernel.counters` | how many access attempts were stripped or blocked, remote threads, risky driver loads | yes, numbers only |
| `kernel.process_ids` | process ids of programs that touched the game | no, shown locally |
| `kernel.name_hashes` | hashed program names, per session key | no, shown locally |

## Never collected

| Row | What |
|---|---|
| `never.files` | documents, downloads, other games, anything outside the game's folder |
| `never.identifiers` | serial numbers, MAC addresses, user names, email, location |
| `never.screens` | screenshots, key logging, browser history; the list of running programs is checked locally and never sent |

## Retention

Findings are stored by the game server under the operator's own retention
policy. On the computer valkyr keeps only the local history shown in the
companion app and the tier 3 consent record.
