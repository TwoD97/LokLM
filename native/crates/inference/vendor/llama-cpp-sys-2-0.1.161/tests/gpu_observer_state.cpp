// Standalone synthetic lifecycle tests. No llama/ggml link, device or model.
// Build with assertions enabled (no NDEBUG); not a GPU execution test.
#include "../gpu_observer_state.h"
#include <cassert>
#ifdef NDEBUG
#error "GPU observer lifecycle tests require assertions enabled"
#endif

static llama_rs_gpu_state ready() {
    llama_rs_gpu_state state;
    assert(state.attach(1, 2));
    return state;
}
static void complete(llama_rs_gpu_state & state) {
    assert(state.ask(1, 2, 3, 4, true));
    state.post(1, 2, 3, 4, true);
}
int main() {
    {
        llama_rs_gpu_state state;
        assert(!state.begin());
        assert(!state.finish(0));
        assert(!state.attach(0, 2));
    }
    {
        auto state = ready();
        assert(!state.ask(1, 2, 3, 4, true)); // constructor callbacks
        assert(!state.finish(0));
        assert(state.begin());
        assert(state.generation == 1);
        complete(state);
        assert(state.finish(0));
        assert(state.completed == 1);
        assert(!state.finish(0)); // stale/duplicate finish clears proof
        assert(state.completed == 0);
        assert(state.begin());
        assert(state.generation == 2);
        assert(!state.finish(0)); // previous generation not reusable
    }
    {
        auto state = ready();
        assert(state.begin());
        assert(!state.begin()); // duplicate begin poisons current decode
        assert(!state.finish(0));
        assert(state.begin());
        complete(state);
        assert(!state.finish(-1)); // later error invalidates completed GPU work
        assert(state.completed == 0);
        assert(state.begin());
        complete(state);
        assert(!state.finish(2)); // abort invalidates it too
        assert(state.begin());
        complete(state);
        assert(state.finish(0)); // rejected attempt does not poison clean retry
    }
    {
        auto state = ready();
        assert(state.begin());
        assert(!state.ask(1, 99, 3, 4, true)); // CPU/wrong device
        assert(!state.ask(1, 2, 3, 4, false)); // copies/views cannot qualify
        assert(!state.finish(0));
    }
    for (int mismatch = 0; mismatch < 6; ++mismatch) {
        auto state = ready();
        assert(state.begin());
        assert(state.ask(1, 2, 3, 4, true));
        if (mismatch == 5) { ++state.armed_generation; }
        state.post(mismatch == 0 ? 9 : 1, mismatch == 1 ? 9 : 2,
                   mismatch == 2 ? 9 : 3, mismatch == 3 ? 9 : 4, mismatch != 4);
        assert(!state.finish(0));
    }
    {
        auto state = ready();
        assert(state.begin());
        state.post(1, 2, 3, 4, true); // unarmed completion
        assert(!state.finish(0));
        assert(state.begin());
        complete(state);
        state.post(1, 2, 3, 4, true); // duplicate completion
        assert(!state.finish(0));
    }
    {
        auto state = ready();
        assert(state.begin());
        assert(state.ask(1, 2, 3, 4, true));
        assert(!state.ask(1, 2, 5, 4, true)); // overlapping armed observations
        assert(!state.finish(0));
        assert(state.begin());
        assert(state.ask(1, 2, 3, 4, true));
        assert(!state.finish(0)); // no post-sync callback
    }
    {
        auto state = ready();
        assert(!state.attach(5, 2)); // cannot transfer observer to a new context
        state.generation = std::numeric_limits<uint64_t>::max();
        assert(!state.begin());
    }
    {
        auto first = ready();
        auto second = ready();
        assert(first.begin());
        complete(first);
        assert(second.begin());
        assert(!second.finish(0)); // no cross-context proof
        assert(first.finish(0));
    }
}
