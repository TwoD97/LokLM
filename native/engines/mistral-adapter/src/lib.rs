//! Experimental mistral adapter components, not a production Model facade.
//! No implicit loader, CPU fallback, alternative model, or checked-output bypass.
#[cfg(all(feature = "cuda", feature = "metal"))]
compile_error!("Select exactly one GPU backend: cuda or metal");
#[cfg(all(feature = "sdk", not(any(feature = "cuda", feature = "metal"))))]
compile_error!("The SDK transport requires an explicit GPU backend");

pub mod checked;
pub mod policy;
#[cfg(any(feature = "sdk", test))]
mod stream;
#[cfg(feature = "sdk")]
pub mod transport;

pub use loklm_core::{Error, Result};
pub const UPSTREAM_REVISION: &str = "fb4cdc3730dc64b366724e7637a205a8b7747499";
pub const QWEN4B_SHA: &str = "00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4";
pub const QWEN4B_BYTES: u64 = 2_740_937_888;

fn fail(message: &str) -> Error {
    Error::Invalid(message.into())
}
