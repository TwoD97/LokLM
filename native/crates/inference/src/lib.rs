//! Engine-independent GPU policy and an optional historical llama.cpp adapter.
//! GPU feature selection alone does not establish working GPU inference.

#[cfg(all(feature = "gpu-cuda", feature = "gpu-vulkan"))]
compile_error!("Select exactly one llama GPU backend: gpu-cuda or gpu-vulkan");

pub mod gpu_policy;

#[cfg(feature = "engine-llama")]
mod llama;
#[cfg(feature = "engine-llama")]
pub use llama::*;
