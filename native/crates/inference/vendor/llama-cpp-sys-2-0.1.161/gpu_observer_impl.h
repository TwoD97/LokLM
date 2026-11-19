// LokLM production implementation, shared verbatim with dependency-mocked tests.
// Including translation unit supplies actual pinned types or explicit test doubles.
#pragma once
#include <atomic>
#include <iterator>
#include <limits>
#include <map>
#include <mutex>
#include <set>
#include "gpu_observer_state.h"

// LokLM observer: no text, tensor contents, tensor names or global counters.
struct llama_rs_gpu_observer {
    std::mutex mutex;
    std::atomic<bool> fatal{false};
    llama_rs_gpu_state state;
    ggml_backend_dev_t device;
    llama_context * context = nullptr;
    bool params_bound = false;
    explicit llama_rs_gpu_observer(ggml_backend_dev_t dev) : device(dev) {}
};

static bool llama_rs_is_gpu(ggml_backend_dev_t device) {
    if (!device) { return false; }
    const auto type = ggml_backend_dev_type(device);
    return type == GGML_BACKEND_DEVICE_TYPE_GPU || type == GGML_BACKEND_DEVICE_TYPE_IGPU;
}

static bool llama_rs_add_count(uint64_t & count, uint64_t amount) {
    if (amount > std::numeric_limits<uint64_t>::max() - count) { return false; }
    count += amount;
    return true;
}

extern "C" bool llama_rs_gpu_model_placement(
        const llama_model * model, ggml_backend_dev_t device, llama_rs_gpu_placement_v1 * out) {
    if (!out) { return false; }
    *out = {};
    try {
        if (!model || !llama_rs_is_gpu(device)) { return false; }
        llama_rs_gpu_placement_v1 result{};
        result.abi_version = 1;
        std::set<const ggml_tensor *> roots;
        std::set<ggml_backend_buffer_t> buffers;
        std::map<uintptr_t, uintptr_t> regions;
        for (const auto & entry : model->tensors_by_name) {
            const ggml_tensor * root = entry.second;
            if (!root) { return false; }
            // Follow views without reading contents; reject cycles/excessive depth.
            size_t depth = 0;
            while (root->view_src) {
                if (++depth > 64) { return false; }
                root = root->view_src;
            }
            if (!roots.insert(root).second) { continue; }
            const auto buffer = root->buffer;
            if (!buffer || !root->data) { return false; } // no_alloc is not placement
            if (ggml_backend_buffer_is_host(buffer)) { continue; } // includes pinned host
            if (ggml_backend_buffer_get_usage(buffer) != GGML_BACKEND_BUFFER_USAGE_WEIGHTS) {
                return false;
            }
            const auto buft = ggml_backend_buffer_get_type(buffer);
            if (!buft || ggml_backend_buft_get_device(buft) != device) { continue; }
            // Roots/tied views and actual backing buffers are deduplicated separately.
            const size_t bytes = ggml_nbytes(root);
            const uintptr_t start = reinterpret_cast<uintptr_t>(root->data);
            if (!bytes || bytes > std::numeric_limits<uintptr_t>::max() - start) { return false; }
            const uintptr_t end = start + bytes;
            const auto next = regions.lower_bound(start);
            const bool duplicate = next != regions.end() && next->first == start && next->second == end;
            if (!duplicate && ((next != regions.end() && next->first < end) ||
                (next != regions.begin() && std::prev(next)->second > start))) {
                return false; // unknown partial overlap must not double-count
            }
            if (!duplicate &&
                (!llama_rs_add_count(result.logical_weight_bytes, bytes) ||
                 !llama_rs_add_count(result.weight_tensor_count, 1))) { return false; }
            regions.emplace(start, end);
            if (buffers.insert(buffer).second &&
                !llama_rs_add_count(result.allocated_buffer_bytes, ggml_backend_buffer_get_size(buffer))) {
                return false;
            }
        }
        if (!result.weight_tensor_count || !result.allocated_buffer_bytes || !result.logical_weight_bytes) {
            return false;
        }
        *out = result;
        return true;
    } catch (...) { return false; }
}

static bool llama_rs_gpu_eval(ggml_tensor * node, bool ask, void * userdata) noexcept {
    auto * observer = static_cast<llama_rs_gpu_observer *>(userdata);
    // In the post callback false only breaks a scheduler loop; it is NOT an error.
    // Always return true for post, even on poison; finish rejects the whole decode.
    if (!observer) { return !ask; }
    try {
        std::lock_guard<std::mutex> lock(observer->mutex);
        if (observer->fatal.load() || !observer->context) { return !ask; }
        const bool matrix = node && (node->op == GGML_OP_MUL_MAT || node->op == GGML_OP_MUL_MAT_ID);
        if (ask && (!matrix || !observer->state.active || observer->state.poisoned || observer->state.completed)) {
            return false;
        }
        const auto sched = observer->context->get_sched();
        const auto backend = sched && node ? ggml_backend_sched_get_tensor_backend(sched, node) : nullptr;
        const auto device = backend ? ggml_backend_get_device(backend) : nullptr;
        const auto ctx_id = reinterpret_cast<uintptr_t>(observer->context);
        const auto dev_id = reinterpret_cast<uintptr_t>(device);
        const auto node_id = reinterpret_cast<uintptr_t>(node);
        const auto backend_id = reinterpret_cast<uintptr_t>(backend);
        if (ask) {
            return observer->state.ask(ctx_id, dev_id, node_id, backend_id, matrix);
        }
        // Pinned scheduler calls this only after successful compute and synchronize.
        observer->state.post(ctx_id, dev_id, node_id, backend_id, matrix);
        return true;
    } catch (...) {
        observer->fatal.store(true);
        return !ask;
    }
}

extern "C" llama_rs_gpu_observer * llama_rs_gpu_observer_new(ggml_backend_dev_t device) {
    try {
        if (!llama_rs_is_gpu(device)) { return nullptr; }
        return new llama_rs_gpu_observer(device);
    } catch (...) { return nullptr; }
}

extern "C" bool llama_rs_gpu_observer_set_params(llama_rs_gpu_observer * observer, llama_context_params * params) {
    if (!observer) { return false; }
    if (!params) { observer->fatal.store(true); return false; }
    try {
        std::lock_guard<std::mutex> lock(observer->mutex);
        if (observer->fatal.load() || observer->params_bound || params->cb_eval || params->cb_eval_user_data) {
            observer->fatal.store(true);
            return false;
        }
        params->cb_eval = llama_rs_gpu_eval;
        params->cb_eval_user_data = observer;
        observer->params_bound = true;
        return true;
    } catch (...) { observer->fatal.store(true); return false; }
}

extern "C" bool llama_rs_gpu_observer_attach(llama_rs_gpu_observer * observer, llama_context * context) {
    if (!observer) { return false; }
    if (!context) { observer->fatal.store(true); return false; }
    try {
        std::lock_guard<std::mutex> lock(observer->mutex);
        if (observer->fatal.load() || !observer->params_bound || observer->context ||
            context->get_cparams().cb_eval != llama_rs_gpu_eval ||
            context->get_cparams().cb_eval_user_data != observer ||
            !observer->state.attach(reinterpret_cast<uintptr_t>(context), reinterpret_cast<uintptr_t>(observer->device))) {
            observer->fatal.store(true);
            return false;
        }
        observer->context = context;
        return true;
    } catch (...) { observer->fatal.store(true); return false; }
}

extern "C" bool llama_rs_gpu_observer_begin(llama_rs_gpu_observer * observer) {
    if (!observer) { return false; }
    try {
        std::lock_guard<std::mutex> lock(observer->mutex);
        return !observer->fatal.load() && observer->state.begin();
    } catch (...) { observer->fatal.store(true); return false; }
}

extern "C" bool llama_rs_gpu_observer_finish(
        llama_rs_gpu_observer * observer, int decode_status, llama_rs_gpu_execution_v1 * out) {
    if (!out) {
        if (observer) { observer->fatal.store(true); }
        return false;
    }
    *out = {};
    if (!observer) { return false; }
    try {
        std::lock_guard<std::mutex> lock(observer->mutex);
        const bool completed = observer->state.finish(decode_status);
        if (observer->fatal.load() || !completed) { return false; }
        out->abi_version = 1;
        out->decode_generation = observer->state.generation;
        out->completed_matrix_operations = observer->state.completed;
        return true;
    } catch (...) { observer->fatal.store(true); return false; }
}

extern "C" void llama_rs_gpu_observer_free(llama_rs_gpu_observer * observer) {
    // Safe wrapper destroys llama_context (including synchronization) before us.
    delete observer;
}

