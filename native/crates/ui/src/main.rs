use leptos::prelude::*;
use loklm_ui::startup::Startup;
use loklm_ui::{markdown, media::Capture, workflows::ChatDrafts};
use serde::Serialize;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
mod activity_panel;
mod calendar;
mod file_drop;
mod import_worker;
mod library_tree;
mod login_cooldown;
mod notes;
mod onboarding;
mod organizer_dates;
mod organizer_ui;
mod pdf_reader;
mod preparation;
mod quiz;
mod reader;
mod reset;
mod startup_view;
mod tasks;
mod transcription;
mod translation;
mod views;
mod writing;

fn utility_provider(value: &Value, german: bool) -> Option<&'static str> {
    match (value.as_str()?, german) {
        ("ollama", _) => Some("Ollama"),
        ("bundled", true) => Some("Lokales Modell"),
        ("bundled", false) => Some("Bundled model"),
        ("bundled-fallback", true) => Some("Lokales Ersatzmodell"),
        ("bundled-fallback", false) => Some("Bundled fallback"),
        ("mixed-fallback", true) => Some("Ollama und lokales Ersatzmodell"),
        ("mixed-fallback", false) => Some("Ollama and bundled fallback"),
        _ => None,
    }
}

/// A backend message as it should read in the current UI language.
fn rejection(ui: Ui, message: &str) -> String {
    loklm_ui::errors::backend(message, translation::language(ui) == "de")
}

fn shown(ui: Ui, message: &str) -> String {
    loklm_ui::errors::localize(message, translation::language(ui) == "de")
}

/// Model state can change during background preparation and Ollama fallback.
const MODEL_STATUS: [&str; 7] = ["ollamaLlm", "ollamaEmbedder", "ollamaReranker", "models", "generation", "gpu", "preparationFailures"];

fn answer_language_payload(value: &str) -> Option<&str> {
    matches!(value, "en" | "de").then_some(value)
}

// Match the original renderer's ECMAScript trim, including BOM but not NEL.
fn organizer_blank(value: &str) -> bool {
    js_sys::JsString::from(value).trim().length() == 0
}

#[wasm_bindgen]
unsafe extern "C" {
    #[wasm_bindgen(js_namespace=["window","__TAURI__","core"],js_name=invoke)]
    fn invoke(command: &str, args: JsValue) -> js_sys::Promise;
    #[wasm_bindgen(js_namespace=["window","__TAURI__","core"],js_name=Channel)]
    type TauriChannel;
    #[wasm_bindgen(constructor,js_namespace=["window","__TAURI__","core"],js_class=Channel)]
    fn new() -> TauriChannel;
    #[wasm_bindgen(method,setter,js_name=onmessage)]
    fn set_onmessage(this: &TauriChannel, callback: &JsValue);
    #[wasm_bindgen(catch,js_namespace=["window","navigator","clipboard"],js_name=writeText)]
    fn write_clipboard(text: &str) -> Result<js_sys::Promise, JsValue>;
}
thread_local! {static EMPTY_STREAM:Closure<dyn FnMut(JsValue)>=Closure::new(|_|{});}
async fn request_stream(
    input: Value,
    callback: impl FnMut(JsValue) + 'static,
) -> Result<Value, String> {
    let args = json!({"input":input})
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .map_err(|_| "Invalid request")?;
    let channel = TauriChannel::new();
    let handler = Closure::<dyn FnMut(JsValue)>::new(callback);
    channel.set_onmessage(handler.as_ref());
    let object = js_sys::Reflect::get(&args, &JsValue::from_str("input"))
        .map_err(|_| "Invalid stream request")?;
    js_sys::Reflect::set(&object, &JsValue::from_str("stream"), channel.as_ref())
        .map_err(|_| "Invalid channel")?;
    let reply = JsFuture::from(invoke("dispatch", args))
        .await
        .map_err(|e| e.as_string().unwrap_or("Answer failed".into()));
    // Keep the Rust closure alive until the IPC channel has finished.
    EMPTY_STREAM.with(|empty| channel.set_onmessage(empty.as_ref()));
    drop(handler);
    serde_wasm_bindgen::from_value(reply?).map_err(|_| "Invalid answer response".into())
}
async fn request(input: Value) -> Result<Value, String> {
    let args = json!({"input":input})
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .map_err(|_| "Invalid request")?;
    let reply = JsFuture::from(invoke("dispatch", args))
        .await
        .map_err(|e| e.as_string().unwrap_or("Operation failed".into()))?;
    serde_wasm_bindgen::from_value(reply).map_err(|_| "Invalid response".into())
}
#[derive(Clone, Copy)]
struct Ui {
    status: RwSignal<Value>,
    error: RwSignal<String>,
    busy: RwSignal<bool>,
    docs: RwSignal<Vec<Value>>,
    sync_folders: RwSignal<Vec<String>>,
    sync_receipt: RwSignal<Value>,
    sync_folder_scope: RwSignal<Value>,
    hits: RwSignal<Vec<Value>>,
    source: RwSignal<Value>,
    document_page: RwSignal<Value>,
    document_revision: RwSignal<Value>,
    document_view: RwSignal<u64>,
    removing: RwSignal<Value>,
    recovery: RwSignal<String>,
    registration_phrase: RwSignal<bool>,
    drain: RwSignal<preparation::Drain>,
    generation: RwSignal<u64>,
    message: RwSignal<String>,
    answer: RwSignal<String>,
    chat_drafts: RwSignal<ChatDrafts>,
    pending_question: RwSignal<String>,
    pipeline: RwSignal<Vec<Value>>,
    answer_citations: RwSignal<Vec<Value>>,
    answering: RwSignal<bool>,
    conversations: RwSignal<Value>,
    conversation_page: RwSignal<Value>,
    regenerating: RwSignal<bool>,
    regeneration_cancelled: RwSignal<bool>,
    clipboard_view: RwSignal<u64>,
    activity: activity_panel::Activity,
    import_progress: RwSignal<Option<Value>>,
    import_cancelled: RwSignal<bool>,
    stop_pending: RwSignal<bool>,
    startup: RwSignal<Startup>,
    capture_state: RwSignal<Capture>,
    speech_active: RwSignal<bool>,
    speech_cancelled: RwSignal<bool>,
}
impl Ui {
    fn finish_utility(self, generation: u64, mounted: bool) -> bool {
        use loklm_ui::workflows::{Completion, completion};
        match completion(generation, self.generation.get_untracked(), mounted) {
            Completion::Retired => false,
            action => {
                self.activity.task.set("");
                self.busy.set(false);
                action == Completion::Publish
            }
        }
    }

    fn close_document(self) {
        self.document_view.update(|n| *n = n.wrapping_add(1));
        self.source.set(Value::Null);
        self.document_page.set(Value::Null);
        self.document_revision.set(Value::Null);
        self.removing.set(Value::Null);
    }
    fn apply_revision(self, value: &Value, show_reader: bool) {
        if let Some(documents) = value["documents"].as_array() {
            self.docs.set(documents.clone());
        }
        self.apply_conversations(value);
        if !value["revised_document"].is_null() {
            self.source.set(Value::Null);
            self.hits.set(vec![]);
            self.answer.set(String::new());
            self.answer_citations.set(vec![]);
        }
        if show_reader && let Some(page) = value.get("document_page") {
            self.document_page.set(page.clone());
            self.document_revision
                .set(value["document_revision"].clone());
            self.removing.set(Value::Null);
        }
    }
    fn revise_document(self, document: i64, action: &'static str) {
        if self.busy.get_untracked() || self.status.get_untracked()["unlocked"] != true {
            return;
        }
        let generation = self.generation.get_untracked();
        let view = self.document_view.get_untracked();
        let workspace = self.workspace();
        let show_reader = self.document_page.get_untracked()["document"]["id"] == json!(document);
        let expected = if show_reader {
            self.document_revision.get_untracked()["digest"]
                .as_str()
                .map(str::to_owned)
        } else {
            None
        };
        self.busy.set(true);
        self.error.set(String::new());
        self.message.set(String::new());
        spawn_local(async move {
            let current = || {
                self.generation.get_untracked() == generation
                    && self.document_view.get_untracked() == view
                    && self.workspace() == workspace
            };
            let result = async {
                let digest = match expected {
                    Some(digest) => digest,
                    None => {
                        let value = request(json!({"action":"document_revision","workspace":workspace,"document_id":document})).await?;
                        if !current() { return Err("Document view changed".to_string()); }
                        value["document_revision"]["digest"].as_str().ok_or("Missing document revision")?.to_owned()
                    },
                };
                if !current() { return Err("Document view changed".to_string()); }
                request(json!({"action":action,"workspace":workspace,"document_id":document,"revision":digest})).await
            }.await;
            if self.generation.get_untracked() != generation {
                return;
            }
            // A closed reader retires publication, not an already committed write.
            // Keep the current library accurate without resurrecting that dialog.
            match result {
                Ok(value) => {
                    if self.workspace() == workspace {
                        self.apply_revision(&value, current() && show_reader);
                    }
                    if current()
                        && let Some(message) = value["message"].as_str()
                    {
                        self.message.set(message.to_owned());
                    }
                }
                Err(error) if current() => {
                    // Transport/cancellation can follow a commit. Reconcile actual
                    // durable state; never promise that an error rolled it back.
                    self.hits.set(vec![]);
                    self.source.set(Value::Null);
                    self.answer.set(String::new());
                    self.answer_citations.set(vec![]);
                    let fresh =
                        request(json!({"action":"refresh_workspace","workspace":workspace})).await;
                    if current() {
                        if let Ok(value) = fresh {
                            self.apply_revision(&value, false);
                        }
                        if show_reader {
                            let page = request(json!({"action":"document","workspace":workspace,"document_id":document,"offset":0})).await;
                            if current()
                                && let Ok(value) = page
                            {
                                self.apply_revision(&value, true);
                            }
                        }
                        if current() {
                            self.error.set(format!(
                                "{error} Check the current stored revision before retrying."
                            ));
                        }
                    }
                }
                Err(_) => {}
            }
            if self.generation.get_untracked() == generation {
                self.busy.set(false);
            }
        });
    }
    fn apply_conversations(self, value: &Value) {
        if let Some(v) = value.get("conversations") {
            self.conversations.set(v.clone());
        }
        if let Some(v) = value.get("conversation_page") {
            let workspace = self.workspace().as_u64();
            self.chat_drafts.update(|drafts| {
                drafts.apply_page(workspace, v["conversation"]["id"].as_i64(), &value["saved_request"]);
            });
            self.conversation_page.set(v.clone());
        }
    }
    fn workspace(self) -> Value {
        self.status.get_untracked()["workspace"].clone()
    }
    fn conversation(self) -> Value {
        self.conversation_page.get_untracked()["conversation"]["id"].clone()
    }
    fn clear(self) {
        self.activity.clear();
        self.capture_state.set(Capture::Idle);
        self.import_progress.set(None);
        self.import_cancelled.set(false);
        self.stop_pending.set(false);
        self.close_document();
        self.clipboard_view.update(|n| *n = n.wrapping_add(1));
        self.conversations.set(Value::Null);
        self.conversation_page.set(Value::Null);
        self.docs.set(vec![]);
        self.sync_folders.set(vec![]);
        self.sync_folder_scope.set(Value::Null);
        self.sync_receipt.set(Value::Null);
        self.hits.set(vec![]);
        self.source.set(Value::Null);
        self.document_page.set(Value::Null);
        self.removing.set(Value::Null);
        self.recovery.set(String::new());
        self.registration_phrase.set(false);
        self.message.set(String::new());
        self.pending_question.set(String::new());
        self.pipeline.set(vec![]);
        self.answer.set(String::new());
        self.answer_citations.set(vec![]);
        self.answering.set(false);
        self.regenerating.set(false);
        self.regeneration_cancelled.set(false);
    }
    fn name_conversation(self, value: &Value) {
        let Some(request_id) = value["title_request"].as_u64() else { return };
        let Some(conversation) = value["conversation_page"]["conversation"]["id"].as_i64() else { return };
        let workspace = self.workspace();
        let generation = self.generation.get_untracked();
        let input = json!({"action":"generate_title","workspace":workspace,"conversation":conversation,
            "request_id":request_id,"epoch":value["epoch"]});
        spawn_local(async move {
            use loklm_ui::workflows::apply_generated_title;
            let Ok(reply) = request(input).await else { return };
            if self.generation.get_untracked() != generation || self.workspace() != workspace {
                return;
            }
            let Some(title) = reply["title"].as_str() else { return };
            self.conversations.update(|list| {
                if let Some(rows) = list.get_mut("items").and_then(Value::as_array_mut) {
                    for row in rows {
                        apply_generated_title(row, conversation, title);
                    }
                }
            });
            if self.conversation().as_i64() == Some(conversation) {
                self.conversation_page.update(|page| {
                    apply_generated_title(&mut page["conversation"], conversation, title);
                });
            }
        });
    }
    fn copy_message(self, message_id: Value, content: &str) {
        if self.status.get_untracked()["unlocked"] != true
            || content.is_empty()
            || !self.conversation_page.get_untracked()["messages"]
                .as_array()
                .is_some_and(|rows| {
                    rows.iter().any(|m| {
                        m["id"] == message_id
                            && m["role"] == "assistant"
                            && m["content"].as_str() == Some(content)
                    })
                })
        {
            return;
        }
        let generation = self.generation.get_untracked();
        let clipboard_view = self.clipboard_view.get_untracked();
        let workspace = self.workspace();
        let conversation = self.conversation();
        // Invoke during the click/keyboard activation, before any await, just
        // like ChatView.onCopyMessage. Copy raw stored text, never rendered DOM.
        let write = write_clipboard(content);
        spawn_local(async move {
            let result = match write {
                Ok(promise) => JsFuture::from(promise).await.map(|_| ()),
                Err(error) => Err(error),
            };
            // Clipboard writes already authorized by the click cannot be
            // cancelled. A late rejection must not rehydrate a retired view.
            if result.is_err()
                && self.generation.get_untracked() == generation
                && self.clipboard_view.get_untracked() == clipboard_view
                && self.workspace() == workspace
                && self.conversation() == conversation
                && self.status.get_untracked()["unlocked"] == true
                && self.conversation_page.get_untracked()["messages"]
                    .as_array()
                    .is_some_and(|rows| rows.iter().any(|m| m["id"] == message_id))
            {
                self.error
                    .set("Could not copy. Select the message to copy it manually.".into());
            }
        });
    }
    fn regenerate(self, language: String) {
        if self.busy.get_untracked() {
            return;
        }
        let german = self.status.get_untracked()["settings"]["language"] == "de";
        let snapshot = self.conversation_page.get_untracked();
        let Some(messages) = snapshot["messages"].as_array() else {
            return;
        };
        if snapshot["is_latest"] != true || messages.len() < 2 {
            return;
        }
        let user = &messages[messages.len() - 2];
        let assistant = &messages[messages.len() - 1];
        let Some(revision) = snapshot["revision"].as_str().map(str::to_owned) else {
            self.error.set(if german {
                "Der Verlauf ist zum erneuten Generieren zu lang. Gespeicherte Nachrichten bleiben unverändert."
            } else {
                "This history exceeds the bounded regeneration snapshot. Saved messages are unchanged."
            }.into());
            return;
        };
        let question = user["content"].as_str().unwrap_or("").to_string();
        if user["role"] != "user"
            || assistant["role"] != "assistant"
            || question.trim().is_empty()
            || question.len() > 4096
        {
            self.error.set(if german {
                "Die letzte Frage kann nicht erneut gesendet werden. Gespeicherte Nachrichten bleiben unverändert."
            } else {
                "Could not regenerate: the final saved turn cannot be resent. Saved messages are unchanged."
            }.into());
            return;
        }
        let workspace = self.workspace();
        let conversation = self.conversation();
        let user_id = user["id"].clone();
        let assistant_id = assistant["id"].clone();
        let count = snapshot["conversation"]["message_count"]
            .as_u64()
            .unwrap_or(0);
        let generation = self.generation.get_untracked();
        self.busy.set(true);
        self.regenerating.set(true);
        self.regeneration_cancelled.set(false);
        self.error.set(String::new());
        spawn_local(async move {
            let still_here = || {
                self.generation.get_untracked() == generation
                    && self.workspace() == workspace
                    && self.conversation() == conversation
            };
            let mut deleting = false;
            let mut answering = false;
            let result: Result<(), String> = async {
                // Original read/delete/send preflight, owned by one busy cycle.
                let fresh = request(json!({"action":"refresh_workspace","workspace":workspace})).await?;
                if !still_here() || self.regeneration_cancelled.get_untracked() { return Ok(()) }
                let page = &fresh["conversation_page"];
                if page["conversation"]["id"] != conversation
                    || page["revision"].as_str() != Some(revision.as_str())
                    || page["conversation"]["message_count"].as_u64() != Some(count)
                {
                    return Err(if german {
                        "Der Chat hat sich geändert. Bitte lade ihn vor dem erneuten Generieren neu."
                    } else {
                        "Conversation changed. Reload it before regenerating."
                    }.into());
                }
                // A failed retry must leave the interrupted assistant row intact.
                if let Some(request_id) = fresh["interrupted_request"].as_u64() {
                    self.regenerating.set(false);
                    self.run(json!({"action":"ask","workspace":workspace,"conversation":conversation,
                        "query":question,"request_id":request_id,"language":answer_language_payload(&language)}));
                    answering = true;
                    return Ok(());
                }
                deleting = true;
                let value = request(json!({"action":"delete_latest_turn","workspace":workspace,"conversation":conversation,
                    "user_message":user_id,"assistant_message":assistant_id,"revision":revision})).await?;
                if !still_here() { return Ok(()) }
                self.apply_conversations(&value);
                if self.regeneration_cancelled.get_untracked() {
                    self.chat_drafts.update(|d| d.recover(question.clone()));
                    return Ok(());
                }
                // Ask reads the stored prefix after the atomic deletion. Neither
                // the removed question nor old answer is fed back as history.
                self.regenerating.set(false);
                self.run(json!({"action":"ask","workspace":workspace,"conversation":conversation,
                    "query":question,"language":answer_language_payload(&language)}));
                answering = true;
                Ok(())
            }.await;
            if !still_here() {
                return;
            }
            if !answering {
                // Cancel may arrive just after commit, suppressing the delete
                // response. Reload durable state before deciding whether the
                // removed question belongs back in this conversation's draft.
                if (result.is_err() || self.regeneration_cancelled.get_untracked())
                    && let Ok(value) =
                        request(json!({"action":"refresh_workspace","workspace":workspace})).await
                    && still_here()
                    && value["conversation_page"]["conversation"]["id"] == conversation
                {
                    let page = &value["conversation_page"];
                    if deleting
                        && page["conversation"]["message_count"].as_u64() == count.checked_sub(2)
                        && page["messages"].as_array().is_some_and(|rows| {
                            rows.iter()
                                .all(|m| m["id"] != user_id && m["id"] != assistant_id)
                        })
                    {
                        self.chat_drafts.update(|d| d.recover(question.clone()));
                    }
                    self.apply_conversations(&value);
                }
                if !still_here() {
                    return;
                }
                if let Err(error) = result
                    && !self.regeneration_cancelled.get_untracked()
                {
                    self.error.set(if german {
                        format!("Erneutes Generieren fehlgeschlagen: {}", rejection(self, &error))
                    } else {
                        format!("Could not regenerate: {}", rejection(self, &error))
                    });
                }
                if self.regeneration_cancelled.get_untracked() {
                    self.message.set(if german {
                        "Erneutes Generieren abgebrochen."
                    } else {
                        "Regeneration cancelled."
                    }.into());
                }
                self.busy.set(false);
            }
            self.regenerating.set(false);
            self.regeneration_cancelled.set(false);
        });
    }
    fn run(self, input: Value) {
        self.run_with_citation(input, None);
    }
    fn run_with_citation(self, mut input: Value, citation: Option<(Value, Vec<String>)>) {
        let bootstrap = if input["action"] == "bootstrap" {
            let Some(attempt) = self.startup.try_update(Startup::begin).flatten() else {
                return;
            };
            Some(attempt)
        } else {
            None
        };
        let registering = input["action"] == "register";
        let library_search = input["action"] == "search";
        let importing = matches!(input["action"].as_str(), Some("import" | "import_dropped" | "retry_failed_imports"));
        if importing {
            self.message.set(String::new());
            self.import_progress.set(Some(Value::Null));
            self.import_cancelled.set(false);
        }
        let document_request = matches!(input["action"].as_str(), Some("document" | "source"));
        let requested_workspace = input["workspace"].clone();
        if document_request {
            self.document_view.update(|n| *n = n.wrapping_add(1));
        } else if matches!(
            input["action"].as_str(),
            Some(
                "select_conversation"
                    | "create_conversation"
                    | "remove_conversation"
                    | "select_workspace"
                    | "create_workspace"
                    | "search"
                    | "ask"
            )
        ) {
            self.close_document();
        }
        let document_view = self.document_view.get_untracked();
        if matches!(
            input["action"].as_str(),
            Some(
                "select_conversation"
                    | "create_conversation"
                    | "remove_conversation"
                    | "select_workspace"
                    | "create_workspace"
            )
        ) {
            // Retire pending errors at navigation start, including away/back
            // to the same conversation while a clipboard promise is pending.
            self.clipboard_view.update(|n| *n = n.wrapping_add(1));
        }
        let generation = self.generation.get_untracked();
        self.busy.set(true);
        self.error.set(String::new());
        let asking = input["action"] == "ask";
        let switch_all = input["action"] == "switch_all_providers";
        let provider_change = switch_all || input["action"] == "save_ollama_embedder";
        let indexing = provider_change || matches!(input["action"].as_str(), Some("index" | "backfill"));
        self.activity.task.set(match input["action"].as_str() {
            Some("load_model") => "load_model",
            Some("index" | "backfill") => "index",
            _ if provider_change => "save_ollama_embedder",
            _ => "",
        });
        let deleting_chat = input["action"] == "remove_conversation";
        let deleted_workspace = if input["action"] == "delete_workspace" {
            input["id"].as_u64()
        } else {
            None
        };
        if asking || deleting_chat || matches!(
            input["action"].as_str(),
            Some("select_conversation" | "create_conversation" | "select_workspace" | "create_workspace")
        )
        {
            self.chat_drafts.update(|d| d.first_send = asking && input["conversation"].is_null());
        }
        let gpu_action = matches!(
            input["action"].as_str(),
            Some("discover_gpu" | "select_gpu" | "load_model" | "unload_models")
        );
        if asking {
            let retry = input["request_id"].as_u64();
            self.chat_drafts.update(|d| {
                input["request_id"] = json!(d.begin_send(js_sys::Date::now() as u64, retry));
            });
            self.pipeline.set(vec![]);
            self.pending_question
                .set(input["query"].as_str().unwrap_or("").to_string());
            self.answer.set(String::new());
            self.answer_citations.set(vec![]);
            self.answering.set(true);
        }
        spawn_local(async move {
            let result = if bootstrap.is_some() {
                startup_view::request_startup(input).await
            } else if importing {
                request_stream(input, move |part| {
                    if self.generation.get_untracked() == generation
                        && !self.import_cancelled.get_untracked()
                        && let Ok(event) = serde_wasm_bindgen::from_value::<Value>(part)
                    {
                        self.import_progress.set(Some(event));
                    }
                }).await
            } else if indexing {
                request_stream(input, move |part| {
                    if self.generation.get_untracked() == generation
                        && let Ok(event) = serde_wasm_bindgen::from_value::<Value>(part)
                    {
                        self.activity.progress(&event);
                    }
                }).await
            } else if asking {
                input["pipeline_updates"] = json!(self.status.with_untracked(|s| s["settings"]["showPipelineSteps"] == true));
                request_stream(input, move |part| {
                    if self.generation.get_untracked() == generation
                        && self.answering.get_untracked()
                    {
                        if let Some(text) = part.as_string() {
                            self.answer.update(|s| s.push_str(&text));
                        } else if let Ok(frame) = serde_wasm_bindgen::from_value::<Value>(part)
                            && let Some(rows) = frame["pipeline"].as_array()
                        {
                            self.pipeline.set(rows.clone());
                        }
                    }
                })
                .await
            } else {
                request(input).await
            };
            if self.generation.get_untracked() != generation {
                return;
            }
            // A late bootstrap reply can arrive after a newer attempt entered
            // the workspace and started another task.
            if bootstrap.is_none() {
                self.activity.task.set("");
            }
            if indexing {
                self.activity.finish(&result, provider_change);
            }
            if importing {
                // A failed or stopped invocation may have committed earlier files.
                // Reload only the list, preserving other tabs and unsaved speech.
                if result.is_err() {
                    let refresh = request(json!({"action":"refresh_workspace","workspace":self.workspace()})).await;
                    if self.generation.get_untracked() != generation {
                        return;
                    }
                    match refresh {
                        Ok(value) => {
                            import_worker::schedule(self, &value);
                            if let Some(docs) = value["documents"].as_array() {
                                self.docs.set(docs.clone());
                            }
                        }
                        Err(reason) => self.error.set(rejection(self, &reason)),
                    }
                }
                self.import_progress.set(None);
                if self.import_cancelled.get_untracked() && result.is_err() {
                    self.busy.set(self.stop_pending.get_untracked());
                    self.message.set(if self.status.get_untracked()["settings"]["language"] == "de" {
                        "Import abgebrochen. Bereits importierte Dateien bleiben erhalten."
                    } else {
                        "Import stopped. Completed files are retained."
                    }.into());
                    return;
                }
            }
            if let Some(attempt) = bootstrap {
                // A stale read must not release a newer operation's busy flag.
                let Some(ready) = self.startup.try_update(|phase| phase.complete(attempt, &result)).flatten() else {
                    return;
                };
                if !ready {
                    self.busy.set(false);
                    return;
                }
            }
            self.busy.set(self.stop_pending.get_untracked());
            if document_request && (self.document_view.get_untracked() != document_view
                || self.workspace() != requested_workspace) {
                return;
            }
            if asking {
                if result.is_err() {
                    let question = self.pending_question.get_untracked();
                    self.chat_drafts.update(|d| d.recover_pending(question));
                } else {
                    self.chat_drafts.update(ChatDrafts::complete_pending);
                }
                self.pending_question.set(String::new());
                self.answering.set(false);
                self.pipeline.set(vec![]);
            }
            match result {
                Err(_) if citation.is_some() => {
                    self.error.set(if self.status.get_untracked()["settings"]["language"] == "de" {
                        "Zitat nicht verfügbar. Öffne die Quelle erneut, um es noch einmal zu versuchen."
                    } else {
                        "Citation unavailable. Reopen the source to retry."
                    }.into());
                }
                Err(e) => {
                    // Login feedback needs the original timer and credential codes.
                    self.error.set(if self.status.get_untracked()["unlocked"] == true {
                        rejection(self, &e)
                    } else {
                        e
                    });
                    if gpu_action {
                        // Discovery/reselection may have retired old models before
                        // failing. Refresh server state; never leave stale controls.
                        self.busy.set(true);
                        if let Ok(status) = request(json!({"action":"status"})).await
                            && self.generation.get_untracked() == generation
                        {
                            self.status.set(status);
                        }
                        if self.generation.get_untracked() == generation {
                            self.busy.set(false);
                        }
                    }
                    if asking {
                        self.answer.set(String::new());
                        self.busy.set(true);
                        if let Ok(value) = request(
                            json!({"action":"refresh_workspace","workspace":self.workspace()}),
                        )
                        .await
                            && self.generation.get_untracked() == generation
                        {
                            self.apply_conversations(&value);
                        }
                        if self.generation.get_untracked() == generation {
                            self.busy.set(false);
                        }
                    }
                }
                Ok(value) => {
                    if value.get("registered").is_some() {
                        self.status.set(value.clone());
                    }
                    if let Some(s) = value.get("status") {
                        if s["workspace"] != self.status.get_untracked()["workspace"] {
                            self.clear();
                            if value.get("conversation_page").is_none() {
                                self.chat_drafts.update(|d| d.select(s["workspace"].as_u64(), None));
                            }
                        }
                        self.status.set(s.clone());
                    }
                    if let Some(id) = deleted_workspace {
                        self.chat_drafts.update(|d| d.forget_workspace(id));
                    }
                    if let Some(id) = value["removed_conversation"].as_i64() {
                        self.chat_drafts.update(|d| d.forget_conversation(id));
                    }
                    self.apply_conversations(&value);
                    if asking {
                        self.name_conversation(&value);
                    }
                    if let Some(d) = value["documents"].as_array() {
                        self.docs.set(d.clone());
                    }
                    import_worker::schedule(self, &value);
                    if let Some(failures) = value["import_failures"].as_array() {
                        self.error.set(failures.iter().filter_map(Value::as_str).map(|failure| {
                            // Desktop prefixes the diagnostic with the source file name.
                            if let Some((name, reason)) = failure.split_once(": ") {
                                format!("{name}: {}", rejection(self, reason))
                            } else {
                                rejection(self, failure)
                            }
                        }).collect::<Vec<_>>().join("\n"));
                    }
                    if let Some(folders) = value["sync_folders"].as_array() {
                        self.sync_folders.set(folders.iter().filter_map(Value::as_str).map(str::to_owned).collect());
                    }
                    if let Some(receipt) = value.get("sync_receipt") {
                        self.sync_receipt.set(receipt.clone());
                    }
                    if let Some(scope) = value.get("sync_folder_scope") {
                        self.sync_folder_scope.set(scope.clone());
                    }
                    // Chat sources are carried by their own message. Never replace
                    // a pending Library search with the assistant's citations.
                    if library_search && self.workspace() == requested_workspace
                        && let Some(h) = value["hits"].as_array()
                    {
                        self.hits.set(h.clone());
                    }
                    if let Some(s) = value.get("source") {
                        let mut source = s.clone();
                        if let Some((hit, snippets)) = citation {
                            if !loklm_ui::pdf::same_citation(&hit, s) {
                                self.error.set(if self.status.get_untracked()["settings"]["language"] == "de" {
                                    "Die zitierte Quelle ist nicht mehr verfügbar."
                                } else {
                                    "The cited source is no longer available."
                                }.into());
                                return;
                            }
                            source["snippets"] = json!(snippets);
                        }
                        self.source.set(source);
                    }
                    if let Some(page) = value.get("document_page") {
                        self.document_page.set(page.clone());
                        self.document_revision
                            .set(value["document_revision"].clone());
                        self.removing.set(Value::Null);
                    }
                    if value.get("removed_document").is_some() {
                        self.source.set(Value::Null);
                        self.document_page.set(Value::Null);
                        self.removing.set(Value::Null);
                        self.hits.set(vec![]);
                        self.answer.set(String::new());
                        self.answer_citations.set(vec![]);
                    }
                    if let Some(r) = value["recovery"].as_str() {
                        self.registration_phrase.set(registering);
                        self.recovery.set(r.into());
                    }
                    if let Some(answer) = value["answer"].as_str() {
                        self.answer_citations
                            .set(value["citations"].as_array().cloned().unwrap_or_default());
                        self.answer.set(answer.into());
                        self.message.set(if value["mode"] == "reranker-fallback" {
                            if translation::language(self) == "de" {
                                "Neubewertung über Ollama nicht verfügbar. Die Suchreihenfolge wurde beibehalten."
                            } else {
                                "Ollama reranking was unavailable. The search order was preserved."
                            }
                        } else {
                            ""
                        }.into());
                    }
                    if value["index_stopped"] == true && !switch_all {
                        self.message.set(if translation::language(self) == "de" {
                            "Indexierung gestoppt. Fertige Abschnitte bleiben erhalten."
                        } else {
                            "Indexing stopped. Completed passages are kept."
                        }.into());
                    } else if let Some(message) = value["message"].as_str() {
                        self.message.set(message.into());
                    }
                    if let Some(error) = value["workspaceError"].as_str() {
                        self.error.set(if translation::language(self) == "de" {
                            format!("Der Start-Workspace konnte nicht geöffnet werden. {}", rejection(self, error))
                        } else {
                            format!("Could not open the startup workspace. {}", rejection(self, error))
                        });
                    }
                }
            }
        });
    }
    fn hide_for_drain(self, drain: preparation::Drain) -> bool {
        if self.drain.try_update(|current| current.begin(drain)) != Some(true) { return false; }
        self.generation.update(|n| *n += 1);
        self.clear();
        self.error.set(String::new());
        // Drop the unlocked workspace snapshot even if dispatch is delayed.
        self.status.set(json!({"registered":true,"unlocked":false,"workspaces":[]}));
        self.busy.set(true);
        true
    }
    fn lock(self) {
        if !self.hide_for_drain(preparation::Drain::Lock) { return; }
        spawn_local(async move {
            let reply = request(json!({"action":"lock"})).await;
            // A close request during lock owns the overlay until process exit.
            if self.drain.try_get_untracked() != Some(preparation::Drain::Lock) { return; }
            match reply {
                Ok(status) if status["unlocked"] == false => self.status.set(status),
                Ok(_) => self.error.set("Lock could not be confirmed.".into()),
                Err(reason) => self.error.set(rejection(self, &reason)),
            }
            self.busy.set(false);
            self.drain.update(preparation::Drain::finish_lock);
        });
    }
    fn cancel(self) {
        if self.activity.index.with_untracked(Option::is_some) && !self.activity.importing.get_untracked() {
            self.activity.stop();
            return;
        }
        if let Some(state) = self.capture_state.get_untracked().cancel() {
            self.capture_state.set(state);
            return;
        }
        if self.stop_pending.get_untracked() {
            return;
        }
        let importing = self.import_progress.with_untracked(Option::is_some);
        if importing || self.speech_active.get_untracked() {
            let cancelled = if importing { self.import_cancelled } else { self.speech_cancelled };
            if !cancelled.get_untracked() {
                cancelled.set(true);
                self.stop_pending.set(true);
                let generation = self.generation.get_untracked();
                spawn_local(async move {
                    let reply = request(json!({"action":"cancel"})).await;
                    if self.generation.get_untracked() != generation {
                        return;
                    }
                    self.stop_pending.set(false);
                    if let Err(reason) = reply {
                        cancelled.set(false);
                        self.error.set(rejection(self, &reason));
                    }
                    // Keep retry disabled until both the original request and Stop settle.
                    if !self.speech_active.get_untracked() && self.import_progress.with_untracked(Option::is_none) {
                        self.busy.set(false);
                    }
                });
            }
            return;
        }
        if self.regenerating.get_untracked() {
            // Keep the original history visible while read/delete settles. The
            // original Stop action marks preflight cancelled without sending a
            // stream cancellation before a stream exists. Atomic deletion may
            // finish; its owner then restores the removed question to the draft.
            self.regeneration_cancelled.set(true);
            self.message.set("Cancelling…".into());
            return;
        }
        self.generation.update(|n| *n += 1);
        let generation = self.generation.get_untracked();
        let workspace = self.status.get_untracked()["workspace"].as_u64();
        if self.answering.get_untracked() {
            let question = self.pending_question.get_untracked();
            self.chat_drafts.update(|d| d.recover_pending(question));
        }
        // A mutation may already have committed when cancellation arrives.
        // Retire old views immediately and reload the durable document list
        // only after the cancel request has been acknowledged.
        self.clear();
        self.busy.set(true);
        self.message.set("Cancelling…".into());
        spawn_local(async move {
            let result = request(json!({"action":"cancel"})).await;
            if self.generation.get_untracked() != generation {
                return;
            }
            self.busy.set(false);
            match result {
                Err(e) => self.error.set(rejection(self, &e)),
                Ok(_) => {
                    self.message.set("Cancelled".into());
                    self.busy.set(true);
                    if let Ok(status) = request(json!({"action":"status"})).await
                        && self.generation.get_untracked() == generation
                    {
                        if status["workspace"].as_u64() != workspace {
                            self.chat_drafts.update(|d| d.select(status["workspace"].as_u64(), None));
                        }
                        self.status.set(status);
                    }
                    if self.generation.get_untracked() != generation {
                        return;
                    }
                    self.busy.set(false);
                    if let Some(id) = self.workspace().as_u64() {
                        self.run(json!({"action":"refresh_workspace","workspace":id}));
                    }
                }
            }
        });
    }
}
fn answer_view(answer: String, citations: Vec<Value>, hits: Vec<Value>, ui: Ui) -> impl IntoView {
    let rendered = markdown::render(&answer, &citations, &hits);
    let workspace = ui.workspace();
    view! {<div class="native-markdown" inner_html=move||{
        if ui.busy.get() { rendered.html.replace("type=\"button\" class=\"citation\"", "type=\"button\" disabled class=\"citation\"") }
        else { rendered.html.clone() }
    } on:click=move|event:web_sys::MouseEvent|{
        if ui.busy.get_untracked() || ui.workspace()!=workspace { return; }
        let Some(target)=event.target().and_then(|t|t.dyn_into::<web_sys::Element>().ok()) else { return; };
        let Some(button)=target.closest("button[data-source-chunk]").ok().flatten() else { return; };
        let Some(id)=button.get_attribute("data-source-chunk").and_then(|s|s.parse::<i64>().ok()) else { return; };
        if rendered.chunk_ids.contains(&id) && let Some(hit)=hits.iter().find(|h|h["chunk_id"].as_i64()==Some(id)) {
            let snippets=loklm_ui::pdf::citation_context(&answer,&citations,&hits,id);
            ui.run_with_citation(json!({"action":"source","chunk_id":id,"workspace":workspace}),Some((hit.clone(),snippets)));
        }
    }></div>}
}
#[component]
fn App() -> impl IntoView {
    let ui = Ui {
        status: RwSignal::new(json!({"registered":true,"unlocked":false,"workspaces":[]})),
        error: RwSignal::new(String::new()),
        busy: RwSignal::new(false),
        docs: RwSignal::new(vec![]),
        sync_folders: RwSignal::new(vec![]),
        sync_receipt: RwSignal::new(Value::Null),
        sync_folder_scope: RwSignal::new(Value::Null),
        hits: RwSignal::new(vec![]),
        source: RwSignal::new(Value::Null),
        document_page: RwSignal::new(Value::Null),
        document_revision: RwSignal::new(Value::Null),
        document_view: RwSignal::new(0),
        removing: RwSignal::new(Value::Null),
        recovery: RwSignal::new(String::new()),
        registration_phrase: RwSignal::new(false),
        drain: RwSignal::new(preparation::Drain::Idle),
        generation: RwSignal::new(0),
        message: RwSignal::new(String::new()),
        answer: RwSignal::new(String::new()),
        chat_drafts: RwSignal::new(ChatDrafts::default()),
        pending_question: RwSignal::new(String::new()),
        pipeline: RwSignal::new(vec![]),
        answer_citations: RwSignal::new(vec![]),
        answering: RwSignal::new(false),
        conversations: RwSignal::new(Value::Null),
        conversation_page: RwSignal::new(Value::Null),
        regenerating: RwSignal::new(false),
        regeneration_cancelled: RwSignal::new(false),
        clipboard_view: RwSignal::new(0),
        activity: activity_panel::Activity::new(),
        import_progress: RwSignal::new(None),
        import_cancelled: RwSignal::new(false),
        stop_pending: RwSignal::new(false),
        startup: RwSignal::new(Startup::default()),
        capture_state: RwSignal::new(Capture::Idle),
        speech_active: RwSignal::new(false),
        speech_cancelled: RwSignal::new(false),
    };
    let name = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let confirmation = RwSignal::new(String::new());
    let recovery_lang = RwSignal::new("en".to_string());
    let recovering = RwSignal::new(false);
    // useT falls back to English until the independent settings read resolves.
    let login_de = RwSignal::new(false);
    Effect::new(move |_| recovery_lang.set(if login_de.get() {"de"} else {"en"}.to_owned()));
    startup_view::load_language(ui, login_de);
    preparation::listen(ui);
    let de = move || login_de.get();
    let registered = move || ui.status.with(|s| s["registered"] == true);
    let convert_legacy = RwSignal::new(false);

    Effect::new(move |_| {
        let language = if ui.status.get()["unlocked"] == true {
            name.set(String::new());
            if ui.registration_phrase.get() {
                if de() { "de" } else { "en" }
            } else {
                let language = translation::language(ui);
                login_de.set(language == "de");
                language
            }
        } else {
            ui.chat_drafts.set(ChatDrafts::default());
            if de() { "de" } else { "en" }
        };
        if let Some(root) = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.document_element())
        {
            let _ = root.set_attribute("lang", language);
        }
    });
    import_worker::listen(ui);
    ui.run(json!({"action":"bootstrap"}));
    // Poll lock state, background preparation and the bundled stand-in. Responses cannot re-open the view
    // after an explicit lock; epochs/generation retire all outstanding UI work.
    gloo_timers::callback::Interval::new(2000, move || {
        if !ui.busy.get_untracked() && ui.status.get_untracked()["unlocked"] == true {
            let generation = ui.generation.get_untracked();
            spawn_local(async move {
                let status = request(json!({"action":"status"})).await;
                if generation != ui.generation.get_untracked() {
                    return;
                }
                ui.activity.status_failed.set(status.is_err());
                let Ok(s) = status else {return};
                if s["unlocked"] != true {
                    ui.generation.update(|n| *n += 1);
                    ui.clear();
                    recovering.set(false);
                    ui.status.set(s);
                } else if ui.status.with_untracked(|old| {
                    !ui.busy.get_untracked() && old["epoch"] == s["epoch"] && old["workspace"] == s["workspace"]
                        && (old["gpu"]["warming"] == true || (s["gpu"]["warming"] != true
                            && (old["ollamaLlm"]["fallback"] == true || s["ollamaLlm"]["fallback"] == true)))
                        && MODEL_STATUS.iter().any(|key| old[*key] != s[*key])
                }) {
                    ui.status.update(|status| {
                        for key in MODEL_STATUS {
                            status[key] = s[key].clone();
                        }
                    });
                }
            });
        }
    })
    .forget();
    let sync_pending = RwSignal::new(false);
    // A connected workspace checks notification handles only. The desktop
    // keeps full fallback scans on a ten-second cadence.
    gloo_timers::callback::Interval::new(500, move || {
        let workspace = ui.workspace();
        if ui.busy.get_untracked()
            || sync_pending.get_untracked()
            || ui.sync_folders.get_untracked().is_empty()
            || !ui.sync_folder_scope.get_untracked().is_null()
            || workspace.is_null()
        {
            return;
        }
        let generation = ui.generation.get_untracked();
        sync_pending.set(true);
        spawn_local(async move {
            let response = request(json!({"action":"poll_sync_folders","workspace":workspace})).await;
            sync_pending.set(false);
            if generation != ui.generation.get_untracked() || workspace != ui.workspace()
                || ui.busy.get_untracked()
            {
                return;
            }
            if let Ok(value) = response
                && let Some(documents) = value["documents"].as_array()
            {
                ui.docs.set(documents.clone());
                ui.sync_receipt.set(value["sync_receipt"].clone());
            }
        });
    })
    .forget();
    let login_wait = RwSignal::new(0_u64);
    let login_deadline = RwSignal::new(0.0);
    Effect::new(move |_| {
        if let Some(ms) = login_cooldown::retry_ms(&ui.error.get()) {
            ui.error.set(String::new());
            login_deadline.set(js_sys::Date::now() + ms as f64);
            login_wait.set(ms);
        }
    });
    // Derive each tick from the deadline so throttled timers catch up.
    // The desktop checks its own monotonic clock on every request.
    Effect::new(move |_| {
        let ms = login_wait.get();
        if ms > 0 {
            let end = login_deadline.get_untracked();
            gloo_timers::callback::Timeout::new(ms.min(1000) as u32, move || {
                login_wait.set((end - js_sys::Date::now()).ceil() as u64);
            }).forget();
        }
    });
    let ready = Memo::new(move |_| {
        if registered() {
            password.with(|pw| login_cooldown::can_submit(pw, ui.busy.get(), login_wait.get()))
        } else {
            !ui.busy.get() && name.with(|n| {
                password.with(|pw| confirmation.with(|c| reset::registration_ready(n, pw, c)))
            })
        }
    });
    let authenticate = move || {
        if !ready.get_untracked() { return; }
        let secret = password.get_untracked();
        password.set(String::new());
        confirmation.set(String::new());
        if ui.status.get_untracked()["registered"] == true {
            ui.run(json!({"action":"unlock","password":secret}));
        } else {
            ui.run(json!({"action":"register","name":name.get_untracked(),"password":secret,
                "language":if login_de.get_untracked(){"de"}else{"en"}, "recovery_lang":recovery_lang.get_untracked()}));
        }
    };
    view! {
        <Show when=move||ui.drain.get()==preparation::Drain::Idle
            fallback=move||view!{<preparation::Overlay ui=ui german=login_de/>}>
        <Show when=move||ui.startup.with(Startup::ready)
            fallback=move||view!{<startup_view::Pending ui=ui german=login_de/>}>
        <Show when=move||ui.status.get()["unlocked"]==true fallback=move||view!{
            <main class="auth-card auth-card--compact native-auth" on:focusin=reset::reveal_control>
                <div class="auth-avatar"><span class="auth-avatar__letter">"L"</span></div>

                <Show when=move||recovering.get()>
                    <reset::ResetForm ui=ui recovering=recovering german=login_de/>
                </Show>
                <Show when=move||!recovering.get()>
                    <button class="login-language" type="button" on:click=move|_|login_de.update(|v|*v = !*v)>
                        {move||if de(){"English"}else{"Deutsch"}}
                    </button>
                <Show when=move||!registered()>
                    <p class="onboarding-step">{move||if de(){"1 / 5 · Sprache und Konto"}else{"1 / 5 · Language and account"}}</p>

                </Show>
                <h1>{move||match (registered(), de()) {
                    (true,true) => "Workspace entsperren",
                    (true,false) => "Unlock your workspace",
                    (false,true) => "Konto anlegen",
                    (false,false) => "Create account",
                }}</h1>
                <Show when=move||ui.status.with(|s|s["archived"]==true)>
                    <div class="archive-notice">
                        <span role="status">{move||if de(){"Dein bisheriges Konto wurde aufbewahrt."}else{"Your previous account has been saved."}}</span>
                        <button on:click=move|_|ui.run(json!({"action":"open_archive_folder"}))>{move||if de(){"Ordner öffnen"}else{"Open folder"}}</button>
                    </div>
                </Show>
                <p class="muted">{move||if registered(){onboarding::existing_date(ui,de())}else if de(){"Diese Vorschau verwendet einen eigenen verschlüsselten Tresor. Deine bisherigen LokLM-Daten bleiben in der ursprünglichen App.".to_owned()}else{"This preview uses a separate encrypted vault. Your existing LokLM data stays in the original application.".to_owned()}}</p>
                <Show when=move||ui.status.get()["registered"]!=true>
                    <label for="name">{move||if de(){"Anzeigename"}else{"Display name"}}</label><input id="name" prop:value=move||name.get() on:input=move|e|name.set(event_target_value(&e))/>
                    <small>{move||if de(){"3–32 Zeichen."}else{"3–32 characters."}}</small>
                </Show>
                <label for="password">{move||if de(){"Passwort"}else{"Password"}}</label>
                <input id="password" type="password" disabled=move||ui.busy.get()
                    on:keydown=move|event|{
                        if event.key()=="Enter" && !event.is_composing() && event.key_code()!=229
                            && ui.status.with_untracked(|s|s["registered"]==true)
                        {
                            event.prevent_default();
                            if !event.repeat() { authenticate(); }
                        }
                    }
                    autocomplete=move||if ui.status.get()["registered"]==true{"current-password"}else{"new-password"} prop:value=move||password.get() on:input=move|e|password.set(event_target_value(&e))/>
                <Show when=move||ui.status.get()["registered"]==false>
                    <div class="password-rules" role="status">
                        <span class:met=move||password.with(|p|p.chars().count()>=10 && p.len()<=4096)>
                            {move||if password.with(|p|p.len()>4096){if de(){"Passwort zu lang"}else{"Password too long"}}else if de(){"Mindestens 10 Zeichen"}else{"At least 10 characters"}}</span>
                        <span class:met=move||password.with(|p|reset::recovery::password_classes(p).iter().filter(|&&b|b).count()>=3)>
                            {move||if de(){"3 von 4 Gruppen"}else{"3 of 4 groups"}}</span>
                        <div>{(0..4).map(|i|view!{<span class:met=move||password.with(|p|reset::recovery::password_classes(p)[i])>
                            {move||if de(){["Großbuchstaben","Kleinbuchstaben","Zahlen","Symbole"][i]}else{["Uppercase","Lowercase","Numbers","Symbols"][i]}}</span>}).collect_view()}</div>
                    </div>
                    <label for="register-confirm">{move||if de(){"Passwort wiederholen"}else{"Repeat password"}}</label>
                    <input id="register-confirm" type="password" autocomplete="new-password" prop:value=move||confirmation.get()
                        on:input=move|e|confirmation.set(event_target_value(&e))/>
                    <small role="status">{move||if confirmation.with(|c|!c.is_empty() && password.with(|pw|pw!=c)) {
                        if de(){"Passwörter stimmen nicht überein."}else{"Passwords do not match."}
                    } else {""}}</small>
                    <label for="recovery-language">{move||if de(){"Sprache der Wiederherstellungswörter"}else{"Recovery phrase language"}}</label>
                    <select id="recovery-language" prop:value=move||recovery_lang.get() on:change=move|e|recovery_lang.set(event_target_value(&e))>
                        <option value="de">"Deutsch"</option><option value="en">"English"</option>
                    </select>
                </Show>
                <Show when=move || { login_wait.get() != 0 || !ui.error.get().is_empty() }>
                    <div class="error" role="alert">{move||ui.error.with(|error|
                        login_cooldown::feedback(error, login_wait.get(), de())
                    )}</div>
                </Show>
                <Show when=move||!ui.message.get().is_empty()><p role="status">{move||loklm_ui::errors::localize(&ui.message.get(),de())}</p></Show>
                <button class="primary" disabled=move||!ready.get() on:click=move|_|authenticate()>{move||match (registered(),de(),ui.busy.get()) {
                    (true,true,true) => "Entsperre …",
                    (true,true,false) => "Entsperren",
                    (false,true,true) => "Konto wird angelegt …",
                    (false,true,false) => "Verschlüsselten Tresor erstellen",
                    (_,false,true) => "Opening…",
                    (true,false,false) => "Unlock",
                    (false,false,false) => "Create encrypted vault",
                }}</button>
                <Show when=move||ui.status.get()["registered"]==false>
                    <details>
                    <summary>{move||if de(){"Bestehendes Konto importieren"}else{"Import an existing account"}}</summary>
                    <p class="muted">{move||if de(){"Schließe die ursprüngliche App und gib oben das Kontopasswort ein. Bewahre loklm.vault (bis 32 MiB) neben dem vollständigen Ordner workspaces auf. Verknüpfte Quelldateien und der LanceDB-Arbeitsordner bleiben am ursprünglichen Speicherort. Erstelle nach dem Öffnen die semantische Suche in den Einstellungen neu."}else{"Close the original app and enter the account password above. Keep loklm.vault (up to 32 MiB) beside its complete workspaces folder. Linked source files and the LanceDB work folder stay in the original location. Rebuild semantic search in Settings after opening a copied workspace."}}</p>
                    <label><input type="checkbox" prop:checked=move||convert_legacy.get()
                        on:change=move|event|convert_legacy.set(event_target_checked(&event))/>
                        {move||if de(){"Umwandlung von v4 oder v5 für diese Kopie erlauben. V4 startet ohne Workspaces. V5 behält das Verzeichnis der Workspaces. PGlite-Tabellen und Einstellungen werden nicht übernommen. Die Kopie enthält ein Archiv des verschlüsselten Originals und der vorhandenen Sicherung."}else{"Allow v4 or v5 conversion for this copy. V4 starts with no workspaces. V5 keeps its workspace manifest. Neither imports PGlite tables or settings. The encrypted original and any backup are archived in the copy."}}
                    </label>
                    <button disabled=move||ui.busy.get()||password.get().is_empty() on:click=move|_|{
                        let secret=password.get_untracked();
                        password.set(String::new());
                        confirmation.set(String::new());
                        let convert = convert_legacy.get_untracked();
                        convert_legacy.set(false);
                        ui.run(json!({"action":"import_account","password":secret,"convert_legacy":convert}));
                    }>{move||if de(){"Bestehendes LokLM-Konto kopieren"}else{"Copy existing LokLM account"}}</button>
                    </details>
                </Show>
                    <details>
                        <summary>{move||if de(){"Daten aus einem älteren Tresor exportieren"}else{"Export data from an older vault"}}</summary>
                        <p class="muted">{move||if de(){"Nur für Tresore im Format v4. Gib oben das Passwort des alten Tresors ein und wähle beim Export die Tresordatei aus. Die Kopie wird als unverschlüsselte TAR-Datei gespeichert."}else{"For v4 vaults only. Enter the old vault password above and select the vault file when exporting. The copy is saved as an unencrypted TAR file."}}</p>
                        <button disabled=move||ui.busy.get()||password.get().is_empty() on:click=move|_|{
                            let secret=password.get_untracked();
                            password.set(String::new());
                            confirmation.set(String::new());
                            ui.run(json!({"action":"export_legacy_archive","password":secret}));
                        }>{move||if de(){"Unverschlüsselte Kopie exportieren"}else{"Export unencrypted copy"}}</button>
                    </details>
                <Show when=move||ui.status.get()["registered"]==true>
                    <button disabled=move||ui.busy.get() on:click=move|_|{
                        if ui.busy.get_untracked() { return; }
                        password.set(String::new());
                        ui.error.set(String::new());
                        ui.message.set(String::new());
                        recovering.set(true);
                    }>{move||if de(){"Mit gespeicherter Phrase wiederherstellen"}else{"Recover with saved phrase"}}</button>
                    <onboarding::Existing ui=ui german=login_de password=password/>
                </Show>
                </Show>
            </main>
        }>
            <Show when=move||(recovering.get() || ui.registration_phrase.get()) && !ui.recovery.get().is_empty()
                fallback=move||view!{<preparation::Workspace ui=ui/>}>
                <reset::ReplacementPhrase ui=ui recovering=recovering german=login_de/>
            </Show>

        </Show>
        </Show>
        </Show>
    }
}
fn main() {
    leptos::mount::mount_to_body(App);
}
