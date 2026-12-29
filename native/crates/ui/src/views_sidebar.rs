use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Panel {
    Closed,
    Choose,
    Create,
    Manage(u64),
}

#[component]
pub(super) fn Sidebar(
    ui: Ui,
    expanded: RwSignal<bool>,
    settings: RwSignal<bool>,
    tab: RwSignal<&'static str>,
    panel: RwSignal<Panel>,
) -> impl IntoView {
    let workspace_name = RwSignal::new(String::new());
    let encrypt_vectors = RwSignal::new(true);
    let pending_workspace = RwSignal::new(None::<Value>);
    Effect::new(move |_| {
        if !ui.busy.get()
            && let Some(previous) = pending_workspace.get_untracked()
        {
            pending_workspace.set(None);
            if ui.error.get_untracked().is_empty()
                && ui.status.get_untracked()["workspace"] != previous
            {
                workspace_name.set(String::new());
                encrypt_vectors.set(true);
                panel.set(Panel::Closed);
            }
        }
    });
    let deletion = RwSignal::new(None::<(u64, String)>);
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    // Only re-sort when the workspace list or UI language changes.
    let source = Memo::new(move |_| {
        ui.status.with(|status| {
            let language = if status["settings"]["language"] == "de" {
                "de"
            } else {
                "en"
            };
            (status["workspaces"].clone(), language)
        })
    });
    let entries = Memo::new(move |_| {
        source.with(|(workspaces, language)| {
            let locales = js_sys::Array::of1(&(*language).into());
            let options = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&options, &"sensitivity".into(), &"base".into());
            let _ = js_sys::Reflect::set(&options, &"numeric".into(), &true.into());
            browse::workspace_choices(
                workspaces.as_array().map(Vec::as_slice).unwrap_or_default(),
                |a, b| {
                    js_sys::JsString::from(a)
                        .locale_compare(b, &locales, &options)
                        .cmp(&0)
                },
            )
        })
    });
    let german = move || translation::language(ui) == "de";
    Effect::new(move |_| {
        let open = deletion.get().is_some();
        if let Some(dialog) = dialog.get() {
            if open && !dialog.open() {
                let _ = dialog.show_modal();
            }
            if !open && dialog.open() {
                dialog.close();
            }
        }
    });
    let active = Memo::new(move |_| ui.status.with(|s| s["workspace"].as_u64()));
    let name = move |id: Option<u64>| {
        entries
            .with(|list| {
                list.iter()
                    .find(|w| w["id"].as_u64() == id)
                    .map(|w| workspace_label(w, german()))
            })
            .unwrap_or_else(|| "Workspace".into())
    };
    let switch_label = move || {
        let action = if german() {
            "Workspace auswählen"
        } else {
            "Select workspace"
        };
        active.get().map_or_else(
            || action.to_owned(),
            |id| format!("{action}: {}", name(Some(id))),
        )
    };
    let account = move || {
        ui.status
            .with(|s| s["displayName"].as_str().unwrap_or_default().to_owned())
    };
    let toggle = move || match (expanded.get(), german()) {
        (true, true) => "Seitenleiste einklappen",
        (false, true) => "Seitenleiste ausklappen",
        (true, false) => "Collapse sidebar",
        (false, false) => "Expand sidebar",
    };
    let settings_label = move || {
        if german() {
            "Einstellungen"
        } else {
            "Settings"
        }
    };
    let lock_label = move || if german() { "Sperren" } else { "Lock" };
    let close_label = move || if german() { "Schließen" } else { "Close" };
    let create_label = move || {
        if german() {
            "Neuer Workspace"
        } else {
            "New workspace"
        }
    };
    let menu = NodeRef::<leptos::html::Dialog>::new();
    Effect::new(move |_| {
        let state = panel.get();
        let Some(menu) = menu.get() else { return };
        if state == Panel::Closed {
            menu.close();
            return;
        }
        if !menu.open() {
            let _ = menu.show_modal();
        }
        // The panel contents can change while the native dialog remains open.
        leptos::leptos_dom::helpers::request_animation_frame(move || {
            let selector = match state {
                Panel::Choose => "[aria-current=true]",
                Panel::Create => "input",
                _ => ".native-workspace-rename button",
            };
            if let Some(el) = menu.query_selector(selector).ok().flatten().or_else(|| {
                menu.query_selector(".workspace-options button, .workspace-create")
                    .ok()
                    .flatten()
            }) && let Ok(el) = el.dyn_into::<web_sys::HtmlElement>()
            {
                let _ = el.focus();
            }
        });
    });
    let groups = [
        ("Knowledge", "Wissen", &VIEW_NAMES[..2]),
        ("Planning", "Planung", &VIEW_NAMES[2..5]),
        ("Tools", "Werkzeuge", &VIEW_NAMES[5..]),
    ];
    view! {
        <aside class="app-shell__sidebar">
            <div class="sidebar__top">
                <button class="workspace-switch" aria-haspopup="dialog" aria-controls="workspace-menu"
                    aria-expanded=move|| (panel.get()!=Panel::Closed).to_string()
                    aria-label=switch_label
                    title=switch_label
                    disabled=move||ui.busy.get() on:click=move|_|panel.set(Panel::Choose)>
                    <b aria-hidden="true">{move||active.get().and_then(|id|name(Some(id)).chars().next()).unwrap_or('+').to_uppercase().collect::<String>()}</b>
                    <span>{move||name(active.get())}</span><Icon kind="Switch"/>
                </button>
                <button class="sidebar__toggle" aria-label=toggle title=toggle aria-expanded=move||expanded.get().to_string()
                    on:click=move|_|expanded.update(|v|{*v= !*v;remember("loklm:sidebar:pinned",if *v{"1"}else{"0"});})>
                    <Icon kind="Sidebar"/>
                </button>
            </div>
            <nav class="sidebar__rail" aria-label=move||if german(){"Hauptnavigation"}else{"Main navigation"}>
                {groups.into_iter().map(|(en,de,items)|view!{
                    <Show when=move||ui.status.with(|s|items.iter().any(|n|module_visible(&s["settings"],n)))>
                        <section aria-label=move||if german(){de}else{en}>
                            <h2>{move||if german(){de}else{en}}</h2>
                            {items.iter().copied().map(|name|view!{
                                <Show when=move||ui.status.with(|s|module_visible(&s["settings"],name))>
                                    <button class="sidebar__rail-btn" class:sidebar__rail-btn--active=move||tab.get()==name
                                        disabled=move||ui.busy.get()&&(ui.activity.index.with(Option::is_none)||ui.activity.importing.get())
                                        aria-current=move||if tab.get()==name {Some("page")} else {None}
                                        aria-label=move||view_name(ui,name) title=move||view_name(ui,name)
                                        on:click=move|_|{ui.close_document();tab.set(name);}>
                                        <Icon kind=name/><span>{move||view_name(ui,name)}</span>
                                    </button>
                                </Show>
                            }).collect_view()}
                        </section>
                    </Show>
                }).collect_view()}
            </nav>
            <footer class="sidebar-account">
                <button aria-label=settings_label title=move||format!("{} · {}",settings_label(),account()) on:click=move|_|settings.set(true)>
                    <Icon kind="Settings"/><span>{account}<small>{settings_label}</small></span>
                </button>
                <button aria-label=lock_label title=lock_label on:click=move|_|ui.lock()><Icon kind="Lock"/></button>
            </footer>
        </aside>
        <dialog node_ref=menu id="workspace-menu" aria-labelledby="workspace-title"
            on:cancel=move|_:web_sys::Event|panel.set(Panel::Closed)
            on:click=move|e|{
                if event_target::<web_sys::Element>(&e).id()=="workspace-menu" {panel.set(Panel::Closed);}
            }>
            <div class="workspace-panel">
                <header>
                    <Show when=move||panel.get()!=Panel::Choose>
                        <button aria-label=move||if german(){"Zurück"}else{"Back"} on:click=move|_|panel.set(Panel::Choose)><Icon kind="Back"/></button>
                    </Show>
                    <h2 id="workspace-title">{move||match panel.get(){
                        Panel::Manage(id)=>name(Some(id)),
                        Panel::Create=>create_label().into(),
                        _=>"Workspaces".into()
                    }}</h2>
                    <button aria-label=close_label title=close_label on:click=move|_|panel.set(Panel::Closed)><Icon kind="Close"/></button>
                </header>
                <Show when=move||panel.get()==Panel::Choose>
                    <div class="workspace-options" on:keydown=workspace_keys>
                        {move||entries.get().into_iter().filter_map(|entry|{
                            let id=entry["id"].as_u64()?;
                            let label=workspace_label(&entry,german());
                            let title=entry["name"].as_str().unwrap_or_default().to_owned();
                            let detail=label.strip_prefix(&title).unwrap_or_default().trim_start_matches(" · ").to_owned();
                            let manage=if german(){format!("Workspace verwalten: {label}")}else{format!("Manage workspace: {label}")};
                            Some(view!{
                                <div class="workspace-row">
                                    <button data-workspace=id title=label disabled=move||ui.busy.get()
                                        aria-current=move||(active.get()==Some(id)).to_string()
                                        on:click=move|_|{
                                            panel.set(Panel::Closed);
                                            if active.get_untracked()!=Some(id) {
                                                ui.generation.update(|n|*n+=1);
                                                ui.run(json!({"action":"select_workspace","id":id}));
                                            }
                                        }>
                                        <span class="workspace-label">
                                            <span>{title}</span>
                                            {(!detail.is_empty()).then(||view!{<small>{detail}</small>})}
                                        </span>
                                        <Show when=move||active.get()==Some(id)><Icon kind="Check"/></Show>
                                    </button>
                                    <button title=manage.clone() aria-label=manage disabled=move||ui.busy.get()
                                        on:click=move|_|panel.set(Panel::Manage(id))><Icon kind="More"/></button>
                                </div>
                            })
                        }).collect_view()}
                    </div>
                    <button class="workspace-create workspace-action" disabled=move||ui.busy.get() on:click=move|_|panel.set(Panel::Create)>
                        <Icon kind="Add"/>{create_label}
                    </button>
                </Show>
                <Show when=move||panel.get()==Panel::Create>
                    <div class="native-new-workspace">
                        <form on:submit=move|event|{
                            event.prevent_default();
                            let name=workspace_name.get_untracked();
                            if !browse::trimmed(&name).is_empty() && !ui.busy.get_untracked() {
                                pending_workspace.set(Some(ui.status.get_untracked()["workspace"].clone()));
                                ui.run(json!({"action":"create_workspace","name":name,
                                    "plaintext_vectors":!encrypt_vectors.get_untracked()}));
                            }
                        }>
                            <label>{move||if german(){"Name des neuen Workspaces"}else{"New workspace name"}}<input autofocus disabled=move||ui.busy.get() required maxlength="128" prop:value=move||workspace_name.get()
                                on:input=move|event|{let name=event_target_value(&event);if browse::trimmed(&name).is_empty(){encrypt_vectors.set(true);}workspace_name.set(name);}/></label>
                            <Show when=move||!browse::trimmed(&workspace_name.get()).is_empty()>
                                <label class="native-workspace-encryption"><input type="checkbox" prop:checked=move||encrypt_vectors.get()
                                    disabled=move||ui.busy.get()
                                    on:change=move|event|encrypt_vectors.set(event_target_checked(&event))/>
                                    {move||if german(){"Vektoren verschlüsselt speichern"}else{"Encrypt vectors at rest"}}
                                </label>
                                <p class="muted">{move||if german(){"Die Speicherart der Vektoren lässt sich später nicht ändern."}else{"Vector storage cannot be changed after creation."}}</p>
                                <Show when=move||!encrypt_vectors.get()>
                                    <p class="muted">{move||if german(){"Vektoren werden im Klartext gespeichert. Dokumenttext bleibt verschlüsselt."}else{"Vectors are stored in plaintext. Document text stays encrypted."}}</p>
                                </Show>
                            </Show>
                            <button disabled=move||ui.busy.get()||browse::trimmed(&workspace_name.get()).is_empty()>{move||if german(){"Workspace erstellen"}else{"Create workspace"}}</button>
                        </form>
                    </div>
                </Show>
                <For each=move||match panel.get(){Panel::Manage(id)=>Some(id),_=>None}
                    key=|id|*id children=move|id|view! {
                        <WorkspaceRename ui=ui id=id/>
                        <DefaultWorkspace ui=ui id=id/>
                        <hr/>
                        <button class="native-default-workspace workspace-delete workspace-action" disabled=move||ui.busy.get() on:click=move|_|{
                            if let Some(entry)=entries.get_untracked().into_iter().find(|entry|entry["id"].as_u64()==Some(id))
                                && let Some(name)=entry["name"].as_str() {
                                deletion.set(Some((id,name.to_owned())));
                            }
                        }><Icon kind="Trash"/>{move||if german(){"Workspace löschen…"}else{"Delete workspace…"}}</button>
                }/>
                <Show when=move||panel.get()!=Panel::Choose&&!ui.error.get().is_empty()>
                    <p role="alert">{move||ui.error.get()}</p>
                </Show>
            </div>
        </dialog>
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
                        panel.set(Panel::Closed);
                        ui.run(json!({"action":"delete_workspace","id":id,"expected_name":name}));
                    }
                    deletion.set(None);
                }>{move||if german(){"Workspace endgültig löschen"}else{"Permanently delete workspace"}}</button>
            </div>
        </dialog>
    }
}

// Up/Down stays in the same column so management is reachable for every row.
fn workspace_keys(event: web_sys::KeyboardEvent) {
    let Some(button) = event
        .target()
        .and_then(|e| e.dyn_into::<web_sys::Element>().ok())
    else {
        return;
    };
    let Some(row) = button.parent_element() else {
        return;
    };
    let Some(list) = row.parent_element() else {
        return;
    };
    let next = match event.key().as_str() {
        "ArrowUp" => row.previous_element_sibling(),
        "ArrowDown" => row.next_element_sibling(),
        "Home" => list.first_element_child(),
        "End" => list.last_element_child(),
        _ => return,
    };
    event.prevent_default();
    if let Some(row) = next {
        let target = if button.has_attribute("data-workspace") {
            row.first_element_child()
        } else {
            row.last_element_child()
        };
        if let Some(el) = target.and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok()) {
            let _ = el.focus();
        }
    }
}
