//! One synthetic r4 Quiz unit through the actual production inference method.
//! No alternative prompt, grammar, parser, retries, or private source input.

#[cfg(not(feature = "gpu-cuda"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    Err("Quiz diagnostic requires the explicitly scheduled CUDA build".into())
}

#[cfg(feature = "gpu-cuda")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use loklm_core::{quiz, session::Sessions};
    use loklm_inference::{GpuLoadRequest, Model, ModelKind, gpu_policy};
    use serde_json::{Value, json};
    use sha2::{Digest, Sha256};
    use std::{io::Write, path::Path, time::Instant};

    if std::env::var("LOKLM_QUIZ_DIAGNOSTIC_SUPERVISED").as_deref() != Ok("1") {
        return Err("Requires explicit bounded diagnostic supervisor enrollment".into());
    }
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 3 || args[2] != "33" {
        return Err("Expected pinned Qwen4B path, explicit registry index and exactly 33 layers".into());
    }
    let capture = include_str!(
        "../../../../docs/migration/evidence/quiz-diagnostic-r4-fixture/source-en.json"
    );
    let fixture_sha = hex::encode(Sha256::digest(capture.as_bytes()));
    if fixture_sha != "ca279508adefbac2ce3aa99fab6d8e8f7a28e23f9e2c7ae62899743875f96315" {
        return Err("Synthetic r4 source receipt bytes changed".into());
    }
    let source: Value = serde_json::from_str(capture)?;
    let page = &source["source"]["document_page"];
    let chunks = page["chunks"].as_array().ok_or("Missing captured chunks")?;
    if page["document"]["id"] != 3 || chunks.len() != 1 || chunks[0]["chunk_id"] != 3 {
        return Err("Expected exactly the r4 document 3 / chunk 3 fixture".into());
    }
    let chunk = &chunks[0];
    let text = chunk["text"].as_str().ok_or("Missing captured text")?;
    // IPC omits token_count. For these unchanged ASCII/no-NUL bytes, the store
    // formula ceil(pre_storage_utf16 / 3.5) gives 59; this is derived, not captured.
    let token_count = (text.encode_utf16().count() as u64 * 2).div_ceil(7);
    if token_count != 59 || !text.is_ascii() || text.contains('\0') {
        return Err("Unexpected synthetic chunk/token-count derivation".into());
    }
    let document: quiz::Document = serde_json::from_value(json!({
        "docId": page["document"]["id"], "docTitle": page["document"]["title"],
        "chunks": [{"id":chunk["chunk_id"], "document_id":chunk["document_id"],
            "ordinal":chunk["ordinal"], "text":text, "token_count":token_count,
            "page_from":chunk["page_from"], "page_to":chunk["page_to"],
            "heading_path":chunk["heading_path"], "language":chunk["language"]}]
    }))?;
    let planned = quiz::plan_quiz(&[document])?;
    if planned.units.len() != 1 || planned.units[0].title != "ALPHA-47 project" {
        return Err("Expected the captured single r4 unit".into());
    }
    let unit = &planned.units[0];
    let plan = quiz::prepare_unit(quiz::Language::En, unit)?.ok_or("Empty r4 unit")?;
    // The explicit application language supplies the original session system
    // prompt; the deck language stays English for this English fixture.
    let system_language = quiz::Language::En;
    println!("{}", json!({"phase":"input", "synthetic":true,
        "fixture_sha256":fixture_sha, "language":"en", "system_language":"en", "unit":unit,
        "accepted_stems":[], "plan":plan, "token_count_provenance":"derived from captured ASCII text using store formula"}));
    std::io::stdout().flush()?;

    let sessions = Sessions::default();
    sessions.publish(sessions.epoch())?;
    let ticket = sessions.ticket()?;
    let index = args[1].parse()?;
    let started = Instant::now();
    let model = Model::load_on_gpu(Path::new(&args[0]), ModelKind::Qwen4B,
        GpuLoadRequest { device: gpu_policy::DeviceId {
            backend: gpu_policy::compiled_backend().ok_or("No CUDA backend")?, ordinal:index },
            requested_layers:33 }, &ticket)?;
    println!("{}", json!({"phase":"loaded", "model_sha256":loklm_inference::QWEN4B_LOCAL_SHA,
        "registry_index":index, "layers":33, "capabilities":model.capability_report(&ticket)?,
        "observed_device_name":model.gpu_load_report().device_name(),
        "elapsed_ms":started.elapsed().as_millis()}));
    std::io::stdout().flush()?;
    let started = Instant::now();
    // Exactly one production call. Empty accepted results are diagnostic data,
    // never rewritten into success or retried with another generation path.
    let generated = match model.generate_quiz(
        system_language, quiz::Language::En, unit, &[], &ticket,
    ) {
        Ok(Some(value)) => value,
        Ok(None) => return Err("Production method unexpectedly skipped the nonempty unit".into()),
        Err(error) => {
            println!("{}", json!({"phase":"generation_error", "error":error.to_string(),
                "counts_available":false, "raw_available":false}));
            return Err(error.into());
        }
    };
    println!("{}", json!({"phase":"diagnostic", "questions":generated.unit.questions,
        "rejected":generated.unit.rejected, "truncated_tail":generated.unit.truncated_tail,
        "prompt_tokens":generated.prompt_tokens, "output_tokens":generated.output_tokens,
        "elapsed_ms":started.elapsed().as_millis(), "raw_available":false,
        "quality_review":"pending; parsed acceptance is not factual correctness"}));
    println!("{}", json!({"phase":"complete", "calls":1, "synthetic":true,
        "quiz_acceptance":false, "diagnostic_capture_only":true,
        "full_offload_proven":false}));
    Ok(())
}
