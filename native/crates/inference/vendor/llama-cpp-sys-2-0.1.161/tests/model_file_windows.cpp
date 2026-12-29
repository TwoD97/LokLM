// REAL Win32 + CRT transport; metadata/model dependency doubles explicitly below.
// This is not a GGUF parser, model, mmap or GPU integration test.
#define _CRT_SECURE_NO_WARNINGS
#include "../wrapper_common.h"
#include "../model_file_impl.h"
#include <cassert>
#include <cstring>
#include <string>
#ifdef NDEBUG
#error "Transport fixtures require assertions"
#endif

static constexpr unsigned char content[] = {'G','G','U','F',0,13,10,0xc3,0xa4,0xf0,0x9f,0x8c,0x8d};
struct gguf_context {};
struct llama_model { FILE * borrowed; };
static int metadata_mode = 0, model_mode = 0, model_calls = 0;
static void verify_bytes(FILE * fp) {
    unsigned char actual[sizeof(content)]{};
    assert(fread(actual, 1, sizeof(actual), fp) == sizeof(actual));
    assert(std::memcmp(actual, content, sizeof(content)) == 0);
}
extern "C" gguf_context * gguf_init_from_file_ptr(FILE * fp, gguf_init_params params) {
    assert(params.no_alloc && params.ctx == nullptr);
    verify_bytes(fp);
    return metadata_mode == 1 ? nullptr : new gguf_context;
}
extern "C" void gguf_free(gguf_context * value) { delete value; }
extern "C" int64_t gguf_find_key(const gguf_context *, const char * key) {
    const char * keys[] = {"split.count", "split.no", "split.tensors.count"};
    return metadata_mode >= 2 && metadata_mode <= 4 && std::strcmp(key, keys[metadata_mode - 2]) == 0 ? 0 : -1;
}
extern "C" llama_model * llama_model_load_from_file_ptr(FILE * fp, llama_model_params) {
    ++model_calls;
    verify_bytes(fp);
    return model_mode == 1 ? nullptr : new llama_model{fp};
}
static void destroy_model(llama_model * model) {
    // Native model cleanup can still use the borrowed stream. No earlier fclose.
    assert(_fseeki64(model->borrowed, 0, SEEK_SET) == 0);
    verify_bytes(model->borrowed);
    delete model;
}
static void write_new(const std::wstring & path, const void * bytes, DWORD len) {
    HANDLE h = CreateFileW(path.c_str(), GENERIC_WRITE, 0, nullptr, CREATE_NEW, FILE_ATTRIBUTE_NORMAL, nullptr);
    assert(h != INVALID_HANDLE_VALUE);
    DWORD written = 0;
    assert(WriteFile(h, bytes, len, &written, nullptr) && written == len);
    assert(CloseHandle(h));
}
int main() {
    wchar_t temp[MAX_PATH]{};
    assert(GetTempPathW(MAX_PATH, temp) > 0);
    const auto root = std::wstring(temp) + L"loklm-file-" + std::to_wstring(GetCurrentProcessId())
        + L"-" + std::to_wstring(GetTickCount64());
    const auto slot = root + L"/Quelle-ä", moved = root + L"/Original-🌍";
    const auto path = slot + L"/synthetic.gguf", retained = moved + L"/synthetic.gguf";
    assert(CreateDirectoryW(root.c_str(), nullptr));
    assert(CreateDirectoryW(slot.c_str(), nullptr));
    write_new(path, content, static_cast<DWORD>(sizeof(content)));
    HANDLE original = CreateFileW(path.c_str(), GENERIC_READ, FILE_SHARE_READ, nullptr, OPEN_EXISTING,
        FILE_ATTRIBUTE_NORMAL, nullptr);
    assert(original != INVALID_HANDLE_VALUE);
    // Ancestor rebinding is a separate actual OS check, never assumed possible.
    const bool renamed = MoveFileExW(slot.c_str(), moved.c_str(), 0) != 0;
    if (renamed) {
        assert(CreateDirectoryW(slot.c_str(), nullptr));
        write_new(path, "replacement", 11);
        puts("actual ancestor rebind exercised");
    } else { puts("SKIP ancestor rename: filesystem denied; same-handle CRT tests still run"); }

    llama_rs_model_file * owner = nullptr;
    assert(llama_rs_model_file_open_win32(nullptr, &owner) == LLAMA_RS_FILE_INVALID_HANDLE && !owner);
    assert(llama_rs_model_file_open_win32(INVALID_HANDLE_VALUE, &owner) == LLAMA_RS_FILE_INVALID_HANDLE);
    assert(llama_rs_model_file_open_win32(original, nullptr) == LLAMA_RS_FILE_STATE);
    HANDLE read_pipe = nullptr, write_pipe = nullptr;
    assert(CreatePipe(&read_pipe, &write_pipe, nullptr, 0));
    assert(llama_rs_model_file_open_win32(read_pipe, &owner) == LLAMA_RS_FILE_INVALID_HANDLE);
    assert(CloseHandle(read_pipe) && CloseHandle(write_pipe));

    for (int mode = 0; mode < 6; ++mode) {
        metadata_mode = mode <= 4 ? mode : 0;
        model_mode = mode == 5 ? 1 : 0;
        const int before = model_calls;
        assert(llama_rs_model_file_open_win32(original, &owner) == LLAMA_RS_FILE_OK && owner);
        llama_model * model = nullptr;
        const auto status = llama_rs_model_file_load(owner, {}, &model);
        if (mode == 0) {
            assert(status == LLAMA_RS_FILE_OK && model);
            destroy_model(model);
        } else {
            const auto expected = mode == 1 ? LLAMA_RS_FILE_INVALID_GGUF
                : mode == 5 ? LLAMA_RS_FILE_MODEL_FAILED : LLAMA_RS_FILE_SPLIT_UNSUPPORTED;
            assert(status == expected && !model);
        }
        assert(model_calls - before == (mode == 0 || mode == 5 ? 1 : 0));
        assert(llama_rs_model_file_load(owner, {}, &model) == LLAMA_RS_FILE_STATE && !model);
        llama_rs_model_file_free(owner);
        owner = nullptr;
        LARGE_INTEGER start{};
        assert(SetFilePointerEx(original, start, nullptr, FILE_BEGIN));
        unsigned char read[sizeof(content)]{}; DWORD count = 0;
        assert(ReadFile(original, read, static_cast<DWORD>(sizeof(read)), &count, nullptr));
        assert(count == sizeof(content) && std::memcmp(read, content, sizeof(content)) == 0);
    }
    // Warmed, isolated process: repeated metadata-only failures must not retain
    // native handles. CRT descriptor zero itself is covered by injected Ops.
    DWORD before_handles = 0, after_handles = 0;
    assert(GetProcessHandleCount(GetCurrentProcess(), &before_handles));
    metadata_mode = 2;
    for (int n = 0; n < 32; ++n) {
        assert(llama_rs_model_file_open_win32(original, &owner) == LLAMA_RS_FILE_OK);
        llama_model * model = nullptr;
        assert(llama_rs_model_file_load(owner, {}, &model) == LLAMA_RS_FILE_SPLIT_UNSUPPORTED && !model);
        llama_rs_model_file_free(owner);
        owner = nullptr;
    }
    assert(GetProcessHandleCount(GetCurrentProcess(), &after_handles));
    assert(before_handles == after_handles);
    llama_rs_model_file_free(nullptr);
    assert(CloseHandle(original));
    assert(DeleteFileW(path.c_str()));
    assert(RemoveDirectoryW(slot.c_str()));
    if (renamed) { assert(DeleteFileW(retained.c_str())); assert(RemoveDirectoryW(moved.c_str())); }
    assert(RemoveDirectoryW(root.c_str()));
    puts("real Win32/CRT ownership passed; GGUF and model calls are doubles");
}
