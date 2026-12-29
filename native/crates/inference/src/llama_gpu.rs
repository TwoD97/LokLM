//! Explicit native GPU adapter. No device selection or CPU fallback is implicit.
use super::{ModelKind, backend, fail, memory_guard};
use crate::{gpu_policy, gpu_runtime_policy as policy};
use llama_cpp_2::{
    context::{
        LlamaContext,
        params::{KvCacheType, LlamaContextParams, LlamaPoolingType},
    },
    gpu_observation::{GpuMemory, GpuMemoryCounts, GpuMemoryKind, RegisteredGpu},
    llama_batch::LlamaBatch,
    model::{
        LlamaModel, OpenModelFileError,
        params::{LlamaModelParams, LlamaSplitMode},
    },
};
use loklm_core::{Result, session::Ticket};
use std::{
    collections::BTreeMap,
    fs::File,
    num::NonZeroU32,
    sync::{Mutex, MutexGuard, TryLockError},
    time::{Duration, Instant},
};

/// Explicit registry-local device and exact positive offload request. No caller
/// memory estimates are accepted. Requesting layers does not prove their placement.
#[derive(Clone, Copy, Debug)]
pub struct GpuLoadRequest {
    pub device: gpu_policy::DeviceId,
    pub requested_layers: u32,
}

/// Load-time placement and admission only. Successful requests separately require
/// fresh per-context/decode evidence; this report cannot substitute for it.
#[derive(Debug)]
pub struct GpuLoadReport {
    request: GpuLoadRequest,
    backend: String,
    device_name: String,
    budget: gpu_policy::MemoryBudget,
    allocated_weight_bytes: u64,
    logical_weight_bytes: u64,
    weight_regions: u64,
    numeric_identity: String,
    verification: Duration,
    gate_wait: Duration,
    simulation: Duration,
    loading: Duration,
}

impl GpuLoadReport {
    /// Monotonic timings for this successful load. No model inputs or paths.
    pub fn timings_ms(&self) -> serde_json::Value {
        serde_json::json!({
            "verification": self.verification.as_millis(),
            "gateWait": self.gate_wait.as_millis(),
            "simulation": self.simulation.as_millis(),
            "loading": self.loading.as_millis(),
        })
    }

    /// Artifact transport provenance, separate from numerical execution identity.
    pub fn file_transport(&self) -> &'static str {
        "same-open-object-win32-crt-md-v1"
    }
    pub fn request(&self) -> GpuLoadRequest {
        self.request
    }
    pub fn backend(&self) -> &str {
        &self.backend
    }
    pub fn device_name(&self) -> &str {
        &self.device_name
    }
    pub fn budget(&self) -> gpu_policy::MemoryBudget {
        self.budget
    }
    pub fn allocated_weight_bytes(&self) -> u64 {
        self.allocated_weight_bytes
    }
    pub fn logical_weight_bytes(&self) -> u64 {
        self.logical_weight_bytes
    }
    pub fn weight_regions(&self) -> u64 {
        self.weight_regions
    }
    pub fn numeric_identity(&self) -> &str {
        &self.numeric_identity
    }
}

// Serialize our adapter's allocations AND execution; other applications are not
// controlled by this gate. Current free-memory checks are never a reservation.
static GPU_GATE: Mutex<()> = Mutex::new(());

pub(crate) fn enumerate_registered_gpu_devices(
    ticket: &Ticket,
    expected: gpu_policy::GpuBackend,
) -> Result<Vec<crate::gpu_devices::GpuDeviceInfo>> {
    use crate::gpu_devices::{MAX_DEVICES, ObservedDevice, snapshot};
    use llama_cpp_2::{LlamaBackendDeviceType, list_llama_ggml_backend_devices};
    let _gate = acquire(&GPU_GATE, ticket)?;
    let backend = finish_native(backend(), ticket, "GPU discovery initialization failed")?;
    let expected_name = match expected {
        gpu_policy::GpuBackend::Cuda => "CUDA",
        gpu_policy::GpuBackend::Vulkan => "Vulkan",
    };
    // The existing wrapper allocates its registry list before these publication
    // bounds. Do not claim that native enumeration itself is allocation-bounded.
    let devices = list_llama_ggml_backend_devices();
    ticket.check()?;
    if devices.len() > MAX_DEVICES {
        return Err(fail("GPU registry exceeds supported bounds"));
    }
    let mut result = Vec::new();
    for device in devices {
        ticket.check()?;
        if device.backend != expected_name
            || !matches!(
                device.device_type,
                LlamaBackendDeviceType::Gpu | LlamaBackendDeviceType::IntegratedGpu
            )
        {
            continue;
        }
        let bound = finish_native(
            RegisteredGpu::bind(backend, device.index, expected_name),
            ticket,
            "Registered GPU identity is unavailable",
        )?;
        let memory = finish_native(
            bound.current(),
            ticket,
            "GPU memory observation is unavailable",
        )?;
        let ordinal = u32::try_from(bound.index())
            .map_err(|_| fail("GPU registry index exceeds supported bounds"))?;
        let observation = snapshot(ObservedDevice {
            id: gpu_policy::DeviceId {
                backend: expected,
                ordinal,
            },
            name: bound.name(),
            description: bound.description(),
            hardware_id: bound.hardware_id(),
            integrated: bound.is_integrated(),
            free_bytes: memory.free,
            total_bytes: memory.total,
        })?;
        ticket.check()?;
        result.push(observation);
    }
    ticket.check()?;
    if result.is_empty() {
        return Err(fail("No registered GPU matches the compiled backend"));
    }
    Ok(result)
}

pub(super) fn acquire<'a, T>(mutex: &'a Mutex<T>, ticket: &Ticket) -> Result<MutexGuard<'a, T>> {
    loop {
        ticket.check()?;
        match mutex.try_lock() {
            Ok(guard) => {
                ticket.check()?;
                return Ok(guard);
            }
            Err(TryLockError::Poisoned(_)) => {
                return Err(fail("Native model ownership was poisoned"));
            }
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(5)),
        }
    }
}

pub(super) struct Runtime {
    device: RegisteredGpu<'static>,
    // Original object hashed before loading. Model/stream drop before Runtime.
    // Duplicate cursor use is serialized; no pathname is retained or reopened.
    source: Mutex<File>,
    profiles: Mutex<BTreeMap<u32, policy::Budget>>,
    // The same 8192 positions as Chat, but different compute buffers.
    rewrite_budget: Option<policy::Budget>,
    pub report: GpuLoadReport,
}

fn finish_native<T, E>(
    result: std::result::Result<T, E>,
    ticket: &Ticket,
    message: &str,
) -> Result<T> {
    // A revoked ticket takes precedence over the native progress/abort error.
    // Any owned successful return value is dropped here when revocation wins.
    ticket.check()?;
    result.map_err(|_| fail(message))
}

fn finish_file<T>(
    result: std::result::Result<T, OpenModelFileError>,
    ticket: &Ticket,
) -> Result<T> {
    ticket.check()?;
    // Fixed typed messages preserve split refusal without native diagnostics.
    result.map_err(|error| fail(&error.to_string()))
}

fn counts(n: GpuMemoryCounts) -> policy::Counts {
    policy::Counts {
        model: n.model,
        context: n.context,
        compute: n.compute,
    }
}

fn native_profile(kind: ModelKind, window: usize) -> Result<LlamaContextParams> {
    let (context, batch, pooling) = match kind {
        ModelKind::BgeM3 => (4096, 4096, Some(LlamaPoolingType::Mean)),
        ModelKind::Qwen3Embedding => (4096, 4096, Some(LlamaPoolingType::Last)),
        ModelKind::BgeReranker => (1024, 1024, Some(LlamaPoolingType::Rank)),
        ModelKind::Qwen4B | ModelKind::LegacyLite => {
            if window == 0 || window > 8192 {
                return Err(fail("Unsupported GPU generation context profile"));
            }
            (window as u32, 32, None)
        }
    };
    let mut params = LlamaContextParams::default()
        .with_n_ctx(NonZeroU32::new(context))
        .with_n_batch(batch)
        .with_n_ubatch(batch)
        .with_n_threads(2)
        .with_n_threads_batch(2)
        .with_offload_kqv(true)
        .with_op_offload(true)
        .with_type_k(KvCacheType::F16)
        .with_type_v(KvCacheType::F16)
        // Pin the arithmetic path instead of hardware-dependent AUTO selection.
        .with_flash_attention_policy(0);
    if let Some(pooling) = pooling {
        params = params.with_embeddings(true).with_pooling_type(pooling);
    }
    Ok(params)
}

fn rewrite_profile() -> Result<LlamaContextParams> {
    Ok(native_profile(ModelKind::Qwen4B, 8192)?
        .with_n_batch(512)
        .with_n_ubatch(256))
}

fn params(request: GpuLoadRequest, ticket: &Ticket, dry: bool) -> Result<LlamaModelParams> {
    let cancellation = ticket.clone();
    LlamaModelParams::default()
        .with_n_gpu_layers(request.requested_layers)
        .with_split_mode(LlamaSplitMode::None)
        .with_main_gpu(0)
        .with_use_mlock(false)
        .with_no_alloc(dry)
        .with_progress_callback(move |_| cancellation.check().is_ok())
        .with_devices(&[request.device.ordinal as usize])
        .map_err(|_| fail("Explicit GPU selection failed"))
}

impl Runtime {
    pub fn load(
        mut source: File,
        verification: Duration,
        kind: ModelKind,
        request: GpuLoadRequest,
        ticket: &Ticket,
    ) -> Result<(LlamaModel, Self)> {
        ticket.check()?;
        // Reject before backend initialization, enumeration or native defaults.
        if !policy::valid_layers(request.requested_layers)
            || gpu_policy::compiled_backend() != Some(request.device.backend)
        {
            return Err(fail(
                "Explicit supported GPU backend and positive exact layer count required",
            ));
        }
        let waiting = Instant::now();
        let _gate = acquire(&GPU_GATE, ticket)?;
        let gate_wait = waiting.elapsed();
        let planning = Instant::now();
        let backend = backend()?;
        let backend_name = match request.device.backend {
            gpu_policy::GpuBackend::Cuda => "CUDA",
            gpu_policy::GpuBackend::Vulkan => "Vulkan",
        };
        let device = RegisteredGpu::bind(backend, request.device.ordinal as usize, backend_name)
            .map_err(|_| fail("Requested registered GPU/backend is unavailable"))?;
        ticket.check()?;
        // Metadata and graph planning may allocate host bookkeeping/driver state,
        // but no_alloc prevents model/context tensor buffers. Never decode here.
        memory_guard(768 * policy::MIB)?;
        let dry = finish_file(
            LlamaModel::load_from_open_file(backend, &mut source, &params(request, ticket, true)?),
            ticket,
        )?;
        if request.requested_layers
            > dry
                .n_layer()
                .checked_add(1)
                .ok_or_else(|| fail("Invalid layer profile"))?
        {
            return Err(fail("Requested layers exceed the verified model profile"));
        }
        ticket.check()?;
        let dry_context = finish_native(
            dry.new_context(backend, native_profile(kind, 8192)?),
            ticket,
            "Native GPU context simulation failed",
        )?;
        let memory = dry_context
            .gpu_memory(device.index())
            .map_err(|_| fail("Native GPU memory estimate is unavailable"))?;
        if memory.kind != GpuMemoryKind::Estimate {
            return Err(fail("Simulation returned non-estimated accounting"));
        }
        let budget = policy::Budget::from_simulation(counts(memory.selected), counts(memory.host))
            .ok_or_else(|| fail("Native GPU memory estimate is unsupported or overflowing"))?;
        drop(dry_context);
        ticket.check()?;
        // Simulate the optional rewrite on the existing metadata-only model.
        // Reopening it on the first follow-up can consume the whole deadline.
        // An unavailable estimate leaves the normal 32-token profile in use.
        let rewrite_budget = if matches!(kind, ModelKind::Qwen4B) {
            dry.new_context(backend, rewrite_profile()?)
                .ok()
                .and_then(|ctx| ctx.gpu_memory(device.index()).ok())
                .filter(|m| m.kind == GpuMemoryKind::Estimate)
                .and_then(|m| policy::Budget::from_simulation(counts(m.selected), counts(m.host)))
        } else {
            None
        };
        drop(dry);
        ticket.check()?;
        let free = device
            .current()
            .map_err(|_| fail("GPU registry identity changed"))?;
        let snapshot = gpu_policy::DeviceSnapshot {
            id: request.device,
            class: if device.is_integrated() {
                gpu_policy::DeviceClass::IntegratedGpu
            } else {
                gpu_policy::DeviceClass::DedicatedGpu
            },
            offload_supported: backend.supports_gpu_offload(),
            free_bytes: Some(free.free),
            total_bytes: Some(free.total),
        };
        gpu_policy::plan(
            gpu_policy::GpuRequest {
                device: request.device,
                requested_layers: request.requested_layers,
                memory: budget.public_budget(),
            },
            &[snapshot],
        )
        .map_err(|e| fail(&e.to_string()))?;
        memory_guard(
            budget
                .load_host_required()
                .ok_or_else(|| fail("Host budget overflow"))?,
        )?;
        ticket.check()?;
        let simulation = planning.elapsed();
        let loading = Instant::now();
        let model = finish_file(
            LlamaModel::load_from_open_file(backend, &mut source, &params(request, ticket, false)?),
            ticket,
        )?;
        ticket.check()?;
        let placement = model
            .gpu_placement(device.index())
            .map_err(|_| fail("Selected GPU model placement was not observed"))?;
        if placement.allocated_buffer_bytes() > budget.gpu.model {
            return Err(fail("Actual GPU model allocation exceeds admitted budget"));
        }
        let free = device
            .current()
            .map_err(|_| fail("GPU registry identity changed after load"))?;
        if free.free
            < budget
                .context_gpu_required()
                .ok_or_else(|| fail("GPU budget overflow"))?
        {
            return Err(fail("GPU headroom is insufficient after model load"));
        }
        let numeric_identity = format!(
            "{}:{}:{}:{}:{}:layers={}:f16kv:flash-disabled:offload-kqv-ops:observed-matrix-v1:{}",
            super::RUNTIME_ID,
            device.backend_name(),
            device.name(),
            device.description(),
            device.hardware_id(),
            request.requested_layers,
            policy::PROFILE_VERSION
        );
        let report = GpuLoadReport {
            verification,
            gate_wait,
            simulation,
            loading: loading.elapsed(),
            request,
            backend: device.backend_name().to_owned(),
            device_name: device.name().to_owned(),
            budget: budget.public_budget(),
            allocated_weight_bytes: placement.allocated_buffer_bytes(),
            logical_weight_bytes: placement.logical_weight_bytes(),
            weight_regions: placement.weight_tensor_count(),
            numeric_identity,
        };
        ticket.check()?;
        let key = native_profile(kind, 8192)?
            .n_ctx()
            .ok_or_else(|| fail("Missing exact context profile"))?
            .get();
        Ok((
            model,
            Self {
                device,
                source: Mutex::new(source),
                rewrite_budget,
                profiles: Mutex::new(BTreeMap::from([(key, budget)])),
                report,
            },
        ))
    }

    pub fn gate(&self, ticket: &Ticket) -> Result<MutexGuard<'static, ()>> {
        acquire(&GPU_GATE, ticket)
    }

    pub fn context<'a>(
        &self,
        model: &'a mut LlamaModel,
        kind: ModelKind,
        window: usize,
        ticket: &Ticket,
    ) -> Result<ObservedContext<'a, '_>> {
        self.generation_context(model, kind, window, false, ticket)
    }

    pub fn generation_context<'a>(
        &self,
        model: &'a mut LlamaModel,
        kind: ModelKind,
        window: usize,
        rewrite: bool,
        ticket: &Ticket,
    ) -> Result<ObservedContext<'a, '_>> {
        ticket.check()?;
        let mut params = native_profile(kind, window)?;
        let budget = if let Some(budget) = self.rewrite_budget
            && rewrite
            && window == 8192
            && matches!(kind, ModelKind::Qwen4B)
        {
            params = rewrite_profile()?;
            budget
        } else {
            let key = params
                .n_ctx()
                .ok_or_else(|| fail("Missing exact context profile"))?
                .get();
            let mut profiles = acquire(&self.profiles, ticket)?;
            if let Some(budget) = profiles.get(&key) {
                *budget
            } else {
                // Checked plans can choose a smaller physical context. Simulate
                // that exact profile once instead of assuming monotonic scratch
                // requirements. Borrow the same originally hashed object; its
                // duplicate cursor cannot be used concurrently with another load.
                memory_guard(768 * policy::MIB)?;
                let mut source = acquire(&self.source, ticket)?;
                let dry = finish_file(
                    LlamaModel::load_from_open_file(
                        backend()?,
                        &mut source,
                        &self::params(self.report.request, ticket, true)?,
                    ),
                    ticket,
                )?;
                ticket.check()?;
                let ctx = finish_native(
                    dry.new_context(backend()?, native_profile(kind, window)?),
                    ticket,
                    "Exact request context simulation failed",
                )?;
                let memory = ctx
                    .gpu_memory(self.device.index())
                    .map_err(|_| fail("Exact request memory estimate unavailable"))?;
                if memory.kind != GpuMemoryKind::Estimate {
                    return Err(fail("Request simulation returned actual-buffer tag"));
                }
                let budget =
                    policy::Budget::from_simulation(counts(memory.selected), counts(memory.host))
                        .ok_or_else(|| fail("Invalid exact request memory budget"))?;
                drop(ctx);
                drop(dry);
                ticket.check()?;
                // Bound retained metadata only; an uncached profile is still
                // simulated and validated on every request rather than guessed.
                if profiles.len() < 32 {
                    profiles.insert(key, budget);
                }
                budget
            }
        };
        let free = self
            .device
            .current()
            .map_err(|_| fail("GPU registry identity changed"))?;
        if free.free
            < budget
                .context_gpu_required()
                .ok_or_else(|| fail("GPU budget overflow"))?
        {
            return Err(fail("Insufficient GPU memory for the requested context"));
        }
        memory_guard(
            budget
                .context_host_required()
                .ok_or_else(|| fail("Host budget overflow"))?,
        )?;
        let ctx = finish_native(
            model.new_context_observed(backend()?, params, self.device.index()),
            ticket,
            "Observed GPU context creation failed",
        )?;
        self.check_memory(&ctx, budget, ticket)?;
        Ok(ObservedContext {
            ctx,
            runtime: self,
            budget,
            generation: 0,
            poisoned: false,
        })
    }

    fn check_memory(
        &self,
        ctx: &LlamaContext<'_>,
        budget: policy::Budget,
        ticket: &Ticket,
    ) -> Result<()> {
        ticket.check()?;
        let free = self
            .device
            .current()
            .map_err(|_| fail("GPU registry identity changed during request"))?;
        if free.free < budget.reserve {
            return Err(fail("GPU safety reserve exhausted"));
        }
        let memory: GpuMemory = ctx
            .gpu_memory(self.device.index())
            .map_err(|_| fail("GPU context accounting unavailable"))?;
        if memory.kind != GpuMemoryKind::OwnedBuffers
            || !counts(memory.selected).within(budget.gpu)
            || !counts(memory.host).within(budget.host)
        {
            return Err(fail(
                "Actual context allocation exceeds admitted native profile",
            ));
        }
        memory_guard(768 * policy::MIB)?;
        ticket.check()
    }
}

/// No DerefMut: callers cannot bypass the guarded decode or invoke encode.
pub(super) struct ObservedContext<'model, 'runtime> {
    ctx: LlamaContext<'model>,
    runtime: &'runtime Runtime,
    budget: policy::Budget,
    generation: u64,
    poisoned: bool,
}

impl<'model> ObservedContext<'model, '_> {
    pub fn raw(&self) -> &LlamaContext<'model> {
        &self.ctx
    }
    pub fn decode(&mut self, batch: &mut LlamaBatch<'_>, ticket: &Ticket) -> Result<()> {
        if self.poisoned {
            return Err(fail("Failed GPU context cannot be reused"));
        }
        // Any early return clears publication eligibility, including failures
        // before native decode. A retry must create a fresh request/context.
        self.poisoned = true;
        self.runtime.check_memory(&self.ctx, self.budget, ticket)?;
        finish_native(
            self.ctx.decode(batch),
            ticket,
            "GPU evaluation failed or lacked fresh selected-device execution",
        )?;
        // The selected-node callback synchronizes its split, not necessarily
        // all remaining graph work. Wait before accounting/publication.
        self.ctx.synchronize();
        ticket.check()?;
        let proof = self
            .ctx
            .gpu_execution()
            .ok_or_else(|| fail("Missing GPU execution observation"))?;
        if !policy::next_execution(
            self.generation,
            proof.decode_generation(),
            proof.completed_matrix_operations(),
        ) {
            return Err(fail("Stale or inconsistent GPU execution observation"));
        }
        self.generation = proof.decode_generation();
        self.runtime.check_memory(&self.ctx, self.budget, ticket)?;
        self.poisoned = false;
        Ok(())
    }
    pub fn publication(&self, ticket: &Ticket) -> Result<()> {
        ticket.check()?;
        let proof = self
            .ctx
            .gpu_execution()
            .ok_or_else(|| fail("GPU output has no execution observation"))?;
        if self.poisoned
            || self.generation == 0
            || proof.decode_generation() != self.generation
            || proof.completed_matrix_operations() == 0
        {
            return Err(fail("GPU output has stale execution observation"));
        }
        self.runtime.check_memory(&self.ctx, self.budget, ticket)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loklm_core::session::Sessions;

    #[test]
    fn file_error_and_revocation_boundary_remains_explicit() {
        let sessions = Sessions::default();
        sessions.publish(sessions.epoch()).unwrap();
        let ticket = sessions.ticket().unwrap();
        let error =
            finish_file::<()>(Err(OpenModelFileError::SplitUnsupported), &ticket).unwrap_err();
        assert!(error.to_string().contains("Split GGUF"));
        ticket.cancel();
        assert!(matches!(
            finish_file::<()>(Err(OpenModelFileError::SplitUnsupported), &ticket),
            Err(loklm_core::Error::Revoked)
        ));
    }

    #[test]
    fn revoked_native_result_is_not_published_and_owned_value_drops() {
        use std::sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        };
        struct Owned(Arc<AtomicBool>);
        impl Drop for Owned {
            fn drop(&mut self) {
                self.0.store(true, Ordering::SeqCst);
            }
        }
        let sessions = Sessions::default();
        sessions.publish(sessions.epoch()).unwrap();
        let ticket = sessions.ticket().unwrap();
        let dropped = Arc::new(AtomicBool::new(false));
        ticket.cancel();
        assert!(matches!(
            finish_native::<_, ()>(Ok(Owned(dropped.clone())), &ticket, "native"),
            Err(loklm_core::Error::Revoked)
        ));
        assert!(dropped.load(Ordering::SeqCst));
        assert!(matches!(
            finish_native::<(), _>(Err(()), &ticket, "native"),
            Err(loklm_core::Error::Revoked)
        ));
        dropped.store(false, Ordering::SeqCst);
        assert!(matches!(
            finish_file(Ok(Owned(dropped.clone())), &ticket),
            Err(loklm_core::Error::Revoked)
        ));
        assert!(dropped.load(Ordering::SeqCst));
    }

    #[test]
    fn rewrite_uses_wider_batches_with_the_same_context_as_answers() {
        let answer = native_profile(ModelKind::Qwen4B, 8192).unwrap();
        let rewrite = rewrite_profile().unwrap();
        assert_eq!(answer.n_ctx(), rewrite.n_ctx());
        assert_eq!((answer.n_batch(), answer.n_ubatch()), (32, 32));
        assert_eq!((rewrite.n_batch(), rewrite.n_ubatch()), (512, 256));
    }

    #[test]
    fn profiles_pin_original_dimensions_and_numeric_policy() {
        for (kind, window, batch) in [
            (ModelKind::BgeM3, 4096, 4096),
            (ModelKind::Qwen3Embedding, 4096, 4096),
            (ModelKind::BgeReranker, 1024, 1024),
            (ModelKind::Qwen4B, 8192, 32),
            (ModelKind::LegacyLite, 8192, 32),
        ] {
            let p = native_profile(kind, window).unwrap();
            assert_eq!(p.n_ctx().unwrap().get(), window as u32);
            assert_eq!(p.n_batch(), batch);
            assert_eq!(p.n_ubatch(), batch);
            assert!(p.offload_kqv() && p.op_offload());
            assert_eq!(p.type_k(), KvCacheType::F16);
            assert_eq!(p.type_v(), KvCacheType::F16);
            assert_eq!(p.flash_attention_policy(), 0);
        }
        assert!(native_profile(ModelKind::Qwen4B, 0).is_err());
        assert!(native_profile(ModelKind::Qwen4B, 8193).is_err());
    }

    #[test]
    fn waiting_model_acquisition_is_cancellable_and_rechecks_epoch() {
        let sessions = Sessions::default();
        sessions.publish(sessions.epoch()).unwrap();
        let ticket = sessions.ticket().unwrap();
        let lock = Mutex::new(());
        let held = lock.lock().unwrap();
        std::thread::scope(|scope| {
            let worker = scope.spawn(|| acquire(&lock, &ticket).map(|_| ()));
            ticket.cancel();
            assert!(worker.join().unwrap().is_err());
        });
        drop(held);
        assert!(acquire(&lock, &ticket).is_err());
        let active = sessions.ticket().unwrap();
        sessions.revoke();
        assert!(acquire(&lock, &active).is_err());
    }
}
