// LokLM modification: counts-only GPU observation; see LokLM GPU_OBSERVATION.md and VENDOR_SOURCES.json.
#include "wrapper_common.h"

#include <cstdlib>
#include <cstring>
#include <exception>
#include <memory>
#include <string>
#include <stdint.h>
#include <vector>
#include <atomic>
#include <limits>
#include <iterator>
#include <map>
#include <mutex>
#include <set>
#include "gpu_observer_state.h"
#include "llama.cpp/src/llama-context.h"
#include "llama.cpp/src/llama-model.h"

#include "llama.cpp/common/common.h"
#include "llama.cpp/common/fit.h"
#include "llama.cpp/common/json.h"
#include "llama.cpp/common/json-schema-to-grammar.h"
#include "llama.cpp/common/speculative.h"
#include "llama.cpp/include/llama.h"
#include "wrapper_utils.h"

extern "C" llama_rs_status llama_rs_json_schema_to_grammar(
    const char * schema_json,
    bool force_gbnf,
    char ** out_grammar) {
    if (!schema_json || !out_grammar) {
        return LLAMA_RS_STATUS_INVALID_ARGUMENT;
    }

    *out_grammar = nullptr;
    try {
        const auto schema = common_json::parse(schema_json);
        const auto grammar = json_schema_to_grammar(schema, force_gbnf);
        *out_grammar = llama_rs_dup_string(grammar);
        return *out_grammar ? LLAMA_RS_STATUS_OK : LLAMA_RS_STATUS_ALLOCATION_FAILED;
    } catch (const std::exception &) {
        return LLAMA_RS_STATUS_EXCEPTION;
    }
}

extern "C" void llama_rs_string_free(char * ptr) {
    if (ptr) {
        std::free(ptr);
    }
}

extern "C" struct llama_sampler * llama_rs_sampler_init_grammar(
    const struct llama_vocab * vocab,
    const char * grammar_str,
    const char * grammar_root) {
    try {
        return llama_sampler_init_grammar(vocab, grammar_str, grammar_root);
    } catch (...) {
        return nullptr;
    }
}

extern "C" struct llama_sampler * llama_rs_sampler_init_grammar_lazy(
    const struct llama_vocab * vocab,
    const char * grammar_str,
    const char * grammar_root,
    const char ** trigger_words,
    size_t num_trigger_words,
    const llama_token * trigger_tokens,
    size_t num_trigger_tokens) {
    try {
        std::vector<std::string> trigger_patterns;
        trigger_patterns.reserve(num_trigger_words);
        for (size_t i = 0; i < num_trigger_words; ++i) {
            const char * word = trigger_words ? trigger_words[i] : nullptr;
            if (word && word[0] != '\0') {
                trigger_patterns.push_back(regex_escape(word));
            }
        }
        std::vector<const char *> trigger_patterns_c;
        trigger_patterns_c.reserve(trigger_patterns.size());
        for (const auto & pattern : trigger_patterns) {
            trigger_patterns_c.push_back(pattern.c_str());
        }
        return llama_sampler_init_grammar_lazy_patterns(
            vocab,
            grammar_str,
            grammar_root,
            trigger_patterns_c.data(),
            trigger_patterns_c.size(),
            trigger_tokens,
            num_trigger_tokens);
    } catch (...) {
        return nullptr;
    }
}

extern "C" struct llama_sampler * llama_rs_sampler_init_grammar_lazy_patterns(
    const struct llama_vocab * vocab,
    const char * grammar_str,
    const char * grammar_root,
    const char ** trigger_patterns,
    size_t num_trigger_patterns,
    const llama_token * trigger_tokens,
    size_t num_trigger_tokens) {
    try {
        return llama_sampler_init_grammar_lazy_patterns(
            vocab,
            grammar_str,
            grammar_root,
            trigger_patterns,
            num_trigger_patterns,
            trigger_tokens,
            num_trigger_tokens);
    } catch (...) {
        return nullptr;
    }
}

extern "C" llama_rs_status llama_rs_sampler_accept(struct llama_sampler * sampler, llama_token token) {
    if (!sampler) {
        return LLAMA_RS_STATUS_INVALID_ARGUMENT;
    }
    try {
        llama_sampler_accept(sampler, token);
        return LLAMA_RS_STATUS_OK;
    } catch (const std::exception &) {
        return LLAMA_RS_STATUS_EXCEPTION;
    } catch (...) {
        return LLAMA_RS_STATUS_EXCEPTION;
    }
}

// Thin pass-through to llama.cpp's common_fit_params (a C++ symbol in libcommon).
// Returns common_params_fit_status as an int: 0 = success, 1 = failure, 2 = error.
extern "C" int llama_rs_fit_params(
    const char * path_model,
    struct llama_model_params * mparams,
    struct llama_context_params * cparams,
    float * tensor_split,
    struct llama_model_tensor_buft_override * tensor_buft_overrides,
    size_t * margins,
    uint32_t n_ctx_min,
    const void * extra,
    enum ggml_log_level log_level) {
    return static_cast<int>(common_fit_params(
        path_model,
        mparams,
        cparams,
        tensor_split,
        tensor_buft_overrides,
        margins,
        n_ctx_min,
        static_cast<const common_fit_extra_model *>(extra),
        log_level));
}

extern "C" void llama_rs_memory_breakdown_print(const struct llama_context * ctx) {
    common_memory_breakdown_print(ctx);
}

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

struct llama_rs_mtp_speculative {
    common_params_speculative params;
    common_speculative * spec = nullptr;
    common_batch batch;
    std::vector<llama_token> prompt;
    std::vector<llama_token> draft;
    size_t last_draft_len = 0;
    bool draft_pending = false;
};

static constexpr llama_seq_id LLAMA_RS_MTP_SEQ_ID = 0;

static bool llama_rs_mtp_batch_compatible(const struct llama_batch & batch) {
    if (batch.n_tokens <= 0 || !batch.token || batch.embd || !batch.pos || !batch.n_seq_id ||
        !batch.seq_id) {
        return false;
    }
    for (int32_t k = 0; k < batch.n_tokens; ++k) {
        if (batch.n_seq_id[k] != 1 || !batch.seq_id[k] ||
            batch.seq_id[k][0] != LLAMA_RS_MTP_SEQ_ID) {
            return false;
        }
    }
    return true;
}

static void llama_rs_assign_tokens(
    std::vector<llama_token> & dst,
    const llama_token * tokens,
    size_t count) {
    if (count == 0) {
        dst.clear();
        return;
    }
    dst.assign(tokens, tokens + count);
}

extern "C" struct llama_rs_mtp_speculative * llama_rs_mtp_speculative_init(
    struct llama_context * ctx_tgt,
    struct llama_context * ctx_dft,
    int32_t n_max,
    int32_t n_min,
    float p_min) {
    if (!ctx_tgt || !ctx_dft || n_max <= 0 || n_min < 0 || n_min > n_max) {
        return nullptr;
    }

    try {
        auto wrapper = std::make_unique<llama_rs_mtp_speculative>();
        wrapper->params.types = { COMMON_SPECULATIVE_TYPE_DRAFT_MTP };
        wrapper->params.draft.ctx_tgt = ctx_tgt;
        wrapper->params.draft.ctx_dft = ctx_dft;
        wrapper->params.draft.n_max = n_max;
        wrapper->params.draft.n_min = n_min;
        wrapper->params.draft.p_min = p_min;
        wrapper->batch = common_batch(ctx_tgt);

        wrapper->spec = common_speculative_init(wrapper->params, 1);
        if (!wrapper->spec) {
            return nullptr;
        }

        return wrapper.release();
    } catch (...) {
        return nullptr;
    }
}

extern "C" void llama_rs_mtp_speculative_free(struct llama_rs_mtp_speculative * spec) {
    if (!spec) {
        return;
    }
    if (spec->spec) {
        common_speculative_free(spec->spec);
        spec->spec = nullptr;
    }
    delete spec;
}

extern "C" llama_rs_status llama_rs_mtp_speculative_begin(
    struct llama_rs_mtp_speculative * spec,
    const llama_token * prompt_tokens,
    size_t prompt_tokens_count) {
    if (!spec || !spec->spec || (!prompt_tokens && prompt_tokens_count > 0)) {
        return LLAMA_RS_STATUS_INVALID_ARGUMENT;
    }

    try {
        llama_rs_assign_tokens(spec->prompt, prompt_tokens, prompt_tokens_count);
        spec->last_draft_len = 0;
        spec->draft_pending = false;
        common_speculative_begin(spec->spec, LLAMA_RS_MTP_SEQ_ID, spec->prompt);
        return LLAMA_RS_STATUS_OK;
    } catch (...) {
        return LLAMA_RS_STATUS_EXCEPTION;
    }
}

extern "C" llama_rs_status llama_rs_mtp_speculative_process(
    struct llama_rs_mtp_speculative * spec,
    const struct llama_batch * batch) {
    if (!spec || !spec->spec || !batch) {
        return LLAMA_RS_STATUS_INVALID_ARGUMENT;
    }
    if (!llama_rs_mtp_batch_compatible(*batch)) {
        return LLAMA_RS_STATUS_INVALID_ARGUMENT;
    }

    try {
        spec->batch.clear();
        for (int32_t k = 0; k < batch->n_tokens; ++k) {
            const bool output = batch->logits ? batch->logits[k] != 0 : k == batch->n_tokens - 1;
            spec->batch.add(batch->token[k], batch->pos[k], LLAMA_RS_MTP_SEQ_ID, output);
        }
        return common_speculative_process(spec->spec, spec->batch)
            ? LLAMA_RS_STATUS_OK
            : LLAMA_RS_STATUS_EXCEPTION;
    } catch (...) {
        return LLAMA_RS_STATUS_EXCEPTION;
    }
}

extern "C" llama_rs_status llama_rs_mtp_speculative_draft(
    struct llama_rs_mtp_speculative * spec,
    llama_pos n_past,
    llama_token id_last,
    const llama_token * prompt_tokens,
    size_t prompt_tokens_count,
    llama_token * out_tokens,
    size_t out_tokens_capacity,
    size_t * out_tokens_count) {
    if (!spec || !spec->spec || (!prompt_tokens && prompt_tokens_count > 0) ||
        !out_tokens_count || n_past < 0) {
        return LLAMA_RS_STATUS_INVALID_ARGUMENT;
    }

    try {
        if (spec->draft_pending) {
            return LLAMA_RS_STATUS_INVALID_ARGUMENT;
        }
        llama_rs_assign_tokens(spec->prompt, prompt_tokens, prompt_tokens_count);
        spec->draft.clear();
        spec->last_draft_len = 0;

        auto & params = common_speculative_get_draft_params(spec->spec, LLAMA_RS_MTP_SEQ_ID);
        params = {
            true,
            spec->params.draft.n_max,
            n_past,
            id_last,
            &spec->prompt,
            &spec->draft,
        };

        common_speculative_draft(spec->spec);

        *out_tokens_count = spec->draft.size();
        if (spec->draft.size() > out_tokens_capacity) {
            return LLAMA_RS_STATUS_ALLOCATION_FAILED;
        }
        if (!spec->draft.empty() && !out_tokens) {
            return LLAMA_RS_STATUS_INVALID_ARGUMENT;
        }
        if (!spec->draft.empty()) {
            std::memcpy(out_tokens, spec->draft.data(), spec->draft.size() * sizeof(llama_token));
        }
        spec->last_draft_len = spec->draft.size();
        spec->draft_pending = !spec->draft.empty();
        return LLAMA_RS_STATUS_OK;
    } catch (...) {
        return LLAMA_RS_STATUS_EXCEPTION;
    }
}

extern "C" llama_rs_status llama_rs_mtp_speculative_accept(
    struct llama_rs_mtp_speculative * spec,
    uint16_t n_accepted) {
    if (!spec || !spec->spec) {
        return LLAMA_RS_STATUS_INVALID_ARGUMENT;
    }
    if (!spec->draft_pending || n_accepted > spec->last_draft_len) {
        return LLAMA_RS_STATUS_INVALID_ARGUMENT;
    }

    try {
        common_speculative_accept(spec->spec, LLAMA_RS_MTP_SEQ_ID, n_accepted);
        spec->last_draft_len = 0;
        spec->draft_pending = false;
        return LLAMA_RS_STATUS_OK;
    } catch (...) {
        return LLAMA_RS_STATUS_EXCEPTION;
    }
}
