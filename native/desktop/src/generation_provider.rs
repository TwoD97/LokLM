use crate::provider_endpoint::ActiveProviders;
use crate::{answers, ollama_http::OllamaHttp, ollama_stream};
use loklm_core::{
    Error, Result, comparison_answer::ParsedAnswer, context_budget::ContextPlan,
    provider_settings::ProviderSettings, qa::Language, quiz, session::Ticket, vault::Vault,
};
use loklm_inference::{Model, QuizGeneration};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use zeroize::Zeroizing;

const CONTEXT_TOKENS: usize = 8192;

#[derive(Clone)]
pub enum Generator {
    Bundled(Arc<Model>),
    Ollama(Arc<OllamaGenerator>),
}

pub struct OllamaGenerator {
    http: OllamaHttp,
    model: String,
    base_url: String,
    timeout_ms: u64,
    allow_remote: bool,
    token_digest: Option<Zeroizing<[u8; 32]>>,
}

// Keep quiz completion bound to the credential used to start the request.
fn token_digest(settings: &ProviderSettings) -> Option<Zeroizing<[u8; 32]>> {
    settings
        .bearer_token
        .as_deref()
        .map(|token| Zeroizing::new(Sha256::digest(token.as_bytes()).into()))
}

#[derive(Default)]
struct RawOptions<'a> {
    context: Option<usize>,
    system: Option<&'a str>,
    schema: Option<Value>,
    max_tokens: usize,
    temperature: Option<f64>,
    require_complete: bool,
}

#[derive(Deserialize)]
struct Record {
    response: Option<String>,
    message: Option<Message>,
    done: Option<bool>,
    done_reason: Option<String>,
    error: Option<String>,
    prompt_eval_count: Option<usize>,
    eval_count: Option<usize>,
}

#[derive(Deserialize)]
struct Message {
    content: Option<String>,
}

#[derive(Default)]
struct Output {
    text: Zeroizing<String>,
    prompt_tokens: usize,
    output_tokens: usize,
}

impl OllamaGenerator {
    pub fn new(settings: &ProviderSettings, model: &str) -> Result<Self> {
        if model.trim().is_empty() || model.len() > 256 {
            return Err(Error::Invalid("Choose an Ollama generation model".into()));
        }
        let http = OllamaHttp::new(settings)?;
        http.endpoint("generate")?;
        Ok(Self {
            http,
            model: model.to_owned(),
            base_url: settings.base_url.clone(),
            timeout_ms: settings.request_timeout_ms,
            allow_remote: settings.allow_remote_ollama,
            token_digest: token_digest(settings),
        })
    }

    pub fn verify(&self, ticket: &Ticket) -> Result<()> {
        self.raw(
            "Reply with only the word ready.",
            RawOptions {
                max_tokens: 32,
                temperature: Some(0.0),
                require_complete: true,
                ..Default::default()
            },
            ticket,
        )?;
        Ok(())
    }

    fn is_current(&self, vault: &Vault) -> Result<bool> {
        let options = vault.provider_settings()?;
        Ok(
            vault.active_llm()?.as_deref() == Some(self.model.as_str())
                && options.base_url == self.base_url
                && options.request_timeout_ms == self.timeout_ms
                && token_digest(&options).as_deref() == self.token_digest.as_deref()
                && options.allow_remote_ollama == self.allow_remote,
        )
    }

    fn raw(&self, prompt: &str, options: RawOptions<'_>, ticket: &Ticket) -> Result<Output> {
        let mut body = json!({
            "model":self.model,
            "prompt":prompt,
            "think":false,
            "stream":true,
            "options":{"num_ctx":options.context.unwrap_or(CONTEXT_TOKENS),"num_predict":options.max_tokens}
        });
        if let Some(system) = options.system {
            body["system"] = json!(system);
        }
        if let Some(schema) = options.schema {
            body["format"] = schema;
        }
        if let Some(temperature) = options.temperature {
            body["options"]["temperature"] = json!(temperature);
        }
        self.generate("generate", &body, options.require_complete, ticket, |_| {
            Ok(())
        })
    }

    fn generate(
        &self,
        action: &str,
        body: &Value,
        require_complete: bool,
        ticket: &Ticket,
        mut emit: impl FnMut(&str) -> Result<()>,
    ) -> Result<Output> {
        let mut output = Output::default();
        let mut complete = false;
        ollama_stream::receive(
            self.http.request(action, body)?,
            ticket,
            |record: Record| {
                if record.error.is_some() {
                    return Err(Error::ProviderUnavailable("Ollama returned a generation error".into()));
                }
                if let Some(text) = record
                    .response
                    .or_else(|| record.message.and_then(|m| m.content))
                    && !text.is_empty()
                {
                    output.text.push_str(&text);
                    emit(&text)?;
                }
                if record.done == Some(true) {
                    if require_complete && record.done_reason.as_deref() == Some("length") {
                        return Err(Error::Invalid(
                            "Ollama reached the generation limit. Try a shorter input.".into(),
                        ));
                    }
                    output.prompt_tokens = record.prompt_eval_count.unwrap_or_default();
                    output.output_tokens = record.eval_count.unwrap_or_default();
                    complete = true;
                    Ok(false)
                } else {
                    Ok(true)
                }
            },
        )?;
        if !complete || output.text.trim().is_empty() {
            return Err(Error::ProviderUnavailable(
                "Ollama returned no complete generation".into(),
            ));
        }
        ticket.check()?;
        Ok(output)
    }
}

impl Generator {
    pub fn is_current(&self, vault: &Vault, bundled: Option<&Arc<Model>>) -> Result<bool> {
        match self {
            Self::Bundled(model) => Ok(vault.active_llm()?.is_none()
                && bundled.is_some_and(|active| Arc::ptr_eq(active, model))),
            Self::Ollama(generator) => generator.is_current(vault),
        }
    }

    pub fn assess(
        &self,
        plan: &loklm_core::evidence_assessment::Plan<'_>,
        language: Language,
        ticket: &Ticket,
    ) -> Result<loklm_core::evidence_assessment::Decision> {
        use loklm_core::evidence_assessment::{MAX_OUTPUT, SYSTEM};
        ticket.check()?;
        let raw = match self {
            Self::Bundled(model) => model.generate_assessment(plan, ticket),
            Self::Ollama(model) => model.raw(plan.prompt(), RawOptions {
                context: Some(plan.context()),
                system: Some(SYSTEM),
                schema: Some(plan.schema().clone()),
                max_tokens: MAX_OUTPUT,
                temperature: Some(0.0),
                require_complete: true,
            }, ticket).map(|output| output.text),
        };
        ticket.check()?;
        if matches!(raw, Err(Error::Revoked)) { return Err(Error::Revoked); }
        let decision = raw.ok().and_then(|text| plan.parse(&text, language));
        ticket.check()?;
        decision.ok_or_else(|| Error::Invalid(match language {
            Language::En => "The source comparison could not be completed. Please retry or narrow the source selection.",
            Language::De => "Der Quellenvergleich konnte nicht abgeschlossen werden. Bitte versuche es erneut oder grenze die Quellenauswahl ein.",
        }.into()))
    }

    pub fn generate_rewrite(
        &self,
        system: &str,
        prompt: &str,
        limit: usize,
        ticket: &Ticket,
    ) -> Result<String> {
        match self {
            Self::Bundled(model) => model.generate_rewrite(system, prompt, limit, ticket),
            Self::Ollama(_) => self.generate_session_utility(system, prompt, limit, ticket),
        }
    }

    pub fn generate_session_utility(
        &self,
        system: &str,
        prompt: &str,
        limit: usize,
        ticket: &Ticket,
    ) -> Result<String> {
        match self {
            Self::Bundled(model) => model.generate_session_utility(system, prompt, limit, ticket),
            Self::Ollama(model) => Ok(model
                .raw(
                    prompt,
                    RawOptions {
                        max_tokens: limit,
                        ..Default::default()
                    },
                    ticket,
                )?
                .text
                .trim()
                .to_owned()),
        }
    }

    pub fn generate_translation(
        &self,
        system: &str,
        prompt: &str,
        limit: usize,
        ticket: &Ticket,
    ) -> Result<String> {
        match self {
            Self::Bundled(model) => model.generate_translation(system, prompt, limit, ticket),
            Self::Ollama(model) => Ok(model
                .raw(
                    prompt,
                    RawOptions {
                        system: Some(system),
                        max_tokens: limit,
                        temperature: Some(0.0),
                        require_complete: true,
                        ..Default::default()
                    },
                    ticket,
                )?
                .text
                .trim()
                .to_owned()),
        }
    }

    pub fn generate_quiz(
        &self,
        language: Language,
        unit: &quiz::Unit,
        accepted_stems: &[String],
        ticket: &Ticket,
    ) -> Result<Option<QuizGeneration>> {
        match self {
            Self::Bundled(model) => model.generate_quiz(language, unit, accepted_stems, ticket),
            Self::Ollama(model) => {
                let Some(plan) = quiz::prepare_unit(language, unit)
                    .map_err(|error| Error::Invalid(error.to_string()))?
                else {
                    return Ok(None);
                };
                let output = model.raw(
                    &plan.prompt,
                    RawOptions {
                        system: Some(plan.system_prompt),
                        schema: Some(plan.json_schema),
                        max_tokens: plan.max_tokens,
                        require_complete: true,
                        ..Default::default()
                    },
                    ticket,
                )?;
                let unit = quiz::parse_unit_questions(&output.text, unit, accepted_stems)
                    .map_err(|_| Error::Invalid("Ollama Quiz response failed validation".into()))?;
                ticket.check()?;
                Ok(Some(QuizGeneration {
                    unit,
                    prompt_tokens: output.prompt_tokens,
                    output_tokens: output.output_tokens,
                }))
            }
        }
    }
}

impl answers::Provider for Generator {
    fn structured_chat(&self) -> bool {
        matches!(self, Self::Ollama(_))
    }

    fn checked(
        &self,
        context: &ContextPlan,
        language: Language,
        ticket: &Ticket,
    ) -> Result<ParsedAnswer> {
        match self {
            Self::Bundled(model) => Ok(model.generate_checked(context, language, ticket)?.parsed),
            Self::Ollama(_) => Err(Error::Unsupported(
                "Checked document answers require the bundled generator".into(),
            )),
        }
    }

    fn ordinary(
        &self,
        system: &str,
        prompt: &str,
        history: &[loklm_core::qa::HistoryMessage],
        plan: &ContextPlan,
        ticket: &Ticket,
        emit: &mut dyn FnMut(&str) -> Result<()>,
    ) -> Result<(String, Option<usize>)> {
        match self {
            Self::Bundled(model) => answers::Provider::ordinary(
                model.as_ref(), system, prompt, history, plan, ticket, emit,
            ),
            Self::Ollama(model) => {
                let mut messages = vec![json!({"role":"system","content":system})];
                messages.extend(history.iter().map(|turn| json!(turn)));
                messages.push(json!({"role":"user","content":prompt}));
                let output = model.generate("chat", &json!({
                    "model":model.model,
                    "messages":messages,
                    "stream":true,
                    "options":{"num_ctx":plan.context_tokens(),"num_predict":plan.max_tokens()}
                }), true, ticket, emit)?;
                let count = (output.output_tokens > 0).then_some(output.output_tokens);
                Ok((output.text.trim().to_owned(), count))
            }
        }
    }
}
