// Exact production accounting with explicit native dependency doubles.
// No GPU, engine, tensor data or backend initialization is linked or executed.
#include "../wrapper_common.h"
#include "../llama.cpp/ggml/src/ggml-backend-impl.h"
#include <cassert>
#include <initializer_list>
#include <limits>
#include <map>
#ifdef NDEBUG
#error "Memory accounting mocks require assertions enabled"
#endif

struct llama_model { struct { bool no_alloc = false; } hparams; };
struct Counts { uint64_t model = 0, context = 0, compute = 0; };
struct llama_context {
    llama_model model;
    std::map<ggml_backend_buffer_type_t, Counts> counts;
    const llama_model & get_model() const { return model; }
};
static auto llama_get_memory_breakdown(const llama_context * ctx) { return ctx->counts; }
extern "C" enum ggml_backend_dev_type ggml_backend_dev_type(ggml_backend_dev_t dev) {
    return *static_cast<enum ggml_backend_dev_type *>(dev->context);
}
extern "C" bool ggml_backend_buft_is_host(ggml_backend_buffer_type_t buft) { return buft->context != nullptr; }
extern "C" ggml_backend_dev_t ggml_backend_buft_get_device(ggml_backend_buffer_type_t buft) { return buft->device; }
#include "../gpu_memory_impl.h"

int main() {
    auto gpu_type = GGML_BACKEND_DEVICE_TYPE_GPU;
    auto cpu_type = GGML_BACKEND_DEVICE_TYPE_CPU;
    ggml_backend_device gpu{}, other{}, cpu{};
    gpu.context = &gpu_type; other.context = &gpu_type; cpu.context = &cpu_type;
    ggml_backend_buffer_type a{}, b{}, pinned{}, foreign{}, unknown{};
    a.device = &gpu; b.device = &gpu;
    pinned.device = &gpu; pinned.context = &gpu_type; // pinned HOST even when device is GPU
    foreign.device = &other;
    llama_context ctx;
    ctx.counts[&a] = {100, 20, 30};
    ctx.counts[&b] = {50, 10, 15};
    ctx.counts[&pinned] = {7, 8, 9};
    llama_rs_gpu_memory_v1 result{};
    for (bool dry : {true, false}) {
        ctx.model.hparams.no_alloc = dry;
        assert(llama_rs_gpu_memory(&ctx, &gpu, &result));
        assert(result.abi_version == 1 && result.kind == (dry ? 1U : 2U));
        assert(result.selected.model == 150 && result.selected.context == 30 && result.selected.compute == 45);
        assert(result.host.model == 7 && result.host.context == 8 && result.host.compute == 9);
    }
    assert(!llama_rs_gpu_memory(nullptr, &gpu, &result));
    assert(result.abi_version == 0 && result.selected.model == 0);
    assert(!llama_rs_gpu_memory(&ctx, nullptr, &result));
    assert(!llama_rs_gpu_memory(&ctx, &cpu, &result));
    assert(!llama_rs_gpu_memory(&ctx, &gpu, nullptr));
    assert(!llama_rs_gpu_memory(&ctx, &other, &result));
    ctx.counts[&foreign] = {1, 0, 0};
    assert(!llama_rs_gpu_memory(&ctx, &gpu, &result));
    assert(result.abi_version == 0 && result.selected.model == 0);
    ctx.counts.erase(&foreign);
    ctx.counts[&unknown] = {0, 0, 0};
    assert(!llama_rs_gpu_memory(&ctx, &gpu, &result));
    ctx.counts.erase(&unknown);
    ctx.counts[nullptr] = {0, 0, 0};
    assert(!llama_rs_gpu_memory(&ctx, &gpu, &result));
    ctx.counts.erase(nullptr);
    ctx.counts[&a].model = std::numeric_limits<uint64_t>::max();
    assert(!llama_rs_gpu_memory(&ctx, &gpu, &result)); // same-category overflow
    ctx.counts.erase(&b);
    assert(!llama_rs_gpu_memory(&ctx, &gpu, &result)); // total overflow
    ctx.counts[&a] = {1, 0, 1};
    assert(llama_rs_gpu_memory(&ctx, &gpu, &result)); // clean retry, zero KV valid
    ctx.counts[&a].model = 0;
    assert(!llama_rs_gpu_memory(&ctx, &gpu, &result)); // no selected model
}
