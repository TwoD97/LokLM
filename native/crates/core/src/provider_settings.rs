use crate::{Error, Result, crypto, session::Ticket, vault::Vault};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::Path;

pub const MAX_OLLAMA_EMBEDDING_DIMENSIONS: usize = 8192;

pub enum OllamaEmbeddingSelection {
    Bundled,
    Unverified,
    Verified(usize),
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum OllamaModelRole {
    Llm,
    Embedder,
    Reranker,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OllamaModelPick {
    pub role: OllamaModelRole,
    pub endpoint: String,
    pub previous: Option<String>,
    pub model: String,
}

#[derive(Default)]
pub struct OllamaPreferences {
    pub llm: bool,
    pub embedder: bool,
    pub reranker: bool,
}

#[derive(Deserialize)]
#[serde(tag = "source", rename_all = "lowercase", deny_unknown_fields)]
pub enum AllProviders {
    Bundled,
    Ollama {
        endpoint: String,
        llm: String,
        embedder: String,
        reranker: String,
    },
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct ProviderSettings {
    pub base_url: String,
    pub bearer_token: Option<String>,
    pub llm_model: Option<String>,
    pub embedder_model: Option<String>,
    pub reranker_model: Option<String>,
    pub request_timeout_ms: u64,
    pub allow_remote_ollama: bool,
}

impl std::fmt::Debug for ProviderSettings {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("ProviderSettings")
            .field("base_url", &"[redacted]")
            .field("has_bearer_token", &self.bearer_token.is_some())
            .field("llm_model", &self.llm_model)
            .field("embedder_model", &self.embedder_model)
            .field("reranker_model", &self.reranker_model)
            .field("request_timeout_ms", &self.request_timeout_ms)
            .field("allow_remote_ollama", &self.allow_remote_ollama)
            .finish()
    }
}

impl Default for ProviderSettings {
    fn default() -> Self {
        Self {
            base_url: "http://localhost:11434".into(),
            bearer_token: None,
            llm_model: None,
            embedder_model: None,
            reranker_model: None,
            request_timeout_ms: 60_000,
            allow_remote_ollama: false,
        }
    }
}

impl ProviderSettings {
    pub fn valid_bearer_token(&self) -> bool {
        self.bearer_token.as_deref().is_none_or(|token| {
            (1..=4096).contains(&token.len()) && token.bytes().all(|byte| byte.is_ascii_graphic())
        })
    }
}

fn valid_timeout(ms: u64, previous: u64) -> bool {
    matches!(ms, 15_000 | 30_000 | 60_000 | 120_000 | 300_000)
        || (ms == previous && (1_000..=300_000).contains(&ms))
}

impl Vault {
    /// Validate the complete selection and probe the candidate before writing any
    /// role. The combined switch follows Electron's fixed embedding column width.
    pub fn switch_all_providers(
        &mut self,
        selection: &AllProviders,
        path: &Path,
        ticket: &Ticket,
        probe: impl FnOnce(Option<(&ProviderSettings, &str)>) -> Result<usize>,
    ) -> Result<()> {
        ticket.check()?;
        let mut value = self.settings_object()?;
        let advanced = value
            .as_object_mut()
            .ok_or(Error::Authentication)?
            .entry("advanced")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or_else(|| Error::Invalid("Unsupported advanced settings".into()))?;
        let external = matches!(selection, AllProviders::Ollama { .. });
        for role in ["llm", "embedder", "reranker"] {
            let entry = advanced
                .entry(role)
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("Unsupported provider settings".into()))?;
            entry.insert(
                "source".into(),
                json!(if external { "ollama" } else { "bundled" }),
            );
            if role == "embedder" {
                if external {
                    entry.insert(
                        "nativeVerifiedDimensions".into(),
                        json!(crate::models::EMBEDDING_DIM),
                    );
                } else {
                    entry.remove("nativeVerifiedDimensions");
                }
            }
        }
        let dimensions = match selection {
            AllProviders::Bundled => probe(None)?,
            AllProviders::Ollama {
                endpoint,
                llm,
                embedder,
                reranker,
            } => {
                let settings = self.provider_settings()?;
                if settings.base_url != *endpoint || endpoint.trim().is_empty() {
                    return Err(Error::Invalid(
                        "Check the saved Ollama endpoint again".into(),
                    ));
                }
                let ollama = advanced
                    .entry("ollama")
                    .or_insert_with(|| json!({}))
                    .as_object_mut()
                    .ok_or_else(|| Error::Invalid("Unsupported Ollama settings".into()))?;
                for (key, name) in [
                    ("llmModel", llm),
                    ("embedderModel", embedder),
                    ("rerankerModel", reranker),
                ] {
                    let name = name.trim();
                    if name.is_empty() || name.len() > 256 {
                        return Err(Error::Invalid(
                            "Choose all three Ollama models first".into(),
                        ));
                    }
                    ollama.insert(key.into(), json!(name));
                }
                probe(Some((&settings, embedder.trim())))?
            }
        };
        ticket.check()?;
        if dimensions != crate::models::EMBEDDING_DIM {
            return Err(Error::Invalid(format!(
                "Embedding probe returned {dimensions} dimensions. Expected {}.",
                crate::models::EMBEDDING_DIM
            )));
        }
        self.persist_settings_object(value, path, ticket)
    }

    pub fn ollama_preferences(&self) -> Result<OllamaPreferences> {
        let value = self.settings_object()?;
        let advanced = &value["advanced"];
        Ok(OllamaPreferences {
            llm: advanced["llm"]["source"] == "ollama",
            embedder: advanced["embedder"]["source"] == "ollama",
            reranker: advanced["reranker"]["source"] == "ollama",
        })
    }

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

    /// A chip edits one saved name independently of the provider source.
    pub fn pick_ollama_model(
        &mut self,
        pick: &OllamaModelPick,
        path: &Path,
        ticket: &Ticket,
    ) -> Result<()> {
        ticket.check()?;
        let settings = self.provider_settings()?;
        let (key, previous) = match pick.role {
            OllamaModelRole::Llm => ("llmModel", settings.llm_model),
            OllamaModelRole::Embedder => ("embedderModel", settings.embedder_model),
            OllamaModelRole::Reranker => ("rerankerModel", settings.reranker_model),
        };
        if pick.endpoint != settings.base_url || pick.previous != previous {
            return Err(Error::Invalid(
                "Ollama settings changed. Check the saved endpoint again.".into(),
            ));
        }
        if pick.model.trim().is_empty() || pick.model.len() > 256 {
            return Err(Error::Invalid("Invalid Ollama model name".into()));
        }
        let mut value = self.settings_object()?;
        let advanced = value
            .as_object_mut()
            .ok_or(Error::Authentication)?
            .entry("advanced")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or_else(|| Error::Invalid("Unsupported advanced settings".into()))?;
        let provider = advanced
            .entry("ollama")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or_else(|| Error::Invalid("Unsupported Ollama settings".into()))?;
        let selected = previous.as_deref() == Some(pick.model.as_str());
        provider.insert(key.into(), json!((!selected).then_some(&pick.model)));
        if pick.role == OllamaModelRole::Embedder
            && let Some(embedder) = advanced
                .get_mut("embedder")
                .and_then(serde_json::Value::as_object_mut)
        {
            embedder.remove("nativeVerifiedDimensions");
        }
        self.persist_settings_object(value, path, ticket)
    }

    pub fn save_provider_settings(
        &mut self,
        mut settings: ProviderSettings,
        remote_password: Option<&[u8]>,
        path: &Path,
        ticket: &Ticket,
    ) -> Result<()> {
        ticket.check()?;
        let previous = self.provider_settings()?;
        if settings.base_url.is_empty()
            || settings.base_url.len() > 2048
            || !settings.valid_bearer_token()
            || !valid_timeout(settings.request_timeout_ms, previous.request_timeout_ms)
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
        if (settings.base_url != previous.base_url
            || settings.bearer_token != previous.bearer_token
            || settings.embedder_model != previous.embedder_model)
            && let Some(embedder) = advanced
                .get_mut("embedder")
                .and_then(serde_json::Value::as_object_mut)
        {
            embedder.remove("nativeVerifiedDimensions");
        }
        self.persist_settings_object(value, path, ticket)
    }

    pub fn ollama_embedding_selection(&self) -> Result<OllamaEmbeddingSelection> {
        let value = self.settings_object()?;
        let embedder = &value["advanced"]["embedder"];
        if embedder["source"] != "ollama" {
            return Ok(OllamaEmbeddingSelection::Bundled);
        }
        let dimensions = embedder["nativeVerifiedDimensions"]
            .as_u64()
            .and_then(|dim| usize::try_from(dim).ok())
            .filter(|dim| (1..=MAX_OLLAMA_EMBEDDING_DIMENSIONS).contains(dim));
        Ok(dimensions.map_or(
            OllamaEmbeddingSelection::Unverified,
            OllamaEmbeddingSelection::Verified,
        ))
    }

    pub fn save_ollama_embedding_selection(
        &mut self,
        selection: Option<(&str, usize)>,
        path: &Path,
        ticket: &Ticket,
    ) -> Result<()> {
        ticket.check()?;
        let mut value = self.settings_object()?;
        if value.get("advanced").is_none() {
            value["advanced"] = json!({});
        }
        let advanced = value["advanced"]
            .as_object_mut()
            .ok_or_else(|| Error::Invalid("Unsupported advanced settings".into()))?;
        let embedder = advanced
            .entry("embedder")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or_else(|| Error::Invalid("Unsupported embedder settings".into()))?;
        if let Some((model, dimensions)) = selection {
            if model.trim().is_empty()
                || model.len() > 256
                || !(1..=MAX_OLLAMA_EMBEDDING_DIMENSIONS).contains(&dimensions)
            {
                return Err(Error::Invalid(
                    "Unsupported Ollama embedding model or dimensions".into(),
                ));
            }
            embedder.insert("source".into(), json!("ollama"));
            embedder.insert("nativeVerifiedDimensions".into(), json!(dimensions));
            let ollama = advanced
                .entry("ollama")
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("Unsupported Ollama settings".into()))?;
            ollama.insert("embedderModel".into(), json!(model));
        } else {
            embedder.insert("source".into(), json!("bundled"));
        }
        self.persist_settings_object(value, path, ticket)
    }

    pub fn ollama_reranker_model(&self) -> Result<Option<String>> {
        self.ollama_text_model("reranker", "rerankerModel")
    }

    pub fn ollama_llm_model(&self) -> Result<Option<String>> {
        self.ollama_text_model("llm", "llmModel")
    }

    fn ollama_text_model(&self, role: &str, model_key: &str) -> Result<Option<String>> {
        let value = self.settings_object()?;
        if value["advanced"][role]["source"] != "ollama" {
            return Ok(None);
        }
        let model = value["advanced"]["ollama"][model_key]
            .as_str()
            .filter(|model| !model.trim().is_empty() && model.len() <= 256)
            .ok_or_else(|| Error::Invalid("Choose an Ollama model in Settings".into()))?;
        Ok(Some(model.to_owned()))
    }

    pub fn save_ollama_reranker_selection(
        &mut self,
        model: Option<&str>,
        path: &Path,
        ticket: &Ticket,
    ) -> Result<()> {
        self.save_ollama_text_selection("reranker", "rerankerModel", model, path, ticket)
    }

    pub fn save_ollama_llm_selection(
        &mut self,
        model: Option<&str>,
        path: &Path,
        ticket: &Ticket,
    ) -> Result<()> {
        self.save_ollama_text_selection("llm", "llmModel", model, path, ticket)
    }

    fn save_ollama_text_selection(
        &mut self,
        role: &str,
        model_key: &str,
        model: Option<&str>,
        path: &Path,
        ticket: &Ticket,
    ) -> Result<()> {
        ticket.check()?;
        let mut value = self.settings_object()?;
        if value.get("advanced").is_none() {
            value["advanced"] = json!({});
        }
        let advanced = value["advanced"]
            .as_object_mut()
            .ok_or_else(|| Error::Invalid("Unsupported advanced settings".into()))?;
        let provider = advanced
            .entry(role)
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or_else(|| Error::Invalid("Unsupported provider settings".into()))?;
        provider.insert(
            "source".into(),
            json!(if model.is_some() { "ollama" } else { "bundled" }),
        );
        if let Some(model) = model {
            if model.trim().is_empty() || model.len() > 256 {
                return Err(Error::Invalid("Choose an Ollama model in Settings".into()));
            }
            let ollama = advanced
                .entry("ollama")
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("Unsupported Ollama settings".into()))?;
            ollama.insert(model_key.into(), json!(model));
        }
        self.persist_settings_object(value, path, ticket)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeout_accepts_presets_or_existing_bounded_custom_value() {
        for ms in [15_000, 30_000, 60_000, 120_000, 300_000, 42_000] {
            assert!(valid_timeout(ms, 42_000));
        }
        assert!(!valid_timeout(42_000, 60_000));
        assert!(!valid_timeout(0, 0));
        assert!(!valid_timeout(u64::MAX, u64::MAX));
    }

    #[test]
    fn provider_debug_redacts_credentials_and_unvalidated_urls() {
        let settings = ProviderSettings {
            bearer_token: Some("synthetic-token".into()),
            base_url: "https://synthetic-user@example.invalid".into(),
            ..Default::default()
        };
        assert!(!format!("{settings:?}").contains("synthetic"));
    }
}
