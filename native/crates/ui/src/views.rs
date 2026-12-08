use super::*;
#[path = "views_summary.rs"]
mod summary;
use summary::DocumentSummary;
#[path = "views_library_organization.rs"]
mod library_organization;
use library_organization::{LibraryOrganization, metadata};
use wasm_bindgen::JsCast;

fn view_name(ui: Ui, name: &'static str) -> &'static str {
    if translation::language(ui) != "de" {
        return name;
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
fn Icon(kind: &'static str) -> impl IntoView {
    let path = match kind {
        "Library" => "M4 6v14M8 4v16M12 5v15M16 4l4 15",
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
            "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8M12 2v3M12 19v3M2 12h3M19 12h3M5 5l2 2M17 17l2 2M5 19l2-2M17 7l2-2"
        }
        _ => "M4 4h16v16H4zM8 8h8M8 12h8M8 16h4",
    };
    view! {<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d=path/></svg>}
}

const VIEW_NAMES: [&str; 9] = ["Library", "Chat", "Notes", "Calendar", "Todos", "Writing", "Translation", "Quiz", "Transcription"];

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
            && value.trim() == current {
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
                        && !value.trim().is_empty() && value.trim()!=name.get_untracked() {
                        ui.run(json!({"action":"rename_workspace","id":id,"name":value}));
                    }
                }>
                    <label>{move||if german(){"Arbeitsbereichsname"}else{"Workspace name"}}
                    <input node_ref=input
                        maxlength="128" required disabled=move||ui.busy.get()
                        prop:value=move||draft.get().unwrap_or_default()
                        on:input=move|event|draft.set(Some(event_target_value(&event))) />
                    </label>
                    <button disabled=move||ui.busy.get()||draft.get().is_none_or(|value|value.trim().is_empty()||value.trim()==name.get())>
                        {move||if german(){"Namen speichern"}else{"Save workspace name"}}
                    </button>
                    <button type="button" disabled=move||ui.busy.get() on:click=move|_|draft.set(None)>
                        {move||if german(){"Abbrechen"}else{"Cancel rename"}}
                    </button>
                </form>
            }>
                <button node_ref=trigger disabled=move||ui.busy.get() on:click=move|_|{
                    restore_focus.set(true);
                    draft.set(Some(name.get_untracked()));
                }>
                    {move||if german(){"Arbeitsbereich umbenennen"}else{"Rename workspace"}}
                </button>
            </Show>
        </div>
    }
}

#[component]
fn DefaultWorkspace(ui: Ui, id: u64) -> impl IntoView {
    let active = move || ui.status.get()["defaultWorkspaceId"].as_u64() == Some(id);
    view! {
        <button class="native-default-workspace" disabled=move||ui.busy.get()
            aria-pressed=move||active().to_string()
            on:click=move|_|{
                let next=(ui.status.get_untracked()["defaultWorkspaceId"].as_u64()!=Some(id)).then_some(id);
                ui.run(json!({"action":"set_default_workspace","id":next}));
            }>
            {move||if translation::language(ui)=="de"{"Beim Entsperren öffnen"}else{"Open on unlock"}}
        </button>
    }
}

#[component]
fn WorkspaceManagement(ui: Ui) -> impl IntoView {
    let target = RwSignal::new(None::<u64>);
    let deletion = RwSignal::new(None::<(u64, String)>);
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    let entries = Memo::new(move |_| ui.status.get()["workspaces"].as_array().cloned().unwrap_or_default());
    let selected = Memo::new(move |_| {
        let current = ui.status.get()["workspace"].as_u64();
        let entries = entries.get();
        target.get().filter(|id| entries.iter().any(|entry| entry["id"].as_u64() == Some(*id)))
            .or(current)
            .or_else(|| entries.first().and_then(|entry| entry["id"].as_u64()))
    });
    let german = move || translation::language(ui) == "de";
    Effect::new(move |_| {
        let open = deletion.get().is_some();
        if let Some(dialog) = dialog.get() {
            if open && !dialog.open() { let _ = dialog.show_modal(); }
            if !open && dialog.open() { dialog.close(); }
        }
    });
    view! {
        <Show when=move||selected.get().is_some()>
            <label class="native-workspace-target">
                {move||if german(){"Workspace verwalten"}else{"Manage workspace"}}
                <select disabled=move||ui.busy.get()
                    prop:value=move||selected.get().map(|id|id.to_string()).unwrap_or_default()
                    on:change=move|event|target.set(event_target_value(&event).parse().ok())>
                    {move||entries.get().into_iter().map(|entry|view! {
                        <option value=entry["id"].to_string()>{entry["name"].as_str().unwrap_or_default().to_owned()}</option>
                    }).collect_view()}
                </select>
            </label>
            <For each=move||selected.get() key=|id|*id children=move|id|view! {
                <WorkspaceRename ui=ui id=id/>
                <DefaultWorkspace ui=ui id=id/>
                <button class="native-default-workspace" disabled=move||ui.busy.get() on:click=move|_|{
                    if let Some(entry)=entries.get_untracked().into_iter().find(|entry|entry["id"].as_u64()==Some(id))
                        && let Some(name)=entry["name"].as_str() {
                        deletion.set(Some((id,name.to_owned())));
                    }
                }>{move||if german(){"Workspace löschen…"}else{"Delete workspace…"}}</button>
            }/>
        </Show>
        <dialog node_ref=dialog class="native-settings native-workspace-delete"
            aria-labelledby="workspace-delete-title"
            on:cancel=move|_:web_sys::Event|deletion.set(None)>
            <h2 id="workspace-delete-title">{move||if german(){"Workspace löschen?"}else{"Delete workspace?"}}</h2>
            <p>{move||deletion.get().map(|(_,name)| if german(){
                format!("„{name}“ und die darin gespeicherten Dokumente und Chats werden gelöscht. Die Originaldateien bleiben erhalten.")
            }else{
                format!("Delete “{name}” and its saved documents and chats? Original source files are kept.")
            }).unwrap_or_default()}</p>
            <div class="toolbar">
                <button type="button" autofocus on:click=move|_|deletion.set(None)>
                    {move||if german(){"Abbrechen"}else{"Cancel"}}
                </button>
                <button type="button" class="native-danger" disabled=move||ui.busy.get() on:click=move|_|{
                    if let Some((id,name))=deletion.get_untracked() {
                        ui.run(json!({"action":"delete_workspace","id":id,"expected_name":name}));
                    }
                    deletion.set(None);
                }>{move||if german(){"Workspace endgültig löschen"}else{"Permanently delete workspace"}}</button>
            </div>
        </dialog>
    }
}

#[component]
pub fn Desktop(ui: Ui) -> impl IntoView {
    let initial = ui.status.get_untracked();
    let preferences = &initial["settings"];
    let tab = RwSignal::new(VIEW_NAMES.into_iter().find(|name| {
        preferences["startView"].as_str().is_some_and(|start| name.eq_ignore_ascii_case(start))
            && module_visible(preferences, name)
    }).unwrap_or("Library"));
    let expanded = RwSignal::new(true);
    let settings = RwSignal::new(false);
    let workspace_name = RwSignal::new(String::new());
    let encrypt_vectors = RwSignal::new(true);
    let workspace_form_open = RwSignal::new(false);
    let workspace_name_field = NodeRef::<leptos::html::Input>::new();
    let focus_workspace_name = RwSignal::new(false);
    let pending_workspace = RwSignal::new(None::<Value>);
    let show_workspace_form = Callback::new(move |()| {
        expanded.set(true);
        workspace_form_open.set(true);
        focus_workspace_name.set(true);
    });
    Effect::new(move |_| {
        if focus_workspace_name.get() && let Some(field) = workspace_name_field.get() {
            leptos::leptos_dom::helpers::request_animation_frame(move || { let _ = field.focus(); });
            focus_workspace_name.set(false);
        }
    });
    Effect::new(move |_| {
        if !ui.busy.get() && let Some(previous) = pending_workspace.get_untracked() {
            pending_workspace.set(None);
            if ui.error.get_untracked().is_empty() && ui.status.get_untracked()["workspace"] != previous {
                workspace_name.set(String::new());
                encrypt_vectors.set(true);
                workspace_form_open.set(false);
            }
        }
    });
    let german = move || translation::language(ui) == "de";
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
        <header class="native-titlebar"><svg width="20" height="20" viewBox="0 0 64 64" aria-hidden="true"><rect x="14" y="22" width="36" height="30" rx="2" stroke="#F6F4EF" stroke-width="3" opacity=".4"/><rect x="11" y="17" width="36" height="30" rx="2" stroke="#F6F4EF" stroke-width="3" opacity=".7"/><rect x="8" y="12" width="36" height="30" rx="2" fill="#0B1B2B" stroke="#F6F4EF" stroke-width="3"/><circle cx="38" cy="20" r="2.6" fill="#7DD3FC"/></svg><span>"LOKLM"</span><div class="native-model-status">{move||["generator","embedding","reranker"].into_iter().map(|kind|{let ready=ui.status.get()["models"][kind]==true;view!{<span title=format!("{kind}: {}",if ready{"loaded"}else{"unloaded"}) class=if ready{"model-dot model-dot--ready"}else{"model-dot"}></span>}}).collect_view()}</div><button on:click=move|_|settings.set(true) aria-label="Settings"><Icon kind="Settings"/></button><button on:click=move|_|ui.lock()>"Lock"</button></header>
        <div class=move||if expanded.get(){"app-shell app-shell--expanded"}else{"app-shell"} on:pointerdown=move|_|activity() on:keydown=move|_|activity()>
            <aside class="app-shell__sidebar">
                <div class="sidebar__top"><Show when=move||expanded.get()><span class="sidebar__brand">"LokLM"</span></Show><button class="sidebar__toggle" aria-label="Toggle sidebar" on:click=move|_|expanded.update(|v|*v= !*v)><Icon kind="Sidebar"/></button></div>
                <nav class="sidebar__rail" aria-label=move||if translation::language(ui)=="de"{"Hauptnavigation"}else{"Main navigation"}>
                    {VIEW_NAMES.into_iter().map(|name|view!{<Show when=move||module_visible(&ui.status.get()["settings"], name)><button class=move||if tab.get()==name{"sidebar__rail-btn sidebar__rail-btn--active"}else{"sidebar__rail-btn"} disabled=move||ui.busy.get() aria-current=move||if tab.get()==name {Some("page")} else {None} aria-label=move||view_name(ui,name) title=move||view_name(ui,name) on:click=move|_|{ui.close_document();tab.set(name);} ><Icon kind=name/><Show when=move||expanded.get()><span>{move||view_name(ui,name)}</span></Show></button></Show>}).collect_view()}
                </nav>
                <Show when=move||expanded.get()><div class="sidebar__expanded">
                    <div class="sidebar__section-label">{move||if german(){"Arbeitsbereiche"}else{"Workspaces"}}</div>
                    <select aria-label="Workspace" disabled=move||ui.busy.get() prop:value=move||ui.status.get()["workspace"].as_u64().map(|n|n.to_string()).unwrap_or_default() on:change=move|e|{if let Ok(id)=event_target_value(&e).parse::<u64>(){ui.generation.update(|n|*n+=1);ui.run(json!({"action":"select_workspace","id":id}));}}><option value="">{move||if german(){"Bereich auswählen"}else{"Select workspace"}}</option>{move||ui.status.get()["workspaces"].as_array().cloned().unwrap_or_default().into_iter().map(|w|view!{<option value=w["id"].to_string()>{w["name"].as_str().unwrap_or("").to_string()}</option>}).collect_view()}</select>
                    <Show when=move||tab.get()=="Library"><WorkspaceManagement ui=ui/></Show>
                    <details class="native-new-workspace" open=move||workspace_form_open.get() on:toggle=move|event|{
                        if let Some(details)=event.target().and_then(|target|target.dyn_into::<web_sys::HtmlElement>().ok()){
                            workspace_form_open.set(details.has_attribute("open"));
                        }
                    }><summary>{move||if german(){"Neuer Workspace"}else{"New workspace"}}</summary>
                        <form on:submit=move|event|{
                            event.prevent_default();
                            let name=workspace_name.get_untracked();
                            if !name.trim().is_empty() && !ui.busy.get_untracked() {
                                pending_workspace.set(Some(ui.status.get_untracked()["workspace"].clone()));
                                ui.run(json!({"action":"create_workspace","name":name,
                                    "plaintext_vectors":!encrypt_vectors.get_untracked()}));
                            }
                        }>
                            <label>{move||if german(){"Name des neuen Workspace"}else{"New workspace name"}}<input node_ref=workspace_name_field required maxlength="128" prop:value=move||workspace_name.get()
                                on:input=move|event|workspace_name.set(event_target_value(&event))/></label>
                            <Show when=move||!workspace_name.get().trim().is_empty()>
                                <label class="native-workspace-encryption"><input type="checkbox" prop:checked=move||encrypt_vectors.get()
                                    disabled=move||ui.busy.get()
                                    on:change=move|event|encrypt_vectors.set(event_target_checked(&event))/>
                                    {move||if german(){"Vektoren verschlüsselt speichern"}else{"Encrypt vectors at rest"}}
                                </label>
                                <Show when=move||!encrypt_vectors.get()>
                                    <p class="muted">{move||if german(){"Vektoren werden im Klartext gespeichert. Dokumenttext bleibt verschlüsselt."}else{"Vectors are stored in plaintext. Document text stays encrypted."}}</p>
                                </Show>
                            </Show>
                            <button disabled=move||ui.busy.get()||workspace_name.get().trim().is_empty()>{move||if german(){"Workspace erstellen"}else{"Create workspace"}}</button>
                        </form>
                    </details>
                </div></Show>
            </aside>
            <main class="app-shell__main">
                <Show when=move||!ui.recovery.get().is_empty()><section class="recovery"><strong>"Save your recovery phrase privately"</strong><pre>{move||ui.recovery.get()}</pre><button on:click=move|_|ui.recovery.set(String::new())>"I saved the phrase"</button></section></Show>
                <div class="native-feedback" hidden=move||ui.error.get().is_empty()&&ui.message.get().is_empty()&&!ui.busy.get()><Show when=move||!ui.error.get().is_empty()><div class="error" role="alert">{move||ui.error.get()}</div></Show><span role="status">{move||if ui.busy.get(){"Working…".into()}else{ui.message.get()}}</span><Show when=move||ui.busy.get()><button on:click=move|_|ui.cancel()>"Cancel"</button></Show></div>
                <div class="native-view" hidden=move||tab.get()!="Library"><Library ui=ui show_workspace_form=show_workspace_form active=Signal::derive(move||tab.get()=="Library")/></div>
                <div class="native-view" hidden=move||tab.get()!="Chat"><Chat ui=ui/></div>
                <div class="native-view" hidden=move||tab.get()!="Notes"><notes::Notes ui=ui active=Signal::derive(move||tab.get()=="Notes")/></div>
                <div class="native-view" hidden=move||tab.get()!="Todos"><tasks::Tasks ui=ui active=Signal::derive(move||tab.get()=="Todos")/></div>
                <div class="native-view" hidden=move||tab.get()!="Calendar"><calendar::Calendar ui=ui active=Signal::derive(move||tab.get()=="Calendar")/></div>
                <div class="native-view" hidden=move||tab.get()!="Writing"><writing::Writing ui=ui active=Signal::derive(move||tab.get()=="Writing")/></div>
                <div class="native-view" hidden=move||tab.get()!="Quiz"><quiz::Quiz ui=ui active=Signal::derive(move||tab.get()=="Quiz")/></div>
                <div class="native-view" hidden=move||tab.get()!="Transcription"><transcription::Transcription ui=ui/></div>
                <div class="native-view" hidden=move||tab.get()!="Translation"><translation::Translation ui=ui active=Signal::derive(move||tab.get()=="Translation")/></div>
            </main>
        </div>
        <reader::Reader ui=ui/>
        <Settings ui=ui open=settings/>
    }
}

#[component]
fn DocumentActions(
    ui: Ui,
    document: i64,
    generated: bool,
    title: String,
    summary_document: RwSignal<Option<(i64, String)>>,
) -> impl IntoView {
    let summary_title = title.clone();
    let open = RwSignal::new(false);
    let focused = RwSignal::new(0usize);
    let wrapper = NodeRef::<leptos::html::Div>::new();
    let trigger = NodeRef::<leptos::html::Button>::new();
    let refresh = NodeRef::<leptos::html::Button>::new();
    let replace = NodeRef::<leptos::html::Button>::new();
    let reindex = NodeRef::<leptos::html::Button>::new();
    let summary = NodeRef::<leptos::html::Button>::new();
    let count = if generated { 3 } else { 4 };
    let menu_id = format!("native-document-actions-{document}");
    let controls = menu_id.clone();
    let focus = move |index: usize| {
        focused.set(index);
        let button = if index == count - 1 {
            summary
        } else if index == count - 2 {
            reindex
        } else if index == count - 3 {
            replace
        } else {
            refresh
        };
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
        <button type="button" class="library__row-menu-btn" node_ref=trigger aria-label="Document actions" aria-haspopup="menu" aria-expanded=move||open.get() aria-controls=controls disabled=move||ui.busy.get()
            on:click=move|_|{focused.set(0);open.update(|value|*value= !*value);}
            on:keydown=move|event|{if event.key()=="ArrowDown"||event.key()=="ArrowUp"{event.prevent_default();focused.set(if event.key()=="ArrowUp"{count-1}else{0});open.set(true);}}><Icon kind="More"/></button>
        <Show when=move||open.get()><div class="library__row-menu" id=menu_id.clone() role="menu" aria-label=title.clone()
            on:keydown=move|event|{let index=focused.get_untracked();match event.key().as_str(){"Escape"=>{event.prevent_default();event.stop_propagation();close();},"Tab"=>close(),"ArrowDown"=>{event.prevent_default();focus((index+1)%count);},"ArrowUp"=>{event.prevent_default();focus((index+count-1)%count);},"Home"=>{event.prevent_default();focus(0);},"End"=>{event.prevent_default();focus(count-1);},_=>{}}}>
            <Show when=move||!generated><button type="button" role="menuitem" tabindex="-1" node_ref=refresh disabled=move||ui.busy.get() on:focus=move|_|focused.set(0) on:click=move|_|{close();ui.revise_document(document,"refresh_document");}><Icon kind="Refresh"/>"Refresh"</button></Show>
            <button type="button" role="menuitem" tabindex="-1" node_ref=replace disabled=move||ui.busy.get() on:focus=move|_|focused.set(count-3) on:click=move|_|{close();ui.revise_document(document,"replace_document_source");}><Icon kind="Replace"/>"Replace file…"</button>
            <button type="button" role="menuitem" tabindex="-1" node_ref=reindex disabled=move||ui.busy.get() title="Rebuild passages; use Index afterwards to update semantic search" on:focus=move|_|focused.set(count-2) on:click=move|_|{close();ui.revise_document(document,"reindex_document");}><Icon kind="Reindex"/>"Reindex"</button>
            <button type="button" role="menuitem" tabindex="-1" node_ref=summary on:focus=move|_|focused.set(count-1) on:click={let title=summary_title.clone();move|_|{close();summary_document.set(Some((document,title.clone())));}}>{move||if translation::language(ui)=="de"{"Zusammenfassung"}else{"Summary"}}</button>
        </div></Show>
    </div>}
}

#[component]
fn Library(ui: Ui, show_workspace_form: Callback<()>, active: Signal<bool>) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let submitted = RwSignal::new(String::new());
    let summary_document = RwSignal::new(None::<(i64, String)>);
    let organization = RwSignal::new(Value::Null);
    let folder_filter = RwSignal::new("all".to_owned());
    let order = RwSignal::new("relevance".to_owned());
    let status_filter = RwSignal::new("");
    let date_days = RwSignal::new(0_u16);
    let presentation = RwSignal::new("list");
    let tree_expansion = RwSignal::new(std::collections::BTreeMap::<String, bool>::new());
    let german = move || translation::language(ui) == "de";
    let workspace = Memo::new(move |_| ui.status.get()["workspace"].as_u64());
    let dragging = RwSignal::new(false);
    let accepts_drop = move || active.get_untracked()
        && !ui.busy.get_untracked()
        && workspace.get_untracked().is_some();
    Effect::new(move |_| {
        let _ = (active.get(), workspace.get());
        dragging.set(false);
    });
    if let Some(window) = web_sys::window() {
        let events = ["loklm-library-drag-enter", "loklm-library-drag-leave", "loklm-library-drag-drop"];
        let listener = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
            match event.type_().as_str() {
                "loklm-library-drag-enter" => dragging.set(accepts_drop()),
                "loklm-library-drag-drop" => {
                    let was_dragging = dragging.get_untracked();
                    dragging.set(false);
                    if was_dragging && accepts_drop() {
                        ui.run(json!({"action":"import_dropped","workspace":ui.workspace()}));
                    }
                }
                _ => dragging.set(false),
            }
        });
        for event in events {
            let _ = window.add_event_listener_with_callback(event, listener.as_ref().unchecked_ref());
        }
        let listener = StoredValue::new_local((window, listener));
        on_cleanup(move || listener.with_value(|(window, listener)| {
            for event in events {
                let _ = window.remove_event_listener_with_callback(event, listener.as_ref().unchecked_ref());
            }
        }));
    }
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
        tree_expansion.set(Default::default());
    });
    let date_limit = move || {
        let days = date_days.get();
        (days > 0).then(|| (js_sys::Date::now() / 1000.0) as i64 - i64::from(days) * 86_400)
    };
    let search = move |text: String| {
        ui.hits.set(Vec::new());
        if text.is_empty() {
            ui.message.set(String::new());
        } else {
            ui.run(json!({"action":"search","query":text,"sort":order.get_untracked(),"added_after":date_limit()}));
        }
    };
    let visible_documents = move || {
        let state = organization.get();
        let filter = folder_filter.get();
        let mut documents: Vec<_> = ui.docs.get().into_iter()
            .map(|doc| {let options = metadata(&state,&doc["id"]); (doc, options)})
            .filter(|(doc, _)| {
                let status=doc["status"].as_str().unwrap_or_default();
                let matches_status = match status_filter.get() {
                    "" => true,
                    "indexing" => matches!(status,"pending"|"indexing"|"reembedding"),
                    filter => status==filter,
                };
                matches_status && date_limit().is_none_or(|limit|doc["added_at"].as_i64().is_some_and(|date|date>=limit))
            })
            .filter(|(_, options)| match filter.as_str() {
                "all" => true,
                "unfiled" => options["folder"].is_null(),
                "pinned" => options["pinned"] == true,
                tag if tag.starts_with("tag:") => options["tags"].as_array().is_some_and(|tags|tags.contains(&json!(&tag[4..]))),
                folder => folder.parse::<i64>().ok().is_some_and(|id|options["folder"]==json!(id)),
            }).collect();
        if order.get() == "filename" {
            let locales = js_sys::Array::new();
            let options = js_sys::Object::new();
            documents.sort_by(|(left, _), (right, _)| {
                js_sys::JsString::from(left["title"].as_str().unwrap_or_default())
                    .locale_compare(right["title"].as_str().unwrap_or_default(), &locales, &options)
                    .cmp(&0)
            });
        } else {
            documents.sort_by_key(|(doc, _)| std::cmp::Reverse(doc["added_at"].as_i64()));
        }
        documents.sort_by_key(|(_, options)| options["pinned"] != true);
        documents
    };
    view! {<section class="library">
        <Show when=move||dragging.get()><div class="native-library-drop" aria-hidden="true">
            {move||if german(){"Dokumente zum Importieren ablegen"}else{"Drop documents to import"}}
        </div></Show>
        <header class="native-library-header"><div><h1>{move||{let status=ui.status.get();let id=&status["workspace"];status["workspaces"].as_array().and_then(|a|a.iter().find(|w|&w["id"]==id)).and_then(|w|w["name"].as_str()).unwrap_or(if german(){"Bibliothek"}else{"Library"}).to_string()}}</h1><p class="muted">{move||match (german(),codebase()){
            (true,true)=>"Codebasis-Arbeitsbereich",
            (false,true)=>"Codebase workspace",
            (true,false)=>"Deine Dokumente bleiben privat auf diesem Gerät.",
            (false,false)=>"Your documents, stored privately on this device.",
        }}</p></div><button class="primary" disabled=move||ui.busy.get()||workspace.get().is_none() on:click=move|_|ui.run(json!({"action":"import"}))>{move||if german(){"Dokumente importieren"}else{"Import documents"}}</button></header>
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
        <form class="native-search" on:submit=move|e|{
            e.prevent_default();
            let text=query.get_untracked().trim().to_owned();
            submitted.set(text.clone());
            search(text);
        }>
            <input aria-label=move||if german(){"Dokumente durchsuchen"}else{"Search documents"}
                placeholder=move||if german(){"Dokumente durchsuchen…"}else{"Search your documents…"}
                prop:value=move||query.get() on:input=move|e|query.set(event_target_value(&e))/>
            <button disabled=move||ui.busy.get()||workspace.get().is_none()>{move||if german(){"Suchen"}else{"Search"}}</button>
            <Show when=move||!submitted.get().is_empty()><button type="button" disabled=move||ui.busy.get() on:click=move|_|{
                query.set(String::new()); submitted.set(String::new()); search(String::new());
            }>{move||if german(){"Suche leeren"}else{"Clear search"}}</button></Show>
        </form>
        <LibraryOrganization ui=ui organization=organization filter=folder_filter/>
        <Show when=move||workspace.get().is_some()>
            <div class="toolbar native-library-discovery">
                <label>{move||if german(){"Dokumente sortieren"}else{"Sort documents"}}
                    <select disabled=move||ui.busy.get() prop:value=move||order.get() on:change=move|event|{
                        order.set(event_target_value(&event));
                        let text=submitted.get_untracked();
                        if !text.is_empty(){search(text);}
                    }>
                        <option value="relevance">{move||if german(){"Relevanz"}else{"Relevance"}}</option>
                        <option value="filename">{move||if german(){"Dateiname"}else{"Filename"}}</option>
                        <option value="added">{move||if german(){"Importdatum"}else{"Date added"}}</option>
                    </select>
                </label>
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
                <Show when=move||submitted.get().is_empty()>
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
            <Show when=move||submitted.get().is_empty()>
                <div class="toolbar native-library-view-mode" role="group" aria-label=move||if german(){"Bibliotheksansicht"}else{"Library view"}>
                    {[("list","List","Liste"),("folder","Folders","Ordner"),("location","By location","Nach Speicherort")].into_iter().map(|(mode,en,de)|view!{
                        <button aria-pressed=move||(presentation.get()==mode).to_string()
                            on:click=move|_|presentation.set(mode)>{move||if german(){de}else{en}}</button>
                    }).collect_view()}
                </div>
            </Show>
        </Show>
        <Show when=move||workspace.get().is_none()>
            <section class="empty native-library-no-workspace">
                <h2>{move||if german(){"Kein Arbeitsbereich geöffnet"}else{"No workspace open"}}</h2>
                <p>{move||if german(){"Wähle einen Arbeitsbereich oder erstelle einen, um Dokumente zu importieren."}else{"Select or create a workspace to import documents."}}</p>
                <button type="button" class="primary" on:click=move|_|show_workspace_form.run(())>
                    {move||if german(){"Arbeitsbereich erstellen"}else{"Create workspace"}}
                </button>
            </section>
        </Show>
        <Show when=move||workspace.get().is_some() && submitted.get().is_empty()>
            {move||{
                let docs=visible_documents();
                let mode=presentation.get();
                if mode=="list" {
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
                        compare,
                    )
                } else {
                    crate::library_tree::virtual_folders(docs, &organization.get(), compare)
                };
                let groups = groups.into_iter().map(|group|library_group(ui, group, summary_document, tree_expansion, true))
                    .collect_view();
                let unfiled = (!loose.is_empty()).then(|| {
                    view!{<LibraryTable ui=ui docs=loose summary_document=summary_document/>}
                });
                view! { {groups}{unfiled} }.into_any()
            }}
            <Show when=move||ui.docs.get().is_empty()><div class="empty">{move||if german(){"Importiere ein Dokument, um deine Bibliothek aufzubauen."}else{"Import a document to start building your library."}}</div></Show>
            <Show when=move||!ui.docs.get().is_empty() && visible_documents().is_empty()><div class="empty" role="status">{move||if german(){"Keine Dokumente entsprechen diesem Filter."}else{"No documents match this filter."}}</div></Show>
        </Show>
        <Show when=move||!submitted.get().is_empty()&&!ui.busy.get()&&ui.hits.get().is_empty()&&ui.error.get().is_empty()>
            <div class="empty" role="status">{move||if german(){"Keine passenden Quellen. Suche mit einem anderen Begriff."}else{"No matching sources. Try another word."}}</div>
        </Show>
        <Show when=move||!submitted.get().is_empty()&&!ui.hits.get().is_empty()><section class="native-search-results"><h2>{move||if german(){"Quellenabschnitte"}else{"Source passages"}}</h2>{move||ui.hits.get().into_iter().map(|h|{let id=h["chunk_id"].clone();view!{<button class="hit" disabled=move||ui.busy.get() on:click=move|_|ui.run(json!({"action":"source","chunk_id":id,"workspace":ui.workspace()}))><strong>{h["title"].as_str().unwrap_or("").to_string()}</strong><p>{h["text"].as_str().unwrap_or("").chars().take(350).collect::<String>()}</p></button>}}).collect_view()}</section></Show>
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
            <summary>{group.name} <span class="muted">{count}</span></summary>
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
                view! {<tr>
                    <td>
                        <button class="native-document-link" disabled=move||ui.busy.get()
                            on:click=move|_|ui.run(json!({"action":"document","workspace":ui.workspace(),"document_id":id,"offset":0}))>
                            {title.clone()}
                        </button>
                        {pinned.then(||view!{<span class="muted">{move||if german(){" · Angeheftet"}else{" · Pinned"}}</span>})}
                        {matches!(status.as_str(),"failed"|"pending"|"indexing").then(||view!{
                            <span class="muted native-document-status">{move|| match (german(),status.as_str()) {
                                (true,"failed")=>"Fehlgeschlagen", (false,"failed")=>"Failed",
                                (true,_)=>"Indexierung", (false,_)=>"Indexing",
                            }}</span>
                        })}
                    </td>
                    <td>{doc["chunk_count"].to_string()}</td>
                    <td>{match doc["mime_type"].as_str(){
                        Some("text/html")=>"HTML",Some("text/markdown")=>"Markdown",Some("text/plain")=>"Text",
                        Some("application/pdf")=>"PDF",Some("application/vnd.openxmlformats-officedocument.wordprocessingml.document")=>"DOCX",_=>"—",
                    }}</td>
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
                            <dt>{if german(){"Quelldateien"}else{"Source files"}}</dt><dd>{format!("{} B",value["sourceBytes"])}</dd>
                            <dt>{if german(){"Verschlüsselte Datenbank"}else{"Encrypted database"}}</dt><dd>{format!("{} B",value["databaseBytes"])}</dd>
                            <dt>{if german(){"Gespeicherte native Vektoren"}else{"Stored native vectors"}}</dt><dd>{value["storedNativeVectors"].to_string()}</dd>
                            <dt>{if german(){"Vektordaten"}else{"Vector payload"}}</dt><dd>{format!("{} B",value["vectorPayloadBytes"])}</dd>
                            {value["plaintextVectorFileBytes"].as_i64().map(|bytes|view!{
                                <dt>{if german(){"Vektordatei im Klartext"}else{"Plaintext vector file"}}</dt><dd>{format!("{bytes} B")}</dd>
                                <dt>{if german(){"Speicherplatz geschlossen und offen"}else{"Storage closed and open"}}</dt><dd>{format!("{} B",value["atRestBytes"])}</dd>
                                <dt>{if german(){"Vektorentschlüsselung beim Öffnen"}else{"Vector decryption on open"}}</dt><dd>"0 ms"</dd>
                            })}
                        </dl>
                    }.into_any(),
                    Some(Err(error))=>view!{<p class="error" role="alert">{error}</p>}.into_any(),
                    None=>().into_any(),
                }}
            </details>
        </Show>
    }
}

#[component]
fn FolderSync(ui: Ui) -> impl IntoView {
    let removing = RwSignal::new(None::<String>);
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
        let _ = workspace.get();
        removing.set(None);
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
                        <button disabled=move||ui.busy.get() on:click=move|_|removing.set(Some(name.clone()))>
                            {move||if german(){"Verbindung trennen"}else{"Disconnect"}}
                        </button></li>}
                }).collect_view()}</ul>
                <Show when=move||removing.get().is_some()>
                    <p>{move||if german(){"Indexierte Kopien aus diesem Ordner entfernen? Quelldateien und Kopien aus anderen verbundenen Ordnern bleiben erhalten."}else{"Remove indexed copies from this folder? Source files and copies covered by another connected folder are kept."}}</p>
                    <button disabled=move||ui.busy.get() on:click=move|_|{
                        if let Some(path)=removing.get_untracked(){ui.run(json!({"action":"disconnect_sync_folder","workspace":ui.workspace(),"path":path}));}
                        removing.set(None);
                        ui.sync_receipt.set(Value::Null);
                    }>{move||if german(){"Trennung bestätigen"}else{"Confirm disconnect"}}</button>
                    <button on:click=move|_|removing.set(None)>{move||if german(){"Ordner behalten"}else{"Keep folder"}}</button>
                </Show>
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
                    <p class="error" role="alert">{move||ui.error.get()}</p>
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
                    <div class="toolbar">
                        <button type="button" class="primary" disabled=move||ui.busy.get()||selected.with(|values|values.is_empty())
                            on:click=move|_|save_scope(selected.with_untracked(|values|values.iter().cloned().collect()))>
                            {move||if german(){"Auswahl indexieren"}else{"Index selected directories"}}
                        </button>
                        <Show when=move||scope.get()["mode"]=="add">
                            <button type="button" disabled=move||ui.busy.get() on:click=move|_|save_scope(Vec::new())>
                                {move||if german(){"Alles indexieren"}else{"Index everything"}}
                            </button>
                        </Show>
                    </div>
                }>
                    <p>{move||if german(){".gitignore legt fest, welche Verzeichnisse indexiert werden."}else{".gitignore controls which directories are indexed."}}</p>
                </Show>
                <Show when=move||scope.get()["mode"]=="edit">
                    <button type="button" disabled=move||ui.busy.get() on:click=move|_|scope.set(Value::Null)>
                        {move||if scope.get()["governed"]==true {
                            if german(){"Schließen"}else{"Close"}
                        } else if german(){"Abbrechen"}else{"Cancel"}}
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
                    {move||{let count=selected().len(); if count==0 {"Sources: all documents".into()} else {format!("Sources: {count} selected")}}}
                </button>
                <Show when=move||open.get()>
                    <fieldset><legend>"Use documents in this conversation"</legend>
                        <button type="button" disabled=move||ui.busy.get()||selected().is_empty()
                            on:click=move|_|ui.run(json!({"action":"set_conversation_documents","workspace":ui.workspace(),"id":ui.conversation(),"documents":[]}))>"Use all documents"</button>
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
fn Chat(ui: Ui) -> impl IntoView {
    let draft = RwSignal::new(String::new());
    let language = RwSignal::new("auto".to_string());
    let submit = move || {
        let workspace = ui.workspace();
        let query = draft.get_untracked();
        if ui.busy.get_untracked() || workspace.is_null() || organizer_blank(&query) {
            return;
        }
        ui.run(json!({
            "action":"ask",
            "workspace":workspace,
            "conversation":ui.conversation(),
            "query":query,
            "language":answer_language_payload(&language.get_untracked()),
        }));
        draft.set(String::new());
    };
    let history = RwSignal::new(false);
    let rename = RwSignal::new(false);
    let title = RwSignal::new(String::new());
    let remove = RwSignal::new(false);
    // At most one open translate panel, keyed by message id as the original.
    let translate_open = RwSignal::new(Value::Null);
    // The panel target defaults to the UI language and follows a language change.
    let translate_target = RwSignal::new(translation::language(ui).to_string());
    let last_language = RwSignal::new(translation::language(ui));
    Effect::new(move |_| {
        let current = translation::language(ui);
        if current != last_language.get_untracked() {
            last_language.set(current);
            translate_target.set(current.into());
        }
    });
    // Retire drafts/confirmation on workspace or conversation changes, including lock.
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
            draft.set(String::new());
            rename.set(false);
            remove.set(false);
        }
    });
    view! {<section class="chat">
        <header class="chat__header"><h1 class="chat__header-title">{move||ui.conversation_page.get()["conversation"]["title"].as_str().unwrap_or("New conversation").to_string()}</h1><button disabled=move||ui.busy.get()||ui.status.get()["workspace"].is_null() on:click=move|_|history.update(|v|*v= !*v)>"History"</button><button disabled=move||ui.busy.get()||ui.status.get()["workspace"].is_null() on:click=move|_|ui.run(json!({"action":"create_conversation","workspace":ui.workspace(),"name":""}))>"New chat"</button><button disabled=move||ui.busy.get()||ui.conversation_page.get().is_null() on:click=move|_|{title.set(ui.conversation_page.get_untracked()["conversation"]["title"].as_str().unwrap_or("").into());rename.update(|v|*v= !*v);}>"Rename"</button><button disabled=move||ui.busy.get()||ui.conversation_page.get().is_null() on:click=move|_|remove.set(true)>"Delete chat"</button></header>
        <ConversationSources ui=ui/>
        <Show when=move||rename.get()><form class="toolbar native-chat-controls" on:submit=move|e|{e.prevent_default();ui.run(json!({"action":"rename_conversation","workspace":ui.workspace(),"id":ui.conversation(),"name":title.get_untracked()}));rename.set(false);} ><input aria-label="Conversation title" prop:value=move||title.get() on:input=move|e|title.set(event_target_value(&e))/><button disabled=move||ui.busy.get()>"Save title"</button></form></Show>
        <Show when=move||remove.get()><div class="remove-confirmation" role="group" aria-label="Confirm conversation deletion"><p>"Delete this conversation and its messages? Library documents and original files remain unchanged."</p><button disabled=move||ui.busy.get() on:click=move|_|{ui.run(json!({"action":"remove_conversation","workspace":ui.workspace(),"id":ui.conversation()}));remove.set(false);}>"Confirm chat deletion"</button><button on:click=move|_|remove.set(false)>"Keep chat"</button></div></Show>
        <Show when=move||history.get()><section class="native-history" aria-label="Conversation history">{move||ui.conversations.get()["items"].as_array().cloned().unwrap_or_default().into_iter().map(|c|{let id=c["id"].clone();view!{<button disabled=move||ui.busy.get() on:click=move|_|{ui.run(json!({"action":"select_conversation","workspace":ui.workspace(),"id":id}));history.set(false);} >{c["title"].as_str().unwrap_or("Untitled conversation").to_string()}<small>{format!(" · {} messages",c["message_count"])}</small></button>}}).collect_view()}<div class="toolbar"><button disabled=move||ui.busy.get()||ui.conversations.get()["offset"].as_u64().unwrap_or(0)==0 on:click=move|_|ui.run(json!({"action":"list_conversations","workspace":ui.workspace(),"offset":ui.conversations.get_untracked()["offset"].as_u64().unwrap_or(0).saturating_sub(50)}))>"Previous chats"</button><button disabled=move||{let c=ui.conversations.get();ui.busy.get()||c["offset"].as_u64().unwrap_or(0)+50>=c["total"].as_u64().unwrap_or(0)} on:click=move|_|ui.run(json!({"action":"list_conversations","workspace":ui.workspace(),"offset":ui.conversations.get_untracked()["offset"].as_u64().unwrap_or(0)+50}))>"More chats"</button></div></section></Show>
        <div class="chat__messages"><div class="chat__inner">
            <Show when=move||ui.conversation_page.get()["has_older"]==true><button disabled=move||ui.busy.get() on:click=move|_|ui.run(json!({"action":"select_conversation","workspace":ui.workspace(),"id":ui.conversation(),"before":ui.conversation_page.get_untracked()["messages"][0]["id"]}))>"Older messages"</button></Show>
            <Show when=move||ui.conversation_page.get()["is_latest"]==false><button disabled=move||ui.busy.get() on:click=move|_|ui.run(json!({"action":"select_conversation","workspace":ui.workspace(),"id":ui.conversation()}))>"Latest messages"</button></Show>
            {move||ui.conversation_page.get()["messages"].as_array().cloned().unwrap_or_default().into_iter().map(|m|{let text=m["content"].as_str().unwrap_or("").to_string();let citations=m["citations"].as_array().cloned().unwrap_or_default();let hits=m["hits"].as_array().cloned().unwrap_or_default();let saved=hits.clone();let has_saved=!saved.is_empty();let user=m["role"]=="user";let can_copy=m["role"]=="assistant"&&!text.is_empty();let copy_text=text.clone();let copy_id=m["id"].clone();let translate_id=m["id"].clone();let panel_id=m["id"].clone();let panel_text=text.clone();let can_regenerate=can_copy&&ui.conversation_page.get()["is_latest"]==true&&ui.conversation_page.get()["messages"].as_array().and_then(|rows|rows.iter().rfind(|row|row["role"]=="assistant")).is_some_and(|last|last["id"]==m["id"]);view!{<article class=if user{"chat__message-row bubble bubble--user native-message--user"}else{"chat__message-row bubble bubble--assistant"}><span class="muted">{if user{"You"}else{"LokLM"}}</span><div class="native-message-content">{if user { view!{<span>{text}</span>}.into_any() } else { answer_view(text,citations,hits,ui).into_any() }}</div><Show when=move||can_copy><div class="chat__msg-actions" role="toolbar" aria-label="Message actions"><button type="button" class="chat__msg-action" aria-label="Copy" title="Copy" on:click={let text=copy_text.clone();let id=copy_id.clone();move|_|ui.copy_message(id.clone(),&text)}><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/></svg></button><button type="button" class="chat__msg-action" aria-label=move||translation::text(ui).action_translate title=move||translation::text(ui).action_translate on:click={let id=translate_id.clone();move|_|translate_open.update(|open|{if *open==id{*open=Value::Null}else{*open=id.clone()}})}><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m5 8 6 6"/><path d="m4 14 6-6 2-3"/><path d="M2 5h12"/><path d="M7 2h1"/><path d="m22 22-5-10-5 10"/><path d="M14 18h6"/></svg></button><Show when=move||can_regenerate><button type="button" class="chat__msg-action" aria-label="Regenerate" title="Regenerate" disabled=move||ui.busy.get() on:click=move|_|ui.regenerate(draft,language.get_untracked())><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 11a9 9 0 0 1 15-6.7L21 7M21 3v4h-4M21 13a9 9 0 0 1-15 6.7L3 17M7 17H3v4"/></svg></button></Show></div></Show><Show when={let id=panel_id.clone();move||can_copy&&translate_open.get()==id}><translation::TranslatePanel ui=ui content=panel_text.clone() open=translate_open target=translate_target/></Show><Show when=move||has_saved><details class="native-saved-sources"><summary>"Saved sources"</summary>{saved.clone().into_iter().map(|h|{let id=h["chunk_id"].clone();view!{<button disabled=move||ui.busy.get() on:click=move|_|ui.run(json!({"action":"source","workspace":ui.workspace(),"chunk_id":id}))>{h["title"].as_str().unwrap_or("Source").to_string()}</button>}}).collect_view()}</details></Show></article>}}).collect_view()}
            <Show when=move||ui.conversation_page.get()["messages"].as_array().is_none_or(|a|a.is_empty())&&!ui.answering.get()><div class="chat__messages-empty"><h2>"Ask your documents"</h2><p>"Start a conversation with sources from this workspace."</p></div></Show>
            <Show when=move||ui.answering.get()><article class="chat__message-row bubble bubble--user native-message--user"><div class="native-message-content">{move||ui.pending_question.get()}</div></article><article class="native-message"><span class="muted">"Provisional answer · checking citations"</span><div class="native-message-content">{move||ui.answer.get()}</div></article></Show>
        </div></div>
        <form class="chat__input-wrap native-composer" on:submit=move|event|{
            event.prevent_default();
            submit();
        }>
            <textarea class="chat__input" aria-label="Message" placeholder="Ask a question about your documents…"
                prop:value=move||draft.get() on:input=move|event|draft.set(event_target_value(&event))
                on:keydown=move|event|{
                    if event.key()=="Enter" && !event.is_composing() && event.key_code()!=229
                        && !event.shift_key() && !event.ctrl_key() && !event.meta_key() && !event.alt_key()
                    {
                        event.prevent_default();
                        submit();
                    }
                }
                rows="2"></textarea><div class="toolbar"><select aria-label="Answer language" prop:value=move||language.get() on:change=move|e|language.set(event_target_value(&e))><option value="auto">"Account preference"</option><option value="en">"English"</option><option value="de">"Deutsch"</option></select><button class="primary" disabled=move||ui.busy.get()||draft.get().trim().is_empty()||ui.status.get()["workspace"].is_null()>"Send"</button></div>
        </form>
    </section>}
}

#[component]
fn GpuModels(ui: Ui) -> impl IntoView {
    let available = move || {
        ui.status.get()["gpu"]["build"]["load_blocker"].is_null()
            && ui.status.get()["gpu"]["build"]["compiled_gpu_backend"].is_string()
    };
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
        <h2>"Local models"</h2>
        <p class="muted">"Choose a GPU, then select your existing LokLM model files. GPU testing is still pending."</p>
        <Show when=move||!available()><p role="status">"This build has no supported GPU backend. Model loading is unavailable."</p></Show>
        <button disabled=move||ui.busy.get()||!available() on:click=move|_|ui.run(json!({"action":"discover_gpu","workspace":ui.workspace()}))>"Find GPUs"</button>
        <label for="gpu-device">"GPU"</label>
        <select id="gpu-device" disabled=move||ui.busy.get()||!available()||ui.status.get()["gpu"]["inventory_current"]!=true
            prop:value=selected_key on:change=move|event|{
                let key=event_target_value(&event);
                let status=ui.status.get_untracked();
                let chosen=status["gpu"]["devices"].as_array().and_then(|devices|devices.iter().find(|d|
                    format!("{}:{}",d["device"]["backend"].as_str().unwrap_or(""),d["device"]["registry_index"].as_u64().unwrap_or(u64::MAX))==key));
                if let Some(device)=chosen {
                    ui.run(json!({"action":"select_gpu","workspace":ui.workspace(),"revision":status["gpu"]["revision"],
                        "backend":device["device"]["backend"],"registry_index":device["device"]["registry_index"]}));
                }
            }>
            <option value="" disabled=true>"Select a GPU"</option>
            {move||ui.status.get()["gpu"]["devices"].as_array().cloned().unwrap_or_default().into_iter().map(|d|{
                let value=format!("{}:{}",d["device"]["backend"].as_str().unwrap_or(""),d["device"]["registry_index"].as_u64().unwrap_or(u64::MAX));
                let label=format!("{} — {}",d["name"].as_str().unwrap_or("GPU"),d["description"].as_str().unwrap_or(""));
                view!{<option value=value>{label}</option>}
            }).collect_view()}
        </select>
        <p class="muted">{move||{
            let status=ui.status.get();
            status["gpu"]["devices"].as_array().and_then(|devices|devices.iter().find(|d|d["device"]==status["gpu"]["selected"]))
                .map(|d|format!("GPU selected. Memory observed: {:.1} GiB available of {:.1} GiB; not reserved.",
                    d["free_bytes"].as_u64().unwrap_or(0) as f64/1_073_741_824.0,
                    d["total_bytes"].as_u64().unwrap_or(0) as f64/1_073_741_824.0))
                .unwrap_or_else(||"Find GPUs and select one to enable model loading.".into())
        }}</p>
        <p class="muted">"Finding GPUs or selecting one unloads current models. Selection resets when you lock or change workspace."</p>
        <div class="toolbar">{[("generator","Load Qwen3.5-4B"),("bge","Load BGE-M3"),("qwen_embedding","Load Qwen3 embedding"),("reranker","Load BGE reranker")].into_iter().map(|(kind,label)|view!{
            <button disabled=move||ui.busy.get()||!available()||ui.status.get()["gpu"]["selected"].is_null()||(kind=="reranker"&&ui.status.get()["settings"]["rerankerEnabled"]==false)
                on:click=move|_|ui.run(json!({"action":"load_model","kind":kind,"workspace":ui.workspace(),"gpu_revision":ui.status.get_untracked()["gpu"]["revision"]}))>{label}</button>
        }).collect_view()}
            <button disabled=move||ui.busy.get()||ui.status.get()["workspace"].is_null()||ui.status.get()["models"]["embedding"]!=true
                on:click=move|_|ui.run(json!({"action":"index"}))>"Index workspace"</button>
            <button disabled=move||ui.busy.get() on:click=move|_|ui.run(json!({"action":"unload_models"}))>"Unload models"</button>
        </div>
        <Show when=move||ui.status.get()["models"]["generator"]==true || ui.status.get()["generation"]["on_demand"]==true>
            <label class="settings-row">
                <input type="checkbox" disabled=move||ui.busy.get()
                    prop:checked=move||ui.status.get()["generation"]["on_demand"]==true
                    on:change=move|event|ui.run(json!({"action":"set_generator_on_demand","enabled":event_target_checked(&event)}))/>
                {move||if translation::language(ui)=="de"{"Antwortmodell bei Bedarf laden"}else{"Keep generation model available on demand"}}
            </label>
            <Show when=move||ui.status.get()["generation"]["on_demand"]==true && ui.status.get()["models"]["generator"]!=true>
                <p role="status">{move||if translation::language(ui)=="de"{"Antwortmodell für Bedarf vorbereitet."}else{"Generation model prepared for on-demand use."}}</p>
            </Show>
        </Show>
        {move||["generator","embedding","reranker"].into_iter().filter_map(|kind|{
            let report=ui.status.get()["gpu"]["loaded"][kind].clone();
            report["name"].as_str().map(|name|view!{<p>{format!("{kind}: Model loaded on {name}")}</p>})
        }).collect_view()}
    }
}

#[component]
fn Settings(ui: Ui, open: RwSignal<bool>) -> impl IntoView {
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    let theme = RwSignal::new("system".to_string());
    let minutes = RwSignal::new("15".to_string());
    let language = RwSignal::new("de".to_string());
    let answer_language = RwSignal::new("auto".to_string());
    let week_starts_on = RwSignal::new("1".to_string());
    let reranker_enabled = RwSignal::new(true);
    let section = RwSignal::new("General");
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
                section.set("General");
                current_password.set(String::new());
                new_password.set(String::new());
                confirmation.set(String::new());
                recovery_password.set(String::new());
                let s = ui.status.get_untracked();
                display_name.set(s["displayName"].as_str().unwrap_or_default().into());
                theme.set(s["settings"]["theme"].as_str().unwrap_or("system").into());
                language.set(translation::language(ui).into());
                start_view.set(s["settings"]["startView"].as_str().unwrap_or("library").into());
                modules.set(s["settings"]["modules"].as_object().cloned().map(Value::Object).unwrap_or_else(||json!({})));
                reranker_enabled.set(s["settings"]["rerankerEnabled"] != false);
                answer_language.set(s["settings"]["answerLanguage"].as_str().unwrap_or("auto").into());
                week_starts_on.set(s["settings"]["weekStartsOn"].as_u64().unwrap_or(1).to_string());
                minutes.set(
                    s["settings"]["autoLockMinutes"]
                        .as_u64()
                        .unwrap_or(15)
                        .to_string(),
                );
                let _ = element.show_modal();
            } else if !shown && element.open() {
                element.close();
            }
        }
    });
    view! {<dialog node_ref=dialog class="settings-modal native-settings" aria-label={move||if german(){"Einstellungen"}else{"Settings"}} on:cancel=move|_:web_sys::Event|open.set(false)><header class="settings-modal__header"><div><h2>{move||if german(){"Einstellungen"}else{"Settings"}}</h2><p>{move||if german(){"Deine Einstellungen werden auf diesem Gerät gespeichert."}else{"Your preferences, stored privately on this device."}}</p></div><button class="settings-modal__close" aria-label={move||if german(){"Einstellungen schließen"}else{"Close settings"}} on:click=move|_|open.set(false)>"×"</button></header>
        <div class="settings-modal__layout"><nav class="settings-modal__tabs" aria-label={move||if german(){"Einstellungsbereiche"}else{"Settings sections"}}>{["General","Modules","System","Advanced","Profile","About"].into_iter().map(|name|{let enabled=matches!(name,"General"|"Modules"|"System"|"Advanced"|"Profile");view!{<button class=move||if section.get()==name{"settings-tab settings-tab--active"}else{"settings-tab"} disabled=!enabled title=move||if enabled{""}else if german(){"Noch in der Migration"}else{"Still being migrated"} on:click=move|_|section.set(name)>{move||if german(){match name{"General"=>"Allgemein","Modules"=>"Module","Advanced"=>"Erweitert","Profile"=>"Profil","About"=>"Über LokLM",_=>name}}else{name}}</button>}}).collect_view()}</nav><div class="settings-modal__body">
        <div hidden=move||section.get()!="General"><div class="preferences-heading"><h3>{move||if german(){"Allgemein"}else{"General"}}</h3><p>{move||if german(){"Darstellung und allgemeine Einstellungen."}else{"Appearance and everyday preferences."}}</p></div><h2>{move||if german(){"Darstellung"}else{"Appearance"}}</h2><label for="theme">{move||if german(){"Design"}else{"Theme"}}</label><select id="theme" prop:value=move||theme.get() on:change=move|e|theme.set(event_target_value(&e))><option value="system">"System"</option><option value="dark">{move||if german(){"Dunkel"}else{"Dark"}}</option><option value="light">{move||if german(){"Hell"}else{"Light"}}</option></select>
            <label for="ui-language">{move||if german(){"Sprache"}else{"Language"}}</label><select id="ui-language" prop:value=move||language.get() on:change=move|e|language.set(event_target_value(&e))><option value="de">"Deutsch"</option><option value="en">"English"</option></select><p class="muted">{move||if german(){"Gilt für bereits übersetzte Bereiche."}else{"Applies to supported views, including Writing, Translation and the chat translation panel."}}</p>
            <label for="default-answer-language">{move||if german(){"Standardsprache für Antworten"}else{"Default answer language"}}</label><select id="default-answer-language" prop:value=move||answer_language.get() on:change=move|e|answer_language.set(event_target_value(&e))><option value="auto">{move||if german(){"Automatisch"}else{"Automatic"}}</option><option value="de">"Deutsch"</option><option value="en">"English"</option></select>
            <label for="week-start">{move||if german(){"Wochenbeginn"}else{"Start of week"}}</label><select id="week-start" prop:value=move||week_starts_on.get() on:change=move|e|week_starts_on.set(event_target_value(&e))><option value="1">{move||if german(){"Montag"}else{"Monday"}}</option><option value="0">{move||if german(){"Sonntag"}else{"Sunday"}}</option></select></div>
        <div hidden=move||section.get()!="Modules">
            <div class="preferences-heading"><h3>{move||if german(){"Module"}else{"Modules"}}</h3></div>
            <label for="startup-view">{move||if german(){"Startansicht"}else{"Start view"}}</label>
            <select id="startup-view" prop:value=move||start_view.get() on:change=move|event|start_view.set(event_target_value(&event))>
                {VIEW_NAMES.into_iter().map(|name|view!{<option value=name.to_ascii_lowercase()>{move||view_name(ui,name)}</option>}).collect_view()}
            </select>
            <fieldset>
                <legend>{move||if german(){"Sichtbare Werkzeuge"}else{"Visible tools"}}</legend>
                {VIEW_NAMES.into_iter().skip(2).map(|name|{
                    let key = name.to_ascii_lowercase();
                    let read = key.clone();
                    view!{<label class="settings-row">
                        <input type="checkbox" prop:checked=move||modules.with(|m|m[&read] != false)
                            on:change=move|event|modules.update(|m|m[&key]=json!(event_target_checked(&event))) />
                        {move||view_name(ui,name)}
                    </label>}
                }).collect_view()}
            </fieldset>
        </div>
        <div hidden=move||section.get()!="Advanced"><div class="preferences-heading"><h3>{move||if german(){"Erweitert"}else{"Advanced"}}</h3><p>{move||if german(){"Verhalten und Sicherheit."}else{"Behavior and security."}}</p></div><h2>{move||if german(){"Sicherheit"}else{"Security"}}</h2><label for="auto-lock">{move||if german(){"Bei Inaktivität sperren"}else{"Lock after inactivity"}}</label><select id="auto-lock" prop:value=move||minutes.get() on:change=move|e|minutes.set(event_target_value(&e))><option value="5">{move||if german(){"5 Minuten"}else{"5 minutes"}}</option><option value="15">{move||if german(){"15 Minuten"}else{"15 minutes"}}</option><option value="60">{move||if german(){"60 Minuten"}else{"60 minutes"}}</option><option value="0">{move||if german(){"Nie"}else{"Never"}}</option></select>
            <h2>{move||if german(){"Dokumentsuche"}else{"Document retrieval"}}</h2>
            <label class="settings-row"><input type="checkbox" prop:checked=move||reranker_enabled.get()
                on:change=move|event|reranker_enabled.set(event_target_checked(&event)) />
                {move||if german(){"Suchtreffer neu bewerten"}else{"Rerank search results"}}
            </label>
            <h2>{move||translation::text(ui).settings_title}</h2><p class="muted">{move||translation::text(ui).settings_sub}</p>
            <div class="settings-row"><div class="settings-row__label"><span class="settings-row__label-text">{move||translation::text(ui).settings_status}</span><span class="settings-row__hint">{move||if ui.status.get()["generation"]["ready"]==true{translation::text(ui).state_ready}else{translation::text(ui).state_not_loaded}}</span></div></div>
            <Show when=move||ui.status.get()["generation"]["ready"]!=true><p class="muted">{move||translation::text(ui).settings_not_loaded_hint}</p></Show>
            <Show when=move||ui.status.get()["generation"]["ready"]==true><p class="muted">{move||translation::text(ui).settings_usage_hint}</p></Show>
            <LocalProviderCheck ui=ui open=open/>
            <OllamaGenerationSettings ui=ui open=open/>
            <OllamaEmbeddingSettings ui=ui open=open/>
            <OllamaRerankingSettings ui=ui open=open/>
        </div>
        <div hidden=move||section.get()!="Profile">
            <div class="preferences-heading"><h3>{move||if german(){"Profil"}else{"Profile"}}</h3></div>
            <form on:submit=move|event|{
                event.prevent_default();
                if !ui.busy.get_untracked() {
                    ui.run(json!({"action":"rename_profile","name":display_name.get_untracked()}));
                }
            }>
                <label for="profile-display-name">{move||if translation::language(ui)=="de"{"Anzeigename"}else{"Display name"}}</label>
                <input id="profile-display-name" maxlength="40" prop:value=move||display_name.get()
                    on:input=move|event|display_name.set(event_target_value(&event)) />
                <button class="native-save-settings" disabled=move||ui.busy.get()||organizer_blank(&display_name.get())>
                    {move||if translation::language(ui)=="de"{"Anzeigenamen speichern"}else{"Save display name"}}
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
        <Show when=move||!matches!(section.get(),"System"|"Profile")><button class="native-save-settings" disabled=move||ui.busy.get() on:click=move|_|ui.run(json!({"action":"save_settings","settings":{"theme":theme.get_untracked(),"autoLockMinutes":minutes.get_untracked().parse::<u64>().unwrap_or(15),"language":language.get_untracked(),"answerLanguage":answer_language.get_untracked(),"weekStartsOn":week_starts_on.get_untracked().parse::<u8>().unwrap_or(1),"startView":start_view.get_untracked(),"modules":modules.get_untracked(),"rerankerEnabled":reranker_enabled.get_untracked()}}))>{move||if german(){"Einstellungen speichern"}else{"Save settings"}}</button></Show>
        <div hidden=move||section.get()!="System"><div class="preferences-heading"><h3>"System"</h3><p>{move||if german(){"Lokale Modelle verwalten."}else{"Local model controls."}}</p></div><GpuModels ui=ui/></div>
        <p class="muted">{move||if german(){"Weitere Einstellungen und Module werden noch migriert. Vorhandene Einstellungen bleiben erhalten."}else{"More settings and modules are still being migrated. Existing unsupported settings are preserved."}}</p><Show when=move||!ui.error.get().is_empty()><div role="alert" class="error">{move||ui.error.get()}</div></Show><p role="status">{move||if ui.busy.get(){if german(){"Wird verarbeitet…"}else{"Working…"}.into()}else{ui.message.get()}}</p><Show when=move||ui.busy.get()><button on:click=move|_|ui.cancel()>{move||if german(){"Abbrechen"}else{"Cancel"}}</button></Show>
        </div></div>
    </dialog>}
}

#[component]
fn LocalProviderCheck(ui: Ui, open: RwSignal<bool>) -> impl IntoView {
    let german = move || translation::language(ui) == "de";
    let port = RwSignal::new("11434".to_owned());
    let probing = RwSignal::new(false);
    let result = RwSignal::new(None::<Result<Value, String>>);
    let url = RwSignal::new(String::new());
    let remote = RwSignal::new(false);
    let password = RwSignal::new(String::new());
    let bearer_token = RwSignal::new(String::new());
    let clear_bearer_token = RwSignal::new(false);
    Effect::new(move |_| {
        if open.get() {
            let endpoint = &ui.status.get()["ollamaEndpoint"];
            url.set(endpoint["url"].as_str().unwrap_or("http://localhost:11434").into());
            remote.set(endpoint["allowRemote"] == true);
        } else {
            password.set(String::new());
            bearer_token.set(String::new());
            clear_bearer_token.set(false);
            result.set(None);
        }
    });
    let check = move |input| {
        if probing.get_untracked() { return; }
        probing.set(true);
        result.set(None);
        let generation = ui.generation.get_untracked();
        spawn_local(async move {
            let reply = request(input).await;
            if probing.try_set(false).is_none() && ui.generation.try_get_untracked() == Some(generation) {
                result.set(Some(reply));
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
                ui.run(json!({"action":"save_ollama_endpoint","url":url.get_untracked(),
                    "allow_remote":remote.get_untracked(),"password":current,
                    "bearer_token":(!token.is_empty()).then_some(token),
                    "clear_bearer_token":clear_token}));
            }>
                <h3>{move||if german(){"Gespeicherter Ollama-Endpunkt"}else{"Saved Ollama endpoint"}}</h3>
                <label for="ollama-endpoint">{move||if german(){"Endpunkt-URL"}else{"Endpoint URL"}}</label>
                <input id="ollama-endpoint" type="url" required maxlength="2048" prop:value=move||url.get()
                    on:input=move|event|{url.set(event_target_value(&event));remote.set(false);password.set(String::new());result.set(None);}/>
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
                            on:change=move|event|clear_bearer_token.set(event_target_checked(&event))/>
                        {move||if german(){"Gespeicherten Token entfernen"}else{"Remove saved token"}}
                    </label>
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
                Some(Ok(details))=>{
                    let version=details["version"].as_str().unwrap_or_default().to_owned();
                    let models=details["models"].as_array().into_iter().flatten().filter_map(Value::as_str)
                        .map(str::to_owned).collect::<Vec<_>>();
                    view! {
                        <p role="status">{format!("Ollama {version}")}</p>
                        {if models.is_empty() {
                            view!{<p>{if german(){"Keine lokalen Modelle gefunden."}else{"No local models found."}}</p>}.into_any()
                        } else {
                            view!{<ul>{models.into_iter().map(|name|view!{<li>{name}</li>}).collect_view()}</ul>}.into_any()
                        }}
                    }.into_any()
                }
                Some(Err(error))=>view!{<p class="error" role="alert">{error}</p>}.into_any(),
                None=>().into_any(),
            }}
        </section>
    }
}

#[component]
fn OllamaGenerationSettings(ui: Ui, open: RwSignal<bool>) -> impl IntoView {
    let german = move || translation::language(ui) == "de";
    let name = RwSignal::new(String::new());
    Effect::new(move |_| {
        if open.get() {
            name.set(ui.status.get()["ollamaLlm"]["model"].as_str().unwrap_or_default().into());
        }
    });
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
                if llm["source"]!="ollama" {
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
                <button type="button" disabled=move||ui.busy.get()||ui.status.get()["ollamaLlm"]["source"]!="ollama"
                    on:click=move|_|ui.run(json!({"action":"save_ollama_llm","model":null}))>{move||if german(){"Gebündeltes Sprachmodell verwenden"}else{"Use bundled generation"}}</button>
            </div>
        </form>
    }
}

#[component]
fn OllamaEmbeddingSettings(ui: Ui, open: RwSignal<bool>) -> impl IntoView {
    let german = move || translation::language(ui) == "de";
    let name = RwSignal::new(String::new());
    let changing_provider = RwSignal::new(false);
    Effect::new(move |_| {
        if !ui.busy.get() {
            changing_provider.set(false);
        }
    });
    Effect::new(move |_| {
        if open.get() {
            name.set(ui.status.get()["ollamaEmbedder"]["model"].as_str().unwrap_or_default().into());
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
                "Ollama verwendet den gespeicherten Endpunkt und indexiert nach der Prüfung alle Arbeitsbereiche für die semantische Suche."
            }else{
                "Ollama uses the saved endpoint. Verification is followed by indexing across all workspaces for semantic search."
            }}</p>
            <label for="ollama-embedding-model">{move||if german(){"Ollama-Einbettungsmodell"}else{"Ollama embedding model"}}</label>
            <input id="ollama-embedding-model" required maxlength="256" prop:value=move||name.get()
                disabled=move||ui.busy.get() on:input=move|event|name.set(event_target_value(&event))/>
            <p role="status">{move||{
                let status=ui.status.get();
                let embedding=&status["ollamaEmbedder"];
                if embedding["source"]!="ollama" {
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
                <button type="button" disabled=move||ui.busy.get()||ui.status.get()["ollamaEmbedder"]["source"]!="ollama"
                    on:click=move|_|{
                        changing_provider.set(true);
                        ui.run(json!({"action":"save_ollama_embedder","model":null}));
                    }>{move||if german(){"Gebündeltes Modell verwenden"}else{"Use bundled embedding"}}</button>
                <button type="button" disabled=move||ui.busy.get()||ui.workspace().is_null()||ui.status.get()["ollamaEmbedder"]["ready"]!=true
                    on:click=move|_|ui.run(json!({"action":"index"}))>{move||if german(){"Arbeitsbereich indexieren"}else{"Index workspace"}}</button>
            </div>
            <Show when=move||changing_provider.get() && ui.busy.get()>
                <p role="status">{move||if german(){"Arbeitsbereiche werden indexiert…"}else{"Indexing workspaces…"}}</p>
                <button type="button" on:click=move|_|{
                    changing_provider.set(false);
                    ui.cancel();
                }>{move||if german(){"Indexierung abbrechen"}else{"Cancel indexing"}}</button>
            </Show>
        </form>
    }
}

#[component]
fn OllamaRerankingSettings(ui: Ui, open: RwSignal<bool>) -> impl IntoView {
    let german = move || translation::language(ui) == "de";
    let name = RwSignal::new(String::new());
    Effect::new(move |_| {
        if open.get() {
            name.set(ui.status.get()["ollamaReranker"]["model"].as_str().unwrap_or_default().into());
        }
    });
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
                if reranker["source"]!="ollama" {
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
                <button type="button" disabled=move||ui.busy.get()||ui.status.get()["ollamaReranker"]["source"]!="ollama"
                    on:click=move|_|ui.run(json!({"action":"save_ollama_reranker","model":null}))>{move||if german(){"Gebündelte Neubewertung verwenden"}else{"Use bundled reranking"}}</button>
            </div>
        </form>
    }
}
