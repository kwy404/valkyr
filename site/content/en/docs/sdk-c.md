---
title: C
description: The valkyr C ABI: valkyr.h, building the library, the engine and client session calls, error handling and memory ownership.
---

The C interface is `crates/valkyr-ffi/include/valkyr.h`, implemented by the `valkyr-ffi` crate. It is the base of the C++, C# and Godot bindings, and of any language with a C FFI.

## Build the library

```sh
cargo build -p valkyr-ffi --release
```

| Platform | Dynamic | Static |
|---|---|---|
| Windows (MSVC) | `valkyr_ffi.dll` and `valkyr_ffi.dll.lib` | `valkyr_ffi.lib` plus the system libraries listed in `valkyr.h` |
| Linux | `libvalkyr_ffi.so` | `libvalkyr_ffi.a` plus `-lpthread -ldl -lm` |
| macOS | `libvalkyr_ffi.dylib` | `libvalkyr_ffi.a` |

The release archives and installers already contain the library and the header.

## Example

A dedicated server feeds a player moving at 20 m/s, prints the first verdict and the player's trust:

@include bindings/c/example.c lines=23-94 title=example.c lang=c

The test suite compiles and runs this file (`cargo test -p valkyr-ffi --test c_examples`).

## Rules of the ABI

- **Errors never crash.** Functions return `NULL` or a negative `VALKYR_ERR_*` code; `valkyr_last_error()` gives the message for the calling thread.
- **Strings you get, you free** with `valkyr_string_free`. Strings you pass are borrowed for the call only.
- **Handles are not thread safe.** Use one engine per thread, or guard it with your own lock.
- **ABI version.** Compare `valkyr_abi_version()` with `VALKYR_ABI_VERSION` at start, as the example does.

## Main entry points

| Function | Purpose |
|---|---|
| `valkyr_engine_new`, `valkyr_engine_free` | Create an engine from JSON config (or `NULL` for defaults) and free it. |
| `valkyr_engine_set_world_json` | Colliders for line of sight. |
| `valkyr_engine_frame`, `valkyr_engine_shot` | Fast paths for the two most frequent events. |
| `valkyr_engine_ingest_json` | Any event as JSON. |
| `valkyr_engine_last_verdicts_json` | Verdicts of the last call. |
| `valkyr_engine_trust`, `valkyr_engine_trust_json`, `valkyr_engine_evidence_json` | Trust and evidence of a player. |
| `valkyr_engine_cull_json`, `valkyr_cull_json` | Which entities a viewer may be sent. |
| `valkyr_engine_recording_start`, `valkyr_engine_recording_take_json` | Record a match for replay. |
| `valkyr_client_*` | The client session of [valkyr-client](doc:client-sdk). |
| `valkyr_manifest_*` | Build and verify the file manifest. |
