/*
 * valkyr.h - C interface of valkyr, the open anti-cheat library.
 *
 * Version 0.1.1, ABI version 1. Licensed under MIT OR Apache-2.0.
 *
 * Link against the valkyr_ffi library built by `cargo build -p valkyr-ffi`:
 *
 *   Windows (MSVC): valkyr_ffi.dll + import library valkyr_ffi.dll.lib, or
 *                   the static valkyr_ffi.lib (then also link bcrypt.lib,
 *                   advapi32.lib, kernel32.lib, user32.lib, ntdll.lib,
 *                   userenv.lib, ws2_32.lib, dbghelp.lib and use /MD;
 *                   `cargo rustc -p valkyr-ffi --lib --crate-type staticlib
 *                   -- --print native-static-libs` prints the exact list).
 *   Linux:          libvalkyr_ffi.so, or libvalkyr_ffi.a with -lpthread -ldl -lm.
 *   macOS:          libvalkyr_ffi.dylib, or libvalkyr_ffi.a.
 *
 * The header is plain C (C89 style comments, C99 <stdint.h> types) and can
 * be included from C++ as well.
 *
 * ---------------------------------------------------------------------------
 * Conventions
 * ---------------------------------------------------------------------------
 *
 * Coordinates: meters, Y up. Yaw in degrees around Y, 0 looks along +Z and
 * 90 along +X. Pitch in degrees, positive looks up. Convert from your engine
 * before calling (see bindings/cpp/README.md for Unreal and
 * bindings/csharp/README.md for Unity).
 *
 * Handles: ValkyrEngine, ValkyrClient, ValkyrProtectedI64 and
 * ValkyrProtectedF64 are opaque. Create them with the *_new function and
 * release them with the matching *_free function exactly once. *_free
 * accepts NULL. A handle must not be used by two threads at the same time;
 * different handles are independent.
 *
 * Strings in: every `const char *` argument is a NUL terminated UTF-8
 * string, borrowed for the duration of the call only. Arguments documented
 * as "may be NULL" accept NULL; any other NULL is an error.
 *
 * Strings out: every `char *` result is allocated by the library, owned by
 * the caller and must be released with valkyr_string_free (never with
 * free()). `const char *` results are owned by the library: do not free.
 *
 * JSON: complex values use the same JSON shapes as the Rust types and the
 * valkyr-server HTTP API, for example an event:
 *   {"type":"frame","player":7,"seq":1,"client_time_ms":0,
 *    "server_time_ms":30,"position":{"x":0,"y":0,"z":0},"yaw":0,"pitch":0,
 *    "on_ground":true,"jump":false}
 *
 * Errors: functions returning int32_t return VALKYR_OK (0) or a value >= 0
 * on success and a negative VALKYR_ERR_* code on failure. Functions
 * returning a pointer return NULL on failure. In both cases
 * valkyr_last_error() gives a message for the calling thread. A panic
 * inside the library is caught and reported as VALKYR_ERR_PANIC; it never
 * unwinds into the caller.
 */

#ifndef VALKYR_H
#define VALKYR_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* ABI version of this header; compare with valkyr_abi_version(). */
#define VALKYR_ABI_VERSION 1

/* Status codes. */
#define VALKYR_OK 0
#define VALKYR_ERR_NULL (-1)     /* a required pointer argument was NULL */
#define VALKYR_ERR_UTF8 (-2)     /* a string argument was not valid UTF-8 */
#define VALKYR_ERR_JSON (-3)     /* JSON did not parse or had the wrong shape */
#define VALKYR_ERR_PANIC (-4)    /* internal panic caught; discard the handle */
#define VALKYR_ERR_TAMPERED (-5) /* protected value modified outside the library */
#define VALKYR_ERR_STATE (-6)    /* call not valid in the current state */
#define VALKYR_ERR_IO (-7)       /* file system or OS call failed */
#define VALKYR_ERR_ARG (-8)      /* numeric argument out of range */

/* Actions chosen by the trust policy (valkyr_engine_trust). */
#define VALKYR_ACTION_NONE 0
#define VALKYR_ACTION_LOG 1
#define VALKYR_ACTION_REVIEW 2
#define VALKYR_ACTION_SHADOW_QUEUE 3
#define VALKYR_ACTION_KICK 4
#define VALKYR_ACTION_RESTRICT 5
#define VALKYR_ACTION_BAN 6 /* only when the game configures it */

/* Bone codes for valkyr_engine_shot. */
#define VALKYR_BONE_NONE (-1)
#define VALKYR_BONE_HEAD 0
#define VALKYR_BONE_BODY 1
#define VALKYR_BONE_LIMB 2

/* Probe results (valkyr_debugger_present). */
#define VALKYR_PROBE_DETECTED 1
#define VALKYR_PROBE_CLEAR 0
#define VALKYR_PROBE_UNSUPPORTED (-1)

/* Opaque handles. */
typedef struct ValkyrEngine ValkyrEngine;
typedef struct ValkyrClient ValkyrClient;
typedef struct ValkyrProtectedI64 ValkyrProtectedI64;
typedef struct ValkyrProtectedF64 ValkyrProtectedF64;

/* ===========================================================================
 * Library
 * ======================================================================== */

/* Library version, for example "0.1.0". Static string: do not free. */
const char *valkyr_version(void);

/* ABI version of the loaded library (VALKYR_ABI_VERSION it was built with). */
int32_t valkyr_abi_version(void);

/*
 * Message of the last failed call on the calling thread, or NULL when the
 * last call succeeded. Owned by the library, valid until the next valkyr
 * call on the same thread. Do not free.
 */
const char *valkyr_last_error(void);

/* Frees a string returned by the library. NULL is ignored. */
void valkyr_string_free(char *s);

/* ===========================================================================
 * Engine (server side detection, one per match)
 * ======================================================================== */

/*
 * Creates an engine. config_json is a JSON Config object (missing fields
 * take defaults) and may be NULL for the default configuration.
 * Returns NULL on error.
 */
ValkyrEngine *valkyr_engine_new(const char *config_json);

/* Frees an engine. NULL is ignored. */
void valkyr_engine_free(ValkyrEngine *engine);

/*
 * Replaces the level geometry with a JSON World:
 *   {"colliders":[{"min":{"x":0,"y":0,"z":0},"max":{"x":1,"y":3,"z":1}}],
 *    "occluders":[],"floor_y":0.0}
 * Returns VALKYR_OK or an error code.
 */
int32_t valkyr_engine_set_world_json(ValkyrEngine *engine, const char *world_json);

/*
 * Ingests one JSON event object or a JSON array of events. Returns the
 * verdicts as a JSON array (empty "[]" when nothing fired); free with
 * valkyr_string_free. The verdicts are also kept for
 * valkyr_engine_last_verdicts_json. Returns NULL on error.
 */
char *valkyr_engine_ingest_json(ValkyrEngine *engine, const char *event_json);

/*
 * Fast path for one frame event without JSON. Times are milliseconds on the
 * client and server clocks; on_ground and jump are booleans (0 is false).
 * Returns the number of flags raised (>= 0) or a negative error code. The
 * verdicts are kept for valkyr_engine_last_verdicts_json.
 */
int32_t valkyr_engine_frame(ValkyrEngine *engine, uint64_t player, uint64_t seq,
                            uint64_t client_ms, uint64_t server_ms, double x,
                            double y, double z, double yaw, double pitch,
                            int32_t on_ground, int32_t jump);

/*
 * Fast path for one shot event without JSON. weapon is matched against the
 * combat config; target is used only when has_target is non zero; bone is
 * a VALKYR_BONE_* code; latency_ms is the shooter's one way latency as
 * measured by the server. Returns the number of flags raised (>= 0) or a
 * negative error code (VALKYR_ERR_ARG for an unknown bone code).
 */
int32_t valkyr_engine_shot(ValkyrEngine *engine, uint64_t player,
                           uint64_t client_ms, uint64_t server_ms,
                           uint32_t weapon, double yaw, double pitch,
                           int32_t has_target, uint64_t target, int32_t bone,
                           uint32_t latency_ms);

/*
 * Verdicts of the last ingest call (ingest_json, frame or shot) as a JSON
 * array. Free with valkyr_string_free. NULL on error.
 */
char *valkyr_engine_last_verdicts_json(ValkyrEngine *engine);

/*
 * Standing of a player at server time now_ms. probability receives the
 * posterior probability of cheating (0..1), trust the trust score (0..100,
 * 100 fully trusted), action a VALKYR_ACTION_* code. Each out pointer may
 * be NULL. Returns VALKYR_OK or an error code.
 */
int32_t valkyr_engine_trust(ValkyrEngine *engine, uint64_t player,
                            uint64_t now_ms, double *probability,
                            double *trust, int32_t *action);

/* Full TrustReport of a player as JSON. Free with valkyr_string_free. */
char *valkyr_engine_trust_json(ValkyrEngine *engine, uint64_t player,
                               uint64_t now_ms);

/*
 * EvidenceBundle of a player as JSON, for review or appeal. replay_ref is
 * an optional reference to a replay file and may be NULL. Free with
 * valkyr_string_free.
 */
char *valkyr_engine_evidence_json(ValkyrEngine *engine, uint64_t player,
                                  uint64_t now_ms, const char *replay_ref);

/*
 * Per player reports produced by the last match_end event, as a JSON array.
 * Free with valkyr_string_free.
 */
char *valkyr_engine_match_reports_json(ValkyrEngine *engine);

/* Starts recording every ingested event (restarts if already recording). */
int32_t valkyr_engine_recording_start(ValkyrEngine *engine);

/*
 * Stops recording and returns the Recording as JSON (replayable to the same
 * verdicts). NULL with VALKYR_ERR_STATE in valkyr_last_error when no
 * recording was started. Free with valkyr_string_free.
 */
char *valkyr_engine_recording_take_json(ValkyrEngine *engine);

/*
 * Visibility culling with the engine's world and visibility config. Same
 * inputs and output as valkyr_cull_json without the world argument.
 */
char *valkyr_engine_cull_json(ValkyrEngine *engine, const char *viewer_json,
                              const char *entities_json);

/*
 * Stateless visibility culling with default parameters: decides per entity
 * what the viewer may receive, so hidden enemies are never sent and a
 * wallhack has nothing to show.
 *   world_json:    World object, may be NULL (empty world)
 *   viewer_json:   {"position":{...},"velocity":{...},"yaw":0,"pitch":0}
 *   entities_json: [{"id":1,"position":{...},"velocity":{...},
 *                    "sound_radius":null}, ...]
 * Returns [{"id":1,"relevance":"visible"|"audible"|"hidden"}, ...] in input
 * order. Free with valkyr_string_free.
 */
char *valkyr_cull_json(const char *world_json, const char *viewer_json,
                       const char *entities_json);

/* ===========================================================================
 * Client session (runs inside the game client; signals are hints only)
 * ======================================================================== */

/*
 * Creates a client session. config_json may be NULL for defaults, or:
 *   {"build_hash":"<64 hex>","manifest_root":"<64 hex>","rotate_every":0,
 *    "code_hash":true,
 *    "signals":{"debugger":true,"hardware_breakpoints":true,"timing":true,
 *               "hypervisor":true,"preload_env":true,"code_drift":true,
 *               "module_allow_list":null,"overlay_window":null}}
 * module_allow_list (array of names or path prefixes) and overlay_window
 * (window handle as integer) are opt in and off when null.
 * seed may be NULL (key from the OS random generator) or point to 32 bytes
 * (fixed key, for tests only). Returns NULL on error.
 */
ValkyrClient *valkyr_client_new(const char *config_json, const uint8_t *seed);

/* Frees a client session. NULL is ignored. */
void valkyr_client_free(ValkyrClient *client);

/* Hello message to send to the server first, as JSON. Free the result. */
char *valkyr_client_hello_json(ValkyrClient *client);

/*
 * Records a Challenge received from the server (JSON). The next heartbeat
 * answers it. Returns VALKYR_OK or an error code.
 */
int32_t valkyr_client_handle_challenge_json(ValkyrClient *client,
                                            const char *challenge_json);

/*
 * Collects the enabled signals and returns a signed Heartbeat answering the
 * pending challenge, as JSON. NULL with VALKYR_ERR_STATE when no challenge
 * is pending (one heartbeat per challenge). Free with valkyr_string_free.
 */
char *valkyr_client_heartbeat_json(ValkyrClient *client);

/* Updates the manifest root (64 hex digits) sent in later heartbeats. */
int32_t valkyr_client_set_manifest_root(ValkyrClient *client,
                                        const char *root_hex);

/* ===========================================================================
 * Integrity manifest (only the files the game lists are read)
 * ======================================================================== */

/*
 * Builds a Manifest for the files in files_json (JSON array of paths
 * relative to root_dir) and returns it as JSON. Free with
 * valkyr_string_free. NULL on error (VALKYR_ERR_IO when a file is missing).
 */
char *valkyr_manifest_build_json(const char *root_dir, const char *files_json);

/*
 * Root hash of a manifest JSON as 64 lowercase hex digits (the value for
 * the client config manifest_root). Free with valkyr_string_free.
 */
char *valkyr_manifest_root_hash(const char *manifest_json);

/*
 * Compares a manifest JSON with the files under root_dir. Returns a JSON
 * array of mismatches ("[]" when everything matches), each with "kind"
 * (missing, unreadable, invalid_path, size_changed, hash_changed) and
 * "path". Free with valkyr_string_free.
 */
char *valkyr_manifest_verify_json(const char *manifest_json,
                                  const char *root_dir);

/* ===========================================================================
 * Protected values (raise the cost of casual memory editing)
 * ======================================================================== */

/* Creates a protected 64 bit integer. NULL only on internal failure. */
ValkyrProtectedI64 *valkyr_protected_i64_new(int64_t value);

/*
 * Reads the value into *out. Returns VALKYR_OK, or VALKYR_ERR_TAMPERED
 * (leaving *out unchanged) when the stored encodings disagree.
 */
int32_t valkyr_protected_i64_get(ValkyrProtectedI64 *p, int64_t *out);

/* Stores a new value with fresh keys. */
int32_t valkyr_protected_i64_set(ValkyrProtectedI64 *p, int64_t value);

/* Frees a protected integer. NULL is ignored. */
void valkyr_protected_i64_free(ValkyrProtectedI64 *p);

/* Creates a protected double. NULL only on internal failure. */
ValkyrProtectedF64 *valkyr_protected_f64_new(double value);

/* Reads the value into *out. VALKYR_OK or VALKYR_ERR_TAMPERED. */
int32_t valkyr_protected_f64_get(ValkyrProtectedF64 *p, double *out);

/* Stores a new value with fresh keys. */
int32_t valkyr_protected_f64_set(ValkyrProtectedF64 *p, double value);

/* Frees a protected double. NULL is ignored. */
void valkyr_protected_f64_free(ValkyrProtectedF64 *p);

/* ===========================================================================
 * Probes (own process only; hints, never verdicts)
 * ======================================================================== */

/* Whether a debugger is attached to this process: VALKYR_PROBE_* code. */
int32_t valkyr_debugger_present(void);

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* VALKYR_H */
