use crate::provider_endpoint;
use loklm_core::{Error, Result, provider_settings::ProviderSettings, session::Ticket};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::{sync::mpsc, time::Duration};
use zeroize::Zeroizing;

const MAX_REPLY_BYTES: usize = 512 * 1024;

pub struct OllamaHttp {
    client: reqwest::Client,
    base: reqwest::Url,
    allow_remote: bool,
}

impl OllamaHttp {
    pub fn new(settings: &ProviderSettings) -> Result<Self> {
        let timeout = Duration::from_millis(settings.request_timeout_ms.clamp(1_000, 300_000));
        provider_endpoint::require_connector()?;
        if !settings.valid_bearer_token() {
            return Err(Error::Invalid("Invalid Ollama bearer token".into()));
        }
        let base = provider_endpoint::parse(&settings.base_url)?;
        let mut headers = reqwest::header::HeaderMap::new();
        if let Some(token) = settings.bearer_token.as_deref() {
            let value = Zeroizing::new(format!("Bearer {token}"));
            let mut value = reqwest::header::HeaderValue::from_str(&value)
                .map_err(|_| Error::Invalid("Invalid Ollama bearer token".into()))?;
            value.set_sensitive(true);
            headers.insert(reqwest::header::AUTHORIZATION, value);
        }
        let builder = reqwest::Client::builder()
            .default_headers(headers)
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(timeout);
        #[cfg(feature = "ui-test")]
        let builder = if let Some(path) = std::env::var_os("LOKLM_NATIVE_TEST_OLLAMA_CA") {
            let certificate = reqwest::Certificate::from_pem(&std::fs::read(path)?)
                .map_err(|_| Error::Invalid("Invalid test Ollama certificate".into()))?;
            builder.add_root_certificate(certificate)
        } else {
            builder
        };
        let client = builder.build()
            .map_err(|_| Error::Invalid("Could not initialize the Ollama provider".into()))?;
        Ok(Self {
            client,
            base,
            allow_remote: settings.allow_remote_ollama,
        })
    }

    pub fn endpoint(&self, action: &str) -> Result<reqwest::Url> {
        provider_endpoint::request_url(&self.base, self.allow_remote, action)
    }

    pub fn get(&self, action: &str) -> Result<reqwest::RequestBuilder> {
        Ok(self.client.get(self.endpoint(action)?))
    }

    pub fn request(&self, action: &str, body: &Value) -> Result<reqwest::RequestBuilder> {
        Ok(self
            .client
            .post(self.endpoint(action)?)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(serde_json::to_vec(body)?))
    }

    pub fn post<T: DeserializeOwned + Send + 'static>(
        &self,
        action: &str,
        body: &Value,
        ticket: &Ticket,
    ) -> Result<T> {
        ticket.check()?;
        let request = self.request(action, body)?;
        let (sender, receiver) = mpsc::sync_channel(1);
        let task = tauri::async_runtime::spawn(async move {
            let _ = sender.send(read_json(request).await);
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
                    return Err(Error::Invalid("Ollama request stopped".into()));
                }
            }
        }
    }
}

async fn read_json<T: DeserializeOwned>(request: reqwest::RequestBuilder) -> Result<T> {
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
    let mut bytes = Zeroizing::new(Vec::new());
    while let Some(chunk) = reply
        .chunk()
        .await
        .map_err(|_| Error::Invalid("Could not read the Ollama response".into()))?
    {
        if bytes.len() + chunk.len() > MAX_REPLY_BYTES {
            return Err(Error::Invalid(
                "Ollama response exceeds the size limit".into(),
            ));
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| Error::Invalid("Invalid Ollama response".into()))
}
