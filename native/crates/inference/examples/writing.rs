//! Actual Writing generation using the explicit pinned GPU model and the original
//! session utility profile. Synthetic text only; run under the supervised runtime
//! window, never as part of unit tests. The English standard session prompt
//! stands in for the persisted answer-language baseline the desktop reads.
use loklm_core::{
    qa::{self, Depth, Language},
    session::Sessions,
    writing::{self, Mode},
};
use loklm_inference::{GpuLoadRequest, Model, ModelKind, gpu_policy};
use serde_json::json;
use std::{path::Path, time::Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var("LOKLM_WRITING_GPU_SUPERVISED").as_deref() != Ok("1") {
        return Err("Requires the bounded synthetic GPU supervisor".into());
    }
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 3 {
        return Err("Expected existing canonical Qwen4B GGUF, registry index and layers".into());
    }
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch())?;
    let ticket = sessions.ticket()?;
    let request = GpuLoadRequest {
        device: gpu_policy::DeviceId {
            backend: gpu_policy::compiled_backend().ok_or("No explicit GPU backend compiled")?,
            ordinal: args[1].parse()?,
        },
        requested_layers: args[2].parse()?,
    };
    let model = Model::load_on_gpu(Path::new(&args[0]), ModelKind::Qwen4B, request, &ticket)?;
    println!(
        "{}",
        json!({"phase":"loaded","capabilities":model.capability_report(&ticket)?,
        "observed_device_name":model.gpu_load_report().device_name(),
        "model_sha256":loklm_inference::QWEN4B_LOCAL_SHA})
    );
    let system = qa::system_prompt(Language::En, Depth::Standard, false);
    let sources = [
        (
            Language::En,
            "Hi team, please remember the ALPHA-47 meeting is on Tuesday at 10:30. Bring the project report. Thank you.",
        ),
        (
            Language::De,
            "Hallo zusammen, bitte denkt daran: Das Treffen ALPHA-47 findet am Dienstag um 10:30 statt. Bringt den Projektbericht mit. Vielen Dank.",
        ),
    ];
    let mut results = Vec::new();
    for (expected_language, source) in sources {
        for mode in [
            Mode::Improve,
            Mode::Formal,
            Mode::Casual,
            Mode::Concise,
            Mode::Expand,
            Mode::Simplify,
        ] {
            let (plan, detected) = writing::prepare_detecting_language(source, mode, 8192)?;
            assert_eq!(detected, expected_language);
            let started = Instant::now();
            let raw =
                model.generate_session_utility(system, &plan.prompt, plan.max_tokens, &ticket)?;
            let result = writing::finish(&raw, detected, mode)?;
            // These are factual/syntax smoke checks, not a writing-quality score.
            let row = json!({"source":source,"mode":mode,"detected":detected,
                "raw":raw,"result":result,"elapsed_ms":started.elapsed().as_millis(),
                "contains_meeting_code":result.text.contains("ALPHA-47"),
                "contains_private_thinking":result.text.contains("<think>"),
                "quality_review":"pending"});
            println!("{}", json!({"phase":"rewrite","result":row}));
            if !result.text.contains("ALPHA-47") || result.text.contains("<think>") {
                return Err(
                    "Synthetic fact/private-output smoke failed; preserve exact result".into(),
                );
            }
            results.push(row);
        }
    }
    let (plan, _) = writing::prepare_detecting_language(sources[0].1, Mode::Expand, 8192)?;
    let cancel_ticket = ticket.clone();
    let started = Instant::now();
    let result = std::thread::scope(|scope| {
        scope.spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(150));
            cancel_ticket.cancel();
        });
        model.generate_session_utility(system, &plan.prompt, plan.max_tokens, &ticket)
    });
    assert!(matches!(result, Err(loklm_core::Error::Revoked)));
    let cancel_ms = started.elapsed().as_millis();
    let next = sessions.ticket()?;
    let locking = sessions.clone();
    let started = Instant::now();
    let result = std::thread::scope(|scope| {
        scope.spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(150));
            locking.revoke();
        });
        model.generate_session_utility(system, &plan.prompt, plan.max_tokens, &next)
    });
    assert!(matches!(result, Err(loklm_core::Error::Revoked)));
    let lock_ms = started.elapsed().as_millis();
    sessions.publish(sessions.epoch())?;
    let resumed = sessions.ticket()?;
    let text = model.generate_session_utility(system, &plan.prompt, plan.max_tokens, &resumed)?;
    assert!(
        writing::finish(&text, Language::En, Mode::Expand)?
            .text
            .contains("ALPHA-47")
    );
    println!(
        "{}",
        json!({"phase":"complete","synthetic":true,"rewrites":results.len(),
        "cancel_ms":cancel_ms,"lock_ms":lock_ms,"clean_request_after_revocation":true,
        "quality_review":"pending","full_offload_proven":false})
    );
    Ok(())
}
