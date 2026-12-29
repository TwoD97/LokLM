use crate::provider_endpoint::ActiveProviders;
use crate::ollama_http::OllamaHttp;
use loklm_core::{
    Error, Result, models::prepare_rerank_passage, provider_settings::ProviderSettings,
    session::Ticket, vault::Vault,
};
use serde::Deserialize;
use serde_json::json;

const SCORE_INSTRUCTION: &str = "You rate how relevant a passage is to a query. Respond with ONLY a single number between 0 (irrelevant) and 1 (perfectly relevant). No words.";

pub struct OllamaReranker {
    http: OllamaHttp,
    model: String,
}

#[derive(Deserialize)]
struct ScoreReply {
    message: Option<Message>,
    done: Option<bool>,
    done_reason: Option<String>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct Message {
    content: String,
}

impl ScoreReply {
    fn score(self) -> Result<f64> {
        if self.error.is_some()
            || self.done != Some(true)
            || self.done_reason.as_deref() == Some("length")
        {
            return Err(Error::Invalid(
                "Ollama returned an incomplete reranking score".into(),
            ));
        }
        self.message
            .and_then(|message| message.content.trim().parse::<f64>().ok())
            .filter(|score| score.is_finite() && (0.0..=1.0).contains(score))
            .ok_or_else(|| {
                Error::Invalid("Ollama reranking requires one number from 0 to 1".into())
            })
    }
}

impl OllamaReranker {
    pub fn new(settings: &ProviderSettings, model: &str) -> Result<Self> {
        if model.trim().is_empty() || model.len() > 256 {
            return Err(Error::Invalid("Choose an Ollama reranking model".into()));
        }
        let http = OllamaHttp::new(settings)?;
        http.endpoint("chat")?;
        Ok(Self {
            http,
            model: model.into(),
        })
    }

    pub fn verify(&self, ticket: &Ticket) -> Result<()> {
        self.score("Which city is named?", "The workshop is in Berlin.", ticket)?;
        Ok(())
    }

    fn score(&self, query: &str, passage: &str, ticket: &Ticket) -> Result<f64> {
        let passage = prepare_rerank_passage(passage);
        let reply: ScoreReply = self.http.post("chat", &json!({
            "model":self.model,
            "stream":false,
            "options":{"temperature":0},
            "messages":[
                {"role":"system","content":SCORE_INSTRUCTION},
                {"role":"user","content":format!("Query: {query}\n\nPassage: {passage}\n\nScore:")}
            ]
        }), ticket)?;
        reply.score()
    }
}

pub enum Reranker<'a> {
    Bundled(&'a loklm_inference::Model),
    Ollama(OllamaReranker),
}

impl<'a> Reranker<'a> {
    pub fn selected(
        vault: &Vault,
        bundled: Option<&'a loklm_inference::Model>,
        gpu_bytes: Option<u64>,
    ) -> Result<Option<Self>> {
        let settings = vault.desktop_settings()?;
        if settings.reranker_enabled == Some(false) {
            return Ok(None);
        }
        if let Some(model) = vault.active_reranker()? {
            return Ok(Some(Self::Ollama(OllamaReranker::new(
                &vault.provider_settings()?,
                &model,
            )?)));
        }
        Ok(bundled.filter(|_| settings.reranker_decision(false, gpu_bytes).allows_bundled()).map(Self::Bundled))
    }

    pub fn rank(&self, query: &str, documents: &[String], ticket: &Ticket) -> Result<Vec<f64>> {
        match self {
            Self::Bundled(model) => model.rerank(query, documents, ticket),
            Self::Ollama(model) => documents
                .iter()
                .map(|text| model.score(query, text, ticket))
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_a_completed_numeric_score_in_range() {
        let response = |text, reason| ScoreReply {
            message: Some(Message {
                content: String::from(text),
            }),
            done: Some(true),
            done_reason: Some(String::from(reason)),
            error: None,
        };
        assert_eq!(response(" 8e-1 ", "stop").score().unwrap(), 0.8);
        for invalid in ["NaN", "1.1", "score: 0.8", "0.8\n0.9"] {
            assert!(response(invalid, "stop").score().is_err());
        }
        assert!(response("0.8", "length").score().is_err());
    }
}
