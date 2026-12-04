# valkyr from C

The C interface is `crates/valkyr-ffi/include/valkyr.h`, implemented by the
`valkyr-ffi` crate. Build the library:

```sh
cargo build -p valkyr-ffi --release
```

Artifacts in `target/release/`:

| Platform | Dynamic | Static |
|---|---|---|
| Windows (MSVC) | `valkyr_ffi.dll` + import library `valkyr_ffi.dll.lib` | `valkyr_ffi.lib` (plus the system libraries listed in `valkyr.h`) |
| Linux | `libvalkyr_ffi.so` | `libvalkyr_ffi.a` (plus `-lpthread -ldl -lm`) |
| macOS | `libvalkyr_ffi.dylib` | `libvalkyr_ffi.a` |

## Example

`example.c` creates an engine, feeds a player that moves at 20 m/s (a speed
hack), prints the first verdict as JSON and the player's trust, then frees
everything.

```sh
# Windows, from a "x64 Native Tools" prompt
cl /I ..\..\crates\valkyr-ffi\include example.c ..\..\target\release\valkyr_ffi.dll.lib
copy ..\..\target\release\valkyr_ffi.dll .
example.exe

# Linux
gcc -std=c99 -I../../crates/valkyr-ffi/include example.c \
    ../../target/release/libvalkyr_ffi.a -lpthread -ldl -lm -o example
./example
```

Status: compiled with MSVC (cl.exe 19.44, `/W4 /WX`) and run by
`cargo test -p valkyr-ffi --test c_examples`, which finds the compiler
through the `cc` crate and checks the output. On a machine without a C
compiler that test prints a note and passes. gcc and clang paths are
implemented in the test but were not run here.

## Rules that matter

* Every `char *` returned by the library is yours: release it with
  `valkyr_string_free`, never with `free`.
* `const char *` results (`valkyr_version`, `valkyr_last_error`) belong to
  the library.
* Handles are released with their `*_free` function, exactly once.
* One handle, one thread at a time.
* On failure, functions return a negative `VALKYR_ERR_*` code or NULL, and
  `valkyr_last_error()` explains why. Nothing aborts or unwinds into C.
* Units: meters, Y up, yaw 0 along +Z and 90 along +X, pitch positive up.
