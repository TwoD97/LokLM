//! Explicit GPU smoke test: mode path/to/model.gguf registry-index layers.
//! Metadata-only template mode still takes only mode/path and does no inference.
//! Never discovers personal vaults or contacts an existing model server.
use loklm_core::{qa, session::Sessions};
use loklm_inference::{GpuLoadRequest, Model, ModelKind, gpu_policy};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 4 && !(args.len() == 2 && args[0] == "template") {
        return Err(
            "Expected mode, explicit GGUF path, registry device index and positive GPU layers"
                .into(),
        );
    }
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch())?;
    let ticket = sessions.ticket()?;
    if args[0] == "template" {
        loklm_inference::verify_qwen_template(std::path::Path::new(&args[1]), &ticket)?;
        println!(
            "{{\"template\":\"Qwen4B canonical ChatML\",\"untrusted_role_tokens_isolated\":true,\"tensor_weights_loaded\":false}}"
        );
        return Ok(());
    }
    let kind = match args[0].as_str() {
        "embedding" => ModelKind::BgeM3,
        "embedding-qwen" => ModelKind::Qwen3Embedding,
        "rerank" => ModelKind::BgeReranker,
        "generation" => ModelKind::Qwen4B,
        _ => return Err("Unknown mode".into()),
    };
    let request = GpuLoadRequest {
        device: gpu_policy::DeviceId {
            backend: gpu_policy::compiled_backend().ok_or("No explicit GPU backend compiled")?,
            ordinal: args[2].parse()?,
        },
        requested_layers: args[3].parse()?,
    };
    let model = Model::load_on_gpu(std::path::Path::new(&args[1]), kind, request, &ticket)?;
    // Captured while this load's Ticket is current. Placement is not an
    // achieved-layer count or proof that an operation has executed yet.
    let load_capabilities = model.capability_report(&ticket)?;
    let observed_device_name = model.gpu_load_report().device_name().to_owned();
    if args[0] == "rerank" {
        let documents = vec![
            "Berlin is the capital of Germany.".to_string(),
            "Bananas grow in tropical regions.".to_string(),
            "Berlin ist die Hauptstadt von Deutschland.".to_string(),
        ];
        let scores = model.rerank("What is the capital of Germany?", &documents, &ticket)?;
        if scores[0] <= scores[1] || scores[2] <= scores[1] {
            return Err("Reranker did not separate synthetic relevant passages".into());
        }
        println!(
            "{}",
            serde_json::json!({"scores":scores,"documents":documents,"model_sha256":kind.sha(),"runtime":loklm_inference::RUNTIME_ID,
                "load_capabilities":load_capabilities,"observed_device_name":observed_device_name,
                "gpu_layers":{"requested":request.requested_layers,"achieved":null,"full_offload_proven":false}})
        );
    } else if matches!(kind, ModelKind::BgeM3 | ModelKind::Qwen3Embedding) {
        let a = model.embed(
            "Berlin ist die Hauptstadt von Deutschland.",
            false,
            false,
            &ticket,
        )?;
        let b = model.embed("What is the capital of Germany?", true, false, &ticket)?;
        let norm = |vector: &[f32]| {
            vector
                .iter()
                .map(|value| f64::from(*value).powi(2))
                .sum::<f64>()
                .sqrt()
        };
        for vector in [&a, &b] {
            if vector.len() != loklm_core::models::EMBEDDING_DIM
                || vector.iter().any(|value| !value.is_finite())
                || (norm(vector) - 1.0).abs() > 0.0001
            {
                return Err(
                    "Embedding failed dimension, finite-value or normalization checks".into(),
                );
            }
        }
        let document_fingerprint = model.embedding_fingerprint(false)?;
        // Qwen uses a distinct instruction for code queries. Exercise that actual
        // path as well; a fingerprint by itself is not execution evidence.
        let code_query = if matches!(kind, ModelKind::Qwen3Embedding) {
            let vector = model.embed(
                "Where is the authentication handler defined?",
                true,
                true,
                &ticket,
            )?;
            if vector.len() != loklm_core::models::EMBEDDING_DIM
                || vector.iter().any(|value| !value.is_finite())
                || (norm(&vector) - 1.0).abs() > 0.0001
            {
                return Err("Code-query embedding failed vector checks".into());
            }
            let fingerprint = model.embedding_fingerprint(true)?;
            if fingerprint == document_fingerprint {
                return Err("Qwen document/code embedding profiles are not separated".into());
            }
            Some(
                serde_json::json!({"dimension":vector.len(),"norm":norm(&vector),"fingerprint":fingerprint}),
            )
        } else {
            None
        };
        println!(
            "{}",
            serde_json::json!({"mode":args[0],"model_sha256":kind.sha(),"runtime":loklm_inference::RUNTIME_ID,
                "dimension":a.len(),"norm":norm(&a),"query_norm":norm(&b),"query_cosine":a.iter().zip(&b).map(|(a,b)|a*b).sum::<f32>(),"fingerprint":document_fingerprint,"code_query":code_query,
                "load_capabilities":load_capabilities,"observed_device_name":observed_device_name,
                "gpu_layers":{"requested":request.requested_layers,"achieved":null,"full_offload_proven":false}})
        );
    } else {
        let hit=qa::Passage{document_id:7,chunk_id:11,document_title:"Synthetic library".into(),text:"The synthetic library access code is ALPHA-47. Der synthetische Bibliothekscode lautet ALPHA-47.".into(),heading_path:Some(vec!["Access".into()]),page_from:None,page_to:None,language:None,origin:None};
        let question = "What is the library access code? Answer in one sentence.";
        let system = qa::system_prompt(qa::Language::En, qa::Depth::Concise, false);
        let prompt = qa::build_prompt(
            question,
            std::slice::from_ref(&hit),
            &[],
            qa::Language::En,
            &[],
            None,
        );
        let mut chunks = 0;
        let answer = model.generate(system, &prompt, 256, &ticket, |_| {
            chunks += 1;
            Ok(())
        })?;
        let citations = qa::validate_citations(&answer, std::slice::from_ref(&hit))?;
        if !answer.contains("ALPHA-47") {
            return Err("Synthetic code missing from model answer".into());
        }
        println!(
            "{}",
            serde_json::json!({"question":question,"supplied":[hit],"answer":answer,"citations":citations,"stream_chunks":chunks,"runtime":loklm_inference::RUNTIME_ID,"model_sha256":kind.sha(),"synthetic":true,
                "load_capabilities":load_capabilities,"observed_device_name":observed_device_name,
                "gpu_layers":{"requested":request.requested_layers,"achieved":null,"full_offload_proven":false}})
        );
    }
    Ok(())
}
