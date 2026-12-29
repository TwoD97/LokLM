//! A title has its own cancellation token. Never acquire a model on demand,
//! call an external provider, or hold the workspace mutex during decode.
use super::{Runtime, quiz};
use loklm_core::{Error, Result, chat_title::FirstTurn};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

impl Runtime {
    pub(super) fn generate_title(
        &self,
        workspace: u64,
        conversation: i64,
        request: u64,
        epoch: u64,
    ) -> Result<Value> {
        let ticket = self
            .sessions
            .ticket()?
            .with_deadline(Instant::now() + Duration::from_secs(30));
        if ticket.epoch() != epoch {
            return Err(Error::Revoked);
        }
        let (turn, model) = {
            let mut live = self.live.lock().map_err(|_| Error::Revoked)?;
            Self::require_workspace(&live, workspace)?;
            let Some(language) = live.titles.claim(workspace, conversation, request, &ticket)
            else {
                return Ok(Value::Null);
            };
            let Some(model) = live.generator.clone() else {
                return Ok(Value::Null);
            };
            if quiz::busy(self) {
                return Ok(Value::Null);
            }
            let page = live
                .store
                .as_ref()
                .ok_or(Error::Revoked)?
                .conversation_page(conversation, None, &ticket)?;
            if !live
                .chat_attempts
                .saved_request(workspace, &page)
                .is_some_and(|s| s.completed && s.id == request)
            {
                return Ok(Value::Null);
            }
            let Some(turn) = FirstTurn::from_page(&page, language) else {
                return Ok(Value::Null);
            };
            (turn, model)
        };
        let title = turn.generate(&ticket, |system, prompt, limit, ticket| {
            model.generate_session_utility(system, prompt, limit, ticket)
        });
        drop(model);
        let mut live = self.live.lock().map_err(|_| Error::Revoked)?;
        ticket.check()?;
        Self::require_workspace(&live, workspace)?;
        let Some(title) = title else {
            return Ok(Value::Null);
        };
        if turn.save(live.store.as_mut().ok_or(Error::Revoked)?, &title, &ticket)? {
            ticket.check()?;
            return Ok(json!({"title":title}));
        }
        Ok(Value::Null)
    }
}
