#![cfg(feature = "storage")]
use loklm_core::{qa::Language, session::Sessions, settings::DesktopSettings, vault::Vault};
use serde_json::{Value, json};

#[test]
fn ollama_settings_persist_without_transferring_remote_consent() {
    use loklm_core::provider_settings::{OllamaEmbeddingSelection, ProviderSettings};

    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("loklm.vault");
    let password = b"Synthetic-Password-42!";
    let mut vault = Vault::create(
        "Synthetic",
        password,
        b"synthetic recovery phrase for provider fixture",
    )
    .unwrap();
    vault.body["kv"]["user.settings"] = json!(
        json!({"advanced":{"ollama":{"bearerToken":"synthetic-token","future":42}}}).to_string()
    );
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let ticket = sessions.ticket().unwrap();
    let mut settings = ProviderSettings {
        base_url: "http://ollama.example.invalid:11434".into(),
        bearer_token: Some("synthetic-token".into()),
        llm_model: Some("generation".into()),
        embedder_model: Some("embedding".into()),
        reranker_model: Some("ranking".into()),
        allow_remote_ollama: true,
        ..ProviderSettings::default()
    };
    assert!(
        vault
            .save_provider_settings(settings.clone(), Some(b"wrong"), &path, &ticket)
            .is_err()
    );
    assert!(!path.exists());
    vault
        .save_provider_settings(settings.clone(), Some(password), &path, &ticket)
        .unwrap();
    let mut reopened = Vault::open(&path, password).unwrap();
    assert_eq!(reopened.provider_settings().unwrap(), settings);
    assert!(!format!("{settings:?}").contains("synthetic-token"));
    assert!(!String::from_utf8_lossy(&std::fs::read(&path).unwrap()).contains("synthetic-token"));
    reopened
        .save_ollama_embedding_selection(Some(("embedding", 3)), &path, &ticket)
        .unwrap();
    assert_eq!(reopened.ollama_reranker_model().unwrap(), None);
    reopened
        .save_ollama_reranker_selection(Some("ranking"), &path, &ticket)
        .unwrap();
    assert_eq!(reopened.ollama_llm_model().unwrap(), None);
    reopened
        .save_ollama_llm_selection(Some("generation"), &path, &ticket)
        .unwrap();
    assert!(matches!(
        Vault::open(&path, password)
            .unwrap()
            .ollama_embedding_selection()
            .unwrap(),
        OllamaEmbeddingSelection::Verified(3)
    ));
    settings.base_url.push_str("/changed");
    settings.bearer_token = None;
    reopened
        .save_provider_settings(settings.clone(), None, &path, &ticket)
        .unwrap();
    settings.allow_remote_ollama = false;
    let reopened = Vault::open(&path, password).unwrap();
    assert_eq!(reopened.provider_settings().unwrap(), settings);
    assert_eq!(
        reopened.ollama_reranker_model().unwrap().as_deref(),
        Some("ranking")
    );
    assert_eq!(
        reopened.ollama_llm_model().unwrap().as_deref(),
        Some("generation")
    );
    assert!(matches!(
        reopened.ollama_embedding_selection().unwrap(),
        OllamaEmbeddingSelection::Unverified
    ));
    let raw: Value =
        serde_json::from_str(reopened.body["kv"]["user.settings"].as_str().unwrap()).unwrap();
    assert!(raw["advanced"]["ollama"]["bearerToken"].is_null());
    assert_eq!(raw["advanced"]["ollama"]["future"], 42);
}

#[test]
fn response_language_follows_forced_answer_language_then_ui_locale() {
    let mut vault = Vault::create(
        "Synthetic",
        b"Synthetic-Password-42!",
        b"synthetic recovery phrase for language fixture",
    )
    .unwrap();
    let cases = [
        (json!({}), Language::De),
        (json!({"basic":{"language":"en"}}), Language::En),
        (json!({"basic":{"language":"de"}}), Language::De),
        (
            json!({"basic":{"language":"en","answerLanguage":"auto"}}),
            Language::En,
        ),
        (
            json!({"basic":{"language":"de","answerLanguage":"auto"}}),
            Language::De,
        ),
        (
            json!({"basic":{"language":"de","answerLanguage":"en"}}),
            Language::En,
        ),
        (
            json!({"basic":{"language":"en","answerLanguage":"de"}}),
            Language::De,
        ),
        // Unsupported or malformed values fall back exactly like the organizer locale.
        (
            json!({"basic":{"language":"fr","answerLanguage":"fr"}}),
            Language::De,
        ),
        (
            json!({"basic":{"language":"en","answerLanguage":"EN"}}),
            Language::En,
        ),
        (
            json!({"basic":{"language":"en","answerLanguage":true}}),
            Language::En,
        ),
    ];
    for (settings, expected) in cases {
        vault.body["kv"]["user.settings"] = json!(settings.to_string());
        assert_eq!(vault.response_language(), expected, "{settings}");
    }
    vault.body["kv"]["user.settings"] = json!("not-json");
    assert_eq!(vault.response_language(), Language::De);
    vault.body["kv"]
        .as_object_mut()
        .unwrap()
        .remove("user.settings");
    assert_eq!(vault.response_language(), Language::De);
}

#[test]
fn settings_preserve_unknown_fields_encrypt_and_rollback_failed_writes() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("loklm.vault");
    let password = b"Synthetic-Password-42!";
    let mut vault = Vault::create(
        "Synthetic",
        password,
        b"synthetic recovery phrase for settings fixture",
    )
    .unwrap();
    vault.body["kv"]["user.settings"]=json!(json!({"basic":{"theme":"dark","language":"de","modules":{"futureModule":false}},"advanced":{"unknown":"SYNTHETIC-PRIVATE-SENTINEL"},"security":{"autoLockMinutes":5,"future":true}}).to_string());
    vault.body["kv"]["unrelated"] = json!("untouched");
    vault.persist(&path).unwrap();
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let ticket = sessions.ticket().unwrap();
    assert_eq!(vault.desktop_settings().unwrap().auto_lock_minutes, 5);
    assert_eq!(vault.desktop_settings().unwrap().language, "de");
    // Existing save payloads without a language keep the original default.
    assert_eq!(
        serde_json::from_value::<DesktopSettings>(json!({"theme":"dark","autoLockMinutes":5}))
            .unwrap()
            .language,
        "de"
    );
    assert_eq!(
        serde_json::to_value(vault.organizer_preferences()).unwrap(),
        json!({"language":"de","weekStartsOn":1})
    );
    let saved_preferences = vault.body["kv"]["user.settings"].clone();
    vault.body["kv"]["user.settings"] = json!(
        json!({"basic":{"language":"en","weekStartsOn":0},"advanced":{"private":"must-not-leak"}})
            .to_string()
    );
    assert_eq!(
        serde_json::to_value(vault.organizer_preferences()).unwrap(),
        json!({"language":"en","weekStartsOn":0})
    );
    assert_eq!(vault.desktop_settings().unwrap().language, "en");
    vault.body["kv"]["user.settings"] = saved_preferences;
    let settings = DesktopSettings {
        theme: "light".into(),
        auto_lock_minutes: 60,
        language: "en".into(),
        answer_language: Some("de".into()),
        week_starts_on: Some(0),
        start_view: Some("chat".into()),
        modules: Some([("calendar".into(), false)].into()),
        reranker_enabled: Some(false),
    };
    let before = vault.body.clone();
    std::fs::write(root.path().join("blocked"), b"synthetic blocker").unwrap();
    assert!(
        vault
            .save_desktop_settings(&settings, &root.path().join("blocked/fail.vault"), &ticket)
            .is_err()
    );
    assert_eq!(vault.body, before);
    vault
        .save_desktop_settings(&settings, &path, &ticket)
        .unwrap();
    let reopened = Vault::open(&path, password).unwrap();
    assert_eq!(reopened.desktop_settings().unwrap(), settings);
    assert_eq!(
        reopened.response_language_for_query("The library opens on Tuesday."),
        Language::De
    );
    assert_eq!(reopened.organizer_preferences().week_starts_on, 0);
    let saved: Value =
        serde_json::from_str(reopened.body["kv"]["user.settings"].as_str().unwrap()).unwrap();
    assert_eq!(saved["basic"]["language"], "en");
    assert_eq!(saved["security"]["future"], true);
    assert_eq!(saved["basic"]["modules"]["futureModule"], false);
    assert_eq!(saved["advanced"]["unknown"], "SYNTHETIC-PRIVATE-SENTINEL");
    assert_eq!(reopened.body["kv"]["unrelated"], "untouched");
    let bytes = std::fs::read(&path).unwrap();
    assert!(
        !bytes
            .windows(b"SYNTHETIC-PRIVATE-SENTINEL".len())
            .any(|w| w == b"SYNTHETIC-PRIVATE-SENTINEL")
    );
    let before = vault.body.clone();
    ticket.cancel();
    assert!(
        vault
            .save_desktop_settings(&DesktopSettings::default(), &path, &ticket)
            .is_err()
    );
    assert_eq!(vault.body, before);
    let ticket = sessions.ticket().unwrap();
    assert!(
        vault
            .save_desktop_settings(
                &DesktopSettings {
                    theme: "invalid".into(),
                    auto_lock_minutes: 15,
                    language: "de".into(),
                    ..DesktopSettings::default()
                },
                &path,
                &ticket
            )
            .is_err()
    );
    assert!(
        vault
            .save_desktop_settings(
                &DesktopSettings {
                    theme: "light".into(),
                    auto_lock_minutes: 15,
                    language: "fr".into(),
                    ..DesktopSettings::default()
                },
                &path,
                &ticket
            )
            .is_err()
    );
    vault.body["kv"]["user.settings"] = json!("not-json");
    assert_eq!(
        serde_json::to_value(vault.organizer_preferences()).unwrap(),
        json!({"language":"de","weekStartsOn":1})
    );
    assert!(
        vault
            .save_desktop_settings(&settings, &path, &ticket)
            .is_err()
    );
    assert_eq!(vault.body["kv"]["user.settings"], "not-json");
}
