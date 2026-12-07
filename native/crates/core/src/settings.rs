//! Supported settings share Electron's encrypted `user.settings` JSON string.
//! Unknown sections are preserved and never returned to the renderer.
use crate::{Error, Result, qa::Language, session::Ticket, vault::Vault};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;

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
        }
    }
}
impl Vault {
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
        if settings["basic"]["language"] == "en" { Language::En } else { Language::De }
    }
    fn settings_object(&self) -> Result<Value> {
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
        let mut settings = DesktopSettings::default();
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
        settings.answer_language = value["basic"]["answerLanguage"].as_str()
            .filter(|value| matches!(*value, "auto" | "en" | "de")).map(str::to_owned);
        settings.week_starts_on = value["basic"]["weekStartsOn"].as_u64()
            .filter(|day| *day <= 1).map(|day| day as u8);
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
            || settings.answer_language.as_deref().is_some_and(|value| !matches!(value, "auto" | "de" | "en"))
            || settings.week_starts_on.is_some_and(|day| day > 1)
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
        value["basic"]["language"] = json!(settings.language);
        if let Some(language) = &settings.answer_language {
            value["basic"]["answerLanguage"] = json!(language);
        }
        if let Some(day) = settings.week_starts_on {
            value["basic"]["weekStartsOn"] = json!(day);
        }
        value["security"]["autoLockMinutes"] = json!(settings.auto_lock_minutes);
        let old = self.body["kv"]
            .as_object_mut()
            .ok_or(Error::Authentication)?
            .insert(
                "user.settings".into(),
                Value::String(serde_json::to_string(&value)?),
            );
        let result = ticket.check().and_then(|_| self.persist(path));
        if result.is_err() {
            let kv = self.body["kv"].as_object_mut().unwrap();
            match old {
                Some(value) => {
                    kv.insert("user.settings".into(), value);
                }
                None => {
                    kv.remove("user.settings");
                }
            }
        }
        result
    }
}
