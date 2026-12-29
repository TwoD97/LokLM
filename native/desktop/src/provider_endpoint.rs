use loklm_core::{
    Error, Result,
    provider_settings::{OllamaEmbeddingSelection, ProviderSettings},
    vault::Vault,
};
use reqwest::Url;
use serde_json::Value;
use std::sync::OnceLock;

// Match TierMarker.ts. Only a valid wizard marker can opt out a packaged install.
fn marker_enabled(raw: &str) -> bool {
    let Ok(marker) = serde_json::from_str::<serde_json::Value>(raw) else {
        return true;
    };
    !matches!(marker["tier"].as_str(), Some("lite" | "standard" | "pro"))
        || marker["ollamaConnector"] != false
}

fn tier_marker() -> Option<&'static str> {
    static MARKER: OnceLock<Option<String>> = OnceLock::new();
    MARKER.get_or_init(|| {
        if cfg!(debug_assertions) {
            return None;
        }
        let sibling = std::env::current_exe()
            .ok()
            .map(|exe| exe.with_file_name("loklm-tier.json"));
        #[cfg(target_os = "macos")]
        let sibling = sibling.filter(|path| path.exists()).or_else(|| {
            std::env::var_os("HOME").map(|home| {
                std::path::PathBuf::from(home).join("Library/Application Support/LokLM/loklm-tier.json")
            })
        });
        sibling
            .and_then(|path| std::fs::read_to_string(path).ok())
    }).as_deref()
}

pub fn connector_enabled() -> bool {
    tier_marker().is_none_or(marker_enabled)
}

pub fn lite_tier() -> bool {
    effective_lite(std::env::var("LOKLM_TIER").ok().as_deref(), tier_marker())
}

fn effective_lite(setting: Option<&str>, marker: Option<&str>) -> bool {
    match setting {
        Some("lite") => true,
        Some("standard" | "pro") => false,
        _ => marker.and_then(|raw| serde_json::from_str::<Value>(raw).ok())
            .is_some_and(|marker| marker["tier"] == "lite"),
    }
}

pub fn require_connector() -> Result<()> {
    if connector_enabled() {
        Ok(())
    } else {
        Err(Error::Invalid("Ollama was disabled at installation".into()))
    }
}

pub(super) fn switch_all(
    runtime: &super::Runtime,
    live: &mut super::Live,
    selection: loklm_core::provider_settings::AllProviders,
    job: &super::index_activity::Job<'_>,
    ticket: &loklm_core::session::Ticket,
) -> Result<serde_json::Value> {
    use super::embedding_provider::{Embedder, OllamaEmbedder};
    use loklm_core::provider_settings::AllProviders;
    use serde_json::json;

    require_connector()?;
    let vault = live.vault.as_mut().ok_or(Error::Revoked)?;
    let german = vault.organizer_preferences().language == "de";
    vault.switch_all_providers(
        &selection,
        &runtime.root.join("loklm.vault"),
        ticket,
        |candidate| match candidate {
            Some((settings, model)) => {
                // Use the saved connection and its existing remote consent only.
                OllamaEmbedder::new(settings, model)?.calibrate(ticket)
            }
            None => {
                let model = live.embedder.as_ref().ok_or_else(|| {
                    Error::Invalid("Load the bundled embedding model in System first".into())
                })?;
                Ok(Embedder::Bundled(model)
                    .embed("probe", false, false, ticket)?
                    .len())
            }
        },
    )?;
    if matches!(selection, AllProviders::Ollama { .. }) {
        live.generator = None;
        live.embedder = None;
        live.reranker = None;
        live.retrieval_sources = Default::default();
    }

    // The selection is durable. Even if indexing fails, publish the committed
    // sources so a retry can't inadvertently switch in the opposite direction.
    let result = runtime.backfill_with_activity(live, job, ticket);
    ticket.check()?;
    let status = runtime.status(live);
    let (rows, message) = match result {
        Ok(rows) => {
            let message = backfill_message(&rows, &status, german);
            (rows, message)
        }
        Err(Error::Revoked) => return Err(Error::Revoked),
        Err(error) => (
            Vec::new(),
            if german {
                format!("Quellen umgestellt. Neuindizierung fehlgeschlagen. {error}")
            } else {
                format!("Providers switched. Re-indexing failed. {error}")
            },
        ),
    };
    let stopped = rows.iter().any(|row| row["state"] == "stopped");
    Ok(json!({"status":status,"message":message,"embedding_backfill":rows,
        "index_stopped":stopped}))
}

fn backfill_message(rows: &[Value], status: &Value, german: bool) -> String {
    let name = |id: &Value| {
        status["workspaces"].as_array().into_iter().flatten()
            .find(|ws| ws["id"] == *id)
            .and_then(|ws| ws["name"].as_str())
            .map_or_else(|| format!("#{id}"), str::to_owned)
    };
    let mut issues = Vec::new();
    for row in rows {
        let workspace = name(&row["workspace"]);
        if row["error"].is_string() {
            issues.push(if german { format!("Indexierung fehlgeschlagen für {workspace}.") }
                else { format!("Indexing failed for {workspace}.") });
        } else if row["state"] == "stopped" {
            issues.push(if german { format!("Indexierung gestoppt für {workspace}.") }
                else { format!("Indexing stopped for {workspace}.") });
        }
        if let Some(skipped) = row["skipped"].as_array().filter(|ids| !ids.is_empty()) {
            let names = skipped.iter().map(&name).collect::<Vec<_>>().join(", ");
            issues.push(if german { format!("Übersprungen wurden {names}.") }
                else { format!("Indexing skipped for {names}.") });
        }
    }
    let count = rows.len();
    let details = issues.join(" ");
    match (german, issues.is_empty()) {
        (true, true) => format!("Alle Quellen umgestellt. {count} Arbeitsbereiche neu indiziert."),
        (false, true) => format!("All providers switched. Re-indexed {count} workspaces."),
        (true, false) => format!("Quellen umgestellt. {details} Fertige Abschnitte bleiben erhalten. Öffne jeden betroffenen Arbeitsbereich und wähle „Arbeitsbereich indexieren“."),
        (false, false) => format!("Providers switched. {details} Completed passages are kept. Open each affected workspace and choose Index workspace."),
    }
}

fn available(settings: &ProviderSettings, model: Option<&str>, enabled: bool) -> bool {
    enabled
        && settings.valid_bearer_token()
        && model.is_some_and(|name| !name.trim().is_empty() && name.len() <= 256)
        && parse(&settings.base_url)
            .is_ok_and(|url| is_local(&url) || settings.allow_remote_ollama)
}

// Keep the saved source intact while resolving the effective source for this install.
pub trait ActiveProviders {
    fn active_llm(&self) -> Result<Option<String>>;
    fn active_reranker(&self) -> Result<Option<String>>;
    fn active_embedder(&self) -> Result<OllamaEmbeddingSelection>;
}

impl ActiveProviders for Vault {
    fn active_llm(&self) -> Result<Option<String>> {
        if !self.ollama_preferences()?.llm {
            return Ok(None);
        }
        let settings = self.provider_settings()?;
        Ok(settings.llm_model.clone().filter(|model| {
            available(&settings, Some(model), connector_enabled())
        }))
    }

    fn active_reranker(&self) -> Result<Option<String>> {
        if !self.ollama_preferences()?.reranker {
            return Ok(None);
        }
        let settings = self.provider_settings()?;
        Ok(settings.reranker_model.clone().filter(|model| {
            available(&settings, Some(model), connector_enabled())
        }))
    }

    fn active_embedder(&self) -> Result<OllamaEmbeddingSelection> {
        let selection = self.ollama_embedding_selection()?;
        if matches!(selection, OllamaEmbeddingSelection::Bundled) {
            return Ok(selection);
        }
        let settings = self.provider_settings()?;
        if available(&settings, settings.embedder_model.as_deref(), connector_enabled()) {
            Ok(selection)
        } else {
            Ok(OllamaEmbeddingSelection::Bundled)
        }
    }
}

pub fn updated_token(
    saved: Option<&str>,
    endpoint_changed: bool,
    replacement: Option<String>,
    clear: bool,
) -> Result<Option<String>> {
    match (replacement, clear) {
        (Some(_), true) => Err(Error::Invalid("Cannot replace and remove a token together".into())),
        (Some(token), false) => Ok(Some(token)),
        (None, false) if !endpoint_changed => Ok(saved.map(str::to_owned)),
        _ => Ok(None),
    }
}

pub fn parse(input: &str) -> Result<Url> {
    let url = Url::parse(input.trim())
        .map_err(|_| Error::Invalid("Enter a valid Ollama endpoint URL".into()))?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(Error::Invalid(
            "Use an HTTP(S) endpoint without credentials, query, or fragment".into(),
        ));
    }
    Ok(url)
}

pub fn is_local(url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    if host == "localhost" {
        return true;
    }
    host.trim_matches(['[', ']'])
        .parse::<std::net::IpAddr>()
        .is_ok_and(|ip| match ip {
            std::net::IpAddr::V4(ip) => ip.is_loopback(),
            std::net::IpAddr::V6(ip) => {
                ip.is_loopback() || ip.to_ipv4_mapped().is_some_and(|ip| ip.is_loopback())
            }
        })
}

pub fn request_url(url: &Url, allowed_remote: bool, action: &str) -> Result<Url> {
    if !is_local(url) && !allowed_remote {
        return Err(Error::Invalid(
            "Confirm this remote Ollama endpoint with your account password first".into(),
        ));
    }
    let mut url = url.clone();
    if url.scheme() == "http" && url.host_str() == Some("localhost") {
        url.set_host(Some("127.0.0.1"))
            .map_err(|_| Error::Authentication)?;
    }
    let path = format!("{}/api/{action}", url.path().trim_end_matches('/'));
    url.set_path(&path);
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backfill_message_names_partial_results_and_retry() {
        use serde_json::json;
        let rows = [
            json!({"workspace":8,"state":"done"}),
            json!({"workspace":9,"state":"stopped"}),
            json!({"workspace":17,"state":"rejected","error":"unavailable","skipped":[4]}),
        ];
        let status = json!({"workspaces":[{"id":17,"name":"Research"},{"id":4,"name":"Notes"}]});
        for german in [false, true] {
            let message = backfill_message(&rows, &status, german);
            assert!(!message.contains("#8"));
            for label in ["#9", "Research", "Notes", if german {"Arbeitsbereich indexieren"} else {"Index workspace"}] {
                assert!(message.contains(label));
            }
        }
    }

    #[test]
    fn switch_all_requires_explicit_target_and_cannot_supply_credentials_or_consent() {
        use crate::Request;
        use serde_json::{Value, json};
        let accepts = |selection: Value| {
            serde_json::from_value::<Request>(json!({
                "action":"switch_all_providers","selection":selection
            }))
            .is_ok()
        };
        let external = json!({
            "source":"ollama","endpoint":"https://example.invalid",
            "llm":"chat","embedder":"vectors","reranker":"rank"
        });
        assert!(accepts(external.clone()));
        assert!(matches!(
            serde_json::from_value::<Request>(json!({
                "action":"switch_all_providers","selection":external,"stream":"__CHANNEL__:7"
            })),
            Ok(Request::SwitchAllProviders { stream: Some(_), .. })
        ));
        assert!(accepts(json!({"source":"bundled"})));
        assert!(!accepts(Value::Null));
        for field in ["source", "endpoint", "llm", "embedder", "reranker"] {
            let mut missing = external.clone();
            missing.as_object_mut().unwrap().remove(field);
            assert!(!accepts(missing));
        }
        for field in [
            "allowRemoteOllama",
            "bearerToken",
            "nativeVerifiedDimensions",
        ] {
            let mut injected = external.clone();
            injected[field] = json!(true);
            assert!(!accepts(injected));
        }
        assert!(request_url(&parse("https://example.invalid").unwrap(), false, "embed").is_err());
    }

    #[test]
    fn valid_tier_override_precedes_installed_retrieval_default() {
        let lite = Some(r#"{"tier":"lite"}"#);
        assert!(effective_lite(None, lite));
        assert!(effective_lite(Some("invalid"), lite));
        assert!(effective_lite(Some("lite"), None));
        assert!(!effective_lite(Some("pro"), lite));
        assert!(!effective_lite(None, None));
    }

    #[test]
    fn wizard_opt_out_requires_valid_tier_and_explicit_false() {
        for tier in ["lite", "standard", "pro"] {
            let marker = serde_json::json!({"tier":tier,"ollamaConnector":false});
            assert!(!marker_enabled(&marker.to_string()));
        }
        for raw in [
            "invalid",
            r#"{"tier":"old","ollamaConnector":false}"#,
            r#"{"tier":"lite"}"#,
            r#"{"tier":"pro","ollamaConnector":true}"#,
        ] {
            assert!(marker_enabled(raw));
        }
    }

    #[test]
    fn availability_is_per_model_and_requires_connection_permission() {
        let mut settings = ProviderSettings::default();
        let model = Some("synthetic");
        assert!(available(&settings, model, true));
        assert!(!available(&settings, model, false));
        assert!(!available(&settings, None, true));
        assert!(!available(&settings, Some("  "), true));
        settings.base_url = "https://example.invalid".into();
        assert!(!available(&settings, model, true));
        settings.allow_remote_ollama = true;
        assert!(available(&settings, model, true));
        settings.bearer_token = Some("invalid\nheader".into());
        assert!(!available(&settings, model, true));
        settings.bearer_token = Some("synthetic".into());
        assert!(available(&settings, model, true));
        settings.base_url = "https://user@example.invalid".into();
        assert!(!available(&settings, model, true));
    }

    #[test]
    fn token_edits_are_bound_to_one_endpoint() {
        let saved = Some("synthetic");
        assert_eq!(updated_token(saved, false, None, false).unwrap().as_deref(), saved);
        assert!(updated_token(saved, true, None, false).unwrap().is_none());
        assert!(updated_token(saved, false, None, true).unwrap().is_none());
        let replacement = Some("replacement".to_owned());
        assert_eq!(updated_token(saved, true, replacement.clone(), false).unwrap(), replacement);
        assert!(updated_token(saved, false, replacement, true).is_err());
    }
}
