use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use wasm_bindgen::JsCast;

#[wasm_bindgen]
unsafe extern "C" {
    #[wasm_bindgen(js_namespace=Intl, js_name=Segmenter)]
    type SentenceSegmenter;
    #[wasm_bindgen(constructor, js_namespace=Intl, js_class=Segmenter, catch)]
    fn new(locale: &JsValue, options: &JsValue) -> Result<SentenceSegmenter, JsValue>;
    #[wasm_bindgen(method, js_name=resolvedOptions)]
    fn resolved_options(this: &SentenceSegmenter) -> JsValue;
}
fn sentence_locale() -> Result<String, String> {
    let options = js_sys::Object::new();
    js_sys::Reflect::set(&options, &"granularity".into(), &"sentence".into())
        .map_err(|_| "Sentence settings unavailable")?;
    let segmenter = SentenceSegmenter::new(&JsValue::UNDEFINED, &options)
        .map_err(|_| "Sentence segmentation unavailable")?;
    js_sys::Reflect::get(&segmenter.resolved_options(), &"locale".into())
        .ok()
        .and_then(|v| v.as_string())
        .ok_or_else(|| "Sentence locale unavailable".into())
}

/// Original translation/chat/settings strings for the two UI languages. The
/// language is the original `basic.language`; other native views stay English.
pub struct Text {
    pub title: &'static str,
    pub subtitle: &'static str,
    pub no_model: &'static str,
    pub tab_text: &'static str,
    pub tab_document: &'static str,
    pub pick_workspace: &'static str,
    pub select_workspace: &'static str,
    pub pick_document: &'static str,
    pub choose_document: &'static str,
    pub no_documents: &'static str,
    pub loading_doc: &'static str,
    pub refresh_documents: &'static str,
    pub target_short: &'static str,
    pub target_aria: &'static str,
    pub translate: &'static str,
    pub translating: &'static str,
    pub stop: &'static str,
    pub stopping: &'static str,
    pub progress: &'static str,
    pub source_label: &'static str,
    pub source_placeholder: &'static str,
    pub detected: &'static str,
    pub target_label: &'static str,
    pub output_empty: &'static str,
    pub meta: &'static str,
    pub save_to_workspace: &'static str,
    pub saving: &'static str,
    pub save_another: &'static str,
    pub saved_as: &'static str,
    pub stopped: &'static str,
    pub copy_failed: &'static str,
    pub retry_languages: &'static str,
    pub close: &'static str,
    pub copy: &'static str,
    pub copy_translation: &'static str,
    pub copied: &'static str,
    pub save_uncertain: &'static str,
    pub action_translate: &'static str,
    pub panel_title: &'static str,
    pub panel_busy_hint: &'static str,
    pub panel_close: &'static str,
    pub panel_no_model: &'static str,
    pub settings_title: &'static str,
    pub settings_sub: &'static str,
    pub settings_status: &'static str,
    pub state_ready: &'static str,
    pub state_not_loaded: &'static str,
    pub settings_not_loaded_hint: &'static str,
    pub settings_usage_hint: &'static str,
}
pub const EN: Text = Text {
    title: "Translation",
    subtitle: "Translate with your selected language model. The bundled model runs entirely on your device.",
    no_model: "No language model is loaded. Load the generation model in Settings to translate.",
    tab_text: "Text",
    tab_document: "Document",
    pick_workspace: "Workspace",
    select_workspace: "Select workspace",
    pick_document: "Choose a document…",
    choose_document: "Choose a document…",
    no_documents: "No documents",
    loading_doc: "Loading document…",
    refresh_documents: "Refresh documents",
    target_short: "Translate to",
    target_aria: "Target language",
    translate: "Translate",
    translating: "Translating…",
    stop: "Stop",
    stopping: "Stopping…",
    progress: "{n} of {total} sections translated",
    source_label: "Source text",
    source_placeholder: "Type or paste text to translate…",
    detected: "Detected: {lang}",
    target_label: "Translation ({lang})",
    output_empty: "The translation appears here.",
    meta: "{s} s · {n} sentences",
    save_to_workspace: "Save to workspace",
    saving: "Saving…",
    save_another: "Save another copy",
    saved_as: "Saved as “{title}”",
    stopped: "Translation stopped. Your source text is still here.",
    copy_failed: "Could not copy. Select the translation to copy it manually.",
    retry_languages: "Retry languages",
    close: "Close",
    copy: "Copy",
    copy_translation: "Copy translation",
    copied: "Copied",
    save_uncertain: "Saving was interrupted. Check Library: the document may already be saved. Saving again creates another copy.",
    action_translate: "Translate",
    panel_title: "Translate",
    panel_busy_hint: "Uses your selected language model. Long texts are translated in sections.",
    panel_close: "Close translation",
    panel_no_model: "No language model is loaded. Load the generation model in Settings.",
    settings_title: "Translation",
    settings_sub: "Translation with your selected language model. Quality varies by language.",
    settings_status: "Status",
    state_ready: "Ready",
    state_not_loaded: "Not loaded",
    settings_not_loaded_hint: "No language model is loaded. Load the generation model under System to translate.",
    settings_usage_hint: "Use the translate button under an answer in the chat to translate it.",
};
pub const DE: Text = Text {
    title: "Übersetzung",
    subtitle: "Übersetze mit deinem ausgewählten Sprachmodell. Das integrierte Modell läuft vollständig auf deinem Gerät.",
    no_model: "Kein Sprachmodell geladen. Lade das Generierungsmodell in den Einstellungen, um zu übersetzen.",
    tab_text: "Text",
    tab_document: "Dokument",
    pick_workspace: "Workspace",
    select_workspace: "Workspace wählen",
    pick_document: "Dokument wählen…",
    choose_document: "Dokument wählen…",
    no_documents: "Keine Dokumente",
    loading_doc: "Dokument wird geladen…",
    refresh_documents: "Dokumente aktualisieren",
    target_short: "Übersetzen nach",
    target_aria: "Zielsprache",
    translate: "Übersetzen",
    translating: "Übersetzt…",
    stop: "Stoppen",
    stopping: "Wird gestoppt…",
    progress: "{n} von {total} Abschnitten übersetzt",
    source_label: "Ausgangstext",
    source_placeholder: "Text zum Übersetzen eingeben oder einfügen…",
    detected: "Erkannt: {lang}",
    target_label: "Übersetzung ({lang})",
    output_empty: "Die Übersetzung erscheint hier.",
    meta: "{s} s · {n} Sätze",
    save_to_workspace: "In Workspace speichern",
    saving: "Wird gespeichert…",
    save_another: "Weitere Kopie speichern",
    saved_as: "Gespeichert als „{title}“",
    stopped: "Übersetzung gestoppt. Dein Ausgangstext bleibt erhalten.",
    copy_failed: "Kopieren fehlgeschlagen. Markiere die Übersetzung, um sie manuell zu kopieren.",
    retry_languages: "Sprachen erneut laden",
    close: "Schließen",
    copy: "Kopieren",
    copy_translation: "Übersetzung kopieren",
    copied: "Kopiert",
    save_uncertain: "Das Speichern wurde unterbrochen. Prüfe die Bibliothek: Das Dokument ist möglicherweise schon gespeichert. Erneutes Speichern erstellt eine weitere Kopie.",
    action_translate: "Übersetzen",
    panel_title: "Übersetzen",
    panel_busy_hint: "Verwendet dein ausgewähltes Sprachmodell. Lange Texte werden abschnittsweise übersetzt.",
    panel_close: "Übersetzung schließen",
    panel_no_model: "Kein Sprachmodell geladen. Lade das Generierungsmodell in den Einstellungen.",
    settings_title: "Übersetzung",
    settings_sub: "Übersetzung mit deinem ausgewählten Sprachmodell. Die Qualität variiert je nach Sprache.",
    settings_status: "Status",
    state_ready: "Bereit",
    state_not_loaded: "Nicht geladen",
    settings_not_loaded_hint: "Kein Sprachmodell geladen. Lade das Generierungsmodell unter System, um zu übersetzen.",
    settings_usage_hint: "Antworten lassen sich im Chat über den Übersetzen-Button unter der Antwort übersetzen.",
};
/// Original `basic.language`; the native status carries it in `settings`.
pub fn language(ui: Ui) -> &'static str {
    if ui.status.get()["settings"]["language"] == "de" {
        "de"
    } else {
        "en"
    }
}
pub fn text(ui: Ui) -> &'static Text {
    if language(ui) == "de" { &DE } else { &EN }
}

#[derive(Clone)]
struct Editor {
    ui: Ui,
    active: Signal<bool>,
    alive: Arc<AtomicBool>,
    source: RwSignal<String>,
    target: RwSignal<String>,
    mode: RwSignal<&'static str>,
    result: RwSignal<Value>,
    progress: RwSignal<Value>,
    error: RwSignal<String>,
    waiting: RwSignal<&'static str>,
    stopped: RwSignal<bool>,
    stopping: RwSignal<bool>,
    document: RwSignal<Value>,
    title: RwSignal<String>,
    saved: RwSignal<String>,
    save_uncertain: RwSignal<bool>,
    copied: RwSignal<bool>,
    revision: RwSignal<u64>,
}
impl Editor {
    fn clear_result(&self) {
        self.result.set(Value::Null);
        self.progress.set(Value::Null);
        self.saved.set(String::new());
        self.save_uncertain.set(false);
        self.copied.set(false);
        self.error.set(String::new());
        self.stopped.set(false);
        self.stopping.set(false);
        self.revision.update(|n| *n = n.wrapping_add(1));
    }
    fn valid(&self, generation: u64) -> bool {
        self.alive.load(Ordering::SeqCst) && self.ui.generation.get_untracked() == generation
    }
    fn translate(&self) {
        if self.ui.busy.get_untracked() || organizer_blank(&self.source.get_untracked()) {
            return;
        }
        let locale = match sentence_locale() {
            Ok(locale) => locale,
            Err(e) => {
                self.error.set(e);
                return;
            }
        };
        self.clear_result();
        self.waiting.set("translate");
        self.ui.busy.set(true);
        self.ui.message.set(String::new());
        let generation = self.ui.generation.get_untracked();
        let input = json!({"action":"translate_text","text":self.source.get_untracked(),"target":self.target.get_untracked(),"locale":locale});
        let editor = self.clone();
        let updates = editor.clone();
        spawn_local(async move {
            let reply = request_stream(input, move |value| {
                if updates.valid(generation)
                    && let Ok(value) = serde_wasm_bindgen::from_value::<Value>(value)
                {
                    updates.progress.set(value);
                }
            })
            .await;
            if !editor.valid(generation) {
                return;
            }
            editor.waiting.set("");
            editor.ui.busy.set(false);
            match reply {
                Ok(value) => editor.result.set(value["translation"].clone()),
                Err(e) => editor.error.set(if e.contains("model_not_ready") {
                    text(editor.ui).panel_no_model.into()
                } else {
                    e
                }),
            }
        });
    }
    fn load_document(&self, id: i64) {
        if self.ui.busy.get_untracked() {
            return;
        }
        self.clear_result();
        self.source.set(String::new());
        self.title.set(String::new());
        self.document.set(json!(id));
        self.waiting.set("document");
        self.ui.busy.set(true);
        let generation = self.ui.generation.get_untracked();
        let editor = self.clone();
        let input = json!({"action":"translation_document_text","workspace":self.ui.workspace(),"document_id":id});
        spawn_local(async move {
            let reply = request(input).await;
            if !editor.valid(generation) {
                return;
            }
            editor.ui.busy.set(false);
            editor.waiting.set("");
            match reply {
                Ok(value) => {
                    editor
                        .source
                        .set(value["text"].as_str().unwrap_or("").into());
                    editor
                        .title
                        .set(value["title"].as_str().unwrap_or("").into());
                }
                Err(e) => {
                    editor.document.set(Value::Null);
                    editor.error.set(e);
                }
            }
        });
    }
    fn save(&self) {
        if self.ui.busy.get_untracked() || !self.saved.get_untracked().is_empty() {
            return;
        }
        let Some(text) = self.result.get_untracked()["text"]
            .as_str()
            .map(str::to_owned)
        else {
            return;
        };
        self.waiting.set("save");
        self.ui.busy.set(true);
        self.error.set(String::new());
        let generation = self.ui.generation.get_untracked();
        let editor = self.clone();
        let title = self.title.get_untracked();
        let input = json!({"action":"save_translation","workspace":self.ui.workspace(),"title":if title.is_empty(){"document"}else{&title},"text":text,"target":self.target.get_untracked()});
        spawn_local(async move {
            let reply = request(input).await;
            if !editor.valid(generation) {
                return;
            }
            editor.ui.busy.set(false);
            editor.waiting.set("");
            match reply {
                Ok(value) => {
                    editor.save_uncertain.set(false);
                    editor
                        .saved
                        .set(value["saved_title"].as_str().unwrap_or("").into());
                    if let Some(docs) = value["documents"].as_array() {
                        editor.ui.docs.set(docs.clone());
                    }
                    editor
                        .ui
                        .message
                        .set(value["message"].as_str().unwrap_or("").into());
                }
                Err(e) => {
                    editor.save_uncertain.set(true);
                    editor.error.set(e);
                }
            }
        });
    }
    fn copy(&self) {
        let Some(text) = self.result.get_untracked()["text"]
            .as_str()
            .map(str::to_owned)
        else {
            return;
        };
        let generation = self.ui.generation.get_untracked();
        let revision = self.revision.get_untracked();
        let editor = self.clone();
        spawn_local(async move {
            let reply = match write_clipboard(&text) {
                Ok(p) => JsFuture::from(p).await.map(|_| ()),
                Err(e) => Err(e),
            };
            if !editor.valid(generation)
                || editor.revision.get_untracked() != revision
                || !editor.active.get_untracked()
            {
                return;
            }
            if reply.is_err() {
                editor.error.set(self::text(editor.ui).copy_failed.into());
            } else {
                editor.copied.set(true);
                gloo_timers::callback::Timeout::new(1500, move || {
                    if editor.valid(generation) && editor.revision.get_untracked() == revision {
                        editor.copied.set(false);
                    }
                })
                .forget();
            }
        });
    }
}

#[component]
pub fn Translation(ui: Ui, active: Signal<bool>) -> impl IntoView {
    let editor = Editor {
        ui,
        active,
        alive: Arc::new(AtomicBool::new(true)),
        source: RwSignal::new(String::new()),
        target: RwSignal::new(language(ui).into()),
        mode: RwSignal::new("text"),
        result: RwSignal::new(Value::Null),
        progress: RwSignal::new(Value::Null),
        error: RwSignal::new(String::new()),
        waiting: RwSignal::new(""),
        stopped: RwSignal::new(false),
        stopping: RwSignal::new(false),
        document: RwSignal::new(Value::Null),
        title: RwSignal::new(String::new()),
        saved: RwSignal::new(String::new()),
        save_uncertain: RwSignal::new(false),
        copied: RwSignal::new(false),
        revision: RwSignal::new(0),
    };
    let cleanup = editor.alive.clone();
    on_cleanup(move || cleanup.store(false, Ordering::SeqCst));
    let languages = RwSignal::new(Vec::<Value>::new());
    let loading = RwSignal::new(false);
    let attempted = RwSignal::new(false);
    let effect = editor.clone();
    Effect::new(move |_| {
        if active.get() && languages.get().is_empty() && !loading.get() && !attempted.get() {
            attempted.set(true);
            loading.set(true);
            let e = effect.clone();
            let generation = ui.generation.get_untracked();
            spawn_local(async move {
                let reply = request(json!({"action":"translation_languages"})).await;
                if !e.alive.load(Ordering::SeqCst) {
                    return;
                }
                loading.set(false);
                if !e.valid(generation) {
                    return;
                }
                match reply {
                    Ok(v) => languages.set(v["languages"].as_array().cloned().unwrap_or_default()),
                    Err(error) => e.error.set(error),
                }
            });
        }
    });
    // The original defaults the target to the UI language; a language change
    // re-targets until the user picks another language.
    let last_language = RwSignal::new(language(ui));
    let follow = editor.clone();
    Effect::new(move |_| {
        let current = language(ui);
        if current != last_language.get_untracked() {
            last_language.set(current);
            follow.target.set(current.into());
            follow.clear_result();
        }
    });
    let revision = editor.revision;
    let copied = editor.copied;
    Effect::new(move |_| {
        let _ = active.get();
        revision.update(|n| *n = n.wrapping_add(1));
        copied.set(false);
    });
    let last_generation = RwSignal::new(ui.generation.get_untracked());
    let last_workspace = RwSignal::new(ui.workspace());
    let retire = editor.clone();
    Effect::new(move |_| {
        let generation = ui.generation.get();
        let workspace = ui.status.get()["workspace"].clone();
        if generation != last_generation.get_untracked() {
            match retire.waiting.get_untracked() {
                "translate" => retire.stopped.set(true),
                "document" => retire.document.set(Value::Null),
                "save" => retire.save_uncertain.set(true),
                _ => {}
            }
            retire.waiting.set("");
            retire.progress.set(Value::Null);
            retire.revision.update(|n| *n = n.wrapping_add(1));
            last_generation.set(generation);
        }
        // The original Stop button stays disabled as “Stopping…” until the
        // request has actually settled; the shared busy flag is that signal.
        if !ui.busy.get() {
            retire.stopping.set(false);
        }
        if workspace != last_workspace.get_untracked() {
            retire.clear_result();
            retire.document.set(Value::Null);
            retire.title.set(String::new());
            if retire.mode.get_untracked() == "document" {
                retire.source.set(String::new());
            }
            last_workspace.set(workspace);
        }
    });
    let source_node = NodeRef::<leptos::html::Textarea>::new();
    let output_node = NodeRef::<leptos::html::Div>::new();
    let syncing = RwSignal::new(false);
    let scroll_alive = editor.alive.clone();
    let mirror = move |from: &web_sys::HtmlElement, to: &web_sys::HtmlElement| {
        if syncing.get_untracked() {
            return;
        }
        let a = from.scroll_height() - from.client_height();
        let b = to.scroll_height() - to.client_height();
        if a <= 0 || b <= 0 {
            return;
        }
        syncing.set(true);
        to.set_scroll_top((from.scroll_top() as f64 / a as f64 * b as f64) as i32);
        let alive = scroll_alive.clone();
        let reset = Closure::once_into_js(move || {
            if alive.load(Ordering::SeqCst) {
                syncing.set(false);
            }
        });
        if let Some(window) = web_sys::window() {
            let _ = window.request_animation_frame(reset.unchecked_ref());
        }
    };
    let name = move |code: &str| {
        languages
            .get()
            .iter()
            .find(|row| row["code"] == code)
            .and_then(|r| r["name"].as_str())
            .unwrap_or(code)
            .to_owned()
    };
    let source = editor.source;
    let target = editor.target;
    let mode = editor.mode;
    let result = editor.result;
    let error = editor.error;
    let waiting = editor.waiting;
    let stopped = editor.stopped;
    let stopping = editor.stopping;
    let document = editor.document;
    let model_loaded = move || {
        let status = ui.status.get();
        status["models"]["generator"] == true || status["generation"]["ready"] == true
    };
    let saved = editor.saved;
    let save_uncertain = editor.save_uncertain;
    let progress = editor.progress;
    let choose = editor.clone();
    let update = editor.clone();
    let run = editor.clone();
    let load = editor.clone();
    let save = editor.clone();
    let copy = editor.clone();
    view! {
        <section class="translation-view" aria-label=move||text(ui).title>
            <header class="translation-view__header"><h1 class="translation-view__title">{move||text(ui).title}</h1><p class="translation-view__sub">{move||text(ui).subtitle}</p></header>
            <Show when=move||!error.get().is_empty()><div class="translation-view__notice translation-view__notice--warn" role="alert"><span>{move||error.get()}</span><button class="translation-view__btn" on:click=move|_|error.set(String::new())>{move||text(ui).close}</button></div></Show>
            <Show when=move||languages.get().is_empty()&&!loading.get()><button class="translation-view__btn" on:click=move|_|attempted.set(false)>{move||text(ui).retry_languages}</button></Show>
            <Show when=move||stopped.get()><p class="translation-view__hint" role="status">{move||text(ui).stopped}</p></Show>
            <Show when=move||save_uncertain.get()><p class="translation-view__notice translation-view__notice--warn" role="status">{move||text(ui).save_uncertain}</p></Show>
            <Show when=move||!model_loaded()><div class="translation-view__install"><div class="translation-view__notice translation-view__notice--warn" role="status"><span>{move||text(ui).no_model}</span></div></div></Show>
            <div class="translation-view__tabs" role="tablist" aria-label=move||text(ui).source_label>
                {["text","document"].into_iter().map(|value|{let e=choose.clone();view!{<button role="tab" disabled=move||ui.busy.get() aria-selected=move||(mode.get()==value).to_string() class=move||if mode.get()==value{"translation-view__tab translation-view__tab--active"}else{"translation-view__tab"} on:click=move|_|{e.clear_result();mode.set(value);}>{move||if value=="text"{text(ui).tab_text}else{text(ui).tab_document}}</button>}}).collect_view()}
            </div>
            <Show when=move||mode.get()=="document">
                <div class="translation-view__docpick">
                    <select class="translation-view__select" aria-label=move||text(ui).pick_workspace disabled=move||ui.busy.get() prop:value=move||ui.status.get()["workspace"].as_u64().map(|v|v.to_string()).unwrap_or_default() on:change=move|e|{if let Ok(id)=event_target_value(&e).parse::<u64>(){ui.generation.update(|n|*n+=1);ui.run(json!({"action":"select_workspace","id":id}));}}>
                        <option value="">{move||text(ui).select_workspace}</option>{move||ui.status.get()["workspaces"].as_array().cloned().unwrap_or_default().into_iter().map(|w|view!{<option value=w["id"].to_string()>{w["name"].as_str().unwrap_or("").to_owned()}</option>}).collect_view()}
                    </select>
                    <select class="translation-view__select" aria-label=move||text(ui).pick_document disabled=move||ui.busy.get()||ui.docs.get().is_empty() prop:value=move||document.get().as_i64().map(|v|v.to_string()).unwrap_or_default() on:change={let load=load.clone();move|e|{if let Ok(id)=event_target_value(&e).parse(){load.load_document(id);}}}>
                        <option value="" disabled>{move||if ui.docs.get().is_empty(){text(ui).no_documents}else{text(ui).choose_document}}</option>{move||ui.docs.get().into_iter().map(|d|view!{<option value=d["id"].to_string()>{d["title"].as_str().unwrap_or("").to_owned()}</option>}).collect_view()}
                    </select>
                    <button class="translation-view__btn" disabled=move||ui.busy.get()||ui.workspace().is_null() on:click=move|_|ui.run(json!({"action":"refresh_workspace","workspace":ui.workspace()}))>{move||text(ui).refresh_documents}</button>
                </div>
            </Show>
            <div class="translation-view__controls"><span class="translation-view__controls-label">{move||text(ui).target_short}</span>
                <select class="translation-view__select" aria-label=move||text(ui).target_aria disabled=move||ui.busy.get()||languages.get().is_empty() prop:value=move||target.get() on:change=move|e|{update.clear_result();target.set(event_target_value(&e));}>
                    {move||languages.get().into_iter().map(|l|{let code=l["code"].as_str().unwrap_or("").to_owned();let selected=code.clone();view!{<option value=code prop:selected=move||target.get()==selected>{l["name"].as_str().unwrap_or("").to_owned()}</option>}}).collect_view()}
                </select>
                <button class="translation-view__btn translation-view__btn--primary" disabled=move||ui.busy.get()||organizer_blank(&source.get())||languages.get().is_empty() on:click=move|_|run.translate()>{move||if waiting.get()=="translate"{text(ui).translating}else{text(ui).translate}}</button>
                <Show when=move||waiting.get()=="translate"||stopping.get()><button class="translation-view__btn" disabled=move||stopping.get() on:click=move|_|{stopping.set(true);ui.cancel();}>{move||if stopping.get(){text(ui).stopping}else{text(ui).stop}}</button></Show>
                <Show when=move||waiting.get()=="translate"&&!progress.get().is_null()><span class="translation-view__hint" role="status">{move||{let p=progress.get();text(ui).progress.replace("{n}",&p["completed"].to_string()).replace("{total}",&p["total"].to_string())}}</span></Show>
            </div>
            <div class="translation-view__workbench"><div class="translation-view__pane">
                <div class="translation-view__pane-head"><span class="translation-view__pane-label">{move||text(ui).source_label}</span><Show when=move||result.get()["detected"].is_string()><span class="translation-view__detected">{move||text(ui).detected.replace("{lang}",&name(result.get()["detected"].as_str().unwrap_or("")))}</span></Show></div>
                <textarea class="translation-view__textarea" node_ref=source_node aria-label=move||text(ui).source_label prop:value=move||source.get() readonly=move||ui.busy.get() spellcheck="false" placeholder=move||if waiting.get()=="document"{text(ui).loading_doc}else{text(ui).source_placeholder} on:input=move|event|{source.set(event_target_value(&event));editor.clear_result();} on:scroll={let mirror=mirror.clone();move|_|{if let(Some(a),Some(b))=(source_node.get(),output_node.get()){mirror(a.unchecked_ref(),b.unchecked_ref());}}}/>
            </div><div class="translation-view__pane">
                <div class="translation-view__pane-head"><span class="translation-view__pane-label">{move||text(ui).target_label.replace("{lang}",&name(&target.get()))}</span><Show when=move||!result.get().is_null()><button class="translation-view__copy" aria-label=move||text(ui).copy_translation title=move||text(ui).copy_translation on:click={let copy=copy.clone();move|_|copy.copy()}>{move||if copied.get(){text(ui).copied}else{text(ui).copy}}</button></Show></div>
                <div class="translation-view__output" node_ref=output_node on:scroll=move|_|{if let(Some(a),Some(b))=(output_node.get(),source_node.get()){mirror(a.unchecked_ref(),b.unchecked_ref());}}>{move||if let Some(text)=result.get()["text"].as_str(){view!{<span>{text.to_owned()}</span>}.into_any()}else{view!{<span class="translation-view__output-empty">{move||text(ui).output_empty}</span>}.into_any()}}</div>
                <Show when=move||!result.get().is_null()><div class="translation-view__meta">{move||{let r=result.get();let mut details=text(ui).meta.replace("{s}",&format!("{:.1}",r["ms"].as_f64().unwrap_or_default()/1000.0)).replace("{n}",&r["sentences"].to_string());if let Some(provider)=utility_provider(&r["provider"],language(ui)=="de"){details.push_str(" · ");details.push_str(provider);}details}}</div></Show>
                <Show when=move||mode.get()=="document"&&!result.get().is_null()&&!ui.workspace().is_null()><div class="translation-view__saverow"><button class="translation-view__btn" disabled=move||ui.busy.get()||!saved.get().is_empty() on:click={let save=save.clone();move|_|save.save()}>{move||if waiting.get()=="save"{text(ui).saving}else if save_uncertain.get(){text(ui).save_another}else{text(ui).save_to_workspace}}</button><span class="translation-view__saved" role="status">{move||if saved.get().is_empty(){String::new()}else{text(ui).saved_as.replace("{title}",&saved.get())}}</span></div></Show>
            </div></div>
        </section>
    }
}

/// Inline translate panel under an assistant message, as the original
/// TranslationPanel: it owns status, request and result; the chat remembers
/// which message has the panel open and the chosen target, because a global
/// cancel reloads the message list and would otherwise recreate the panel.
#[component]
pub fn TranslatePanel(
    ui: Ui,
    content: String,
    open: RwSignal<Value>,
    target: RwSignal<String>,
) -> impl IntoView {
    let content = StoredValue::new(content);
    let languages = RwSignal::new(Vec::<Value>::new());
    let result = RwSignal::new(Value::Null);
    let progress = RwSignal::new(Value::Null);
    let error = RwSignal::new(String::new());
    let waiting = RwSignal::new(false);
    let stopping = RwSignal::new(false);
    let alive = Arc::new(AtomicBool::new(true));
    let cleanup = alive.clone();
    on_cleanup(move || cleanup.store(false, Ordering::SeqCst));
    let model_loaded = move || {
        let status = ui.status.get();
        status["models"]["generator"] == true || status["generation"]["ready"] == true
    };
    let valid = {
        let alive = alive.clone();
        move |generation: u64| {
            alive.load(Ordering::SeqCst) && ui.generation.get_untracked() == generation
        }
    };
    {
        let alive = alive.clone();
        spawn_local(async move {
            let reply = request(json!({"action":"translation_languages"})).await;
            if !alive.load(Ordering::SeqCst) {
                return;
            }
            match reply {
                Ok(v) => languages.set(v["languages"].as_array().cloned().unwrap_or_default()),
                Err(e) => error.set(e),
            }
        });
    }
    // Lock, cancellation or navigation retires the pending request and its
    // progress; the Stop button stays disabled until the shared busy flag clears.
    let last_generation = RwSignal::new(ui.generation.get_untracked());
    Effect::new(move |_| {
        let generation = ui.generation.get();
        if generation != last_generation.get_untracked() {
            waiting.set(false);
            progress.set(Value::Null);
            last_generation.set(generation);
        }
        if !ui.busy.get() {
            stopping.set(false);
        }
    });
    let name = move |code: &str| {
        languages
            .get()
            .iter()
            .find(|row| row["code"] == code)
            .and_then(|r| r["name"].as_str())
            .unwrap_or(code)
            .to_owned()
    };
    let translate = {
        let valid = valid.clone();
        move |_| {
            if ui.busy.get_untracked() || waiting.get_untracked() {
                return;
            }
            let locale = match sentence_locale() {
                Ok(locale) => locale,
                Err(e) => {
                    error.set(e);
                    return;
                }
            };
            result.set(Value::Null);
            progress.set(Value::Null);
            error.set(String::new());
            stopping.set(false);
            waiting.set(true);
            ui.busy.set(true);
            let generation = ui.generation.get_untracked();
            // References remain on the original answer; translate its prose/Markdown.
            let input = json!({"action":"translate_text","text":content.get_value(),"target":target.get_untracked(),"locale":locale,"strip_citations":true});
            let valid = valid.clone();
            let updates = valid.clone();
            spawn_local(async move {
                let reply = request_stream(input, move |value| {
                    if updates(generation)
                        && let Ok(value) = serde_wasm_bindgen::from_value::<Value>(value)
                    {
                        progress.set(value);
                    }
                })
                .await;
                if !valid(generation) {
                    return;
                }
                waiting.set(false);
                ui.busy.set(false);
                match reply {
                    Ok(value) => result.set(value["translation"].clone()),
                    Err(e) => error.set(if e.contains("model_not_ready") {
                        text(ui).panel_no_model.into()
                    } else {
                        e
                    }),
                }
            });
        }
    };
    view! {
        <div class="chat__translate" role="region" aria-label=move||text(ui).panel_title>
            <div class="chat__translate-row">
                <span class="chat__translate-title">{move||text(ui).panel_title}</span>
                <Show when=model_loaded>
                    <select class="chat__translate-select" aria-label=move||text(ui).target_aria disabled=move||ui.busy.get()||languages.get().is_empty() prop:value=move||target.get() on:change=move|e|{target.set(event_target_value(&e));result.set(Value::Null);}>
                        {move||languages.get().into_iter().map(|l|{let code=l["code"].as_str().unwrap_or("").to_owned();let selected=code.clone();view!{<option value=code prop:selected=move||target.get()==selected>{l["name"].as_str().unwrap_or("").to_owned()}</option>}}).collect_view()}
                    </select>
                    <button type="button" class="chat__translate-btn" disabled=move||ui.busy.get()||languages.get().is_empty() on:click=translate.clone()>{move||if waiting.get(){text(ui).translating}else{text(ui).translate}}</button>
                    <Show when=move||waiting.get()||stopping.get()><button type="button" class="chat__translate-btn" disabled=move||stopping.get() on:click=move|_|{stopping.set(true);ui.cancel();}>{move||if stopping.get(){text(ui).stopping}else{text(ui).stop}}</button></Show>
                </Show>
                <button type="button" class="chat__msg-action chat__translate-close" aria-label=move||text(ui).panel_close title=move||text(ui).panel_close on:click=move|_|open.set(Value::Null)>"×"</button>
            </div>
            <Show when=move||!model_loaded()><div class="chat__translate-hint">{move||text(ui).panel_no_model}</div></Show>
            <Show when=move||waiting.get()><div class="chat__translate-hint">{move||text(ui).panel_busy_hint}</div></Show>
            <Show when=move||waiting.get()&&!progress.get().is_null()><div class="chat__translate-hint" role="status">{move||{let p=progress.get();text(ui).progress.replace("{n}",&p["completed"].to_string()).replace("{total}",&p["total"].to_string())}}</div></Show>
            <Show when=move||!error.get().is_empty()><div class="chat__translate-error" role="alert">{move||error.get()}</div></Show>
            <Show when=move||result.get()["text"].is_string()>
                <div class="chat__translate-result"><div class="native-markdown" inner_html=move||markdown::render(result.get()["text"].as_str().unwrap_or(""),&[],&[]).html></div></div>
                <div class="chat__translate-meta">{move||{let r=result.get();let seconds=r["ms"].as_f64().unwrap_or_default()/1000.0;match r["detected"].as_str(){Some(from)=>format!("{} → {} · {seconds:.1} s",name(from),name(&target.get())),None=>format!("→ {} · {seconds:.1} s",name(&target.get()))}}}</div>
            </Show>
        </div>
    }
}
