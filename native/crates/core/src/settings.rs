//! Supported settings share Electron's encrypted `user.settings` JSON string.
//! Unknown sections are preserved and never returned to the renderer.
use crate::{Error, Result, qa::Language, session::Ticket, vault::Vault};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

const OPTIONAL_MODULES: [&str; 7] = [
    "notes",
    "calendar",
    "todos",
    "writing",
    "translation",
    "quiz",
    "transcription",
];
fn can_start(view: &str) -> bool {
    matches!(view, "library" | "chat") || OPTIONAL_MODULES.contains(&view)
}

fn reconcile_start_view(basic: &mut Value) {
    if let Some(view) = basic["startView"].as_str()
        && OPTIONAL_MODULES.contains(&view)
        && basic["modules"][view] == false
    {
        basic["startView"] = json!("library");
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DesktopSettings {
    pub theme: String,
    pub auto_lock_minutes: u64,
    /// Original `basic.language` (de|en, original default de). It drives the
    /// translation surfaces and the default target language; the rest of the
    /// native UI is not localized yet.
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default)]
    pub answer_language: Option<String>,
    #[serde(default)]
    pub week_starts_on: Option<u8>,
    #[serde(default)]
    pub start_view: Option<String>,
    #[serde(default)]
    pub modules: Option<BTreeMap<String, bool>>,
    #[serde(default)]
    pub reranker_enabled: Option<bool>,
    #[serde(default)]
    pub reranker_policy: Option<RerankerPolicy>,
    #[serde(default)]
    pub retrieval: Option<RetrievalSettings>,
    #[serde(default)]
    pub context_choice: Option<ContextChoice>,
    #[serde(default)]
    pub llm_placement: Option<LlmPlacement>,
    #[serde(default)]
    pub show_pipeline_steps: Option<bool>,
    #[serde(default)]
    pub conversation_switch: Option<ConversationSwitch>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LlmPlacement {
    #[default]
    Auto,
    Dedicated,
    Integrated,
}

impl LlmPlacement {
    /// Return an index into this discovery only. Never persist registry ordinals.
    pub fn preferred_index(self, inventory: impl Iterator<Item = (bool, u64)>) -> Option<usize> {
        // Electron ResourcePlanner.resolveLlmDevicePlan sorts by total VRAM
        // within the preferred class, then falls back to the available class.
        let prefer_integrated = self == Self::Integrated;
        inventory.enumerate()
            .max_by_key(|(index, (integrated, total))| {
                (*integrated == prefer_integrated, *total, std::cmp::Reverse(*index))
            })
            .map(|(index, _)| index)
    }
}

/// Electron encodes automatic as a string and explicit context sizes as numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Value", into = "Value")]
pub struct ContextChoice(Option<usize>);

impl TryFrom<Value> for ContextChoice {
    type Error = &'static str;

    fn try_from(value: Value) -> std::result::Result<Self, Self::Error> {
        if value == "auto" {
            return Ok(Self(None));
        }
        match value.as_u64() {
            Some(n @ (4096 | 8192 | 16384 | 32768 | 65536 | 131072)) => Ok(Self(Some(n as usize))),
            _ => Err("Unsupported answer context size"),
        }
    }
}

impl From<ContextChoice> for Value {
    fn from(choice: ContextChoice) -> Self {
        choice.0.map_or_else(|| json!("auto"), |n| json!(n))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RerankerPolicy {
    #[default]
    Auto,
    Always,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RerankerDecision {
    Disabled,
    External,
    GpuUnavailable,
    UnknownVram,
    LowVram,
    Auto,
    Manual,
}

impl RerankerDecision {
    pub fn allows_bundled(self) -> bool {
        matches!(self, Self::Auto | Self::Manual)
    }
}

impl DesktopSettings {
    pub fn answer_context(&self, external: bool) -> usize {
        let tokens = self.context_choice.and_then(|choice| choice.0).unwrap_or(8192);
        if external { tokens } else { tokens.min(8192) }
    }

    pub fn answer_depth(&self, summary: bool, query: &str, codebase: bool) -> usize {
        if summary { return 4; }
        self.retrieval.unwrap_or_default().top_k
            .unwrap_or_else(|| crate::query_router::top_k(query, codebase))
    }

    pub fn reranker_decision(&self, external: bool, gpu_bytes: Option<u64>) -> RerankerDecision {
        use RerankerDecision::*;
        // Electron modelCapabilities.ts uses total memory, not fluctuating free memory.
        match (self.reranker_enabled, external, gpu_bytes) {
            (Some(false), _, _) => Disabled,
            (_, true, _) => External,
            (_, _, None) => GpuUnavailable,
            (_, _, Some(0)) => UnknownVram,
            _ if self.reranker_policy == Some(RerankerPolicy::Always) => Manual,
            (_, _, Some(bytes)) if bytes <= 4608 * 1024 * 1024 => LowVram,
            _ => Auto,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RetrievalSettings {
    pub chunk_size: usize,
    pub chunk_overlap: usize,
    pub top_k: Option<usize>,
}

impl Default for RetrievalSettings {
    fn default() -> Self {
        Self { chunk_size: 2000, chunk_overlap: 200, top_k: Some(10) }
    }
}

impl RetrievalSettings {
    fn read(value: &Value) -> Self {
        let mut settings = Self::default();
        if let Some(size) = value["chunkSize"].as_u64().filter(|n| (500..=8000).contains(n)) {
            settings.chunk_size = size as usize;
        }
        if let Some(overlap) = value["chunkOverlap"].as_u64()
            .filter(|&n| n <= 500 && n < settings.chunk_size as u64)
        {
            settings.chunk_overlap = overlap as usize;
        }
        if let Some(depth) = value["topK"].as_u64().filter(|n| (3..=30).contains(n)) {
            settings.top_k = Some(depth as usize);
        } else if value["nativeAdaptiveTopK"] == true {
            settings.top_k = None;
        }
        settings
    }

    pub fn chunks(self) -> Result<crate::chunking::ChunkOptions> {
        crate::chunking::ChunkOptions::new(self.chunk_size, self.chunk_overlap)
    }

    fn merge(self, value: &mut Value) -> Result<()> {
        self.chunks()?;
        if self.top_k.is_some_and(|k| !(3..=30).contains(&k)) {
            return Err(Error::Invalid("Retrieval depth must be between 3 and 30".into()));
        }
        let stored = value.as_object_mut().ok_or(Error::Authentication)?
            .entry("retrieval").or_insert_with(|| json!({})).as_object_mut()
            .ok_or_else(|| Error::Invalid("Unsupported retrieval settings".into()))?;
        stored.insert("chunkSize".into(), json!(self.chunk_size));
        stored.insert("chunkOverlap".into(), json!(self.chunk_overlap));
        if let Some(k) = self.top_k {
            stored.insert("topK".into(), json!(k));
            stored.remove("nativeAdaptiveTopK");
        } else {
            stored.remove("topK");
            stored.insert("nativeAdaptiveTopK".into(), json!(true));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ConversationSwitch {
    Keep,
    Unload,
}

impl ConversationSwitch {
    pub fn release_generator(self, previous: Option<i64>, next: Option<i64>, in_use: bool) -> bool {
        self == Self::Unload && previous != next && !in_use
    }
}
fn default_language() -> String {
    "de".into()
}
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OrganizerPreferences {
    pub language: String,
    pub week_starts_on: u8,
}
impl Default for DesktopSettings {
    fn default() -> Self {
        Self {
            theme: "system".into(),
            auto_lock_minutes: 15,
            language: default_language(),
            answer_language: None,
            week_starts_on: None,
            start_view: None,
            modules: None,
            reranker_enabled: None,
            reranker_policy: None,
            retrieval: None,
            context_choice: None,
            llm_placement: None,
            show_pipeline_steps: None,
            conversation_switch: None,
        }
    }
}
impl Vault {
    pub fn chunk_options(&self) -> Result<crate::chunking::ChunkOptions> {
        self.desktop_settings()?.retrieval.unwrap_or_default().chunks()
    }

    /// Only the two original display preferences; never expose other account settings.
    /// Unreadable preferences do not make an otherwise valid organizer write fail.
    pub fn organizer_preferences(&self) -> OrganizerPreferences {
        let value = self.settings_object().unwrap_or(Value::Null);
        OrganizerPreferences {
            language: if value["basic"]["language"] == "en" {
                "en"
            } else {
                "de"
            }
            .into(),
            week_starts_on: if value["basic"]["weekStartsOn"] == 0 {
                0
            } else {
                1
            },
        }
    }
    /// Original session answer-language baseline (`src/main/index.ts`): a forced
    /// `basic.answerLanguage` of `de`/`en`, otherwise the `basic.language` UI
    /// locale, whose original default is German. The original then let each
    /// chat turn move the loaded session's language; this accessor returns only
    /// the persisted baseline and never a detected text language.
    pub fn response_language(&self) -> Language {
        let value = self.settings_object().unwrap_or(Value::Null);
        let basic = &value["basic"];
        let forced = match basic["answerLanguage"].as_str() {
            Some("en") => Some(Language::En),
            Some("de") => Some(Language::De),
            _ => None,
        };
        forced.unwrap_or_else(|| Self::ui_language(&value))
    }
    pub fn response_language_for_query(&self, query: &str) -> Language {
        let value = self.settings_object().unwrap_or(Value::Null);
        match value["basic"]["answerLanguage"].as_str() {
            Some("en") => Language::En,
            Some("de") => Language::De,
            _ => crate::language::response_language(query, Self::ui_language(&value)),
        }
    }

    fn ui_language(settings: &Value) -> Language {
        if settings["basic"]["language"] == "en" {
            Language::En
        } else {
            Language::De
        }
    }
    pub(crate) fn settings_object(&self) -> Result<Value> {
        match self.body["kv"].get("user.settings") {
            None => Ok(json!({})),
            Some(Value::String(raw)) if raw.len() <= 1024 * 1024 => {
                let value: Value = serde_json::from_str(raw)?;
                if !value.is_object() {
                    return Err(Error::Invalid("Stored settings must be an object".into()));
                }
                Ok(value)
            }
            _ => Err(Error::Invalid("Unsupported stored settings".into())),
        }
    }
    pub fn desktop_settings(&self) -> Result<DesktopSettings> {
        let value = self.settings_object()?;
        let mut settings = DesktopSettings {
            show_pipeline_steps: value["basic"]["showPipelineSteps"].as_bool(),
            ..Default::default()
        };
        if let Some(theme) = value["basic"]["theme"]
            .as_str()
            .filter(|s| matches!(*s, "system" | "light" | "dark"))
        {
            settings.theme = theme.into();
        }
        if let Some(minutes) = value["security"]["autoLockMinutes"]
            .as_u64()
            .filter(|n| matches!(n, 0 | 5 | 15 | 60))
        {
            settings.auto_lock_minutes = minutes;
        }
        if value["basic"]["language"] == "en" {
            settings.language = "en".into();
        }
        settings.answer_language = value["basic"]["answerLanguage"]
            .as_str()
            .filter(|value| matches!(*value, "auto" | "en" | "de"))
            .map(str::to_owned);
        settings.week_starts_on = value["basic"]["weekStartsOn"]
            .as_u64()
            .filter(|day| *day <= 1)
            .map(|day| day as u8);
        settings.start_view = value["basic"]["startView"]
            .as_str()
            .filter(|view| can_start(view))
            .map(str::to_owned);
        if let Some(modules) = value["basic"]["modules"].as_object() {
            settings.modules = Some(
                OPTIONAL_MODULES
                    .into_iter()
                    .filter_map(|module| {
                        modules
                            .get(module)?
                            .as_bool()
                            .map(|visible| (module.to_owned(), visible))
                    })
                    .collect(),
            );
        }
        settings.reranker_enabled = value["advanced"]["reranker"]["enabled"].as_bool();
        settings.reranker_policy = serde_json::from_value(value["advanced"]["reranker"]["policy"].clone()).ok();
        settings.context_choice = serde_json::from_value(value["advanced"]["llm"]["contextChoice"].clone()).ok();
        settings.llm_placement = serde_json::from_value(value["advanced"]["llm"]["placement"].clone()).ok();
        settings.retrieval = value.get("retrieval").filter(|v| v.is_object()).map(RetrievalSettings::read);
        settings.conversation_switch =
            serde_json::from_value(value["runtime"]["conversationSwitch"].clone()).ok();
        Ok(settings)
    }
    pub fn save_desktop_settings(
        &mut self,
        settings: &DesktopSettings,
        path: &Path,
        ticket: &Ticket,
    ) -> Result<()> {
        ticket.check()?;
        if !matches!(settings.theme.as_str(), "system" | "light" | "dark")
            || !matches!(settings.auto_lock_minutes, 0 | 5 | 15 | 60)
            || !matches!(settings.language.as_str(), "de" | "en")
            || settings
                .answer_language
                .as_deref()
                .is_some_and(|value| !matches!(value, "auto" | "de" | "en"))
            || settings.week_starts_on.is_some_and(|day| day > 1)
            || settings
                .start_view
                .as_deref()
                .is_some_and(|view| !can_start(view))
            || settings.modules.as_ref().is_some_and(|modules| {
                modules
                    .keys()
                    .any(|key| !OPTIONAL_MODULES.contains(&key.as_str()))
            })
        {
            return Err(Error::Invalid("Unsupported desktop setting".into()));
        }
        let mut value = self.settings_object()?;
        for section in ["basic", "security"] {
            if value.get(section).is_none() {
                value[section] = json!({});
            }
            if !value[section].is_object() {
                return Err(Error::Invalid("Unsupported settings section".into()));
            }
        }
        value["basic"]["theme"] = json!(settings.theme);
        if let Some(show) = settings.show_pipeline_steps {
            value["basic"]["showPipelineSteps"] = json!(show);
        }
        value["basic"]["language"] = json!(settings.language);
        if let Some(language) = &settings.answer_language {
            value["basic"]["answerLanguage"] = json!(language);
        }
        if let Some(day) = settings.week_starts_on {
            value["basic"]["weekStartsOn"] = json!(day);
        }
        if let Some(view) = &settings.start_view {
            value["basic"]["startView"] = json!(view);
        }
        if let Some(modules) = settings.modules.as_ref().filter(|modules| !modules.is_empty()) {
            if value["basic"].get("modules").is_none() {
                value["basic"]["modules"] = json!({});
            }
            let stored = value["basic"]["modules"]
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("Unsupported modules setting".into()))?;
            for (module, visible) in modules {
                stored.insert(module.clone(), json!(visible));
            }
        }
        if settings.modules.is_some() || settings.start_view.is_some() {
            reconcile_start_view(&mut value["basic"]);
        }
        if let Some(options) = settings.retrieval {
            options.merge(&mut value)?;
        }
        if settings.context_choice.is_some() || settings.llm_placement.is_some() {
            let advanced = value.as_object_mut().ok_or(Error::Authentication)?
                .entry("advanced").or_insert_with(|| json!({})).as_object_mut()
                .ok_or_else(|| Error::Invalid("Unsupported advanced settings".into()))?;
            let llm = advanced.entry("llm").or_insert_with(|| json!({})).as_object_mut()
                .ok_or_else(|| Error::Invalid("Unsupported generation settings".into()))?;
            if let Some(choice) = settings.context_choice {
                llm.insert("contextChoice".into(), choice.into());
            }
            if let Some(placement) = settings.llm_placement {
                llm.insert("placement".into(), json!(placement));
            }
        }
        if settings.reranker_enabled.is_some() || settings.reranker_policy.is_some() {
            if value.get("advanced").is_none() {
                value["advanced"] = json!({});
            }
            let advanced = value["advanced"]
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("Unsupported advanced settings".into()))?;
            let provider = advanced
                .entry("reranker")
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("Unsupported reranker settings".into()))?;
            if let Some(enabled) = settings.reranker_enabled {
                provider.insert("enabled".into(), json!(enabled));
            }
            if let Some(policy) = settings.reranker_policy {
                provider.insert("policy".into(), json!(policy));
            }
        }
        if let Some(mode) = settings.conversation_switch {
            if value.get("runtime").is_none() {
                value["runtime"] = json!({});
            }
            value["runtime"].as_object_mut()
                .ok_or_else(|| Error::Invalid("Unsupported runtime settings".into()))?
                .insert("conversationSwitch".into(), json!(mode));
        }
        value["security"]["autoLockMinutes"] = json!(settings.auto_lock_minutes);
        self.persist_settings_object(value, path, ticket)
    }

    pub(crate) fn persist_settings_object(
        &mut self,
        value: Value,
        path: &Path,
        ticket: &Ticket,
    ) -> Result<()> {
        let raw = encode_settings(&value)?;
        self.persist_preference("user.settings", Some(raw), path, ticket)
    }

    pub(crate) fn persist_preference(
        &mut self,
        key: &str,
        value: Option<String>,
        path: &Path,
        ticket: &Ticket,
    ) -> Result<()> {
        ticket.check()?;
        let kv = self.body["kv"].as_object_mut().ok_or(Error::Authentication)?;
        let old = match value {
            Some(raw) => kv.insert(key.into(), Value::String(raw)),
            None => kv.remove(key),
        };
        let result = ticket.check().and_then(|_| self.persist(path));
        if result.is_err() {
            let kv = self.body["kv"].as_object_mut().unwrap();
            match old {
                Some(value) => {
                    kv.insert(key.into(), value);
                }
                None => {
                    kv.remove(key);
                }
            }
        }
        result
    }
}

fn encode_settings(value: &Value) -> Result<String> {
    let raw = serde_json::to_string(value)?;
    if raw.len() > 1024 * 1024 {
        return Err(Error::Invalid("Settings exceed the storage limit".into()));
    }
    Ok(raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferred_device_uses_class_then_total_vram_with_stable_fallback() {
        use LlmPlacement::*;
        let inventory = [(true, 8), (false, 2), (false, 4), (false, 4)];
        assert_eq!(Auto.preferred_index(inventory.into_iter()), Some(2));
        assert_eq!(Dedicated.preferred_index(inventory.into_iter()), Some(2));
        assert_eq!(Integrated.preferred_index(inventory.into_iter()), Some(0));
        assert_eq!(Dedicated.preferred_index([(true, 8)].into_iter()), Some(0));
        assert_eq!(Integrated.preferred_index([(false, 8)].into_iter()), Some(0));
        assert_eq!(Auto.preferred_index(std::iter::empty()), None);
    }

    #[test]
    fn reranker_policy_matches_electron_capacity_and_external_exceptions() {
        use RerankerDecision::*;
        let boundary = 4608_u64 * 1024 * 1024;
        let mut settings = DesktopSettings::default();
        assert_eq!(settings.reranker_decision(false, Some(boundary)), LowVram);
        assert_eq!(settings.reranker_decision(false, Some(boundary + 1)), Auto);
        assert_eq!(settings.reranker_decision(true, None), External);
        settings.reranker_policy = Some(RerankerPolicy::Always);
        assert_eq!(settings.reranker_decision(false, None), GpuUnavailable);
        assert_eq!(settings.reranker_decision(false, Some(0)), UnknownVram);
        assert_eq!(settings.reranker_decision(false, Some(boundary)), Manual);
        settings.reranker_enabled = Some(false);
        assert_eq!(settings.reranker_decision(true, None), Disabled);
        assert_eq!(settings.reranker_decision(false, Some(boundary + 1)), Disabled);
        for reason in [Disabled, External, LowVram, GpuUnavailable, UnknownVram] {
            assert!(!reason.allows_bundled());
        }
        assert!(Auto.allows_bundled() && Manual.allows_bundled());
        assert_eq!(json!(LowVram), "low-vram");
        assert!(serde_json::from_value::<RerankerPolicy>(json!("sometimes")).is_err());
    }

    #[test]
    fn retrieval_patch_preserves_unknowns_and_rejects_invalid_values_before_writes() {
        let mut stored = json!({"retrieval":{"future":true,"topK":9},"advanced":{"secret":"synthetic"}});
        let original = stored.clone();
        for (size, overlap, depth) in [(499, 0, 3), (500, 500, 7), (8001, 0, 30),
            (1000, 501, 10), (2000, 0, 2), (2000, 0, 31)] {
            let settings = RetrievalSettings { chunk_size:size, chunk_overlap:overlap, top_k:Some(depth) };
            assert!(settings.merge(&mut stored).is_err());
            assert_eq!(stored, original);
        }
        let custom = RetrievalSettings { chunk_size:8000, chunk_overlap:500, top_k:Some(30) };
        custom.merge(&mut stored).unwrap();
        assert_eq!(RetrievalSettings::read(&stored["retrieval"]), custom);
        assert_eq!(stored["retrieval"]["future"], true);
        assert_eq!(stored["advanced"], original["advanced"]);
        let adaptive = RetrievalSettings { top_k: None, ..Default::default() };
        adaptive.merge(&mut stored).unwrap();
        assert!(stored["retrieval"].get("topK").is_none());
        assert_eq!(RetrievalSettings::read(&stored["retrieval"]), adaptive);
        RetrievalSettings::default().merge(&mut stored).unwrap();
        assert_eq!(stored["retrieval"]["topK"], 10);
        assert!(stored["retrieval"].get("nativeAdaptiveTopK").is_none());
        assert_eq!(RetrievalSettings::read(&json!({"chunkSize":0,"chunkOverlap":999,"topK":99})), RetrievalSettings::default());
        assert!(custom.merge(&mut json!({"retrieval":"unknown"})).is_err());
    }

    #[test]
    fn configured_depth_drives_candidate_limit_without_overriding_summaries() {
        let mut settings = DesktopSettings::default();
        let query = "Compare both documents";
        assert_eq!(settings.answer_depth(false, query, false), 10);
        settings.retrieval = Some(RetrievalSettings { top_k: None, ..Default::default() });
        assert_eq!(settings.answer_depth(false, query, false), crate::query_router::top_k(query, false));
        settings.retrieval = Some(RetrievalSettings { top_k:Some(30), ..Default::default() });
        assert_eq!(settings.answer_depth(true, query, false), 4);
        let depth = settings.answer_depth(false, query, true);
        assert_eq!(depth, 30);
        assert_eq!(crate::retrieval::candidate_limit(depth), 50);
    }

    #[test]
    fn context_choice_preserves_electron_numbers_and_caps_local_answers() {
        let mut settings = DesktopSettings::default();
        for value in [json!("auto"), json!(4096), json!(8192), json!(16384),
            json!(32768), json!(65536), json!(131072)] {
            settings.context_choice = Some(serde_json::from_value(value.clone()).unwrap());
            assert_eq!(json!(settings.context_choice), value);
            let expected = value.as_u64().unwrap_or(8192) as usize;
            assert_eq!(settings.answer_context(true), expected);
            assert_eq!(settings.answer_context(false), expected.min(8192));
        }
        for invalid in [json!("4096"), json!(0), json!(-1), json!(8193), json!({"tokens":4096})] {
            assert!(serde_json::from_value::<ContextChoice>(invalid).is_err());
        }
    }

    #[test]
    fn conversation_switch_releases_only_idle_generation_on_change() {
        use ConversationSwitch::*;
        assert_eq!(json!(Unload), "unload");
        assert!(serde_json::from_str::<ConversationSwitch>(r#""unknown""#).is_err());
        assert!(!Keep.release_generator(Some(1), Some(2), false));
        assert!(!Unload.release_generator(Some(1), Some(1), false));
        assert!(!Unload.release_generator(Some(1), Some(2), true));
        assert!(Unload.release_generator(Some(1), Some(2), false));
    }

    #[test]
    fn hidden_start_view_falls_back_without_replacing_unknown_preferences() {
        let mut basic = json!({"startView":"notes","modules":{"notes":false,"future":false}});
        reconcile_start_view(&mut basic);
        assert_eq!(basic["startView"], "library");
        assert_eq!(basic["modules"]["future"], false);
        for view in ["calendar", "future", "chat"] {
            basic["startView"] = json!(view);
            reconcile_start_view(&mut basic);
            assert_eq!(basic["startView"], view);
        }
    }

    #[test]
    fn settings_write_respects_read_limit_after_json_escaping() {
        assert!(encode_settings(&json!({"future":"\n".repeat(524288)})).is_err());
    }
}
