// Production ownership algorithm with dependency doubles, never fake CRT fds.
#include "../wrapper_common.h"
#include "../model_file_state.h"
#include <cassert>
#include <stdexcept>
#ifdef NDEBUG
#error "Ownership fixtures require assertions"
#endif

struct llama_model {};
struct Fake {
    using Handle = int;
    struct Stream {};
    static inline Stream stream;
    static inline llama_model model;
    static inline int fault = 0, handles = 0, descriptors = 0, streams = 0;
    static inline int closes = 0, loads = 0, seeks = 0;
    static inline bool model_alive = false;
    static Handle invalid() { return -1; }
    static bool valid_source(Handle h) { return h == 42; }
    static bool duplicate(Handle, Handle & out) {
        if (fault == 1) { return false; }
        out = 43; ++handles; return true;
    }
    static bool same_object(Handle, Handle) { return fault != 2; }
    static int open_descriptor(Handle h) {
        assert(h == 43 && handles == 1);
        if (fault == 3) { return -1; }
        if (fault == 4) { throw std::runtime_error("synthetic"); }
        --handles; ++descriptors; return 0; // fd zero is a successful adoption
    }
    static Stream * open_stream(int fd) {
        assert(fd == 0 && descriptors == 1);
        if (fault == 5) { return nullptr; }
        if (fault == 6) { throw std::runtime_error("synthetic"); }
        --descriptors; ++streams; return &stream;
    }
    static bool unbuffered(Stream *) { return fault != 7; }
    static bool rewind(Stream *) {
        ++seeks;
        return !((fault == 8 && seeks == 1) || (fault == 9 && seeks == 2)
            || (fault == 10 && seeks == 3));
    }
    static void close_handle(Handle h) noexcept { assert(h == 43 && handles == 1); --handles; ++closes; }
    static void close_descriptor(int fd) noexcept { assert(fd == 0 && descriptors == 1); --descriptors; ++closes; }
    static void close_stream(Stream * s) noexcept {
        assert(s == &stream && streams == 1 && !model_alive); --streams; ++closes;
    }
    static llama_rs_model_file_status check_gguf(Stream *) {
        if (fault == 11) { return LLAMA_RS_FILE_INVALID_GGUF; }
        if (fault == 12) { return LLAMA_RS_FILE_SPLIT_UNSUPPORTED; }
        if (fault == 13) { throw std::runtime_error("synthetic"); }
        return LLAMA_RS_FILE_OK;
    }
    static llama_model * load_model(Stream *, llama_model_params) {
        ++loads;
        if (fault == 14) { return nullptr; }
        if (fault == 15) { throw std::runtime_error("synthetic"); }
        model_alive = true; return &model;
    }
    static void reset(int f) {
        assert(handles == 0 && descriptors == 0 && streams == 0 && !model_alive);
        fault = f; closes = loads = seeks = 0;
    }
};

int main() {
    using Owner = llama_rs_file_owner<Fake>;
    std::unique_ptr<Owner> owner;
    assert(llama_rs_file_open<Fake>(-1, owner) == LLAMA_RS_FILE_INVALID_HANDLE);
    assert(!owner && Fake::closes == 0);
    const llama_rs_model_file_status expected[] = {
        LLAMA_RS_FILE_OK, LLAMA_RS_FILE_DUPLICATE_FAILED, LLAMA_RS_FILE_INVALID_HANDLE,
        LLAMA_RS_FILE_CRT_OPEN_FAILED, LLAMA_RS_FILE_EXCEPTION, LLAMA_RS_FILE_STREAM_FAILED,
        LLAMA_RS_FILE_EXCEPTION, LLAMA_RS_FILE_STREAM_FAILED, LLAMA_RS_FILE_SEEK_FAILED,
        LLAMA_RS_FILE_SEEK_FAILED, LLAMA_RS_FILE_SEEK_FAILED, LLAMA_RS_FILE_INVALID_GGUF,
        LLAMA_RS_FILE_SPLIT_UNSUPPORTED, LLAMA_RS_FILE_EXCEPTION, LLAMA_RS_FILE_MODEL_FAILED,
        LLAMA_RS_FILE_EXCEPTION
    };
    for (int fault = 0; fault <= 15; ++fault) {
        Fake::reset(fault);
        auto status = llama_rs_file_open<Fake>(42, owner);
        if (status == LLAMA_RS_FILE_OK) {
            llama_model * model = nullptr;
            assert(llama_rs_file_load<Fake>(owner.get(), {}, nullptr) == LLAMA_RS_FILE_STATE);
            status = llama_rs_file_load<Fake>(owner.get(), {}, &model);
            if (status == LLAMA_RS_FILE_OK) {
                assert(model == &Fake::model && Fake::model_alive);
                // Simulated model destructor must precede stream destruction.
                Fake::model_alive = false;
            } else { assert(model == nullptr); }
            model = &Fake::model;
            assert(llama_rs_file_load<Fake>(owner.get(), {}, &model) == LLAMA_RS_FILE_STATE);
            assert(model == nullptr);
            owner.reset();
        }
        assert(status == expected[fault]);
        assert(!owner && Fake::handles == 0 && Fake::descriptors == 0 && Fake::streams == 0);
        assert(Fake::closes == (fault == 1 ? 0 : 1));
        assert(Fake::loads == ((fault == 0 || fault >= 14) ? 1 : 0));
    }
    llama_model * model = &Fake::model;
    assert(llama_rs_file_load<Fake>(nullptr, {}, &model) == LLAMA_RS_FILE_STATE && !model);
}
