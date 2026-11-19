use crate::{Result, fail};
use loklm_core::session::Ticket;
use zeroize::{Zeroize, Zeroizing};

#[derive(Clone, Copy)]
pub(crate) struct TokenUsage {
    pub prompt: usize,
    pub completion: usize,
    pub total: usize,
}

/// Transport-independent result protocol, exercised without a runtime/model.
pub(crate) struct OrdinaryStream {
    filter: PublicText,
    output: Zeroizing<String>,
    finished: bool,
    usage: Option<TokenUsage>,
    prompt_tokens: usize,
    max_output: usize,
}

impl OrdinaryStream {
    pub(crate) fn new(prompt_tokens: usize, max_output: usize) -> Self {
        Self {
            filter: PublicText::default(),
            output: Zeroizing::new(String::new()),
            finished: false,
            usage: None,
            prompt_tokens,
            max_output,
        }
    }

    pub(crate) fn content(
        &mut self,
        text: &str,
        ticket: &Ticket,
        emit: &mut impl FnMut(&str) -> Result<()>,
    ) -> Result<()> {
        ticket.check()?;
        if self.finished && !text.is_empty() {
            return Err(fail("Content after terminal response"));
        }
        if text.len() > 2_097_152 {
            return Err(fail("Ordinary chunk exceeds bounds"));
        }
        let public = Zeroizing::new(self.filter.feed(text));
        if self.output.len().saturating_add(public.len()) > 2_097_152 {
            return Err(fail("Ordinary output exceeds bounds"));
        }
        ticket.check()?;
        if !public.is_empty() {
            emit(&public)?;
        }
        ticket.check()?;
        self.output.push_str(&public);
        Ok(())
    }

    pub(crate) fn finish_reason(&mut self, reason: &str) -> Result<()> {
        if self.finished || reason != "stop" {
            return Err(fail("Incomplete or invalid terminal response"));
        }
        self.finished = true;
        Ok(())
    }

    pub(crate) fn usage(&mut self, usage: TokenUsage) -> Result<()> {
        if self.usage.is_some()
            || usage.prompt != self.prompt_tokens
            || usage.completion == 0
            || usage.completion > self.max_output
            || usage.prompt.checked_add(usage.completion) != Some(usage.total)
        {
            return Err(fail("Final response token accounting mismatch"));
        }
        self.usage = Some(usage);
        Ok(())
    }

    pub(crate) fn is_complete(&self) -> bool {
        self.finished && self.usage.is_some()
    }

    pub(crate) fn complete(mut self, ticket: &Ticket) -> Result<(Zeroizing<String>, usize)> {
        ticket.check()?;
        if !self.finished {
            return Err(fail("Terminal response missing"));
        }
        let usage = self
            .usage
            .ok_or_else(|| fail("Final token usage missing"))?;
        self.filter.finish();
        Ok((self.output, usage.completion))
    }
}

/// Defense in depth for ordinary output; structured/private output never uses it.
#[derive(Default)]
pub(crate) struct PublicText {
    pending: Zeroizing<String>,
    inside: bool,
}
impl PublicText {
    pub(crate) fn feed(&mut self, text: &str) -> String {
        self.pending.push_str(text);
        let mut public = String::new();
        loop {
            let marker = if self.inside { "</think>" } else { "<think>" };
            if let Some(i) = self.pending.find(marker) {
                if !self.inside {
                    public.push_str(&self.pending[..i]);
                }
                // Replace, rather than drain, so the discarded private allocation
                // is zeroized instead of leaving its bytes beyond String::len.
                let tail = Zeroizing::new(self.pending[i + marker.len()..].to_owned());
                self.pending = tail;
                self.inside = !self.inside;
            } else {
                let keep = (1..marker.len())
                    .rev()
                    .find(|n| self.pending.ends_with(&marker[..*n]))
                    .unwrap_or(0);
                let end = self.pending.len() - keep;
                if !self.inside {
                    public.push_str(&self.pending[..end]);
                }
                self.pending = Zeroizing::new(self.pending[end..].to_owned());
                break;
            }
        }
        public
    }
    pub(crate) fn finish(&mut self) {
        self.pending.zeroize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_split_hides_private_text_and_partial_delimiters() {
        let input = "hello<think>private</think>world";
        for split in 0..=input.len() {
            let mut filter = PublicText::default();
            let result = filter.feed(&input[..split]) + &filter.feed(&input[split..]);
            filter.finish();
            assert_eq!(result, "helloworld");
        }
        let mut filter = PublicText::default();
        assert_eq!(filter.feed("public<think>unfinished private"), "public");
        filter.finish();
    }

    fn ticket() -> Ticket {
        let sessions = loklm_core::session::Sessions::default();
        sessions.publish(sessions.epoch()).unwrap();
        sessions.ticket().unwrap()
    }

    #[test]
    fn result_requires_successful_terminal_and_exact_final_usage() {
        let ticket = ticket();
        assert!(OrdinaryStream::new(10, 20).complete(&ticket).is_err());
        let mut stream = OrdinaryStream::new(10, 20);
        assert!(stream.finish_reason("length").is_err());
        assert!(stream.finish_reason("canceled").is_err());
        stream.finish_reason("stop").unwrap();
        assert!(stream.complete(&ticket).is_err());
        for usage in [
            TokenUsage {
                prompt: 10,
                completion: 0,
                total: 10,
            },
            TokenUsage {
                prompt: 11,
                completion: 1,
                total: 12,
            },
            TokenUsage {
                prompt: 10,
                completion: 21,
                total: 31,
            },
            TokenUsage {
                prompt: 10,
                completion: 1,
                total: 10,
            },
        ] {
            assert!(OrdinaryStream::new(10, 20).usage(usage).is_err());
        }
        assert!(
            OrdinaryStream::new(usize::MAX, 1)
                .usage(TokenUsage {
                    prompt: usize::MAX,
                    completion: 1,
                    total: 0
                })
                .is_err()
        );
    }

    #[test]
    fn stream_does_not_commit_output_after_revocation_or_callback_failure() {
        let ticket = ticket();
        let mut stream = OrdinaryStream::new(10, 20);
        let canceled = ticket.clone();
        assert!(
            stream
                .content("public", &ticket, &mut |_| {
                    canceled.cancel();
                    Ok(())
                })
                .is_err()
        );
        assert!(stream.output.is_empty());
        assert!(stream.complete(&ticket).is_err());
        let fresh = self::ticket();
        let mut stream = OrdinaryStream::new(10, 20);
        assert!(
            stream
                .content("public", &fresh, &mut |_| Err(fail("callback rejected")))
                .is_err()
        );
        assert!(stream.output.is_empty());
    }

    #[test]
    fn final_text_omits_reasoning_and_rejects_late_content() {
        let ticket = ticket();
        let mut stream = OrdinaryStream::new(10, 20);
        assert!(!stream.is_complete());
        let mut emitted = String::new();
        stream
            .content("visible<think>private</think>tail", &ticket, &mut |text| {
                emitted.push_str(text);
                Ok(())
            })
            .unwrap();
        stream.finish_reason("stop").unwrap();
        assert!(!stream.is_complete());
        assert!(stream.content("late", &ticket, &mut |_| Ok(())).is_err());
        stream
            .usage(TokenUsage {
                prompt: 10,
                completion: 12,
                total: 22,
            })
            .unwrap();
        assert!(stream.is_complete());
        let (text, count) = stream.complete(&ticket).unwrap();
        assert_eq!(text.as_str(), "visibletail");
        assert_eq!(emitted, text.as_str());
        assert_eq!(count, 12);
    }
}
