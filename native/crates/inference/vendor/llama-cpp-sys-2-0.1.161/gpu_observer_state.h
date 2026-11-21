// LokLM addition. Pure lifecycle state; externally synchronized by the observer.
// Numeric identities are internal comparisons only, never diagnostics/telemetry.
#pragma once
#include <cstdint>
#include <limits>

struct llama_rs_gpu_state {
    uintptr_t context = 0;
    uintptr_t device = 0;
    uintptr_t armed_node = 0;
    uintptr_t armed_backend = 0;
    uint64_t generation = 0;
    uint64_t armed_generation = 0;
    uint64_t completed = 0;
    bool active = false;
    bool poisoned = false;

    bool attach(uintptr_t ctx, uintptr_t dev) {
        if (context || !ctx || !dev || active) { invalidate(); return false; }
        context = ctx;
        device = dev;
        return true;
    }
    void invalidate() {
        poisoned = true;
        completed = 0;
        armed_node = armed_backend = 0;
    }
    bool begin() {
        if (!context || active || generation == std::numeric_limits<uint64_t>::max()) {
            invalidate();
            return false;
        }
        ++generation;
        completed = 0;
        armed_node = armed_backend = 0;
        poisoned = false;
        active = true;
        return true;
    }
    bool ask(uintptr_t ctx, uintptr_t dev, uintptr_t node, uintptr_t backend, bool matrix) {
        // Constructor/reservation callbacks cannot establish evidence.
        if (!active || poisoned || completed || !matrix || dev != device) { return false; }
        if (ctx != context || !node || !backend || armed_node) { invalidate(); return false; }
        armed_node = node;
        armed_backend = backend;
        armed_generation = generation;
        return true;
    }
    void post(uintptr_t ctx, uintptr_t dev, uintptr_t node, uintptr_t backend, bool matrix) {
        if (!active || poisoned || !matrix || ctx != context || dev != device ||
            !armed_node || node != armed_node || backend != armed_backend ||
            armed_generation != generation || completed) {
            invalidate();
            return;
        }
        completed = 1;
        armed_node = armed_backend = 0;
    }
    bool finish(int decode_status) {
        const bool ok = active && !poisoned && decode_status == 0 && completed == 1 && !armed_node;
        active = false;
        if (!ok) { invalidate(); }
        return ok;
    }
};
