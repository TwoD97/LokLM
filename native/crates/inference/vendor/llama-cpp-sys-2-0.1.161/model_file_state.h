// LokLM private ownership algorithm. Tests substitute dependencies, never CRT state.
#pragma once
#include <memory>

template<class Ops> struct llama_rs_file_owner {
    using Handle = typename Ops::Handle;
    using Stream = typename Ops::Stream;
    Handle duplicate = Ops::invalid();
    int descriptor = -1;
    Stream * stream = nullptr;
    bool consumed = false;

    llama_rs_file_owner() = default;
    llama_rs_file_owner(const llama_rs_file_owner &) = delete;
    llama_rs_file_owner & operator=(const llama_rs_file_owner &) = delete;
    ~llama_rs_file_owner() noexcept {
        // Exactly one owner per transition. fclose owns fd and duplicate;
        // _close owns duplicate; neither path ever closes the borrowed original.
        if (stream) { Ops::close_stream(stream); }
        else if (descriptor >= 0) { Ops::close_descriptor(descriptor); }
        else if (duplicate != Ops::invalid()) { Ops::close_handle(duplicate); }
    }
};

template<class Ops> static llama_rs_model_file_status llama_rs_file_open(
        typename Ops::Handle source, std::unique_ptr<llama_rs_file_owner<Ops>> & out) {
    out.reset();
    try {
        if (!Ops::valid_source(source)) { return LLAMA_RS_FILE_INVALID_HANDLE; }
        auto owner = std::make_unique<llama_rs_file_owner<Ops>>();
        if (!Ops::duplicate(source, owner->duplicate)) { return LLAMA_RS_FILE_DUPLICATE_FAILED; }
        if (!Ops::same_object(source, owner->duplicate)) { return LLAMA_RS_FILE_INVALID_HANDLE; }
        owner->descriptor = Ops::open_descriptor(owner->duplicate);
        if (owner->descriptor < 0) { return LLAMA_RS_FILE_CRT_OPEN_FAILED; }
        owner->duplicate = Ops::invalid(); // descriptor owns it, including fd 0
        owner->stream = Ops::open_stream(owner->descriptor);
        if (!owner->stream) { return LLAMA_RS_FILE_STREAM_FAILED; }
        owner->descriptor = -1; // stream owns descriptor
        if (!Ops::unbuffered(owner->stream)) { return LLAMA_RS_FILE_STREAM_FAILED; }
        if (!Ops::rewind(owner->stream)) { return LLAMA_RS_FILE_SEEK_FAILED; }
        out = std::move(owner);
        return LLAMA_RS_FILE_OK;
    } catch (...) { return LLAMA_RS_FILE_EXCEPTION; }
}

template<class Ops> static llama_rs_model_file_status llama_rs_file_load(
        llama_rs_file_owner<Ops> * owner, llama_model_params params, llama_model ** out) {
    if (!out) { return LLAMA_RS_FILE_STATE; }
    *out = nullptr;
    try {
        if (!owner || !owner->stream || owner->consumed) { return LLAMA_RS_FILE_STATE; }
        // Success and failure both consume this stream's one load attempt.
        owner->consumed = true;
        if (!Ops::rewind(owner->stream)) { return LLAMA_RS_FILE_SEEK_FAILED; }
        const auto checked = Ops::check_gguf(owner->stream);
        if (checked != LLAMA_RS_FILE_OK) { return checked; }
        if (!Ops::rewind(owner->stream)) { return LLAMA_RS_FILE_SEEK_FAILED; }
        auto * model = Ops::load_model(owner->stream, params);
        if (!model) { return LLAMA_RS_FILE_MODEL_FAILED; }
        *out = model;
        return LLAMA_RS_FILE_OK;
    } catch (...) { return LLAMA_RS_FILE_EXCEPTION; }
}
