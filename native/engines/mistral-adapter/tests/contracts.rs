use loklm_core::{
    context_budget::{self, ContextInput},
    models::Embedder,
    qa::Language,
    session::{Sessions, Ticket},
};
use loklm_mistral_adapter::{QWEN4B_BYTES, QWEN4B_SHA, checked::PreparedChecked, policy::*};
use serde_json::{Value, json};

fn session() -> (Sessions, Ticket) {
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let ticket = sessions.ticket().unwrap();
    (sessions, ticket)
}

#[test]
fn family_name_or_similar_quant_is_not_baseline_identity() {
    assert!(check_baseline_claim(QWEN4B_SHA, QWEN4B_BYTES, "qwen35").is_ok());
    assert!(check_baseline_claim(QWEN4B_SHA, QWEN4B_BYTES + 1, "qwen35").is_err());
    assert!(check_baseline_claim(&"0".repeat(64), QWEN4B_BYTES, "qwen35").is_err());
    assert!(check_baseline_claim(QWEN4B_SHA, QWEN4B_BYTES, "qwen3").is_err());
}

#[test]
fn unsupported_baselines_and_checked_composition_never_admit() {
    let (_, ticket) = session();
    for capability in [
        Capability::CheckedBounded128,
        Capability::BgeM3GgufEmbedding,
        Capability::Qwen3GgufEmbedding,
        Capability::BgeGgufReranking,
    ] {
        assert!(require_capability(capability, &ticket).is_err());
    }
    assert!(require_capability(Capability::OrdinaryGenerationCandidate, &ticket).is_ok());
    ticket.cancel();
    assert!(matches!(
        require_capability(Capability::OrdinaryGenerationCandidate, &ticket),
        Err(loklm_core::Error::Revoked)
    ));
}

#[test]
fn memory_admission_refuses_unknown_stale_wrong_device_and_overflow() {
    let (_, ticket) = session();
    let estimate = MemoryEstimate {
        weights: 100,
        context: 20,
        workspace: 20,
        headroom: 10,
    };
    let observation = MemoryObservation {
        backend: Backend::Cuda,
        ordinal: 1,
        available_bytes: 150,
        age_millis: 0,
    };
    let admit =
        |observation, estimate| admit_memory(Backend::Cuda, 1, observation, estimate, &ticket);
    assert!(admit(Some(observation), estimate).is_ok());
    assert!(admit(None, estimate).is_err());
    assert!(
        admit(
            Some(MemoryObservation {
                available_bytes: 149,
                ..observation
            }),
            estimate
        )
        .is_err()
    );
    assert!(
        admit(
            Some(MemoryObservation {
                age_millis: 1001,
                ..observation
            }),
            estimate
        )
        .is_err()
    );
    assert!(
        admit(
            Some(MemoryObservation {
                ordinal: 0,
                ..observation
            }),
            estimate
        )
        .is_err()
    );
    assert!(
        admit(
            Some(MemoryObservation {
                backend: Backend::Metal,
                ..observation
            }),
            estimate
        )
        .is_err()
    );
    assert!(
        admit(
            Some(observation),
            MemoryEstimate {
                weights: u64::MAX,
                ..estimate
            }
        )
        .is_err()
    );
    assert!(
        admit(
            Some(observation),
            MemoryEstimate {
                context: 0,
                ..estimate
            }
        )
        .is_err()
    );
}

#[test]
fn token_admission_uses_combined_actual_budget_without_truncation() {
    assert!(admit_tokens(100, 200, 400, 100).is_ok());
    for (prompt, output, window, margin) in [
        (101, 200, 400, 100),
        (usize::MAX, 1, 8192, 0),
        (1, 1, 8193, 0),
        (1, 0, 100, 0),
        (0, 1, 100, 0),
    ] {
        assert!(admit_tokens(prompt, output, window, margin).is_err());
    }
}

#[test]
fn vector_domain_never_reuses_llama_or_other_backend_profiles() {
    use sha2::{Digest, Sha256};
    let sha = "06507c7b42688469c4e7298b0a1e16deff06caf291cf0a5b278c308249c3e439";
    let profile = |backend, codebase| {
        vector_profile(
            sha,
            Embedder::Qwen3Embedding,
            codebase,
            backend,
            "q8_0-last-f32-l2",
        )
        .unwrap()
    };
    let cuda = profile(Backend::Cuda, false);
    assert_eq!(cuda.len(), 64);
    assert_ne!(cuda, profile(Backend::Metal, false));
    assert_ne!(cuda, profile(Backend::Cuda, true));
    let base = loklm_core::models::fingerprint(sha, 1024, Embedder::Qwen3Embedding, false).unwrap();
    let llama = hex::encode(Sha256::digest(format!("{base}:llama-cpp-2-0.1.161-cpu-v1")));
    assert_ne!(cuda, base);
    assert_ne!(cuda, llama);
    assert!(
        vector_profile(
            sha,
            Embedder::BgeM3,
            false,
            Backend::Cuda,
            "q8_0-last-f32-l2"
        )
        .is_err()
    );
}

#[test]
fn checked_preparation_uses_original_ordered_schema_and_rejects_untrusted_envelopes() {
    let (_, ticket) = session();
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../crates/core/tests/fixtures/original-context-budget.json"
    ))
    .unwrap();
    let mut prepared_count = 0;
    for case in fixture["cases"].as_array().unwrap() {
        let input: ContextInput = serde_json::from_value(case["input"].clone()).unwrap();
        let Ok(context) = context_budget::plan(&input) else {
            continue;
        };
        if !context.fits() || context.context_tokens() > 8192 {
            continue;
        }
        let Some(bundle) = context.checked_bundle() else {
            continue;
        };
        let Some(plan) = bundle.comparison_plan() else {
            continue;
        };
        let prepared = PreparedChecked::new(&context, input.language, &ticket).unwrap();
        prepared_count += 1;
        assert_eq!(
            prepared.ordered_schema(),
            serde_json::to_string(plan.json_schema()).unwrap()
        );
        assert!(prepared.require_runtime_support(&ticket).is_err());
        assert!(prepared.admit_actual_tokens(usize::MAX, &ticket).is_err());
        assert!(prepared.validate_envelope("{}", &ticket).is_err());
        assert!(
            prepared
                .validate_envelope(r#"{"answer":"forged [999:999]"}"#, &ticket)
                .is_err()
        );
        let other = if input.language == Language::En {
            Language::De
        } else {
            Language::En
        };
        assert!(PreparedChecked::new(&context, other, &ticket).is_err());
    }
    assert!(
        prepared_count > 0,
        "fixture must exercise actual checked catalogs"
    );
}

#[test]
fn checked_preparation_requires_a_bundle_and_live_ticket() {
    let (sessions, ticket) = session();
    let input: ContextInput = serde_json::from_value(json!({
        "contextTokens": 4096, "question": "Synthetic", "language": "en", "hits": []
    }))
    .unwrap();
    let context = context_budget::plan(&input).unwrap();
    assert!(PreparedChecked::new(&context, Language::En, &ticket).is_err());
    sessions.revoke();
    assert!(matches!(
        PreparedChecked::new(&context, Language::En, &ticket),
        Err(loklm_core::Error::Revoked)
    ));
}
