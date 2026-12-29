use serde_json::Value;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Drain {
    Idle,
    Lock,
    Quit,
}

impl Drain {
    pub fn begin(&mut self, next: Self) -> bool {
        if matches!((*self, next), (Self::Idle, Self::Lock | Self::Quit) | (Self::Lock, Self::Quit)) {
            *self = next;
            true
        } else {
            false
        }
    }

    pub fn finish_lock(&mut self) {
        if *self == Self::Lock {
            *self = Self::Idle;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Availability {
    Checking,
    Ready,
    OnDemand,
    External,
    NeedsVerification,
    ProviderUnavailable,
    Unloaded,
    Off,
    AutomaticOff,
    Unavailable,
    LoadFailed,
}

impl Availability {
    pub fn usable(self) -> bool {
        matches!(self, Self::Ready | Self::OnDemand | Self::External)
    }

    pub fn label(self, german: bool) -> &'static str {
        let (en, de) = match self {
            Self::Checking => ("Checking…", "Wird geprüft…"),
            Self::Ready => ("Ready", "Bereit"),
            Self::OnDemand => ("On demand", "Bei Bedarf"),
            Self::External => ("External provider", "Externer Anbieter"),
            Self::NeedsVerification => ("Verification required", "Prüfung erforderlich"),
            Self::ProviderUnavailable => ("Provider unavailable", "Anbieter nicht verfügbar"),
            Self::Unloaded => ("Not loaded", "Nicht geladen"),
            Self::Off => ("Off", "Aus"),
            Self::AutomaticOff => ("Off in Auto", "Automatisch aus"),
            Self::Unavailable => ("Unavailable", "Nicht verfügbar"),
            Self::LoadFailed => ("Load failed", "Laden fehlgeschlagen"),
        };
        if german { de } else { en }
    }

    pub fn hint(self, german: bool) -> Option<&'static str> {
        let (en, de) = match self {
            Self::External => ("Connection checked on request.", "Verbindung wird bei einer Anfrage geprüft."),
            Self::NeedsVerification => ("Verify the embedding model in Advanced settings.", "Einbettungsmodell unter Erweitert prüfen."),
            Self::ProviderUnavailable => ("Check the selected provider in Advanced settings.", "Gewählten Anbieter unter Erweitert prüfen."),
            Self::Unloaded => ("Check model files and device selection.", "Modelldateien und Geräteauswahl prüfen."),
            Self::AutomaticOff => ("Insufficient or unknown GPU memory.", "Zu wenig oder unbekannter Grafikspeicher."),
            Self::Unavailable => ("No available GPU.", "Keine GPU verfügbar."),
            Self::LoadFailed => ("Retry or choose a model file in System.", "Erneut versuchen oder in System eine Modelldatei auswählen."),
            _ => return None,
        };
        Some(if german { de } else { en })
    }
}

pub fn organizer(settings: &Value) -> bool {
    matches!(settings["startView"].as_str(), Some(name @ ("calendar" | "notes" | "todos"))
        if settings["modules"][name] != false)
}

pub fn gpu_supported(status: &Value) -> bool {
    let build = &status["gpu"]["build"];
    build["load_blocker"].is_null() && build["compiled_gpu_backend"].is_string()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Retry {
    ReadStatus,
    ChooseDevice,
    LoadSaved { workspace: Option<u64>, revision: u64 },
    Settings,
}

impl Retry {
    pub fn load_request(self) -> Option<Value> {
        let Self::LoadSaved { workspace, revision } = self else { return None };
        Some(serde_json::json!({"action":"load_model","kind":"prepared_qa",
            "workspace":workspace,"gpu_revision":revision}))
    }
}

// A configured path and selected device make generation available on demand.
// Neither proves that an explicit load completed or survived cancellation.
pub fn finish_load(
    started: u64,
    current: u64,
    failed: bool,
    rows: &mut [Availability; 3],
) -> bool {
    if started != current {
        return false;
    }
    if failed || rows[0] == Availability::OnDemand {
        if rows[0] == Availability::OnDemand {
            rows[0] = Availability::LoadFailed;
        }
        return false;
    }
    rows[0].usable() && rows[1].usable()
}

// Only offer preparation for explicitly remembered, nonresident local roles.
// Interactive discovery invalidates existing slots. Automatic discovery runs only at unlock.
pub fn retry(status: &Value, read_failed: bool) -> Retry {
    if read_failed {
        return Retry::ReadStatus;
    }
    let gpu = &status["gpu"];
    let local = |key: &str| status[key]["source"] == "bundled" && status[key]["preferred"] != true;
    let missing = |role: &str| status["models"][role] == false
        && gpu["preparation"][role]["saved"].is_string();
    let chat = local("ollamaLlm") && status["generation"]["on_demand"] == true
        && status["models"]["generator"] == false;
    let search = local("ollamaEmbedder") && missing("embedding");
    let refinement = local("ollamaReranker") && missing("reranker")
        && status["settings"]["rerankerEnabled"] != false
        && (status["ollamaReranker"]["allowBundled"] == true
            || (gpu["selected"].is_null() && status["ollamaReranker"]["decision"] == "gpu-unavailable"));
    if status["unlocked"] != true || !(chat || search || refinement) || !gpu_supported(status)
    {
        return Retry::Settings;
    }
    if gpu["selected"].is_null() {
        return if ["generator", "embedding", "reranker"].iter().any(|key| !gpu["loaded"][*key].is_null()) {
            Retry::Settings
        } else {
            Retry::ChooseDevice
        };
    }
    if gpu["inventory_current"] != true || !gpu["selected"].is_object()
        || !gpu["devices"].as_array().is_some_and(|devices| devices.iter().any(|d| d["device"] == gpu["selected"]))
    {
        return Retry::Settings;
    }
    let Some(revision) = gpu["revision"].as_u64() else { return Retry::Settings };
    let workspace = status["workspace"].as_u64();
    if workspace.is_none() && !status["workspace"].is_null() {
        return Retry::Settings;
    }
    Retry::LoadSaved { workspace, revision }
}

pub fn needs_embedding_verification(status: &Value) -> bool {
    status["ollamaEmbedder"]["source"] == "ollama" && status["ollamaEmbedder"]["ready"] != true
}

fn unavailable(status: &Value, key: &str) -> bool {
    status[key]["preferred"] == true && status[key]["source"] != "ollama"
}

pub fn needs_provider_setup(status: &Value) -> bool {
    needs_embedding_verification(status) || unavailable(status, "ollamaLlm")
        || unavailable(status, "ollamaEmbedder")
}

fn no_gpu(status: &Value) -> bool {
    !gpu_supported(status)
        || (status["gpu"]["inventory_current"] == true
            && status["gpu"]["devices"].as_array().is_none_or(Vec::is_empty))
}

pub fn checklist(status: &Value) -> Option<[Availability; 3]> {
    use Availability::*;
    let models = &status["models"];
    let external = |key: &str| status[key]["source"] == "ollama";
    let chat = if unavailable(status, "ollamaLlm") {
        ProviderUnavailable
    } else if external("ollamaLlm") {
        External
    } else if models["generator"] == true {
        Ready
    } else if status["generation"]["ready"].as_bool()? {
        OnDemand
    } else {
        Unloaded
    };
    let search = if unavailable(status, "ollamaEmbedder") {
        ProviderUnavailable
    } else if needs_embedding_verification(status) {
        NeedsVerification
    } else if external("ollamaEmbedder") {
        External
    } else if models["embedding"].as_bool()? {
        Ready
    } else {
        Unloaded
    };
    let refinement = match status["ollamaReranker"]["decision"].as_str() {
        Some("disabled") => Off,
        _ if unavailable(status, "ollamaReranker") => ProviderUnavailable,
        Some("low-vram" | "unknown-vram") => AutomaticOff,
        // No selected device is not the same as no GPU: before the user has
        // searched and chosen one, the row only needs attention in Settings.
        Some("gpu-unavailable") if no_gpu(status) => Unavailable,
        Some("gpu-unavailable") => Unloaded,
        _ if external("ollamaReranker") => External,
        _ if models["reranker"] == true => Ready,
        _ => Unloaded,
    };
    let mut rows = [chat, search, refinement];
    for (index, key) in ["generator", "embedding", "reranker"].into_iter().enumerate() {
        if status["gpu"]["parked"][key] == true && rows[index] == Ready { rows[index] = OnDemand; }
        if status["gpu"]["warming"] == true && matches!(rows[index], Unloaded | OnDemand) {
            rows[index] = Checking;
        }
        if status["preparationFailures"].as_array().is_some_and(|roles| roles.iter().any(|r| r == key)) {
            rows[index] = LoadFailed;
        }
    }
    Some(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn saved_model() -> Value {
        let device = json!({"backend":"cuda","registry_index":7});
        json!({
            "unlocked":true, "workspace":4, "generation":{"on_demand":true,"ready":true},
            "models":{"generator":false,"embedding":true},
            "ollamaLlm":{"source":"bundled","preferred":false},
            "gpu":{"build":{"compiled_gpu_backend":"cuda","load_blocker":null},
                "selected":device,"revision":11,"inventory_current":true,
                "devices":[{"device":device}]}
        })
    }

    #[test]
    fn automatic_preparation_tracks_progress_and_preserves_partial_success() {
        use Availability::*;
        let mut status = saved_model();
        status["gpu"]["warming"] = json!(true);
        assert_eq!(checklist(&status), Some([Checking, Ready, Checking]));
        status["models"]["generator"] = json!(true);
        status["gpu"]["warming"] = json!(false);
        status["preparationFailures"] = json!(["reranker"]);
        assert_eq!(checklist(&status), Some([Ready, Ready, LoadFailed]));
        status["gpu"]["parked"] = json!({"embedding":true});
        assert_eq!(checklist(&status), Some([Ready, OnDemand, LoadFailed]));
    }

    #[test]
    fn preparation_saved_search_can_retry_without_a_local_generator() {
        use Availability::*;
        let mut status = saved_model();
        status["generation"] = json!({"on_demand":false,"ready":true});
        status["ollamaLlm"] = json!({"source":"ollama","preferred":true});
        status["ollamaEmbedder"] = json!({"source":"bundled","preferred":false});
        status["ollamaReranker"] = json!({"source":"bundled","decision":"disabled","allowBundled":false});
        status["models"] = json!({"generator":false,"embedding":false,"reranker":false});
        status["gpu"]["preparation"] = json!({"embedding":{"saved":"qwen_embedding"},"reranker":{"saved":"reranker"}});
        assert!(retry(&status, false).load_request().is_some());
        status["preparationFailures"] = json!(["embedding"]);
        let mut rows = checklist(&status).unwrap();
        assert_eq!(rows, [External, LoadFailed, Off]);
        assert!(!finish_load(7, 7, false, &mut rows));
        status["preparationFailures"] = json!([]);
        status["models"]["embedding"] = json!(true);
        assert_eq!(retry(&status, false), Retry::Settings);
        let mut rows = checklist(&status).unwrap();
        assert!(finish_load(7, 7, false, &mut rows));
        status["ollamaReranker"] = json!({"source":"bundled","decision":"manual","allowBundled":true});
        assert!(retry(&status, false).load_request().is_some());
        status["preparationFailures"] = json!(["reranker"]);
        let mut rows = checklist(&status).unwrap();
        assert_eq!(rows, [External, Ready, LoadFailed]);
        assert!(finish_load(7, 7, false, &mut rows));
    }

    #[test]
    fn preparation_inactive_external_preference_does_not_claim_bundled_readiness() {
        let mut status = saved_model();
        status["ollamaLlm"]["preferred"] = json!(true);
        status["ollamaEmbedder"] = json!({"source":"bundled","preferred":true});
        status["gpu"]["preparation"] = json!({"embedding":{"saved":"bge"}});
        assert!(needs_provider_setup(&status));
        assert!(checklist(&status).unwrap()[..2].iter().all(|row| !row.usable()));
        status["models"]["embedding"] = json!(false);
        assert_eq!(retry(&status, false), Retry::Settings);
    }

    #[test]
    fn preparation_retry_distinguishes_status_error_from_saved_model_failure() {
        let mut status = saved_model();
        assert_eq!(retry(&status, true), Retry::ReadStatus);
        assert_eq!(retry(&status, true).load_request(), None);
        for revision in [11, 12] {
            status["gpu"]["revision"] = json!(revision);
            assert_eq!(retry(&status, false).load_request(), Some(json!({
                "action":"load_model","kind":"prepared_qa","gpu_revision":revision,"workspace":4
            })));
            let mut rows = checklist(&status).unwrap();
            assert_eq!(rows[0], Availability::OnDemand);
            assert!(!finish_load(2, 2, true, &mut rows));
            assert_eq!(rows[0], Availability::LoadFailed);
        }
        status["models"]["generator"] = json!(true);
        let mut rows = checklist(&status).unwrap();
        assert!(!finish_load(2, 3, false, &mut rows));
        assert!(finish_load(3, 3, false, &mut rows));
        assert!(retry(&status, false).load_request().is_none());
        rows[1] = Availability::Unloaded;
        assert!(!finish_load(3, 3, false, &mut rows));
        assert_eq!(rows[0], Availability::Ready);
    }

    #[test]
    fn preparation_retry_requires_explicit_device_and_saved_local_choice() {
        let mut status = saved_model();
        status["gpu"]["selected"] = Value::Null;
        status["gpu"]["preferred"] = json!({"device":{"backend":"cuda","registry_index":7}});
        assert_eq!(retry(&status, false), Retry::ChooseDevice);
        status["gpu"]["loaded"] = json!({"embedding":{"device":"occupied"}});
        assert_eq!(retry(&status, false), Retry::Settings);
        for (path, value) in [
            ("/unlocked", json!(false)),
            ("/generation/on_demand", json!(false)),
            ("/ollamaLlm/source", json!("ollama")),
            ("/ollamaLlm/preferred", json!(true)),
            ("/gpu/inventory_current", json!(false)),
            ("/gpu/devices", json!([])),
            ("/gpu/revision", Value::Null),
            ("/gpu/build/load_blocker", json!("unsupported")),
            ("/gpu/build/compiled_gpu_backend", Value::Null),
        ] {
            let mut status = saved_model();
            *status.pointer_mut(path).unwrap() = value;
            assert_eq!(retry(&status, false), Retry::Settings, "{path}");
        }
    }

    #[test]
    fn preparation_quit_owns_drain_even_when_lock_finishes_late() {
        let mut drain = Drain::Idle;
        assert!(drain.begin(Drain::Lock));
        assert!(!drain.begin(Drain::Lock));
        drain.finish_lock();
        assert_eq!(drain, Drain::Idle);
        assert!(drain.begin(Drain::Lock));
        assert!(drain.begin(Drain::Quit));
        drain.finish_lock();
        assert!(!drain.begin(Drain::Lock));
        assert!(!drain.begin(Drain::Quit));
        assert_eq!(drain, Drain::Quit);
    }

    #[test]
    fn preparation_skips_only_enabled_personal_tools() {
        for name in ["notes", "calendar", "todos"] {
            let mut settings = json!({"startView":name,"modules":{}});
            assert!(organizer(&settings));
            settings["modules"][name] = json!(false);
            assert!(!organizer(&settings));
        }
        assert!(!organizer(&json!({"startView":"library"})));
    }

    #[test]
    fn preparation_core_read_failure_retry_and_optional_policy() {
        use Availability::*;
        let mut status = json!({"generation":{"ready":false},"models":{}});
        assert!(checklist(&status).is_none());
        status["models"]["embedding"] = json!(true);
        assert_eq!(checklist(&status), Some([Unloaded, Ready, Unloaded]));
        status["generation"]["ready"] = json!(true);
        status["ollamaReranker"] = json!({"decision":"unknown-vram"});
        assert_eq!(checklist(&status), Some([OnDemand, Ready, AutomaticOff]));
        status["ollamaReranker"]["decision"] = json!("gpu-unavailable");
        let rows = checklist(&status).unwrap();
        assert!(rows[..2].iter().all(|state| state.usable()));
        assert_eq!(rows[2], Unavailable);
        status["gpu"] = json!({"build":{"compiled_gpu_backend":"cuda","load_blocker":null},
            "inventory_current":false,"devices":[]});
        assert_eq!(checklist(&status).unwrap()[2], Unloaded);
        status["gpu"]["inventory_current"] = json!(true);
        assert_eq!(checklist(&status).unwrap()[2], Unavailable);
        status["gpu"]["devices"] = json!([{"device":{"backend":"cuda","registry_index":0}}]);
        assert_eq!(checklist(&status).unwrap()[2], Unloaded);
        assert_eq!(AutomaticOff.label(true), "Automatisch aus");
    }

    #[test]
    fn preparation_requires_verification_after_an_embedding_chip_change() {
        let mut status = json!({"ollamaLlm":{"source":"ollama"},
            "ollamaEmbedder":{"source":"ollama","ready":false},
            "ollamaReranker":{"decision":"disabled"}});
        let mut rows = checklist(&status).unwrap();
        assert_eq!(rows[1], Availability::NeedsVerification);
        assert!(!rows[1].usable());
        rows[0] = Availability::Ready;
        assert!(!finish_load(7, 7, false, &mut rows));
        status["ollamaEmbedder"]["ready"] = json!(true);
        assert_eq!(checklist(&status), Some([Availability::External, Availability::External, Availability::Off]));
    }
}
