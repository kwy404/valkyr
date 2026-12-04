/*
 * Minimal C example for valkyr.h: a dedicated server feeds the frames of a
 * player that moves at 20 m/s (a speed hack, the default limit is about
 * 7 m/s), prints the verdicts and the player's standing.
 *
 * Build (MSVC):  cl /I ..\..\crates\valkyr-ffi\include example.c valkyr_ffi.dll.lib
 * Build (gcc):   gcc -I../../crates/valkyr-ffi/include example.c \
 *                    -L../../target/debug -lvalkyr_ffi -o example
 */

#include <stdio.h>
#include "valkyr.h"

static int check_ptr(const void *p, const char *what) {
    if (p == NULL) {
        const char *err = valkyr_last_error();
        fprintf(stderr, "%s failed: %s\n", what, err ? err : "unknown error");
        return 0;
    }
    return 1;
}

int main(void) {
    ValkyrEngine *engine;
    uint64_t i;
    int32_t total_flags = 0;
    double probability = 0.0, trust = 100.0;
    int32_t action = VALKYR_ACTION_NONE;
    char *json;
    const uint64_t player = 7;

    printf("valkyr %s (abi %d)\n", valkyr_version(), (int)valkyr_abi_version());
    if (valkyr_abi_version() != VALKYR_ABI_VERSION) {
        fprintf(stderr, "header and library ABI versions differ\n");
        return 1;
    }

    engine = valkyr_engine_new(NULL); /* default configuration */
    if (!check_ptr(engine, "valkyr_engine_new")) {
        return 1;
    }

    /* Spawn at the origin (JSON path), then 100 ticks of 50 ms (fast path). */
    json = valkyr_engine_ingest_json(engine,
        "{\"type\":\"spawn\",\"player\":7,\"server_time_ms\":0,"
        "\"position\":{\"x\":0,\"y\":0,\"z\":0},\"team\":1}");
    if (!check_ptr(json, "valkyr_engine_ingest_json")) {
        valkyr_engine_free(engine);
        return 1;
    }
    valkyr_string_free(json);

    for (i = 0; i < 100; i++) {
        /* 1 m per 50 ms tick along +X: 20 m/s. */
        int32_t n = valkyr_engine_frame(engine, player, i, i * 50, i * 50 + 30,
                                        (double)i, 0.0, 0.0, 90.0, 0.0, 1, 0);
        if (n < 0) {
            fprintf(stderr, "valkyr_engine_frame failed: %s\n", valkyr_last_error());
            valkyr_engine_free(engine);
            return 1;
        }
        if (n > 0 && total_flags == 0) {
            /* Print the first verdict in full. */
            json = valkyr_engine_last_verdicts_json(engine);
            if (check_ptr(json, "valkyr_engine_last_verdicts_json")) {
                printf("first verdict at tick %u: %s\n", (unsigned)i, json);
                valkyr_string_free(json);
            }
        }
        total_flags += n;
    }
    printf("flags raised: %d\n", (int)total_flags);

    if (valkyr_engine_trust(engine, player, 5000, &probability, &trust, &action) != VALKYR_OK) {
        fprintf(stderr, "valkyr_engine_trust failed: %s\n", valkyr_last_error());
        valkyr_engine_free(engine);
        return 1;
    }
    printf("trust: probability=%.3f trust=%.1f action=%d\n", probability, trust, (int)action);

    json = valkyr_engine_trust_json(engine, player, 5000);
    if (check_ptr(json, "valkyr_engine_trust_json")) {
        printf("trust report: %s\n", json);
        valkyr_string_free(json);
    }

    /* Errors are reported, never crash: a NULL engine gives VALKYR_ERR_NULL. */
    if (valkyr_engine_frame(NULL, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0) == VALKYR_ERR_NULL) {
        printf("null handle rejected: %s\n", valkyr_last_error());
    }

    valkyr_engine_free(engine);
    return total_flags > 0 ? 0 : 2;
}
