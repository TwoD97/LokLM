//! Actual Translation generation. Synthetic inputs only; no training or download.
use loklm_core::{session::Sessions, translation};
use loklm_inference::{GpuLoadRequest, Model, ModelKind, gpu_policy};
use serde_json::json;
use std::{path::Path, time::Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var("LOKLM_TRANSLATION_GPU_SUPERVISED").as_deref() != Ok("1") {
        return Err("Requires the bounded synthetic GPU supervisor".into());
    }
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 3 {
        return Err("Expected pinned Qwen4B path, explicit registry index and layers".into());
    }
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch())?;
    let ticket = sessions.ticket()?;
    let model = Model::load_on_gpu(
        Path::new(&args[0]),
        ModelKind::Qwen4B,
        GpuLoadRequest {
            device: gpu_policy::DeviceId {
                backend: gpu_policy::compiled_backend().ok_or("No explicit GPU backend")?,
                ordinal: args[1].parse()?,
            },
            requested_layers: args[2].parse()?,
        },
        &ticket,
    )?;
    println!(
        "{}",
        json!({"phase":"loaded", "capabilities":model.capability_report(&ticket)?,
        "observed_device_name":model.gpu_load_report().device_name(),
        "model_sha256":loklm_inference::QWEN4B_LOCAL_SHA})
    );
    let paragraph = "Das Treffen ALPHA-47 beginnt am Dienstag um 10:30. Bitte bringt den Bericht mit. Die Adresse lautet https://example.invalid/alpha. ";
    let multichunk = format!(
        "  # ALPHA-47\n\n{}\n\n{}\n  ",
        paragraph.repeat(6),
        paragraph.repeat(6)
    );
    let cases = [
        (
            "de_en",
            "en",
            "  **ALPHA-47** findet am Dienstag um 10:30 statt. Bitte bringt den Bericht mit.\n\nWeitere Informationen: https://example.invalid/alpha\n  ",
        ),
        (
            "en_de",
            "de",
            "  The ALPHA-47 meeting starts on Tuesday at 10:30. Bring the report.\n\nDetails: https://example.invalid/alpha\n  ",
        ),
        (
            "ja_en",
            "en",
            "  ALPHA-47の会議は火曜日の10:30に始まります。報告書を持参してください。\n\n詳細: https://example.invalid/alpha\n  ",
        ),
        (
            "en_ja",
            "ja",
            "  The ALPHA-47 meeting starts on Tuesday at 10:30. Bring the report.\n\nDetails: https://example.invalid/alpha\n  ",
        ),
        ("de_en_multichunk", "en", multichunk.as_str()),
    ];
    for (name, target, source) in cases {
        let plan = translation::prepare_with_locale(source, target, 4096, "de-AT")?;
        if name.ends_with("multichunk") && plan.requests.len() < 2 {
            return Err("Synthetic multichunk input must exercise multiple model calls".into());
        }
        let started = Instant::now();
        let mut raw = Vec::new();
        for request in &plan.requests {
            raw.push(model.generate_translation(
                translation::SYSTEM_PROMPT,
                &request.prompt,
                request.max_tokens,
                &ticket,
            )?);
            println!(
                "{}",
                json!({"phase":"progress", "case":name,
                "completed":raw.len(), "total":plan.requests.len()})
            );
        }
        let output = plan.finish(&raw)?;
        let smoke = output.contains("ALPHA-47")
            && output.contains("10:30")
            && output.contains("https://example.invalid/alpha")
            && output.starts_with("  ")
            && output.ends_with("\n  ")
            && !output.contains("<think>");
        println!(
            "{}",
            json!({"phase":"translation", "case":name, "source":source,
            "target":target, "raw":raw, "text":output, "chunks":plan.requests.len(),
            "detected":plan.detected, "sentences":plan.sentences,
            "elapsed_ms":started.elapsed().as_millis(), "factual_syntax_smoke":smoke,
            "quality_review":"pending"})
        );
        if !smoke {
            return Err(
                "Literal identifier/URL/time/whitespace smoke failed; retain exact output".into(),
            );
        }
    }
    let plan = translation::prepare_with_locale(&multichunk, "en", 4096, "de-AT")?;
    let request = &plan.requests[0];
    let cancel_ticket = ticket.clone();
    let started = Instant::now();
    let cancelled = std::thread::scope(|scope| {
        scope.spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(150));
            cancel_ticket.cancel();
        });
        model.generate_translation(
            translation::SYSTEM_PROMPT,
            &request.prompt,
            request.max_tokens,
            &ticket,
        )
    });
    assert!(matches!(cancelled, Err(loklm_core::Error::Revoked)));
    let cancel_ms = started.elapsed().as_millis();
    let next = sessions.ticket()?;
    let locking = sessions.clone();
    let started = Instant::now();
    let locked = std::thread::scope(|scope| {
        scope.spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(150));
            locking.revoke();
        });
        model.generate_translation(
            translation::SYSTEM_PROMPT,
            &request.prompt,
            request.max_tokens,
            &next,
        )
    });
    assert!(matches!(locked, Err(loklm_core::Error::Revoked)));
    let lock_ms = started.elapsed().as_millis();
    sessions.publish(sessions.epoch())?;
    let resumed = sessions.ticket()?;
    let clean = model.generate_translation(
        translation::SYSTEM_PROMPT,
        &request.prompt,
        request.max_tokens,
        &resumed,
    )?;
    println!("{}", json!({"phase":"after_revocation", "raw":clean}));
    if clean.trim().is_empty() || clean.contains("<think>") {
        return Err("Clean request after revocation failed".into());
    }
    println!(
        "{}",
        json!({"phase":"complete", "translations":cases.len(), "synthetic":true,
        "cancel_ms":cancel_ms, "lock_ms":lock_ms, "clean_request_after_revocation":true,
        "quality_review":"pending", "full_offload_proven":false})
    );
    Ok(())
}
