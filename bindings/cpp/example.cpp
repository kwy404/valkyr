// C++17 example for valkyr.hpp: engine with a small world, a speed hacking
// player converted from Unreal style units, culling, a protected value and
// a client handshake answered locally.
//
// Build (MSVC):  cl /std:c++17 /EHsc /I ..\..\crates\valkyr-ffi\include /I . example.cpp valkyr_ffi.dll.lib
// Build (g++):   g++ -std=c++17 -I../../crates/valkyr-ffi/include -I. example.cpp \
//                    -L../../target/debug -lvalkyr_ffi -o example_cpp

#include <cstdio>
#include <string>

#include "valkyr.hpp"

int main() {
    std::printf("valkyr %s (abi match: %s)\n", valkyr::version().c_str(),
                valkyr::abi_matches() ? "yes" : "no");

    valkyr::Engine engine;
    if (!engine) {
        std::fprintf(stderr, "engine: %s\n", valkyr::last_error().c_str());
        return 1;
    }
    // A wall 10 m in front of the origin.
    engine.set_world(R"({"colliders":[{"min":{"x":-1,"y":0,"z":9},"max":{"x":1,"y":3,"z":10}}]})");

    // Positions come from an Unreal style world (cm, Z up): 2000 cm per
    // 100 ms forward is 20 m/s, far above the default limit.
    int32_t flags = 0;
    for (uint64_t i = 0; i < 60; ++i) {
        valkyr::Vec3 p = valkyr::from_unreal_cm(static_cast<double>(i) * 200.0, 0.0, 0.0);
        int32_t n = engine.frame(3, i, i * 100, i * 100 + 20, p.x, p.y, p.z,
                                 valkyr::yaw_from_unreal(0.0), valkyr::pitch_from_unreal(0.0),
                                 true, false);
        if (n < 0) {
            std::fprintf(stderr, "frame: %s\n", valkyr::last_error().c_str());
            return 1;
        }
        flags += n;
    }
    std::printf("cpp flags raised: %d\n", flags);
    if (auto t = engine.trust(3, 6000)) {
        std::printf("cpp trust: probability=%.3f trust=%.1f action=%d\n", t->probability, t->trust,
                    static_cast<int>(t->action));
    }

    // Culling: entity 1 is behind the wall, entity 2 is in the open.
    auto culled = engine.cull(R"({"position":{"x":0,"y":0,"z":0},"yaw":0})",
                              R"([{"id":1,"position":{"x":0,"y":0,"z":15}},)"
                              R"({"id":2,"position":{"x":6,"y":0,"z":15}}])");
    std::printf("cpp cull: %s\n", culled ? culled->c_str() : valkyr::last_error().c_str());

    valkyr::ProtectedI64 gold(250);
    gold.set(300);
    int64_t value = 0;
    const bool intact = gold.get(value);  // read before printing: argument order is unspecified
    std::printf("cpp protected: %s %lld\n", intact ? "ok" : "tampered",
                static_cast<long long>(value));

    // Client handshake with a hand written challenge (normally from the server).
    valkyr::ClientSession client(R"({"signals":{"timing":false}})");
    auto hello = client.hello();
    std::string challenge = R"({"session_id":"demo","nonce":")" + std::string(64, 'a') +
                            R"(","server_time_ms":1,"rotate_after":0})";
    bool handled = client.handle_challenge(challenge);
    auto heartbeat = client.heartbeat();
    std::printf("cpp client: hello=%s heartbeat=%s\n", hello ? "yes" : "no",
                handled && heartbeat ? "signed" : valkyr::last_error().c_str());

    return flags > 0 ? 0 : 2;
}
