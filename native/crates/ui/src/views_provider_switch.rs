use super::*;

fn model_field(ui: Ui, open: RwSignal<bool>, role: &'static str) -> RwSignal<String> {
    let name = RwSignal::new(String::new());
    let saved = Memo::new(move |_| {
        ui.status
            .with(|s| s[role]["model"].as_str().unwrap_or_default().to_owned())
    });
    Effect::new(move |_| {
        if open.get() {
            name.set(saved.get());
        }
    });
    name
}

#[component]
pub(super) fn AllProviderSettings(
    ui: Ui,
    open: RwSignal<bool>,
    verified: RwSignal<bool>,
) -> impl IntoView {
    let german = move || translation::language(ui) == "de";
    let bundled = move || {
        if german() {
            "Gebündelt (lokal)"
        } else {
            "Bundled (local)"
        }
    };
    let llm = model_field(ui, open, "ollamaLlm");
    let embedder = model_field(ui, open, "ollamaEmbedder");
    let reranker = model_field(ui, open, "ollamaReranker");
    // Match Electron's master control: mixed sources leave the Ollama option off.
    let all_external = move || {
        ui.status.with(|s| {
            ["ollamaLlm", "ollamaEmbedder", "ollamaReranker"]
                .iter()
                .all(|role| s[*role]["preferred"] == true)
        })
    };
    let configured = move || {
        [llm, embedder, reranker]
            .iter()
            .all(|name| name.with(|s| (1..=256).contains(&s.trim().len())))
    };
    let local_ready = move || {
        ui.status
            .with(|s| s["ollamaEmbedder"]["bundledLoaded"] == true)
    };
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    let gate = RwSignal::new(Value::Null);
    let pending = RwSignal::new(false);
    let failure = RwSignal::new(String::new());
    let begin = move |external: bool| {
        if ui.busy.get_untracked()
            || external == all_external()
            || (external && (!verified.get_untracked() || !configured()))
            || (!external && !local_ready())
        {
            return;
        }
        let status = ui.status.get_untracked();
        let current = &status["ollamaEmbedder"];
        let from = if current["preferred"] == true {
            format!("ollama:{}", current["model"].as_str().unwrap_or("?"))
        } else {
            bundled().to_owned()
        };
        let selection = if external {
            json!({"source":"ollama","endpoint":status["ollamaEndpoint"]["url"],
                "llm":llm.get_untracked().trim(),"embedder":embedder.get_untracked().trim(),
                "reranker":reranker.get_untracked().trim()})
        } else {
            json!({"source":"bundled"})
        };
        let to = if external {
            format!("ollama:{}", embedder.get_untracked().trim())
        } else {
            bundled().to_owned()
        };
        failure.set(String::new());
        gate.set(json!({"from":from,"to":to,"selection":selection}));
    };
    Effect::new(move |_| {
        if !open.get() && !gate.get_untracked().is_null() {
            pending.set(false);
            gate.set(Value::Null);
        }
        if let Some(element) = dialog.get() {
            let visible = !gate.get().is_null();
            if visible && !element.open() {
                let _ = element.show_modal();
            }
            if !visible && element.open() {
                element.close();
            }
        }
    });
    Effect::new(move |_| {
        if pending.get() && !ui.busy.get() {
            pending.set(false);
            let error = ui.error.get_untracked();
            if error.is_empty() {
                gate.set(Value::Null);
            } else {
                failure.set(error);
            }
        }
    });
    view! {
        <OllamaGenerationSettings ui=ui name=llm/>
        <OllamaEmbeddingSettings ui=ui name=embedder/>
        <OllamaRerankingSettings ui=ui name=reranker/>
        <section class="native-ollama-endpoint" aria-labelledby="provider-switch-heading">
            <h3 id="provider-switch-heading">{move||if german(){"Ollama für alles nutzen"}else{"Use Ollama for everything"}}</h3>
            <p class="muted">{move||match (all_external(),local_ready(),configured(),verified.get(),german()) {
                (true,false,_,_,true) => "Lade zuerst das gebündelte Einbettungsmodell unter System.",
                (true,false,_,_,false) => "Load the bundled embedding model in System before switching back.",
                (false,_,false,_,true) => "Wähle zuerst alle drei Ollama-Modelle.",
                (false,_,false,_,false) => "Pick all three Ollama models first.",
                (false,_,_,false,true) => "Prüfe zuerst den gespeicherten Ollama-Endpunkt.",
                (false,_,_,false,false) => "Check the saved Ollama endpoint first.",
                (_,_,_,_,true) => "Wechselt die Quellen für Textgenerierung, Einbettungen und Neubewertung gemeinsam.",
                _ => "Switch generation, embedding and reranking together.",
            }}</p>
            <div class="toolbar" role="group" aria-labelledby="provider-switch-heading">
                <button type="button" aria-pressed=move||(!all_external()).to_string()
                    disabled=move||ui.busy.get()||!all_external()||!local_ready()
                    on:click=move|_|begin(false)>{bundled}</button>
                <button type="button" aria-pressed=move||all_external().to_string()
                    disabled=move||ui.busy.get()||all_external()||!configured()||!verified.get()
                    on:click=move|_|begin(true)>{move||if german(){"Externes Ollama"}else{"External Ollama"}}</button>
            </div>
            <dialog node_ref=dialog class="native-settings native-workspace-delete" aria-labelledby="reindex-heading"
                on:cancel=move|event:web_sys::Event|{
                    event.prevent_default();
                    if !pending.get_untracked() {
                        if !failure.get_untracked().is_empty() { ui.error.set(String::new()); }
                        gate.set(Value::Null);
                    }
                }>
                <h2 id="reindex-heading">{move||if german(){"Neuindizierung erforderlich"}else{"Re-index required"}}</h2>
                <p>{move||if german(){"Einbettungsmodell wechseln von "}else{"Switch embedding model from "}}
                    <code>{move||gate.get()["from"].as_str().unwrap_or_default().to_owned()}</code>
                    {move||if german(){" zu "}else{" to "}}
                    <code>{move||gate.get()["to"].as_str().unwrap_or_default().to_owned()}</code>
                </p>
                <Show when=move||gate.get()["selection"]["source"]=="ollama">
                    <p>{move||if german(){"Gespeicherter Endpunkt "}else{"Saved endpoint "}}
                        <code>{move||gate.get()["selection"]["endpoint"].as_str().unwrap_or_default().to_owned()}</code>
                    </p>
                </Show>
                <p>{move||if german(){
                    "Alle Workspaces werden neu indiziert. Suchergebnisse sind erst nach Abschluss verfügbar."
                }else{
                    "All workspaces will be re-indexed. Search results will be unavailable until re-indexing finishes."
                }}</p>
                <Show when=move||!failure.get().is_empty()><p role="alert" class="error">{move||shown(ui,&failure.get())}</p></Show>
                <div class="toolbar">
                    <button type="button" disabled=move||pending.get() on:click=move|_|{
                        if !failure.get_untracked().is_empty() { ui.error.set(String::new()); }
                        gate.set(Value::Null);
                    }>
                        {move||if german(){"Abbrechen"}else{"Cancel"}}
                    </button>
                    <button type="button" class="primary" disabled=move||pending.get()||ui.busy.get()
                        on:click=move|_|{
                            if ui.busy.get_untracked() || pending.get_untracked() || gate.get_untracked().is_null() {return;}
                            failure.set(String::new());
                            pending.set(true);
                            ui.run(json!({"action":"switch_all_providers","selection":gate.get_untracked()["selection"]}));
                        }>{move||match (pending.get(),german()){
                            (true,true)=>"Neuindizierung läuft…",(true,false)=>"Re-indexing…",
                            (false,true)=>"Jetzt neu indizieren",(false,false)=>"Re-index now",
                        }}</button>
                </div>
            </dialog>
        </section>
    }
}
