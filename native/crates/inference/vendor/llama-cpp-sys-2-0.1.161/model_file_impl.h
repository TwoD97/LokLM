// LokLM same-open-object transport. CRT stream never leaves this native module.
#pragma once
#include "model_file_state.h"
#include <initializer_list>
#if defined(_WIN32)
#include "model_file_crt.h"
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <io.h>
#include <fcntl.h>
#include <cstdio>
#include "llama.cpp/ggml/include/gguf.h"

struct llama_rs_win_file_ops {
    using Handle = HANDLE;
    using Stream = FILE;
    static Handle invalid() { return INVALID_HANDLE_VALUE; }
    static bool valid_source(Handle h) {
        if (!h || h == INVALID_HANDLE_VALUE || GetFileType(h) != FILE_TYPE_DISK) { return false; }
        BY_HANDLE_FILE_INFORMATION info{};
        return GetFileInformationByHandle(h, &info) && !(info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY);
    }
    static bool duplicate(Handle source, Handle & out) {
        HANDLE copy = INVALID_HANDLE_VALUE;
        if (!DuplicateHandle(GetCurrentProcess(), source, GetCurrentProcess(), &copy,
                0, FALSE, DUPLICATE_SAME_ACCESS)) { return false; }
        out = copy;
        return true;
    }
    static bool same_object(Handle a, Handle b) {
        BY_HANDLE_FILE_INFORMATION x{}, y{};
        return valid_source(b) && GetFileInformationByHandle(a, &x) && GetFileInformationByHandle(b, &y)
            && x.dwVolumeSerialNumber == y.dwVolumeSerialNumber
            && x.nFileIndexHigh == y.nFileIndexHigh && x.nFileIndexLow == y.nFileIndexLow;
    }
    static int open_descriptor(Handle h) {
        // Only a successfully duplicated, type-checked live disk handle arrives.
        return _open_osfhandle(reinterpret_cast<intptr_t>(h), _O_RDONLY | _O_BINARY);
    }
    static Stream * open_stream(int fd) { return _fdopen(fd, "rb"); }
    static bool unbuffered(Stream * fp) { return setvbuf(fp, nullptr, _IONBF, 0) == 0; }
    static bool rewind(Stream * fp) {
        clearerr(fp);
        return _fseeki64(fp, 0, SEEK_SET) == 0;
    }
    static void close_handle(Handle h) noexcept { CloseHandle(h); }
    static void close_descriptor(int fd) noexcept { _close(fd); }
    static void close_stream(Stream * fp) noexcept { fclose(fp); }
    static llama_rs_model_file_status check_gguf(Stream * fp) {
        const gguf_init_params params{true, nullptr};
        std::unique_ptr<gguf_context, decltype(&gguf_free)> metadata(
            gguf_init_from_file_ptr(fp, params), gguf_free);
        if (!metadata) { return LLAMA_RS_FILE_INVALID_GGUF; }
        // Reject the metadata itself, regardless of type/value. Never use a typed
        // getter on an unvalidated type, or infer/reopen companion filenames.
        for (const char * key : {"split.count", "split.no", "split.tensors.count"}) {
            if (gguf_find_key(metadata.get(), key) >= 0) { return LLAMA_RS_FILE_SPLIT_UNSUPPORTED; }
        }
        return LLAMA_RS_FILE_OK;
    }
    static llama_model * load_model(Stream * fp, llama_model_params params) {
        return llama_model_load_from_file_ptr(fp, params);
    }
};

struct llama_rs_model_file { std::unique_ptr<llama_rs_file_owner<llama_rs_win_file_ops>> owner; };

extern "C" llama_rs_model_file_status llama_rs_model_file_open_win32(void * source, llama_rs_model_file ** out) {
    if (!out) { return LLAMA_RS_FILE_STATE; }
    *out = nullptr;
    try {
        auto value = std::make_unique<llama_rs_model_file>();
        const auto status = llama_rs_file_open<llama_rs_win_file_ops>(source, value->owner);
        if (status != LLAMA_RS_FILE_OK) { return status; }
        *out = value.release();
        return LLAMA_RS_FILE_OK;
    } catch (...) { return LLAMA_RS_FILE_EXCEPTION; }
}
extern "C" llama_rs_model_file_status llama_rs_model_file_load(
        llama_rs_model_file * source, llama_model_params params, llama_model ** out) {
    return llama_rs_file_load<llama_rs_win_file_ops>(source ? source->owner.get() : nullptr, params, out);
}
extern "C" void llama_rs_model_file_free(llama_rs_model_file * source) { delete source; }
#else
// Unsupported targets keep historical APIs, but cannot call this bridge.
extern "C" llama_rs_model_file_status llama_rs_model_file_open_win32(void *, llama_rs_model_file ** out) {
    if (out) { *out = nullptr; }
    return LLAMA_RS_FILE_UNSUPPORTED;
}
extern "C" llama_rs_model_file_status llama_rs_model_file_load(
        llama_rs_model_file *, llama_model_params, llama_model ** out) {
    if (out) { *out = nullptr; }
    return LLAMA_RS_FILE_UNSUPPORTED;
}
extern "C" void llama_rs_model_file_free(llama_rs_model_file *) {}
#endif
