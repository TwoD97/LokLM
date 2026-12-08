use loklm_core::{Error, Result, session::Ticket};
use serde::de::DeserializeOwned;
use std::{sync::mpsc, time::Duration};
use zeroize::Zeroizing;

const MAX_REPLY_BYTES: usize = 512 * 1024;

pub fn receive<T: DeserializeOwned + Send + 'static>(
    request: reqwest::RequestBuilder,
    ticket: &Ticket,
    mut accept: impl FnMut(T) -> Result<bool>,
) -> Result<()> {
    ticket.check()?;
    let (sender, receiver) = mpsc::channel();
    let task = tauri::async_runtime::spawn(async move {
        if let Err(error) = send_records(request, &sender).await {
            let _ = sender.send(Err(error));
        }
    });
    let result = (|| {
        loop {
            ticket.check()?;
            match receiver.recv_timeout(Duration::from_millis(25)) {
                Ok(record) => {
                    if !accept(record?)? {
                        return ticket.check();
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => (),
                Err(mpsc::RecvTimeoutError::Disconnected) => return ticket.check(),
            }
        }
    })();
    task.abort();
    result
}

async fn send_records<T: DeserializeOwned>(
    request: reqwest::RequestBuilder,
    sender: &mpsc::Sender<Result<T>>,
) -> Result<()> {
    let mut response = request
        .send()
        .await
        .map_err(|_| Error::ProviderUnavailable("Could not reach the Ollama endpoint".into()))?;
    if !response.status().is_success() {
        if response.status().is_server_error() {
            return Err(Error::ProviderUnavailable(format!(
                "Ollama returned HTTP {}", response.status().as_u16()
            )));
        }
        return Err(Error::Invalid(format!(
            "Ollama returned HTTP {}",
            response.status().as_u16()
        )));
    }
    let mut pending = Zeroizing::new(Vec::new());
    let mut total_bytes = 0;
    let send = |line: &[u8]| -> Result<()> {
        if !line.iter().all(u8::is_ascii_whitespace) {
            let value = serde_json::from_slice(line)
                .map_err(|_| Error::Invalid("Invalid Ollama generation record".into()))?;
            sender.send(Ok(value)).map_err(|_| Error::Revoked)?;
        }
        Ok(())
    };
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| Error::ProviderUnavailable("Could not read the Ollama generation stream".into()))?
    {
        total_bytes += chunk.len();
        if total_bytes > MAX_REPLY_BYTES {
            return Err(Error::Invalid(
                "Ollama generation response exceeds the size limit".into(),
            ));
        }
        pending.extend_from_slice(&chunk);
        let mut start = 0;
        for (index, byte) in pending.iter().enumerate() {
            if *byte == b'\n' {
                send(&pending[start..index])?;
                start = index + 1;
            }
        }
        pending.drain(..start);
    }
    send(&pending)
}
