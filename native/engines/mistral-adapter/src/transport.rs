//! Real SDK request/result/cancellation integration for ordinary generation.
//! Deliberately not a loader or the production inference facade: the external
//! harness must establish artifact/template identity and GPU kernel telemetry.
use crate::{
    Result, fail,
    policy::{self, Backend, MemoryEstimate, MemoryObservation},
    stream::{OrdinaryStream, TokenUsage},
};
use candle_core::DeviceLocation;
use either::Either;
use loklm_core::session::Ticket;
use mistralrs::{Device, Model, RequestBuilder, Response, TextMessageRole, TextMessages};
use std::{future::Future, time::Duration};
use tokio::time::Instant;
use zeroize::{Zeroize, Zeroizing};

/// Result deliberately cannot assert GPU execution from configured device data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecutionEvidence {
    Unobserved,
}

/// No Debug/Serialize implementation: output is never accidentally logged.
pub struct OrdinaryGeneration {
    pub text: Zeroizing<String>,
    pub prompt_tokens: usize,
    pub output_tokens: usize,
    pub execution_evidence: ExecutionEvidence,
}

pub struct OrdinaryRequest<'a> {
    pub system: &'a str,
    pub prompt: &'a str,
    pub max_output: usize,
    pub window: usize,
}

/// An explicit device selection plus external, fresh admission telemetry.
/// The observation is not trusted execution proof; production integration must
/// supply it from its observer and retain exclusive model ownership.
pub struct GpuAdmission<'a> {
    pub expected_device: &'a Device,
    pub backend: Backend,
    pub ordinal: usize,
    pub memory: Option<MemoryObservation>,
    pub estimate: MemoryEstimate,
}

async fn guarded<T>(
    ticket: &Ticket,
    deadline: Instant,
    future: impl Future<Output = T>,
) -> Result<T> {
    ticket.check()?;
    tokio::pin!(future);
    loop {
        if Instant::now() >= deadline {
            return Err(fail("mistral request deadline exceeded"));
        }
        tokio::select! {
            biased;
            _ = tokio::time::sleep(Duration::from_millis(20)) => { ticket.check()?; }
            result = &mut future => { ticket.check()?; return Ok(result); }
        }
    }
}

/// Ordinary generation with thinking disabled and the pinned Qwen GGUF framing.
/// Checked generation must continue through its separate admission path.
///
/// Use a single-model, nonmutating, exclusively owned harness. The caller must
/// retain the model and verified file guard until the engine is quiescent after
/// cancellation. Dropping this stream requests scheduler cancellation only.
pub async fn generate_ordinary_no_thinking(
    model: &Model,
    model_id: &str,
    gpu: GpuAdmission<'_>,
    input: OrdinaryRequest<'_>,
    ticket: &Ticket,
    mut emit: impl FnMut(&str) -> Result<()>,
) -> Result<OrdinaryGeneration> {
    ticket.check()?;
    policy::admit_memory(gpu.backend, gpu.ordinal, gpu.memory, gpu.estimate, ticket)?;
    let config = model
        .config_with_model(Some(model_id))
        .map_err(|_| fail("Model configuration unavailable"))?;
    let backend_matches = match gpu.backend {
        Backend::Cuda => {
            cfg!(feature = "cuda")
                && config.device.location()
                    == DeviceLocation::Cuda {
                        gpu_id: gpu.ordinal,
                    }
        }
        Backend::Metal => {
            cfg!(feature = "metal")
                && config.device.location()
                    == DeviceLocation::Metal {
                        gpu_id: gpu.ordinal,
                    }
        }
    };
    if !backend_matches || !config.device.same_device(gpu.expected_device) {
        return Err(fail(
            "Explicit GPU device required; CPU or alternate-device fallback refused",
        ));
    }
    if input.max_output == 0
        || input.max_output > 2048
        || input.window == 0
        || input.window > 8192
        || config.max_model_len.is_none_or(|n| n < input.window)
        || input.system.len().saturating_add(input.prompt.len()) > 1_048_576
    {
        return Err(fail("Ordinary request exceeds bounded model limits"));
    }
    let messages = TextMessages::new()
        .add_message(TextMessageRole::System, input.system)
        .add_message(TextMessageRole::User, input.prompt)
        .enable_thinking(false);
    let deadline = Instant::now() + Duration::from_secs(120);
    let tokens = guarded(
        ticket,
        deadline,
        model.tokenize_with_model(
            Either::Left(messages.clone()),
            None,
            true,
            true,
            Some(false),
            Some(model_id),
        ),
    )
    .await?
    .map_err(|_| fail("Actual chat tokenization failed"))?;
    // The pinned Qwen GGUF reserves IDs 248044 and higher. Only the
    // template-owned system/user/assistant framing and empty think block may
    // produce such IDs. Reject injected delimiters before submitting a request.
    let special = tokens.iter().copied().filter(|&id| id >= 248044);
    if !special.eq([248045, 248046, 248045, 248046, 248045, 248068, 248069]) {
        return Err(fail("Unexpected Qwen chat control tokens"));
    }
    let prompt_tokens = tokens.len();
    policy::admit_tokens(prompt_tokens, input.max_output, input.window, 0)?;
    let request = RequestBuilder::from(messages)
        .set_deterministic_sampler()
        .set_sampler_max_len(input.max_output)
        .set_sampler_n_choices(1)
        .with_truncate_sequence(false);
    let mut stream = guarded(
        ticket,
        deadline,
        model.stream_chat_request_with_model(request, Some(model_id)),
    )
    .await?
    .map_err(|_| fail("mistral generation submission failed"))?;
    let mut collected = OrdinaryStream::new(prompt_tokens, input.max_output);
    loop {
        let response = guarded(ticket, deadline, stream.next()).await?;
        let Some(response) = response else {
            break;
        };
        let Response::Chunk(mut chunk) = response else {
            // Never include upstream errors, which may contain prompts/output.
            return Err(fail("mistral returned a non-stream or failed response"));
        };
        if let Some(current) = chunk.usage.take() {
            collected.usage(TokenUsage {
                prompt: current.prompt_tokens,
                completion: current.completion_tokens,
                total: current.total_tokens,
            })?;
        }
        for mut choice in chunk.choices {
            // No private reasoning or tool data is emitted or added to output.
            if let Some(mut private) = choice.delta.reasoning_content.take() {
                private.zeroize();
            }
            if choice.index != 0
                || choice.delta.tool_calls.is_some()
                || choice.delta.audio.is_some()
            {
                return Err(fail("Unexpected choice or non-text response"));
            }
            if let Some(text) = choice.delta.content.take() {
                let text = Zeroizing::new(text);
                collected.content(&text, ticket, &mut emit)?;
            }
            if let Some(reason) = choice.finish_reason {
                collected.finish_reason(&reason)?;
            }
        }
        // Upstream can retain its sender after a final chunk. Do not wait for
        // channel closure once both completion and final usage are available.
        if collected.is_complete() {
            break;
        }
    }
    let (output, output_tokens) = collected.complete(ticket)?;
    Ok(OrdinaryGeneration {
        text: output,
        prompt_tokens,
        output_tokens,
        execution_evidence: ExecutionEvidence::Unobserved,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use loklm_core::session::Sessions;
    #[test]
    fn cancellation_drops_a_pending_wait_without_gpu_or_model() {
        let sessions = Sessions::default();
        sessions.publish(sessions.epoch()).unwrap();
        let ticket = sessions.ticket().unwrap();
        let canceled = ticket.clone();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(5)).await;
                canceled.cancel();
            });
            assert!(matches!(
                guarded(
                    &ticket,
                    Instant::now() + Duration::from_secs(1),
                    std::future::pending::<()>()
                )
                .await,
                Err(loklm_core::Error::Revoked)
            ));
        });
    }
}
