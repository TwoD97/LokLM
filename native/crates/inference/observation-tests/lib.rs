//! Validation-only harness for the actual reviewed wrapper observation source.
//! No copied implementation, upstream dev-lock, new package version or models.
//! Cargo cannot test a workspace-excluded dependency with its dev-dependencies.

// The included module's trait tests refer to the real wrapper context type.
pub use llama_cpp_2::context;
pub use llama_cpp_2::llama_backend;

// Production-only entry points in the shared file are intentionally not called
// by these null/lifecycle tests; unused functions here do not imply unused code
// in the real wrapper. Do not initialize a backend to silence these warnings.
#[allow(dead_code)]
#[path = "../vendor/llama-cpp-2-0.1.161/src/model_file.rs"]
mod model_file;
#[allow(dead_code)]
#[path = "../vendor/llama-cpp-2-0.1.161/src/gpu_observation.rs"]
mod observation;
