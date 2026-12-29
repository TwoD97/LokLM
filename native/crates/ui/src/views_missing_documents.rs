use super::*;
use loklm_ui::missing_documents::{Action, Missing, Selection, apply_sequentially, candidates};
use std::collections::BTreeSet;

fn change(ui: Ui, error: RwSignal<Option<String>>, action: Action, targets: Vec<Missing>) {
    let Some(workspace) = ui.workspace().as_u64() else {
        return;
    };
    if ui.busy.get_untracked()
        || targets.iter().any(|row| row.workspace != workspace)
        || (targets.is_empty() && !matches!(action, Action::Reload))
    {
        return;
    }
    let generation = ui.generation.get_untracked();
    let german = translation::language(ui) == "de";
    let changed = if german {
        "Die Datei hat sich geändert. Prüfe die Auswahl erneut."
    } else {
        "The file changed. Review your selection."
    };
    ui.busy.set(true);
    error.set(None);
    spawn_local(async move {
        let current = || {
            ui.generation.try_get_untracked() == Some(generation)
                && ui
                    .status
                    .with_untracked(|s| s["workspace"].as_u64() == Some(workspace))
        };
        let mut failure = apply_sequentially(action, targets, current, request, changed)
            .await
            .err().map(|message| loklm_ui::errors::backend(&message, german));
        if !current() {
            return;
        }
        let refresh = request(json!({"action":"refresh_workspace","workspace":workspace})).await;
        if !current() {
            return;
        }
        let reload = refresh.map_err(|message| loklm_ui::errors::backend(&message, german)).and_then(|value| {
            let docs = value["documents"].as_array().ok_or(if german {
                "Die Dokumentliste konnte nicht geladen werden."
            } else {
                "Could not reload the document list."
            })?;
            ui.docs.set(docs.clone());
            ui.apply_conversations(&value);
            Ok(())
        });
        if let Err(message) = reload {
            failure = Some(match failure {
                Some(first) => format!("{first} {message}"),
                None => message,
            });
        }
        let _ = error.try_set(failure);
        ui.busy.set(false);
    });
}

#[component]
pub(super) fn MissingDocuments(ui: Ui) -> impl IntoView {
    let german = move || translation::language(ui) == "de";
    let keep_title = move || {
        if german() {
            "In der Bibliothek behalten. Die Suche funktioniert auch ohne Quelldatei."
        } else {
            "Keep in the library. Search still works without the source file."
        }
    };
    let remove_title = move || {
        if german() {
            "Dokument und indexierten Text aus der Bibliothek entfernen"
        } else {
            "Remove the document and its indexed text from the library"
        }
    };
    let workspace = Memo::new(move |_| ui.status.with(|status| status["workspace"].as_u64()));
    let rows = Memo::new(move |_| ui.docs.with(|docs| candidates(workspace.get(), docs)));
    let selection = RwSignal::new(Selection::default());
    let open = RwSignal::new(true);
    let error = RwSignal::new(None::<String>);
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    let count = move || rows.with(Vec::len);
    let checked = Memo::new(move |_| {
        selection.with(|s| s.checked.iter().map(|row| row.id).collect::<BTreeSet<_>>())
    });
    let selected = move || checked.with(BTreeSet::len);
    let confirming = move || selection.with(|s| s.confirming.len());
    Effect::new(move |_| {
        let _ = workspace.get();
        selection.set(Selection::default());
        error.set(None);
        open.set(true);
    });
    Effect::new(move |_| {
        rows.with(|items| selection.update(|s| s.reconcile(items)));
    });
    Effect::new(move |_| {
        let show = confirming() > 0;
        if let Some(element) = dialog.get() {
            if show && !element.open() {
                let _ = element.show_modal();
            }
            if !show && element.open() {
                element.close();
            }
        }
    });
    let cancel = move || selection.update(|s| s.confirming.clear());
    let selected_rows = move || selection.with_untracked(|s| s.checked.clone());
    view! {
        <Show when=move||error.with(Option::is_some)>
            <div class="library__import-error" role="alert">
                {move||if german(){"Fehlende Dokumente konnten nicht vollständig aktualisiert werden. "}else{"Could not finish updating missing documents. "}}
                {move||error.get().map(|message|shown(ui,&message))}
                <button type="button" disabled=move||ui.busy.get()
                    on:click=move|_|change(ui,error,Action::Reload,vec![])>
                    {move||if german(){"Erneut versuchen"}else{"Retry"}}
                </button>
            </div>
        </Show>
        <Show when=move||count()!=0>
            <section class="library__missing">
                <div class="library__missing-header">
                    <span>{move||match (german(),count()) {
                        (true,1)=>"1 Datei nicht mehr gefunden".to_owned(),
                        (false,1)=>"1 file no longer found".to_owned(),
                        (true,n)=>format!("{n} Dateien nicht mehr gefunden"),
                        (false,n)=>format!("{n} files no longer found"),
                    }}</span>
                    <button type="button" class="library__missing-toggle" aria-expanded=move||open.get().to_string()
                        on:click=move|_|open.update(|v|*v= !*v)>
                        {move||match (german(),open.get()) {
                            (true,true)=>"Dateien ausblenden",(true,false)=>"Dateien anzeigen",
                            (false,true)=>"Hide files",(false,false)=>"Show files",
                        }}
                    </button>
                </div>
                <div class="library__missing-toolbar">
                    <label class="library__missing-selectall">
                        <input type="checkbox" disabled=move||ui.busy.get()
                            prop:checked=move||count()!=0 && selected()==count()
                            prop:indeterminate=move||selected()!=0 && selected()!=count()
                            on:change=move|_|rows.with_untracked(|items|selection.update(|s|s.toggle_all(items)))/>
                        {move||if german(){"Alle auswählen"}else{"Select all"}}
                    </label>
                    <span class="library__missing-count">{move||format!("{} {}",selected(),if german(){"ausgewählt"}else{"selected"})}</span>
                    <div class="library__missing-bulk">
                        <button type="button" title=keep_title class="library__missing-action" disabled=move||ui.busy.get()||selected()==0
                            on:click=move|_|change(ui,error,Action::Keep,selected_rows())>
                            {move||format!("{} ({})",if german(){"Behalten"}else{"Keep"},selected())}
                        </button>
                        <button type="button" title=remove_title class="library__missing-action library__missing-action--danger"
                            disabled=move||ui.busy.get()||selected()==0
                            on:click=move|_|selection.update(|s|s.confirming=s.checked.clone())>
                            {move||format!("{} ({})",if german(){"Löschen"}else{"Delete"},selected())}
                        </button>
                    </div>
                </div>
                <Show when=move||open.get()>
                    <ul class="library__missing-list">
                        {move||rows.get().into_iter().map(|row|{
                            let id=row.id;
                            let toggle=row.clone();
                            let keep=row.clone();
                            let title=row.title.clone();
                            let path=row.path.clone();
                            let path_title=path.clone();
                            view!{
                                <li class="library__missing-item">
                                    <input type="checkbox" class="library__missing-check" aria-label=title.clone()
                                        disabled=move||ui.busy.get() prop:checked=move||checked.with(|ids|ids.contains(&id))
                                        on:change=move|_|selection.update(|s|s.toggle(&toggle))/>
                                    <div class="library__missing-meta">
                                        <span class="library__missing-title">{title}</span>
                                        <span class="library__missing-path" title=path_title>{path}</span>
                                    </div>
                                    <button type="button" title=keep_title class="library__missing-action" disabled=move||ui.busy.get()
                                        on:click=move|_|change(ui,error,Action::Keep,vec![keep.clone()])>
                                        {move||if german(){"Behalten"}else{"Keep"}}
                                    </button>
                                    <button type="button" title=remove_title class="library__missing-action library__missing-action--danger"
                                        disabled=move||ui.busy.get()
                                        on:click=move|_|selection.update(|s|s.confirming=vec![row.clone()])>
                                        {move||if german(){"Entfernen"}else{"Remove"}}
                                    </button>
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                </Show>
            </section>
        </Show>
        <dialog node_ref=dialog class="native-settings native-workspace-delete" aria-labelledby="missing-delete-title"
            on:cancel=move|_:web_sys::Event|cancel()>
            <h2 id="missing-delete-title">{move||if german(){"Indexierte Dokumente löschen?"}else{"Delete indexed documents?"}}</h2>
            <p>{move||if german(){
                format!("Die {} ausgewählten Dokumente und ihren indexierten Text aus diesem Workspace löschen? Originaldateien werden nicht verändert.",confirming())
            }else{
                format!("Delete the {} selected document(s) and their indexed text from this workspace? Original files are not changed.",confirming())
            }}</p>
            <div class="toolbar">
                <button type="button" autofocus on:click=move|_|cancel()>{move||if german(){"Abbrechen"}else{"Cancel"}}</button>
                <button type="button" class="native-danger" disabled=move||ui.busy.get()||confirming()==0 on:click=move|_|{
                    let mut targets=Vec::new();
                    rows.with_untracked(|items|selection.update(|s|targets=s.confirm(items)));
                    change(ui,error,Action::Remove,targets);
                }>{move||if german(){"Löschen"}else{"Delete"}}</button>
            </div>
        </dialog>
    }
}
