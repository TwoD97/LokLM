// LokLM counts-only bridge, shared verbatim with dependency-mocked tests.
#pragma once
#include <limits>
#include <initializer_list>

static bool llama_rs_memory_add(uint64_t & dst, uint64_t amount) {
    if (amount > std::numeric_limits<uint64_t>::max() - dst) { return false; }
    dst += amount;
    return true;
}

extern "C" bool llama_rs_gpu_memory(const llama_context * ctx,
        ggml_backend_dev_t selected, llama_rs_gpu_memory_v1 * out) {
    if (!out) { return false; }
    *out = {};
    try {
        if (!ctx || !selected) { return false; }
        const auto type = ggml_backend_dev_type(selected);
        if (type != GGML_BACKEND_DEVICE_TYPE_GPU && type != GGML_BACKEND_DEVICE_TYPE_IGPU) { return false; }
        llama_rs_gpu_memory_v1 value{};
        value.kind = ctx->get_model().hparams.no_alloc ? 1 : 2;
        for (const auto & [buft, counts] : llama_get_memory_breakdown(ctx)) {
            if (!buft) { return false; }
            llama_rs_memory_counts_v1 * dst = nullptr;
            if (ggml_backend_buft_is_host(buft)) {
                dst = &value.host;
            } else if (ggml_backend_buft_get_device(buft) == selected) {
                dst = &value.selected;
            } else {
                // Unknown/nonselected nonhost buffers cannot be accounted as CPU.
                return false;
            }
            if (!llama_rs_memory_add(dst->model, counts.model) ||
                !llama_rs_memory_add(dst->context, counts.context) ||
                !llama_rs_memory_add(dst->compute, counts.compute)) { return false; }
        }
        // Detect overflow of each aggregate as well as individual categories.
        for (const auto & counts : {value.selected, value.host}) {
            uint64_t total = counts.model;
            if (!llama_rs_memory_add(total, counts.context) ||
                !llama_rs_memory_add(total, counts.compute)) { return false; }
        }
        if (!value.selected.model) { return false; }
        value.abi_version = 1;
        *out = value;
        return true;
    } catch (...) { return false; }
}
