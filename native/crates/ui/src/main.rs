use leptos::prelude::*;
use loklm_ui::markdown;
use serde::Serialize;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
mod calendar;
mod library_tree;
mod notes;
mod organizer_dates;
mod quiz;
mod reader;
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
    generation: RwSignal<u64>,
    message: RwSignal<String>,
    answer: RwSignal<String>,
    pending_question: RwSignal<String>,
    answer_citations: RwSignal<Vec<Value>>,
    answering: RwSignal<bool>,
    conversations: RwSignal<Value>,
    conversation_page: RwSignal<Value>,
    regenerating: RwSignal<bool>,
    regeneration_cancelled: RwSignal<bool>,
    clipboard_view: RwSignal<u64>,
    speech_active: RwSignal<bool>,
    speech_cancelled: RwSignal<bool>,
}
impl Ui {
    fn close_document(self) {
        self.document_view.update(|n| *n = n.wrapping_add(1));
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
        self.message.set(String::new());
        self.pending_question.set(String::new());
        self.answer.set(String::new());
        self.answer_citations.set(vec![]);
        self.answering.set(false);
        self.regenerating.set(false);
        self.regeneration_cancelled.set(false);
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
    fn regenerate(self, draft: RwSignal<String>, language: String) {
        if self.busy.get_untracked() {
            return;
        }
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
            self.error.set("This history exceeds the bounded regeneration snapshot. Saved messages are unchanged.".into());
            return;
        };
        let question = user["content"].as_str().unwrap_or("").to_string();
        if user["role"] != "user"
            || assistant["role"] != "assistant"
            || question.trim().is_empty()
            || question.len() > 4096
        {
            self.error.set("Could not regenerate: the final saved turn cannot be resent. Saved messages are unchanged.".into());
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
                    return Err("Conversation changed; reload it before regenerating".into());
                }
                deleting = true;
                let value = request(json!({"action":"delete_latest_turn","workspace":workspace,"conversation":conversation,
                    "user_message":user_id,"assistant_message":assistant_id,"revision":revision})).await?;
                if !still_here() { return Ok(()) }
                self.apply_conversations(&value);
                if self.regeneration_cancelled.get_untracked() {
                    draft.set(question.clone());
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
                        && self.regeneration_cancelled.get_untracked()
                        && page["conversation"]["message_count"].as_u64() == count.checked_sub(2)
                        && page["messages"].as_array().is_some_and(|rows| {
                            rows.iter()
                                .all(|m| m["id"] != user_id && m["id"] != assistant_id)
                        })
                    {
                        draft.set(question.clone());
                    }
                    self.apply_conversations(&value);
                }
                if !still_here() {
                    return;
                }
                if let Err(error) = result
                    && !self.regeneration_cancelled.get_untracked()
                {
                    self.error.set(format!("Could not regenerate: {error}"));
                }
                if self.regeneration_cancelled.get_untracked() {
                    self.message.set("Regeneration cancelled.".into());
                }
                self.busy.set(false);
            }
            self.regenerating.set(false);
            self.regeneration_cancelled.set(false);
        });
    }
    fn run(self, input: Value) {
        let library_search = input["action"] == "search";
        if matches!(input["action"].as_str(), Some("import" | "import_dropped" | "retry_failed_imports")) {
            self.message.set(String::new());
        }
        let document_request = matches!(input["action"].as_str(), Some("document" | "source"));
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
        let gpu_action = matches!(
            input["action"].as_str(),
            Some("discover_gpu" | "select_gpu" | "load_model" | "unload_models")
        );
        if asking {
            self.pending_question
                .set(input["query"].as_str().unwrap_or("").to_string());
            self.answer.set(String::new());
            self.answer_citations.set(vec![]);
            self.hits.set(vec![]);
            self.source.set(Value::Null);
            self.document_page.set(Value::Null);
            self.answering.set(true);
        }
        spawn_local(async move {
            let result = if asking {
                request_stream(input, move |part| {
                    if self.generation.get_untracked() == generation
                        && self.answering.get_untracked()
                        && let Some(part) = part.as_string()
                    {
                        self.answer.update(|s| s.push_str(&part));
                    }
                })
                .await
            } else {
                request(input).await
            };
            if self.generation.get_untracked() != generation {
                return;
            }
            self.busy.set(false);
            if document_request && self.document_view.get_untracked() != document_view {
                return;
            }
            if asking {
                self.pending_question.set(String::new());
                self.answering.set(false);
            }
            match result {
                Err(e) => {
                    self.error.set(e);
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
                        }
                        self.status.set(s.clone());
                    }
                    self.apply_conversations(&value);
                    if let Some(d) = value["documents"].as_array() {
                        self.docs.set(d.clone());
                    }
                    if let Some(failures) = value["import_failures"].as_array() {
                        self.error.set(failures.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("\n"));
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
                    if let Some(h) = value["hits"].as_array() {
                        self.hits.set(h.clone());
                        self.source.set(Value::Null);
                        self.document_page.set(Value::Null);
                        if !library_search {
                            self.message.set(
                                if h.is_empty() {
                                    "No matching sources. Try another word."
                                } else {
                                    "Matching source passages — open a citation to verify."
                                }
                                .into(),
                            );
                        }
                    }
                    if let Some(s) = value.get("source") {
                        self.source.set(s.clone());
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
                            "Answer — verify any claims against the linked sources."
                        }.into());
                    }
                    if let Some(message) = value["message"].as_str() {
                        self.message.set(message.into());
                    }
                    if let Some(error) = value["workspaceError"].as_str() {
                        self.error.set(format!("Could not open the startup workspace: {error}"));
                    }
                }
            }
        });
    }
    fn lock(self) {
        self.generation.update(|n| *n += 1);
        self.clear();
        self.status.update(|s| {
            s["unlocked"] = json!(false);
            s["gpu"] = Value::Null;
            s["models"] = json!({"generator":false,"embedding":false,"reranker":false});
        });
        self.busy.set(false);
        self.run(json!({"action":"lock"}));
    }
    fn cancel(self) {
        if self.speech_active.get_untracked() {
            if !self.speech_cancelled.get_untracked() {
                self.speech_cancelled.set(true);
                let generation = self.generation.get_untracked();
                spawn_local(async move {
                    if let Err(reason) = request(json!({"action":"cancel"})).await
                        && self.generation.get_untracked() == generation
                        && self.speech_active.get_untracked()
                    {
                        self.speech_cancelled.set(false);
                        self.error.set(reason);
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
                Err(e) => self.error.set(e),
                Ok(_) => {
                    self.message.set("Cancelled".into());
                    self.busy.set(true);
                    if let Ok(status) = request(json!({"action":"status"})).await
                        && self.generation.get_untracked() == generation
                    {
                        self.status.set(status);
                    }
                    if self.generation.get_untracked() != generation {
                        return;
                    }
                    self.busy.set(false);
                    if let Some(id) = workspace {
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
        if rendered.chunk_ids.contains(&id) { ui.run(json!({"action":"source","chunk_id":id,"workspace":workspace})); }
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
        generation: RwSignal::new(0),
        message: RwSignal::new(String::new()),
        answer: RwSignal::new(String::new()),
        pending_question: RwSignal::new(String::new()),
        answer_citations: RwSignal::new(vec![]),
        answering: RwSignal::new(false),
        conversations: RwSignal::new(Value::Null),
        conversation_page: RwSignal::new(Value::Null),
        regenerating: RwSignal::new(false),
        regeneration_cancelled: RwSignal::new(false),
        clipboard_view: RwSignal::new(0),
        speech_active: RwSignal::new(false),
        speech_cancelled: RwSignal::new(false),
    };
    let name = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let recovering = RwSignal::new(false);
    let phrase = RwSignal::new(String::new());
    Effect::new(move |_| {
        let language = if ui.status.get()["unlocked"] == true {
            translation::language(ui)
        } else {
            "en"
        };
        if let Some(root) = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.document_element())
        {
            let _ = root.set_attribute("lang", language);
        }
    });
    ui.run(json!({"action":"status"}));
    // Poll only lock state. Responses cannot re-open the view after an explicit
    // lock; epochs/generation retire all outstanding UI work.
    gloo_timers::callback::Interval::new(2000, move || {
        if !ui.busy.get_untracked() && ui.status.get_untracked()["unlocked"] == true {
            let generation = ui.generation.get_untracked();
            spawn_local(async move {
                if let Ok(s) = request(json!({"action":"status"})).await
                    && generation == ui.generation.get_untracked()
                    && s["unlocked"] != true
                {
                    ui.generation.update(|n| *n += 1);
                    ui.clear();
                    ui.status.set(s);
                }
            });
        }
    })
    .forget();
    let sync_pending = RwSignal::new(false);
    gloo_timers::callback::Interval::new(10000, move || {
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
    let authenticate = move |_| {
        let secret = password.get_untracked();
        password.set(String::new());
        if recovering.get_untracked() {
            let words = phrase.get_untracked();
            phrase.set(String::new());
            recovering.set(false);
            ui.run(json!({"action":"recover","phrase":words,"password":secret}));
        } else if ui.status.get_untracked()["registered"] == true {
            ui.run(json!({"action":"unlock","password":secret}));
        } else {
            ui.run(json!({"action":"register","name":name.get_untracked(),"password":secret}));
        }
    };
    view! {
        <Show when=move||ui.status.get()["unlocked"]==true fallback=move||view!{
            <main class="auth-card auth-card--compact native-auth">
                <div class="auth-avatar"><span class="auth-avatar__letter">"L"</span></div>

                <h1>{move||if ui.status.get()["registered"]==true{"Unlock your workspace"}else{"Your knowledge, kept local"}}</h1>
                <p class="muted">"This preview uses a separate encrypted vault. Your existing LokLM data stays in the original application."</p>
                <Show when=move||ui.status.get()["registered"]!=true>
                    <label for="name">"Display name"</label><input id="name" prop:value=move||name.get() on:input=move|e|name.set(event_target_value(&e))/>
                </Show>
                <Show when=move||recovering.get()><label for="recovery">"Recovery phrase"</label><input id="recovery" type="password" autocomplete="off" prop:value=move||phrase.get() on:input=move|e|phrase.set(event_target_value(&e))/></Show>
                <label for="password">{move||if recovering.get(){"New password"}else{"Password"}}</label><input id="password" type="password" autocomplete="current-password" prop:value=move||password.get() on:input=move|e|password.set(event_target_value(&e))/>
                <p class="muted">"At least 10 characters; include 3 of uppercase, lowercase, numbers and symbols."</p>
                <Show when=move||!ui.error.get().is_empty()><div class="error" role="alert">{move||ui.error.get()}</div></Show>
                <Show when=move||!ui.message.get().is_empty()><p role="status">{move||ui.message.get()}</p></Show>
                <button class="primary" disabled=move||ui.busy.get() on:click=authenticate>{move||if ui.busy.get(){"Opening…"}else if recovering.get(){"Reset password"}else if ui.status.get()["registered"]==true{"Unlock"}else{"Create encrypted vault"}}</button>
                <Show when=move||ui.status.get()["registered"]==false>
                    <p class="muted">"To copy an existing account, close the original LokLM app and enter that account’s password above."</p>
                    <button disabled=move||ui.busy.get()||password.get().is_empty() on:click=move|_|{
                        let secret=password.get_untracked();
                        password.set(String::new());
                        ui.run(json!({"action":"import_account","password":secret}));
                    }>"Copy existing LokLM account"</button>
                </Show>
                <Show when=move||!recovering.get()>
                    <details>
                        <summary>"Export v4 data"</summary>
                        <p class="muted">"Enter the v4 vault password above. Export saves the original PGlite data as an unencrypted tar file."</p>
                        <button disabled=move||ui.busy.get()||password.get().is_empty() on:click=move|_|{
                            let secret=password.get_untracked();
                            password.set(String::new());
                            ui.run(json!({"action":"export_legacy_archive","password":secret}));
                        }>"Export v4 archive"</button>
                    </details>
                </Show>
                <Show when=move||ui.status.get()["registered"]==true><button on:click=move|_|{recovering.update(|v|*v = !*v);password.set(String::new());phrase.set(String::new());}>{move||if recovering.get(){"Back to unlock"}else{"Recover with saved phrase"}}</button></Show>
            </main>
        }>
            <views::Desktop ui=ui/>

        </Show>
    }
}
fn main() {
    leptos::mount::mount_to_body(App);
}
