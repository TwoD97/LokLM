//! LokLM's counts-only, per-context observation extension for the pinned runtime.
//! Allocation is distinct from successful selected-device matrix computation.
//! No public constructor can mint an execution observation from a snapshot.

use std::cell::Cell;
use std::marker::PhantomData;
use std::ptr::NonNull;

use llama_cpp_sys_2 as sys;

/// Existing decode/encode error signatures use `Unknown` with this value when
/// the observed context cannot prove its required GPU computation.
pub const GPU_OBSERVATION_ERROR: i32 = -32_001;

/// Failures contain no paths, prompt contents, addresses or tensor names.
#[derive(Debug, Eq, PartialEq, thiserror::Error)]
pub enum GpuObservationError {
    /// Explicit device index is absent or is not a GPU.
    #[error("Selected GPU is unavailable")]
    DeviceUnavailable,
    /// Counts could not establish actual nonhost weight placement.
    #[error("GPU model placement could not be verified")]
    PlacementUnavailable,
    /// Allocation of the observer failed.
    #[error("GPU observer allocation failed")]
    ObserverAllocation,
    /// Existing callbacks must not be overwritten or leaked.
    #[error("Context already has an evaluation callback")]
    ExistingCallback,
    /// Native context creation failed.
    #[error("Observed context creation failed")]
    ContextCreation,
    /// Binding context and observer failed.
    #[error("GPU observer attachment failed")]
    ObserverAttachment,
}

/// Counts of actual selected-device nonhost weight buffers, not a layer claim.
#[derive(Debug)]
pub struct GpuPlacement {
    allocated_buffer_bytes: u64,
    logical_weight_bytes: u64,
    weight_tensor_count: u64,
}

impl GpuPlacement {
    /// Actual unique backing buffer allocations; distinct from logical weights.
    #[must_use]
    pub fn allocated_buffer_bytes(&self) -> u64 {
        self.allocated_buffer_bytes
    }
    /// Logical bytes deduplicated across tied/viewed weights.
    #[must_use]
    pub fn logical_weight_bytes(&self) -> u64 {
        self.logical_weight_bytes
    }
    /// Unique selected-device weight regions, excluding views/ties.
    #[must_use]
    pub fn weight_tensor_count(&self) -> u64 {
        self.weight_tensor_count
    }
}

/// Borrowed from a context; cannot be constructed, cloned or supplied as proof
/// to another context. Generation is local to that context, not a global ID.
#[derive(Debug)]
pub struct GpuExecution {
    decode_generation: u64,
    completed_matrix_operations: u64,
}

impl GpuExecution {
    /// Monotonic decode generation in the owning context.
    #[must_use]
    pub fn decode_generation(&self) -> u64 {
        self.decode_generation
    }
    /// Number of specifically observed completed operations (currently one),
    /// NOT total GPU operations or a performance/utilization metric.
    #[must_use]
    pub fn completed_matrix_operations(&self) -> u64 {
        self.completed_matrix_operations
    }
}

pub(crate) fn device(index: usize) -> Result<sys::ggml_backend_dev_t, GpuObservationError> {
    // Registry/device handles remain live for the backend lifetime, just as in
    // the existing with_devices API. Never expose a raw handle through safe API.
    if index >= unsafe { sys::ggml_backend_dev_count() } {
        return Err(GpuObservationError::DeviceUnavailable);
    }
    let dev = unsafe { sys::ggml_backend_dev_get(index) };
    if dev.is_null() {
        return Err(GpuObservationError::DeviceUnavailable);
    }
    let kind = unsafe { sys::ggml_backend_dev_type(dev) };
    if kind != sys::GGML_BACKEND_DEVICE_TYPE_GPU && kind != sys::GGML_BACKEND_DEVICE_TYPE_IGPU {
        return Err(GpuObservationError::DeviceUnavailable);
    }
    Ok(dev)
}

pub(crate) unsafe fn placement(
    model: *const sys::llama_model,
    index: usize,
) -> Result<GpuPlacement, GpuObservationError> {
    let dev = device(index)?;
    let mut raw = sys::llama_rs_gpu_placement_v1 {
        abi_version: 0,
        allocated_buffer_bytes: 0,
        logical_weight_bytes: 0,
        weight_tensor_count: 0,
    };
    if !unsafe { sys::llama_rs_gpu_model_placement(model, dev, &raw mut raw) }
        || raw.abi_version != 1
        || raw.allocated_buffer_bytes == 0
        || raw.logical_weight_bytes == 0
        || raw.weight_tensor_count == 0
    {
        return Err(GpuObservationError::PlacementUnavailable);
    }
    Ok(GpuPlacement {
        allocated_buffer_bytes: raw.allocated_buffer_bytes,
        logical_weight_bytes: raw.logical_weight_bytes,
        weight_tensor_count: raw.weight_tensor_count,
    })
}

pub(crate) struct Observer {
    ptr: NonNull<sys::llama_rs_gpu_observer>,
    latest: Option<GpuExecution>,
    // Context and observer can move between threads, but cannot be shared.
    _not_sync: PhantomData<Cell<()>>,
}

/// Shared construction choreography, tested with drop sentinels. The observer
/// stays owned through creation and is moved into the context BEFORE attach.
pub(crate) fn finish_construction<O, C>(
    observer: O,
    create: impl FnOnce() -> Result<C, GpuObservationError>,
    install: impl FnOnce(&mut C, O),
    attach: impl FnOnce(&mut C) -> bool,
) -> Result<C, GpuObservationError> {
    let mut context = create()?;
    install(&mut context, observer);
    if !attach(&mut context) {
        return Err(GpuObservationError::ObserverAttachment);
    }
    Ok(context)
}

// SAFETY: stable heap allocation; native callback state has a mutex. No callback
// can run after the owning context has synchronized/freed. Access is serialized
// by the owning !Sync context, and mutation requires its exclusive Rust borrow.
unsafe impl Send for Observer {}

impl Observer {
    pub(crate) fn new(index: usize) -> Result<Self, GpuObservationError> {
        let dev = device(index)?;
        let ptr = NonNull::new(unsafe { sys::llama_rs_gpu_observer_new(dev) })
            .ok_or(GpuObservationError::ObserverAllocation)?;
        Ok(Self {
            ptr,
            latest: None,
            _not_sync: PhantomData,
        })
    }

    // Only a private local params copy receives the callback. It never escapes
    // through the public clonable LlamaContextParams wrapper.
    pub(crate) fn set_params(&mut self, params: &mut sys::llama_context_params) -> bool {
        unsafe { sys::llama_rs_gpu_observer_set_params(self.ptr.as_ptr(), params) }
    }

    pub(crate) unsafe fn attach(&mut self, context: *mut sys::llama_context) -> bool {
        unsafe { sys::llama_rs_gpu_observer_attach(self.ptr.as_ptr(), context) }
    }

    pub(crate) fn begin(&mut self) -> bool {
        self.latest = None;
        unsafe { sys::llama_rs_gpu_observer_begin(self.ptr.as_ptr()) }
    }

    pub(crate) fn finish(&mut self, result: i32) -> bool {
        self.latest = None;
        let mut raw = sys::llama_rs_gpu_execution_v1 {
            abi_version: 0,
            decode_generation: 0,
            completed_matrix_operations: 0,
        };
        let ok =
            unsafe { sys::llama_rs_gpu_observer_finish(self.ptr.as_ptr(), result, &raw mut raw) };
        if !ok
            || raw.abi_version != 1
            || raw.decode_generation == 0
            || raw.completed_matrix_operations != 1
        {
            return false;
        }
        self.latest = Some(GpuExecution {
            decode_generation: raw.decode_generation,
            completed_matrix_operations: raw.completed_matrix_operations,
        });
        true
    }

    pub(crate) fn latest(&self) -> Option<&GpuExecution> {
        self.latest.as_ref()
    }
}

impl Drop for Observer {
    fn drop(&mut self) {
        // Owning LlamaContext::drop frees the context BEFORE Rust drops fields.
        unsafe { sys::llama_rs_gpu_observer_free(self.ptr.as_ptr()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};

    // Negative trait assertions using type-inference ambiguity; no uncached
    // upstream dev-dependency is needed by the isolated validation harness.
    macro_rules! assert_not_impl {
        ($type:ty, $bound:path) => {
            const _: fn() = || {
                trait Unambiguous<A> {
                    fn marker() {}
                }
                impl<T: ?Sized> Unambiguous<()> for T {}
                struct Implemented;
                impl<T: ?Sized + $bound> Unambiguous<Implemented> for T {}
                let _ = <$type as Unambiguous<_>>::marker;
            };
        };
    }
    assert_not_impl!(Observer, Sync);
    assert_not_impl!(Observer, Clone);
    assert_not_impl!(Observer, Copy);
    assert_not_impl!(GpuExecution, Clone);
    assert_not_impl!(GpuExecution, Copy);
    assert_not_impl!(crate::context::LlamaContext<'static>, Sync);

    #[test]
    fn observed_owner_and_context_are_send() {
        fn require_send<T: Send>() {}
        require_send::<Observer>();
        require_send::<crate::context::LlamaContext<'static>>();
    }

    type Trace = Rc<RefCell<Vec<&'static str>>>;
    struct MockObserver(Trace);
    impl Drop for MockObserver {
        fn drop(&mut self) {
            self.0.borrow_mut().push("observer-free");
        }
    }
    struct MockContext {
        trace: Trace,
        observer: Option<MockObserver>,
    }
    impl Drop for MockContext {
        fn drop(&mut self) {
            assert!(
                self.observer.is_some(),
                "callback owner must outlive context cleanup"
            );
            self.trace.borrow_mut().push("context-synchronize-free");
        }
    }

    #[test]
    fn construction_failure_keeps_observer_alive_until_native_returns() {
        let trace = Trace::default();
        let result: Result<MockContext, _> = finish_construction(
            MockObserver(trace.clone()),
            || {
                assert!(trace.borrow().is_empty());
                Err(GpuObservationError::ContextCreation)
            },
            |ctx: &mut MockContext, observer| ctx.observer = Some(observer),
            |_| panic!("attach cannot run after constructor failure"),
        );
        assert!(matches!(result, Err(GpuObservationError::ContextCreation)));
        assert_eq!(*trace.borrow(), ["observer-free"]);
    }

    #[test]
    fn attachment_success_failure_and_unwind_free_context_before_observer() {
        for outcome in [0, 1, 2] {
            let trace = Trace::default();
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                finish_construction(
                    MockObserver(trace.clone()),
                    || {
                        Ok(MockContext {
                            trace: trace.clone(),
                            observer: None,
                        })
                    },
                    |ctx: &mut MockContext, observer| ctx.observer = Some(observer),
                    |ctx| {
                        assert!(ctx.observer.is_some());
                        assert!(trace.borrow().is_empty());
                        assert!(outcome != 2, "synthetic attach unwind");
                        outcome == 1
                    },
                )
            }));
            if outcome == 1 {
                assert!(trace.borrow().is_empty());
                drop(result.unwrap().unwrap());
            } else if outcome == 0 {
                assert!(matches!(
                    result,
                    Ok(Err(GpuObservationError::ObserverAttachment))
                ));
            } else {
                assert!(result.is_err());
            }
            assert_eq!(
                *trace.borrow(),
                ["context-synchronize-free", "observer-free"]
            );
        }
    }

    #[test]
    fn null_native_handles_never_create_observations() {
        // No backend initialization, model or device enumeration.
        unsafe {
            assert!(sys::llama_rs_gpu_observer_new(std::ptr::null_mut()).is_null());
            assert!(!sys::llama_rs_gpu_observer_begin(std::ptr::null_mut()));
            let mut output = sys::llama_rs_gpu_execution_v1 {
                abi_version: 9,
                decode_generation: 9,
                completed_matrix_operations: 9,
            };
            assert!(!sys::llama_rs_gpu_observer_finish(
                std::ptr::null_mut(),
                0,
                &raw mut output
            ));
            assert_eq!(output.abi_version, 0);
            assert_eq!(output.decode_generation, 0);
            assert_eq!(output.completed_matrix_operations, 0);
            let mut placement = sys::llama_rs_gpu_placement_v1 {
                abi_version: 9,
                allocated_buffer_bytes: 9,
                logical_weight_bytes: 9,
                weight_tensor_count: 9,
            };
            assert!(!sys::llama_rs_gpu_model_placement(
                std::ptr::null(),
                std::ptr::null_mut(),
                &raw mut placement
            ));
            assert_eq!(placement.abi_version, 0);
            assert_eq!(placement.allocated_buffer_bytes, 0);
            sys::llama_rs_gpu_observer_free(std::ptr::null_mut());
        }
    }
}
