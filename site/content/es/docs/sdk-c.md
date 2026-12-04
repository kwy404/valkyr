---
title: C
description: La ABI de C de valkyr: valkyr.h, cómo compilar la biblioteca, las llamadas del motor y de la sesión de cliente, el manejo de errores y la memoria.
---

La interfaz de C es `crates/valkyr-ffi/include/valkyr.h`, implementada por el crate `valkyr-ffi`. Es la base de los bindings de C++, C# y Godot, y de cualquier lenguaje con FFI de C.

## Compilar la biblioteca

```sh
cargo build -p valkyr-ffi --release
```

| Plataforma | Dinámica | Estática |
|---|---|---|
| Windows (MSVC) | `valkyr_ffi.dll` y `valkyr_ffi.dll.lib` | `valkyr_ffi.lib` más las bibliotecas del sistema listadas en `valkyr.h` |
| Linux | `libvalkyr_ffi.so` | `libvalkyr_ffi.a` más `-lpthread -ldl -lm` |
| macOS | `libvalkyr_ffi.dylib` | `libvalkyr_ffi.a` |

Los archivos comprimidos y los instaladores de cada versión ya contienen la biblioteca y el encabezado.

## Ejemplo

Un servidor dedicado alimenta a un jugador que se mueve a 20 m/s y muestra el primer veredicto y la confianza del jugador:

@include bindings/c/example.c lines=23-94 title=example.c lang=c

La suite de pruebas compila y ejecuta este archivo (`cargo test -p valkyr-ffi --test c_examples`).

## Reglas de la ABI

- **Los errores nunca provocan un cierre.** Las funciones devuelven `NULL` o un código negativo `VALKYR_ERR_*`; `valkyr_last_error()` da el mensaje para el hilo que llama.
- **Las cadenas que recibes, las liberas tú** con `valkyr_string_free`. Las cadenas que pasas solo se toman prestadas durante la llamada.
- **Los handles no son seguros entre hilos.** Usa un motor por hilo o protégelo con tu propio lock.
- **Versión de la ABI.** Compara `valkyr_abi_version()` con `VALKYR_ABI_VERSION` al iniciar, como hace el ejemplo.

## Puntos de entrada principales

| Función | Propósito |
|---|---|
| `valkyr_engine_new`, `valkyr_engine_free` | Crear un motor a partir de una configuración JSON (o `NULL` para los valores por defecto) y liberarlo. |
| `valkyr_engine_set_world_json` | Colliders para la línea de visión. |
| `valkyr_engine_frame`, `valkyr_engine_shot` | Rutas rápidas para los dos eventos más frecuentes. |
| `valkyr_engine_ingest_json` | Cualquier evento en JSON. |
| `valkyr_engine_last_verdicts_json` | Veredictos de la última llamada. |
| `valkyr_engine_trust`, `valkyr_engine_trust_json`, `valkyr_engine_evidence_json` | Confianza y evidencia de un jugador. |
| `valkyr_engine_cull_json`, `valkyr_cull_json` | Qué entidades se le pueden enviar a un observador. |
| `valkyr_engine_recording_start`, `valkyr_engine_recording_take_json` | Grabar una partida para repetirla. |
| `valkyr_client_*` | La sesión de cliente de [valkyr-client](doc:client-sdk). |
| `valkyr_manifest_*` | Construir y verificar el manifiesto de archivos. |
