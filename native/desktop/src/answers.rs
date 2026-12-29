//! Publish only parsed checked answers. Ordinary history turns retain their
//! existing streaming contract; a failed checked call never falls back to prose.
use loklm_core::{
    Error, Result,
    answer_pipeline::Stage,
    comparison_answer::ParsedAnswer,
    context_budget::ContextPlan,
    qa::{self, Language},
    session::Ticket,
};

pub fn context_refusal(language: Language) -> &'static str {
    match language {
        Language::En => "Sources were found, but their excerpts do not fit this model’s context window. Use a larger context window or reindex the documents with smaller sections.",
        Language::De => "Quellen wurden gefunden, aber ihre Textabschnitte passen nicht in das Kontextfenster dieses Modells. Verwende ein größeres Kontextfenster oder indexiere die Dokumente mit kleineren Abschnitten erneut.",
    }
}

pub fn require_body(answer: &str, language: Language) -> Result<()> {
    if answer.trim().is_empty() {
        return Err(Error::Invalid(match language {
            Language::En => "The answer stream ended without a completion event.",
            Language::De => "Der Antwortstream endete ohne Abschlussmeldung.",
        }.into()));
    }
    Ok(())
}

pub fn mark_interrupted(body: &mut String, language: Language, error: &Error) {
    let note = match (language, error) {
        (Language::En, Error::Revoked) => "Answer interrupted.",
        (Language::De, Error::Revoked) => "Antwort wurde unterbrochen.",
        (Language::En, _) => "The answer could not be completed.",
        (Language::De, _) => "Die Antwort konnte nicht abgeschlossen werden.",
    };
    if !body.is_empty() {
        body.push_str("\n\n");
    }
    body.push_str(&format!("_[{note}]_"));
}

pub(crate) trait Provider {
    fn structured_chat(&self) -> bool {
        false
    }

    fn checked(
        &self,
        plan: &ContextPlan,
        language: Language,
        ticket: &Ticket,
    ) -> Result<ParsedAnswer>;
    fn ordinary(
        &self,
        system: &str,
        prompt: &str,
        history: &[qa::HistoryMessage],
        plan: &ContextPlan,
        ticket: &Ticket,
        emit: &mut dyn FnMut(&str) -> Result<()>,
    ) -> Result<(String, Option<usize>)>;
}
impl Provider for loklm_inference::Model {
    fn checked(
        &self,
        plan: &ContextPlan,
        language: Language,
        ticket: &Ticket,
    ) -> Result<ParsedAnswer> {
        // The inference adapter never returns private thoughts or raw JSON.
        Ok(self.generate_checked(plan, language, ticket)?.parsed)
    }
    fn ordinary(
        &self,
        system: &str,
        prompt: &str,
        _history: &[qa::HistoryMessage],
        plan: &ContextPlan,
        ticket: &Ticket,
        emit: &mut dyn FnMut(&str) -> Result<()>,
    ) -> Result<(String, Option<usize>)> {
        // The bundled sampler calls the sink once per non-EOG token,
        // including decoder fragments which do not yet form visible text.
        let mut tokens = 0;
        let answer = self.generate_with_context(system, prompt, plan.max_tokens(), plan.context_tokens(), ticket, |text| {
            tokens += 1;
            emit(text)
        })?;
        Ok((answer, Some(tokens)))
    }
}
pub(crate) fn generation_stage(plan: &ContextPlan) -> Stage {
    if plan.checked_bundle().is_some() { Stage::Evidence } else { Stage::Prefill }
}

pub(crate) fn generate(
    provider: &impl Provider,
    plan: &ContextPlan,
    query: &str,
    language: Language,
    codebase: bool,
    ticket: &Ticket,
    mut emit: impl FnMut(&str) -> Result<()>,
) -> Result<(String, Option<usize>)> {
    ticket.check()?;
    if !plan.fits() {
        return Err(Error::Invalid("Answer context does not fit".into()));
    }
    let supplied = plan
        .hits()
        .iter()
        .chain(plan.pinned_hits())
        .map(|h| h.passage().clone())
        .collect::<Vec<_>>();
    if generation_stage(plan) == Stage::Evidence {
        let outcome = (|| {
            let parsed = provider.checked(plan, language, ticket)?;
            ticket.check()?;
            qa::validate_citations(&parsed.answer, &supplied)?;
            Ok(parsed.answer)
        })();
        let answer=outcome.map_err(|error|match error {
            Error::Revoked=>Error::Revoked,
            _=>Error::Invalid(match language {
                Language::En=>"The answer could not be completed. Please retry or narrow the source selection.",
                Language::De=>"Die Antwort konnte nicht vollständig erstellt werden. Bitte versuche es erneut oder grenze die Quellenauswahl ein.",
            }.into()),
        })?;
        ticket.check()?;
        emit(&answer)?;
        ticket.check()?;
        // The checked path publishes one validated answer. Private JSON
        // and reasoning tokens are not a count of the displayed answer.
        Ok((answer, None))
    } else {
        let structured_chat = provider.structured_chat();
        let depth = match (structured_chat, codebase) {
            (true, true) => qa::bump_depth_for_code(qa::Depth::Concise),
            (true, false) => qa::Depth::Concise,
            (false, _) => qa::Depth::Thorough,
        };
        let system = qa::system_prompt(language, depth, codebase);
        let hits: Vec<_> = plan.hits().iter().map(|hit| hit.passage().clone()).collect();
        let pinned: Vec<_> = plan.pinned_hits().iter().map(|hit| hit.passage().clone()).collect();
        let (prompt_history, messages) = if structured_chat {
            (&[][..], plan.history())
        } else {
            (plan.history(), &[][..])
        };
        let prompt = qa::build_prompt(query, &hits, prompt_history, language, &pinned, plan.context_preamble());
        provider.ordinary(system, &prompt, messages, plan, ticket, &mut emit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loklm_core::{
        context_budget::{self, ContextInput},
        session::Sessions,
    };
    use serde_json::json;
    use std::cell::Cell;
    struct Fake {
        checked_calls: Cell<usize>,
        ordinary_calls: Cell<usize>,
        failure: bool,
        cancel: bool,
    }
    impl Provider for Fake {
        fn checked(
            &self,
            plan: &ContextPlan,
            language: Language,
            ticket: &Ticket,
        ) -> Result<ParsedAnswer> {
            self.checked_calls.set(self.checked_calls.get() + 1);
            if self.failure {
                return Err(Error::Invalid("PRIVATE-SYNTHETIC-ENVELOPE".into()));
            }
            let parsed=plan.checked_bundle().unwrap().comparison_plan().unwrap().parse(
                r#"{"check":"PRIVATE-SYNTHETIC-CHECK","result":{"resolution":"answered","blocks":[{"text":"ALPHA-47.","sources":["7:11"]}]}}"#,
                language,32000,
            ).unwrap();
            if self.cancel {
                ticket.cancel();
            }
            Ok(parsed)
        }
        fn ordinary(
            &self,
            _system: &str,
            prompt: &str,
            history: &[qa::HistoryMessage],
            plan: &ContextPlan,
            _ticket: &Ticket,
            emit: &mut dyn FnMut(&str) -> Result<()>,
        ) -> Result<(String, Option<usize>)> {
            self.ordinary_calls.set(self.ordinary_calls.get() + 1);
            assert_eq!(plan.context_tokens(), 4096);
            assert!(prompt.contains("Earlier synthetic question"));
            assert!(history.is_empty());
            emit("ordinary partial")?;
            Ok(("ordinary partial".into(), Some(4)))
        }
    }
    fn fixture(checked: bool) -> (ContextPlan, Ticket, Fake) {
        let mut input = json!({"contextTokens":8192,"question":"What is the code?","language":"en","hits":[{"document_id":7,"chunk_id":11,"document_title":"Synthetic","text":"The code is ALPHA-47."}]});
        if checked {
            input["answerMode"] = json!("checked");
        } else {
            input["history"] = json!([{"role":"user","content":"Earlier synthetic question"}]);
            input["contextTokens"] = json!(4096);
        }
        let input: ContextInput = serde_json::from_value(input).unwrap();
        let sessions = Sessions::default();
        sessions.publish(sessions.epoch()).unwrap();
        (
            context_budget::plan(&input).unwrap(),
            sessions.ticket().unwrap(),
            Fake {
                checked_calls: Cell::new(0),
                ordinary_calls: Cell::new(0),
                failure: false,
                cancel: false,
            },
        )
    }
    #[test]
    fn checked_progress_waits_for_validated_output_and_skips_prefill() {
        use loklm_core::answer_pipeline::Pipeline;
        assert_eq!(generation_stage(&fixture(false).0), Stage::Prefill);
        for failure in [true, false] {
            let (plan, ticket, mut provider) = fixture(true);
            provider.failure = failure;
            let mut pipeline = Pipeline::new(|_| {});
            pipeline.begin(generation_stage(&plan));
            let result = generate(&provider, &plan, "What is the code?", Language::En, false, &ticket, |text| {
                assert!(text.contains("[doc:7, chunk:11]"));
                pipeline.finish(Some("bundled"));
                Ok(())
            });
            let rows = json!(pipeline.rows());
            assert_eq!(result.is_err(), failure);
            assert_eq!(rows.as_array().unwrap().len(), 1);
            assert_eq!(rows[0]["stage"], "evidence");
            assert_eq!(rows[0]["status"], if failure { "running" } else { "done" });
        }
    }

    #[test]
    fn checked_failure_never_emits_private_content_or_falls_back() {
        let (plan, ticket, mut provider) = fixture(true);
        provider.failure = true;
        let mut visible = String::new();
        let error = generate(
            &provider,
            &plan,
            "What is the code?",
            Language::En,
            false,
            &ticket,
            |s| {
                visible.push_str(s);
                Ok(())
            },
        )
        .unwrap_err();
        assert!(visible.is_empty());
        assert!(!error.to_string().contains("PRIVATE"));
        assert_eq!(
            (provider.checked_calls.get(), provider.ordinary_calls.get()),
            (1, 0)
        );
    }
    #[test]
    fn checked_publishes_only_final_cited_answer_and_revocation_discards_it() {
        for cancel in [false, true] {
            let (plan, ticket, mut provider) = fixture(true);
            provider.cancel = cancel;
            let mut visible = Vec::new();
            let result = generate(
                &provider,
                &plan,
                "What is the code?",
                Language::En,
                false,
                &ticket,
                |s| {
                    visible.push(s.to_string());
                    Ok(())
                },
            );
            if cancel {
                assert!(matches!(result, Err(Error::Revoked)));
                assert!(visible.is_empty());
            } else {
                let (answer, count) = result.unwrap();
                assert_eq!(count, None);
                assert_eq!(visible, vec![answer.clone()]);
                assert!(answer.contains("[doc:7, chunk:11]"));
                assert!(!answer.contains("PRIVATE"));
            }
            assert_eq!(provider.ordinary_calls.get(), 0);
        }
    }
    #[test]
    fn history_keeps_original_prompt_and_ordinary_streaming_path() {
        let (plan, ticket, provider) = fixture(false);
        let mut visible = String::new();
        let (answer, count) = generate(
            &provider,
            &plan,
            "What is the code?",
            Language::En,
            false,
            &ticket,
            |s| {
                visible.push_str(s);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(answer, visible);
        assert_eq!(count, Some(4));
        assert_eq!(
            (provider.checked_calls.get(), provider.ordinary_calls.get()),
            (0, 1)
        );
    }
}
