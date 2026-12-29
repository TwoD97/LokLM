//! Timed assistant stages compatible with Electron's messages.pipeline.
//! The reporter receives metadata only, never prompts, output or provider errors.
use serde::{Deserialize, Serialize};
use std::time::Instant;
use crate::settings::RerankerDecision;

/// Selection can still fail after configuration (for example a blocked endpoint).
/// Only an actual provider and nonempty candidates will enter the rerank stage.
pub fn retrieval_detail<T>(
    selected: &crate::Result<Option<T>>,
    local_policy: RerankerDecision,
    candidates: usize,
    lexical: bool,
) -> &'static str {
    if candidates == 0 { return "no-matches"; }
    match selected {
        Err(_) => "rank-unavailable",
        Ok(None) if local_policy == RerankerDecision::Disabled => "rank-off",
        Ok(None) if !local_policy.allows_bundled() => "rank-policy",
        Ok(None) => "rank-unloaded",
        Ok(Some(_)) if lexical => "lexical",
        Ok(Some(_)) => "hybrid",
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Route,
    Contextualize,
    ExpandQueries,
    Retrieve,
    Rerank,
    Summarize,
    Corpus,
    Evidence,
    Prefill,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Status {
    Running,
    Done,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    stage: Stage,
    status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    duration_ms: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
}

pub(crate) fn decode(raw: &str) -> Vec<Step> {
    if raw.len() > 16384 { return vec![]; }
    let Ok(rows) = serde_json::from_str::<Vec<Step>>(raw) else { return vec![]; };
    if rows.len() > 32 || rows.iter().any(|row| {
        row.duration_ms.is_some_and(|ms| !(0.0..=86_400_000.0).contains(&ms))
            || row.detail.as_ref().is_some_and(|s| s.len() > 256 || s.chars().any(char::is_control))
    }) {
        return vec![];
    }
    rows
}

pub struct Pipeline<F> {
    rows: Vec<Step>,
    started: Option<Instant>,
    report: F,
}

impl<F: FnMut(&[Step])> Pipeline<F> {
    pub fn new(report: F) -> Self {
        Self { rows: vec![], started: None, report }
    }

    pub fn rows(&self) -> &[Step] {
        &self.rows
    }

    pub fn begin(&mut self, stage: Stage) {
        self.finish(None);
        self.rows.push(Step { stage, status: Status::Running, duration_ms: None, detail: None });
        self.started = Some(Instant::now());
        (self.report)(&self.rows);
    }

    /// The first output closes prefill. Further tokens are a no-op. On an
    /// interrupted turn the active stage deliberately stays running on disk.
    pub fn finish(&mut self, detail: Option<&'static str>) {
        let Some(started) = self.started.take() else { return; };
        let row = self.rows.last_mut().expect("started pipeline has a row");
        row.status = Status::Done;
        row.duration_ms = Some(started.elapsed().as_millis() as f64);
        row.detail = detail.map(str::to_owned);
        (self.report)(&self.rows);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn retrieval_progress_reflects_real_selection_and_candidate_availability() {
        use RerankerDecision::*;
        let absent = Ok(None::<()>);
        assert_eq!(retrieval_detail(&absent, Disabled, 2, true), "rank-off");
        assert_eq!(retrieval_detail(&absent, LowVram, 2, false), "rank-policy");
        assert_eq!(retrieval_detail(&absent, Manual, 2, false), "rank-unloaded");
        let failed = Err::<Option<()>, _>(crate::Error::Invalid("synthetic private detail".into()));
        assert_eq!(retrieval_detail(&failed, Auto, 2, false), "rank-unavailable");
        let external = Ok(Some(()));
        assert_eq!(retrieval_detail(&external, GpuUnavailable, 0, true), "no-matches");
        assert_eq!(retrieval_detail(&external, GpuUnavailable, 2, false), "hybrid");
    }

    #[test]
    fn first_output_closes_prefill_once_and_interruption_preserves_running_stage() {
        let mut frames = vec![];
        let mut pipeline = Pipeline::new(|rows| frames.push(json!(rows)));
        pipeline.begin(Stage::Retrieve);
        pipeline.finish(Some("lexical"));
        pipeline.begin(Stage::Prefill);
        let interrupted = serde_json::to_string(pipeline.rows()).unwrap();
        assert_eq!(json!(decode(&interrupted))[1], json!({"stage":"prefill","status":"running"}));
        pipeline.finish(Some("bundled"));
        pipeline.finish(Some("fallback"));
        assert_eq!(pipeline.rows()[1].detail.as_deref(), Some("bundled"));
        drop(pipeline);
        assert_eq!(frames.len(), 4);
        assert!(frames[3][1]["durationMs"].is_number());
        assert_eq!(frames[3][1]["status"], "done");
    }

    #[test]
    fn electron_steps_read_fractional_times_and_ignore_invalid_metadata() {
        let row = json!({"stage":"expand_queries","status":"done","durationMs":1.25,"detail":"2 variants"});
        assert_eq!(json!(decode(&json!([row]).to_string())), json!([row]));
        for invalid in [json!([{"stage":"unknown","status":"done"}]),
            json!([{"stage":"route","status":"done","durationMs":-2}]),
            json!([{"stage":"route","status":"running","detail":"x".repeat(257)}]),
            json!(vec![row;33])] {
            assert!(decode(&invalid.to_string()).is_empty());
        }
        assert!(decode("invalid").is_empty());
    }
}
