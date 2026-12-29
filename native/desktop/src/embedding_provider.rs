use crate::provider_endpoint::ActiveProviders;
use crate::ollama_http::OllamaHttp;
use loklm_core::{
    Error, Result,
    models::{EMBEDDING_DIM, normalize},
    provider_settings::{
        MAX_OLLAMA_EMBEDDING_DIMENSIONS, OllamaEmbeddingSelection, ProviderSettings,
    },
    session::Ticket,
    vault::Vault,
};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
const CALIBRATION_TEXT: &str = "LokLM embedding dimension check";

pub struct OllamaEmbedder {
    http: OllamaHttp,
    model: String,
    auth_scope: Option<[u8; 32]>,
}

#[derive(Deserialize)]
struct Reply {
    embeddings: Vec<Vec<f32>>,
}

impl OllamaEmbedder {
    pub fn new(settings: &ProviderSettings, model: &str) -> Result<Self> {
        if model.trim().is_empty() || model.len() > 256 {
            return Err(Error::Invalid("Choose an Ollama embedding model".into()));
        }
        let http = OllamaHttp::new(settings)?;
        http.endpoint("embed")?;
        Ok(Self {
            http,
            model: model.to_owned(),
            auth_scope: settings.bearer_token.as_deref()
                .map(|token| Sha256::digest(token.as_bytes()).into()),
        })
    }
    pub fn calibrate(&self, ticket: &Ticket) -> Result<usize> {
        Ok(self.embed(CALIBRATION_TEXT, None, ticket)?.len())
    }

    fn embed(&self, text: &str, expected: Option<usize>, ticket: &Ticket) -> Result<Vec<f32>> {
        let Reply { embeddings } =
            self.http
                .post("embed", &json!({"model":self.model,"input":[text]}), ticket)?;
        let [mut vector]: [Vec<f32>; 1] = embeddings
            .try_into()
            .map_err(|_| Error::Invalid("Ollama did not return one embedding".into()))?;
        if !(1..=MAX_OLLAMA_EMBEDDING_DIMENSIONS).contains(&vector.len()) {
            return Err(Error::Invalid(
                "Unsupported Ollama embedding dimensions".into(),
            ));
        }
        let dimensions = expected.unwrap_or(vector.len());
        if vector.len() != dimensions {
            return Err(Error::Invalid(
                "Ollama embedding dimensions changed. Verify the model in Settings and reindex."
                    .into(),
            ));
        }
        normalize(&mut vector, dimensions)?;
        Ok(vector)
    }
}

pub enum Embedder<'a> {
    Bundled(&'a loklm_inference::Model),
    Ollama {
        provider: OllamaEmbedder,
        dimensions: usize,
    },
}

impl<'a> Embedder<'a> {
    pub fn selected(
        vault: &Vault,
        bundled: Option<&'a loklm_inference::Model>,
    ) -> Result<Option<Self>> {
        match vault.active_embedder()? {
            OllamaEmbeddingSelection::Bundled => Ok(bundled.map(Self::Bundled)),
            OllamaEmbeddingSelection::Unverified => Err(Error::Invalid(
                "Verify the Ollama embedding model in Settings before indexing or searching."
                    .into(),
            )),
            OllamaEmbeddingSelection::Verified(dimensions) => {
                let settings = vault.provider_settings()?;
                let model = settings
                    .embedder_model
                    .as_deref()
                    .ok_or_else(|| Error::Invalid("Choose an Ollama embedding model".into()))?;
                let provider = OllamaEmbedder::new(&settings, model)?;
                Ok(Some(Self::Ollama {
                    provider,
                    dimensions,
                }))
            }
        }
    }

    pub fn dimensions(&self) -> usize {
        match self {
            Self::Bundled(_) => EMBEDDING_DIM,
            Self::Ollama { dimensions, .. } => *dimensions,
        }
    }

    pub fn fingerprint(&self) -> Result<String> {
        match self {
            Self::Bundled(model) => model.embedding_fingerprint(false),
            Self::Ollama {
                provider,
                dimensions,
            } => {
                let mut identity = vec![
                    json!("ollama-embed-v1"),
                    json!(provider.http.endpoint("embed")?.as_str()),
                    json!(provider.model),
                    json!(dimensions),
                ];
                if let Some(auth_scope) = provider.auth_scope {
                    identity.push(json!(hex::encode(auth_scope)));
                }
                Ok(hex::encode(Sha256::digest(serde_json::to_vec(&identity)?)))
            }
        }
    }

    pub fn embed(
        &self,
        text: &str,
        query: bool,
        codebase: bool,
        ticket: &Ticket,
    ) -> Result<Vec<f32>> {
        match self {
            Self::Bundled(model) => model.embed(text, query, codebase, ticket),
            Self::Ollama {
                provider,
                dimensions,
            } => provider.embed(text, Some(*dimensions), ticket),
        }
    }
}
