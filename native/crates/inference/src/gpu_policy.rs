//! Pure preflight policy, with no device discovery or runtime initialization.
//!
//! Public snapshots are untrusted planning inputs. A successful plan is NOT
//! proof of allocation, achieved offload, successful execution, or a reservation.
//! Only a future runtime adapter may produce those observations. It must check
//! the selected device and available memory again immediately before allocation,
//! honor Ticket revocation, and never retry on the CPU.

use std::fmt;

pub const POLICY_VERSION: &str = "explicit-gpu-admission-v1";
const MAX_DEVICES: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuBackend {
    Cuda,
    Vulkan,
}

/// Enumeration-local identity, not a persistent hardware identifier. The runtime
/// must bind this to its owned device handle; re-enumeration invalidates a plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceId {
    pub backend: GpuBackend,
    pub ordinal: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceClass {
    DedicatedGpu,
    IntegratedGpu,
    Cpu,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceSnapshot {
    pub id: DeviceId,
    pub class: DeviceClass,
    pub offload_supported: bool,
    /// None means the runtime cannot provide a usable memory observation.
    pub free_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
}

/// Conservative estimates from a model/context profile, not just GGUF file size.
/// A runtime must validate its profile against actual allocations. Unknown/zero
/// components are rejected; a smaller layer count must not be selected silently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryBudget {
    pub model_bytes: u64,
    pub context_bytes: u64,
    pub workspace_bytes: u64,
    pub reserve_bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GpuRequest {
    pub device: DeviceId,
    pub requested_layers: u32,
    pub memory: MemoryBudget,
}

/// A checked proposal only. No load report or execution-proof constructor exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AdmissionPlan {
    request: GpuRequest,
    required_bytes: u64,
    observed_free_bytes: u64,
}

impl AdmissionPlan {
    pub fn request(&self) -> GpuRequest {
        self.request
    }

    pub fn required_bytes(&self) -> u64 {
        self.required_bytes
    }

    pub fn observed_free_bytes(&self) -> u64 {
        self.observed_free_bytes
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuAdmissionError {
    BackendNotBuilt,
    ZeroLayers,
    TooManyDevices,
    DeviceUnavailable,
    AmbiguousDevice,
    NotGpu,
    OffloadUnsupported,
    MemoryUnknown,
    InvalidMemoryObservation,
    InvalidBudget,
    BudgetOverflow,
    InsufficientMemory,
}

impl fmt::Display for GpuAdmissionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::BackendNotBuilt => "Requested GPU backend is not enabled in this build",
            Self::ZeroLayers => "At least one GPU layer must be requested",
            Self::TooManyDevices => "Device inventory exceeds the admission limit",
            Self::DeviceUnavailable => "The explicitly selected GPU is unavailable",
            Self::AmbiguousDevice => "The selected GPU identity is ambiguous",
            Self::NotGpu => "The selected device is not a GPU",
            Self::OffloadUnsupported => "The selected GPU cannot offload this runtime",
            Self::MemoryUnknown => "Available GPU memory could not be determined",
            Self::InvalidMemoryObservation => "GPU memory observation is inconsistent",
            Self::InvalidBudget => "Model and context memory budget is incomplete",
            Self::BudgetOverflow => "GPU memory budget exceeds supported arithmetic",
            Self::InsufficientMemory => "Insufficient GPU memory for the requested profile",
        })
    }
}

impl std::error::Error for GpuAdmissionError {}

/// Compile-time selection only; this deliberately does not call a backend.
pub const fn compiled_backend() -> Option<GpuBackend> {
    if cfg!(feature = "gpu-cuda") {
        Some(GpuBackend::Cuda)
    } else if cfg!(feature = "gpu-vulkan") {
        Some(GpuBackend::Vulkan)
    } else {
        None
    }
}

/// Check the current build selection against supplied snapshots. No model is
/// loaded, device memory reserved, or CPU fallback attempted.
pub fn plan(
    request: GpuRequest,
    devices: &[DeviceSnapshot],
) -> Result<AdmissionPlan, GpuAdmissionError> {
    plan_for_backend(compiled_backend(), request, devices)
}

fn plan_for_backend(
    built: Option<GpuBackend>,
    request: GpuRequest,
    devices: &[DeviceSnapshot],
) -> Result<AdmissionPlan, GpuAdmissionError> {
    use GpuAdmissionError as E;
    if built != Some(request.device.backend) {
        return Err(E::BackendNotBuilt);
    }
    if request.requested_layers == 0 {
        return Err(E::ZeroLayers);
    }
    if devices.len() > MAX_DEVICES {
        return Err(E::TooManyDevices);
    }
    let mut matches = devices.iter().filter(|d| d.id == request.device);
    let selected = matches.next().ok_or(E::DeviceUnavailable)?;
    if matches.next().is_some() {
        return Err(E::AmbiguousDevice);
    }
    if !matches!(
        selected.class,
        DeviceClass::DedicatedGpu | DeviceClass::IntegratedGpu
    ) {
        return Err(E::NotGpu);
    }
    if !selected.offload_supported {
        return Err(E::OffloadUnsupported);
    }
    let free = selected.free_bytes.ok_or(E::MemoryUnknown)?;
    let total = selected.total_bytes.ok_or(E::MemoryUnknown)?;
    if total == 0 || free > total {
        return Err(E::InvalidMemoryObservation);
    }
    let m = request.memory;
    let required = [
        m.model_bytes,
        m.context_bytes,
        m.workspace_bytes,
        m.reserve_bytes,
    ]
    .into_iter()
    .try_fold(0_u64, |sum, component| {
        if component == 0 {
            return Err(E::InvalidBudget);
        }
        sum.checked_add(component).ok_or(E::BudgetOverflow)
    })?;
    if free < required {
        return Err(E::InsufficientMemory);
    }
    Ok(AdmissionPlan {
        request,
        required_bytes: required,
        observed_free_bytes: free,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(backend: GpuBackend) -> (GpuRequest, DeviceSnapshot) {
        let device = DeviceId {
            backend,
            ordinal: 2,
        };
        (
            GpuRequest {
                device,
                requested_layers: 1,
                memory: MemoryBudget {
                    model_bytes: 400,
                    context_bytes: 300,
                    workspace_bytes: 200,
                    reserve_bytes: 100,
                },
            },
            DeviceSnapshot {
                id: device,
                class: DeviceClass::DedicatedGpu,
                offload_supported: true,
                free_bytes: Some(1000),
                total_bytes: Some(2000),
            },
        )
    }

    #[test]
    fn exact_fit_retains_explicit_selection_and_layers() {
        for backend in [GpuBackend::Cuda, GpuBackend::Vulkan] {
            let (request, snapshot) = fixture(backend);
            let result = plan_for_backend(Some(backend), request, &[snapshot]).unwrap();
            assert_eq!(result.request(), request);
            assert_eq!(result.required_bytes(), 1000);
            assert_eq!(result.observed_free_bytes(), 1000);
        }
    }

    #[test]
    fn no_implicit_device_backend_or_cpu_fallback() {
        use GpuAdmissionError as E;
        let (mut request, mut snapshot) = fixture(GpuBackend::Cuda);
        assert_eq!(
            plan_for_backend(None, request, &[snapshot]),
            Err(E::BackendNotBuilt)
        );
        assert_eq!(
            plan_for_backend(Some(GpuBackend::Vulkan), request, &[snapshot]),
            Err(E::BackendNotBuilt)
        );
        let built = Some(GpuBackend::Cuda);
        assert_eq!(
            plan_for_backend(built, request, &[]),
            Err(E::DeviceUnavailable)
        );
        assert_eq!(
            plan_for_backend(built, request, &[snapshot, snapshot]),
            Err(E::AmbiguousDevice)
        );
        snapshot.id.ordinal = 1;
        assert_eq!(
            plan_for_backend(built, request, &[snapshot]),
            Err(E::DeviceUnavailable)
        );
        snapshot.id = request.device;
        for class in [DeviceClass::Cpu, DeviceClass::Other] {
            snapshot.class = class;
            assert_eq!(
                plan_for_backend(built, request, &[snapshot]),
                Err(E::NotGpu)
            );
        }
        snapshot.class = DeviceClass::IntegratedGpu;
        assert!(plan_for_backend(built, request, &[snapshot]).is_ok());
        snapshot.offload_supported = false;
        assert_eq!(
            plan_for_backend(built, request, &[snapshot]),
            Err(E::OffloadUnsupported)
        );
        request.requested_layers = 0;
        assert_eq!(
            plan_for_backend(built, request, &[snapshot]),
            Err(E::ZeroLayers)
        );
    }

    #[test]
    fn insufficient_unknown_and_inconsistent_memory_fail() {
        use GpuAdmissionError as E;
        let (request, snapshot) = fixture(GpuBackend::Cuda);
        let built = Some(GpuBackend::Cuda);
        for (free, total, expected) in [
            (None, Some(2000), E::MemoryUnknown),
            (Some(1000), None, E::MemoryUnknown),
            (Some(0), Some(0), E::InvalidMemoryObservation),
            (Some(2001), Some(2000), E::InvalidMemoryObservation),
            (Some(999), Some(2000), E::InsufficientMemory),
            (Some(0), Some(2000), E::InsufficientMemory),
        ] {
            let device = DeviceSnapshot {
                free_bytes: free,
                total_bytes: total,
                ..snapshot
            };
            assert_eq!(plan_for_backend(built, request, &[device]), Err(expected));
        }
        // A rejected snapshot neither changes the request nor poisons a retry.
        assert!(plan_for_backend(built, request, &[snapshot]).is_ok());
    }

    #[test]
    fn bounded_inventory_complete_budget_and_overflow() {
        use GpuAdmissionError as E;
        let (request, snapshot) = fixture(GpuBackend::Cuda);
        let built = Some(GpuBackend::Cuda);
        assert_eq!(
            plan_for_backend(built, request, &[snapshot; 65]),
            Err(E::TooManyDevices)
        );
        for budget in [
            MemoryBudget {
                model_bytes: 0,
                ..request.memory
            },
            MemoryBudget {
                context_bytes: 0,
                ..request.memory
            },
            MemoryBudget {
                workspace_bytes: 0,
                ..request.memory
            },
            MemoryBudget {
                reserve_bytes: 0,
                ..request.memory
            },
        ] {
            assert_eq!(
                plan_for_backend(
                    built,
                    GpuRequest {
                        memory: budget,
                        ..request
                    },
                    &[snapshot]
                ),
                Err(E::InvalidBudget)
            );
        }
        let overflow = GpuRequest {
            memory: MemoryBudget {
                model_bytes: u64::MAX,
                ..request.memory
            },
            ..request
        };
        assert_eq!(
            plan_for_backend(built, overflow, &[snapshot]),
            Err(E::BudgetOverflow)
        );
    }

    #[test]
    fn compile_selection_is_not_runtime_discovery() {
        let (request, snapshot) = fixture(GpuBackend::Cuda);
        assert_eq!(
            plan(request, &[snapshot]),
            plan_for_backend(compiled_backend(), request, &[snapshot])
        );
        #[cfg(not(any(feature = "gpu-cuda", feature = "gpu-vulkan")))]
        assert_eq!(
            plan(request, &[snapshot]),
            Err(GpuAdmissionError::BackendNotBuilt)
        );
    }
}
