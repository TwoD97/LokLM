use super::*;
#[path = "views_avatar.rs"]
mod avatar;
use avatar::ProfileAvatar;
use loklm_ui::library_browse as browse;

fn preference(key: &str) -> String {
    web_sys::window().and_then(|window| window.local_storage().ok().flatten())
        .and_then(|store| store.get_item(key).ok().flatten()).unwrap_or_default()
}

fn remember(key: &str, value: &str) {
    if let Some(store) = web_sys::window().and_then(|window| window.local_storage().ok().flatten()) {
        let _ = store.set_item(key, value);
    }
}

fn workspace_label(entry: &Value, german: bool) -> String {
    let mut label = entry["name"].as_str().unwrap_or_default().to_owned();
    if entry["type"] == "codebase" {
        label.push_str(if german { " · Codebasis" } else { " · Codebase" });
    }
    if entry["plaintextVectors"] == true {
        label.push_str(if german { " · Vektoren im Klartext" } else { " · Plaintext vectors" });
    }
    label
}

#[path = "views_summary.rs"]
mod summary;
use summary::DocumentSummary;
#[path = "views_library_organization.rs"]
mod library_organization;
use library_organization::LibraryOrganization;
#[path = "views_missing_documents.rs"]
mod missing_documents;
use missing_documents::MissingDocuments;
use wasm_bindgen::JsCast;

fn view_name(ui: Ui, name: &'static str) -> &'static str {
    if translation::language(ui) != "de" {
        // The original's English navigation labels (prefs.todos, shell.navWriting).
        return match name {
            "Todos" => "To-dos",
            "Writing" => "Write",
            _ => name,
        };
    }
    match name {
        "Library" => "Bibliothek",
        "Notes" => "Notizen",
        "Calendar" => "Kalender",
        "Todos" => "Aufgaben",
        "Writing" => "Schreiben",
        "Translation" => "Übersetzung",
        "Transcription" => "Transkription",
        _ => name,
    }
}

#[component]
pub(super) fn Icon(kind: &'static str) -> impl IntoView {
    let path = match kind {
        "Library" => "M4 6v14M8 4v16M12 5v15M16 4l4 15",
        "Switch" => "m7 9 5-5 5 5m-10 6 5 5 5-5",
        "Add" => "M5 12h14M12 5v14",
        "Trash" => "M3 6h18M9 6V3h6v3M5 6l1 15h12l1-15M10 10v7m4-7v7",
        "Check" => "m4 12 5 5L20 6",
        "Close" => "m6 6 12 12M6 18 18 6",
        "Back" => "M20 12H4m7-7-7 7 7 7",
        "Sidebar" => "M9 3v18M3 3h18v18H3zM16 9l-3 3 3 3",
        "Chat" => "M21 11a8 8 0 0 1-8 8H5l-4 3V11a8 8 0 0 1 8-8h4a8 8 0 0 1 8 8Z",
        "Notes" => "M5 3h14v18H5zM8 8h8M8 12h8M8 16h5",
        "Calendar" => "M4 5h16v16H4zM8 3v4m8-4v4M4 10h16",
        "Todos" => "m3 7 2 2 4-4m-6 10 2 2 4-4M12 7h9m-9 8h9",
        "Writing" => "m4 20 1-5L16 4l4 4L9 19l-5 1Zm10-14 4 4",
        "Translation" => "M3 5h12m-6-2v2m3 0c-1 6-4 9-9 11m3-8c1 3 3 5 6 6m1 7 4-10 4 10m-7-3h6",
        "Quiz" => "M4 4h16v16H4zM9 10a3 3 0 1 1 4 3c-1 .5-1 1-1 2m0 2h.01",
        "Transcription" => "M9 5a3 3 0 0 1 6 0v7a3 3 0 0 1-6 0zm-3 6v1a6 6 0 0 0 12 0v-1m-6 7v3m-3 0h6",
        "More" => "M5 12h.01M12 12h.01M19 12h.01",
        "Refresh" => "M3 11a9 9 0 0 1 15-6l3 3M21 3v5h-5M21 13a9 9 0 0 1-15 6l-3-3M3 21v-5h5",
        "Replace" => "M16 3h5v5M4 20 21 3M21 16v5h-5M3 3l6 6M15 15l6 6",
        "Reindex" => "M3 11a9 9 0 1 1 2 7M3 3v8h8",
        "Settings" => {
            "M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6"
        }
        "Lock" => "M5 11h14a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7a2 2 0 0 1 2-2zM7 11V7a5 5 0 0 1 10 0v4",
        "Folder" => "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
        "External" => "M15 3h6v6M10 14 21 3M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6",
        "Export" => "M12 3v12M7 10l5 5 5-5M5 21h14",
        "Pin" => "M12 17v5M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V17h14v-1.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7h1a2 2 0 0 0 0-4H8a2 2 0 0 0 0 4h1z",
        "Summary" => "M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7zM14 2v4a2 2 0 0 0 2 2h4M10 9H8M16 13H8M16 17H8",
        "Refine" => "M3 6h18M7 12h10M10 18h4",
        _ => "M4 4h16v16H4zM8 8h8M8 12h8M8 16h4",
    };
    view! {<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d=path/></svg>}
}

const VIEW_NAMES: [&str; 9] = ["Library", "Chat", "Calendar", "Notes", "Todos", "Quiz", "Transcription", "Translation", "Writing"];

fn module_visible(settings: &Value, name: &str) -> bool {
    matches!(name, "Library" | "Chat") || settings["modules"][name.to_ascii_lowercase()] != false
}

#[component]
fn WorkspaceRename(ui: Ui, id: u64) -> impl IntoView {
    let name = Memo::new(move |_| {
        ui.status.get()["workspaces"].as_array().and_then(|entries| {
            entries.iter().find(|entry| entry["id"].as_u64() == Some(id))
        }).and_then(|entry| entry["name"].as_str()).unwrap_or_default().to_owned()
    });
    let draft = RwSignal::new(None::<String>);
    let german = move || translation::language(ui) == "de";
    let input = NodeRef::<leptos::html::Input>::new();
    let trigger = NodeRef::<leptos::html::Button>::new();
    let restore_focus = RwSignal::new(false);
    Effect::new(move |_| {
        let current = name.get();
        if let Some(value) = draft.get_untracked()
            && browse::trimmed(&value) == current {
            draft.set(None);
        }
    });
    Effect::new(move |_| {
        if let Some(element) = input.get() {
            let _ = element.focus();
            element.select();
        }
    });
    Effect::new(move |_| {
        if let Some(button) = trigger.get()
            && restore_focus.get_untracked() {
            restore_focus.set(false);
            let _ = button.focus();
        }
    });
    view! {
        <div class="native-workspace-rename">
            <Show when=move||draft.get().is_none() fallback=move||view!{
                <form on:submit=move|event|{
                    event.prevent_default();
                    if let Some(value)=draft.get_untracked()
                        && !browse::trimmed(&value).is_empty() && browse::trimmed(&value)!=name.get_untracked() {
                        ui.run(json!({"action":"rename_workspace","id":id,"name":value}));
                    }
                }>
                    <label>{move||if german(){"Workspace-Name"}else{"Workspace name"}}
                    <input node_ref=input
                        maxlength="128" required disabled=move||ui.busy.get()
                        prop:value=move||draft.get().unwrap_or_default()
                        on:input=move|event|draft.set(Some(event_target_value(&event))) />
                    </label>
                    <button disabled=move||ui.busy.get()||draft.get().is_none_or(|value|browse::trimmed(&value).is_empty()||browse::trimmed(&value)==name.get())>
                        {move||if german(){"Namen speichern"}else{"Save workspace name"}}
                    </button>
                    <button type="button" disabled=move||ui.busy.get() on:click=move|_|draft.set(None)>
                        {move||if german(){"Abbrechen"}else{"Cancel rename"}}
                    </button>
                </form>
            }>
                <button node_ref=trigger class="workspace-action" disabled=move||ui.busy.get() on:click=move|_|{
                    restore_focus.set(true);
                    draft.set(Some(name.get_untracked()));
                }>
                    <Icon kind="Writing"/>{move||if german(){"Workspace umbenennen"}else{"Rename workspace"}}
                </button>
            </Show>
        </div>
    }
}

#[component]
fn DefaultWorkspace(ui: Ui, id: u64) -> impl IntoView {
    let active = move || ui.status.get()["defaultWorkspaceId"].as_u64() == Some(id);
    view! {
        <button class="native-default-workspace workspace-action" disabled=move||ui.busy.get()
            aria-pressed=move||active().to_string()
            on:click=move|_|{
                let next=(ui.status.get_untracked()["defaultWorkspaceId"].as_u64()!=Some(id)).then_some(id);
                ui.run(json!({"action":"set_default_workspace","id":next}));
            }>
            <Icon kind="Pin"/>
            {move||if translation::language(ui)=="de"{"Beim Entsperren öffnen"}else{"Open on unlock"}}
            <Show when=active><Icon kind="Check"/></Show>
        </button>
    }
}

#[path = "views_sidebar.rs"]
mod sidebar;

#[component]
pub fn Desktop(ui: Ui, open_settings: bool) -> impl IntoView {
    let initial = ui.status.get_untracked();
    let preferences = &initial["settings"];
    let tab = RwSignal::new(VIEW_NAMES.into_iter().find(|name| {
        preferences["startView"].as_str().is_some_and(|start| name.eq_ignore_ascii_case(start))
            && module_visible(preferences, name)
    }).unwrap_or("Library"));
    let expanded = RwSignal::new(preference("loklm:sidebar:pinned") != "0");
    let settings = RwSignal::new(open_settings);
    let panel = RwSignal::new(sidebar::Panel::Closed);
    let show_workspace_form = Callback::new(move |()| panel.set(sidebar::Panel::Create));
    let german = move || translation::language(ui) == "de";
    // A status line belongs to the view that produced it. Skip the first run so
    // a startup error is still visible.
    Effect::new(move |previous: Option<(&'static str, bool)>| {
        let current = (tab.get(), settings.get());
        if previous.is_some_and(|previous| previous != current) && !ui.busy.get_untracked() {
            ui.error.set(String::new());
            ui.message.set(String::new());
        }
        current
    });
    let last_activity = RwSignal::new(0.0);
    let activity = move || {
        let now = js_sys::Date::now();
        if now - last_activity.get_untracked() > 15000.0 && !ui.busy.get_untracked() {
            last_activity.set(now);
            spawn_local(async {
                let _ = request(json!({"action":"activity"})).await;
            });
        }
    };
    Effect::new(move |_| {
        let status = ui.status.get();
        if !module_visible(&status["settings"], tab.get_untracked()) {
            ui.close_document();
            tab.set("Library");
        }
        let theme = status["settings"]["theme"].as_str().unwrap_or("system");
        if let Some(window) = web_sys::window()
            && let Some(document) = window.document()
            && let Some(root) = document.document_element()
        {
            let light = theme == "light"
                || (theme == "system"
                    && window
                        .match_media("(prefers-color-scheme: light)")
                        .ok()
                        .flatten()
                        .is_some_and(|m| m.matches()));
            let _ = root.set_attribute("data-theme", if light { "light" } else { "dark" });
        }
    });
    view! {
        <header class="native-titlebar"><svg width="20" height="20" viewBox="0 0 64 64" aria-hidden="true"><rect x="14" y="22" width="36" height="30" rx="2" stroke="#F6F4EF" stroke-width="3" opacity=".4"/><rect x="11" y="17" width="36" height="30" rx="2" stroke="#F6F4EF" stroke-width="3" opacity=".7"/><rect x="8" y="12" width="36" height="30" rx="2" fill="#0B1B2B" stroke="#F6F4EF" stroke-width="3"/><circle cx="38" cy="20" r="2.6" fill="#7DD3FC"/></svg><span>"LOKLM"</span><activity_panel::Status ui=ui settings=settings/></header>
        <div class=move||if expanded.get(){"app-shell app-shell--expanded"}else{"app-shell"} on:pointerdown=move|_|activity() on:keydown=move|_|activity()>
            <sidebar::Sidebar ui=ui expanded=expanded settings=settings tab=tab panel=panel/>
            <main class="app-shell__main">
                <Show when=move||ui.status.with(|s|s["gpu"]["warming"]==true)>
                    <div class="native-feedback" role="status">
                        <button type="button" on:click=move|_|preparation::cancel_warmup()>
                            {move||if german(){"Modellvorbereitung abbrechen"}else{"Cancel model preparation"}}
                        </button>
                    </div>
                </Show>
                <Show when=move||ui.status.with(|s|s["backup"]==true)>
                    <p role="alert">{move||if german(){
                        "Tresorsicherung geöffnet. Änderungen am Tresor werden blockiert. Workspace-Daten können weiterhin geändert werden."
                    }else{
                        "Opened the vault backup. Vault changes are blocked. Workspace data can still be edited."
                    }}</p>
                </Show>
                <Show when=move||!ui.recovery.get().is_empty()><section class="recovery"><strong>{move||if german(){"Phrase sicher aufbewahren"}else{"Save your recovery phrase privately"}}</strong><pre>{move||ui.recovery.get()}</pre><button on:click=move|_|ui.recovery.set(String::new())>{move||if german(){"Phrase gespeichert"}else{"I saved the phrase"}}</button></section></Show>
                <div class="native-feedback" hidden=move||ui.error.get().is_empty()&&ui.message.get().is_empty()&&!ui.busy.get()&&!ui.activity.importing.get()&&!ui.activity.paused.get()>
                    <Show when=move||!ui.error.get().is_empty()><div class="error" role="alert">{move||shown(ui,&ui.error.get())}</div></Show>
                    <span role="status" style="overflow-wrap:anywhere">{move||{
                        if !ui.busy.get() {
                            return shown(ui,&ui.message.get());
                        }
                        if ui.activity.index.with(Option::is_some) && !ui.activity.importing.get() {
                            return activity_panel::summary(ui);
                        }
                        if ui.capture_state.get()==Capture::Discarding || ui.stop_pending.get() || (ui.speech_active.get() && ui.speech_cancelled.get())
                            || (ui.import_progress.get().is_some() && ui.import_cancelled.get()) {
                            return if german(){"Wird abgebrochen…"}else{"Stopping…"}.to_owned();
                        }
                        if ui.capture_state.get()==Capture::Active {
                            return if german(){"Mikrofonaufnahme"}else{"Microphone capture"}.to_owned();
                        }
                        if let Some(event) = ui.import_progress.get() {
                            let file = loklm_ui::batch::file_label(&event, german());
                            return if german(){format!("Import läuft… {file}")}else{format!("Importing… {file}")};
                        }
                        if german(){"Wird verarbeitet…"}else{"Working…"}.to_owned()
                    }}</span>
                    <Show when=move||ui.activity.paused.get()>
                        <button type="button" disabled=move||ui.busy.get() on:click=move|_|{
                            ui.activity.paused.set(false);
                            ui.activity.pending_imports.set(true);
                            ui.message.set(String::new());
                        }>{move||if german(){"Indexierung fortsetzen"}else{"Resume indexing"}}</button>
                    </Show>
                    <Show when=move||ui.activity.index.with(Option::is_some)>
                        <button type="button" on:click=move|_|ui.activity.details.set(true)>
                            {move||if german(){"Fortschritt anzeigen"}else{"View progress"}}
                        </button>
                    </Show>
                    <Show when=move||ui.busy.get()&&(ui.activity.index.with(Option::is_none)||ui.activity.importing.get())>
                        <button disabled=move||ui.capture_state.get()==Capture::Discarding||ui.stop_pending.get()||(ui.speech_active.get()&&ui.speech_cancelled.get())
                            ||(ui.import_progress.get().is_some()&&ui.import_cancelled.get())
                            on:click=move|_|ui.cancel()>{move||if ui.speech_active.get()||ui.import_progress.get().is_some(){
                                if german(){"Stopp"}else{"Stop"}
                            }else if german(){"Abbrechen"}else{"Cancel"}}</button>
                    </Show>
                </div>
                <div class="native-view" hidden=move||tab.get()!="Library"><Library ui=ui show_workspace_form=show_workspace_form active=Signal::derive(move||tab.get()=="Library"&&!settings.get()&&ui.document_page.with(Value::is_null))/></div>
                <div class="native-view" hidden=move||tab.get()!="Chat"><Chat ui=ui/></div>
                <div class="native-view" hidden=move||tab.get()!="Notes"><notes::Notes ui=ui active=Signal::derive(move||tab.get()=="Notes")/></div>
                <div class="native-view" hidden=move||tab.get()!="Todos"><tasks::Tasks ui=ui active=Signal::derive(move||tab.get()=="Todos")/></div>
                <div class="native-view" hidden=move||tab.get()!="Calendar"><calendar::Calendar ui=ui active=Signal::derive(move||tab.get()=="Calendar")/></div>
                <div class="native-view" hidden=move||tab.get()!="Writing"><writing::Writing ui=ui active=Signal::derive(move||tab.get()=="Writing")/></div>
                <div class="native-view" hidden=move||tab.get()!="Quiz"><quiz::Quiz ui=ui active=Signal::derive(move||tab.get()=="Quiz")/></div>
                <div class="native-view" hidden=move||tab.get()!="Transcription"><transcription::Transcription ui=ui active=Signal::derive(move||tab.get()=="Transcription"&&!settings.get()&&ui.document_page.with(Value::is_null))/></div>
                <div class="native-view" hidden=move||tab.get()!="Translation"><translation::Translation ui=ui active=Signal::derive(move||tab.get()=="Translation")/></div>
            </main>
        </div>
        <activity_panel::Notices ui=ui settings=settings/>
        <reader::Reader ui=ui/>
        <Settings ui=ui open=settings models_first=open_settings/>
    }
}

/// Lets each row menu read and toggle the pin without threading it through
/// the folder tree.
#[derive(Clone, Copy)]
struct OrganizationState(RwSignal<Value>);

#[component]
fn DocumentActions(
    ui: Ui,
    document: i64,
    generated: bool,
    title: String,
    summary_document: RwSignal<Option<(i64, String)>>,
) -> impl IntoView {
    let summary_title = title.clone();
    let export_title = title.clone();
    let open = RwSignal::new(false);
    let focused = RwSignal::new(0usize);
    let wrapper = NodeRef::<leptos::html::Div>::new();
    let trigger = NodeRef::<leptos::html::Button>::new();
    let refresh = NodeRef::<leptos::html::Button>::new();
    let replace = NodeRef::<leptos::html::Button>::new();
    let reindex = NodeRef::<leptos::html::Button>::new();
    let summary = NodeRef::<leptos::html::Button>::new();
    let german = move || translation::language(ui) == "de";
    let reveal = NodeRef::<leptos::html::Button>::new();
    let external = NodeRef::<leptos::html::Button>::new();
    let export = NodeRef::<leptos::html::Button>::new();
    let exporting = RwSignal::new(false);
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    let password = NodeRef::<leptos::html::Input>::new();
    let count = if generated { 5 } else { 8 };
    let workspace = ui.workspace().as_u64();
    let organization = use_context::<OrganizationState>().map(|state| state.0);
    let pinned = move || organization.is_some_and(|state| {
        state.with(|value| library_organization::metadata(value, &json!(document))["pinned"] == true)
    });
    let pin = NodeRef::<leptos::html::Button>::new();
    let toggle_pin = move || {
        let Some(organization) = organization else { return };
        let Some(id) = workspace else { return };
        if ui.busy.get_untracked() || ui.workspace().as_u64() != workspace { return; }
        let params = json!({"command":"pin","document":document,"pinned":!pinned()});
        let generation = ui.generation.get_untracked();
        ui.busy.set(true);
        ui.error.set(String::new());
        ui.message.set(String::new());
        spawn_local(async move {
            let response = request(json!({"action":"library_organization","workspace":id,"request":params})).await;
            if ui.generation.try_get_untracked() != Some(generation) || ui.workspace().as_u64() != workspace {
                return;
            }
            ui.busy.set(false);
            match response {
                Ok(value) => { let _ = organization.try_set(value["organization"].clone()); }
                Err(error) => ui.error.set(error),
            }
        });
    };
    let file_action = move |operation: Value| {
        if ui.workspace().as_u64()==workspace && !ui.busy.get_untracked() {
            ui.message.set(String::new());
            ui.run(json!({"action":"document_file","workspace":workspace,"document_id":document,
                "operation":operation,"german":german()}));
        }
    };
    Effect::new(move |_| {
        if let Some(element) = dialog.get() && exporting.get() && !element.open() {
            let _ = element.show_modal();
        }
    });
    let menu_id = format!("native-document-actions-{document}");
    let controls = menu_id.clone();
    let focus = move |index: usize| {
        focused.set(index);
        let button = [refresh, reveal, external, pin, export, replace, reindex, summary][8-count+index];
        if let Some(button) = button.get() {
            let _ = button.focus();
        }
    };
    let close = move || {
        open.set(false);
        if let Some(button) = trigger.get() {
            let _ = button.focus();
        }
    };
    Effect::new(move |_| {
        if ui.busy.get() {
            open.set(false);
        }
        if open.get() {
            focus(focused.get_untracked());
        }
    });
    if let Some(document) = web_sys::window().and_then(|window| window.document()) {
        let listener = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
            if open.get_untracked()
                && let Some(root) = wrapper.get_untracked()
                && let Some(target) = event
                    .target()
                    .and_then(|target| target.dyn_into::<web_sys::Node>().ok())
                && !root.contains(Some(&target))
            {
                open.set(false);
            }
        });
        let _ = document
            .add_event_listener_with_callback("pointerdown", listener.as_ref().unchecked_ref());
        let listener = StoredValue::new_local((document, listener));
        on_cleanup(move || {
            listener.with_value(|(document, listener)| {
                let _ = document.remove_event_listener_with_callback(
                    "pointerdown",
                    listener.as_ref().unchecked_ref(),
                );
            })
        });
    }
    view! {<div class="library__actions" node_ref=wrapper>
        <button type="button" class="library__row-menu-btn" node_ref=trigger aria-label=move||if german(){"Dokumentaktionen"}else{"Document actions"} aria-haspopup="menu" aria-expanded=move||open.get() aria-controls=controls disabled=move||ui.busy.get()
            on:click=move|_|{focused.set(0);open.update(|value|*value= !*value);}
            on:keydown=move|event|{if event.key()=="ArrowDown"||event.key()=="ArrowUp"{event.prevent_default();focused.set(if event.key()=="ArrowUp"{count-1}else{0});open.set(true);}}><Icon kind="More"/></button>
        <Show when=move||open.get()><div class="library__row-menu" id=menu_id.clone() role="menu" aria-label=title.clone()
            on:keydown=move|event|{let index=focused.get_untracked();match event.key().as_str(){"Escape"=>{event.prevent_default();event.stop_propagation();close();},"Tab"=>close(),"ArrowDown"=>{event.prevent_default();focus((index+1)%count);},"ArrowUp"=>{event.prevent_default();focus((index+count-1)%count);},"Home"=>{event.prevent_default();focus(0);},"End"=>{event.prevent_default();focus(count-1);},_=>{}}}>
            <Show when=move||!generated><button type="button" role="menuitem" tabindex="-1" node_ref=refresh disabled=move||ui.busy.get() on:focus=move|_|focused.set(0) on:click=move|_|{close();ui.revise_document(document,"refresh_document");}><Icon kind="Refresh"/>{move||if german(){"Aktualisieren"}else{"Refresh"}}</button>
                <button type="button" role="menuitem" tabindex="-1" node_ref=reveal on:focus=move|_|focused.set(1)
                    on:click=move|_|{close();file_action(json!("reveal"));}><Icon kind="Folder"/>{move||if german(){"Im Ordner anzeigen"}else{"Show in folder"}}</button>
                <button type="button" role="menuitem" tabindex="-1" node_ref=external on:focus=move|_|focused.set(2)
                    on:click=move|_|{close();file_action(json!("open"));}><Icon kind="External"/>{move||if german(){"Extern öffnen"}else{"Open externally"}}</button>
            </Show>
            <button type="button" role="menuitem" tabindex="-1" node_ref=pin disabled=move||ui.busy.get() on:focus=move|_|focused.set(count-5)
                on:click=move|_|{close();toggle_pin();}><Icon kind="Pin"/>{move||match (pinned(),german()) {
                    (false,false)=>"Pin to chat",(true,false)=>"Unpin from chat",
                    (false,true)=>"In Chat anheften",(true,true)=>"Aus Chat lösen",
                }}</button>
            <button type="button" role="menuitem" tabindex="-1" node_ref=export on:focus=move|_|focused.set(count-4)
                on:click=move|_|{close();exporting.set(true);}><Icon kind="Export"/>{move||if german(){"Exportieren…"}else{"Export…"}}</button>
            <button type="button" role="menuitem" tabindex="-1" node_ref=replace disabled=move||ui.busy.get() on:focus=move|_|focused.set(count-3) on:click=move|_|{close();ui.revise_document(document,"replace_document_source");}><Icon kind="Replace"/>{move||if german(){"Datei ersetzen…"}else{"Replace file…"}}</button>
            <button type="button" role="menuitem" tabindex="-1" node_ref=reindex disabled=move||ui.busy.get() title=move||if german(){"Textstellen neu erstellen. Anschließend den Workspace für die semantische Suche indexieren."}else{"Rebuild passages; use Index afterwards to update semantic search"} on:focus=move|_|focused.set(count-2) on:click=move|_|{close();ui.revise_document(document,"reindex_document");}><Icon kind="Reindex"/>{move||if german(){"Neu indexieren"}else{"Reindex"}}</button>
            <button type="button" role="menuitem" tabindex="-1" node_ref=summary on:focus=move|_|focused.set(count-1) on:click={let title=summary_title.clone();move|_|{close();summary_document.set(Some((document,title.clone())));}}><Icon kind="Summary"/>{move||if translation::language(ui)=="de"{"Zusammenfassung"}else{"Summary"}}</button>
        </div></Show>
        <Show when=move||exporting.get()>
            <dialog node_ref=dialog class="native-settings native-document-export"
                aria-label=move||if german(){"Dokument exportieren"}else{"Export document"}
                on:cancel=move|_:web_sys::Event|exporting.set(false)>
                <form on:submit=move|event|{
                    event.prevent_default();
                    if let Some(input)=password.get_untracked() {
                        let secret=input.value();
                        input.set_value("");
                        exporting.set(false);
                        file_action(json!({"export":{"password":secret}}));
                    }
                }>
                    <strong>{export_title.clone()}</strong>
                    <p>{move||if german(){"Die Kopie wird unverschlüsselt gespeichert. Wähle einen neuen Dateinamen."}else{"This copy will be unencrypted. Choose a new filename."}}</p>
                    <label>{move||if german(){"Passwort bestätigen"}else{"Confirm password"}}
                        <input type="password" node_ref=password required autocomplete="current-password"/>
                    </label>
                    <div class="toolbar ui-actions">
                        <button class="primary" type="submit">{move||if german(){"Exportieren"}else{"Export"}}</button>
                        <button type="button" on:click=move|_|exporting.set(false)>{move||if german(){"Abbrechen"}else{"Cancel"}}</button>
                    </div>
                </form>
            </dialog>
        </Show>
    </div>}
}

#[component]
fn Library(ui: Ui, show_workspace_form: Callback<()>, active: Signal<bool>) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let submitted = RwSignal::new(String::new());
    let summary_document = RwSignal::new(None::<(i64, String)>);
    let organization = RwSignal::new(Value::Null);
    provide_context(OrganizationState(organization));
    let folder_filter = RwSignal::new("all".to_owned());
    let order = RwSignal::new(browse::sort_order(&preference("loklm.librarySort")));
    let kinds = RwSignal::new(std::collections::BTreeSet::<&'static str>::new());
    let size = RwSignal::new(String::new());
    let status_filter = RwSignal::new("");
    let date_days = RwSignal::new(0_u16);
    let filters_open = RwSignal::new(false);
    let presentation = RwSignal::new(browse::view_mode(&preference("loklm.libraryViewMode")));
    let tree_expansion = RwSignal::new(std::collections::BTreeMap::<String, bool>::new());
    let german = move || translation::language(ui) == "de";
    let workspace = Memo::new(move |_| ui.status.get()["workspace"].as_u64());
    let dragging = file_drop::listen(ui, active, false, move |id, _| {
        ui.run(json!({"action":"import_dropped","workspace":ui.workspace(),"drop_id":id}));
    });
    let failed = Memo::new(move |_| ui.docs.with(|docs|
        docs.iter().filter(|doc| doc["status"]=="failed" && doc["chunk_count"]==0).count()
    ));
    let codebase = move || {
        let status = ui.status.get();
        status["workspaces"].as_array().into_iter().flatten()
            .any(|entry| entry["id"] == status["workspace"] && entry["type"] == "codebase")
    };
    Effect::new(move |_| {
        let _ = workspace.get();
        query.set(String::new());
        submitted.set(String::new());
        summary_document.set(None);
        filters_open.set(false);
        tree_expansion.set(Default::default());
        kinds.set(Default::default());
        size.set(String::new());
        status_filter.set("");
        date_days.set(0);
    });
    let date_limit = move || {
        let days = date_days.get();
        (days > 0).then(|| (js_sys::Date::now() / 1000.0) as i64 - i64::from(days) * 86_400)
    };
    // Electron sorts lowercase titles with the runtime's default locale.
    // Send only IDs so core can rank the entire match set before paging.
    let filename_order = Memo::new(move |_| {
        if order.get() != "filename" { return None; }
        let mut titles = ui.docs.with(|docs| docs.iter().filter_map(|doc| {
            let title: String = js_sys::JsString::from(doc["title"].as_str()?).to_lower_case().into();
            Some((doc["id"].as_i64()?, title))
        }).collect::<Vec<_>>());
        let locales = js_sys::Array::new();
        let options = js_sys::Object::new();
        titles.sort_by(|(_, a), (_, b)| js_sys::JsString::from(a.as_str())
            .locale_compare(b, &locales, &options).cmp(&0));
        Some(titles.into_iter().map(|(id, _)| id).collect::<Vec<_>>())
    });
    let search = move |text: String| {
        ui.hits.set(Vec::new());
        if text.is_empty() {
            ui.message.set(String::new());
        } else {
            let types = kinds.get_untracked();
            let bound = size.get_untracked();
            let ids = (!types.is_empty() || !bound.is_empty()).then(|| ui.docs.with_untracked(|docs| {
                docs.iter().filter(|doc| browse::matches_filters(doc, &types, &bound))
                    .filter_map(|doc| doc["id"].as_i64()).collect::<Vec<_>>()
            }));
            ui.run(json!({"action":"search","workspace":ui.workspace(),"query":text,
                "sort":order.get_untracked(),"added_after":date_limit(),"document_ids":ids,
                "filename_order":filename_order.get_untracked()}));
        }
    };
    // Drop the previous timer on edits, explicit submit, navigation or busy changes.
    // Once an in-flight request releases the dispatcher, schedule only the latest query.
    let searching = Memo::new(move |_| query.with(|value| !browse::trimmed(value).is_empty()));
    // Both confirmed disconnect and missing-copy removal can retire only a
    // subset of the current search hits. Kept entries remain searchable.
    Effect::new(move |_| {
        ui.docs.with(|docs| {
            if ui.hits.with_untracked(Vec::is_empty) { return; }
            let ids = docs.iter().filter_map(|doc|doc["id"].as_i64())
                .collect::<std::collections::BTreeSet<_>>();
            ui.hits.update(|hits| hits.retain(|hit|
                hit["document_id"].as_i64().is_some_and(|id|ids.contains(&id))));
        });
    });
    let current_results = move || searching.get() && submitted.get() == browse::trimmed(&query.get());
    let pending = Memo::new(move |_| browse::pending_search(
        workspace.get(), active.get(), ui.busy.get(), &query.get(), &submitted.get(),
    ));
    Effect::new(move |previous: Option<Option<gloo_timers::callback::Timeout>>| {
        drop(previous);
        let scheduled = pending.get()?;
        Some(gloo_timers::callback::Timeout::new(250, move || {
            if pending.try_get_untracked().flatten().as_ref() == Some(&scheduled) {
                let (_, text) = scheduled;
                submitted.set(text.clone());
                search(text);
            }
        }))
    });
    let filter_count = move || kinds.with(|set|set.len()) + usize::from(!size.get().is_empty())
        + usize::from(date_days.get()!=0) + usize::from(!searching.get() && !status_filter.get().is_empty());
    let repeat_search = move || {
        let text = submitted.get_untracked();
        if !text.is_empty() { search(text); }
    };
    let visible_documents = move || {
        let types = kinds.get();
        let bound = size.get();
        let state = organization.get();
        let filter = folder_filter.get();
        let status = status_filter.get();
        let after = date_limit();
        let by_id = state["documents"].as_array().into_iter().flatten()
            .filter_map(|row| Some((row["id"].as_i64()?, row)))
            .collect::<std::collections::BTreeMap<_, _>>();
        ui.docs.get().into_iter()
            .filter(|doc| browse::matches_filters(doc, &types, &bound) && browse::matches_browse(doc, status, after))
            .filter_map(|doc| {
                let options = by_id.get(&doc["id"].as_i64()?).copied().unwrap_or(&Value::Null);
                browse::matches_group(options, &filter).then(|| (doc, options.clone()))
            }).collect::<Vec<_>>()
    };
    view! {<section class="library">
        <Show when=move||dragging.get()><div class="native-library-drop" aria-hidden="true">
            {move||if german(){"Dokumente zum Importieren ablegen"}else{"Drop documents to import"}}
        </div></Show>
        <header class="native-library-header"><div><h1>{move||{let status=ui.status.get();let id=&status["workspace"];status["workspaces"].as_array().and_then(|a|a.iter().find(|w|&w["id"]==id)).and_then(|w|w["name"].as_str()).unwrap_or(if german(){"Bibliothek"}else{"Library"}).to_string()}}</h1><p class="muted">{move||{
            let count=ui.docs.with(Vec::len);
            match (german(),codebase()){
                (true,true)=>"Codebasis-Workspace".to_owned(),
                (false,true)=>"Codebase workspace".to_owned(),
                (true,false) if count==1=>"1 Dokument · Deine Quellen für Chat und Recherche".to_owned(),
                (false,false) if count==1=>"1 document · Your sources for chat and research".to_owned(),
                (true,false)=>format!("{count} Dokumente · Deine Quellen für Chat und Recherche"),
                (false,false)=>format!("{count} documents · Your sources for chat and research"),
            }
        }}</p></div><button class="primary" disabled=move||ui.busy.get()||workspace.get().is_none() on:click=move|_|ui.run(json!({"action":"import"}))>{move||if german(){"Dokumente importieren"}else{"Import documents"}}</button></header>
        <Show when=move||ui.status.with(|s|s["needsInitialIndex"]==true)
            && !ui.activity.importing.get() && ui.activity.index.with(Option::is_none)>
            <p class="muted">{move||{
                let large = ui.docs.with(|docs| docs.iter().fold(0u64, |total, doc|
                    total.saturating_add(doc["chunk_count"].as_u64().unwrap_or(0))) > 50_000);
                match (german(), large) {
                    (true, true) => "Über 50.000 Passagen. Für diesen Workspace die Stichwortsuche verwenden. Die native Indexierung unterstützt höchstens 50.000 ausstehende Passagen.",
                    (false, true) => "Over 50,000 passages. Use keyword search in this workspace. Native indexing supports at most 50,000 pending passages.",
                    (true, false) => "Die Stichwortsuche ist verfügbar. Für die semantische Suche unter Einstellungen ein Einbettungsmodell laden oder prüfen und „Workspace indexieren“ wählen. Vorhandene LanceDB-Vektoren werden nicht verwendet.",
                    (false, false) => "Keyword search is available. For semantic search, load or verify an embedding model in Settings and choose Index workspace. Existing LanceDB vectors are not used.",
                }
            }}</p>
        </Show>
        <MissingDocuments ui=ui/>
        <Show when=move||failed.get()!=0>
            <div class="native-library-failed" role="status">
                <span>{move||match (german(),failed.get()) {
                    (true,1)=>"1 Dokument konnte nicht indexiert werden".into(),
                    (false,1)=>"1 document could not be indexed".into(),
                    (true,count)=>format!("{count} Dokumente konnten nicht indexiert werden"),
                    (false,count)=>format!("{count} documents could not be indexed"),
                }}</span>
                <button disabled=move||ui.busy.get() on:click=move|_|ui.run(json!({"action":"retry_failed_imports","workspace":ui.workspace()}))>
                    {move||format!("{} ({})",if german(){"Alle wiederholen"}else{"Retry all"},failed.get())}
                </button>
            </div>
        </Show>
        <div class="native-library-searchbar library__search-row">
            <form class="native-search" on:submit=move|e|{
                e.prevent_default();
                if ui.busy.get_untracked() || workspace.get_untracked().is_none() { return; }
                let text=browse::trimmed(&query.get_untracked()).to_owned();
                submitted.set(text.clone());
                search(text);
            }>
                <input class="library__search-input" type="search" aria-label=move||if german(){"Dokumente durchsuchen"}else{"Search documents"}
                    placeholder=move||if german(){"Dokumente durchsuchen…"}else{"Search your documents…"}
                    disabled=move||workspace.get().is_none() prop:value=move||query.get() on:input=move|e|{
                        let value=event_target_value(&e);
                        if browse::trimmed(&value)!=submitted.get_untracked() {
                            submitted.set(String::new());
                            ui.hits.set(Vec::new());
                        }
                        query.set(value);
                    }/>
                <button disabled=move||ui.busy.get()||workspace.get().is_none()>{move||if german(){"Suchen"}else{"Search"}}</button>
                <Show when=move||searching.get()><button type="button" disabled=move||ui.busy.get() on:click=move|_|{
                    query.set(String::new()); submitted.set(String::new()); search(String::new());
                }>{move||if german(){"Suche leeren"}else{"Clear search"}}</button></Show>
            </form>
            <Show when=move||workspace.get().is_some()>
                <select class="native-library-sort" aria-label=move||if german(){"Sortierung"}else{"Sort"} disabled=move||ui.busy.get() prop:value=move||order.get() on:change=move|event|{
                        let selected=browse::sort_order(&event_target_value(&event));
                        order.set(selected);
                        remember("loklm.librarySort",selected);
                        let text=submitted.get_untracked();
                        if !text.is_empty(){search(text);}
                    }>
                        <option value="relevance">{move||if german(){"Relevanz"}else{"Relevance"}}</option>
                        <option value="filename">{move||if german(){"Dateiname"}else{"Filename"}}</option>
                        <option value="added">{move||if german(){"Importdatum"}else{"Date added"}}</option>
                    </select>
                <button type="button" class="library__filter-toggle native-library-filter-toggle" aria-controls="native-library-filters"
                    aria-expanded=move||filters_open.get().to_string() on:click=move|_|filters_open.update(|open|*open= !*open)>
                    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M21 4h-7M10 4H3M21 12h-9M8 12H3M21 20h-5M12 20H3M14 2v4M8 10v4M16 18v4"/></svg>
                    {move||if german(){"Filter"}else{"Filters"}}
                    <Show when=move||filter_count()!=0><span class="library__filter-count">{filter_count}</span></Show>
                </button>
            </Show>
        </div>
        <div hidden=move||searching.get()>
            <LibraryOrganization ui=ui organization=organization filter=folder_filter/>
        </div>
        <Show when=move||workspace.get().is_some()>
            <div id="native-library-filters" class="library__filters native-library-discovery" hidden=move||!filters_open.get()>
                <span class="library__filters-label">{move||if german(){"Typ"}else{"Type"}}</span>
                <div class="native-library-types" role="group" aria-label=move||if german(){"Dateityp"}else{"File type"}>
                    {["PDF","Markdown","Text","Code","DOCX","Image"].into_iter().map(|kind|view! {
                        <button type="button" disabled=move||ui.busy.get()
                            class=move||if kinds.with(|set|set.contains(kind)){"library__filter-chip library__filter-chip--active"}else{"library__filter-chip"}
                            aria-pressed=move||kinds.with(|set|set.contains(kind)).to_string()
                            on:click=move|_|{
                                kinds.update(|set|{if !set.remove(kind){set.insert(kind);}});
                                repeat_search();
                            }>{move||match (kind,german()) {("Image",true)=>"Bild",("DOCX",_)=>"Word",_=>kind}}</button>
                    }).collect_view()}
                </div>
                <span class="library__filters-sep" aria-hidden="true"></span>
                <label>{move||if german(){"Datum"}else{"Date"}}
                    <select disabled=move||ui.busy.get() prop:value=move||date_days.get().to_string() on:change=move|event|{
                        date_days.set(event_target_value(&event).parse().unwrap_or_default());
                        let text=submitted.get_untracked();
                        if !text.is_empty(){search(text);}
                    }>
                        <option value="0">{move||if german(){"Beliebig"}else{"Any time"}}</option>
                        <option value="7">{move||if german(){"Letzte 7 Tage"}else{"Last 7 days"}}</option>
                        <option value="30">{move||if german(){"Letzte 30 Tage"}else{"Last 30 days"}}</option>
                        <option value="365">{move||if german(){"Letztes Jahr"}else{"Last year"}}</option>
                    </select>
                </label>
                <label>{move||if german(){"Größe"}else{"Size"}}
                    <select disabled=move||ui.busy.get() prop:value=move||size.get() on:change=move|event|{
                        size.set(event_target_value(&event));
                        repeat_search();
                    }>
                        <option value="">{move||if german(){"Beliebig"}else{"Any size"}}</option>
                        <option value="small">"< 1 MB"</option>
                        <option value="medium">"1–10 MB"</option>
                        <option value="large">"> 10 MB"</option>
                    </select>
                </label>
                <Show when=move||!searching.get()>
                    <label>"Status"
                        <select prop:value=move||status_filter.get() on:change=move|event|{
                            status_filter.set(match event_target_value(&event).as_str() {
                                "ready"=>"ready", "failed"=>"failed", "indexing"=>"indexing", _=>"",
                            });
                        }>
                            <option value="">{move||if german(){"Alle"}else{"All"}}</option>
                            <option value="ready">{move||if german(){"Fertig"}else{"Ready"}}</option>
                            <option value="failed">{move||if german(){"Fehlgeschlagen"}else{"Failed"}}</option>
                            <option value="indexing">{move||if german(){"Indexierung"}else{"Indexing"}}</option>
                        </select>
                    </label>
                </Show>
            </div>
            <Show when=move||filter_count()!=0>
                <div class="library__search-summary native-library-filter-summary"><button type="button" class="library__reset-filters" disabled=move||ui.busy.get() on:click=move|_|{
                        kinds.set(Default::default());
                        size.set(String::new());
                        date_days.set(0);
                        status_filter.set("");
                        repeat_search();
                    }><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M18 6 6 18M6 6l12 12"/></svg>{move||format!("{} ({})",if german(){"Filter zurücksetzen"}else{"Clear filters"},filter_count())}</button></div>
            </Show>
            <Show when=move||!searching.get()>
                <div class="library__viewtoggle native-library-view-mode" role="group" aria-label=move||if german(){"Bibliotheksansicht"}else{"Library view"}>
                    {[("list","List","Liste"),("folder","Folders","Ordner"),("location","By location","Nach Speicherort")].into_iter().map(|(mode,en,de)|view!{
                        <button type="button" class=move||if presentation.get()==mode{"is-active"}else{""} aria-pressed=move||(presentation.get()==mode).to_string()
                            on:click=move|_|{
                                presentation.set(mode);
                                remember("loklm.libraryViewMode", if mode=="folder"{"folders"}else{mode});
                            }>{move||if german(){de}else{en}}</button>
                    }).collect_view()}
                </div>
            </Show>
        </Show>
        <Show when=move||workspace.get().is_none()>
            <section class="empty native-library-no-workspace">
                <h2>{move||if german(){"Kein Workspace geöffnet"}else{"No workspace open"}}</h2>
                <p>{move||if german(){"Wähle einen Workspace oder erstelle einen, um Dokumente zu importieren."}else{"Select or create a workspace to import documents."}}</p>
                <button type="button" class="primary" on:click=move|_|show_workspace_form.run(())>
                    {move||if german(){"Workspace erstellen"}else{"Create workspace"}}
                </button>
            </section>
        </Show>
        <Show when=move||workspace.get().is_some() && !searching.get()>
            {move||{
                let mut docs=visible_documents();
                let mode=presentation.get();
                let selected = order.get();
                // Manual folders exist independently of the files they contain.
                if docs.is_empty() && mode!="folder" {
                    return ().into_any();
                }
                if mode=="list" {
                    let locales = js_sys::Array::new();
                    let options = js_sys::Object::new();
                    crate::library_tree::sort_documents(&mut docs, if selected=="filename"{"filename"}else{"added"},
                        &|left,right|js_sys::JsString::from(left).locale_compare(right,&locales,&options).cmp(&0));
                    return view!{<LibraryTable ui=ui docs=docs summary_document=summary_document/>}.into_any();
                }
                let locales = js_sys::Array::new();
                let options = js_sys::Object::new();
                let _ = js_sys::Reflect::set(&options, &"sensitivity".into(), &"base".into());
                let _ = js_sys::Reflect::set(&options, &"numeric".into(), &true.into());
                let compare = |left: &str, right: &str|
                    js_sys::JsString::from(left).locale_compare(right, &locales, &options).cmp(&0);
                let (groups, loose) = if mode=="location" {
                    crate::library_tree::locations(
                        docs,
                        &ui.sync_folders.get(),
                        if german() { "Sonstige Dateien" } else { "Other files" },
                        selected, compare,
                    )
                } else {
                    crate::library_tree::virtual_folders(docs, &organization.get(), selected, compare)
                };
                let groups = groups.into_iter().map(|group|library_group(ui, group, summary_document, tree_expansion, true))
                    .collect_view();
                let unfiled = (!loose.is_empty()).then(|| {
                    view!{<LibraryTable ui=ui docs=loose summary_document=summary_document/>}
                });
                view! { {groups}{unfiled} }.into_any()
            }}
            <Show when=move||ui.docs.get().is_empty()><div class="empty">{move||if german(){"Noch keine Dokumente. Dateien per Drag-Drop importieren."}else{"No documents yet. Import files via drag-and-drop."}}</div></Show>
            <Show when=move||!ui.docs.get().is_empty() && visible_documents().is_empty()><div class="empty" role="status">{move||if german(){"Keine Dokumente entsprechen den aktiven Filtern."}else{"No documents match the active filters."}}</div></Show>
        </Show>
        <Show when=move||current_results()&&!ui.busy.get()&&ui.hits.get().is_empty()&&ui.error.get().is_empty()>
            <div class="empty" role="status">{move||if german(){"Keine passenden Quellen. Suche mit einem anderen Begriff."}else{"No matching sources. Try another word."}}</div>
        </Show>
        <Show when=move||current_results()&&!ui.hits.get().is_empty()>
            <section class="native-search-results">
                <h2>{move||format!("{} ({})",if german(){"Quellenabschnitte"}else{"Source passages"},ui.hits.with(|hits|hits.len()))}</h2>
                {move||ui.hits.get().into_iter().map(|h|{
                    let hit = h.clone();
                    let origin = ui.workspace();
                    let query = submitted.get_untracked();
                    let title=h["title"].as_str().unwrap_or_default().to_owned();
                    let generated=h["source_path"].as_str().is_some_and(|path|path.starts_with("loklm-generated:"));
                    view!{<div class="native-search-result">
                        <button class="hit" disabled=move||ui.busy.get() on:click=move|_|pdf_reader::open_saved(ui,&origin,&hit,&query)>
                            <strong>{title.clone()}</strong><p>{h["text"].as_str().unwrap_or("").chars().take(350).collect::<String>()}</p>
                        </button>
                        {h["document_id"].as_i64().map(|document|view!{
                            <DocumentActions ui=ui document=document generated=generated title=title summary_document=summary_document/>
                        })}
                    </div>}
                }).collect_view()}
            </section>
        </Show>
        <DocumentSummary ui=ui document=summary_document/>
        <WorkspaceStorage ui=ui/>
        <FolderSync ui=ui/>
    </section>}
}

fn library_group(
    ui: Ui,
    group: crate::library_tree::Group,
    summary_document: RwSignal<Option<(i64, String)>>,
    expansion: RwSignal<std::collections::BTreeMap<String, bool>>,
    initially_open: bool,
) -> AnyView {
    let count = group.file_count();
    let key = group.key;
    let location = key.strip_prefix("root:").map(str::to_owned);
    let open = expansion.with_untracked(|groups| groups.get(&key).copied().unwrap_or(initially_open));
    let children = group.children.into_iter()
        .map(|child| library_group(ui, child, summary_document, expansion, false))
        .collect_view();
    let docs = (!group.documents.is_empty()).then(|| {
        view! { <LibraryTable ui=ui docs=group.documents summary_document=summary_document /> }
    });
    view! {
        <details class="native-library-group" open=open on:toggle=move|event|{
            if let Some(element) = event.target().and_then(|target| target.dyn_into::<web_sys::HtmlElement>().ok()) {
                expansion.update(|groups| {groups.insert(key.clone(), element.has_attribute("open"));});
            }
        }>
            <summary title=location>{group.name} <span class="muted">{count}</span></summary>
            <div class="native-library-group__children">{children}{docs}</div>
        </details>
    }.into_any()
}

#[component]
fn LibraryTable(
    ui: Ui,
    docs: Vec<(Value, Value)>,
    summary_document: RwSignal<Option<(i64, String)>>,
) -> impl IntoView {
    let german = move || translation::language(ui) == "de";
    view! {
        <table class="library__table">
            <thead><tr>
                <th>{move||if german(){"Dokument"}else{"Document"}}</th>
                <th>{move||if german(){"Abschnitte"}else{"Passages"}}</th>
                <th>{move||if german(){"Typ"}else{"Type"}}</th>
                <th>{move||if german(){"Aktionen"}else{"Actions"}}</th>
            </tr></thead>
            <tbody>{docs.into_iter().map(|(doc, options)|{
                let id=doc["id"].as_i64().unwrap_or_default();
                let generated=doc["source_path"].as_str().is_some_and(|path|path.starts_with("loklm-generated:"));
                let title=doc["title"].as_str().unwrap_or_default().to_owned();
                let pinned=options["pinned"]==true;
                let status=doc["status"].as_str().unwrap_or_default().to_owned();
                let added=doc["added_at"].as_i64();
                let kind=if doc["mime_type"]=="text/html"{"HTML"}else{browse::kind(&doc)};
                let bytes=doc["byte_size"].as_u64();
                view! {<tr>
                    <td>
                        <button class="native-document-link" disabled=move||ui.busy.get()
                            on:click=move|_|ui.run(json!({"action":"document","workspace":ui.workspace(),"document_id":id,"offset":0}))>
                            {title.clone()}
                        </button>
                        {pinned.then(||view!{<span class="muted">{move||if german(){" · Angeheftet"}else{" · Pinned"}}</span>})}
                        <small class="muted native-document-meta">{move||{
                            let mut details=Vec::new();
                            if let Some(seconds)=added {
                                let date=js_sys::Date::new(&JsValue::from_f64(seconds as f64 * 1000.0));
                                let label:String=date.to_locale_date_string(if german(){"de-DE"}else{"en"},&js_sys::Object::new()).into();
                                details.push(format!("{} {label}",if german(){"Hinzugefügt"}else{"Added"}));
                            }
                            if let Some(value)=bytes {details.push(browse::format_bytes(value, german()));}
                            details.join(" · ")
                        }}</small>
                        {matches!(status.as_str(),"failed"|"pending"|"indexing"|"reembedding").then(||view!{
                            <span class="muted native-document-status">{move|| match (german(),status.as_str()) {
                                (true,"failed")=>"Fehlgeschlagen", (false,"failed")=>"Failed",
                                (true,_)=>"Indexierung", (false,_)=>"Indexing",
                            }}</span>
                        })}
                    </td>
                    <td>{doc["chunk_count"].to_string()}</td>
                    <td>{move||if kind=="Image" && german(){"Bild"}else{kind}}</td>
                    <td><DocumentActions ui=ui document=id generated=generated title=title summary_document=summary_document/></td>
                </tr>}
            }).collect_view()}</tbody>
        </table>
    }
}

#[component]
fn WorkspaceStorage(ui: Ui) -> impl IntoView {
    let workspace = Memo::new(move |_| ui.status.get()["workspace"].as_u64());
    let reading = RwSignal::new(false);
    let data = RwSignal::new(None::<Result<Value, String>>);
    let german = move || translation::language(ui) == "de";
    let opened = RwSignal::new(false);
    let revision = RwSignal::new(0_u64);
    Effect::new(move |_| {
        let id = workspace.get();
        let open = opened.get();
        let busy = ui.busy.get();
        let request_revision = revision.get_untracked().wrapping_add(1);
        revision.set(request_revision);
        if let Some(id) = id && open && !busy {
            data.set(None);
            reading.set(true);
            spawn_local(async move {
                let result = request(json!({"action":"workspace_storage","workspace":id})).await;
                if revision.try_get_untracked() == Some(request_revision) {
                    data.set(Some(result));
                    reading.set(false);
                }
            });
        } else {
            data.set(None);
            reading.set(false);
        }
    });
    view! {
        <Show when=move||workspace.get().is_some()>
            <details class="native-organize-panel" open=move||opened.get() on:toggle=move|event|{
                if let Some(details)=event.target().and_then(|target|target.dyn_into::<web_sys::HtmlElement>().ok()){
                    opened.set(details.has_attribute("open"));
                }
            }>
                <summary>{move||if german(){"Speicherdetails"}else{"Storage details"}}</summary>
                <Show when=move||reading.get()><p role="status">{move||if german(){"Wird geladen…"}else{"Loading…"}}</p></Show>
                {move||match data.get() {
                    Some(Ok(value))=>view! {
                        <dl class="native-library-storage">
                            <dt>{if german(){"Dokumente"}else{"Documents"}}</dt><dd>{value["documents"].to_string()}</dd>
                            <dt>{if german(){"Erfasste Quelldaten"}else{"Recorded source sizes"}}</dt><dd title=format!("{} B",value["sourceBytes"])>{browse::format_bytes(value["sourceBytes"].as_u64().unwrap_or_default(), german())}</dd>
                            <dt>{if german(){"Verschlüsselte Datenbank"}else{"Encrypted database"}}</dt><dd title=format!("{} B",value["databaseBytes"])>{browse::format_bytes(value["databaseBytes"].as_u64().unwrap_or_default(), german())}</dd>
                            <dt>{if german(){"Gespeicherte native Vektoren"}else{"Stored native vectors"}}</dt><dd>{value["storedNativeVectors"].to_string()}</dd>
                            <dt>{if german(){"Enthaltene Vektordaten"}else{"Vector payload included"}}</dt><dd title=format!("{} B",value["vectorPayloadBytes"])>{browse::format_bytes(value["vectorPayloadBytes"].as_u64().unwrap_or_default(), german())}</dd>
                            {value["plaintextVectorFileBytes"].as_i64().map(|bytes|view!{
                                <dt>{if german(){"Vektordatei im Klartext"}else{"Plaintext vector file"}}</dt><dd title=format!("{bytes} B")>{browse::format_bytes(bytes as u64, german())}</dd>
                            })}
                            {value["legacyIndexBytes"].as_u64().filter(|n|*n!=0).map(|bytes|view!{
                                <dt>{if german(){"Beibehaltene Electron-Indizes"}else{"Retained Electron indexes"}}</dt>
                                <dd title=format!("{bytes} B")>{browse::format_bytes(bytes, german())}</dd>
                            })}
                            {value["journalBytes"].as_u64().filter(|n|*n!=0).map(|bytes|view!{
                                <dt>{if german(){"SQLite-Hilfsdateien"}else{"SQLite journal and shared files"}}</dt>
                                <dd title=format!("{bytes} B")>{browse::format_bytes(bytes, german())}</dd>
                            })}
                            <dt>{if german(){"Geschlossen"}else{"At rest"}}</dt>
                            <dd title=format!("{} B",value["atRestBytes"])>
                                {if value["estimatedClosed"]==true{"≈ "}else{""}}
                                {browse::format_bytes(value["atRestBytes"].as_u64().unwrap_or_default(), german())}
                            </dd>
                            <dt>{if german(){"Geöffnet"}else{"While open"}}</dt>
                            <dd title=format!("{} B",value["openBytes"])>{browse::format_bytes(value["openBytes"].as_u64().unwrap_or_default(), german())}</dd>
                            <dt>{if german(){"Vektorkopie beim Öffnen entschlüsseln"}else{"Decrypt vector copy on open"}}</dt>
                            <dd>{format!("{} ms",value["estDecryptOnOpenMs"])}</dd>
                        </dl>
                        <p class="muted">{match (german(),value["encrypted"]==true) {
                            (true,true)=>"Datenbankseiten werden bei Zugriff entschlüsselt. Es entsteht keine separate Vektorkopie.",
                            (false,true)=>"Database pages decrypt on demand. Opening creates no separate vector copy.",
                            (true,false)=>"Native Vektoren liegen in einer separaten Klartextdatei. Dokumenttext bleibt verschlüsselt.",
                            (false,false)=>"Native vectors use a separate plaintext file. Document text stays encrypted.",
                        }}</p>
                        {(value["partial"]==true).then(||view!{
                            <p role="status">{if german(){"Einige Dateien konnten nicht erfasst werden. Die Summen sind unvollständig."}else{"Some files could not be measured. Totals are incomplete."}}</p>
                        })}
                    }.into_any(),
                    Some(Err(error))=>view!{<p class="error" role="alert">{rejection(ui,&error)}</p>}.into_any(),
                    None=>().into_any(),
                }}
            </details>
        </Show>
    }
}

#[component]
fn FolderSync(ui: Ui) -> impl IntoView {
    let removing = RwSignal::new(None::<(Value, String)>);
    let disconnect_dialog = NodeRef::<leptos::html::Dialog>::new();
    let workspace = Memo::new(move |_| ui.status.get()["workspace"].clone());
    let german = move || translation::language(ui) == "de";
    let scope = ui.sync_folder_scope;
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    let selected = RwSignal::new(std::collections::BTreeSet::<String>::new());
    let codebase = move || {
        let value = ui.status.get();
        value["workspaces"].as_array().into_iter().flatten()
            .any(|entry| entry["id"] == value["workspace"] && entry["type"] == "codebase")
    };
    Effect::new(move |_| {
        let pending = removing.get();
        let valid = pending.as_ref().is_some_and(|(owner, path)|
            *owner == workspace.get() && ui.sync_folders.with(|roots|roots.contains(path)));
        if pending.is_some() && !valid { removing.set(None); }
        if let Some(element) = disconnect_dialog.get() {
            if valid && !element.open() { let _ = element.show_modal(); }
            if !valid && element.open() { element.close(); }
        }
    });
    Effect::new(move |_| {
        let picking = scope.get();
        selected.set(picking["selected"].as_array().into_iter().flatten()
            .filter_map(Value::as_str).map(str::to_owned).collect());
        if let Some(window) = dialog.get() {
            if !picking.is_null() && !window.open() {
                let _ = window.show_modal();
            } else if picking.is_null() && window.open() {
                window.close();
            }
        }
    });
    let save_scope = move |directories: Vec<String>| {
        if !ui.busy.get_untracked() {
            ui.run(json!({"action":"save_sync_folder_directories","workspace":ui.workspace(),
                "path":scope.get_untracked()["path"],"directories":directories}));
        }
    };
    view! {
        <Show when=move||!workspace.get().is_null()>
            <details class="native-organize-panel">
                <summary>{move||if german(){"Synchronisierte Ordner"}else{"Synced folders"}}</summary>
                <div class="toolbar">
                    <button disabled=move||ui.busy.get() on:click=move|_|ui.run(json!({"action":"connect_sync_folder","workspace":ui.workspace()}))>
                        {move||if german(){"Ordner verbinden"}else{"Connect folder"}}
                    </button>
                    <button disabled=move||ui.busy.get()||ui.sync_folders.get().is_empty()
                        on:click=move|_|{ui.sync_receipt.set(Value::Null);ui.run(json!({"action":"sync_folders","workspace":ui.workspace()}));}>
                        {move||if german(){"Jetzt synchronisieren"}else{"Sync now"}}
                    </button>
                </div>
                <ul>{move||ui.sync_folders.get().into_iter().map(|path|{
                    let name=path.clone();
                    let scope_path=path.clone();
                    view!{<li><span class="filename">{path}</span>
                        <Show when=codebase><button type="button" disabled=move||ui.busy.get()
                            on:click={let scope_path=scope_path.clone();move|_|ui.run(json!({"action":"sync_folder_directories",
                                "workspace":ui.workspace(),"path":scope_path}))}>
                            {move||if german(){"Verzeichnisse auswählen"}else{"Choose directories"}}
                        </button></Show>
                        <button disabled=move||ui.busy.get() on:click=move|_|removing.set(Some((ui.workspace(),name.clone())))>
                            {move||if german(){"Verbindung trennen"}else{"Disconnect"}}
                        </button></li>}
                }).collect_view()}</ul>
                {move||{
                    let receipt=ui.sync_receipt.get();
                    if receipt.is_null(){return ().into_any();}
                    let errors=receipt["errors"].as_array().cloned().unwrap_or_default();
                    let summary = if german() {
                        format!("{} importiert, {} aktualisiert, {} unverändert, {} neuerdings nicht verfügbar.",receipt["imported"],receipt["refreshed"],receipt["unchanged"],receipt["missing"])
                    } else {
                        format!("{} imported, {} refreshed, {} unchanged, {} newly missing.",receipt["imported"],receipt["refreshed"],receipt["unchanged"],receipt["missing"])
                    };
                    view!{<p role="status">{summary}</p>
                        <ul>{errors.into_iter().filter_map(|error|error.as_str().map(str::to_owned)).map(|error|view!{<li class="error">{error}</li>}).collect_view()}</ul>}.into_any()
                }}
            </details>
            <dialog node_ref=disconnect_dialog class="native-settings native-workspace-delete" aria-labelledby="disconnect-title"
                on:cancel=move|_:web_sys::Event|removing.set(None)>
                <h2 id="disconnect-title">{move||if german(){"Ordner trennen?"}else{"Disconnect folder?"}}</h2>
                <p>{move||removing.get().map(|(_,path)|if german(){
                    format!("„{path}“ trennen und seine indexierten Kopien entfernen? Originaldateien und Kopien aus anderen verbundenen Ordnern bleiben erhalten.")
                }else{
                    format!("Disconnect “{path}” and delete its indexed copies? Original files and copies covered by another connected folder are kept.")
                })}</p>
                <div class="toolbar">
                    <button type="button" autofocus on:click=move|_|removing.set(None)>{move||if german(){"Abbrechen"}else{"Cancel"}}</button>
                    <button type="button" class="native-danger" disabled=move||ui.busy.get() on:click=move|_|{
                        if let Some((owner,path))=removing.get_untracked()
                            && owner==ui.workspace() && ui.sync_folders.with_untracked(|roots|roots.contains(&path)) {
                            ui.sync_receipt.set(Value::Null);
                            ui.run(json!({"action":"disconnect_sync_folder","workspace":owner,"path":path}));
                        }
                        removing.set(None);
                    }>{move||if german(){"Trennung bestätigen"}else{"Confirm disconnect"}}</button>
                </div>
            </dialog>
            <dialog node_ref=dialog class="native-settings native-directory-scope"
                aria-label=move||if german(){"Verzeichnisse zum Indexieren"}else{"Directories to index"}
                on:cancel=move|event:web_sys::Event|{
                    event.prevent_default();
                    if !ui.busy.get_untracked() && scope.get_untracked()["mode"]=="edit" {
                        scope.set(Value::Null);
                    }
                }>
                <h2>{move||if german(){"Verzeichnisse zum Indexieren"}else{"Directories to index"}}</h2>
                <p class="filename">{move||scope.get()["path"].as_str().unwrap_or_default().to_owned()}</p>
                <Show when=move||!ui.error.get().is_empty()>
                    <p class="error" role="alert">{move||shown(ui,&ui.error.get())}</p>
                </Show>
                <Show when=move||scope.get()["governed"]==true fallback=move||view!{
                    <fieldset>
                        <legend>{move||if german(){"Unterverzeichnisse auf oberster Ebene"}else{"Top-level directories"}}</legend>
                        {move||scope.get()["directories"].as_array().cloned().unwrap_or_default()
                            .into_iter().filter_map(|value|value.as_str().map(str::to_owned)).map(|directory|{
                                let checked=directory.clone();
                                let target=directory.clone();
                                view!{<label class="settings-row">
                                    <input type="checkbox" disabled=move||ui.busy.get()
                                        prop:checked=move||selected.with(|values|values.contains(&checked))
                                        on:change=move|event|selected.update(|values|{
                                            if event_target_checked(&event){values.insert(target.clone());}
                                            else{values.remove(&target);}
                                        })/>
                                    <span>{directory}</span>
                                </label>}
                            }).collect_view()}
                    </fieldset>
                    <div class="toolbar ui-actions">
                        <button type="button" class="primary" disabled=move||ui.busy.get()||selected.with(|values|values.is_empty())
                            on:click=move|_|save_scope(selected.with_untracked(|values|values.iter().cloned().collect()))>
                            {move||if german(){"Auswahl indexieren"}else{"Index selected directories"}}
                        </button>
                        <Show when=move||scope.get()["mode"]=="add">
                            <button type="button" disabled=move||ui.busy.get() on:click=move|_|save_scope(Vec::new())>
                                {move||if german(){"Alles indexieren"}else{"Index everything"}}
                            </button>
                        </Show>
                        <Show when=move||scope.get()["mode"]=="edit">
                            <button type="button" disabled=move||ui.busy.get() on:click=move|_|scope.set(Value::Null)>
                                {move||if german(){"Abbrechen"}else{"Cancel"}}
                            </button>
                        </Show>
                    </div>
                }>
                    <p>{move||if german(){".gitignore legt fest, welche Verzeichnisse indexiert werden."}else{".gitignore controls which directories are indexed."}}</p>
                </Show>
                <Show when=move||scope.get()["mode"]=="edit" && scope.get()["governed"]==true>
                    <button type="button" disabled=move||ui.busy.get() on:click=move|_|scope.set(Value::Null)>
                        {move||if german(){"Schließen"}else{"Close"}}
                    </button>
                </Show>
            </dialog>
        </Show>
    }
}

#[component]
fn ConversationSources(ui: Ui) -> impl IntoView {
    let open = RwSignal::new(false);
    let selected = move || {
        ui.conversation_page.get()["conversation"]["active_document_ids"]
            .as_array().cloned().unwrap_or_default()
    };
    let active_id = Memo::new(move |_| ui.conversation_page.get()["conversation"]["id"].clone());
    Effect::new(move |_| {
        let _ = active_id.get();
        open.set(false);
    });
    view! {
        <Show when=move||!ui.conversation_page.get()["conversation"]["id"].is_null()>
            <div class="native-chat-controls">
                <button type="button" aria-expanded=move||open.get().to_string()
                    disabled=move||ui.busy.get() on:click=move|_|open.update(|value|*value= !*value)>
                    {move||{let count=selected().len();let de=translation::language(ui)=="de";match (count,de){
                        (0,false)=>"Sources: all documents".to_owned(),(0,true)=>"Quellen: alle Dokumente".to_owned(),
                        (_,false)=>format!("Sources: {count} selected"),(_,true)=>format!("Quellen: {count} ausgewählt"),
                    }}}
                </button>
                <Show when=move||open.get()>
                    <fieldset><legend>{move||if translation::language(ui)=="de"{"Dokumente in dieser Unterhaltung verwenden"}else{"Use documents in this conversation"}}</legend>
                        <button type="button" disabled=move||ui.busy.get()||selected().is_empty()
                            on:click=move|_|ui.run(json!({"action":"set_conversation_documents","workspace":ui.workspace(),"id":ui.conversation(),"documents":[]}))>{move||if translation::language(ui)=="de"{"Alle Dokumente verwenden"}else{"Use all documents"}}</button>
                        <div class="toolbar">
                            {move||ui.docs.get().into_iter().map(|doc|{
                                let id=doc["id"].clone();
                                let checked_id=id.clone();
                                view!{<label><input type="checkbox" disabled=move||ui.busy.get()
                                    prop:checked=move||selected().contains(&checked_id)
                                    on:change=move|_|{
                                        let mut documents=selected();
                                        if documents.contains(&id) {documents.retain(|value|*value!=id);}
                                        else {documents.push(id.clone());}
                                        ui.run(json!({"action":"set_conversation_documents","workspace":ui.workspace(),"id":ui.conversation(),"documents":documents}));
                                    }/>{doc["title"].as_str().unwrap_or_default().to_owned()}</label>}
                            }).collect_view()}
                        </div>
                    </fieldset>
                </Show>
            </div>
        </Show>
    }
}

#[component]
fn PipelinePanel(ui: Ui, #[prop(optional)] saved: Option<Vec<Value>>) -> impl IntoView {
    use loklm_ui::pipeline;
    let german = move || translation::language(ui) == "de";
    let streaming = saved.is_none();
    let rows = Signal::derive(move || saved.clone().unwrap_or_else(|| ui.pipeline.get()));
    let pending = Memo::new(move |_| streaming && ui.answering.get() && ui.answer.with(String::is_empty));
    view! {
        <Show when=move||ui.status.with(|s|s["settings"]["showPipelineSteps"]==true) && rows.with(|r|!r.is_empty())>
            <details class="native-answer-pipeline">
                <summary>
                    <span>{move||if german(){"Verarbeitung"}else{"Pipeline"}}</span>
                    <span aria-live="polite">{move||pipeline::summary(&rows.get(), pending.get(), german())}</span>
                </summary>
                <ol>{move||rows.get().iter().map(|row|{
                    let de = german();
                    let label = pipeline::stage(row, de);
                    let detail = pipeline::detail(row, de);
                    let timing = pipeline::time(row, pending.get(), de);
                    view!{<li>
                        <span>{label}<small>{detail}</small></span>
                        <span>{timing}</span>
                    </li>}
                }).collect_view()}</ol>
            </details>
        </Show>
    }
}

#[component]
fn Chat(ui: Ui) -> impl IntoView {
    let drafts = ui.chat_drafts;
    let message_rows = Memo::new(move |_| {
        let workspace = ui.status.with(|s| s["workspace"].as_u64());
        ui.conversation_page.with(|page| loklm_ui::workflows::ChatRows::from_page(workspace, page))
    });
    let german = move || translation::language(ui) == "de";
    let language = RwSignal::new("auto".to_string());
    let submit = move || {
        let workspace = ui.workspace();
        let query = drafts.with_untracked(|d| d.question().to_owned());
        if ui.busy.get_untracked() || workspace.is_null() || organizer_blank(&query) {
            return;
        }
        if query.len() > 4096 {
            ui.error.set(if german() {
                "Die Frage darf höchstens 4096 Bytes lang sein."
            } else {
                "The question must be at most 4096 bytes."
            }.into());
            return;
        }
        ui.run(json!({
            "action":"ask",
            "request_id":drafts.with_untracked(|d|d.current.retry),
            "workspace":workspace,
            "conversation":ui.conversation(),
            "query":query,
            "language":answer_language_payload(&language.get_untracked()),
        }));
        drafts.update(|d| d.edit(String::new()));
    };
    let rename = RwSignal::new(false);
    let title = RwSignal::new(String::new());
    let remove = RwSignal::new(Value::Null);
    let confirm = NodeRef::<leptos::html::Dialog>::new();
    Effect::new(move |_| {
        let open = !remove.get().is_null();
        if let Some(dialog) = confirm.get() {
            if open && !dialog.open() { let _ = dialog.show_modal(); }
            if !open && dialog.open() { dialog.close(); }
        }
    });
    // At most one open translate panel, keyed by message id as the original.
    let translate_open = RwSignal::new(Value::Null);
    let translate_target = RwSignal::new(translation::language(ui).to_string());
    // The original TranslationPanel mounts with the UI language each time it
    // opens. Keep a choice while one panel stays open (including across a
    // global cancel), but start a newly opened or reopened panel fresh.
    Effect::new(move |previous: Option<Value>| {
        let open = translate_open.get();
        if previous.is_some_and(|previous| previous != open) {
            translate_target.set(untrack(|| translation::language(ui)).to_string());
        }
        open
    });
    // Confirmation belongs to the displayed page. Drafts follow durable selections.
    let current = RwSignal::new((Value::Null, Value::Null));
    Effect::new(move |_| {
        let key = (
            ui.status.get()["workspace"].clone(),
            ui.conversation_page.get()["conversation"]["id"].clone(),
        );
        if current.get_untracked() != key {
            // A global cancel clears and reloads the same conversation; the
            // original panel survives its own Stop, so only an actual
            // workspace or conversation change closes it.
            let (old_workspace, old_conversation) = current.get_untracked();
            if key.0 != old_workspace || (!key.1.is_null() && key.1 != old_conversation && !old_conversation.is_null()) {
                translate_open.set(Value::Null);
            }
            current.set(key);
            rename.set(false);
            remove.set(Value::Null);
        }
    });
    view! {<div class="chat-workspace">
        <aside class="chat-history native-history" aria-label=move||if german(){"Chatverlauf"}else{"Conversation history"}>
            <button disabled=move||ui.busy.get()||ui.status.get()["workspace"].is_null() on:click=move|_|ui.run(json!({"action":"create_conversation","workspace":ui.workspace(),"name":""}))>{move||if german(){"Neuer Chat"}else{"New chat"}}</button>
            <Show when=move||ui.conversations.with(|c|c["items"].as_array().is_none_or(Vec::is_empty))>
                <p>{move||if german(){"Noch keine Unterhaltungen."}else{"No conversations yet."}}</p>
            </Show>
            {move||ui.conversations.get()["items"].as_array().cloned().unwrap_or_default().into_iter().map(|c|{
                let id=c["id"].as_i64().unwrap_or_default();
                let name=loklm_ui::workflows::conversation_title(&c,german());
                view!{
                    <div class="native-history-row">
                        <button title=name.clone() disabled=move||ui.busy.get()
                            aria-current=move||ui.conversation_page.with(|p|(p["conversation"]["id"]==id).then_some("true"))
                            on:click=move|_|ui.run(json!({"action":"select_conversation","workspace":ui.workspace(),"id":id}))>
                            {name.clone()}<small>{{
                                let count = c["message_count"].as_u64().unwrap_or_default();
                                let label = match (german(), count) {
                                    (true, 1) => "Nachricht",
                                    (true, _) => "Nachrichten",
                                    (false, 1) => "message",
                                    (false, _) => "messages",
                                };
                                format!("{count} {label}")
                            }}</small>
                        </button>
                        <button disabled=move||ui.busy.get() aria-label=move||if german(){"Löschen"}else{"Delete"}
                            on:click=move|_|remove.set(json!(id))>
                            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
                                <path d="M3 6h18M9 6V3h6v3M5 6l1 15h12l1-15M10 10v7m4-7v7"/>
                            </svg>
                        </button>
                    </div>
                }
            }).collect_view()}
            <Show when=move||ui.conversations.with(|c|c["total"].as_u64().unwrap_or(0)>50)><div class="toolbar"><button disabled=move||ui.busy.get()||ui.conversations.get()["offset"].as_u64().unwrap_or(0)==0 on:click=move|_|ui.run(json!({"action":"list_conversations","workspace":ui.workspace(),"offset":ui.conversations.get_untracked()["offset"].as_u64().unwrap_or(0).saturating_sub(50)}))>{move||if german(){"Vorherige Chats"}else{"Previous chats"}}</button><button disabled=move||{let c=ui.conversations.get();ui.busy.get()||c["offset"].as_u64().unwrap_or(0)+50>=c["total"].as_u64().unwrap_or(0)} on:click=move|_|ui.run(json!({"action":"list_conversations","workspace":ui.workspace(),"offset":ui.conversations.get_untracked()["offset"].as_u64().unwrap_or(0)+50}))>{move||if german(){"Weitere Chats"}else{"More chats"}}</button></div></Show>
        </aside>
        <section class="chat">
        <header class="chat__header"><h1 class="chat__header-title">{move||ui.conversation_page.with(|page|loklm_ui::workflows::conversation_title(&page["conversation"],german()))}</h1><button disabled=move||ui.busy.get()||ui.conversation_page.get().is_null() on:click=move|_|{title.set(ui.conversation_page.get_untracked()["conversation"]["title"].as_str().unwrap_or("").into());rename.update(|v|*v= !*v);}>{move||if german(){"Umbenennen"}else{"Rename"}}</button><button disabled=move||ui.busy.get()||ui.conversation_page.get().is_null() on:click=move|_|remove.set(ui.conversation())>{move||if german(){"Chat löschen"}else{"Delete chat"}}</button></header>
        <ConversationSources ui=ui/>
        <Show when=move||rename.get()><form class="toolbar native-chat-controls" on:submit=move|e|{e.prevent_default();ui.run(json!({"action":"rename_conversation","workspace":ui.workspace(),"id":ui.conversation(),"name":title.get_untracked()}));rename.set(false);} ><input aria-label=move||if german(){"Chattitel"}else{"Conversation title"} prop:value=move||title.get() on:input=move|e|title.set(event_target_value(&e))/><button disabled=move||ui.busy.get()>{move||if german(){"Titel speichern"}else{"Save title"}}</button></form></Show>
        <dialog node_ref=confirm class="native-settings native-confirm native-chat-delete"
            aria-labelledby="chat-delete-title" aria-describedby="chat-delete-description"
            on:cancel=move|_:web_sys::Event|remove.set(Value::Null)>
            <h2 id="chat-delete-title">{move||if german(){"Chat löschen?"}else{"Delete chat?"}}</h2>
            <p id="chat-delete-description">{move||{
                let target = remove.get();
                let page = ui.conversation_page.get();
                let list = ui.conversations.get();
                let chat = list["items"].as_array().and_then(|items|items.iter().find(|c|c["id"]==target))
                    .unwrap_or(&page["conversation"]);
                let name = loklm_ui::workflows::conversation_title(chat,german());
                if german() {
                    format!("„{name}“ und alle Nachrichten löschen? Dokumente in der Bibliothek und Originaldateien bleiben unverändert.")
                } else {
                    format!("Delete “{name}” and its messages? Library documents and original files remain unchanged.")
                }
            }}</p>
            <div class="native-confirm__actions">
                <button type="button" autofocus on:click=move|_|remove.set(Value::Null)>
                    {move||if german(){"Chat behalten"}else{"Keep chat"}}
                </button>
                <button type="button" class="native-danger" disabled=move||ui.busy.get() on:click=move|_|{
                    ui.run(json!({"action":"remove_conversation","workspace":ui.workspace(),"id":remove.get_untracked()}));
                    remove.set(Value::Null);
                }>{move||if german(){"Chat endgültig löschen"}else{"Confirm chat deletion"}}</button>
            </div>
        </dialog>
        <div class="chat__messages"><div class="chat__inner">
            <Show when=move||ui.conversation_page.get()["has_older"]==true><button disabled=move||ui.busy.get() on:click=move|_|ui.run(json!({"action":"select_conversation","workspace":ui.workspace(),"id":ui.conversation(),"before":ui.conversation_page.get_untracked()["messages"][0]["id"]}))>{move||if german(){"Ältere Nachrichten"}else{"Older messages"}}</button></Show>
            <Show when=move||ui.conversation_page.get()["is_latest"]==false><button disabled=move||ui.busy.get() on:click=move|_|ui.run(json!({"action":"select_conversation","workspace":ui.workspace(),"id":ui.conversation()}))>{move||if german(){"Neueste Nachrichten"}else{"Latest messages"}}</button></Show>
            {move||message_rows.with(|page|page.messages.iter().enumerate().map(|(index,m)|{let text=m["content"].as_str().unwrap_or("").to_string();let citations=m["citations"].as_array().cloned().unwrap_or_default();let hits=m["hits"].as_array().cloned().unwrap_or_default();let saved_answer=std::sync::Arc::new(text.clone());let saved_workspace=ui.workspace();let (cited,saved)=loklm_ui::answer_parts::sources(&text,&citations,&hits);let has_saved=!saved.is_empty();let source_count={let mut docs:Vec<_>=saved.iter().map(|(_,h)|h["document_id"].clone()).collect();docs.sort_by_key(|v|v.as_i64());docs.dedup();docs.len()};let user=m["role"]=="user";let metrics=(m["role"]=="assistant" && m["metrics"]["ttft_ms"].is_u64()).then(||m["metrics"].clone());let can_copy=m["role"]=="assistant"&&!text.is_empty();let copy_text=text.clone();let copy_id=m["id"].clone();let translate_id=m["id"].clone();let panel_id=m["id"].clone();let panel_text=text.clone();let can_regenerate=can_copy&&page.latest&&index+1==page.messages.len();view!{<article aria-label=move||if user{if german(){"Du"}else{"You"}}else{"LokLM"} class=if user{"chat__message-row bubble bubble--user native-message--user"}else{"chat__message-row bubble bubble--assistant"}>
                {m["pipeline"].as_array().filter(|rows|!user && !rows.is_empty()).map(|rows|view!{<PipelinePanel ui=ui saved=rows.clone()/>})}
                <div class="native-message-content">{if user { view!{<span>{text}</span>}.into_any() } else { answer_view(text,citations,hits,ui).into_any() }}</div><Show when=move||can_copy><div class="chat__msg-actions" role="toolbar" aria-label=move||if german(){"Nachrichtenaktionen"}else{"Message actions"}><button type="button" class="chat__msg-action" aria-label=move||if german(){"Kopieren"}else{"Copy"} title=move||if german(){"Kopieren"}else{"Copy"} on:click={let text=copy_text.clone();let id=copy_id.clone();move|_|ui.copy_message(id.clone(),&text)}><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/></svg></button><button type="button" class="chat__msg-action" aria-label=move||translation::text(ui).action_translate title=move||translation::text(ui).action_translate on:click={let id=translate_id.clone();move|_|translate_open.update(|open|{if *open==id{*open=Value::Null}else{*open=id.clone()}})}><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m5 8 6 6"/><path d="m4 14 6-6 2-3"/><path d="M2 5h12"/><path d="M7 2h1"/><path d="m22 22-5-10-5 10"/><path d="M14 18h6"/></svg></button><Show when=move||can_regenerate><button type="button" class="chat__msg-action" aria-label=move||if german(){"Neu generieren"}else{"Regenerate"} title=move||if german(){"Neu generieren"}else{"Regenerate"} disabled=move||ui.busy.get() on:click=move|_|ui.regenerate(language.get_untracked())><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 11a9 9 0 0 1 15-6.7L21 7M21 3v4h-4M21 13a9 9 0 0 1-15 6.7L3 17M7 17H3v4"/></svg></button></Show></div></Show><Show when={let id=panel_id.clone();move||can_copy&&translate_open.get()==id}><translation::TranslatePanel ui=ui content=panel_text.clone() open=translate_open target=translate_target/></Show><Show when=move||has_saved><details class="native-saved-sources"><summary class="chat__grounding">{move||match (cited,german(),source_count){(true,false,1)=>"1 cited source".to_string(),(true,false,n)=>format!("{n} cited sources"),(true,true,1)=>"1 zitierte Quelle".to_string(),(true,true,n)=>format!("{n} zitierte Quellen"),(false,false,n)=>format!("Provided sources · {n}"),(false,true,n)=>format!("Quellen im Kontext · {n}")}}</summary>{saved.clone().into_iter().map(|(number,h)|{let title=h["title"].as_str().map(str::to_string).unwrap_or_else(||format!("{} {}",if german(){"Dokument"}else{"Document"},h["document_id"]));let answer=saved_answer.clone();let workspace=saved_workspace.clone();view!{<button type="button" class="chat__sources-pop-item" disabled=move||ui.busy.get() on:click=move|_|pdf_reader::open_saved(ui,&workspace,&h,&answer)><span class="chat__sources-pop-index">{number}</span><span class="chat__sources-pop-name">{title}</span></button>}}).collect_view()}</details></Show>{metrics.map(|data|view!{<div class="chat__metrics">{move||loklm_ui::workflows::metrics_label(&data,german())}</div>})}</article>}}).collect_view())}
            <Show when=move||ui.conversation_page.get()["messages"].as_array().is_none_or(|a|a.is_empty())&&!ui.answering.get()><div class="chat__messages-empty">
                <svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7zM14 2v4a2 2 0 0 0 2 2h4M10 9H8M16 13H8M16 17H8"/></svg>
                <h2>{move||match (german(),ui.docs.with(Vec::is_empty)) {
                    (true,true)=>"Beginne mit deinen Quellen",(false,true)=>"Start with your sources",
                    (true,false)=>"Was möchtest du herausfinden?",(false,false)=>"What would you like to explore?",
                }}</h2>
                <p>{move||match (german(),ui.docs.with(Vec::is_empty)) {
                    (true,true)=>"Importiere Dokumente in der Bibliothek. Danach kannst du hier Fragen dazu stellen.",
                    (false,true)=>"Import documents in Library, then return here to ask questions about them.",
                    (true,false)=>"Stelle Fragen, vergleiche Ideen oder finde Details in deinen Dokumenten. Wähle Quellen in der Seitenleiste, um die Suche einzugrenzen.",
                    (false,false)=>"Ask a question, compare ideas or find details in your documents. Choose sources in the sidebar to narrow your search.",
                }}</p>
                <Show when=move||!ui.docs.with(Vec::is_empty)>
                    <div class="chat__prompts">{[("Summarize the main ideas","Fasse die wichtigsten Ideen zusammen"),("Compare the key findings","Vergleiche die zentralen Erkenntnisse"),("What questions should I explore next?","Welche Fragen sollte ich als Nächstes untersuchen?")].into_iter().map(|(en,de)|view!{
                        <button type="button" disabled=move||ui.busy.get() on:click=move|_|drafts.update(|d|d.edit(if german(){de}else{en}.to_owned()))>{move||if german(){de}else{en}}</button>
                    }).collect_view()}</div>
                </Show>
            </div></Show>
            <Show when=move||ui.answering.get() && drafts.with(ChatDrafts::show_pending_question)>
                <article class="chat__message-row bubble bubble--user native-message--user"><div class="native-message-content">{move||ui.pending_question.get()}</div></article>
            </Show>
            <Show when=move||ui.answering.get()><article class="native-message">
                <PipelinePanel ui=ui/>
                <span class="muted" role="status">{move||match (ui.answer.with(String::is_empty),translation::language(ui)=="de") {
                    (true,true) => "Antwort wird vorbereitet…",
                    (true,false) => "Preparing answer…",
                    (false,true) => "Vorläufige Antwort · Quellen werden geprüft",
                    (false,false) => "Provisional answer · checking citations",
                }}</span>
                <div class="native-message-content">{move||ui.answer.get()}</div>
            </article></Show>
        </div></div>
        <form class="chat__input-wrap native-composer" on:submit=move|event|{
            event.prevent_default();
            submit();
        }>
            <textarea class="chat__input" aria-describedby="composer-hint" aria-label=move||if german(){"Nachricht"}else{"Message"} placeholder=move||if german(){"Stelle eine Frage zu deinen Dokumenten."}else{"Ask a question about your documents."}
                prop:value=move||drafts.with(|d|d.current.text.clone()) on:input=move|event|drafts.update(|d|d.edit(event_target_value(&event)))
                on:keydown=move|event|{
                    if event.key()=="Enter" && !event.is_composing() && event.key_code()!=229
                        && !event.shift_key() && !event.ctrl_key() && !event.meta_key() && !event.alt_key()
                    {
                        event.prevent_default();
                        submit();
                    }
                }
                rows="2"></textarea>
            <div class="toolbar">
                <Show when=move||drafts.with(ChatDrafts::has_alternate)>
                    <button type="button" disabled=move||ui.busy.get() on:click=move|_|drafts.update(ChatDrafts::swap)>
                        {move||if german(){"Entwurf wechseln"}else{"Switch draft"}}
                    </button>
                </Show>
                <select aria-label=move||if german(){"Antwortsprache"}else{"Answer language"} prop:value=move||language.get() on:change=move|e|language.set(event_target_value(&e))>
                    <option value="auto">{move||if german(){"Kontoeinstellung"}else{"Account preference"}}</option>
                    <option value="en">"English"</option><option value="de">"Deutsch"</option>
                </select>
                <button class="primary" disabled=move||ui.busy.get()||drafts.with(|d|organizer_blank(&d.current.text))||ui.status.get()["workspace"].is_null()>
                    {move||match (german(), drafts.with(|d| d.current.retry.is_some())) {
                        (true, true) => "Erneut versuchen",
                        (false, true) => "Retry",
                        (true, false) => "Senden",
                        (false, false) => "Send",
                    }}
                </button>
            </div>
            <p id="composer-hint" class="chat__input-hint">{move||if german(){"Enter zum Senden · Shift+Enter für eine neue Zeile"}else{"Enter to send · Shift+Enter for a new line"}}</p>
        </form>
    </section></div>}
}

#[component]
pub fn GpuChooser(ui: Ui) -> impl IntoView {
    let german = move || translation::language(ui) == "de";
    let available = move || ui.status.with(loklm_ui::preparation_state::gpu_supported);
    let selected_key = move || {
        let selected = ui.status.get()["gpu"]["selected"].clone();
        match (
            selected["backend"].as_str(),
            selected["registry_index"].as_u64(),
        ) {
            (Some(backend), Some(index)) => format!("{backend}:{index}"),
            _ => String::new(),
        }
    };
    view! {
        <button disabled=move||ui.busy.get()||!available() on:click=move|_|{
            if !ui.busy.get_untracked() {
                ui.run(json!({"action":"discover_gpu","workspace":ui.workspace()}));
            }
        }>{move||if german(){"GPUs suchen"}else{"Find GPUs"}}</button>
        <Show when=move||ui.status.get()["gpu"]["inventory_current"]==true>
            <p class="muted">{move||{
                let status = ui.status.get();
                match (status["gpu"]["preferred"]["name"].as_str(), german()) {
                    (Some(name),true) => format!("Bevorzugte GPU gemäß den gespeicherten Einstellungen · {name}"),
                    (Some(name),false) => format!("Preferred GPU from saved settings · {name}"),
                    (None,true) => "Keine passende GPU gefunden. Andere GPU auswählen oder die Einstellung unter Erweitert ändern.".into(),
                    (None,false) => "No matching GPU found. Select another GPU or change the preference in Advanced.".into(),
                }
            }}</p>
            <button disabled=move||{
                let status=ui.status.get();
                let gpu=&status["gpu"];
                ui.busy.get() || gpu["preferred"].is_null() || gpu["preferred"]["device"]==gpu["selected"]
            } on:click=move|_|{
                let status=ui.status.get_untracked();
                let device=&status["gpu"]["preferred"]["device"];
                if !ui.busy.get_untracked() && device.is_object() {
                    ui.run(json!({"action":"select_gpu","workspace":status["workspace"],"revision":status["gpu"]["revision"],
                        "backend":device["backend"],"registry_index":device["registry_index"]}));
                }
            }>{move||if german(){"Bevorzugte GPU verwenden"}else{"Use preferred GPU"}}</button>
        </Show>
        <label for="gpu-device">"GPU"</label>
        <select id="gpu-device" disabled=move||ui.busy.get()||!available()||ui.status.get()["gpu"]["inventory_current"]!=true
            prop:value=selected_key on:change=move|event|{
                let key=event_target_value(&event);
                let status=ui.status.get_untracked();
                let chosen=status["gpu"]["devices"].as_array().and_then(|devices|devices.iter().find(|d|
                    format!("{}:{}",d["device"]["backend"].as_str().unwrap_or(""),d["device"]["registry_index"].as_u64().unwrap_or(u64::MAX))==key));
                if !ui.busy.get_untracked() && let Some(device)=chosen {
                    ui.run(json!({"action":"select_gpu","workspace":ui.workspace(),"revision":status["gpu"]["revision"],
                        "backend":device["device"]["backend"],"registry_index":device["device"]["registry_index"]}));
                }
            }>
            <option value="" disabled=true>{move||if german(){"GPU auswählen"}else{"Select a GPU"}}</option>
            {move||ui.status.get()["gpu"]["devices"].as_array().cloned().unwrap_or_default().into_iter().map(|d|{
                let value=format!("{}:{}",d["device"]["backend"].as_str().unwrap_or(""),d["device"]["registry_index"].as_u64().unwrap_or(u64::MAX));
                let label=format!("{} — {}",d["name"].as_str().unwrap_or("GPU"),d["description"].as_str().unwrap_or(""));
                view!{<option value=value>{label}</option>}
            }).collect_view()}
        </select>
    }
}

#[component]
fn RetrievalPreparation(ui: Ui, role: &'static str) -> impl IntoView {
    let german = move || translation::language(ui) == "de";
    let choice = Memo::new(move |_| ui.status.with(|s| s["gpu"]["preparation"][role].clone()));
    let label = |profile: &Value| match profile.as_str() {
        Some("bge") => "BGE-M3",
        Some("qwen_embedding") => "Qwen3 embedding",
        Some("reranker") => "BGE reranker",
        _ => "",
    };
    let save = move |enabled: bool| {
        if ui.busy.get_untracked() { return; }
        let status = ui.status.get_untracked();
        ui.run(json!({"action":"remember_retrieval_model","role":role,"enabled":enabled,
            "workspace":status["workspace"],"gpu_revision":status["gpu"]["revision"]}));
    };
    view! {
        <Show when=move||choice.with(|c|c["saved"].is_string()||c["loaded"].is_string())>
            <div class="toolbar">
                <Show when=move||choice.with(|c|c["saved"].is_string())>
                    <span>{move||{
                        let name=label(&choice.get()["saved"]);
                        if german(){format!("Für die Vorbereitung gespeichert · {name}")}else{format!("Saved for preparation · {name}")}
                    }}</span>
                    <button disabled=move||ui.busy.get()||ui.status.with(|s|s["backup"]==true)
                        on:click=move|_|save(false)>{move||{
                            let name=label(&choice.get()["saved"]);
                            if german(){format!("{name} nicht mehr vorbereiten")}else{format!("Forget saved {name} file")}
                        }}</button>
                </Show>
                <Show when=move||choice.with(|c|c["loaded"].is_string()&&c["matches"]!=true)>
                    <button disabled=move||ui.busy.get()||ui.status.with(|s|s["backup"]==true)
                        on:click=move|_|save(true)>{move||{
                            let c=choice.get();
                            let name=label(&c["loaded"]);
                            match (german(),c["saved"].is_string()) {
                                (true,true)=>format!("Gespeicherte Datei durch geladenes Modell ersetzen · {name}"),
                                (false,true)=>format!("Replace saved file with loaded {name}"),
                                (true,false)=>format!("{name} für die Vorbereitung speichern"),
                                (false,false)=>format!("Remember {name} for preparation"),
                            }
                        }}</button>
                </Show>
            </div>
        </Show>
    }
}

#[component]
fn GpuModels(ui: Ui) -> impl IntoView {
    let german = move || translation::language(ui) == "de";
    let memory = move |data: &Value| {
        let gib = |key: &str| data[key].as_u64().map(|n| n as f64 / 1_073_741_824.0);
        match (gib("free_bytes"), gib("total_bytes")) {
            (Some(free), Some(total)) if total > 0.0 => {
                if german() { format!("{free:.1} von {total:.1} GiB frei").replace('.', ",") }
                else { format!("{free:.1} of {total:.1} GiB available") }
            }
            _ => if german() { "Unbekannt" } else { "Unknown" }.to_owned(),
        }
    };
    let available = move || ui.status.with(loklm_ui::preparation_state::gpu_supported);
    view! {
        <dl class="native-system-info">
            <dt>{move||if german(){"Arbeitsspeicher"}else{"System memory"}}</dt>
            <dd>{move||memory(&ui.status.get()["gpu"]["system_memory"])}</dd>
            <dt>{move||if german(){"Sprachmodell"}else{"Generation model"}}</dt>
            <dd>{move||{
                let status=ui.status.get();
                let llm=&status["ollamaLlm"];
                let name=if llm["source"]=="ollama" {
                    format!("Ollama · {}", llm["model"].as_str().unwrap_or("—"))
                }else{"Qwen3.5-4B".into()};
                let state=if status["generation"]["ready"]==true {
                    if german(){"bereit"}else{"ready"}
                }else if german(){"nicht bereit"}else{"not ready"};
                format!("{name} · {state}")
            }}</dd>
            <dt>{move||if german(){"Kontextlimit"}else{"Context limit"}}</dt>
            <dd>{move||{
                let tokens = ui.status.get()["ollamaLlm"]["contextTokens"].as_u64().unwrap_or(8192);
                if german(){format!("{tokens} Token")}else{format!("{tokens} tokens")}
            }}</dd>
            <dt>{move||if german(){"Neubewertung"}else{"Reranking"}}</dt>
            <dd>{move||{
                let status=ui.status.get();
                if status["settings"]["rerankerEnabled"]==false {
                    if german(){"Aus"}else{"Off"}
                }else if status["models"]["reranker"]==true {
                    if german(){"Bereit"}else{"Ready"}
                }else if german(){"Nicht bereit"}else{"Not ready"}
            }}</dd>
        </dl>
        <button disabled=move||ui.busy.get() on:click=move|_|ui.run(json!({"action":"refresh_system_status"}))>
            {move||if german(){"Status aktualisieren"}else{"Refresh status"}}
        </button>
        <h2>{move||if german(){"Lokale Modelle"}else{"Local models"}}</h2>
        <p class="muted">{move||if german(){"Wähle eine GPU und dann deine vorhandenen LokLM-Modelldateien."}else{"Choose a GPU, then select your existing LokLM model files."}}</p>
        <Show when=move||!available()><p role="status">{move||if german(){"Diese Version kann keine lokalen GPU-Modelle laden."}else{"This build has no supported GPU backend. Model loading is unavailable."}}</p></Show>
        <GpuChooser ui=ui/>
        <p class="muted">{move||{
            let status=ui.status.get();
            status["gpu"]["devices"].as_array().and_then(|devices|devices.iter().find(|d|d["device"]==status["gpu"]["selected"]))
                .map(|d|format!("{} · {}",if german(){"GPU-Speicher bei der Suche"}else{"GPU memory at discovery"},memory(d)))
                .unwrap_or_else(||if german(){"Zum Laden eine GPU suchen und auswählen."}else{"Find GPUs and select one to enable model loading."}.into())
        }}</p>
        <p class="muted">{move||if german(){"Erfolgreich geladene Dateien und die GPU werden im Tresor gespeichert und nach dem Entsperren automatisch vorbereitet. Entferne gespeicherte Dateien unten oder deaktiviere das Laden bei Bedarf."}else{"Successfully loaded files and their GPU are saved in the vault for automatic preparation after unlock. Forget saved files below or turn off on-demand Chat to stop preparing them."}}</p>
        <div class="toolbar">{[("generator","Qwen3.5-4B"),("bge","BGE-M3"),("qwen_embedding","Qwen3 embedding"),("reranker","BGE reranker")].into_iter().map(|(kind,label)|view!{
            <button disabled=move||ui.busy.get()||!available()||ui.status.get()["gpu"]["selected"].is_null()||(kind=="reranker"&&ui.status.get()["ollamaReranker"]["allowBundled"]!=true)
                on:click=move|_|ui.run(json!({"action":"load_model","kind":kind,"workspace":ui.workspace(),"gpu_revision":ui.status.get_untracked()["gpu"]["revision"]}))>{move||if german(){format!("{label} laden")}else{format!("Load {label}")}}</button>
        }).collect_view()}
            <button disabled=move||ui.busy.get()||ui.status.get()["workspace"].is_null()||ui.status.get()["models"]["embedding"]!=true
                on:click=move|_|ui.run(json!({"action":"index","workspace":ui.workspace()}))>{move||if german(){"Workspace indexieren"}else{"Index workspace"}}</button>
            <button disabled=move||ui.busy.get() on:click=move|_|ui.run(json!({"action":"unload_models"}))>{move||if german(){"Modelle entladen"}else{"Unload models"}}</button>
        </div>
        <RetrievalPreparation ui=ui role="embedding"/>
        <RetrievalPreparation ui=ui role="reranker"/>
        <Show when=move||ui.status.get()["models"]["generator"]==true || ui.status.get()["generation"]["on_demand"]==true>
            <label class="settings-row">
                <input type="checkbox" disabled=move||ui.busy.get()
                    prop:checked=move||ui.status.get()["generation"]["on_demand"]==true
                    on:change=move|event|ui.run(json!({"action":"set_generator_on_demand","enabled":event_target_checked(&event)}))/>
                {move||if translation::language(ui)=="de"{"Antwortmodell bei Bedarf laden"}else{"Keep generation model available on demand"}}
            </label>
            <Show when=move||ui.status.get()["generation"]["on_demand"]==true && ui.status.get()["models"]["generator"]!=true>
                <p role="status">{move||if translation::language(ui)=="de"{"Antwortmodell für Bedarf vorbereitet."}else{"Generation model prepared for on-demand use."}}</p>
                <button disabled=move||ui.busy.get()||!available()||ui.status.get()["gpu"]["selected"].is_null()
                    on:click=move|_|ui.run(json!({"action":"load_model","kind":"prepared_generator",
                        "workspace":ui.workspace(),"gpu_revision":ui.status.get_untracked()["gpu"]["revision"]}))>
                    {move||if german(){"Gespeichertes Modell jetzt laden"}else{"Load saved model now"}}
                </button>
            </Show>
        </Show>
        {move||["generator","embedding","reranker"].into_iter().filter_map(|kind|{
            let report=ui.status.get()["gpu"]["loaded"][kind].clone();
            report["name"].as_str().map(|name|{
                let layers = report["requested_layers"].as_u64().unwrap_or_default();
                let weights = report["allocated_weight_bytes"].as_u64().unwrap_or_default() as f64 / 1_048_576.0;
                let summary = if german() {
                    format!("{kind} auf {name} · {layers} Schichten angefordert · {weights:.0} MiB Gewichte")
                } else {
                    format!("{kind} loaded on {name} · {layers} layers requested · {weights:.0} MiB weights")
                };
                view!{<p>{summary}</p>}
            })
        }).collect_view()}
    }
}

#[component]
fn RerankingMode(ui: Ui, mode: RwSignal<String>, id: &'static str) -> impl IntoView {
    let german = move || translation::language(ui) == "de";
    view! {
        <label for=id>{move||if german(){"Suchtreffer neu bewerten"}else{"Rerank search results"}}</label>
        <select id=id prop:value=move||mode.get() disabled=move||ui.busy.get()
            on:change=move|event|mode.set(event_target_value(&event))>
            <option value="auto">{move||if german(){"Automatisch"}else{"Automatic"}}</option>
            <option value="always">{move||if german(){"Immer"}else{"Always"}}</option>
            <option value="off">{move||if german(){"Aus"}else{"Off"}}</option>
        </select>
        <p class="muted" role="status">{move||{
            let status = ui.status.get();
            let saved = saved_reranking_mode(&status);
            if mode.get() != saved {
                return if german(){"Änderung zum Übernehmen speichern."}else{"Save settings to apply this change."};
            }
            match (status["ollamaReranker"]["decision"].as_str(), german()) {
                (Some("disabled"), true) => "Neubewertung aus. Die kombinierte Suche bleibt verfügbar.",
                (Some("disabled"), false) => "Reranking is off. Hybrid search remains available.",
                (Some("external"), true) => "Ollama übernimmt die Neubewertung unabhängig vom lokalen GPU-Speicher.",
                (Some("external"), false) => "Ollama handles reranking independently of local GPU memory.",
                (Some("low-vram"), true) => "Automatisch übersprungen bei höchstens 4,5 GiB GPU-Speicher.",
                (Some("low-vram"), false) => "Automatic mode skips reranking on GPUs with 4.5 GiB or less.",
                (Some("gpu-unavailable"), true) => "Für lokale Neubewertung unter System eine GPU auswählen.",
                (Some("gpu-unavailable"), false) => "Select a GPU in System for local reranking.",
                (Some("manual"), true) => "Bei wenig GPU-Speicher kann der Modellwechsel Antworten verzögern.",
                (Some("manual"), false) => "Switching models on a low-memory GPU can delay answers.",
                (Some("auto"), true) => "Lokale Neubewertung ist mit dieser GPU möglich.",
                (Some("auto"), false) => "The selected GPU supports automatic reranking.",
                (_, true) => "GPU-Speicher unbekannt. Lokale Neubewertung bleibt aus.",
                (_, false) => "GPU memory is unknown. Local reranking stays off.",
            }
        }}</p>
    }
}

fn saved_reranking_mode(status: &Value) -> &'static str {
    if status["settings"]["rerankerEnabled"] == false {
        "off"
    } else if status["settings"]["rerankerPolicy"] == "always" {
        "always"
    } else {
        "auto"
    }
}

#[component]
fn Settings(ui: Ui, open: RwSignal<bool>, models_first: bool) -> impl IntoView {
    let show_models = StoredValue::new(models_first);
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    let theme = RwSignal::new("system".to_string());
    let show_pipeline = RwSignal::new(false);
    let minutes = RwSignal::new("15".to_string());
    let language = RwSignal::new("de".to_string());
    let answer_language = RwSignal::new("auto".to_string());
    let week_starts_on = RwSignal::new("1".to_string());
    let reranking = RwSignal::new("auto".to_owned());
    let chunk_size = RwSignal::new("2000".to_owned());
    let overlap = RwSignal::new("200".to_owned());
    let depth = RwSignal::new("10".to_owned());
    let retrieval_changed = RwSignal::new(false);
    let context = RwSignal::new("auto".to_owned());
    let context_changed = RwSignal::new(false);
    let placement = RwSignal::new("auto".to_owned());
    let placement_changed = RwSignal::new(false);
    let valid_chunks = move || {
        let size = chunk_size.get().parse::<usize>().unwrap_or_default();
        let tail = overlap.get().parse::<usize>().unwrap_or(501);
        (500..=8000).contains(&size) && tail <= 500 && tail < size
    };
    let retention = RwSignal::new("keep".to_owned());
    let retention_changed = RwSignal::new(false);
    let section = RwSignal::new("General");
    // Each tab shares one scroll container. Start at its heading on a
    // switch or reopen, without moving focus while settings are edited.
    let panel = NodeRef::<leptos::html::Div>::new();
    Effect::new(move |_| {
        let _ = section.get();
        if open.get() && let Some(panel) = panel.get() {
            panel.set_scroll_top(0);
        }
    });
    let display_name = RwSignal::new(String::new());
    let current_password = RwSignal::new(String::new());
    let new_password = RwSignal::new(String::new());
    let confirmation = RwSignal::new(String::new());
    let recovery_password = RwSignal::new(String::new());
    let german = move || translation::language(ui) == "de";
    let start_view = RwSignal::new("library".to_owned());
    let modules = RwSignal::new(Value::Null);
    Effect::new(move |_| {
        let shown = open.get();
        if let Some(element) = dialog.get() {
            if shown && !element.open() {
                section.set(if !show_models.get_value() {
                    "General"
                } else if ui.status.with_untracked(loklm_ui::preparation_state::needs_provider_setup) {
                    "Advanced"
                } else {
                    "System"
                });
                show_models.set_value(false);
                current_password.set(String::new());
                new_password.set(String::new());
                confirmation.set(String::new());
                recovery_password.set(String::new());
                let s = ui.status.get_untracked();
                display_name.set(s["displayName"].as_str().unwrap_or_default().into());
                theme.set(s["settings"]["theme"].as_str().unwrap_or("system").into());
                show_pipeline.set(s["settings"]["showPipelineSteps"] == true);
                language.set(translation::language(ui).into());
                let start = s["settings"]["startView"].as_str().unwrap_or("library");
                start_view.set(if s["settings"]["modules"][start] == false { "library" } else { start }.into());
                retention.set(s["settings"]["conversationSwitch"].as_str().unwrap_or("keep").into());
                retention_changed.set(false);
                modules.set(s["settings"]["modules"].as_object().cloned().map(Value::Object).unwrap_or_else(||json!({})));
                reranking.set(saved_reranking_mode(&s).into());
                let retrieval = &s["settings"]["retrieval"];
                chunk_size.set(retrieval["chunkSize"].as_u64().unwrap_or(2000).to_string());
                overlap.set(retrieval["chunkOverlap"].as_u64().unwrap_or(200).to_string());
                depth.set(if retrieval.is_null() { "10".into() } else {
                    retrieval["topK"].as_u64().map(|n|n.to_string()).unwrap_or_else(||"auto".into())
                });
                retrieval_changed.set(false);
                context.set(s["settings"]["contextChoice"].as_u64().map(|n|n.to_string()).unwrap_or_else(||"auto".into()));
                context_changed.set(false);
                placement.set(s["settings"]["llmPlacement"].as_str().unwrap_or("auto").into());
                placement_changed.set(false);
                answer_language.set(s["settings"]["answerLanguage"].as_str().unwrap_or("auto").into());
                week_starts_on.set(s["settings"]["weekStartsOn"].as_u64().unwrap_or(1).to_string());
                minutes.set(
                    s["settings"]["autoLockMinutes"]
                        .as_u64()
                        .unwrap_or(15)
                        .to_string(),
                );
                if ui.activity.system.get_untracked() {
                    section.set("System");
                    ui.activity.system.set(false);
                }
                let _ = element.show_modal();
            } else if !shown {
                current_password.set(String::new());
                new_password.set(String::new());
                confirmation.set(String::new());
                recovery_password.set(String::new());
                if element.open() { element.close(); }
            }
        }
    });
    view! {<dialog node_ref=dialog class="settings-modal native-settings" aria-label={move||if german(){"Einstellungen"}else{"Settings"}} on:cancel=move|_:web_sys::Event|open.set(false)><header class="settings-modal__header"><div><h2>{move||if german(){"Einstellungen"}else{"Settings"}}</h2><p>{move||if german(){"Deine Einstellungen werden auf diesem Gerät gespeichert."}else{"Your preferences, stored privately on this device."}}</p></div><button class="settings-modal__close" aria-label={move||if german(){"Einstellungen schließen"}else{"Close settings"}} on:click=move|_|open.set(false)>"×"</button></header>
        <div class="settings-modal__layout"><nav class="settings-modal__tabs" aria-label={move||if german(){"Einstellungsbereiche"}else{"Settings sections"}}>{["General","Modules","System","Advanced","Profile","About"].into_iter().map(|name|{view!{<button class=move||if section.get()==name{"settings-tab settings-tab--active"}else{"settings-tab"} on:click=move|_|section.set(name)>{move||if german(){match name{"General"=>"Allgemein","Modules"=>"Module","Advanced"=>"Erweitert","Profile"=>"Profil","About"=>"Über LokLM",_=>name}}else{name}}</button>}}).collect_view()}</nav><div node_ref=panel class="settings-modal__body">
        <div hidden=move||section.get()!="General"><div class="preferences-heading"><h3>{move||if german(){"Allgemein"}else{"General"}}</h3><p>{move||if german(){"Darstellung und allgemeine Einstellungen."}else{"Appearance and everyday preferences."}}</p></div><h2>{move||if german(){"Darstellung"}else{"Appearance"}}</h2><label for="theme">{move||if german(){"Design"}else{"Theme"}}</label><select id="theme" prop:value=move||theme.get() on:change=move|e|theme.set(event_target_value(&e))><option value="system">"System"</option><option value="dark">{move||if german(){"Dunkel"}else{"Dark"}}</option><option value="light">{move||if german(){"Hell"}else{"Light"}}</option></select>
            <label class="settings-row">
                <input type="checkbox" prop:checked=move||show_pipeline.get()
                    on:change=move|event|show_pipeline.set(event_target_checked(&event))/>
                {move||if german(){"Verarbeitungsschritte im Chat anzeigen"}else{"Show pipeline steps in Chat"}}
            </label>
            <p class="muted">{move||if german(){
                "Öffne die Übersicht bei einer Antwort, um die Suchschritte und ihre Dauer zu sehen."
            }else{
                "Expand the summary on an answer to see the steps and how long each took."
            }}</p>
            <label for="ui-language">{move||if german(){"Sprache"}else{"Language"}}</label><select id="ui-language" prop:value=move||language.get() on:change=move|e|language.set(event_target_value(&e))><option value="de">"Deutsch"</option><option value="en">"English"</option></select><p class="muted">{move||if german(){"Ändert die Sprache der Benutzeroberfläche."}else{"Changes the interface language."}}</p>
            <label for="default-answer-language">{move||if german(){"Standardsprache für Antworten"}else{"Default answer language"}}</label><select id="default-answer-language" prop:value=move||answer_language.get() on:change=move|e|answer_language.set(event_target_value(&e))><option value="auto">{move||if german(){"Automatisch"}else{"Automatic"}}</option><option value="de">"Deutsch"</option><option value="en">"English"</option></select>
            <label for="week-start">{move||if german(){"Wochenbeginn"}else{"Start of week"}}</label><select id="week-start" prop:value=move||week_starts_on.get() on:change=move|e|week_starts_on.set(event_target_value(&e))><option value="1">{move||if german(){"Montag"}else{"Monday"}}</option><option value="0">{move||if german(){"Sonntag"}else{"Sunday"}}</option></select></div>
        <div hidden=move||section.get()!="Modules">
            <div class="preferences-heading"><h3>{move||if german(){"Module"}else{"Modules"}}</h3></div>
            <label for="startup-view">{move||if german(){"Startansicht"}else{"Start view"}}</label>
            <select id="startup-view" prop:value=move||start_view.get() on:change=move|event|start_view.set(event_target_value(&event))>
                {VIEW_NAMES.into_iter().map(|name|{
                    let key = name.to_ascii_lowercase();
                    view!{<option value=key.clone() disabled=move||modules.with(|m|m[&key]==false)>{move||view_name(ui,name)}</option>}
                }).collect_view()}
            </select>
            <fieldset>
                <legend>{move||if german(){"Sichtbare Werkzeuge"}else{"Visible tools"}}</legend>
                {VIEW_NAMES.into_iter().skip(2).map(|name|{
                    let key = name.to_ascii_lowercase();
                    let read = key.clone();
                    view!{<label class="settings-row">
                        <input type="checkbox" prop:checked=move||modules.with(|m|m[&read] != false)
                            on:change=move|event|{
                                let visible = event_target_checked(&event);
                                if !visible && start_view.get_untracked() == key {
                                    start_view.set("library".into());
                                }
                                modules.update(|m|m[&key]=json!(visible));
                            } />
                        {move||view_name(ui,name)}
                    </label>}
                }).collect_view()}
            </fieldset>
        </div>
        <div hidden=move||section.get()!="Advanced"><div class="preferences-heading"><h3>{move||if german(){"Erweitert"}else{"Advanced"}}</h3><p>{move||if german(){"Verhalten und Sicherheit."}else{"Behavior and security."}}</p></div><h2>{move||if german(){"Sicherheit"}else{"Security"}}</h2><label for="auto-lock">{move||if german(){"Bei Inaktivität sperren"}else{"Lock after inactivity"}}</label><select id="auto-lock" prop:value=move||minutes.get() on:change=move|e|minutes.set(event_target_value(&e))><option value="5">{move||if german(){"5 Minuten"}else{"5 minutes"}}</option><option value="15">{move||if german(){"15 Minuten"}else{"15 minutes"}}</option><option value="60">{move||if german(){"60 Minuten"}else{"60 minutes"}}</option><option value="0">{move||if german(){"Nie"}else{"Never"}}</option></select>
            <label for="conversation-switch">{move||if german(){"Beim Gesprächswechsel"}else{"When switching conversations"}}</label>
            <select id="conversation-switch" prop:value=move||retention.get() on:change=move|event|{
                retention.set(event_target_value(&event));
                retention_changed.set(true);
            }>
                <option value="keep">{move||if german(){"Sprachmodell geladen lassen"}else{"Keep generation model loaded"}}</option>
                <option value="unload">{move||if german(){"Inaktives Sprachmodell entladen"}else{"Unload idle generation model"}}</option>
            </select>
            <section>
            <h2>{move||if german(){"Sprachmodell"}else{"Generation model"}}</h2>
            <label for="llm-placement">{move||if german(){"Bevorzugte GPU"}else{"Preferred GPU"}}</label>
            <select id="llm-placement" prop:value=move||placement.get() on:change=move|event|{
                placement.set(event_target_value(&event)); placement_changed.set(true);
            }>
                <option value="auto">{move||if german(){"Automatisch"}else{"Automatic"}}</option>
                <option value="dedicated">{move||if german(){"Dediziert"}else{"Dedicated"}}</option>
                <option value="integrated">{move||if german(){"Integriert"}else{"Integrated"}}</option>
            </select>
            <p class="muted">{move||if german(){
                "Unter System die GPU bestätigen. Automatisch bevorzugt die dedizierte GPU mit dem größten Speicher. Fehlt der gewählte Typ, wird der andere vorgeschlagen."
            }else{
                "Confirm the GPU in System. Auto prefers the dedicated GPU with the most total memory. If the chosen class is absent, System suggests the other class."
            }}</p>
            <label for="answer-context">{move||if german(){"Kontextfenster für Antworten"}else{"Answer context window"}}</label>
            <select id="answer-context" prop:value=move||context.get() on:change=move|event|{
                context.set(event_target_value(&event)); context_changed.set(true);
            }>
                <option value="auto">{move||if german(){"Automatisch (8 K)"}else{"Automatic (8 K)"}}</option>
                {[4,8,16,32,64,128].into_iter().map(|k|view!{
                    <option value=(k*1024).to_string() disabled=move||{k>8 && ui.status.get()["ollamaLlm"]["source"]!="ollama"}>
                        {format!("{k} K")}
                    </option>
                }).collect_view()}
            </select>
            <p class="muted">{move||if german(){
                "Lokal sind bis zu 8 K verfügbar. Bei größeren Ollama-Fenstern werden bei einem Ausfall nur Quellenauszüge angezeigt."
            }else{
                "Local generation supports up to 8 K. Larger Ollama windows fall back to source excerpts if the provider is unavailable."
            }}</p>
            </section>
            <section>
            <h2>{move||if german(){"Dokumentsuche"}else{"Document retrieval"}}</h2>
            <RerankingMode ui=ui mode=reranking id="advanced-reranking-mode"/>
            <label for="retrieval-depth">{move||if german(){"Maximale Trefferzahl pro Frage"}else{"Maximum passages per question"}}</label>
            <select id="retrieval-depth" prop:value=move||depth.get() on:change=move|event|{
                depth.set(event_target_value(&event)); retrieval_changed.set(true);
            }>
                <option value="auto">{move||if german(){"Je nach Frage"}else{"Adapt to question"}}</option>
                {(3..=30).map(|k|view!{<option value=k.to_string()>{k}</option>}).collect_view()}
            </select>
            <div class="native-chunk-options">
                <label>{move||if german(){"Abschnittslänge"}else{"Chunk size"}}
                    <input type="number" min="500" max="8000" required prop:value=move||chunk_size.get()
                        aria-describedby="chunk-limits" aria-invalid=move||(!valid_chunks()).to_string()
                        on:input=move|event|{chunk_size.set(event_target_value(&event));retrieval_changed.set(true);}/>
                </label>
                <label>{move||if german(){"Überlappung"}else{"Overlap"}}
                    <input type="number" min="0" max="500" required prop:value=move||overlap.get()
                        aria-describedby="chunk-limits" aria-invalid=move||(!valid_chunks()).to_string()
                        on:input=move|event|{overlap.set(event_target_value(&event));retrieval_changed.set(true);}/>
                </label>
            </div>
            <p id="chunk-limits" class=move||if valid_chunks(){"muted"}else{"error"} role="status">
                {move||if german(){"500–8000 Zeichen pro Abschnitt. Die Überlappung muss 0–500 Zeichen und kleiner als die Abschnittslänge sein."}
                      else{"Use 500–8000 characters per chunk. Overlap must be 0–500 characters and smaller than the chunk size."}}
            </p>
            <p class="muted">{move||if german(){"Gilt bei Import und Neuindexierung. Gespeicherte Abschnitte bleiben unverändert. Lange Abschnitte passen eventuell nicht vollständig ins Kontextfenster."}
                else{"Chunk changes apply to imports and reindexing. Existing passages stay unchanged. Long passages may exceed the context window."}}</p>
            </section>
            <h2>{move||translation::text(ui).settings_title}</h2><p class="muted">{move||translation::text(ui).settings_sub}</p>
            <div class="settings-row"><div class="settings-row__label"><span class="settings-row__label-text">{move||translation::text(ui).settings_status}</span><span class="settings-row__hint">{move||if ui.status.get()["generation"]["ready"]==true{translation::text(ui).state_ready}else{translation::text(ui).state_not_loaded}}</span></div></div>
            <Show when=move||ui.status.get()["generation"]["ready"]!=true><p class="muted">{move||translation::text(ui).settings_not_loaded_hint}</p></Show>
            <Show when=move||ui.status.get()["generation"]["ready"]==true><p class="muted">{move||translation::text(ui).settings_usage_hint}</p></Show>
            <Show when=move||ui.status.get()["ollamaEndpoint"]["connectorEnabled"]!=false>
                <LocalProviderCheck ui=ui open=open/>
            </Show>
        </div>
        <div hidden=move||section.get()!="Profile">
            <div class="preferences-heading"><h3>{move||if german(){"Profil"}else{"Profile"}}</h3></div>
            <Show when=move||open.get() && section.get()=="Profile"><ProfileAvatar ui=ui/></Show>
            <form on:submit=move|event|{
                event.prevent_default();
                if !ui.busy.get_untracked() {
                    let name = display_name.get_untracked().trim().to_owned();
                    display_name.set(name.clone());
                    ui.run(json!({"action":"rename_profile","name":name}));
                }
            }>
                <label for="profile-display-name">{move||if translation::language(ui)=="de"{"Anzeigename"}else{"Display name"}}</label>
                <input id="profile-display-name" maxlength="40" required disabled=move||ui.busy.get() prop:value=move||display_name.get()
                    on:input=move|event|display_name.set(event_target_value(&event)) />
                <button class="native-save-settings" disabled=move||ui.busy.get()||organizer_blank(&display_name.get())>
                    {move||if translation::language(ui)=="de"{"Anzeigenamen speichern"}else{"Save display name"}}
                </button>
                <button type="button" disabled=move||ui.busy.get()||ui.status.get()["displayName"]==display_name.get()
                    on:click=move|_|display_name.set(ui.status.get_untracked()["displayName"].as_str().unwrap_or_default().into())>
                    {move||if german(){"Änderung verwerfen"}else{"Discard name change"}}
                </button>
            </form>
            <form on:submit=move|event|{
                event.prevent_default();
                if ui.busy.get_untracked() { return; }
                let replacement = new_password.get_untracked();
                if replacement != confirmation.get_untracked() {
                    ui.error.set(if german() {"Die neuen Passwörter stimmen nicht überein."} else {"New passwords do not match."}.into());
                    return;
                }
                let current = current_password.get_untracked();
                current_password.set(String::new());
                new_password.set(String::new());
                confirmation.set(String::new());
                ui.run(json!({"action":"change_profile_password","current":current,"replacement":replacement}));
            }>
                <h3>{move||if german(){"Passwort ändern"}else{"Change password"}}</h3>
                <label for="profile-password-old">{move||if german(){"Aktuelles Passwort"}else{"Current password"}}</label>
                <input id="profile-password-old" type="password" autocomplete="current-password"
                    prop:value=move||current_password.get() on:input=move|event|current_password.set(event_target_value(&event)) />
                <label for="profile-password-new">{move||if german(){"Neues Passwort"}else{"New password"}}</label>
                <input id="profile-password-new" type="password" autocomplete="new-password"
                    prop:value=move||new_password.get() on:input=move|event|new_password.set(event_target_value(&event)) />
                <label for="profile-password-confirm">{move||if german(){"Passwort bestätigen"}else{"Confirm password"}}</label>
                <input id="profile-password-confirm" type="password" autocomplete="new-password"
                    prop:value=move||confirmation.get() on:input=move|event|confirmation.set(event_target_value(&event)) />
                <button class="native-save-settings" disabled=move||ui.busy.get()||current_password.get().is_empty()||new_password.get().is_empty()||confirmation.get().is_empty()>
                    {move||if german(){"Passwort speichern"}else{"Save password"}}
                </button>
            </form>

            <form on:submit=move|event|{
                event.prevent_default();
                if ui.busy.get_untracked() { return; }
                let current = recovery_password.get_untracked();
                recovery_password.set(String::new());
                ui.run(json!({"action":"regenerate_profile_recovery","current":current}));
            }>
                <h3>{move||if german(){"Wiederherstellungsphrase"}else{"Recovery phrase"}}</h3>
                <p class="muted">{move||if german(){"Eine neue Phrase macht die bisherige ungültig."}else{"A new phrase invalidates the previous one."}}</p>
                <label for="profile-recovery-password">{move||if german(){"Passwort zur Bestätigung"}else{"Password to confirm"}}</label>
                <input id="profile-recovery-password" type="password" autocomplete="current-password"
                    prop:value=move||recovery_password.get() on:input=move|event|recovery_password.set(event_target_value(&event)) />
                <button class="native-save-settings" disabled=move||ui.busy.get()||recovery_password.get().is_empty()||!ui.recovery.get().is_empty()>
                    {move||if german(){"Neue Phrase erstellen"}else{"Generate new recovery phrase"}}
                </button>
            </form>
            <Show when=move||!ui.recovery.get().is_empty()>
                <section class="recovery">
                    <strong>{move||if german(){"Phrase sicher aufbewahren"}else{"Save your recovery phrase privately"}}</strong>
                    <pre aria-label=move||if german(){"Neue Wiederherstellungsphrase"}else{"New recovery phrase"}>{move||ui.recovery.get()}</pre>
                    <button on:click=move|_|ui.recovery.set(String::new())>{move||if german(){"Phrase gespeichert"}else{"I saved the phrase"}}</button>
                </section>
            </Show>
        </div>
        <div hidden=move||section.get()!="System">
            <div class="preferences-heading"><h3>"System"</h3><p>{move||if german(){"Lokale Modelle verwalten."}else{"Local model controls."}}</p></div>
            <RerankingMode ui=ui mode=reranking id="system-reranking-mode"/>
        </div>
        <Show when=move||!matches!(section.get(),"Profile"|"About")>
            <Show when=move||!valid_chunks() && section.get()!="Advanced">
                <button on:click=move|_|section.set("Advanced")>
                    {move||if german(){"Abschnittslänge und Überlappung korrigieren"}else{"Correct chunk size and overlap"}}
                </button>
            </Show>
            <button class="native-save-settings" disabled=move||ui.busy.get()||!valid_chunks() on:click=move|_|{
                let mode = reranking.get_untracked();
                let changed = mode != saved_reranking_mode(&ui.status.get_untracked());
                let choice = context_changed.get_untracked().then(||{
                    context.get_untracked().parse::<usize>().map(|n|json!(n)).unwrap_or_else(|_|json!("auto"))
                });
                let retrieval = retrieval_changed.get_untracked().then(||json!({
                    "chunkSize":chunk_size.get_untracked().parse::<usize>().ok(),
                    "chunkOverlap":overlap.get_untracked().parse::<usize>().ok(),
                    "topK":depth.get_untracked().parse::<usize>().ok()
                }));
                ui.run(json!({"action":"save_settings","settings":{
                    "theme":theme.get_untracked(),
                    "showPipelineSteps":(show_pipeline.get_untracked()!=ui.status.with_untracked(|s|s["settings"]["showPipelineSteps"]==true))
                        .then(||show_pipeline.get_untracked()),
                    "autoLockMinutes":minutes.get_untracked().parse::<u64>().unwrap_or(15),
                    "language":language.get_untracked(),
                    "answerLanguage":answer_language.get_untracked(),
                    "weekStartsOn":week_starts_on.get_untracked().parse::<u8>().unwrap_or(1),
                    "startView":start_view.get_untracked(),
                    "modules":modules.get_untracked(),
                    "conversationSwitch":retention_changed.get_untracked().then(||retention.get_untracked()),
                    "rerankerEnabled":changed.then_some(mode!="off"),
                    "rerankerPolicy":changed.then_some(if mode=="always"{"always"}else{"auto"}),
                    "contextChoice":choice,
                    "llmPlacement":placement_changed.get_untracked().then(||placement.get_untracked()),
                    "retrieval":retrieval
                }}));
            }>{move||if german(){"Einstellungen speichern"}else{"Save settings"}}</button>
        </Show>
        <div hidden=move||section.get()!="System"><GpuModels ui=ui/></div>
        <div hidden=move||section.get()!="About">
            <h2>"LokLM Native Preview " {env!("CARGO_PKG_VERSION")}</h2>
            <p>{move||if german(){"Lizenz und Hinweise zu Drittanbietern"}else{"License and third-party notices"}}</p>
            <details>
                <summary>{move||if german(){"MIT-Lizenz"}else{"MIT License"}}</summary>
                <pre class="native-license">{include_str!("../../../../LICENSE")}</pre>
            </details>
            <details>
                <summary>{move||if german(){"Komponenten und Lizenzen"}else{"Components and licenses"}}</summary>
                <pre class="native-license">{include_str!("../../../THIRD_PARTY_NOTICES.md")}</pre>
            </details>
            <Show when=move||open.get() && section.get()=="About">
                <DiagnosticLogs ui=ui/>
            </Show>
        </div>
        <Show when=move||open.get()>
            <activity_panel::Toast ui=ui inside_settings=true open_system=Callback::new(move |()|section.set("System"))/>
        </Show>
        <p class="muted">{move||if german(){"Weitere Einstellungen und Module werden noch migriert. Vorhandene Einstellungen bleiben erhalten."}else{"More settings and modules are still being migrated. Existing unsupported settings are preserved."}}</p><Show when=move||!ui.error.get().is_empty()><div role="alert" class="error">{move||shown(ui,&ui.error.get())}</div></Show><p role="status">{move||if ui.busy.get(){if german(){"Wird verarbeitet…"}else{"Working…"}.into()}else{shown(ui,&ui.message.get())}}</p><Show when=move||ui.busy.get()><button on:click=move|_|ui.cancel()>{move||if german(){"Abbrechen"}else{"Cancel"}}</button></Show>
        </div></div>
    </dialog>}
}

#[component]
fn DiagnosticLogs(ui: Ui) -> impl IntoView {
    let german = move || translation::language(ui) == "de";
    let pending = RwSignal::new(false);
    let failed = RwSignal::new(false);
    let open = move |_| {
        if pending.get_untracked() { return; }
        pending.set(true);
        failed.set(false);
        let generation = ui.generation.get_untracked();
        spawn_local(async move {
            let result = request(json!({"action":"open_log_folder"})).await;
            if pending.try_set(false).is_none() && ui.generation.try_get_untracked() == Some(generation) {
                failed.set(result.is_err());
            }
        });
    };
    view! {
        <section>
            <h3>{move||if german(){"Diagnose-Protokolle"}else{"Diagnostic logs"}}</h3>
            <p>{move||if german(){
                "Die lokale Datei main.log enthält Startzeiten und Hinweise auf Speicher- oder Datenformatfehler."
            }else{
                "The local main.log file records startup times and reports storage or data format errors."
            }}</p>
            <button type="button" disabled=move||pending.get() on:click=open>
                {move||if german(){"Log-Ordner öffnen"}else{"Open log folder"}}
            </button>
            <Show when=move||failed.get()>
                <p role="alert" class="error">{move||if german(){
                    "Der Log-Ordner konnte nicht geöffnet werden. Prüfe, ob er verfügbar ist, und versuche es erneut."
                }else{
                    "Could not open the log folder. Check that it is available and try again."
                }}</p>
            </Show>
        </section>
    }
}

#[component]
fn LocalProviderCheck(ui: Ui, open: RwSignal<bool>) -> impl IntoView {
    let german = move || translation::language(ui) == "de";
    let port = RwSignal::new("11434".to_owned());
    let verified = RwSignal::new(false);
    let catalog = RwSignal::new(Vec::<String>::new());
    let show_all = RwSignal::new(false);
    let probing = RwSignal::new(false);
    let result = RwSignal::new(None::<Result<(Value, bool), String>>);
    let url = RwSignal::new(String::new());
    let remote = RwSignal::new(false);
    let password = RwSignal::new(String::new());
    let bearer_token = RwSignal::new(String::new());
    let clear_bearer_token = RwSignal::new(false);
    let timeout = RwSignal::new("60000".to_owned());
    let saved_endpoint = Memo::new(move |_| ui.status.with(|s| s["ollamaEndpoint"].clone()));
    let revision = RwSignal::new(0_u64);
    Effect::new(move |_| {
        revision.update(|id| *id = id.wrapping_add(1));
        password.set(String::new());
        bearer_token.set(String::new());
        clear_bearer_token.set(false);
        result.set(None);
        verified.set(false);
        catalog.set(Vec::new());
        if open.get() {
            let endpoint = saved_endpoint.get();
            url.set(endpoint["url"].as_str().unwrap_or("http://localhost:11434").into());
            remote.set(endpoint["allowRemote"] == true);
            timeout.set(endpoint["requestTimeoutMs"].as_u64().unwrap_or(60_000).to_string());
        } else {
            show_all.set(false);
        }
    });
    let check = move |input: Value| {
        let saved = input["action"] == "probe_saved_ollama_endpoint";
        if probing.get_untracked() { return; }
        if saved { verified.set(false); }
        probing.set(true);
        result.set(None);
        let checked = revision.get_untracked();
        let generation = ui.generation.get_untracked();
        spawn_local(async move {
            let reply = request(input).await;
            if probing.try_set(false).is_none() && ui.generation.try_get_untracked() == Some(generation)
                && revision.try_get_untracked() == Some(checked) {
                // A loopback diagnostic must never offer choices for another endpoint.
                if saved && let Ok(details) = &reply {
                    catalog.set(provider_chips::model_names(details));
                    verified.set(true);
                }
                result.set(Some(reply.map(|details| (details, saved))));
            }
        });
    };
    view! {
        <section>
            <h2>{move||if german(){"Lokales Ollama prüfen"}else{"Check local Ollama"}}</h2>
            <p class="muted">{move||if german(){
                "Diese Prüfung liest Version und Modellliste von 127.0.0.1. Die native Inferenz bleibt beim ausgewählten GPU-Modell."
            }else{
                "This checks the version and model list at 127.0.0.1. Native inference stays with the selected GPU model."
            }}</p>
            <form class="toolbar" on:submit=move|event|{
                event.prevent_default();
                let Some(port)=port.get_untracked().parse::<u16>().ok().filter(|port|*port!=0) else {return;};
                check(json!({"action":"probe_local_provider","port":port}));
            }>
                <label>{move||if german(){"Lokaler Port"}else{"Local port"}}
                    <input type="number" min="1" max="65535" required
                        disabled=move||probing.get()
                        prop:value=move||port.get()
                        on:input=move|event|{port.set(event_target_value(&event));result.set(None);}/>
                </label>
                <button disabled=move||probing.get()>{move||if german(){"Verbindung prüfen"}else{"Check connection"}}</button>
            </form>
            <form class="native-ollama-endpoint" on:submit=move|event|{
                event.prevent_default();
                if ui.busy.get_untracked() || probing.get_untracked() { return; }
                let current = password.get_untracked();
                let token = bearer_token.get_untracked();
                let clear_token = clear_bearer_token.get_untracked();
                password.set(String::new());
                bearer_token.set(String::new());
                clear_bearer_token.set(false);
                result.set(None);
                verified.set(false);
                ui.run(json!({"action":"save_ollama_endpoint","url":url.get_untracked(),
                    "request_timeout_ms":timeout.get_untracked().parse::<u64>().ok(),
                    "allow_remote":remote.get_untracked(),"password":current,
                    "bearer_token":(!token.is_empty()).then_some(token),
                    "clear_bearer_token":clear_token}));
            }>
                <h3>{move||if german(){"Gespeicherter Ollama-Endpunkt"}else{"Saved Ollama endpoint"}}</h3>
                <label for="ollama-endpoint">{move||if german(){"Endpunkt-URL"}else{"Endpoint URL"}}</label>
                <input id="ollama-endpoint" type="url" required maxlength="2048" prop:value=move||url.get()
                    on:input=move|event|{
                        verified.set(false);
                        url.set(event_target_value(&event));
                        remote.set(false);
                        password.set(String::new());
                        bearer_token.set(String::new());
                        clear_bearer_token.set(false);
                        revision.update(|id| *id = id.wrapping_add(1));
                        result.set(None);
                    }/>
                <label for="ollama-timeout">{move||if german(){"Zeitlimit pro Anfrage"}else{"Request timeout"}}</label>
                <select id="ollama-timeout" prop:value=move||timeout.get() on:change=move|event|timeout.set(event_target_value(&event))>
                    <option value="15000">"15 s"</option>
                    <option value="30000">"30 s"</option>
                    <option value="60000">"60 s"</option>
                    <option value="120000">"2 min"</option>
                    <option value="300000">"5 min"</option>
                    {move||saved_endpoint.get()["requestTimeoutMs"].as_u64()
                        .filter(|ms|!matches!(*ms,15000|30000|60000|120000|300000))
                        .map(|ms|view!{<option value=ms.to_string() selected=move||timeout.get()==ms.to_string()>{format!("{ms} ms")}</option>})}
                </select>
                <label class="native-ollama-consent">
                    <input type="checkbox" prop:checked=move||remote.get() on:change=move|event|{
                        remote.set(event_target_checked(&event));password.set(String::new());
                    }/>
                    {move||if german(){"Verbindung zu diesem entfernten Endpunkt erlauben"}else{"Allow a connection to this remote endpoint"}}
                </label>
                <Show when=move||remote.get() && (ui.status.get()["ollamaEndpoint"]["allowRemote"] != true
                    || ui.status.get()["ollamaEndpoint"]["url"].as_str() != Some(url.get().as_str()))>
                    <label for="ollama-confirm-password">{move||if german(){"Aktuelles Passwort zur Bestätigung"}else{"Current password to confirm"}}</label>
                    <input id="ollama-confirm-password" type="password" autocomplete="current-password" required
                        prop:value=move||password.get() on:input=move|event|password.set(event_target_value(&event))/>
                </Show>
                <label for="ollama-bearer-token">{move||if german(){"Bearer-Token (optional)"}else{"Bearer token (optional)"}}</label>
                <input id="ollama-bearer-token" type="password" autocomplete="off" maxlength="4096"
                    prop:value=move||bearer_token.get() disabled=move||clear_bearer_token.get()
                    on:input=move|event|bearer_token.set(event_target_value(&event))/>
                <Show when=move||ui.status.get()["ollamaEndpoint"]["hasBearerToken"]==true>
                    <label class="native-ollama-consent">
                        <input type="checkbox" prop:checked=move||clear_bearer_token.get()
                            on:change=move|event|{
                                bearer_token.set(String::new());
                                clear_bearer_token.set(event_target_checked(&event));
                            }/>
                        {move||if german(){"Gespeicherten Token entfernen"}else{"Remove saved token"}}
                    </label>
                    <p class="muted">{move||if german(){"Beim Wechsel des Endpunkts wird der gespeicherte Token entfernt."}else{"Changing endpoints removes the saved token."}}</p>
                </Show>
                <div class="toolbar">
                    <button disabled=move||ui.busy.get()||probing.get()>{move||if german(){"Endpunkt speichern"}else{"Save endpoint"}}</button>
                    <button type="button" disabled=move||ui.busy.get()||probing.get() on:click=move|_|{
                        check(json!({"action":"probe_saved_ollama_endpoint"}));
                    }>{move||if german(){"Gespeicherten Endpunkt prüfen"}else{"Check saved endpoint"}}</button>
                </div>
            </form>
            <Show when=move||probing.get()><p role="status">{move||if german(){"Verbindung wird geprüft…"}else{"Checking connection…"}}</p></Show>
            {move||match result.get() {
                Some(Ok((details,saved)))=>{
                    let version=details["version"].as_str().unwrap_or_default().to_owned();
                    let models=provider_chips::model_names(&details);
                    view! {
                        <p role="status">{format!("Ollama {version}")}</p>
                        {if saved {
                            ().into_any()
                        } else if models.is_empty() {
                            view!{<p>{if german(){"Keine lokalen Modelle gefunden."}else{"No local models found."}}</p>}.into_any()
                        } else {
                            view!{<ul>{models.into_iter().map(|name|view!{<li>{name}</li>}).collect_view()}</ul>}.into_any()
                        }}
                    }.into_any()
                }
                Some(Err(error))=>view!{<p class="error" role="alert">{rejection(ui,&error)}</p>}.into_any(),
                None=>().into_any(),
            }}
            <Show when=move||verified.get()>
                <provider_chips::ModelPickers ui=ui catalog=catalog show_all=show_all/>
            </Show>
            <provider_switch::AllProviderSettings ui=ui open=open verified=verified/>
        </section>
    }
}

#[path = "views_provider_chips.rs"]
mod provider_chips;
#[path = "views_provider_switch.rs"]
mod provider_switch;

#[component]
fn OllamaGenerationSettings(ui: Ui, name: RwSignal<String>) -> impl IntoView {
    let german = move || translation::language(ui) == "de";
    view! {
        <form class="native-ollama-endpoint" on:submit=move|event|{
            event.prevent_default();
            let model = name.get_untracked();
            if !ui.busy.get_untracked() && !model.trim().is_empty() {
                ui.run(json!({"action":"save_ollama_llm","model":model}));
            }
        }>
            <h3>{move||if german(){"Quelle für Textgenerierung"}else{"Generation provider"}}</h3>
            <label for="ollama-generation-model">{move||if german(){"Ollama-Sprachmodell"}else{"Ollama generation model"}}</label>
            <input id="ollama-generation-model" required maxlength="256" prop:value=move||name.get()
                disabled=move||ui.busy.get() on:input=move|event|name.set(event_target_value(&event))/>
            <p role="status">{move||{
                let status=ui.status.get();
                let llm=&status["ollamaLlm"];
                if llm["preferred"]!=true {
                    if german(){"Gebündeltes Sprachmodell ausgewählt"}else{"Bundled generation selected"}.to_owned()
                }else if llm["ready"]==true {
                    let model=llm["model"].as_str().unwrap_or_default();
                    if german(){format!("{model} für die Textgenerierung ausgewählt")}else{format!("{model} selected for generation")}
                }else{
                    if german(){"Sprachmodell und gespeicherten Ollama-Endpunkt prüfen"}else{"Check the generation model and saved Ollama endpoint"}.to_owned()
                }
            }}</p>
            <div class="toolbar">
                <button disabled=move||ui.busy.get()||name.get().trim().is_empty()>{move||if german(){"Für Textgenerierung prüfen und verwenden"}else{"Verify and use for generation"}}</button>
                <button type="button" disabled=move||ui.busy.get()||ui.status.get()["ollamaLlm"]["preferred"]!=true
                    on:click=move|_|ui.run(json!({"action":"save_ollama_llm","model":null}))>{move||if german(){"Gebündeltes Sprachmodell verwenden"}else{"Use bundled generation"}}</button>
            </div>
        </form>
    }
}

#[component]
fn OllamaEmbeddingSettings(ui: Ui, name: RwSignal<String>) -> impl IntoView {
    let german = move || translation::language(ui) == "de";
    let changing_provider = RwSignal::new(false);
    Effect::new(move |_| {
        if !ui.busy.get() {
            changing_provider.set(false);
        }
    });
    view! {
        <form class="native-ollama-endpoint" on:submit=move|event|{
            event.prevent_default();
            let model = name.get_untracked();
            if !ui.busy.get_untracked() && !model.trim().is_empty() {
                changing_provider.set(true);
                ui.run(json!({"action":"save_ollama_embedder","model":model}));
            }
        }>
            <h3>{move||if german(){"Quelle für Einbettungen"}else{"Embedding provider"}}</h3>
            <p class="muted">{move||if german(){
                "Ollama verwendet den gespeicherten Endpunkt und indexiert nach der Prüfung alle Workspaces für die semantische Suche."
            }else{
                "Ollama uses the saved endpoint. Verification is followed by indexing across all workspaces for semantic search."
            }}</p>
            <label for="ollama-embedding-model">{move||if german(){"Ollama-Einbettungsmodell"}else{"Ollama embedding model"}}</label>
            <input id="ollama-embedding-model" required maxlength="256" prop:value=move||name.get()
                disabled=move||ui.busy.get() on:input=move|event|name.set(event_target_value(&event))/>
            <p role="status">{move||{
                let status=ui.status.get();
                let embedding=&status["ollamaEmbedder"];
                if embedding["preferred"]!=true {
                    if german(){"Gebündeltes Einbettungsmodell ausgewählt"}else{"Bundled embedding selected"}.to_owned()
                }else if embedding["ready"]==true {
                    let model=embedding["model"].as_str().unwrap_or_default();
                    let dimensions=embedding["dimensions"].as_u64().unwrap_or_default();
                    if german(){format!("{model}, {dimensions} Dimensionen bestätigt")}else{format!("{model}, {dimensions} dimensions verified")}
                }else{
                    if german(){"Ollama-Einbettungsmodell prüfen und Endpunkt bestätigen"}else{"Verify the Ollama embedding model and confirm the endpoint"}.to_owned()
                }
            }}</p>
            <div class="toolbar">
                <button disabled=move||ui.busy.get()||name.get().trim().is_empty()>{move||if german(){"Ollama prüfen und verwenden"}else{"Verify and use Ollama"}}</button>
                <button type="button" disabled=move||ui.busy.get()||ui.status.get()["ollamaEmbedder"]["preferred"]!=true
                    on:click=move|_|{
                        changing_provider.set(true);
                        ui.run(json!({"action":"save_ollama_embedder","model":null}));
                    }>{move||if german(){"Gebündeltes Modell verwenden"}else{"Use bundled embedding"}}</button>
                <button type="button" disabled=move||ui.busy.get()||ui.workspace().is_null()||ui.status.get()["ollamaEmbedder"]["ready"]!=true
                    on:click=move|_|ui.run(json!({"action":"index","workspace":ui.workspace()}))>{move||if german(){"Workspace indexieren"}else{"Index workspace"}}</button>
            </div>
            <Show when=move||changing_provider.get() && ui.busy.get()>
                <p role="status">{move||if german(){"Workspaces werden indexiert…"}else{"Indexing workspaces…"}}</p>
                <button type="button" on:click=move|_|{
                    changing_provider.set(false);
                    ui.cancel();
                }>{move||if german(){"Indexierung abbrechen"}else{"Cancel indexing"}}</button>
            </Show>
        </form>
    }
}

#[component]
fn OllamaRerankingSettings(ui: Ui, name: RwSignal<String>) -> impl IntoView {
    let german = move || translation::language(ui) == "de";
    view! {
        <form class="native-ollama-endpoint" on:submit=move|event|{
            event.prevent_default();
            let model = name.get_untracked();
            if !ui.busy.get_untracked() && !model.trim().is_empty() {
                ui.run(json!({"action":"save_ollama_reranker","model":model}));
            }
        }>
            <h3>{move||if german(){"Quelle für die Neubewertung"}else{"Reranking provider"}}</h3>
            <label for="ollama-reranking-model">{move||if german(){"Ollama-Modell zur Neubewertung"}else{"Ollama reranking model"}}</label>
            <input id="ollama-reranking-model" required maxlength="256" prop:value=move||name.get()
                disabled=move||ui.busy.get() on:input=move|event|name.set(event_target_value(&event))/>
            <p role="status">{move||{
                let status=ui.status.get();
                let reranker=&status["ollamaReranker"];
                if reranker["preferred"]!=true {
                    if german(){"Gebündeltes Modell zur Neubewertung ausgewählt"}else{"Bundled reranking selected"}.to_owned()
                }else if status["settings"]["rerankerEnabled"]==false {
                    if german(){"Ollama ausgewählt. Neubewertung ist deaktiviert."}else{"Ollama selected. Reranking is disabled."}.to_owned()
                }else if reranker["ready"]==true {
                    let model=reranker["model"].as_str().unwrap_or_default();
                    if german(){format!("{model} für die Neubewertung ausgewählt")}else{format!("{model} selected for reranking")}
                }else{
                    if german(){"Modell und gespeicherten Ollama-Endpunkt prüfen"}else{"Check the model and saved Ollama endpoint"}.to_owned()
                }
            }}</p>
            <div class="toolbar">
                <button disabled=move||ui.busy.get()||name.get().trim().is_empty()>{move||if german(){"Für Neubewertung prüfen und verwenden"}else{"Verify and use for reranking"}}</button>
                <button type="button" disabled=move||ui.busy.get()||ui.status.get()["ollamaReranker"]["preferred"]!=true
                    on:click=move|_|ui.run(json!({"action":"save_ollama_reranker","model":null}))>{move||if german(){"Gebündelte Neubewertung verwenden"}else{"Use bundled reranking"}}</button>
            </div>
        </form>
    }
}
