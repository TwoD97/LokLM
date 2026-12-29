use std::collections::{HashMap, VecDeque};

type Scope = (Option<u64>, Option<i64>);

/// A global Stop can retire IPC while a quiz is parked behind another tab.
/// A different workspace or vault must never inherit the attempt.
pub fn retain_quiz(previous: Option<(u64, u64)>, next: Option<(u64, u64)>, page: &str) -> bool {
    next.is_some() && previous == next && matches!(page, "run" | "create")
}

/// Lives only for the unlocked session. A transient empty page during Stop
/// does not change scope. Only a response containing a page can do that.
#[derive(Default)]
pub struct ChatDrafts {
    scope: Scope,
    sequence: u64,
    pending: Option<u64>,
    visible_request: Option<u64>,
    pub first_send: bool,
    pub current: Draft,
    parked: HashMap<Scope, Draft>,
}

#[derive(Default)]
pub struct Draft {
    pub text: String,
    pub retry: Option<u64>,
    alternatives: VecDeque<(String, Option<u64>)>,
}

impl ChatDrafts {
    /// ChatInput trims only on submit. A recovered request has already been
    /// submitted and must keep the exact saved text, including imported turns.
    pub fn question(&self) -> &str {
        let text = self.current.text.as_str();
        if self.current.retry.is_some() {
            return text;
        }
        text.trim_matches(|c: char| c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}'))
    }

    pub fn apply_page(&mut self, workspace: Option<u64>, conversation: Option<i64>, saved: &serde_json::Value) {
        self.select(workspace, conversation);
        self.visible_request = saved["id"].as_u64().filter(|_| conversation.is_some());
        if let Some(id) = self.visible_request && saved["completed"] == true {
            // Stop or a lost response may have restored a completed question.
            self.remove_retry(id);
        }
    }

    pub fn show_pending_question(&self) -> bool {
        self.pending.is_some() && self.pending != self.visible_request
    }

    pub fn select(&mut self, workspace: Option<u64>, conversation: Option<i64>) {
        self.visible_request = None;
        let next = (workspace, conversation);
        // A first send may allocate a conversation even when generation fails.
        if std::mem::take(&mut self.first_send)
            && workspace == self.scope.0
            && self.scope.1.is_none()
            && conversation.is_some()
        {
            self.scope = next;
        }
        if next == self.scope {
            return;
        }
        let previous = std::mem::take(&mut self.current);
        if !previous.text.is_empty() || !previous.alternatives.is_empty() {
            self.parked.insert(self.scope, previous);
        }
        self.scope = next;
        self.current = self.parked.remove(&next).unwrap_or_default();
    }

    pub fn forget_workspace(&mut self, workspace: u64) {
        self.parked.retain(|(id, _), _| *id != Some(workspace));
        if self.scope.0 == Some(workspace) {
            self.current = Draft::default();
            self.scope = (None, None);
            self.first_send = false;
        }
    }

    pub fn forget_conversation(&mut self, id: i64) {
        if self.scope.1 == Some(id) {
            self.forget_current();
        } else {
            self.parked.remove(&(self.scope.0, Some(id)));
        }
    }

    pub fn forget_current(&mut self) {
        self.current = Draft::default();
    }

    pub fn edit(&mut self, text: String) {
        self.current.text = text;
        self.current.retry = None;
    }

    /// The composer explicitly passes its retry identity. Regeneration always
    /// starts fresh, even if an unrelated recovered draft is visible.
    pub fn begin_send(&mut self, now_ms: u64, retry: Option<u64>) -> u64 {
        self.sequence = now_ms.max(self.sequence + 1);
        let id = retry.unwrap_or(self.sequence);
        self.pending = Some(id);
        id
    }

    pub fn recover_pending(&mut self, question: String) {
        let request = self.pending.take();
        self.restore(question, request);
    }

    /// Regenerate can complete a pending retry without consuming the composer.
    /// Only remove copies of that retry. Independently typed repeats are drafts.
    pub fn complete_pending(&mut self) {
        let Some(id) = self.pending.take() else { return };
        self.remove_retry(id);
    }

    fn remove_retry(&mut self, id: u64) {
        if self.current.retry == Some(id) {
            self.edit(String::new());
        }
        self.current.alternatives.retain(|(_, retry)| *retry != Some(id));
    }

    pub fn recover(&mut self, question: String) {
        self.restore(question, None);
    }

    fn restore(&mut self, question: String, request: Option<u64>) {
        if question.is_empty() || (question == self.current.text && request == self.current.retry) {
            return;
        }
        let entry = (question, request);
        if self.current.alternatives.contains(&entry) {
            return;
        }
        if self.current.text.is_empty() {
            (self.current.text, self.current.retry) = entry;
        } else {
            self.current.alternatives.push_front(entry);
        }
    }

    pub fn has_alternate(&self) -> bool {
        !self.current.alternatives.is_empty()
    }

    pub fn swap(&mut self) {
        if let Some(next) = self.current.alternatives.pop_front() {
            let previous = std::mem::replace(&mut self.current.text, next.0);
            let retry = std::mem::replace(&mut self.current.retry, next.1);
            if !previous.is_empty() {
                self.current.alternatives.push_back((previous, retry));
            }
        }
    }
}

pub mod translation {
    use serde_json::Value;

    /// A workspace id is local to the picker. Never substitute the active Library
    /// or silently redirect a draft to another workspace after deletion.
    #[derive(Clone, Default)]
    pub struct Picker {
        pub workspace: Option<u64>,
        pub documents: Vec<Value>,
        pub ready: bool,
        initialized: bool,
        revision: u64,
    }

    impl Picker {
        pub fn reconcile(&mut self, workspaces: &[Value]) -> bool {
            if let Some(id) = self.workspace {
                if !workspaces.iter().any(|w| w["id"].as_u64() == Some(id)) {
                    self.select(None);
                    return true;
                }
            } else if !self.initialized {
                self.select(workspaces.first().and_then(|w| w["id"].as_u64()));
            }
            false
        }

        pub fn select(&mut self, workspace: Option<u64>) {
            self.initialized |= workspace.is_some();
            self.workspace = workspace;
            self.revision = self.revision.wrapping_add(1);
            self.documents.clear();
            self.ready = false;
        }

        pub fn begin_list(&mut self) -> Option<(u64, u64)> {
            let workspace = self.workspace?;
            self.select(Some(workspace));
            Some((workspace, self.revision))
        }

        pub fn accepts(&self, request: (u64, u64)) -> bool {
            Some(request.0) == self.workspace && request.1 == self.revision
        }

        pub fn contains(&self, id: i64) -> bool {
            self.documents.iter().any(|d| d["id"].as_i64() == Some(id))
        }
    }

    // The desktop language endpoint returns this same immutable table.
    include!("../../core/src/translation_languages.rs");

    pub fn summary(seconds: f64, sentences: u64, german: bool) -> String {
        let unit = match (german, sentences) {
            (true, 1) => "Satz",
            (true, _) => "Sätze",
            (false, 1) => "sentence",
            (false, _) => "sentences",
        };
        format!("{} · {sentences} {unit}", super::elapsed_label(seconds, german))
    }

    // Keep wire codes and model prompts unchanged when the display locale changes.
    pub fn display_language(code: &str, german: bool) -> &str {
        if !german {
            return language_name(code);
        }
        match code {
            "ar" => "Arabisch",
            "az" => "Aserbaidschanisch",
            "be" => "Belarussisch",
            "bg" => "Bulgarisch",
            "bn" => "Bengalisch",
            "bs" => "Bosnisch",
            "ca" => "Katalanisch",
            "cs" => "Tschechisch",
            "cy" => "Walisisch",
            "da" => "Dänisch",
            "de" => "Deutsch",
            "el" => "Griechisch",
            "en" => "Englisch",
            "es" => "Spanisch",
            "et" => "Estnisch",
            "eu" => "Baskisch",
            "fa" => "Persisch",
            "fi" => "Finnisch",
            "fr" => "Französisch",
            "ga" => "Irisch",
            "gl" => "Galicisch",
            "hr" => "Kroatisch",
            "hu" => "Ungarisch",
            "hy" => "Armenisch",
            "id" => "Indonesisch",
            "is" => "Isländisch",
            "it" => "Italienisch",
            "he" => "Hebräisch",
            "ja" => "Japanisch",
            "ka" => "Georgisch",
            "kk" => "Kasachisch",
            "ko" => "Koreanisch",
            "lt" => "Litauisch",
            "lv" => "Lettisch",
            "mk" => "Mazedonisch",
            "ms" => "Malaiisch",
            "mt" => "Maltesisch",
            "nl" => "Niederländisch",
            "no" => "Norwegisch",
            "pl" => "Polnisch",
            "pt" => "Portugiesisch",
            "ro" => "Rumänisch",
            "ru" => "Russisch",
            "sk" => "Slowakisch",
            "sl" => "Slowenisch",
            "sq" => "Albanisch",
            "sr" => "Serbisch",
            "sv" => "Schwedisch",
            "sw" => "Suaheli",
            "th" => "Thailändisch",
            "tr" => "Türkisch",
            "uk" => "Ukrainisch",
            "uz" => "Usbekisch",
            "vi" => "Vietnamesisch",
            "zh" => "Chinesisch",
            _ => language_name(code),
        }
    }

    pub fn language_name(code: &str) -> &str {
        LANGUAGES
            .iter()
            .find(|row| row.0 == code)
            .map_or(code, |row| row.1)
    }

    // The save handler reports validation and insert failures before committing.
    // Lost replies and cancellation can happen after commit.
    pub fn save_rejected(error: &str) -> bool {
        error.starts_with("Invalid input: ")
            || matches!(error, "Database operation failed" | "Storage operation failed")
    }

    pub fn initial_target<'a>(active: bool, current: &str, locale: &'a str) -> Option<&'a str> {
        (active && current.is_empty()).then_some(locale)
    }
}

/// The panel may have been closed while its request was pending. The global
/// busy flag still belongs to that request until its generation is retired.
#[derive(Debug, PartialEq, Eq)]
pub enum Completion {
    Retired,
    ReleaseOnly,
    Publish,
}

pub fn completion(started: u64, current: u64, mounted: bool) -> Completion {
    if started != current {
        Completion::Retired
    } else if mounted {
        Completion::Publish
    } else {
        Completion::ReleaseOnly
    }
}

/// Keep row-local translation and disclosure state when only a title changes.
/// Workspace and conversation IDs scope even byte-identical imported pages.
#[derive(Debug, PartialEq)]
pub struct ChatRows {
    workspace: Option<u64>,
    conversation: Option<i64>,
    pub latest: bool,
    pub messages: Vec<serde_json::Value>,
}

impl ChatRows {
    pub fn from_page(workspace: Option<u64>, page: &serde_json::Value) -> Self {
        Self {
            workspace,
            conversation: page["conversation"]["id"].as_i64(),
            latest: page["is_latest"] == true,
            messages: page["messages"].as_array().cloned().unwrap_or_default(),
        }
    }
}

/// A detached title can arrive after selection or rename. Update only the
/// matching untitled row, without replacing history, drafts or pagination.
pub fn apply_generated_title(chat: &mut serde_json::Value, id: i64, title: &str) {
    if chat["id"].as_i64() == Some(id)
        && chat["title"].as_str().is_none_or(|s| s.trim().is_empty())
        && !title.is_empty()
    {
        chat["title"] = title.into();
    }
}

pub fn conversation_title(chat: &serde_json::Value, german: bool) -> String {
    if let Some(title) = chat["title"].as_str() {
        return title.to_owned();
    }
    if let Some(id) = chat["id"].as_i64() {
        let label = if german { "Unterhaltung" } else { "Conversation" };
        return format!("{label} #{id}");
    }
    if german { "Neuer Chat" } else { "New chat" }.into()
}

// JS toFixed rounds exact halfway cases up. Rust uses ties-to-even.
// Binary floats can only hit a decimal midpoint at odd multiples of
// 1/8 (two decimals) or 1/4 (one decimal). Leave nearby values alone.
fn fixed(value: f64, places: usize) -> String {
    let scale = (1 << places) as f64;
    let rounded = if (value * scale).fract() == 0.5 {
        value.next_up()
    } else {
        value
    };
    format!("{rounded:.places$}")
}

pub fn elapsed_label(seconds: f64, german: bool) -> String {
    let time = format!("{seconds:.1} s");
    if german { time.replace('.', ",") } else { time }
}

/// Retain the Electron timings and token counts with a readable first-response label.
pub fn metrics_label(data: &serde_json::Value, german: bool) -> Option<String> {
    let ms = data["ttft_ms"].as_u64()?;
    let number = |value, places| {
        let n = fixed(value, places);
        if german { n.replace('.', ",") } else { n }
    };
    let start = if german { "Antwortbeginn nach" } else { "Response started after" };
    let mut label = format!("{start} {} s", number(ms as f64 / 1000.0, 2));
    if let Some(rate) = data["tokens_per_sec"].as_f64().filter(|n| n.is_finite() && *n > 0.0) {
        label.push_str(&format!(" \u{b7} {} {}/s", number(rate, 1), if german { "Token" } else { "tokens" }));
    }
    if let Some(count) = data["token_count"].as_u64().filter(|n| *n > 0) {
        let unit = if german { "Token" } else if count == 1 { "token" } else { "tokens" };
        label.push_str(&format!(" \u{b7} {count} {unit}"));
    }
    Some(label)
}
