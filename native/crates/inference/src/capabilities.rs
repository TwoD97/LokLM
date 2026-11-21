//! Side-effect-free capability descriptions, never device discovery or proof.
use crate::gpu_policy::{GpuBackend, compiled_backend};
use serde_json::{Value, json};

pub const CAPABILITY_REPORT_VERSION: &str = "loklm-engine-capabilities-v1";

/// Safe before loading a model: does not inspect paths, initialize a backend,
/// enumerate devices, reserve memory or infer runtime readiness from features.
pub fn build_capabilities() -> Value {
    let engine = cfg!(feature = "engine-llama");
    let backend = match compiled_backend() {
        Some(GpuBackend::Cuda) => Some("cuda"),
        Some(GpuBackend::Vulkan) => Some("vulkan"),
        None => None,
    };
    let blocker = if !engine {
        Some("engine_not_built")
    } else if backend.is_none() {
        Some("gpu_backend_not_built")
    } else if !cfg!(windows) {
        Some("same_handle_transport_not_supported_on_platform")
    } else {
        None
    };
    json!({
        "version": CAPABILITY_REPORT_VERSION,
        "engine": if engine { Some("llama.cpp") } else { None },
        "compiled_gpu_backend": backend,
        "cpu_fallback": false,
        "cloud_fallback": false,
        "load_blocker": blocker,
        "runtime_status": "not_probed",
        "model_loaded": false,
        "execution_proof": "not_observed",
        "operations": [
            {"operation": "generate", "adapter_built": engine},
            {"operation": "generate_checked", "adapter_built": engine},
            {"operation": "embed", "adapter_built": engine},
            {"operation": "rerank", "adapter_built": engine}
        ],
        "required_at_load": ["explicit_device", "pinned_model_digest", "native_memory_admission", "observed_weight_placement"],
        "required_per_request": ["model_operation_compatibility", "current_ticket", "fresh_decode_execution_proof"]
    })
}

#[cfg(feature = "engine-llama")]
pub(crate) fn model_operations(kind: crate::ModelKind) -> Value {
    use crate::ModelKind;
    json!({
        "generate": matches!(kind, ModelKind::Qwen4B | ModelKind::LegacyLite),
        "generate_checked": matches!(kind, ModelKind::Qwen4B),
        "embed": matches!(kind, ModelKind::BgeM3 | ModelKind::Qwen3Embedding),
        "rerank": matches!(kind, ModelKind::BgeReranker)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_report_never_promotes_features_to_runtime_evidence() {
        let report = build_capabilities();
        assert_eq!(report["model_loaded"], false);
        assert_eq!(report["execution_proof"], "not_observed");
        assert_eq!(report["runtime_status"], "not_probed");
        assert_eq!(report["cpu_fallback"], false);
        assert_eq!(report["cloud_fallback"], false);
        assert_eq!(report["operations"].as_array().unwrap().len(), 4);
        if !cfg!(feature = "engine-llama") {
            assert_eq!(report["load_blocker"], "engine_not_built");
            assert!(report["engine"].is_null());
        } else if compiled_backend().is_none() {
            assert_eq!(report["load_blocker"], "gpu_backend_not_built");
        }
    }

    #[cfg(feature = "engine-llama")]
    #[test]
    fn operation_matrix_preserves_checked_and_vector_boundaries() {
        use crate::ModelKind::*;
        for (kind, generate, checked, embed, rerank) in [
            (Qwen4B, true, true, false, false),
            (LegacyLite, true, false, false, false),
            (BgeM3, false, false, true, false),
            (Qwen3Embedding, false, false, true, false),
            (BgeReranker, false, false, false, true),
        ] {
            assert_eq!(
                model_operations(kind),
                json!({"generate":generate,
                "generate_checked":checked,"embed":embed,"rerank":rerank})
            );
        }
    }
}
