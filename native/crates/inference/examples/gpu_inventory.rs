//! Scheduled registered-GPU inventory only; no model files or tensor allocation.
//! Backend initialization/device queries require the explicit CLI switch.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    use loklm_core::session::Sessions;
    use loklm_inference::{enumerate_gpu_devices, gpu_policy::GpuBackend};

    let arguments = std::env::args().skip(1).collect::<Vec<_>>();
    if arguments.len() != 1 || arguments[0] != "--allow-device-query" {
        return Err(
            "Scheduled device query requires --allow-device-query; no model is loaded".into(),
        );
    }
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch())?;
    let ticket = sessions.ticket()?;
    let devices = enumerate_gpu_devices(&ticket)?;
    let mut observed = Vec::new();
    for device in devices {
        observed.push(serde_json::json!({
            "ggml_registry_index":device.id().ordinal,
            "backend":match device.id().backend { GpuBackend::Cuda => "CUDA", GpuBackend::Vulkan => "Vulkan" },
            "name":device.name(),"description":device.description(),"hardware_id":device.hardware_id(),
            "integrated":device.integrated(),
            "free_bytes":device.free_bytes(),"total_bytes":device.total_bytes(),
            "memory_is_reserved":false
        }));
    }
    ticket.check()?;
    println!(
        "{}",
        serde_json::json!({
            "version":"loklm-registered-gpu-inventory-v1",
            "build":loklm_inference::capabilities::build_capabilities(),
            "backend_initialized":true,"model_loaded":false,
            "device_selection":"explicit_ggml_registry_index_required",
            "execution_proof":"not_observed","devices":observed
        })
    );
    Ok(())
}
