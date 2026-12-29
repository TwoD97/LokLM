//! Platform-independent knowledge and encrypted storage core. No network listener.
pub mod answer_format;
#[cfg(feature = "storage")]
pub mod answer_pipeline;
#[cfg(feature = "storage")]
pub mod chat_title;
pub mod checked_answer;
pub mod chunking;
pub mod citation_markers;
pub mod comparison_answer;
pub mod conflict_summary;
pub mod context_budget;
#[cfg(feature = "storage")]
pub mod conversations;
pub mod crypto;
pub mod evidence_assessment;
pub mod follow_up;
pub mod language;
#[cfg(feature = "storage")]
pub mod migration;
pub mod models;
pub mod ordered_json;
#[cfg(feature = "storage")]
pub mod provider_backfill;
#[cfg(feature = "storage")]
pub mod provider_settings;
#[cfg(feature = "storage")]
mod profile_avatar;
#[cfg(feature = "storage")]
pub mod organizer;
pub mod qa;
pub mod quiz;
pub mod query_expansion;
pub mod query_router;
#[cfg(feature = "storage")]
pub mod quiz_store;
pub mod retrieval;
pub mod session;
#[cfg(feature = "storage")]
pub mod settings;
pub mod source_calculations;
pub mod source_fragments;
pub mod source_linked_answer;
pub mod source_quantities;
pub mod source_quote;
pub mod source_units;
pub mod translation;
#[cfg(feature = "storage")]
pub mod library_organization;
pub mod summary;
#[cfg(feature = "storage")]
pub mod store;
#[cfg(feature = "storage")]
pub mod vault;
pub mod writing;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Vault is locked or the operation was cancelled")]
    Revoked,
    #[error("Authentication failed or encrypted data is damaged")]
    Authentication,
    #[error("Unsupported format: {0}; original data was not modified")]
    Unsupported(String),
    #[error("Invalid input: {0}")]
    Invalid(String),
    #[error("{0}")]
    ProviderUnavailable(String),
    #[error("Storage operation failed")]
    Io(#[from] std::io::Error),
    #[error("Invalid data format")]
    Json(#[from] serde_json::Error),
    #[cfg(feature = "storage")]
    #[error("Database operation failed")]
    Db(#[from] rusqlite::Error),
}
pub type Result<T> = std::result::Result<T, Error>;
