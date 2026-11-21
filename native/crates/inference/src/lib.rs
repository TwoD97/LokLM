//! Engine-independent GPU policy and an optional explicit llama.cpp GPU adapter.
//! GPU feature selection alone does not establish working GPU inference.

#[cfg(all(feature = "gpu-cuda", feature = "gpu-vulkan"))]
compile_error!("Select exactly one llama GPU backend: gpu-cuda or gpu-vulkan");

pub mod capabilities;
pub mod gpu_devices;
pub mod gpu_policy;
pub use gpu_devices::{GpuDeviceInfo, enumerate_gpu_devices};
#[cfg(feature = "engine-llama")]
mod gpu_runtime_policy;

#[cfg(feature = "engine-llama")]
mod llama;
#[cfg(feature = "engine-llama")]
pub use llama::*;
