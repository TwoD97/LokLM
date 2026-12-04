//! One owned Quiz generation job. DB locks cover snapshots/commits, not decode.
use super::*;
use loklm_core::{quiz as core, quiz_store::Generation};

#[derive(Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub(super) enum Request {
    List {
        offset: usize,
    },
    Get {
        deck: i64,
    },
    History {
        deck: i64,
        offset: usize,
    },
    Estimate {
        documents: Vec<i64>,
    },
    Create {
        name: String,
        documents: Vec<i64>,
        language: String,
    },
    Retry {
        deck: i64,
        revision: String,
    },
    Delete {
        deck: i64,
        revision: String,
    },
    Start {
        deck: i64,
        revision: String,
    },
    Finish {
        deck: i64,
        attempt: i64,
        revision: String,
        answers: Vec<core::SubmittedAnswer>,
    },
    Generate {
        deck: i64,
        revision: String,
        stream: tauri::ipc::JavaScriptChannelId,
    },
    Cancel {
        deck: i64,
        operation: u64,
    },
}
#[derive(Clone)]
pub(super) struct Job {
    pub workspace: u64,
    pub deck: i64,
    pub operation: u64,
    pub ticket: Ticket,
    pub gpu_revision: u64,
}
struct Owner {
    runtime: Arc<Runtime>,
    operation: u64,
    model: Option<Arc<loklm_inference::Model>>,
}
impl Drop for Owner {
    fn drop(&mut self) {
        // Release the worker lease before reopening admission to model loads.
        self.model.take();
        if let Ok(mut slot) = self.runtime.quiz_job.lock()
            && slot
                .as_ref()
                .is_some_and(|job| job.operation == self.operation)
        {
            *slot = None;
        }
    }
}
pub(super) fn retire(runtime: &Runtime) {
    if let Ok(slot) = runtime.quiz_job.lock()
        && let Some(job) = slot.as_ref()
    {
        job.ticket.cancel();
    }
}
pub(super) fn busy(runtime: &Runtime) -> bool {
    runtime.quiz_job.lock().map_or(true, |slot| slot.is_some())
}
pub(super) fn status(runtime: &Runtime, workspace: Option<u64>) -> Value {
    runtime.quiz_job.lock().ok().and_then(|slot|slot.as_ref().filter(|j|Some(j.workspace)==workspace).map(|j|
        json!({"deck":j.deck,"operation":j.operation,"epoch":j.ticket.epoch(),"stopping":j.ticket.check().is_err()})))
        .unwrap_or(Value::Null)
}
pub(super) fn cancel(
    runtime: &Runtime,
    workspace: u64,
    deck: i64,
    operation: u64,
) -> Result<Value> {
    let slot = runtime.quiz_job.lock().map_err(|_| Error::Revoked)?;
    let job = slot
        .as_ref()
        .filter(|j| {
            j.workspace == workspace
                && j.deck == deck
                && j.operation == operation
                && j.ticket.epoch() == runtime.sessions.epoch()
        })
        .ok_or(Error::Revoked)?;
    job.ticket.cancel();
    Ok(json!({"cancelled":true,"workspace":workspace,"deck":deck,"operation":operation}))
}
// Workspace IDs are connection context in the original facade, never a SQL
// column or a value supplied by generated text.
fn attach_workspace(value: &mut Value, workspace: u64) {
    if let Some(deck) = value.get_mut("quiz").and_then(|v| v.get_mut("deck")) {
        deck["workspaceId"] = json!(workspace);
    }
    if let Some(deck) = value
        .get_mut("started")
        .and_then(|v| v.get_mut("data"))
        .and_then(|v| v.get_mut("deck"))
    {
        deck["workspaceId"] = json!(workspace);
    }
    if let Some(items) = value
        .get_mut("quizzes")
        .and_then(|v| v.get_mut("items"))
        .and_then(Value::as_array_mut)
    {
        for deck in items {
            deck["workspaceId"] = json!(workspace);
        }
    }
}
pub(super) fn request(
    runtime: &Runtime,
    live: &mut Live,
    workspace: u64,
    request: Request,
    ticket: &Ticket,
) -> Result<Value> {
    Runtime::require_workspace(live, workspace)?;
    ticket.check()?;
    let job_status = status(runtime, Some(workspace));
    let language = live
        .vault
        .as_ref()
        .ok_or(Error::Revoked)?
        .organizer_preferences()
        .language;
    let store = live.store.as_mut().ok_or(Error::Revoked)?;
    let mut value = match request {
        Request::List { offset } => {
            json!({"quizzes":store.quiz_list(offset,ticket)?,"quiz_documents":store.quiz_documents(ticket)?})
        }
        Request::Get { deck } => json!({"quiz":store.quiz_get(deck,ticket)?}),
        Request::History { deck, offset } => {
            json!({"history":store.quiz_attempts(deck,offset,ticket)?})
        }
        Request::Estimate { documents } => {
            json!({"estimate":{"unitCount":store.quiz_estimate(&documents,ticket)?}})
        }
        Request::Create {
            name,
            documents,
            language,
        } => {
            if busy(runtime) {
                return Err(Error::Invalid(
                    "Another quiz is still running or stopping".into(),
                ));
            }
            json!({"quiz":store.quiz_create(&name,&documents,&language,ticket)?})
        }
        Request::Retry { deck, revision } => {
            if busy(runtime) {
                return Err(Error::Invalid(
                    "Wait for the current quiz operation to stop before retrying".into(),
                ));
            }
            json!({"quiz":store.quiz_retry(deck,&revision,ticket)?})
        }
        Request::Delete { deck, revision } => {
            // Hold the exact owner slot across deletion so publication cannot
            // race the cascade. This is the same Live -> slot lock order as commit.
            let slot = runtime.quiz_job.lock().map_err(|_| Error::Revoked)?;
            delete_after_validation(store, &slot, workspace, deck, &revision, ticket)?;
            json!({"deleted":deck})
        }
        Request::Start { deck, revision } => {
            json!({"started":store.quiz_start_attempt(deck,&revision,ticket)?})
        }
        Request::Finish {
            deck,
            attempt,
            revision,
            answers,
        } => json!({"attempt":store.quiz_finish_attempt(deck,attempt,&revision,&answers,ticket)?}),
        Request::Generate { .. } | Request::Cancel { .. } => {
            return Err(Error::Invalid(
                "Quiz operation requires owned dispatch".into(),
            ));
        }
    };
    ticket.check()?;
    attach_workspace(&mut value, workspace);
    value["epoch"] = json!(ticket.epoch());
    value["workspace"] = json!(workspace);
    value["quiz_job"] = job_status;
    value["quiz_language"] = json!(language);
    Ok(value)
}

fn delete_after_validation(
    store: &mut Store,
    slot: &Option<Job>,
    workspace: u64,
    deck: i64,
    revision: &str,
    ticket: &Ticket,
) -> Result<()> {
    // A stale or rejected request must not stop another valid operation.
    // The caller retains Live and the slot lock across both steps.
    store.quiz_delete(deck, revision, ticket)?;
    if let Some(job) = slot
        .as_ref()
        .filter(|j| j.workspace == workspace && j.deck == deck)
    {
        job.ticket.cancel();
    }
    Ok(())
}

fn owns(slot: &Option<Job>, job: &Job) -> Result<()> {
    if !slot.as_ref().is_some_and(|j| {
        j.operation == job.operation
            && j.workspace == job.workspace
            && j.deck == job.deck
            && j.ticket.epoch() == job.ticket.epoch()
    }) {
        return Err(Error::Revoked);
    }
    Ok(())
}
fn current(
    live: &Live,
    slot: &Option<Job>,
    job: &Job,
    model: &Arc<loklm_inference::Model>,
) -> Result<()> {
    owns(slot, job)?;
    job.ticket.check()?;
    Runtime::require_workspace(live, job.workspace)?;
    if live.gpu.revision != job.gpu_revision
        || !live
            .generator
            .as_ref()
            .is_some_and(|m| Arc::ptr_eq(m, model))
    {
        return Err(Error::Revoked);
    }
    Ok(())
}

pub(super) struct GenerationInput {
    pub workspace: u64,
    pub deck: i64,
    pub revision: String,
    pub stream: tauri::ipc::JavaScriptChannelId,
}

/// Original Quiz unit calls inherited the chat session's system prompt in the
/// application response language (`basic.language`), never the deck language,
/// which only shapes the user prompt. The vault preference is already
/// normalized to exactly "en" or "de"; anything else is refused, not defaulted.
fn system_language(preference: &str) -> Result<core::Language> {
    match preference {
        "en" => Ok(core::Language::En),
        "de" => Ok(core::Language::De),
        _ => Err(Error::Invalid("Unsupported application language".into())),
    }
}
pub(super) fn generate(
    runtime: Arc<Runtime>,
    input: GenerationInput,
    app: tauri::AppHandle,
    admitted: u64,
    epoch: u64,
) -> Result<Value> {
    let GenerationInput {
        workspace,
        deck,
        revision,
        stream,
    } = input;
    let window = app.get_webview_window("main").ok_or(Error::Revoked)?;
    let (job, generation, model, system_language) = {
        let mut live = runtime.live.lock().map_err(|_| Error::Revoked)?;
        if runtime.cancellations.load(Ordering::SeqCst) != admitted
            || runtime.sessions.epoch() != epoch
        {
            return Err(Error::Revoked);
        }
        Runtime::require_workspace(&live, workspace)?;
        let ticket = runtime.sessions.ticket()?;
        let system_language = system_language(
            &live
                .vault
                .as_ref()
                .ok_or(Error::Revoked)?
                .organizer_preferences()
                .language,
        )?;
        let mut slot = runtime.quiz_job.lock().map_err(|_| Error::Revoked)?;
        if slot.is_some() {
            return Err(Error::Invalid(
                "Another quiz is still running or stopping".into(),
            ));
        }
        let operation = runtime
            .quiz_serial
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| {
                (n < 9_007_199_254_740_990).then_some(n + 1)
            })
            .map_err(|_| Error::Invalid("Quiz operation IDs exhausted; restart".into()))?
            + 1;
        let prepared = (|| -> Result<(Generation, Arc<loklm_inference::Model>)> {
            let model = live.generator.clone().ok_or_else(|| {
                Error::Invalid(
                    "model_not_ready: Load the selected generation model in Settings first.".into(),
                )
            })?;
            let generation = live
                .store
                .as_ref()
                .ok_or(Error::Revoked)?
                .quiz_begin_generation(deck, &revision, &ticket)?;
            Ok((generation, model))
        })();
        let (generation, model) = match prepared {
            Ok(value) => value,
            Err(error) => {
                if let Some(store) = live.store.as_mut() {
                    let _ = store.quiz_fail_pending(deck, &revision, &error.to_string(), &ticket);
                }
                return Err(error);
            }
        };
        let job = Job {
            workspace,
            deck,
            operation,
            ticket,
            gpu_revision: live.gpu.revision,
        };
        live.last_activity = Instant::now();
        *slot = Some(job.clone());
        (job, generation, model, system_language)
    };
    let owner = Owner {
        runtime: runtime.clone(),
        operation: job.operation,
        model: Some(model),
    };
    let model = owner.model.as_ref().ok_or(Error::Revoked)?;
    let channel = stream.channel_on::<_, Value>(window.as_ref().clone());
    let progress = |mut value: Value| -> Result<()> {
        job.ticket.check()?;
        value["workspace"] = json!(workspace);
        value["deck"] = json!(deck);
        value["epoch"] = json!(job.ticket.epoch());
        value["operation"] = json!(job.operation);
        // Navigation can detach a subscriber without cancelling the authorized
        // backend operation; lock/close revokes its Ticket separately.
        let _ = channel.send(value);
        job.ticket.check()
    };
    let result = (|| -> Result<Value> {
        progress(json!({"type":"starting"}))?;
        let plan = core::plan_quiz(generation.material().documents())
            .map_err(|e| Error::Invalid(e.to_string()))?;
        if plan.units.is_empty() {
            return Err(Error::Invalid(
                "No indexable content in selected documents".into(),
            ));
        }
        let language = match generation.view().deck.language.as_str() {
            "de" => core::Language::De,
            "en" => core::Language::En,
            _ => return Err(Error::Invalid("Unsupported stored quiz language".into())),
        };
        progress(json!({"type":"plan","unitCount":plan.units.len()}))?;
        let mut accepted = Vec::new();
        let mut stems = Vec::new();
        let mut bytes = 0usize;
        for (index, unit) in plan.units.iter().enumerate() {
            job.ticket.check()?;
            progress(
                json!({"type":"unit","unitIndex":index+1,"unitTotal":plan.units.len(),"unitTitle":unit.title}),
            )?;
            if let Some(generated) =
                model.generate_quiz(system_language, language, unit, &stems, &job.ticket)?
            {
                job.ticket.check()?;
                for question in generated.unit.questions {
                    bytes = bytes
                        .checked_add(serde_json::to_vec(&question)?.len())
                        .ok_or_else(|| Error::Invalid("Quiz byte limit".into()))?;
                    if bytes > core::MAX_TEXT_BYTES || accepted.len() >= core::MAX_QUESTIONS {
                        return Err(Error::Invalid(
                            "Quiz output exceeds limits; nothing was published".into(),
                        ));
                    }
                    stems.push(question.question.stem.clone());
                    accepted.push(question);
                    progress(
                        json!({"type":"question","ordinal":accepted.len(),"unitIndex":index+1,"unitTotal":plan.units.len(),"unitTitle":unit.title}),
                    )?;
                }
            }
        }
        let mut live = runtime.live.lock().map_err(|_| Error::Revoked)?;
        let slot = runtime.quiz_job.lock().map_err(|_| Error::Revoked)?;
        current(&live, &slot, &job, model)?;
        let saved = live
            .store
            .as_mut()
            .ok_or(Error::Revoked)?
            .quiz_complete_generation(&generation, &accepted, &job.ticket)?;
        job.ticket.check()?;
        progress(json!({"type":"done","deckId":deck}))?;
        let mut reply = json!({"quiz":saved,"workspace":workspace,"epoch":job.ticket.epoch(),"operation":job.operation});
        attach_workspace(&mut reply, workspace);
        Ok(reply)
    })();
    if let Err(error) = &result {
        // Cancellation may update only this job's own still-generating row.
        // A locked/replaced Store is never reopened as cleanup authority.
        if let Ok(mut live) = runtime.live.lock()
            && live.workspace == Some(workspace)
            && runtime.sessions.epoch() == job.ticket.epoch()
            && let Ok(slot) = runtime.quiz_job.lock()
            && owns(&slot, &job).is_ok()
            && let Ok(cleanup_ticket) = runtime.sessions.ticket()
            && let Some(store) = live.store.as_mut()
        {
            let message = if job.ticket.check().is_err() {
                "cancelled".into()
            } else {
                error.to_string()
            };
            let _ = store.quiz_fail_generation(&generation, &message, &cleanup_ticket);
        }
        let _ = progress(json!({"type":"error","message":error.to_string()}));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn system_language_follows_application_preference_not_deck_language() {
        assert_eq!(system_language("en").unwrap(), core::Language::En);
        assert_eq!(system_language("de").unwrap(), core::Language::De);
        for invalid in ["auto", "EN", "", "fr"] {
            assert!(system_language(invalid).is_err(), "{invalid}");
        }
    }
    #[test]
    fn rejected_deletion_preserves_live_job_then_valid_deletion_retires_it() {
        struct Fixture(std::path::PathBuf);
        impl Drop for Fixture {
            fn drop(&mut self) {
                for name in ["meta.db", "meta.db-wal", "meta.db-shm", "meta.db-journal"] {
                    let _ = std::fs::remove_file(self.0.join(name));
                }
                let _ = std::fs::remove_dir(&self.0);
            }
        }
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let fixture = Fixture(
            std::env::temp_dir().join(format!("loklm-quiz-delete-{}-{nonce}", std::process::id())),
        );
        std::fs::create_dir(&fixture.0).unwrap();
        let sessions = Sessions::default();
        sessions.publish(sessions.epoch()).unwrap();
        let ticket = sessions.ticket().unwrap();
        let mut store = Store::open(&fixture.0.join("meta.db"), &[0x42; 32], true).unwrap();
        let document = store
            .import_text(
                "synthetic.txt",
                "Synthetic",
                "The synthetic ALPHA-47 project starts on Monday.",
                &ticket,
            )
            .unwrap();
        let deck = store
            .quiz_create("Synthetic quiz", &[document], "en", &ticket)
            .unwrap();
        let job = Job {
            workspace: 1,
            deck: deck.deck.id,
            operation: 1,
            ticket: sessions.ticket().unwrap(),
            gpu_revision: 1,
        };
        let slot = Some(job.clone());
        assert!(
            delete_after_validation(&mut store, &slot, 1, deck.deck.id, &"0".repeat(64), &ticket)
                .is_err()
        );
        assert!(job.ticket.check().is_ok());
        assert_eq!(
            store.quiz_get(deck.deck.id, &ticket).unwrap().revision,
            deck.revision
        );
        delete_after_validation(&mut store, &slot, 1, deck.deck.id, &deck.revision, &ticket)
            .unwrap();
        assert!(job.ticket.check().is_err());
        assert!(store.quiz_get(deck.deck.id, &ticket).is_err());
    }
    #[test]
    fn nested_quiz_requests_require_explicit_scope_and_completion_payload() {
        let valid = json!({"action":"quiz","command":"finish","workspace":1,"deck":2,"attempt":3,"revision":"a".repeat(64),"answers":[{"questionId":4,"selectedIndex":0}]});
        assert!(serde_json::from_value::<super::super::Request>(valid.clone()).is_ok());
        for field in ["workspace", "deck", "attempt", "revision", "answers"] {
            let mut missing = valid.clone();
            missing.as_object_mut().unwrap().remove(field);
            assert!(serde_json::from_value::<super::super::Request>(missing).is_err());
        }
        assert!(
            serde_json::from_value::<super::super::Request>(
                json!({"action":"quiz","command":"cancel","workspace":1,"deck":2})
            )
            .is_err()
        );
    }
    #[test]
    fn operation_identity_does_not_follow_numeric_deck_id_alone() {
        let sessions = Sessions::default();
        sessions.publish(sessions.epoch()).unwrap();
        let job = Job {
            workspace: 1,
            deck: 1,
            operation: 1,
            ticket: sessions.ticket().unwrap(),
            gpu_revision: 1,
        };
        let mut replacement = job.clone();
        replacement.operation = 2;
        assert!(owns(&Some(replacement), &job).is_err());
        let mut foreign = job.clone();
        foreign.workspace = 2;
        assert!(owns(&Some(foreign), &job).is_err());
        assert!(owns(&Some(job.clone()), &job).is_ok());
    }
}
