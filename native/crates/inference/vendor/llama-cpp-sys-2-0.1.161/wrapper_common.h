// LokLM modification: counts-only GPU observation; see LokLM GPU_OBSERVATION.md and VENDOR_SOURCES.json.
#pragma once

#include "llama.cpp/include/llama.h"

#include <stdbool.h>
#include <stddef.h>

struct llama_model;
struct llama_sampler;
struct llama_rs_mtp_speculative;
struct llama_vocab;

#include "wrapper_utils.h"

#ifdef __cplusplus
extern "C" {
#endif

llama_rs_status llama_rs_json_schema_to_grammar(
    const char * schema_json,
    bool force_gbnf,
    char ** out_grammar);

struct llama_sampler * llama_rs_sampler_init_grammar(
    const struct llama_vocab * vocab,
    const char * grammar_str,
    const char * grammar_root);

struct llama_sampler * llama_rs_sampler_init_grammar_lazy(
    const struct llama_vocab * vocab,
    const char * grammar_str,
    const char * grammar_root,
    const char ** trigger_words,
    size_t num_trigger_words,
    const llama_token * trigger_tokens,
    size_t num_trigger_tokens);

struct llama_sampler * llama_rs_sampler_init_grammar_lazy_patterns(
    const struct llama_vocab * vocab,
    const char * grammar_str,
    const char * grammar_root,
    const char ** trigger_patterns,
    size_t num_trigger_patterns,
    const llama_token * trigger_tokens,
    size_t num_trigger_tokens);

llama_rs_status llama_rs_sampler_accept(struct llama_sampler * sampler, llama_token token);

// Fit model/context params to device memory (wraps llama.cpp's common_fit_params).
// Returns common_params_fit_status as an int: 0 = success, 1 = failure, 2 = error.
int llama_rs_fit_params(
    const char * path_model,
    struct llama_model_params * mparams,
    struct llama_context_params * cparams,
    float * tensor_split,
    struct llama_model_tensor_buft_override * tensor_buft_overrides,
    size_t * margins,
    uint32_t n_ctx_min,
    const void * extra,
    enum ggml_log_level log_level);

void llama_rs_memory_breakdown_print(const struct llama_context * ctx);

// Windows-only same-object model transport. No FILE pointer crosses into Rust.
enum llama_rs_model_file_status {
    LLAMA_RS_FILE_OK = 0,
    LLAMA_RS_FILE_INVALID_HANDLE = 1,
    LLAMA_RS_FILE_DUPLICATE_FAILED = 2,
    LLAMA_RS_FILE_CRT_OPEN_FAILED = 3,
    LLAMA_RS_FILE_STREAM_FAILED = 4,
    LLAMA_RS_FILE_SEEK_FAILED = 5,
    LLAMA_RS_FILE_INVALID_GGUF = 6,
    LLAMA_RS_FILE_SPLIT_UNSUPPORTED = 7,
    LLAMA_RS_FILE_MODEL_FAILED = 8,
    LLAMA_RS_FILE_UNSUPPORTED = 9,
    LLAMA_RS_FILE_EXCEPTION = 10,
    LLAMA_RS_FILE_STATE = 11
};
struct llama_rs_model_file;
enum llama_rs_model_file_status llama_rs_model_file_open_win32(
    void * borrowed_handle, struct llama_rs_model_file ** out);
enum llama_rs_model_file_status llama_rs_model_file_load(
    struct llama_rs_model_file *, struct llama_model_params,
    struct llama_model ** out);
// Caller frees the native model/contexts first. Never frees the original handle.
void llama_rs_model_file_free(struct llama_rs_model_file *);

// Counts-only memory accounting. kind: 1 = no_alloc estimate, 2 = owned
// buffers. Neither includes total driver peak nor proves execution.
struct llama_rs_memory_counts_v1 {
    uint64_t model, context, compute;
};
struct llama_rs_gpu_memory_v1 {
    uint32_t abi_version, kind;
    struct llama_rs_memory_counts_v1 selected, host;
};
bool llama_rs_gpu_memory(const struct llama_context *, ggml_backend_dev_t,
                         struct llama_rs_gpu_memory_v1 *);

// LokLM counts-only observation ABI v1. These are not requested layer counts.
struct llama_rs_gpu_placement_v1 {
    uint32_t abi_version;
    uint64_t allocated_buffer_bytes;
    uint64_t logical_weight_bytes;
    uint64_t weight_tensor_count;
};
struct llama_rs_gpu_execution_v1 {
    uint32_t abi_version;
    uint64_t decode_generation;
    uint64_t completed_matrix_operations;
};
struct llama_rs_gpu_observer;
bool llama_rs_gpu_model_placement(const struct llama_model *, ggml_backend_dev_t,
                                  struct llama_rs_gpu_placement_v1 *);
struct llama_rs_gpu_observer * llama_rs_gpu_observer_new(ggml_backend_dev_t);
bool llama_rs_gpu_observer_set_params(struct llama_rs_gpu_observer *, struct llama_context_params *);
bool llama_rs_gpu_observer_attach(struct llama_rs_gpu_observer *, struct llama_context *);
bool llama_rs_gpu_observer_begin(struct llama_rs_gpu_observer *);
bool llama_rs_gpu_observer_finish(struct llama_rs_gpu_observer *, int decode_status,
                                  struct llama_rs_gpu_execution_v1 *);
// Caller MUST free/synchronize the llama context first, including attach failure.
void llama_rs_gpu_observer_free(struct llama_rs_gpu_observer *);

struct llama_rs_mtp_speculative * llama_rs_mtp_speculative_init(
    struct llama_context * ctx_tgt,
    struct llama_context * ctx_dft,
    int32_t n_max,
    int32_t n_min,
    float p_min);

void llama_rs_mtp_speculative_free(struct llama_rs_mtp_speculative * spec);

llama_rs_status llama_rs_mtp_speculative_begin(
    struct llama_rs_mtp_speculative * spec,
    const llama_token * prompt_tokens,
    size_t prompt_tokens_count);

llama_rs_status llama_rs_mtp_speculative_process(
    struct llama_rs_mtp_speculative * spec,
    const struct llama_batch * batch);

llama_rs_status llama_rs_mtp_speculative_draft(
    struct llama_rs_mtp_speculative * spec,
    llama_pos n_past,
    llama_token id_last,
    const llama_token * prompt_tokens,
    size_t prompt_tokens_count,
    llama_token * out_tokens,
    size_t out_tokens_capacity,
    size_t * out_tokens_count);

llama_rs_status llama_rs_mtp_speculative_accept(
    struct llama_rs_mtp_speculative * spec,
    uint16_t n_accepted);

void llama_rs_string_free(char * ptr);

#ifdef __cplusplus
}
#endif
