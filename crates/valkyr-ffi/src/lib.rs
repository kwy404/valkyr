//! # valkyr-ffi
//!
//! A C ABI over `valkyr-core` (server side detection) and `valkyr-client`
//! (client helpers), for engines written in C, C++, C# or anything else
//! that can call C functions. The matching header is `include/valkyr.h`.
//!
//! Design:
//!
//! * Opaque handles (`ValkyrEngine`, `ValkyrClient`, `ValkyrProtectedI64`,
//!   `ValkyrProtectedF64`) created by a `*_new` function and released by
//!   the matching `*_free` function.
//! * Complex values travel as UTF-8 JSON strings, in the same shapes as the
//!   Rust types serialize to (and as the HTTP server uses), so the ABI stays
//!   small and engine agnostic. Hot paths (`valkyr_engine_frame`,
//!   `valkyr_engine_shot`) take plain numbers instead.
//! * Errors: functions return a negative `VALKYR_ERR_*` code or a NULL
//!   pointer, and `valkyr_last_error` gives a message for the calling
//!   thread.
//! * No panic crosses the boundary: every entry point runs inside
//!   `catch_unwind` and turns a panic into `VALKYR_ERR_PANIC`.
//!
//! Ownership rules:
//!
//! * Strings passed in are borrowed for the duration of the call only.
//! * `char *` results are owned by the caller and must be released with
//!   `valkyr_string_free` (never with `free`).
//! * `const char *` results (`valkyr_version`, `valkyr_last_error`) are
//!   owned by the library and must not be freed.
//! * A handle must not be used by two threads at the same time. Different
//!   handles are independent.
//!
//! All `unsafe` code of this crate lives in a few private helpers that
//! turn caller supplied pointers into references; each carries a SAFETY
//! comment that refers to the contract above.

#![deny(missing_docs)]
#![deny(unsafe_op_in_unsafe_fn)]

use serde_json::Value;
use std::cell::RefCell;
use std::ffi::{c_char, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;
use valkyr_client::{
    ClientConfig, ClientSession, Hex32, Manifest, Protected, SignalCollector, SignalConfig,
};
use valkyr_core::visibility::{cull, CullConfig, Entity, Relevance, Viewer};
use valkyr_core::{Action, Bone, Config, Engine, Event, Frame, Shot, Vec3, Verdict, World};

/// Success.
pub const VALKYR_OK: i32 = 0;
/// A required pointer argument was NULL.
pub const VALKYR_ERR_NULL: i32 = -1;
/// A string argument was not valid UTF-8.
pub const VALKYR_ERR_UTF8: i32 = -2;
/// A JSON argument did not parse or had the wrong shape.
pub const VALKYR_ERR_JSON: i32 = -3;
/// A panic was caught inside the library. The handle may be inconsistent;
/// free it and create a new one.
pub const VALKYR_ERR_PANIC: i32 = -4;
/// A protected value was modified outside the library.
pub const VALKYR_ERR_TAMPERED: i32 = -5;
/// The call is not valid in the current state (for example a heartbeat
/// without a pending challenge, or taking a recording that was not started).
pub const VALKYR_ERR_STATE: i32 = -6;
/// A file system or operating system call failed.
pub const VALKYR_ERR_IO: i32 = -7;
/// A numeric argument was out of range.
pub const VALKYR_ERR_ARG: i32 = -8;

/// Version of the C ABI described by `valkyr.h`. Bumped on any breaking
/// change of a signature or of a JSON shape.
pub const VALKYR_ABI_VERSION: i32 = 1;

struct FfiError {
    code: i32,
    message: String,
}

type FfiResult<T> = Result<T, FfiError>;

fn fail(code: i32, message: impl Into<String>) -> FfiError {
    FfiError {
        code,
        message: message.into(),
    }
}

thread_local! {
    static LAST_ERROR: RefCell<Option<CString>> = const { RefCell::new(None) };
}

fn set_error(message: &str) {
    let clean: String = message.chars().filter(|c| *c != '\0').collect();
    let c = CString::new(clean).unwrap_or_default();
    LAST_ERROR.with(|e| *e.borrow_mut() = Some(c));
}

fn clear_error() {
    LAST_ERROR.with(|e| *e.borrow_mut() = None);
}

fn panic_message(p: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = p.downcast_ref::<&str>() {
        format!("internal panic: {s}")
    } else if let Some(s) = p.downcast_ref::<String>() {
        format!("internal panic: {s}")
    } else {
        "internal panic".to_string()
    }
}

/// Runs `f`, catching panics. On error the message is stored for
/// `valkyr_last_error` and `on_fail` is returned.
fn guard<T>(on_fail: T, f: impl FnOnce() -> FfiResult<T>) -> T {
    clear_error();
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(Ok(v)) => v,
        Ok(Err(e)) => {
            set_error(&e.message);
            on_fail
        }
        Err(p) => {
            set_error(&panic_message(p.as_ref()));
            on_fail
        }
    }
}

/// Like [`guard`] for functions that return a status code: the error code
/// itself is returned on failure.
fn guard_code(f: impl FnOnce() -> FfiResult<i32>) -> i32 {
    clear_error();
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(Ok(v)) => v,
        Ok(Err(e)) => {
            set_error(&e.message);
            e.code
        }
        Err(p) => {
            set_error(&panic_message(p.as_ref()));
            VALKYR_ERR_PANIC
        }
    }
}

/// Borrows a C string argument as `&str`.
fn arg_str<'a>(p: *const c_char, name: &str) -> FfiResult<&'a str> {
    if p.is_null() {
        return Err(fail(VALKYR_ERR_NULL, format!("{name} is NULL")));
    }
    // SAFETY: the public functions require every non NULL `const char *`
    // argument to point to a NUL terminated string that stays valid and
    // unmodified for the duration of the call. The returned borrow does
    // not outlive the call.
    let c = unsafe { CStr::from_ptr(p) };
    c.to_str()
        .map_err(|_| fail(VALKYR_ERR_UTF8, format!("{name} is not valid UTF-8")))
}

/// Like [`arg_str`] but NULL maps to `None`.
fn arg_opt_str<'a>(p: *const c_char, name: &str) -> FfiResult<Option<&'a str>> {
    if p.is_null() {
        Ok(None)
    } else {
        arg_str(p, name).map(Some)
    }
}

/// Borrows a handle created by one of the `*_new` functions.
fn arg_handle<'a, T>(p: *mut T, name: &str) -> FfiResult<&'a mut T> {
    if p.is_null() {
        return Err(fail(VALKYR_ERR_NULL, format!("{name} is NULL")));
    }
    // SAFETY: the public functions require handle arguments to come from
    // the matching `*_new` function (Box::into_raw), not to be freed yet,
    // and not to be used by another thread during the call, so the pointer
    // is valid, aligned and uniquely borrowed for the call.
    Ok(unsafe { &mut *p })
}

/// Releases a handle created with `Box::into_raw`. NULL is ignored.
fn free_handle<T>(p: *mut T) {
    if !p.is_null() {
        // SAFETY: the `*_free` functions require a pointer returned by the
        // matching `*_new` function that was not freed before; it was made
        // by Box::into_raw of a Box<T>, so rebuilding the Box is sound.
        drop(unsafe { Box::from_raw(p) });
    }
}

fn into_handle<T>(v: T) -> *mut T {
    Box::into_raw(Box::new(v))
}

fn out_string(s: String) -> FfiResult<*mut c_char> {
    CString::new(s)
        .map(CString::into_raw)
        .map_err(|_| fail(VALKYR_ERR_ARG, "result contains a NUL byte"))
}

fn to_json<T: serde::Serialize + ?Sized>(v: &T) -> FfiResult<*mut c_char> {
    let s = serde_json::to_string(v).map_err(|e| fail(VALKYR_ERR_JSON, e.to_string()))?;
    out_string(s)
}

fn parse<T: serde::de::DeserializeOwned>(s: &str, what: &str) -> FfiResult<T> {
    serde_json::from_str(s).map_err(|e| fail(VALKYR_ERR_JSON, format!("{what}: {e}")))
}

fn action_code(a: Action) -> i32 {
    match a {
        Action::None => 0,
        Action::Log => 1,
        Action::Review => 2,
        Action::ShadowQueue => 3,
        Action::Kick => 4,
        Action::Restrict => 5,
        Action::Ban => 6,
    }
}

fn count_flags(v: &[Verdict]) -> i32 {
    let n: usize = v.iter().map(|v| v.flags.len()).sum();
    i32::try_from(n).unwrap_or(i32::MAX)
}

// ---------------------------------------------------------------------------
// Library
// ---------------------------------------------------------------------------

static VERSION_C: &str = concat!(env!("CARGO_PKG_VERSION"), "\0");

/// Library version as a static NUL terminated string, for example
/// `"0.1.0"`. Owned by the library: do not free.
#[no_mangle]
pub extern "C" fn valkyr_version() -> *const c_char {
    VERSION_C.as_ptr().cast()
}

/// Version of the C ABI ([`VALKYR_ABI_VERSION`]). Compare it with the
/// `VALKYR_ABI_VERSION` macro of the header the program was compiled with.
#[no_mangle]
pub extern "C" fn valkyr_abi_version() -> i32 {
    VALKYR_ABI_VERSION
}

/// Message of the last failed call on the calling thread, or NULL when the
/// last call succeeded. Owned by the library and valid until the next
/// valkyr call on the same thread: copy it if you need to keep it.
#[no_mangle]
pub extern "C" fn valkyr_last_error() -> *const c_char {
    LAST_ERROR.with(|e| match e.borrow().as_ref() {
        Some(c) => c.as_ptr(),
        None => ptr::null(),
    })
}

/// Frees a string returned by this library. NULL is ignored.
///
/// # Safety
///
/// `s` must be NULL or a `char *` returned by a valkyr function that was
/// not freed before.
#[no_mangle]
pub unsafe extern "C" fn valkyr_string_free(s: *mut c_char) {
    if s.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: per the contract above `s` came from CString::into_raw in
        // `out_string` and was not freed, so CString::from_raw is sound.
        drop(unsafe { CString::from_raw(s) });
    }));
}

// ---------------------------------------------------------------------------
// Engine
// ---------------------------------------------------------------------------

/// Opaque detection engine handle (one per match).
pub struct ValkyrEngine {
    engine: Engine,
    last: Vec<Verdict>,
}

/// Creates an engine. `config_json` is a JSON `Config` object (missing
/// fields take defaults) or NULL for the default configuration. Returns
/// NULL on error.
///
/// # Safety
///
/// `config_json` must be NULL or a valid NUL terminated string.
#[no_mangle]
pub unsafe extern "C" fn valkyr_engine_new(config_json: *const c_char) -> *mut ValkyrEngine {
    guard(ptr::null_mut(), || {
        let config = match arg_opt_str(config_json, "config_json")? {
            Some(s) => Config::from_json(s).map_err(|e| fail(VALKYR_ERR_JSON, e.to_string()))?,
            None => Config::default(),
        };
        Ok(into_handle(ValkyrEngine {
            engine: Engine::new(config),
            last: Vec::new(),
        }))
    })
}

/// Frees an engine. NULL is ignored.
///
/// # Safety
///
/// `engine` must be NULL or a handle from `valkyr_engine_new` not freed
/// before and not in use by another thread.
#[no_mangle]
pub unsafe extern "C" fn valkyr_engine_free(engine: *mut ValkyrEngine) {
    let _ = catch_unwind(AssertUnwindSafe(|| free_handle(engine)));
}

/// Replaces the level geometry with a JSON `World`.
///
/// # Safety
///
/// `engine` must be a live engine handle; `world_json` a valid string.
#[no_mangle]
pub unsafe extern "C" fn valkyr_engine_set_world_json(
    engine: *mut ValkyrEngine,
    world_json: *const c_char,
) -> i32 {
    guard_code(|| {
        let h = arg_handle(engine, "engine")?;
        let world: World = parse(arg_str(world_json, "world_json")?, "world_json")?;
        h.engine.set_world(world);
        Ok(VALKYR_OK)
    })
}

/// Ingests one JSON `Event` object or a JSON array of events and returns
/// the verdicts as a JSON array (empty when nothing fired). The verdicts
/// are also kept for `valkyr_engine_last_verdicts_json`. Free the result
/// with `valkyr_string_free`. Returns NULL on error.
///
/// # Safety
///
/// `engine` must be a live engine handle; `event_json` a valid string.
#[no_mangle]
pub unsafe extern "C" fn valkyr_engine_ingest_json(
    engine: *mut ValkyrEngine,
    event_json: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let h = arg_handle(engine, "engine")?;
        let s = arg_str(event_json, "event_json")?;
        let value: Value = parse(s, "event_json")?;
        let events: Vec<Event> = if value.is_array() {
            serde_json::from_value(value)
        } else {
            serde_json::from_value(value).map(|e| vec![e])
        }
        .map_err(|e| fail(VALKYR_ERR_JSON, format!("event_json: {e}")))?;
        let verdicts = h.engine.ingest_all(events.iter());
        h.last = verdicts;
        to_json(&h.last)
    })
}

/// Fast path for one `frame` event without JSON. Returns the number of
/// flags raised (0 or more) or a negative error code. The verdicts are
/// kept for `valkyr_engine_last_verdicts_json`. `on_ground` and `jump` are
/// booleans (0 false, anything else true).
///
/// # Safety
///
/// `engine` must be a live engine handle.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn valkyr_engine_frame(
    engine: *mut ValkyrEngine,
    player: u64,
    seq: u64,
    client_ms: u64,
    server_ms: u64,
    x: f64,
    y: f64,
    z: f64,
    yaw: f64,
    pitch: f64,
    on_ground: i32,
    jump: i32,
) -> i32 {
    guard_code(|| {
        let h = arg_handle(engine, "engine")?;
        let ev = Event::Frame(Frame {
            player,
            seq,
            client_time_ms: client_ms,
            server_time_ms: server_ms,
            position: Vec3::new(x, y, z),
            yaw,
            pitch,
            on_ground: on_ground != 0,
            jump: jump != 0,
        });
        h.last = h.engine.ingest(&ev);
        Ok(count_flags(&h.last))
    })
}

/// Bone code: no bone reported.
pub const VALKYR_BONE_NONE: i32 = -1;
/// Bone code: head.
pub const VALKYR_BONE_HEAD: i32 = 0;
/// Bone code: torso.
pub const VALKYR_BONE_BODY: i32 = 1;
/// Bone code: arms and legs.
pub const VALKYR_BONE_LIMB: i32 = 2;

/// Fast path for one `shot` event without JSON. `has_target` selects
/// whether `target` is used; `bone` is one of the `VALKYR_BONE_*` codes.
/// Returns the number of flags raised or a negative error code.
///
/// # Safety
///
/// `engine` must be a live engine handle.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn valkyr_engine_shot(
    engine: *mut ValkyrEngine,
    player: u64,
    client_ms: u64,
    server_ms: u64,
    weapon: u32,
    yaw: f64,
    pitch: f64,
    has_target: i32,
    target: u64,
    bone: i32,
    latency_ms: u32,
) -> i32 {
    guard_code(|| {
        let h = arg_handle(engine, "engine")?;
        let bone = match bone {
            VALKYR_BONE_NONE => None,
            VALKYR_BONE_HEAD => Some(Bone::Head),
            VALKYR_BONE_BODY => Some(Bone::Body),
            VALKYR_BONE_LIMB => Some(Bone::Limb),
            other => return Err(fail(VALKYR_ERR_ARG, format!("unknown bone code {other}"))),
        };
        let ev = Event::Shot(Shot {
            player,
            server_time_ms: server_ms,
            client_time_ms: client_ms,
            weapon,
            yaw,
            pitch,
            target: (has_target != 0).then_some(target),
            bone,
            latency_ms,
        });
        h.last = h.engine.ingest(&ev);
        Ok(count_flags(&h.last))
    })
}

/// Verdicts of the last ingest call on this engine as a JSON array. Free
/// with `valkyr_string_free`. Returns NULL on error.
///
/// # Safety
///
/// `engine` must be a live engine handle.
#[no_mangle]
pub unsafe extern "C" fn valkyr_engine_last_verdicts_json(
    engine: *mut ValkyrEngine,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let h = arg_handle(engine, "engine")?;
        to_json(&h.last)
    })
}

/// Action code: nothing to do.
pub const VALKYR_ACTION_NONE: i32 = 0;
/// Action code: keep the evidence only.
pub const VALKYR_ACTION_LOG: i32 = 1;
/// Action code: queue for review.
pub const VALKYR_ACTION_REVIEW: i32 = 2;
/// Action code: shadow queue.
pub const VALKYR_ACTION_SHADOW_QUEUE: i32 = 3;
/// Action code: kick from the match.
pub const VALKYR_ACTION_KICK: i32 = 4;
/// Action code: temporary restriction.
pub const VALKYR_ACTION_RESTRICT: i32 = 5;
/// Action code: permanent ban (only when the game configures it).
pub const VALKYR_ACTION_BAN: i32 = 6;

/// Current standing of a player at server time `now_ms`. Each out pointer
/// may be NULL when the value is not needed. `action` receives one of the
/// `VALKYR_ACTION_*` codes.
///
/// # Safety
///
/// `engine` must be a live engine handle; each non NULL out pointer must
/// be valid for one write.
#[no_mangle]
pub unsafe extern "C" fn valkyr_engine_trust(
    engine: *mut ValkyrEngine,
    player: u64,
    now_ms: u64,
    probability: *mut f64,
    trust: *mut f64,
    action: *mut i32,
) -> i32 {
    guard_code(|| {
        let h = arg_handle(engine, "engine")?;
        let r = h.engine.trust(player, now_ms);
        write_out(probability, r.probability);
        write_out(trust, r.trust);
        write_out(action, action_code(r.action));
        Ok(VALKYR_OK)
    })
}

fn write_out<T>(p: *mut T, v: T) {
    if !p.is_null() {
        // SAFETY: callers pass out pointers that are NULL or valid for one
        // write of T (documented on each public function); NULL was
        // excluded above.
        unsafe { p.write(v) };
    }
}

/// Full `TrustReport` of a player as JSON. Free with `valkyr_string_free`.
///
/// # Safety
///
/// `engine` must be a live engine handle.
#[no_mangle]
pub unsafe extern "C" fn valkyr_engine_trust_json(
    engine: *mut ValkyrEngine,
    player: u64,
    now_ms: u64,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let h = arg_handle(engine, "engine")?;
        to_json(&h.engine.trust(player, now_ms))
    })
}

/// `EvidenceBundle` of a player as JSON, for review or appeal.
/// `replay_ref` is an optional reference to a replay file (may be NULL).
/// Free with `valkyr_string_free`.
///
/// # Safety
///
/// `engine` must be a live engine handle; `replay_ref` NULL or a valid
/// string.
#[no_mangle]
pub unsafe extern "C" fn valkyr_engine_evidence_json(
    engine: *mut ValkyrEngine,
    player: u64,
    now_ms: u64,
    replay_ref: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let h = arg_handle(engine, "engine")?;
        let r = arg_opt_str(replay_ref, "replay_ref")?.map(str::to_string);
        to_json(&h.engine.evidence(player, now_ms, r))
    })
}

/// Per player reports produced by the last `match_end` event, as a JSON
/// array. Free with `valkyr_string_free`.
///
/// # Safety
///
/// `engine` must be a live engine handle.
#[no_mangle]
pub unsafe extern "C" fn valkyr_engine_match_reports_json(
    engine: *mut ValkyrEngine,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let h = arg_handle(engine, "engine")?;
        to_json(h.engine.match_reports())
    })
}

/// Starts recording every ingested event (restarts if already recording).
///
/// # Safety
///
/// `engine` must be a live engine handle.
#[no_mangle]
pub unsafe extern "C" fn valkyr_engine_recording_start(engine: *mut ValkyrEngine) -> i32 {
    guard_code(|| {
        arg_handle(engine, "engine")?.engine.start_recording();
        Ok(VALKYR_OK)
    })
}

/// Stops recording and returns the `Recording` as JSON. Returns NULL with
/// a `VALKYR_ERR_STATE` message when no recording was started. Free with
/// `valkyr_string_free`.
///
/// # Safety
///
/// `engine` must be a live engine handle.
#[no_mangle]
pub unsafe extern "C" fn valkyr_engine_recording_take_json(
    engine: *mut ValkyrEngine,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let h = arg_handle(engine, "engine")?;
        let rec = h
            .engine
            .take_recording()
            .ok_or_else(|| fail(VALKYR_ERR_STATE, "no recording in progress"))?;
        out_string(rec.to_json())
    })
}

fn cull_impl(
    world: &World,
    cfg: &CullConfig,
    viewer: &str,
    entities: &str,
) -> FfiResult<*mut c_char> {
    let viewer: Viewer = parse(viewer, "viewer_json")?;
    let entities: Vec<Entity> = parse(entities, "entities_json")?;
    let out: Vec<Value> = cull(world, cfg, &viewer, &entities)
        .into_iter()
        .map(|(id, r)| {
            let r = match r {
                Relevance::Visible => "visible",
                Relevance::Audible => "audible",
                Relevance::Hidden => "hidden",
            };
            serde_json::json!({ "id": id, "relevance": r })
        })
        .collect();
    to_json(&out)
}

/// Visibility culling with the engine's world and `visibility` config.
/// Same inputs and output as `valkyr_cull_json` without the world.
///
/// # Safety
///
/// `engine` must be a live engine handle; both strings valid.
#[no_mangle]
pub unsafe extern "C" fn valkyr_engine_cull_json(
    engine: *mut ValkyrEngine,
    viewer_json: *const c_char,
    entities_json: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let h = arg_handle(engine, "engine")?;
        let v = arg_str(viewer_json, "viewer_json")?;
        let e = arg_str(entities_json, "entities_json")?;
        cull_impl(h.engine.world(), &h.engine.config().visibility, v, e)
    })
}

/// Stateless visibility culling with the default culling parameters.
/// `world_json` is a `World` (NULL for an empty world), `viewer_json` a
/// `Viewer` object and `entities_json` an array of `Entity` objects.
/// Returns `[{"id":1,"relevance":"visible"|"audible"|"hidden"},...]` in
/// input order. Free with `valkyr_string_free`.
///
/// # Safety
///
/// `world_json` must be NULL or a valid string; the others valid strings.
#[no_mangle]
pub unsafe extern "C" fn valkyr_cull_json(
    world_json: *const c_char,
    viewer_json: *const c_char,
    entities_json: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let world: World = match arg_opt_str(world_json, "world_json")? {
            Some(s) => parse(s, "world_json")?,
            None => World::default(),
        };
        let v = arg_str(viewer_json, "viewer_json")?;
        let e = arg_str(entities_json, "entities_json")?;
        cull_impl(&world, &CullConfig::default(), v, e)
    })
}

// ---------------------------------------------------------------------------
// Client session
// ---------------------------------------------------------------------------

/// Opaque client session handle: session key, challenge state and the
/// signal collector.
pub struct ValkyrClient {
    session: ClientSession,
    collector: SignalCollector,
    send_code_hash: bool,
}

fn hex32_field(v: &Value, key: &str) -> FfiResult<Hex32> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(Hex32([0; 32])),
        Some(Value::String(s)) => s
            .parse()
            .map_err(|_| fail(VALKYR_ERR_JSON, format!("{key}: expected 64 hex digits"))),
        Some(_) => Err(fail(VALKYR_ERR_JSON, format!("{key}: expected a string"))),
    }
}

fn bool_field(v: &Value, key: &str, default: bool) -> FfiResult<bool> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(fail(VALKYR_ERR_JSON, format!("{key}: expected a boolean"))),
    }
}

fn signal_config(v: Option<&Value>) -> FfiResult<SignalConfig> {
    let mut c = SignalConfig::default();
    let Some(v) = v.filter(|v| !v.is_null()) else {
        return Ok(c);
    };
    if !v.is_object() {
        return Err(fail(VALKYR_ERR_JSON, "signals: expected an object"));
    }
    c.debugger = bool_field(v, "debugger", c.debugger)?;
    c.hardware_breakpoints = bool_field(v, "hardware_breakpoints", c.hardware_breakpoints)?;
    c.timing = bool_field(v, "timing", c.timing)?;
    c.hypervisor = bool_field(v, "hypervisor", c.hypervisor)?;
    c.preload_env = bool_field(v, "preload_env", c.preload_env)?;
    c.code_drift = bool_field(v, "code_drift", c.code_drift)?;
    if let Some(list) = v.get("module_allow_list").filter(|l| !l.is_null()) {
        let list: Vec<String> = serde_json::from_value(list.clone())
            .map_err(|e| fail(VALKYR_ERR_JSON, format!("module_allow_list: {e}")))?;
        c.module_allow_list = Some(list);
    }
    if let Some(w) = v.get("overlay_window").filter(|w| !w.is_null()) {
        let w = w
            .as_i64()
            .and_then(|w| isize::try_from(w).ok())
            .ok_or_else(|| fail(VALKYR_ERR_JSON, "overlay_window: expected an integer"))?;
        c.overlay_window = Some(w);
    }
    Ok(c)
}

/// Creates a client session. `config_json` (NULL for defaults) is an
/// object with optional fields `build_hash` and `manifest_root` (64 hex
/// digits each, default all zero), `rotate_every` (integer, default 0),
/// `code_hash` (boolean, default true: send the hash of the game's own
/// code section) and `signals` (object with booleans `debugger`,
/// `hardware_breakpoints`, `timing`, `hypervisor`, `preload_env`,
/// `code_drift`, plus the opt in `module_allow_list` (array of strings)
/// and `overlay_window` (window handle as integer)). `seed` is NULL for a
/// key from the OS random generator, or 32 bytes for a fixed key (tests
/// only). Returns NULL on error.
///
/// # Safety
///
/// `config_json` must be NULL or a valid string; `seed` NULL or valid for
/// reading 32 bytes.
#[no_mangle]
pub unsafe extern "C" fn valkyr_client_new(
    config_json: *const c_char,
    seed: *const u8,
) -> *mut ValkyrClient {
    guard(ptr::null_mut(), || {
        let v: Value = match arg_opt_str(config_json, "config_json")? {
            Some(s) => parse(s, "config_json")?,
            None => Value::Object(Default::default()),
        };
        if !v.is_object() {
            return Err(fail(VALKYR_ERR_JSON, "config_json: expected an object"));
        }
        let rotate_every = match v.get("rotate_every") {
            None | Some(Value::Null) => 0,
            Some(r) => r
                .as_u64()
                .ok_or_else(|| fail(VALKYR_ERR_JSON, "rotate_every: expected an integer"))?,
        };
        let config = ClientConfig {
            build_hash: hex32_field(&v, "build_hash")?,
            manifest_root: hex32_field(&v, "manifest_root")?,
            rotate_every,
        };
        let signals = signal_config(v.get("signals"))?;
        let send_code_hash = bool_field(&v, "code_hash", true)?;
        let session = if seed.is_null() {
            ClientSession::new(config)
                .map_err(|e| fail(VALKYR_ERR_IO, format!("random generator: {e}")))?
        } else {
            let mut s = [0u8; 32];
            // SAFETY: the caller guarantees a non NULL `seed` is valid for
            // reading 32 bytes; `s` is a distinct local buffer.
            unsafe { ptr::copy_nonoverlapping(seed, s.as_mut_ptr(), 32) };
            ClientSession::from_seed(s, config)
        };
        Ok(into_handle(ValkyrClient {
            session,
            collector: SignalCollector::new(signals),
            send_code_hash,
        }))
    })
}

/// Frees a client session. NULL is ignored.
///
/// # Safety
///
/// `client` must be NULL or a handle from `valkyr_client_new` not freed
/// before and not in use by another thread.
#[no_mangle]
pub unsafe extern "C" fn valkyr_client_free(client: *mut ValkyrClient) {
    let _ = catch_unwind(AssertUnwindSafe(|| free_handle(client)));
}

/// The `Hello` message to send to the server first, as JSON. Free with
/// `valkyr_string_free`.
///
/// # Safety
///
/// `client` must be a live client handle.
#[no_mangle]
pub unsafe extern "C" fn valkyr_client_hello_json(client: *mut ValkyrClient) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let h = arg_handle(client, "client")?;
        to_json(&h.session.hello())
    })
}

/// Records a `Challenge` received from the server (JSON). The next
/// heartbeat answers it. Also feeds the server time to the clock check.
///
/// # Safety
///
/// `client` must be a live client handle; `challenge_json` a valid string.
#[no_mangle]
pub unsafe extern "C" fn valkyr_client_handle_challenge_json(
    client: *mut ValkyrClient,
    challenge_json: *const c_char,
) -> i32 {
    guard_code(|| {
        let h = arg_handle(client, "client")?;
        let c: valkyr_client::Challenge =
            parse(arg_str(challenge_json, "challenge_json")?, "challenge_json")?;
        h.session.handle_challenge(&c);
        h.collector
            .clock_mut()
            .observe_server_time(c.server_time_ms);
        Ok(VALKYR_OK)
    })
}

/// Collects the enabled signals and returns a signed `Heartbeat` answering
/// the pending challenge, as JSON. Returns NULL with `VALKYR_ERR_STATE`
/// when no challenge is pending (each challenge allows one heartbeat).
/// Free with `valkyr_string_free`.
///
/// # Safety
///
/// `client` must be a live client handle.
#[no_mangle]
pub unsafe extern "C" fn valkyr_client_heartbeat_json(client: *mut ValkyrClient) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let h = arg_handle(client, "client")?;
        let signals = h.collector.collect();
        let code = if h.send_code_hash {
            valkyr_client::integrity::code_hash()
        } else {
            None
        };
        let hb = h
            .session
            .heartbeat(signals, code)
            .map_err(|e| fail(VALKYR_ERR_STATE, e.to_string()))?;
        to_json(&hb)
    })
}

/// Updates the manifest root (64 hex digits) sent in later heartbeats.
///
/// # Safety
///
/// `client` must be a live client handle; `root_hex` a valid string.
#[no_mangle]
pub unsafe extern "C" fn valkyr_client_set_manifest_root(
    client: *mut ValkyrClient,
    root_hex: *const c_char,
) -> i32 {
    guard_code(|| {
        let h = arg_handle(client, "client")?;
        let root: Hex32 = arg_str(root_hex, "root_hex")?
            .parse()
            .map_err(|_| fail(VALKYR_ERR_ARG, "root_hex: expected 64 hex digits"))?;
        h.session.set_manifest_root(root);
        Ok(VALKYR_OK)
    })
}

// ---------------------------------------------------------------------------
// Integrity manifest
// ---------------------------------------------------------------------------

/// Builds a `Manifest` (JSON) for the files listed in `files_json` (a JSON
/// array of paths relative to `root_dir`). Only the listed files are read.
/// Free with `valkyr_string_free`. Returns NULL on error.
///
/// # Safety
///
/// Both arguments must be valid strings.
#[no_mangle]
pub unsafe extern "C" fn valkyr_manifest_build_json(
    root_dir: *const c_char,
    files_json: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let root = arg_str(root_dir, "root_dir")?;
        let files: Vec<String> = parse(arg_str(files_json, "files_json")?, "files_json")?;
        let m = Manifest::build(root, &files).map_err(|e| fail(VALKYR_ERR_IO, e.to_string()))?;
        out_string(m.to_json())
    })
}

/// Root hash of a manifest (JSON) as 64 lowercase hex digits, the value to
/// put in the client config `manifest_root`. Free with
/// `valkyr_string_free`.
///
/// # Safety
///
/// `manifest_json` must be a valid string.
#[no_mangle]
pub unsafe extern "C" fn valkyr_manifest_root_hash(manifest_json: *const c_char) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let s = arg_str(manifest_json, "manifest_json")?;
        let m = Manifest::from_json(s).map_err(|e| fail(VALKYR_ERR_JSON, e.to_string()))?;
        out_string(m.root_hash().to_hex())
    })
}

/// Compares a manifest (JSON) with the files under `root_dir`. Returns a
/// JSON array of mismatches (empty when everything matches), each an
/// object with `kind` (`missing`, `unreadable`, `invalid_path`,
/// `size_changed`, `hash_changed`) and `path`. Free with
/// `valkyr_string_free`.
///
/// # Safety
///
/// Both arguments must be valid strings.
#[no_mangle]
pub unsafe extern "C" fn valkyr_manifest_verify_json(
    manifest_json: *const c_char,
    root_dir: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let s = arg_str(manifest_json, "manifest_json")?;
        let root = arg_str(root_dir, "root_dir")?;
        let m = Manifest::from_json(s).map_err(|e| fail(VALKYR_ERR_JSON, e.to_string()))?;
        to_json(&m.verify(root))
    })
}

// ---------------------------------------------------------------------------
// Protected values
// ---------------------------------------------------------------------------

/// Opaque protected 64 bit integer (stored in two encodings with a
/// checksum; casual memory editing is detected on read).
pub struct ValkyrProtectedI64(Protected<i64>);

/// Opaque protected double.
pub struct ValkyrProtectedF64(Protected<f64>);

/// Creates a protected integer. Returns NULL only on internal failure.
#[no_mangle]
pub extern "C" fn valkyr_protected_i64_new(value: i64) -> *mut ValkyrProtectedI64 {
    guard(ptr::null_mut(), || {
        Ok(into_handle(ValkyrProtectedI64(Protected::new(value))))
    })
}

/// Reads a protected integer into `*out`. Returns `VALKYR_OK`, or
/// `VALKYR_ERR_TAMPERED` (and leaves `*out` unchanged) when the stored
/// encodings disagree.
///
/// # Safety
///
/// `p` must be a live handle; `out` valid for one write.
#[no_mangle]
pub unsafe extern "C" fn valkyr_protected_i64_get(
    p: *mut ValkyrProtectedI64,
    out: *mut i64,
) -> i32 {
    guard_code(|| {
        let h = arg_handle(p, "p")?;
        if out.is_null() {
            return Err(fail(VALKYR_ERR_NULL, "out is NULL"));
        }
        let v =
            h.0.get()
                .map_err(|_| fail(VALKYR_ERR_TAMPERED, "protected value was tampered with"))?;
        write_out(out, v);
        Ok(VALKYR_OK)
    })
}

/// Stores a new value (with fresh keys).
///
/// # Safety
///
/// `p` must be a live handle.
#[no_mangle]
pub unsafe extern "C" fn valkyr_protected_i64_set(p: *mut ValkyrProtectedI64, value: i64) -> i32 {
    guard_code(|| {
        arg_handle(p, "p")?.0.set(value);
        Ok(VALKYR_OK)
    })
}

/// Frees a protected integer. NULL is ignored.
///
/// # Safety
///
/// `p` must be NULL or a live handle from `valkyr_protected_i64_new`.
#[no_mangle]
pub unsafe extern "C" fn valkyr_protected_i64_free(p: *mut ValkyrProtectedI64) {
    let _ = catch_unwind(AssertUnwindSafe(|| free_handle(p)));
}

/// Creates a protected double. Returns NULL only on internal failure.
#[no_mangle]
pub extern "C" fn valkyr_protected_f64_new(value: f64) -> *mut ValkyrProtectedF64 {
    guard(ptr::null_mut(), || {
        Ok(into_handle(ValkyrProtectedF64(Protected::new(value))))
    })
}

/// Reads a protected double into `*out`. Returns `VALKYR_OK` or
/// `VALKYR_ERR_TAMPERED`.
///
/// # Safety
///
/// `p` must be a live handle; `out` valid for one write.
#[no_mangle]
pub unsafe extern "C" fn valkyr_protected_f64_get(
    p: *mut ValkyrProtectedF64,
    out: *mut f64,
) -> i32 {
    guard_code(|| {
        let h = arg_handle(p, "p")?;
        if out.is_null() {
            return Err(fail(VALKYR_ERR_NULL, "out is NULL"));
        }
        let v =
            h.0.get()
                .map_err(|_| fail(VALKYR_ERR_TAMPERED, "protected value was tampered with"))?;
        write_out(out, v);
        Ok(VALKYR_OK)
    })
}

/// Stores a new value (with fresh keys).
///
/// # Safety
///
/// `p` must be a live handle.
#[no_mangle]
pub unsafe extern "C" fn valkyr_protected_f64_set(p: *mut ValkyrProtectedF64, value: f64) -> i32 {
    guard_code(|| {
        arg_handle(p, "p")?.0.set(value);
        Ok(VALKYR_OK)
    })
}

/// Frees a protected double. NULL is ignored.
///
/// # Safety
///
/// `p` must be NULL or a live handle from `valkyr_protected_f64_new`.
#[no_mangle]
pub unsafe extern "C" fn valkyr_protected_f64_free(p: *mut ValkyrProtectedF64) {
    let _ = catch_unwind(AssertUnwindSafe(|| free_handle(p)));
}

// ---------------------------------------------------------------------------
// Probes
// ---------------------------------------------------------------------------

/// Probe result: the condition was found.
pub const VALKYR_PROBE_DETECTED: i32 = 1;
/// Probe result: the probe ran and found nothing.
pub const VALKYR_PROBE_CLEAR: i32 = 0;
/// Probe result: not available on this platform.
pub const VALKYR_PROBE_UNSUPPORTED: i32 = -1;

/// Whether a debugger is attached to the current (game) process. Returns
/// one of the `VALKYR_PROBE_*` codes. A hint only, never a verdict.
#[no_mangle]
pub extern "C" fn valkyr_debugger_present() -> i32 {
    guard(VALKYR_PROBE_UNSUPPORTED, || {
        Ok(match valkyr_sys::debugger_present() {
            valkyr_sys::Probe::Detected => VALKYR_PROBE_DETECTED,
            valkyr_sys::Probe::Clear => VALKYR_PROBE_CLEAR,
            valkyr_sys::Probe::Unsupported => VALKYR_PROBE_UNSUPPORTED,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn take(s: *mut c_char) -> String {
        assert!(!s.is_null(), "unexpected NULL: {:?}", last_error());
        // SAFETY: test only; `s` is a live string returned by the library.
        let out = unsafe { CStr::from_ptr(s) }.to_str().unwrap().to_string();
        // SAFETY: freed exactly once.
        unsafe { valkyr_string_free(s) };
        out
    }

    fn last_error() -> Option<String> {
        let p = valkyr_last_error();
        if p.is_null() {
            None
        } else {
            // SAFETY: test only; pointer from the thread local error slot.
            Some(unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned())
        }
    }

    #[test]
    fn version_is_static() {
        // SAFETY: static NUL terminated string.
        let v = unsafe { CStr::from_ptr(valkyr_version()) };
        assert_eq!(v.to_str().unwrap(), env!("CARGO_PKG_VERSION"));
        assert_eq!(valkyr_abi_version(), 1);
    }

    #[test]
    fn speedhack_through_fast_path_and_json() {
        // SAFETY: all pointers below come from the library or are valid
        // C string literals.
        unsafe {
            let e = valkyr_engine_new(ptr::null());
            assert!(!e.is_null());
            let mut flags = 0;
            for i in 0..100u64 {
                let n = valkyr_engine_frame(
                    e,
                    7,
                    i,
                    i * 50,
                    i * 50 + 30,
                    i as f64,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    1,
                    0,
                );
                assert!(n >= 0);
                flags += n;
            }
            assert!(flags > 0);
            let (mut p, mut t, mut a) = (0.0, 0.0, -1);
            assert_eq!(valkyr_engine_trust(e, 7, 5000, &mut p, &mut t, &mut a), 0);
            assert!(p > 0.1 && t < 100.0 && a >= 0);
            let tj = take(valkyr_engine_trust_json(e, 7, 5000));
            assert!(tj.contains("\"probability\""));
            let ev = take(valkyr_engine_evidence_json(e, 7, 5000, c"r.json".as_ptr()));
            assert!(ev.contains("movement.speed") && ev.contains("r.json"));

            valkyr_engine_recording_start(e);
            let out = take(valkyr_engine_ingest_json(
                e,
                cr#"[{"type":"spawn","player":8,"server_time_ms":6000,"position":{"x":0,"y":0,"z":0}}]"#.as_ptr(),
            ));
            assert_eq!(out, "[]");
            let rec = take(valkyr_engine_recording_take_json(e));
            assert!(rec.contains("spawn"));
            assert!(valkyr_engine_recording_take_json(e).is_null());
            assert!(last_error().unwrap().contains("no recording"));
            valkyr_engine_free(e);
        }
    }

    #[test]
    fn errors_are_reported_not_panicked() {
        // SAFETY: NULL and literal arguments only.
        unsafe {
            assert!(valkyr_engine_ingest_json(ptr::null_mut(), c"{}".as_ptr()).is_null());
            assert!(last_error().unwrap().contains("engine is NULL"));
            let e = valkyr_engine_new(ptr::null());
            assert!(valkyr_engine_ingest_json(e, c"{not json".as_ptr()).is_null());
            assert_eq!(
                valkyr_engine_set_world_json(e, c"[1]".as_ptr()),
                VALKYR_ERR_JSON
            );
            assert_eq!(
                valkyr_engine_shot(e, 1, 0, 0, 0, 0.0, 0.0, 0, 0, 9, 0),
                VALKYR_ERR_ARG
            );
            let bad = [0xffu8, 0xfe, 0];
            assert_eq!(
                valkyr_engine_set_world_json(e, bad.as_ptr().cast()),
                VALKYR_ERR_UTF8
            );
            assert_eq!(valkyr_engine_set_world_json(e, c"{}".as_ptr()), VALKYR_OK);
            assert!(last_error().is_none());
            assert!(valkyr_engine_new(c"{\"flag_cooldown_ms\":\"x\"}".as_ptr()).is_null());
            valkyr_engine_free(e);
            valkyr_engine_free(ptr::null_mut());
            valkyr_string_free(ptr::null_mut());
        }
    }

    #[test]
    fn culling() {
        // SAFETY: literal arguments only.
        let out = take(unsafe {
            valkyr_cull_json(
                cr#"{"colliders":[{"min":{"x":-1,"y":0,"z":9},"max":{"x":1,"y":3,"z":10}}]}"#.as_ptr(),
                cr#"{"position":{"x":0,"y":0,"z":0},"yaw":0}"#.as_ptr(),
                cr#"[{"id":1,"position":{"x":0,"y":0,"z":15}},{"id":2,"position":{"x":6,"y":0,"z":15}}]"#.as_ptr(),
            )
        });
        assert_eq!(
            out,
            r#"[{"id":1,"relevance":"hidden"},{"id":2,"relevance":"visible"}]"#
        );
    }

    #[test]
    fn client_handshake_and_protected() {
        // SAFETY: handles from the library, literal strings, local seed.
        unsafe {
            let seed = [7u8; 32];
            let c = valkyr_client_new(
                cr#"{"build_hash":"4242424242424242424242424242424242424242424242424242424242424242","signals":{"timing":false}}"#.as_ptr(),
                seed.as_ptr(),
            );
            assert!(!c.is_null(), "{:?}", last_error());
            let hello = take(valkyr_client_hello_json(c));
            assert!(hello.contains("4242"));
            assert!(valkyr_client_heartbeat_json(c).is_null());
            let chal = CString::new(format!(
                r#"{{"session_id":"s1","nonce":"{}","server_time_ms":1,"rotate_after":0}}"#,
                "ab".repeat(32)
            ))
            .unwrap();
            assert_eq!(valkyr_client_handle_challenge_json(c, chal.as_ptr()), 0);
            let hb = take(valkyr_client_heartbeat_json(c));
            assert!(hb.contains("\"counter\":1") && hb.contains("\"signature\""));
            valkyr_client_free(c);

            let p = valkyr_protected_i64_new(41);
            let mut v = 0i64;
            assert_eq!(valkyr_protected_i64_get(p, &mut v), 0);
            assert_eq!(v, 41);
            assert_eq!(valkyr_protected_i64_set(p, -5), 0);
            assert_eq!(valkyr_protected_i64_get(p, &mut v), 0);
            assert_eq!(v, -5);
            assert_eq!(
                valkyr_protected_i64_get(p, ptr::null_mut()),
                VALKYR_ERR_NULL
            );
            valkyr_protected_i64_free(p);
            let f = valkyr_protected_f64_new(1.5);
            let mut d = 0.0;
            assert_eq!(valkyr_protected_f64_get(f, &mut d), 0);
            assert_eq!(d, 1.5);
            valkyr_protected_f64_free(f);
            let probe = valkyr_debugger_present();
            assert!((-1..=1).contains(&probe));
        }
    }

    #[test]
    fn manifest_roundtrip() {
        let dir = std::env::temp_dir().join(format!("valkyr-ffi-manifest-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.bin"), b"hello").unwrap();
        let root = CString::new(dir.to_str().unwrap()).unwrap();
        // SAFETY: valid C strings and library returned pointers.
        unsafe {
            let m = take(valkyr_manifest_build_json(
                root.as_ptr(),
                cr#"["a.bin"]"#.as_ptr(),
            ));
            let mc = CString::new(m).unwrap();
            let h = take(valkyr_manifest_root_hash(mc.as_ptr()));
            assert_eq!(h.len(), 64);
            assert_eq!(
                take(valkyr_manifest_verify_json(mc.as_ptr(), root.as_ptr())),
                "[]"
            );
            std::fs::write(dir.join("a.bin"), b"HELLO").unwrap();
            let mm = take(valkyr_manifest_verify_json(mc.as_ptr(), root.as_ptr()));
            assert!(mm.contains("hash_changed"), "{mm}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
