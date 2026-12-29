use crate::ollama_http::OllamaHttp;
use loklm_core::{Error, Result, provider_settings::ProviderSettings, session::Ticket};
use serde::Deserialize;
use serde_json::{Value, json};

const MAX_REPLY: usize = 128 * 1024;

#[derive(Deserialize)]
struct Version {
    version: String,
}

#[derive(Deserialize)]
struct Tags {
    models: Option<Vec<Tag>>,
}

#[derive(Deserialize)]
struct Tag {
    name: String,
}

pub async fn probe_ollama(port: u16, ticket: &Ticket) -> Result<Value> {
    if port == 0 {
        return Err(Error::Invalid(
            "Choose a local Ollama port from 1 to 65535".into(),
        ));
    }
    let settings = ProviderSettings {
        base_url: format!("http://127.0.0.1:{port}"),
        request_timeout_ms: 3_000,
        ..Default::default()
    };
    let (version, mut models) = probe(&settings, ticket).await?;
    models.sort();
    models.dedup();
    models.truncate(50);
    Ok(json!({"version":version,"models":models}))
}

pub async fn probe_endpoint(settings: &ProviderSettings, ticket: &Ticket) -> Result<Value> {
    let (version, models) = probe(settings, ticket).await?;
    Ok(json!({"version":version,"models":models}))
}

async fn probe(settings: &ProviderSettings, ticket: &Ticket) -> Result<(String, Vec<String>)> {
    let provider = OllamaHttp::new(settings)?;
    let version: Version = get_json(provider.get("version")?, ticket).await?;
    let tags: Tags = get_json(provider.get("tags")?, ticket).await?;
    ticket.check()?;
    if version.version.is_empty() || version.version.len() > 128 {
        return Err(Error::Invalid("Invalid Ollama version response".into()));
    }
    Ok((version.version, model_names(tags)))
}

// The response is byte-bounded by get_json. Preserve server order and keep
// saved selections discoverable even when they occur past the first 50 tags.
fn model_names(tags: Tags) -> Vec<String> {
    tags.models
        .unwrap_or_default()
        .into_iter()
        .map(|tag| tag.name)
        .filter(|name| !name.trim().is_empty() && name.len() <= 256)
        .collect()
}

async fn get_json<T: serde::de::DeserializeOwned>(
    request: reqwest::RequestBuilder,
    ticket: &Ticket,
) -> Result<T> {
    ticket.check()?;
    let mut reply = request
        .send()
        .await
        .map_err(|_| Error::Invalid("Could not reach the Ollama endpoint".into()))?;
    if !reply.status().is_success() {
        return Err(Error::Invalid(format!(
            "Ollama returned HTTP {}",
            reply.status().as_u16()
        )));
    }
    let mut body = Vec::new();
    while let Some(chunk) = reply
        .chunk()
        .await
        .map_err(|_| Error::Invalid("Could not read the local Ollama response".into()))?
    {
        ticket.check()?;
        if body.len() + chunk.len() > MAX_REPLY {
            return Err(Error::Invalid(
                "Ollama response exceeds the local check limit".into(),
            ));
        }
        body.extend_from_slice(&chunk);
    }
    ticket.check()?;
    serde_json::from_slice(&body).map_err(|_| Error::Invalid("Invalid Ollama response".into()))
}

#[test]
fn ollama_chips_preserve_catalog_order_and_late_choices() {
    assert!(model_names(serde_json::from_value(json!({})).unwrap()).is_empty());
    assert!(model_names(serde_json::from_value(json!({"models":null})).unwrap()).is_empty());
    let mut models = (0..55)
        .rev()
        .map(|n| Tag {
            name: format!("model-{n}"),
        })
        .collect::<Vec<_>>();
    models.push(Tag { name: " ".into() });
    models.push(Tag {
        name: "a".repeat(257),
    });
    let names = model_names(Tags {
        models: Some(models),
    });
    assert_eq!(names.len(), 55);
    assert_eq!(names[0], "model-54");
    assert_eq!(names[54], "model-0");
}
