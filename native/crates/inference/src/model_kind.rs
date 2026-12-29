//! Pinned model profiles, shared by the engine and the provider-only build.
pub const BGE_SHA: &str = "e251234fcb7d050991a6be491952f485bf5c641dd10c3272dc1301fd281ad50f";
pub const QWEN_EMBED_SHA: &str = "06507c7b42688469c4e7298b0a1e16deff06caf291cf0a5b278c308249c3e439";
pub const RERANK_SHA: &str = "e186a244ed455b4ab66ec64339ce7427a6ae13f5c0b5e544de96e50f0f8b3673";
pub const LEGACY_LITE_SHA: &str =
    "aaf42c8b7c3cab2bf3d69c355048d4a0ee9973d48f16c731c0520ee914699223";
// Installer has no SHA pin for 4B. Measured read-only on the canonical repo's
// 2,740,937,888-byte models/Qwen3.5-4B-Q4_K_M.gguf, 2026-11-19.
// This is a local compatibility pin, not an upstream authenticity attestation.
pub const QWEN4B_LOCAL_SHA: &str =
    "00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4";

#[derive(Debug, Clone, Copy)]
pub enum ModelKind {
    BgeM3,
    BgeReranker,
    Qwen3Embedding,
    Qwen4B,
    LegacyLite,
}
impl ModelKind {
    pub fn sha(self) -> &'static str {
        match self {
            Self::BgeM3 => BGE_SHA,
            Self::BgeReranker => RERANK_SHA,
            Self::Qwen3Embedding => QWEN_EMBED_SHA,
            Self::Qwen4B => QWEN4B_LOCAL_SHA,
            Self::LegacyLite => LEGACY_LITE_SHA,
        }
    }
}
