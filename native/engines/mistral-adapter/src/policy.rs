use crate::{QWEN4B_BYTES, QWEN4B_SHA, Result, UPSTREAM_REVISION, fail};
use loklm_core::{models, session::Ticket};
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    Cuda,
    Metal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capability {
    OrdinaryGenerationCandidate,
    CheckedBounded128,
    BgeM3GgufEmbedding,
    Qwen3GgufEmbedding,
    BgeGgufReranking,
}

/// Static upstream capability only. Success does not verify or load an artifact.
pub fn require_capability(capability: Capability, ticket: &Ticket) -> Result<()> {
    ticket.check()?;
    match capability {
        Capability::OrdinaryGenerationCandidate => Ok(()),
        Capability::CheckedBounded128 => Err(fail(
            "mistral.rs cannot compose bounded private reasoning with checked constraints at the pinned revision",
        )),
        Capability::BgeM3GgufEmbedding | Capability::Qwen3GgufEmbedding => Err(fail(
            "The existing GGUF embedding artifact is unsupported by pinned mistral.rs",
        )),
        Capability::BgeGgufReranking => Err(fail(
            "The existing BGE GGUF reranker is unsupported by pinned mistral.rs",
        )),
    }
}

/// Compare a supplied identity with the baseline, without opening a model.
/// This is deliberately not named verification: callers must hash the actual
/// guarded file and bind tokenizer/config identities before a production load.
pub fn check_baseline_claim(sha: &str, bytes: u64, architecture: &str) -> Result<()> {
    if sha != QWEN4B_SHA || bytes != QWEN4B_BYTES || architecture != "qwen35" {
        return Err(fail(
            "Artifact claim differs from the exact Qwen4B baseline",
        ));
    }
    Ok(())
}

/// Supplied by a device-specific observer at the point of admission; not proof
/// that tensors or kernels ran on this device. Never populate from a UI flag.
#[derive(Clone, Copy, Debug)]
pub struct MemoryObservation {
    pub backend: Backend,
    pub ordinal: usize,
    pub available_bytes: u64,
    pub age_millis: u64,
}

/// Explicit estimates, not measured process/installer footprint or allocation.
#[derive(Clone, Copy, Debug)]
pub struct MemoryEstimate {
    pub weights: u64,
    pub context: u64,
    pub workspace: u64,
    pub headroom: u64,
}

pub fn admit_memory(
    backend: Backend,
    ordinal: usize,
    observation: Option<MemoryObservation>,
    estimate: MemoryEstimate,
    ticket: &Ticket,
) -> Result<()> {
    ticket.check()?;
    let observed = observation.ok_or_else(|| fail("GPU free memory is unknown"))?;
    if observed.backend != backend || observed.ordinal != ordinal || observed.age_millis > 1000 {
        return Err(fail(
            "GPU memory observation is stale or for another device",
        ));
    }
    let parts = [
        estimate.weights,
        estimate.context,
        estimate.workspace,
        estimate.headroom,
    ];
    if parts.contains(&0) {
        return Err(fail(
            "Explicit nonzero GPU allocation estimates are required",
        ));
    }
    let required = parts
        .into_iter()
        .try_fold(0u64, u64::checked_add)
        .ok_or_else(|| fail("GPU memory estimate overflow"))?;
    if required > observed.available_bytes {
        return Err(fail("Insufficient GPU memory; CPU fallback is disabled"));
    }
    ticket.check()
}

pub fn admit_tokens(prompt: usize, output: usize, window: usize, margin: usize) -> Result<()> {
    if prompt == 0
        || output == 0
        || window == 0
        || window > 8192
        || prompt
            .checked_add(output)
            .and_then(|v| v.checked_add(margin))
            .is_none_or(|v| v > window)
    {
        return Err(fail("Actual prompt plus output and margin exceeds context"));
    }
    Ok(())
}

/// Future vector domain helper, not an embedding capability or index receipt.
/// Preserve core preprocessing identity, add runtime/backend/precision/pooling.
/// No caller should store vectors until that exact runtime profile is accepted.
pub fn vector_profile(
    sha: &str,
    model: models::Embedder,
    codebase: bool,
    backend: Backend,
    precision_pooling: &str,
) -> Result<String> {
    if !matches!(precision_pooling, "q4_k_m-mean-f32-l2" | "q8_0-last-f32-l2") {
        return Err(fail("Unrecognized vector precision/pooling profile"));
    }
    if !matches!(
        (model, precision_pooling),
        (models::Embedder::BgeM3, "q4_k_m-mean-f32-l2")
            | (models::Embedder::Qwen3Embedding, "q8_0-last-f32-l2")
    ) {
        return Err(fail("Vector profile does not match embedder pooling"));
    }
    let base = models::fingerprint(sha, models::EMBEDDING_DIM, model, codebase)?;
    Ok(hex::encode(Sha256::digest(
        format!(
            "loklm-mistral-vector-v1:{base}:{UPSTREAM_REVISION}:{backend:?}:{precision_pooling}"
        )
        .as_bytes(),
    )))
}
