// valkyr.hpp - header only C++17 wrapper over valkyr.h.
//
// RAII owners for the C handles, std::string in and out, and no exceptions
// (so it also builds in engines that compile with exceptions disabled, such
// as Unreal). Failures are reported as std::nullopt, false or a negative
// VALKYR_ERR_* code; valkyr::last_error() gives the message.
//
// Thread safety: one object must not be used by two threads at the same
// time. Different objects are independent.
//
// Licensed under MIT OR Apache-2.0.

#ifndef VALKYR_HPP
#define VALKYR_HPP

#include <cstdint>
#include <optional>
#include <string>
#include <utility>

#include "valkyr.h"

namespace valkyr {

/// Message of the last failed call on this thread (empty when none).
inline std::string last_error() {
    const char* e = valkyr_last_error();
    return e ? std::string(e) : std::string();
}

/// Library version, for example "0.1.0".
inline std::string version() { return valkyr_version(); }

/// True when the loaded library matches the header's ABI version.
inline bool abi_matches() { return valkyr_abi_version() == VALKYR_ABI_VERSION; }

namespace detail {
/// Takes ownership of a library string: copies it and frees the original.
inline std::optional<std::string> take(char* s) {
    if (s == nullptr) {
        return std::nullopt;
    }
    std::string out(s);
    valkyr_string_free(s);
    return out;
}

/// Move only owner of a C handle with a free function.
template <typename T, void (*Free)(T*)>
class Handle {
public:
    Handle() = default;
    explicit Handle(T* p) : p_(p) {}
    ~Handle() { reset(); }
    Handle(const Handle&) = delete;
    Handle& operator=(const Handle&) = delete;
    Handle(Handle&& o) noexcept : p_(std::exchange(o.p_, nullptr)) {}
    Handle& operator=(Handle&& o) noexcept {
        if (this != &o) {
            reset();
            p_ = std::exchange(o.p_, nullptr);
        }
        return *this;
    }
    void reset() {
        if (p_ != nullptr) {
            Free(p_);
            p_ = nullptr;
        }
    }
    T* get() const { return p_; }
    explicit operator bool() const { return p_ != nullptr; }

private:
    T* p_ = nullptr;
};
}  // namespace detail

/// Policy action codes.
enum class Action : int32_t {
    None = VALKYR_ACTION_NONE,
    Log = VALKYR_ACTION_LOG,
    Review = VALKYR_ACTION_REVIEW,
    ShadowQueue = VALKYR_ACTION_SHADOW_QUEUE,
    Kick = VALKYR_ACTION_KICK,
    Restrict = VALKYR_ACTION_RESTRICT,
    Ban = VALKYR_ACTION_BAN,
};

/// Body part codes for shots.
enum class Bone : int32_t {
    None = VALKYR_BONE_NONE,
    Head = VALKYR_BONE_HEAD,
    Body = VALKYR_BONE_BODY,
    Limb = VALKYR_BONE_LIMB,
};

/// Standing of one player.
struct Trust {
    double probability = 0.0;  ///< posterior probability of cheating, 0..1
    double trust = 100.0;      ///< trust score, 100 means fully trusted
    Action action = Action::None;
};

/// Server side detection engine, one per match. Coordinates are meters,
/// Y up, yaw 0 along +Z and 90 along +X, pitch positive up.
class Engine {
public:
    /// Default configuration.
    Engine() : h_(valkyr_engine_new(nullptr)) {}
    /// Configuration from JSON (missing fields take defaults).
    explicit Engine(const std::string& config_json)
        : h_(valkyr_engine_new(config_json.c_str())) {}

    /// False when creation failed (see last_error()).
    explicit operator bool() const { return static_cast<bool>(h_); }
    ValkyrEngine* raw() const { return h_.get(); }

    bool set_world(const std::string& world_json) {
        return valkyr_engine_set_world_json(h_.get(), world_json.c_str()) == VALKYR_OK;
    }

    /// One event object or an array of events; returns the verdicts array.
    std::optional<std::string> ingest(const std::string& event_json) {
        return detail::take(valkyr_engine_ingest_json(h_.get(), event_json.c_str()));
    }

    /// Returns the number of flags raised (>= 0) or a negative error code.
    int32_t frame(uint64_t player, uint64_t seq, uint64_t client_ms, uint64_t server_ms,
                  double x, double y, double z, double yaw, double pitch, bool on_ground,
                  bool jump) {
        return valkyr_engine_frame(h_.get(), player, seq, client_ms, server_ms, x, y, z, yaw,
                                   pitch, on_ground ? 1 : 0, jump ? 1 : 0);
    }

    /// Returns the number of flags raised (>= 0) or a negative error code.
    int32_t shot(uint64_t player, uint64_t client_ms, uint64_t server_ms, uint32_t weapon,
                 double yaw, double pitch, std::optional<uint64_t> target = std::nullopt,
                 Bone bone = Bone::None, uint32_t latency_ms = 0) {
        return valkyr_engine_shot(h_.get(), player, client_ms, server_ms, weapon, yaw, pitch,
                                  target.has_value() ? 1 : 0, target.value_or(0),
                                  static_cast<int32_t>(bone), latency_ms);
    }

    /// Verdicts of the last ingest, frame or shot call (JSON array).
    std::optional<std::string> last_verdicts() {
        return detail::take(valkyr_engine_last_verdicts_json(h_.get()));
    }

    std::optional<Trust> trust(uint64_t player, uint64_t now_ms) {
        Trust t;
        int32_t action = 0;
        if (valkyr_engine_trust(h_.get(), player, now_ms, &t.probability, &t.trust, &action) !=
            VALKYR_OK) {
            return std::nullopt;
        }
        t.action = static_cast<Action>(action);
        return t;
    }

    std::optional<std::string> trust_json(uint64_t player, uint64_t now_ms) {
        return detail::take(valkyr_engine_trust_json(h_.get(), player, now_ms));
    }

    std::optional<std::string> evidence_json(uint64_t player, uint64_t now_ms,
                                             const std::string& replay_ref = std::string()) {
        return detail::take(valkyr_engine_evidence_json(
            h_.get(), player, now_ms, replay_ref.empty() ? nullptr : replay_ref.c_str()));
    }

    std::optional<std::string> match_reports_json() {
        return detail::take(valkyr_engine_match_reports_json(h_.get()));
    }

    bool start_recording() { return valkyr_engine_recording_start(h_.get()) == VALKYR_OK; }

    std::optional<std::string> take_recording() {
        return detail::take(valkyr_engine_recording_take_json(h_.get()));
    }

    /// Culling with this engine's world and visibility config.
    std::optional<std::string> cull(const std::string& viewer_json,
                                    const std::string& entities_json) {
        return detail::take(
            valkyr_engine_cull_json(h_.get(), viewer_json.c_str(), entities_json.c_str()));
    }

private:
    detail::Handle<ValkyrEngine, valkyr_engine_free> h_;
};

/// Stateless culling with default parameters (world_json may be empty).
inline std::optional<std::string> cull(const std::string& world_json,
                                       const std::string& viewer_json,
                                       const std::string& entities_json) {
    return detail::take(valkyr_cull_json(world_json.empty() ? nullptr : world_json.c_str(),
                                         viewer_json.c_str(), entities_json.c_str()));
}

/// Client half of the heartbeat protocol. Runs in the game client; its
/// signals are hints for the server, never verdicts.
class ClientSession {
public:
    /// Default config and a random key.
    ClientSession() : h_(valkyr_client_new(nullptr, nullptr)) {}
    /// Config JSON (see valkyr.h) and a random key.
    explicit ClientSession(const std::string& config_json)
        : h_(valkyr_client_new(config_json.c_str(), nullptr)) {}
    /// Config JSON and a fixed 32 byte seed (tests only).
    ClientSession(const std::string& config_json, const uint8_t (&seed)[32])
        : h_(valkyr_client_new(config_json.c_str(), seed)) {}

    explicit operator bool() const { return static_cast<bool>(h_); }
    ValkyrClient* raw() const { return h_.get(); }

    std::optional<std::string> hello() { return detail::take(valkyr_client_hello_json(h_.get())); }

    bool handle_challenge(const std::string& challenge_json) {
        return valkyr_client_handle_challenge_json(h_.get(), challenge_json.c_str()) == VALKYR_OK;
    }

    /// Signed heartbeat answering the pending challenge.
    std::optional<std::string> heartbeat() {
        return detail::take(valkyr_client_heartbeat_json(h_.get()));
    }

    bool set_manifest_root(const std::string& root_hex) {
        return valkyr_client_set_manifest_root(h_.get(), root_hex.c_str()) == VALKYR_OK;
    }

private:
    detail::Handle<ValkyrClient, valkyr_client_free> h_;
};

/// Protected 64 bit integer.
class ProtectedI64 {
public:
    explicit ProtectedI64(int64_t value = 0) : h_(valkyr_protected_i64_new(value)) {}
    /// Reads the value; false when it was tampered with (or on error).
    bool get(int64_t& out) const { return valkyr_protected_i64_get(h_.get(), &out) == VALKYR_OK; }
    bool set(int64_t value) { return valkyr_protected_i64_set(h_.get(), value) == VALKYR_OK; }
    explicit operator bool() const { return static_cast<bool>(h_); }

private:
    detail::Handle<ValkyrProtectedI64, valkyr_protected_i64_free> h_;
};

/// Protected double.
class ProtectedF64 {
public:
    explicit ProtectedF64(double value = 0.0) : h_(valkyr_protected_f64_new(value)) {}
    /// Reads the value; false when it was tampered with (or on error).
    bool get(double& out) const { return valkyr_protected_f64_get(h_.get(), &out) == VALKYR_OK; }
    bool set(double value) { return valkyr_protected_f64_set(h_.get(), value) == VALKYR_OK; }
    explicit operator bool() const { return static_cast<bool>(h_); }

private:
    detail::Handle<ValkyrProtectedF64, valkyr_protected_f64_free> h_;
};

/// Manifest helpers (only the listed files are read).
inline std::optional<std::string> manifest_build(const std::string& root_dir,
                                                 const std::string& files_json) {
    return detail::take(valkyr_manifest_build_json(root_dir.c_str(), files_json.c_str()));
}
inline std::optional<std::string> manifest_root_hash(const std::string& manifest_json) {
    return detail::take(valkyr_manifest_root_hash(manifest_json.c_str()));
}
inline std::optional<std::string> manifest_verify(const std::string& manifest_json,
                                                  const std::string& root_dir) {
    return detail::take(valkyr_manifest_verify_json(manifest_json.c_str(), root_dir.c_str()));
}

/// Debugger probe on the own process: VALKYR_PROBE_* code.
inline int32_t debugger_present() { return valkyr_debugger_present(); }

/// Unit and axis helpers for engines that are Z up in centimeters
/// (Unreal): valkyr (x, y, z) = (Y, Z, X) / 100 keeps a right handed
/// mapping where Unreal forward (+X) becomes valkyr forward (+Z) and
/// Unreal right (+Y) becomes valkyr +X.
struct Vec3 {
    double x, y, z;
};
inline Vec3 from_unreal_cm(double ux, double uy, double uz) {
    return Vec3{uy / 100.0, uz / 100.0, ux / 100.0};
}
/// Unreal yaw: 0 along +X (forward), 90 along +Y (right). valkyr yaw: 0
/// along +Z, 90 along +X. With the mapping above both increase the same
/// way, so the yaw is unchanged; pitch is positive up in both.
inline double yaw_from_unreal(double unreal_yaw) { return unreal_yaw; }
inline double pitch_from_unreal(double unreal_pitch) { return unreal_pitch; }

}  // namespace valkyr

#endif  // VALKYR_HPP
