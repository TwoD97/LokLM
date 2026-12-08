use loklm_core::{Error, Result, session::Ticket};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;

const MAX_REPLY: usize = 128 * 1024;

#[derive(Deserialize)]
struct Version {
    version: String,
}

#[derive(Deserialize)]
struct Tags {
    models: Vec<Tag>,
}

#[derive(Deserialize)]
struct Tag {
    name: String,
}

pub async fn probe_ollama(port: u16, ticket: &Ticket) -> Result<Value> {
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(3))
        .build()
        .map_err(|_| Error::Invalid("Could not initialize the local provider check".into()))?;
    let version: Version = get_json(&client, port, "version", ticket).await?;
    let tags: Tags = get_json(&client, port, "tags", ticket).await?;
    ticket.check()?;
    if version.version.is_empty() || version.version.len() > 128 {
        return Err(Error::Invalid("Invalid Ollama version response".into()));
    }
    let mut models = tags
        .models
        .into_iter()
        .map(|tag| tag.name)
        .filter(|name| !name.is_empty() && name.len() <= 256)
        .collect::<Vec<_>>();
    models.sort();
    models.dedup();
    models.truncate(50);
    Ok(json!({"version":version.version,"models":models}))
}

async fn get_json<T: serde::de::DeserializeOwned>(
    client: &reqwest::Client,
    port: u16,
    endpoint: &str,
    ticket: &Ticket,
) -> Result<T> {
    ticket.check()?;
    if port == 0 {
        return Err(Error::Invalid(
            "Choose a local Ollama port from 1 to 65535".into(),
        ));
    }
    let mut reply = client
        .get(format!("http://127.0.0.1:{port}/api/{endpoint}"))
        .send()
        .await
        .map_err(|_| Error::Invalid("Could not reach Ollama on this local port".into()))?;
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
