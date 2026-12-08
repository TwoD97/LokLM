use crate::provider_endpoint;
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
use std::{sync::mpsc, time::Duration};
use zeroize::Zeroizing;

const MAX_REPLY_BYTES: usize = 512 * 1024;
const CALIBRATION_TEXT: &str = "LokLM embedding dimension check";

pub struct OllamaEmbedder {
    client: reqwest::Client,
    endpoint: reqwest::Url,
    model: String,
}

#[derive(Deserialize)]
struct Reply {
    embeddings: Vec<Vec<f32>>,
}

impl OllamaEmbedder {
    pub fn new(settings: &ProviderSettings, model: &str) -> Result<Self> {
        let endpoint = provider_endpoint::parse(&settings.base_url)?;
        let endpoint =
            provider_endpoint::request_url(&endpoint, settings.allow_remote_ollama, "embed")?;
        if endpoint.scheme() != "http" {
            return Err(Error::Invalid(
                "This build supports HTTP Ollama endpoints only".into(),
            ));
        }
        if model.trim().is_empty() || model.len() > 256 {
            return Err(Error::Invalid("Choose an Ollama embedding model".into()));
        }
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_millis(
                settings.request_timeout_ms.clamp(1_000, 300_000),
            ))
            .build()
            .map_err(|_| Error::Invalid("Could not initialize Ollama embeddings".into()))?;
        Ok(Self {
            client,
            endpoint,
            model: model.to_owned(),
        })
    }

    pub fn calibrate(&self, ticket: &Ticket) -> Result<usize> {
        Ok(self.embed(CALIBRATION_TEXT, None, ticket)?.len())
    }

    fn embed(&self, text: &str, expected: Option<usize>, ticket: &Ticket) -> Result<Vec<f32>> {
        ticket.check()?;
        let body = serde_json::to_vec(&json!({"model":self.model,"input":[text]}))?;
        let request = self
            .client
            .post(self.endpoint.clone())
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body);
        let (sender, receiver) = mpsc::sync_channel(1);
        let task = tauri::async_runtime::spawn(async move {
            let _ = sender.send(read_embedding(request, expected).await);
        });
        loop {
            if let Err(error) = ticket.check() {
                task.abort();
                return Err(error);
            }
            match receiver.recv_timeout(Duration::from_millis(25)) {
                Ok(result) => {
                    ticket.check()?;
                    return result;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => (),
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(Error::Invalid("Ollama embedding request stopped".into()));
                }
            }
        }
    }
}

async fn read_embedding(
    request: reqwest::RequestBuilder,
    expected: Option<usize>,
) -> Result<Vec<f32>> {
    let mut reply = request
        .send()
        .await
        .map_err(|_| Error::Invalid("Could not reach the Ollama embedding endpoint".into()))?;
    if !reply.status().is_success() {
        return Err(Error::Invalid(format!(
            "Ollama embeddings returned HTTP {}",
            reply.status().as_u16()
        )));
    }
    let mut bytes = Zeroizing::new(Vec::new());
    while let Some(chunk) = reply
        .chunk()
        .await
        .map_err(|_| Error::Invalid("Could not read the Ollama embedding response".into()))?
    {
        if bytes.len() + chunk.len() > MAX_REPLY_BYTES {
            return Err(Error::Invalid(
                "Ollama embedding response exceeds the size limit".into(),
            ));
        }
        bytes.extend_from_slice(&chunk);
    }
    let Reply { embeddings } = serde_json::from_slice(&bytes)
        .map_err(|_| Error::Invalid("Invalid Ollama embedding response".into()))?;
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
            "Ollama embedding dimensions changed. Verify the model in Settings and reindex.".into(),
        ));
    }
    normalize(&mut vector, dimensions)?;
    Ok(vector)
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
        match vault.ollama_embedding_selection()? {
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
            } => Ok(hex::encode(Sha256::digest(serde_json::to_vec(&json!([
                "ollama-embed-v1",
                provider.endpoint.as_str(),
                provider.model,
                dimensions
            ]))?))),
        }
    }

    pub fn embed(&self, text: &str, query: bool, ticket: &Ticket) -> Result<Vec<f32>> {
        match self {
            Self::Bundled(model) => model.embed(text, query, false, ticket),
            Self::Ollama {
                provider,
                dimensions,
            } => provider.embed(text, Some(*dimensions), ticket),
        }
    }
}
