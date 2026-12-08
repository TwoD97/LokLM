use crate::{Error, Result, crypto, session::Ticket, vault::Vault};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::Path;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct ProviderSettings {
    pub base_url: String,
    pub llm_model: Option<String>,
    pub embedder_model: Option<String>,
    pub reranker_model: Option<String>,
    pub request_timeout_ms: u64,
    pub allow_remote_ollama: bool,
}

impl Default for ProviderSettings {
    fn default() -> Self {
        Self {
            base_url: "http://localhost:11434".into(),
            llm_model: None,
            embedder_model: None,
            reranker_model: None,
            request_timeout_ms: 60_000,
            allow_remote_ollama: false,
        }
    }
}

impl Vault {
    pub fn provider_settings(&self) -> Result<ProviderSettings> {
        let value = self.settings_object()?;
        let advanced = &value["advanced"];
        Ok(advanced
            .get("ollama")
            .cloned()
            .map(serde_json::from_value)
            .transpose()?
            .unwrap_or_default())
    }

    pub fn save_provider_settings(
        &mut self,
        mut settings: ProviderSettings,
        remote_password: Option<&[u8]>,
        path: &Path,
        ticket: &Ticket,
    ) -> Result<()> {
        ticket.check()?;
        if settings.base_url.is_empty()
            || settings.base_url.len() > 2048
            || !matches!(
                settings.request_timeout_ms,
                15_000 | 30_000 | 60_000 | 120_000 | 300_000
            )
            || [
                &settings.llm_model,
                &settings.embedder_model,
                &settings.reranker_model,
            ]
            .into_iter()
            .flatten()
            .any(|name| name.trim().is_empty() || name.len() > 256)
        {
            return Err(Error::Invalid("Unsupported provider settings".into()));
        }
        let previous = self.provider_settings()?;
        if let Some(password) = remote_password.filter(|_| settings.allow_remote_ollama) {
            let key = crypto::derive(password, &crypto::decode(&self.header.password_salt)?)?;
            crypto::unwrap(&key, &self.header.password_wrapped_dek)?;
        } else {
            settings.allow_remote_ollama = settings.allow_remote_ollama
                && previous.allow_remote_ollama
                && previous.base_url == settings.base_url;
        }
        let mut value = self.settings_object()?;
        let object = value.as_object_mut().ok_or(Error::Authentication)?;
        let advanced = object
            .entry("advanced")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or_else(|| Error::Invalid("Unsupported advanced settings".into()))?;
        let provider = advanced
            .entry("ollama")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or_else(|| Error::Invalid("Unsupported Ollama settings".into()))?;
        let patch = serde_json::to_value(&settings)?;
        provider.extend(patch.as_object().ok_or(Error::Authentication)?.clone());
        self.persist_settings_object(value, path, ticket)
    }
}
