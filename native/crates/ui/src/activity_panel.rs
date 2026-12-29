use super::*;
use gloo_timers::callback::Timeout;
use loklm_ui::activity::{self, Availability, Progress};
use wasm_bindgen::JsCast;

#[component]
pub fn Notices(ui: Ui, settings: RwSignal<bool>) -> impl IntoView {
    let a = ui.activity;
    let t = move |en, de| label(ui, en, de);
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    let browse = NodeRef::<leptos::html::Button>::new();
    if let Some(window) = web_sys::window() {
        let listener = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
            if let Ok(detail) = js_sys::Reflect::get(&event, &"detail".into())
                && let Ok(detail) = serde_wasm_bindgen::from_value::<Value>(detail)
                && ui
                    .status
                    .with_untracked(|s| activity::llm_fallback(s, &detail))
            {
                a.toast.set(true);
                ui.status.update(|status| status["ollamaLlm"]["fallback"] = json!(true));
            }
        });
        let _ = window.add_event_listener_with_callback(
            "loklm-provider-fallback",
            listener.as_ref().unchecked_ref(),
        );
        let listener = StoredValue::new_local((window, listener));
        on_cleanup(move || {
            listener.with_value(|(window, listener)| {
                let _ = window.remove_event_listener_with_callback(
                    "loklm-provider-fallback",
                    listener.as_ref().unchecked_ref(),
                );
            })
        });
    }
    let dismiss = move || {
        if a.index.with_untracked(Option::is_some) {
            settings.set(false);
        } else if ui.error.get_untracked()
            == loklm_ui::errors::backend(
                &a.failure.get_untracked(),
                translation::language(ui) == "de",
            )
        {
            // Dismissing an indexing failure should also dismiss its duplicate
            // foreground alert. Diagnostics remain available in the status panel.
            ui.error.set(String::new());
        }
        a.details.set(false);
    };
    Effect::new(move |_| {
        let visible = a.details.get();
        if let Some(element) = dialog.get() {
            if visible && !element.open() {
                let _ = element.show_modal();
                if let Some(button) = browse.get() {
                    let _ = button.focus();
                }
            } else if !visible && element.open() {
                element.close();
            }
        }
    });
    Effect::new(move |previous: Option<Option<Timeout>>| {
        drop(previous);
        a.toast
            .get()
            .then(|| Timeout::new(8000, move || a.toast.set(false)))
    });
    view! {
        <dialog node_ref=dialog class="model-activity" aria-labelledby="index-activity-title"
            on:cancel=move|event:web_sys::Event|{event.prevent_default();dismiss();}>
            <h2 id="index-activity-title">{move||if a.index.with(Option::is_some){t("Indexing your documents","Dokumente werden indexiert")}else{t("Document search needs attention","Dokumentensuche benötigt Aufmerksamkeit")}}</h2>
            <p class="model-activity__description">{move||if a.index.with(Option::is_some){
                if a.importing.get() {
                    t("You can keep working while documents are indexed.","Du kannst während der Indexierung weiterarbeiten.")
                } else { t("Browse your open views while indexing continues. New requests are available when it finishes.","Du kannst während der Indexierung die geöffneten Ansichten durchsehen. Neue Anfragen sind danach wieder möglich.") }
            }else{t("Check the details and retry from System.","Prüfe die Details und versuche es unter System erneut.")}}</p>
            <IndexWork ui=ui/>
            <div class="model-activity__actions"><button node_ref=browse type="button" on:click=move|_|dismiss()>
                {move||if a.index.with(Option::is_some){t("Continue browsing","Weiter stöbern")}else{t("Close","Schließen")}}
            </button></div>
        </dialog>
        <Show when=move||!settings.get()>
            <Toast ui=ui inside_settings=false open_system=Callback::new(move |()|{a.system.set(true);settings.set(true);})/>
        </Show>
    }
}

/// The fallback notice. A modal Settings dialog makes everything outside it
/// inert, so Settings renders its own copy.
#[component]
pub fn Toast(ui: Ui, inside_settings: bool, open_system: Callback<()>) -> impl IntoView {
    let a = ui.activity;
    let t = move |en, de| label(ui, en, de);
    view! {
        <Show when=move||a.toast.get()>
            <div class="settings-fallback-toast" class:settings-fallback-toast--inside=inside_settings role="status" aria-live="polite">
                <span>{move||t("Ollama unreachable — used bundled model.","Ollama nicht erreichbar — gebündeltes Modell verwendet.")}</span>
                <button type="button" on:click=move|_|{a.toast.set(false);open_system.run(());}>
                    {move||t("Settings","Einstellungen")}
                </button>
                <button type="button" aria-label=move||t("Dismiss","Schließen") on:click=move|_|a.toast.set(false)>"×"</button>
            </div>
        </Show>
    }
}

#[derive(Clone, Copy)]
pub struct Activity {
    pub index: RwSignal<Option<Progress>>,
    jobs: RwSignal<Vec<activity::Job>>,
    pub status_failed: RwSignal<bool>,
    pub paused: RwSignal<bool>,
    pub importing: RwSignal<bool>,
    pub pending_imports: RwSignal<bool>,
    pub import_serial: RwSignal<u64>,
    pub quiz: RwSignal<bool>,
    pub task: RwSignal<&'static str>,
    pub system: RwSignal<bool>,
    pub details: RwSignal<bool>,
    failure: RwSignal<String>,
    retry: RwSignal<String>,
    toast: RwSignal<bool>,
}

impl Activity {
    pub fn new() -> Self {
        Self {
            index: RwSignal::new(None),
            jobs: RwSignal::new(Vec::new()),
            status_failed: RwSignal::new(false),
            paused: RwSignal::new(false),
            importing: RwSignal::new(false),
            pending_imports: RwSignal::new(false),
            import_serial: RwSignal::new(0),
            quiz: RwSignal::new(false),
            task: RwSignal::new(""),
            system: RwSignal::new(false),
            details: RwSignal::new(false),
            failure: RwSignal::new(String::new()),
            retry: RwSignal::new(String::new()),
            toast: RwSignal::new(false),
        }
    }

    pub fn clear(self) {
        self.import_serial.update(|n| *n += 1);
        self.paused.set(false);
        self.status_failed.set(false);
        self.importing.set(false);
        self.pending_imports.set(false);
        self.index.set(None);
        self.jobs.set(Vec::new());
        self.details.set(false);
        self.failure.set(String::new());
        self.retry.set(String::new());
        self.task.set("");
        self.toast.set(false);
        self.system.set(false);
    }

    pub fn progress(self, frame: &Value) {
        let old = self.index.get_untracked();
        if old.is_some_and(|p| frame["operation"].as_u64().is_some_and(|op|op < p.operation)) {
            return;
        }
        let old = old.filter(|p| frame["operation"] == p.operation);
        if let Some(next) = self.jobs.try_update(|jobs| activity::record(jobs, old, frame)).flatten() {
            self.index.set(Some(next));
            if old.is_none() {
                self.failure.set(String::new());
                self.retry.set(String::new());
                self.details.set(frame["background"] != true);
            }
        }
    }

    pub fn finish(self, result: &Result<Value, String>, provider_change: bool) {
        // A failed endpoint check never started the backfill. Its own Settings
        // form owns that error, and any prior indexing diagnostics still apply.
        if provider_change && result.is_err() && self.index.with_untracked(Option::is_none) {
            return;
        }
        let had_progress = self.index.with_untracked(Option::is_some);
        self.index.set(None);
        self.jobs.set(Vec::new());
        let failure = match result {
            Err(message) => message.clone(),
            Ok(reply) => reply["embedding_backfill"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|row| row["error"].as_str().map(|error| format!("#{} · {error}", row["workspace"])))
                .collect::<Vec<_>>()
                .join("\n"),
        };
        if !had_progress && failure.is_empty() && !provider_change {
            return;
        }
        self.retry.set(result.as_ref().ok()
            .filter(|reply| !failure.is_empty() && reply["embedding_backfill"].is_array())
            .and_then(|reply| reply["message"].as_str())
            .unwrap_or_default().to_owned());
        self.details.set(!failure.is_empty());
        self.failure.set(failure);
    }

    fn stop_job(self, id: u64) {
        let mark = move |failed: bool| self.jobs.update(|jobs| {
            if let Some(job) = jobs.iter_mut().find(|job| job.id == id) {
                job.progress.stopping = !failed;
                job.progress.stop_failed = failed;
            }
        });
        mark(false);
        spawn_local(async move {
            if request(json!({"action":"stop_index","operation":id})).await.is_err() {
                mark(true);
            }
        });
    }

    pub fn stop(self) {
        let Some(progress) = self.index.get_untracked() else {
            return;
        };
        if progress.stopping {
            return;
        }
        self.index.set(Some(Progress {
            stopping: true,
            stop_failed: false,
            ..progress
        }));
        spawn_local(async move {
            if request(json!({"action":"stop_index","operation":progress.operation}))
                .await
                .is_err()
            {
                self.index.update(|active| {
                    if let Some(p) = active
                        && p.operation == progress.operation
                    {
                        p.stopping = false;
                        p.stop_failed = true;
                    }
                });
            }
        });
    }
}

fn label(ui: Ui, en: &'static str, de: &'static str) -> &'static str {
    if translation::language(ui) == "de" {
        de
    } else {
        en
    }
}

pub fn summary(ui: Ui) -> String {
    let a = ui.activity;
    let t = |en, de| label(ui, en, de);
    if let Some(p) = a.index.get() {
        let title = if p.stopping {
            t("Stopping after this batch", "Stopp nach diesem Durchgang")
        } else {
            t("Indexing documents", "Dokumente werden indexiert")
        };
        return p
            .percent()
            .map_or_else(|| title.to_owned(), |n| format!("{title} · {n}%"));
    }
    let job = if ui.answering.get() {
        "ask"
    } else if ui.speech_active.get() {
        "speech"
    } else if a.quiz.get() {
        "quiz"
    } else if ui.busy.get() {
        a.task.get()
    } else {
        ""
    };
    match job {
        "ask" => t("Generating an answer", "Antwort wird erstellt"),
        "speech" => t("Transcribing audio", "Audio wird transkribiert"),
        "quiz" => t("Creating a quiz", "Quiz wird erstellt"),
        "write_text" => t("Drafting text", "Text wird verfasst"),
        "translate_text" => t("Translating text", "Text wird übersetzt"),
        "summarize_document" => t("Summarizing a document", "Dokument wird zusammengefasst"),
        "load_model" => t("Preparing model", "Modell wird vorbereitet"),
        "save_ollama_embedder" => t(
            "Updating document search",
            "Dokumentensuche wird aktualisiert",
        ),
        "index" => t(
            "Preparing document search",
            "Dokumentensuche wird vorbereitet",
        ),
        _ if !a.failure.with(String::is_empty) => {
            t("AI needs attention", "KI benötigt Aufmerksamkeit")
        }
        _ if a.status_failed.get() => {
            Availability::Unknown.label(translation::language(ui) == "de")
        }
        _ => {
            if let Some((en, de)) = ui.status.with(activity::preparation_label) {
                t(en, de)
            } else {
                match ui.status.with(|s| activity::chat(s, false)) {
                    Availability::Ready => t("Chat ready", "Chat bereit"),
                    Availability::Standby => {
                        t("Chat available on demand", "Chat bei Bedarf verfügbar")
                    }
                    Availability::External => {
                        t("Chat via external provider", "Chat über externen Anbieter")
                    }
                    Availability::Unloaded => t("Chat not loaded", "Chat nicht geladen"),
                    _ => t("AI status", "KI-Status"),
                }
            }
        }
    }
    .to_owned()
}

#[component]
fn IndexWork(ui: Ui) -> impl IntoView {
    let a = ui.activity;
    let t = move |en, de| label(ui, en, de);
    view! {
        <Show when=move||a.index.with(Option::is_some)>
            <progress max="100" value=move||a.index.get().and_then(Progress::percent).map(|p|p.to_string())
                aria-label=move||t("Indexing documents","Dokumente werden indexiert")></progress>
            <p role="status">{move||{
                let Some(p)=a.index.get() else {return String::new()};
                if p.stopping { return t("Stopping after this batch. Completed passages are kept.","Stopp nach diesem Durchgang. Fertige Abschnitte bleiben erhalten.").to_owned(); }
                p.total.map_or_else(||t("Checking passages…","Abschnitte werden geprüft…").to_owned(),
                    |total|format!("{} / {total} {} · {}%",p.done,t("passages","Abschnitte"),p.percent().unwrap_or_default()))
            }}</p>
            <ul class="app-status__index-jobs" style="max-height:30vh;overflow:auto">
                {move||a.jobs.get().into_iter().map(|job|{
                    let p = job.progress;
                    let name = ui.status.with(|s|s["workspaces"].as_array().and_then(|rows|rows.iter().find(|r|r["id"].as_u64()==Some(p.workspace)))
                        .and_then(|row|row["name"].as_str()).map(str::to_owned)).unwrap_or_else(||format!("#{}",p.workspace));
                    let title = if job.title.is_empty() {t("Updating existing documents","Vorhandene Dokumente aktualisieren").to_string()} else {job.title};
                    let count = p.total.map_or_else(||"…".into(),|total|format!("{} / {total}",p.done));
                    let stop = job.error.is_none() && p.workspace_only && job.id != p.operation;
                    view!{<li>
                        <div style="overflow-wrap:anywhere">
                            <strong>{name.clone()}</strong>
                            <div class="model-activity__file">{title}</div>
                            <span>{count}</span>
                            {job.error.map(|error|view!{<p role="alert">{shown(ui,&error)}</p>})}
                            {stop.then(||view!{<button type="button" class="app-status__action"
                                disabled=move||p.stopping||p.total==Some(p.done)||a.index.get().is_none_or(|all|all.stopping)
                                on:click=move|_|a.stop_job(job.id)>
                                {if p.stopping {t("Stopped","Gestoppt").to_string()} else {format!("{} {name}",t("Stop","Stopp"))}}
                            </button>})}
                            {p.stop_failed.then(||view!{<p role="alert">{t("Indexing could not be stopped. Try again.","Indexierung konnte nicht gestoppt werden. Versuche es erneut.")}</p>})}
                        </div>
                    </li>}
                }).collect_view()}
            </ul>
            <button type="button" class="app-status__action" disabled=move||a.index.get().is_none_or(|p|p.stopping)
                on:click=move|_|a.stop()>{move||t("Stop indexing","Indexierung stoppen")}</button>
            <Show when=move||a.index.get().is_some_and(|p|p.stop_failed)>
                <p role="alert">{move||t("Indexing could not be stopped. Try again.","Indexierung konnte nicht gestoppt werden. Versuche es erneut.")}</p>
            </Show>
        </Show>
        <Show when=move||!a.failure.with(String::is_empty)>
            <Show when=move||!a.retry.with(String::is_empty)>
                <p role="alert">{move||shown(ui,&a.retry.get())}</p>
            </Show>
            <details open class="app-status__diagnostics" style="white-space:pre-wrap;overflow-wrap:anywhere;max-height:35vh;overflow:auto"><summary>{move||t("Technical details","Technische Details")}</summary><p>{move||activity::diagnostics(&a.failure.get(),translation::language(ui)=="de")}</p></details>
        </Show>
    }
}

#[component]
pub fn Status(ui: Ui, settings: RwSignal<bool>) -> impl IntoView {
    let a = ui.activity;
    let t = move |en, de| label(ui, en, de);
    let open = RwSignal::new(false);
    let audio = RwSignal::new(None::<bool>);
    let root = NodeRef::<leptos::html::Div>::new();
    let trigger = NodeRef::<leptos::html::Button>::new();
    let panel = NodeRef::<leptos::html::Div>::new();
    let close = move || {
        open.set(false);
        if let Some(button) = trigger.get_untracked() {
            let _ = button.focus();
        }
    };
    let serial = RwSignal::new(0_u64);
    Effect::new(move |_| {
        serial.update(|n| *n += 1);
        if !open.get() {
            return;
        }
        if let Some(element) = panel.get() {
            let _ = element.focus();
        }
        if ui
            .status
            .with_untracked(|s| s["settings"]["modules"]["transcription"] != false)
        {
            let stamp = serial.get_untracked();
            audio.set(None);
            spawn_local(async move {
                let present = request(json!({"action":"audio_availability"}))
                    .await
                    .ok()
                    .and_then(|v| v.as_bool());
                if serial.try_get_untracked() == Some(stamp) {
                    audio.set(present);
                }
            });
        }
    });
    if let Some(document) = web_sys::window().and_then(|w| w.document()) {
        let listener = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
            if open.get_untracked()
                && let Some(element) = root.get_untracked()
                && let Some(node) = event
                    .target()
                    .and_then(|n| n.dyn_into::<web_sys::Node>().ok())
                && !element.contains(Some(&node))
            {
                open.set(false);
            }
        });
        for event in ["pointerdown", "focusin"] {
            let _ =
                document.add_event_listener_with_callback(event, listener.as_ref().unchecked_ref());
        }
        let listener = StoredValue::new_local((document, listener));
        on_cleanup(move || {
            listener.with_value(|(document, listener)| {
                for event in ["pointerdown", "focusin"] {
                    let _ = document.remove_event_listener_with_callback(
                        event,
                        listener.as_ref().unchecked_ref(),
                    );
                }
            })
        });
    }
    view! {
        <div node_ref=root class="app-status native-model-status" style="letter-spacing:normal"
            on:keydown=move|e|if open.get_untracked() && e.key()=="Escape"{e.prevent_default();e.stop_propagation();close();}>
            <button type="button" node_ref=trigger class="app-status__trigger" aria-haspopup="dialog" aria-expanded=move||open.get().to_string()
                aria-controls="native-ai-status" aria-label=move||format!("{}. {}",summary(ui),t("Show activity and AI status","Aktivität und KI-Status anzeigen"))
                on:click=move|_|open.update(|v| *v = !*v)>
                <span class="app-status__summary" role="status" aria-live="polite">{move||summary(ui)}</span><svg aria-hidden="true" width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M2 4 6 8 10 4"/></svg>
            </button>
            <div node_ref=panel id="native-ai-status" role="dialog" tabindex="-1" class="app-status__panel" hidden=move||!open.get()
                aria-labelledby="native-ai-title">
                <header class="app-status__heading"><h2 id="native-ai-title">{move||t("Activity and AI","Aktivität und KI")}</h2>
                    <button class="app-status__close" aria-label=move||t("Close status details","Statusdetails schließen") on:click=move|_|close()>"×"</button>
                </header>
                <Show when=move||a.index.with(Option::is_some)||!a.failure.with(String::is_empty)||a.quiz.get()||ui.busy.get()>
                    <section class="app-status__work"><strong>{move||summary(ui)}</strong><IndexWork ui=ui/></section>
                </Show>
                <ul class="app-status__capabilities">{move||{
                    let de=translation::language(ui)=="de";
                    let mut rows=ui.status.with(|s|activity::capabilities(s,a.index.with(Option::is_some),!a.failure.with(String::is_empty),ui.speech_active.get(),audio.get()));
                    if a.status_failed.get() { rows[0].2=Availability::Unknown; }
                    rows.into_iter().map(|(en,german,state)|{
                        let hint=match state {
                            Availability::External=>t("The connection is checked when you make a request.","Die Verbindung wird bei einer Anfrage geprüft."),
                            Availability::Skipped=>t("Auto skips refinement on a small GPU. Hybrid search remains available.","Bei wenig GPU-Speicher entfällt die Neubewertung. Die kombinierte Suche bleibt verfügbar."),
                            Availability::Off=>t("Turned off in Settings. Hybrid search remains available.","In den Einstellungen deaktiviert. Die kombinierte Suche bleibt verfügbar."),
                            Availability::Waiting=>t("Available after indexing.","Nach der Indexierung verfügbar."),
                            Availability::Failed|Availability::Unloaded=>t("Check the model setup in System.","Modelleinrichtung unter System prüfen."),
                            _ if en=="Translation"=>t("Uses the chat model.","Verwendet das Chatmodell."),
                            _=>""
                        };
                        let icon=match en {
                            "Chat"=>"Chat","Document search"=>"Library","Search refinement"=>"Refine",
                            "Translation"=>"Translation",_=>"Transcription",
                        };
                        view!{<li><span class="app-status__capability-icon"><views::Icon kind=icon/></span><div class="app-status__capability-copy">
                            <div class="app-status__capability-title"><h3>{if de{german}else{en}}</h3></div><p>{hint}</p></div>
                            <span class="app-status__state">{state.label(de)}</span></li>}
                    }).collect_view()
                }}</ul>
                <footer class="app-status__footer"><button on:click=move|_|{close();a.system.set(true);settings.set(true);}>
                    {move||t("Open System settings","Systemeinstellungen öffnen")}</button></footer>
            </div>
        </div>
    }
}
