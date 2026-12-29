//! Derive user-facing state only from active provider selections and real work.
use serde_json::Value;

pub fn llm_fallback(status: &Value, event: &Value) -> bool {
    status["unlocked"] == true
        && event["kind"] == "llm"
        && event["epoch"].is_u64()
        && status["epoch"] == event["epoch"]
        && status["workspace"] == event["workspace"]
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Availability {
    Ready,
    External,
    Standby,
    Unloaded,
    Working,
    Waiting,
    Off,
    Skipped,
    Unknown,
    Missing,
    Failed,
}
use Availability::*;

impl Availability {
    pub fn label(self, de: bool) -> &'static str {
        let (en, german) = match self {
            Ready => ("Ready", "Bereit"),
            External => ("External provider", "Externer Anbieter"),
            Standby => ("On demand", "Bei Bedarf"),
            Unloaded => ("Not loaded", "Nicht geladen"),
            Working => ("Working", "In Arbeit"),
            Waiting => ("Waiting", "Wartet"),
            Off => ("Off", "Aus"),
            Skipped => ("Skipped", "Übersprungen"),
            Unknown => ("Status unavailable", "Status unbekannt"),
            Missing => ("Model missing", "Modell fehlt"),
            Failed => ("Needs attention", "Aktion nötig"),
        };
        if de { german } else { en }
    }
}

pub fn chat(s: &Value, indexing: bool) -> Availability {
    if s["ollamaLlm"]["source"] == "ollama"
        && s["ollamaLlm"]["ready"] == true
        && s["ollamaLlm"]["fallback"] != true
    {
        External
    } else if indexing && (s["models"]["generator"] == true || s["generation"]["ready"] == true) {
        Waiting
    } else if s["models"]["generator"] == true {
        Ready
    } else if s["generation"]["ready"] == true {
        Standby
    } else if s["models"]["generator"] == false {
        Unloaded
    } else {
        Unknown
    }
}

/// A generator can answer independently while saved retrieval roles are starting.
pub fn preparation_label(s: &Value) -> Option<(&'static str, &'static str)> {
    let pending = |role: &str| {
        s["models"][role] == false && s["gpu"]["preparation"][role]["saved"].is_string()
    };
    let search = pending("embedding") && s["ollamaEmbedder"]["source"] != "ollama";
    let refine = pending("reranker") && s["ollamaReranker"]["allowBundled"] == true;
    if s["gpu"]["warming"] == true {
        Some(if search {
            (
                "Preparing document search",
                "Dokumentensuche wird vorbereitet",
            )
        } else if refine {
            (
                "Preparing search refinement",
                "Suchverfeinerung wird vorbereitet",
            )
        } else {
            ("Preparing models", "Modelle werden vorbereitet")
        })
    } else if s["models"]["generator"] == true && search {
        Some((
            "Document search not loaded",
            "Dokumentensuche nicht geladen",
        ))
    } else if s["models"]["generator"] == true && refine {
        Some((
            "Search refinement not loaded",
            "Suchverfeinerung nicht geladen",
        ))
    } else {
        None
    }
}

pub fn capabilities(
    s: &Value,
    indexing: bool,
    failed: bool,
    speaking: bool,
    installed: Option<bool>,
) -> Vec<(&'static str, &'static str, Availability)> {
    let chat = chat(s, indexing);
    let search = if indexing {
        Working
    } else if failed {
        Failed
    } else if s["ollamaEmbedder"]["source"] == "ollama" {
        if s["ollamaEmbedder"]["ready"] == true {
            External
        } else {
            Failed
        }
    } else if s["models"]["embedding"] == true {
        Ready
    } else if s["models"]["embedding"] == false {
        Unloaded
    } else {
        Unknown
    };
    let refine = match s["ollamaReranker"]["decision"].as_str() {
        Some("disabled") => Off,
        Some("external") => External,
        Some("low-vram") => Skipped,
        Some("unknown-vram") | None => Unknown,
        _ if s["models"]["reranker"] == true => Ready,
        _ => Unloaded,
    };
    let mut rows = vec![
        ("Chat", "Chat", chat),
        ("Document search", "Dokumentensuche", search),
        ("Search refinement", "Suchverfeinerung", refine),
    ];
    if s["settings"]["modules"]["translation"] != false {
        rows.push(("Translation", "Übersetzung", chat));
    }
    if s["settings"]["modules"]["transcription"] != false {
        rows.push((
            "Audio transcription",
            "Audiotranskription",
            if speaking {
                Working
            } else {
                match installed {
                    Some(true) => Standby,
                    Some(false) => Missing,
                    None => Unknown,
                }
            },
        ));
    }
    rows
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub operation: u64,
    pub workspace: u64,
    pub done: u64,
    pub total: Option<u64>,
    pub stopping: bool,
    pub stop_failed: bool,
    pub workspace_only: bool,
}

impl Progress {
    pub fn update(previous: Option<Self>, frame: &Value) -> Option<Self> {
        let (Some(operation), Some(workspace), Some(done)) = (
            frame["operation"].as_u64(),
            frame["workspace"].as_u64(),
            frame["done"].as_u64(),
        ) else {
            return previous;
        };
        let mut next = previous.unwrap_or_default();
        if previous.is_some() && next.operation != operation {
            if operation < next.operation || frame["workspace_only"] != true {
                return previous;
            }
            next = Self::default();
        }
        next.workspace_only = frame["workspace_only"] == true;
        next.operation = operation;
        next.workspace = workspace;
        next.total = frame["total"].as_u64().filter(|n| *n > 0);
        next.done = done.min(next.total.unwrap_or(done));
        Some(next)
    }

    pub fn percent(self) -> Option<u64> {
        self.total
            .map(|n| ((self.done as f64 / n as f64) * 100.0).round() as u64)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    pub id: u64,
    pub title: String,
    pub error: Option<String>,
    pub progress: Progress,
}

/// Frames carry workspace-local counts. Only sum the latest frame per workspace.
pub fn record(jobs: &mut Vec<Job>, previous: Option<Progress>, frame: &Value) -> Option<Progress> {
    let mut overall = Progress::update(previous, frame)?;
    if frame["operation"].as_u64() != Some(overall.operation)
        || !frame["done"].is_u64()
        || !frame["workspace"].is_u64()
    {
        return previous;
    }
    if previous.is_none_or(|p| p.operation != overall.operation) {
        jobs.clear();
    }
    let id = frame["job"].as_u64().unwrap_or(overall.operation);
    let pos = jobs
        .iter()
        .position(|j| j.progress.workspace == overall.workspace);
    let old = pos.map(|i| jobs[i].progress);
    let mut job = Job {
        id,
        title: frame["title"].as_str().unwrap_or_default().into(),
        error: frame["error"].as_str().map(str::to_owned),
        progress: Progress::update(old, frame)?,
    };
    if job.error.is_some() {
        job.progress.total = old.and_then(|p| p.total);
    }
    if let Some(i) = pos {
        jobs[i] = job;
    } else {
        jobs.push(job);
    }
    overall.done = jobs.iter().map(|j| j.progress.done).sum();
    overall.total = jobs.iter().map(|j| j.progress.total).sum();
    Some(overall)
}

/// Localize each backend error independently of its workspace and optional filename.
pub fn diagnostics(message: &str, german: bool) -> String {
    message
        .lines()
        .map(|line| {
            let (prefix, reason) = line.rsplit_once(" · ").unwrap_or(("", line));
            let reason = crate::errors::localize(reason, german);
            if prefix.is_empty() {
                reason
            } else {
                format!("{prefix} · {reason}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn diagnostics_preserve_identifiers_and_translate_each_error() {
        let message = "#4 · Invalid input: Choose an Ollama embedding model\n#17 · report.txt · Fixture error";
        // Known reasons lose the service prefix; identifiers and unknown detail stay.
        assert_eq!(
            diagnostics(message, false),
            "#4 · Choose an Ollama embedding model\n#17 · report.txt · Fixture error"
        );
        assert_eq!(
            diagnostics(message, true),
            "#4 · Wähle ein Ollama-Einbettungsmodell.\n#17 · report.txt · Fixture error"
        );
    }

    #[test]
    fn workspace_updates_replace_counts_and_keep_stops_local() {
        let mut jobs = vec![];
        let first =
            json!({"operation":1,"job":2,"workspace":17,"title":"Fixture A","done":1,"total":2});
        let mut second = json!({"operation":1,"job":3,"workspace":4,"done":2,"total":10});
        let p = record(&mut jobs, None, &first);
        jobs[0].progress.stopping = true;
        let p = record(&mut jobs, p, &second);
        assert_eq!(p.unwrap().percent(), Some(25));
        second["done"] = json!(5);
        let p = record(&mut jobs, p, &second);
        assert_eq!(p.unwrap().percent(), Some(50));
        assert_eq!(jobs.len(), 2);
        assert!(jobs[0].progress.stopping);
        assert!(!jobs[1].progress.stopping);
        assert_eq!(jobs[1].id, 3);
        assert_eq!(
            record(&mut jobs, p, &json!({"operation":0,"workspace":7,"done":1})),
            p
        );
        assert_eq!(jobs.len(), 2);
    }

    #[test]
    fn only_real_answer_provider_fallbacks_notify() {
        let mut status = json!({"unlocked":true,"epoch":3,"workspace":9});
        let fallback = json!({"kind":"llm","epoch":3,"workspace":9});
        assert!(llm_fallback(&status, &fallback));
        for event in [
            json!({"kind":"reranker","epoch":3,"workspace":9}),
            json!({"kind":"embedder","epoch":3,"workspace":9}),
            json!({"kind":"llm","epoch":2,"workspace":9}),
            json!({"kind":"llm","epoch":3,"workspace":10}),
        ] {
            assert!(!llm_fallback(&status, &event));
        }
        status["unlocked"] = json!(false);
        assert!(!llm_fallback(&status, &fallback));
    }

    #[test]
    fn distinguishes_parked_remote_missing_and_optional_models() {
        let mut s = json!({"models":{"generator":false,"embedding":true},"generation":{"ready":true},"ollamaReranker":{"decision":"low-vram"}});
        assert_eq!(chat(&s, false), Standby);
        let rows = capabilities(&s, true, false, false, Some(false));
        assert_eq!(
            rows.iter().map(|r| r.2).collect::<Vec<_>>(),
            [Waiting, Working, Skipped, Waiting, Missing]
        );
        s["ollamaLlm"] = json!({"source":"ollama","ready":true});
        s["settings"] = json!({"modules":{"translation":false,"transcription":false}});
        s["ollamaReranker"]["decision"] = json!("disabled");
        assert_eq!(
            capabilities(&s, false, true, false, None)
                .iter()
                .map(|r| r.2)
                .collect::<Vec<_>>(),
            [External, Failed, Off]
        );
    }

    #[test]
    fn loaded_generator_does_not_hide_unfinished_search() {
        let mut s = json!({"models":{"generator":true,"embedding":false,"reranker":false},
            "gpu":{"warming":true,"preparation":{"embedding":{"saved":"bge"},"reranker":{"saved":"reranker"}}},
            "ollamaReranker":{"allowBundled":true}});
        assert_eq!(
            preparation_label(&s).unwrap().0,
            "Preparing document search"
        );
        s["models"]["embedding"] = json!(true);
        assert_eq!(
            preparation_label(&s).unwrap().0,
            "Preparing search refinement"
        );
        s["gpu"]["warming"] = json!(false);
        assert_eq!(
            preparation_label(&s).unwrap().0,
            "Search refinement not loaded"
        );
        s["ollamaReranker"]["allowBundled"] = json!(false);
        assert_eq!(preparation_label(&s), None);
        s["models"]["embedding"] = json!(false);
        assert_eq!(
            preparation_label(&s).unwrap().0,
            "Document search not loaded"
        );
    }

    #[test]
    fn bundled_stand_in_replaces_the_external_label() {
        let mut s = json!({"models":{"generator":true},"generation":{"ready":true},
            "ollamaLlm":{"source":"ollama","ready":true}});
        assert_eq!(chat(&s, false), External);
        s["ollamaLlm"]["fallback"] = json!(true);
        assert_eq!(chat(&s, false), Ready);
    }

    #[test]
    fn progress_preserves_stop_and_rejects_stale_frames() {
        let first = Progress::update(None, &json!({"operation":2,"workspace":3,"done":0})).unwrap();
        assert_eq!(first.percent(), None);
        let mut next = Progress::update(
            Some(first),
            &json!({"operation":2,"workspace":3,"done":2,"total":3}),
        )
        .unwrap();
        assert_eq!(next.percent(), Some(67));
        next.stopping = true;
        let last = Progress::update(
            Some(next),
            &json!({"operation":2,"workspace":4,"done":10,"total":7}),
        )
        .unwrap();
        assert!(last.stopping);
        assert_eq!(last.percent(), Some(100));
        let fresh = Progress::update(
            Some(last),
            &json!({"operation":3,"workspace":5,"done":0,"workspace_only":true}),
        )
        .unwrap();
        assert!(!fresh.stopping && fresh.workspace_only);
        assert_eq!(
            Progress::update(
                Some(fresh),
                &json!({"operation":2,"workspace":4,"done":9,"workspace_only":true})
            ),
            Some(fresh)
        );
        assert_eq!(
            Progress::update(Some(last), &json!({"operation":1,"workspace":3,"done":0})),
            Some(last)
        );
    }
}
