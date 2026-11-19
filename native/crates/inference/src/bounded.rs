//! Qwen3.5's private phase. This interface deliberately has no detokenizer,
//! string accumulator, logger or user callback. Only counts leave the phase.
use crate::{Result, fail};
use llama_cpp_2::token::LlamaToken;
use loklm_core::session::Ticket;

pub(crate) const LIMIT: usize = 128;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ThoughtCounts {
    pub thought_tokens: usize,
    pub natural_closing_tokens: usize,
    pub forced_closing_tokens: usize,
}
impl ThoughtCounts {
    pub fn combined_tokens(self) -> usize {
        self.thought_tokens + self.natural_closing_tokens + self.forced_closing_tokens
    }
}

pub(crate) struct Plan {
    close: LlamaToken,
    suffix: Vec<LlamaToken>,
}
impl Plan {
    /// Token identity/attributes are verified against the pinned model before
    /// this structural check. Reserve the worst case inside the SAME budget.
    pub(crate) fn new(
        close: LlamaToken,
        suffix: Vec<LlamaToken>,
        max_output: usize,
    ) -> Result<Self> {
        if close.0 < 0
            || suffix.is_empty()
            || suffix.len() > 32
            || suffix.last() != Some(&close)
            || suffix.iter().any(|t| t.0 < 0)
            || max_output <= LIMIT + suffix.len()
        {
            return Err(fail(
                "Unverified bounded thought allowance or closing tokens",
            ));
        }
        Ok(Self { close, suffix })
    }
}

pub(crate) trait Runtime {
    /// Sampling accepts into its greedy sampler once, but does NOT evaluate
    /// the sampled token into the model context. commit() does that once.
    fn sample(&mut self) -> Result<LlamaToken>;
    fn commit(&mut self, token: LlamaToken) -> Result<()>;
    fn is_eog(&self, token: LlamaToken) -> bool;
}

pub(crate) fn run(
    runtime: &mut impl Runtime,
    plan: &Plan,
    ticket: &Ticket,
) -> Result<ThoughtCounts> {
    let mut counts = ThoughtCounts::default();
    for _ in 0..LIMIT {
        ticket.check()?;
        let token = runtime.sample()?;
        ticket.check()?;
        if runtime.is_eog(token) {
            return Err(fail(
                "Thought ended before a verified final-response boundary",
            ));
        }
        // Commit the last yielded thought (or natural closer) exactly once.
        runtime.commit(token)?;
        ticket.check()?;
        if token == plan.close {
            counts.natural_closing_tokens = 1;
            return Ok(counts);
        }
        counts.thought_tokens += 1;
    }
    for &token in &plan.suffix {
        ticket.check()?;
        runtime.commit(token)?;
        ticket.check()?;
        counts.forced_closing_tokens += 1;
    }
    Ok(counts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use loklm_core::{Error, session::Sessions};
    use std::collections::VecDeque;

    struct Fake {
        sampled: VecDeque<LlamaToken>,
        committed: Vec<LlamaToken>,
        cancel_sample: Option<Ticket>,
        cancel_commit: Option<(Ticket, usize)>,
        fail_commit: bool,
    }
    impl Runtime for Fake {
        fn sample(&mut self) -> Result<LlamaToken> {
            if let Some(t) = self.cancel_sample.take() {
                t.cancel();
            }
            self.sampled
                .pop_front()
                .ok_or_else(|| fail("Synthetic exhausted sampler"))
        }
        fn commit(&mut self, token: LlamaToken) -> Result<()> {
            if self.fail_commit {
                return Err(fail("Synthetic decode failure"));
            }
            self.committed.push(token);
            if let Some((t, count)) = &self.cancel_commit
                && self.committed.len() == *count
            {
                t.cancel();
            }
            Ok(())
        }
        fn is_eog(&self, token: LlamaToken) -> bool {
            token.0 == 999
        }
    }
    fn fixture(tokens: impl IntoIterator<Item = i32>) -> (Fake, Plan, Ticket) {
        let sessions = Sessions::default();
        sessions.publish(sessions.epoch()).unwrap();
        (
            Fake {
                sampled: tokens.into_iter().map(LlamaToken).collect(),
                committed: vec![],
                cancel_sample: None,
                cancel_commit: None,
                fail_commit: false,
            },
            Plan::new(LlamaToken(9), vec![LlamaToken(8), LlamaToken(9)], 2176).unwrap(),
            sessions.ticket().unwrap(),
        )
    }
    // Values mirror tests/unit/bounded-thoughts.test.ts's synthetic runtime.
    #[test]
    fn original_natural_and_forced_boundaries_commit_once_with_combined_budget() {
        for (tokens, expected) in [
            (
                vec![40, 9],
                ThoughtCounts {
                    thought_tokens: 1,
                    natural_closing_tokens: 1,
                    forced_closing_tokens: 0,
                },
            ),
            (
                (200..328).collect(),
                ThoughtCounts {
                    thought_tokens: 128,
                    natural_closing_tokens: 0,
                    forced_closing_tokens: 2,
                },
            ),
        ] {
            let (mut runtime, plan, ticket) = fixture(tokens.clone());
            let counts = run(&mut runtime, &plan, &ticket).unwrap();
            assert_eq!(counts, expected);
            let mut committed: Vec<_> = tokens.into_iter().map(LlamaToken).collect();
            if counts.forced_closing_tokens > 0 {
                committed.extend([LlamaToken(8), LlamaToken(9)]);
            }
            assert_eq!(runtime.committed, committed);
            assert_eq!(counts.combined_tokens(), committed.len());
            assert!(runtime.sampled.is_empty());
        }
        // A natural close in the last allowed slot wins over forced closure.
        let (mut runtime, plan, ticket) = fixture(std::iter::repeat_n(40, 127).chain([9]));
        let counts = run(&mut runtime, &plan, &ticket).unwrap();
        assert_eq!(counts.thought_tokens, 127);
        assert_eq!(counts.natural_closing_tokens, 1);
        assert_eq!(counts.forced_closing_tokens, 0);
    }
    #[test]
    fn rejects_early_eog_bad_plan_and_no_room_for_final_token() {
        let (mut runtime, plan, ticket) = fixture([40, 999]);
        assert!(run(&mut runtime, &plan, &ticket).is_err());
        assert_eq!(runtime.committed, [LlamaToken(40)]);
        for suffix in [
            vec![],
            vec![LlamaToken(8)],
            vec![LlamaToken(-1), LlamaToken(9)],
            vec![LlamaToken(9); 33],
        ] {
            assert!(Plan::new(LlamaToken(9), suffix, 2176).is_err());
        }
        let suffix = vec![LlamaToken(8), LlamaToken(9)];
        assert!(Plan::new(LlamaToken(9), suffix.clone(), 130).is_err());
        assert!(Plan::new(LlamaToken(9), suffix, 131).is_ok());
    }
    #[test]
    fn revocation_before_after_sampling_and_decode_never_returns_counts() {
        let (mut runtime, plan, ticket) = fixture([40, 9]);
        ticket.cancel();
        assert!(matches!(
            run(&mut runtime, &plan, &ticket),
            Err(Error::Revoked)
        ));
        assert_eq!(runtime.sampled.len(), 2);
        for during_sample in [true, false] {
            let (mut runtime, plan, ticket) = fixture([40, 9]);
            if during_sample {
                runtime.cancel_sample = Some(ticket.clone());
            } else {
                runtime.cancel_commit = Some((ticket.clone(), 1));
            }
            assert!(matches!(
                run(&mut runtime, &plan, &ticket),
                Err(Error::Revoked)
            ));
            assert_eq!(runtime.committed.len(), usize::from(!during_sample));
            assert_eq!(runtime.sampled.len(), 1);
        }
        let (mut runtime, plan, ticket) = fixture([40, 9]);
        runtime.fail_commit = true;
        assert!(run(&mut runtime, &plan, &ticket).is_err());
        assert!(runtime.committed.is_empty());
    }
    #[test]
    fn cancellation_at_last_thought_and_each_forced_closing_token_is_fail_closed() {
        for after_commit in [128, 129, 130] {
            let (mut runtime, plan, ticket) = fixture(200..328);
            runtime.cancel_commit = Some((ticket.clone(), after_commit));
            assert!(matches!(
                run(&mut runtime, &plan, &ticket),
                Err(Error::Revoked)
            ));
            assert_eq!(runtime.committed.len(), after_commit);
        }
        let (mut runtime, plan, ticket) = fixture([40, 9]);
        runtime.cancel_commit = Some((ticket.clone(), 2));
        assert!(matches!(
            run(&mut runtime, &plan, &ticket),
            Err(Error::Revoked)
        ));
        assert_eq!(runtime.committed, [LlamaToken(40), LlamaToken(9)]);
    }
}
