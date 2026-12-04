//! Explicit, bounded device observations. No reservation, persistent selection,
//! model load or execution proof is created by discovery.
use crate::gpu_policy::{DeviceId, GpuBackend, compiled_backend};
use loklm_core::{Error, Result, session::Ticket};

#[cfg(any(feature = "engine-llama", test))]
pub(crate) const MAX_DEVICES: usize = 64;

/// An enumeration-local registry ID and bounded backend-provided observations.
/// Re-enumerate after restart; loading must independently bind and validate ID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GpuDeviceInfo {
    id: DeviceId,
    name: String,
    description: String,
    hardware_id: String,
    integrated: bool,
    free_bytes: u64,
    total_bytes: u64,
}

impl GpuDeviceInfo {
    pub fn id(&self) -> DeviceId {
        self.id
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn description(&self) -> &str {
        &self.description
    }
    pub fn hardware_id(&self) -> &str {
        &self.hardware_id
    }
    pub fn integrated(&self) -> bool {
        self.integrated
    }
    pub fn free_bytes(&self) -> u64 {
        self.free_bytes
    }
    pub fn total_bytes(&self) -> u64 {
        self.total_bytes
    }
}

fn invalid(message: &str) -> Error {
    Error::Invalid(message.into())
}

fn preflight(engine: bool, backend: Option<GpuBackend>, windows: bool) -> Result<GpuBackend> {
    if !engine {
        return Err(invalid("GPU discovery requires the llama engine"));
    }
    let backend =
        backend.ok_or_else(|| invalid("GPU discovery requires an explicit GPU backend"))?;
    if !windows {
        return Err(invalid("GPU loading is unsupported on this platform"));
    }
    Ok(backend)
}

/// Explicit device query: may initialize the compiled backend/driver, but never
/// opens a model. Missing build/platform support and revoked Tickets fail first.
/// Free memory is a point-in-time observation, not admission or a reservation.
pub fn enumerate_gpu_devices(ticket: &Ticket) -> Result<Vec<GpuDeviceInfo>> {
    ticket.check()?;
    let backend = preflight(
        cfg!(feature = "engine-llama"),
        compiled_backend(),
        cfg!(windows),
    )?;
    #[cfg(feature = "engine-llama")]
    {
        crate::llama::enumerate_registered_gpu_devices(ticket, backend)
    }
    #[cfg(not(feature = "engine-llama"))]
    {
        let _ = backend;
        Err(invalid("GPU discovery requires the llama engine"))
    }
}

#[cfg(any(feature = "engine-llama", test))]
pub(crate) struct ObservedDevice<'a> {
    pub id: DeviceId,
    pub name: &'a str,
    pub description: &'a str,
    pub hardware_id: &'a str,
    pub integrated: bool,
    pub free_bytes: u64,
    pub total_bytes: u64,
}

#[cfg(any(feature = "engine-llama", test))]
pub(crate) fn snapshot(device: ObservedDevice<'_>) -> Result<GpuDeviceInfo> {
    if device.id.ordinal as usize >= MAX_DEVICES
        || device.total_bytes == 0
        || device.free_bytes > device.total_bytes
    {
        return Err(invalid("GPU device observation is inconsistent"));
    }
    for (text, limit) in [
        (device.name, 128),
        (device.description, 512),
        (device.hardware_id, 256),
    ] {
        if text.len() > limit || text.chars().any(char::is_control) {
            return Err(invalid("GPU device metadata exceeds supported bounds"));
        }
    }
    if device.name.is_empty() {
        return Err(invalid("GPU device identity is unavailable"));
    }
    Ok(GpuDeviceInfo {
        id: device.id,
        name: device.name.into(),
        description: device.description.into(),
        hardware_id: device.hardware_id.into(),
        integrated: device.integrated,
        free_bytes: device.free_bytes,
        total_bytes: device.total_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use loklm_core::session::Sessions;

    fn observation() -> ObservedDevice<'static> {
        ObservedDevice {
            id: DeviceId {
                backend: GpuBackend::Cuda,
                ordinal: 7,
            },
            name: "CUDA7",
            description: "Synthetic GPU",
            hardware_id: "",
            integrated: false,
            free_bytes: 512,
            total_bytes: 1024,
        }
    }

    #[test]
    fn mapping_preserves_registry_index_and_observed_memory() {
        let value = snapshot(observation()).unwrap();
        assert_eq!(
            value.id(),
            DeviceId {
                backend: GpuBackend::Cuda,
                ordinal: 7
            }
        );
        assert_eq!(value.name(), "CUDA7");
        assert_eq!(value.description(), "Synthetic GPU");
        assert_eq!(value.hardware_id(), "");
        assert!(!value.integrated());
        assert_eq!((value.free_bytes(), value.total_bytes()), (512, 1024));
        let mut other = observation();
        other.id.backend = GpuBackend::Vulkan;
        other.integrated = true;
        other.free_bytes = 0;
        assert!(snapshot(other).unwrap().integrated());
    }

    #[test]
    fn malformed_or_oversized_observations_are_rejected_without_truncation() {
        let mut value = observation();
        value.id.ordinal = 64;
        assert!(snapshot(value).is_err());
        let mut value = observation();
        value.total_bytes = 0;
        assert!(snapshot(value).is_err());
        let mut value = observation();
        value.free_bytes = 1025;
        assert!(snapshot(value).is_err());
        let mut value = observation();
        value.name = "";
        assert!(snapshot(value).is_err());
        let mut value = observation();
        value.description = "line\nbreak";
        assert!(snapshot(value).is_err());
        let huge = "é".repeat(65);
        let mut value = observation();
        value.name = &huge;
        assert!(snapshot(value).is_err());
        let huge = "x".repeat(513);
        let mut value = observation();
        value.description = &huge;
        assert!(snapshot(value).is_err());
        let huge = "x".repeat(257);
        let mut value = observation();
        value.hardware_id = &huge;
        assert!(snapshot(value).is_err());
    }

    #[test]
    fn preflight_requires_engine_backend_and_supported_platform() {
        assert!(preflight(false, Some(GpuBackend::Cuda), true).is_err());
        assert!(preflight(true, None, true).is_err());
        assert!(preflight(true, Some(GpuBackend::Cuda), false).is_err());
        assert_eq!(
            preflight(true, Some(GpuBackend::Vulkan), true).unwrap(),
            GpuBackend::Vulkan
        );
    }

    #[test]
    fn revoked_ticket_is_rejected_before_any_discovery() {
        let sessions = Sessions::default();
        sessions.publish(sessions.epoch()).unwrap();
        let ticket = sessions.ticket().unwrap();
        ticket.cancel();
        assert!(matches!(
            enumerate_gpu_devices(&ticket),
            Err(Error::Revoked)
        ));
    }

    #[cfg(not(any(feature = "gpu-cuda", feature = "gpu-vulkan")))]
    #[test]
    fn missing_backend_returns_error_without_device_query() {
        let sessions = Sessions::default();
        sessions.publish(sessions.epoch()).unwrap();
        assert!(matches!(
            enumerate_gpu_devices(&sessions.ticket().unwrap()),
            Err(Error::Invalid(_))
        ));
    }
}
