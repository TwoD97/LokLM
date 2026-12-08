//! Publish only parsed checked answers. Ordinary history turns retain their
//! existing streaming contract; a failed checked call never falls back to prose.
use loklm_core::{
    Error, Result,
    comparison_answer::ParsedAnswer,
    context_budget::ContextPlan,
    qa::{self, Language},
    session::Ticket,
};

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
        limit: usize,
        ticket: &Ticket,
        emit: &mut dyn FnMut(&str) -> Result<()>,
    ) -> Result<String>;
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
        limit: usize,
        ticket: &Ticket,
        emit: &mut dyn FnMut(&str) -> Result<()>,
    ) -> Result<String> {
        self.generate(system, prompt, limit, ticket, emit)
    }
}
pub(crate) fn generate(
    provider: &impl Provider,
    plan: &ContextPlan,
    query: &str,
    language: Language,
    codebase: bool,
    ticket: &Ticket,
    mut emit: impl FnMut(&str) -> Result<()>,
) -> Result<String> {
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
    if plan.checked_bundle().is_some() {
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
        Ok(answer)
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
        provider.ordinary(system, &prompt, messages, plan.max_tokens(), ticket, &mut emit)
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
            _limit: usize,
            _ticket: &Ticket,
            emit: &mut dyn FnMut(&str) -> Result<()>,
        ) -> Result<String> {
            self.ordinary_calls.set(self.ordinary_calls.get() + 1);
            assert!(prompt.contains("Earlier synthetic question"));
            assert!(history.is_empty());
            emit("ordinary partial")?;
            Ok("ordinary partial".into())
        }
    }
    fn fixture(checked: bool) -> (ContextPlan, Ticket, Fake) {
        let mut input = json!({"contextTokens":8192,"question":"What is the code?","language":"en","hits":[{"document_id":7,"chunk_id":11,"document_title":"Synthetic","text":"The code is ALPHA-47."}]});
        if checked {
            input["answerMode"] = json!("checked");
        } else {
            input["history"] = json!([{"role":"user","content":"Earlier synthetic question"}]);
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
                let answer = result.unwrap();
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
        let answer = generate(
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
        assert_eq!(
            (provider.checked_calls.get(), provider.ordinary_calls.get()),
            (0, 1)
        );
    }
}
