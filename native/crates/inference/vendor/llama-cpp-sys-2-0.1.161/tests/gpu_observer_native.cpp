// Native dependency-mocked tests of the SAME implementation included by wrapper_common.cpp.
// No backend/model/runtime library is linked. These are not engine/driver ABI tests.
#include "../wrapper_common.h"
#include "../llama.cpp/ggml/src/ggml-backend-impl.h"
#include <array>
#include <cassert>
#include <memory>
#include <string>
#include <thread>
#include <unordered_map>
#include <vector>
#ifdef NDEBUG
#error "Observer native mocks require assertions enabled"
#endif

struct ggml_backend_sched { std::unordered_map<ggml_tensor *, ggml_backend_t> assigned; };
struct llama_model { std::vector<std::pair<std::string, ggml_tensor *>> tensors_by_name; };
struct llama_context {
    llama_context_params params{};
    ggml_backend_sched sched;
    bool * destroyed = nullptr;
    const llama_context_params & get_cparams() const { return params; }
    ggml_backend_sched_t get_sched() { return &sched; }
    ~llama_context() {
        // Test double for synchronous native teardown: callback storage must live.
        if (params.cb_eval) { assert(params.cb_eval(nullptr, false, params.cb_eval_user_data)); }
        if (destroyed) { *destroyed = true; }
    }
};

extern "C" enum ggml_backend_dev_type ggml_backend_dev_type(ggml_backend_dev_t dev) {
    return *static_cast<enum ggml_backend_dev_type *>(dev->context);
}
extern "C" bool ggml_backend_buffer_is_host(ggml_backend_buffer_t buffer) {
    return buffer->buft->context != nullptr; // test host/pinned-host marker
}
extern "C" ggml_backend_buffer_usage ggml_backend_buffer_get_usage(ggml_backend_buffer_t buffer) {
    return buffer->usage;
}
extern "C" ggml_backend_buffer_type_t ggml_backend_buffer_get_type(ggml_backend_buffer_t buffer) { return buffer->buft; }
extern "C" ggml_backend_dev_t ggml_backend_buft_get_device(ggml_backend_buffer_type_t buft) { return buft->device; }
extern "C" size_t ggml_backend_buffer_get_size(ggml_backend_buffer_t buffer) { return buffer->size; }
extern "C" size_t ggml_nbytes(const ggml_tensor * tensor) { return tensor->nb[0]; } // explicit byte budget
extern "C" ggml_backend_dev_t ggml_backend_get_device(ggml_backend_t backend) { return backend->device; }
extern "C" ggml_backend_t ggml_backend_sched_get_tensor_backend(ggml_backend_sched_t sched, ggml_tensor * node) {
    auto found = sched->assigned.find(node);
    return found == sched->assigned.end() ? nullptr : found->second;
}

#include "../gpu_observer_impl.h"

using Observer = std::unique_ptr<llama_rs_gpu_observer, decltype(&llama_rs_gpu_observer_free)>;
static Observer make_observer(ggml_backend_dev_t dev) {
    Observer observer(llama_rs_gpu_observer_new(dev), llama_rs_gpu_observer_free);
    assert(observer);
    return observer;
}
static bool unrelated_callback(ggml_tensor *, bool, void *) { return true; }

static void callback_tests(ggml_backend_dev_t gpu, ggml_backend_dev_t other) {
    {
        auto observer = make_observer(gpu);
        llama_context_params params{};
        params.cb_eval = unrelated_callback;
        assert(!llama_rs_gpu_observer_set_params(observer.get(), &params));
        assert(params.cb_eval == unrelated_callback);
        assert(!params.cb_eval_user_data);
        assert(!llama_rs_gpu_observer_begin(observer.get()));
    }
    {
        auto observer = make_observer(gpu);
        bool destroyed = false;
        auto context = std::make_unique<llama_context>();
        context->destroyed = &destroyed;
        assert(llama_rs_gpu_observer_set_params(observer.get(), &context->params));
        context->params.cb_eval = unrelated_callback; // attach rejects changed constructor params
        assert(!llama_rs_gpu_observer_attach(observer.get(), context.get()));
        context.reset();
        assert(destroyed);
        observer.reset();
    }
    {
        int existing = 1;
        auto observer = make_observer(gpu);
        llama_context_params params{};
        params.cb_eval_user_data = &existing;
        assert(!llama_rs_gpu_observer_set_params(observer.get(), &params));
        assert(params.cb_eval_user_data == &existing && !params.cb_eval);
    }
    {
        auto observer = make_observer(gpu);
        llama_context_params params{};
        assert(llama_rs_gpu_observer_set_params(observer.get(), &params));
        assert(!llama_rs_gpu_observer_attach(observer.get(), nullptr)); // constructor failed
        assert(!llama_rs_gpu_observer_begin(observer.get()));
    }
    {
        auto observer = make_observer(gpu);
        llama_context_params params{};
        assert(llama_rs_gpu_observer_set_params(observer.get(), &params));
        llama_context wrong;
        assert(!llama_rs_gpu_observer_attach(observer.get(), &wrong));
        assert(!llama_rs_gpu_observer_begin(observer.get()));
    }
    {
        auto observer = make_observer(gpu);
        bool destroyed = false;
        auto context = std::make_unique<llama_context>();
        context->destroyed = &destroyed;
        assert(llama_rs_gpu_observer_set_params(observer.get(), &context->params));
        // Constructor/reservation callback cannot establish evidence before attach.
        ggml_tensor node{}; node.op = GGML_OP_MUL_MAT;
        const auto callback = context->params.cb_eval;
        auto * userdata = context->params.cb_eval_user_data;
        assert(!callback(&node, true, userdata));
        assert(llama_rs_gpu_observer_attach(observer.get(), context.get()));
        ggml_backend backend{}; backend.device = gpu;
        ggml_backend wrong_backend{}; wrong_backend.device = other;
        context->sched.assigned[&node] = &backend;
        llama_rs_gpu_execution_v1 output{};
        assert(llama_rs_gpu_observer_begin(observer.get()));
        assert(callback(&node, true, userdata));
        assert(callback(&node, false, userdata)); // must be true after completion
        assert(llama_rs_gpu_observer_finish(observer.get(), 0, &output));
        assert(output.decode_generation == 1 && output.completed_matrix_operations == 1);
        assert(!llama_rs_gpu_observer_finish(observer.get(), 0, &output));
        assert(output.abi_version == 0); // duplicate cannot return previous proof

        assert(llama_rs_gpu_observer_begin(observer.get()));
        assert(callback(&node, true, userdata));
        context->sched.assigned[&node] = &wrong_backend;
        assert(callback(&node, false, userdata)); // poisoned post still returns true
        assert(!llama_rs_gpu_observer_finish(observer.get(), 0, &output));
        assert(output.abi_version == 0);

        assert(llama_rs_gpu_observer_begin(observer.get()));
        assert(!callback(&node, true, userdata)); // wrong device cannot arm
        assert(!llama_rs_gpu_observer_finish(observer.get(), 0, &output));
        context->sched.assigned[&node] = &backend;
        node.op = GGML_OP_CPY;
        assert(llama_rs_gpu_observer_begin(observer.get()));
        assert(!callback(&node, true, userdata)); // copy does not qualify
        assert(!llama_rs_gpu_observer_finish(observer.get(), 0, &output));

        node.op = GGML_OP_MUL_MAT_ID;
        assert(llama_rs_gpu_observer_begin(observer.get()));
        assert(callback(&node, true, userdata));
        assert(callback(&node, false, userdata));
        assert(!llama_rs_gpu_observer_finish(observer.get(), -1, &output)); // later error
        assert(llama_rs_gpu_observer_begin(observer.get()));
        assert(callback(&node, true, userdata));
        assert(callback(&node, false, userdata));
        assert(llama_rs_gpu_observer_finish(observer.get(), 0, &output)); // clean retry

        context.reset(); // its mock teardown executes the actual callback while owner lives
        assert(destroyed);
        observer.reset(); // no pointers/callbacks used after this
    }
}

static ggml_tensor weight(void * data, size_t bytes, ggml_backend_buffer_t buffer) {
    ggml_tensor tensor{};
    tensor.data = data;
    tensor.nb[0] = bytes;
    tensor.buffer = buffer;
    return tensor;
}

static void placement_tests(ggml_backend_dev_t gpu, ggml_backend_dev_t other) {
    std::array<unsigned char, 128> data{};
    ggml_backend_buffer_type buft{}; buft.device = gpu;
    ggml_backend_buffer buffer{};
    buffer.buft = &buft; buffer.size = data.size(); buffer.usage = GGML_BACKEND_BUFFER_USAGE_WEIGHTS;
    auto first = weight(data.data(), 16, &buffer);
    auto second = weight(data.data() + 16, 16, &buffer);
    auto tied = weight(data.data(), 16, &buffer); // distinct tensor, same data region
    ggml_tensor view{}; view.view_src = &first;
    llama_model model;
    model.tensors_by_name = {{"first", &first}, {"same-root", &first}, {"tied", &tied}, {"view", &view}, {"second", &second}};
    llama_rs_gpu_placement_v1 output{};
    assert(llama_rs_gpu_model_placement(&model, gpu, &output));
    assert(output.allocated_buffer_bytes == 128 && output.logical_weight_bytes == 32 && output.weight_tensor_count == 2);
    assert(!llama_rs_gpu_model_placement(&model, other, &output));
    assert(output.abi_version == 0);

    buft.context = &data; // pinned-host buffer still names GPU: excluded
    assert(!llama_rs_gpu_model_placement(&model, gpu, &output));
    buft.context = nullptr;
    buffer.usage = GGML_BACKEND_BUFFER_USAGE_COMPUTE;
    assert(!llama_rs_gpu_model_placement(&model, gpu, &output));
    buffer.usage = GGML_BACKEND_BUFFER_USAGE_WEIGHTS;
    second.data = data.data() + 8; // partial overlap
    assert(!llama_rs_gpu_model_placement(&model, gpu, &output));
    second.data = data.data() + 16;
    tied.nb[0] = 8; // same start, different end also ambiguous
    assert(!llama_rs_gpu_model_placement(&model, gpu, &output));
    tied.nb[0] = 16;
    view.view_src = &view; // cycle
    assert(!llama_rs_gpu_model_placement(&model, gpu, &output));
    view.view_src = &first;
    first.data = nullptr; // metadata-only no_alloc is not placement
    assert(!llama_rs_gpu_model_placement(&model, gpu, &output));
    first.data = data.data();
    first.buffer = nullptr;
    assert(!llama_rs_gpu_model_placement(&model, gpu, &output));
    first.buffer = &buffer;
    first.data = reinterpret_cast<void *>(std::numeric_limits<uintptr_t>::max() - 3);
    assert(!llama_rs_gpu_model_placement(&model, gpu, &output)); // never dereferenced
    first.data = data.data();
    ggml_backend_buffer second_buffer = buffer;
    second.buffer = &second_buffer;
    buffer.size = std::numeric_limits<size_t>::max();
    assert(!llama_rs_gpu_model_placement(&model, gpu, &output)); // backing count overflow
    buffer.size = data.size(); second.buffer = &buffer;
    assert(llama_rs_gpu_model_placement(&model, gpu, &output)); // clean recovery
}

int main() {
    enum ggml_backend_dev_type gpu_kind = GGML_BACKEND_DEVICE_TYPE_GPU;
    enum ggml_backend_dev_type cpu_kind = GGML_BACKEND_DEVICE_TYPE_CPU;
    ggml_backend_device gpu{}; gpu.context = &gpu_kind;
    ggml_backend_device other{}; other.context = &gpu_kind;
    ggml_backend_device cpu{}; cpu.context = &cpu_kind;
    assert(!llama_rs_gpu_observer_new(&cpu));
    callback_tests(&gpu, &other);
    placement_tests(&gpu, &other);
    // Independent contexts may run concurrently without shared observation state.
    auto concurrent = [&gpu]() {
        auto observer = make_observer(&gpu);
        auto context = std::make_unique<llama_context>();
        assert(llama_rs_gpu_observer_set_params(observer.get(), &context->params));
        assert(llama_rs_gpu_observer_attach(observer.get(), context.get()));
        ggml_backend backend{}; backend.device = &gpu;
        ggml_tensor node{}; node.op = GGML_OP_MUL_MAT;
        context->sched.assigned[&node] = &backend;
        for (uint64_t generation = 1; generation <= 100; ++generation) {
            assert(llama_rs_gpu_observer_begin(observer.get()));
            assert(context->params.cb_eval(&node, true, observer.get()));
            assert(context->params.cb_eval(&node, false, observer.get()));
            llama_rs_gpu_execution_v1 result{};
            assert(llama_rs_gpu_observer_finish(observer.get(), 0, &result));
            assert(result.decode_generation == generation);
        }
    };
    std::thread first(concurrent), second(concurrent);
    first.join(); second.join();
}
