use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Clone)]
struct Editor {
    ui: Ui,
    alive: Arc<AtomicBool>,
    notes: RwSignal<Vec<Value>>,
    selected: RwSignal<Value>,
    title: RwSignal<String>,
    body: RwSignal<String>,
    title_input: NodeRef<leptos::html::Input>,
    error: RwSignal<String>,
    saved: RwSignal<bool>,
    loaded: RwSignal<bool>,
}
impl Editor {
    fn choose(&self, note: Value) {
        self.title.set(note["title"].as_str().unwrap_or("").into());
        self.body.set(note["body"].as_str().unwrap_or("").into());
        self.selected.set(note);
        self.saved.set(false);
        if self.loaded.get_untracked() {
            self.error.set(String::new());
        }
    }
    fn select_note(&self, note: Value) {
        self.choose(note);
        if let Some(input) = self.title_input.get() {
            leptos::leptos_dom::helpers::request_animation_frame(move || {
                let _ = input.focus();
            });
        }
    }
    fn run(&self, action: &'static str) {
        if self.ui.busy.get_untracked()
            || (action != "organizer_list" && !self.loaded.get_untracked())
        {
            return;
        }
        let mut input = match action {
            "organizer_save" => {
                json!({"title":self.title.get_untracked(),"body":self.body.get_untracked()})
            }
            "organizer_delete" => json!({}),
            _ => Value::Null,
        };
        if !input.is_null() {
            self.selected.with_untracked(|selected| {
                if !selected.is_null() {
                    input["id"] = selected["id"].clone();
                    input["revision"] = selected["revision"].clone();
                }
            });
        }
        let request_body = json!({"action":action,"kind":"notes","input":input});
        let editor = self.clone();
        let generation = self.ui.generation.get_untracked();
        self.ui.busy.set(true);
        self.error.set(String::new());
        self.saved.set(false);
        spawn_local(async move {
            let result = organizer_ui::submit(editor.ui, generation, request_body).await;
            if editor.ui.generation.get_untracked() != generation {
                return;
            }
            editor.ui.busy.set(false);
            if !editor.alive.load(Ordering::SeqCst) {
                return;
            }
            match result {
                Ok(value) => {
                    if let Some(notes) = value["organizer"]["notes"].as_array() {
                        editor.notes.set(notes.clone());
                        editor.loaded.set(true);
                    }
                    if action == "organizer_save" {
                        editor.choose(value["saved"].clone());
                        editor.saved.set(true);
                    }
                    if action == "organizer_delete" {
                        editor.select_note(Value::Null);
                    }
                }
                Err((error, latest)) => {
                    if let Some(notes) = latest.as_ref().and_then(|data| data["notes"].as_array()) {
                        editor.notes.set(notes.clone());
                        editor.error.set("conflict_refreshed".into());
                    } else {
                        if organizer_ui::needs_reload(action, &error) {
                            editor.loaded.set(false);
                        }
                        editor.error.set(error);
                    }
                }
            }
        });
    }
}

#[component]
pub fn Notes(ui: Ui, active: Signal<bool>) -> impl IntoView {
    let editor = Editor {
        ui,
        alive: Arc::new(AtomicBool::new(true)),
        notes: RwSignal::new(vec![]),
        selected: RwSignal::new(Value::Null),
        title: RwSignal::new(String::new()),
        body: RwSignal::new(String::new()),
        title_input: NodeRef::new(),
        error: RwSignal::new(String::new()),
        saved: RwSignal::new(false),
        loaded: RwSignal::new(false),
    };
    let alive = editor.alive.clone();
    on_cleanup(move || alive.store(false, Ordering::SeqCst));
    let Editor {
        notes,
        selected,
        title,
        body,
        title_input,
        error,
        saved,
        loaded,
        ..
    } = editor.clone();
    let query = RwSignal::new(String::new());
    let visible = RwSignal::new(100usize);
    let dirty = move || {
        title.get() != selected.get()["title"].as_str().unwrap_or("")
            || body.get() != selected.get()["body"].as_str().unwrap_or("")
    };
    let pending = RwSignal::new(None::<Value>);
    let deleting = RwSignal::new(false);
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    Effect::new(move |_| {
        let open = pending.get().is_some() || deleting.get();
        if let Some(d) = dialog.get() {
            if open && !d.open() {
                let _ = d.show_modal();
            } else if !open && d.open() {
                d.close();
            }
        }
    });
    let filtered = Memo::new(move |_| {
        let query = query.get().to_lowercase();
        let mut found = notes
            .get()
            .into_iter()
            .filter(|v| {
                format!(
                    "{}\n{}",
                    v["title"].as_str().unwrap_or(""),
                    v["body"].as_str().unwrap_or("")
                )
                .to_lowercase()
                .contains(&query)
            })
            .collect::<Vec<_>>();
        found.sort_by(|a, b| b["updatedAt"].as_str().cmp(&a["updatedAt"].as_str()));
        found
    });
    let initial_editor = editor.clone();
    let generation = RwSignal::new(ui.generation.get_untracked());
    Effect::new(move |_| {
        let current = ui.generation.get();
        if current != generation.get_untracked() {
            generation.set(current);
            loaded.set(false);
            saved.set(false);
            error.set("session_changed".into());
        }
    });
    Effect::new(move |_| {
        if active.get() && !loaded.get_untracked() && !ui.busy.get_untracked() {
            initial_editor.run("organizer_list");
        }
        if !active.get() {
            pending.set(None);
            deleting.set(false);
        }
    });
    let new_editor = editor.clone();
    let reload_editor = editor.clone();
    let save_editor = editor.clone();
    let key_editor = editor.clone();
    let list_editor = editor.clone();
    let confirm_editor = editor.clone();
    let t = move |en, de| organizer_ui::text(ui, en, de);
    view! {
        <section class="organizer" aria-label=move||t("Notes","Notizen")>
            <header class="organizer__header"><div><h1>{move||t("Notes","Notizen")}</h1><p>{move||t("A quiet place to capture ideas and keep useful details.","Ein ruhiger Ort für Ideen und wichtige Details.")}</p></div>
                {organizer_ui::reload_button(ui,"Reload saved notes","Notizen neu laden",move||reload_editor.run("organizer_list"))}
            </header>
            <div class="organizer__notes">
                <aside class="organizer__note-list" aria-label=move||t("Saved notes","Gespeicherte Notizen")>
                    <button class="organizer__primary" disabled=move||ui.busy.get() on:click=move|_|{if dirty(){pending.set(Some(Value::Null));}else{new_editor.select_note(Value::Null);}}>{move||t("New note","Neue Notiz")}</button>
                    <label class="organizer__search"><input type="search" aria-label=move||t("Search notes…","Notizen durchsuchen…") placeholder=move||t("Search notes…","Notizen durchsuchen…") prop:value=move||query.get() on:input=move|e|{query.set(event_target_value(&e));visible.set(100);}/></label>
                    <div class="organizer__note-items">
                        <Show when=move||loaded.get()&&filtered.get().is_empty()><p class="organizer__empty">{move||if notes.with(Vec::is_empty){t("Your saved notes will appear here. Write your first note on the right.","Hier erscheinen deine gespeicherten Notizen. Schreibe rechts deine erste Notiz.")}else{t("No notes match this search.","Keine Notizen passen zu dieser Suche.")}}</p></Show>
                        {move||filtered.get().into_iter().take(visible.get()).map(|note|{
                            let id=note["id"].clone();let label=note["title"].as_str().unwrap_or("").to_owned();
                            let preview=note["body"].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ").chars().take(110).collect::<String>();
                            let date=note["updatedAt"].as_str().unwrap_or("").to_owned();let ed=list_editor.clone();
                            view!{<button class=move||if selected.get()["id"]==id{"organizer__note-item is-selected"}else{"organizer__note-item"} disabled=move||ui.busy.get() on:click=move|_|{if dirty(){pending.set(Some(note.clone()));}else{ed.select_note(note.clone());}}><strong>{label}</strong><span>{preview}</span><time>{date.chars().take(10).collect::<String>()}</time></button>}
                        }).collect_view()}
                    </div>
                    <Show when=move||{filtered.get().len()>visible.get()}><button on:click=move|_|visible.update(|n|*n+=100)>{move||t("Show more notes","Weitere Notizen anzeigen")}</button></Show>
                    <p class="organizer__list-count">{move||{let n=notes.get().len();format!("{n} {}",if n==1{t("note","Notiz")}else{t("notes","Notizen")})}}</p>
                </aside>
                <form class="organizer__note-editor ui-stack" on:submit=move|e|{e.prevent_default();if dirty()&&!organizer_blank(&title.get_untracked())&&loaded.get_untracked(){save_editor.run("organizer_save");}} on:keydown=move|e:web_sys::KeyboardEvent|{if (e.ctrl_key()||e.meta_key())&&e.key().eq_ignore_ascii_case("s"){e.prevent_default();if dirty()&&!organizer_blank(&title.get_untracked())&&loaded.get_untracked(){key_editor.run("organizer_save");}}}>
                    <div class="organizer__editor-heading" style="flex-wrap:wrap"><h2>{move||if selected.get().is_null(){t("New note","Neue Notiz")}else{t("Edit note","Notiz bearbeiten")}}</h2><span class="organizer__save-state" role="status">{move||if ui.busy.get(){t("Working…","Bitte warten…")}else if dirty(){t("Unsaved changes","Ungespeicherte Änderungen")}else if saved.get(){t("Saved","Gespeichert")}else{t("Save with Ctrl+S","Strg+S zum Speichern")}}</span></div>
                    <Show when=move||!error.get().is_empty()><p class="error" role="alert">{move||organizer_ui::recovery(&error.get(),translation::language(ui))}</p></Show>
                    <label class="organizer__field">{move||t("Note title","Titel der Notiz")}<input node_ref=title_input name="note-title" placeholder=move||t("Give your note a title","Gib deiner Notiz einen Titel") required maxlength="200" autocomplete="off" prop:value=move||title.get() disabled=move||ui.busy.get() on:input=move|e|{title.set(event_target_value(&e));saved.set(false);}/></label>
                    <label class="organizer__field organizer__note-body">{move||t("Note","Notiz")}<textarea name="note-body" placeholder=move||t("Start writing…","Beginne zu schreiben…") maxlength="100000" prop:value=move||body.get() disabled=move||ui.busy.get() on:input=move|e|{body.set(event_target_value(&e));saved.set(false);}/></label>
                    <div class="organizer__editor-actions ui-actions"><button type="submit" class="organizer__primary" disabled=move||ui.busy.get()||!loaded.get()||!dirty()||organizer_blank(&title.get())>{move||t("Save note","Notiz speichern")}</button><Show when=move||!selected.get().is_null()><button type="button" class="organizer__delete" disabled=move||ui.busy.get()||!loaded.get() on:click=move|_|deleting.set(true)>{move||t("Delete note","Notiz löschen")}</button></Show></div>
                </form>
            </div>
            <dialog node_ref=dialog class="native-settings native-confirm" aria-label=move||t("Confirm note change","Änderung bestätigen") on:cancel=move|_:web_sys::Event|{pending.set(None);deleting.set(false);}>
                <h2>{move||if deleting.get(){t("Delete note?","Notiz löschen?")}else{t("Discard unsaved changes?","Ungespeicherte Änderungen verwerfen?")}}</h2>
                <p>{move||if deleting.get(){let note=selected.get();let title=note["title"].as_str().unwrap_or("");if translation::language(ui)=="de"{format!("„{title}“ löschen? Dies kann nicht rückgängig gemacht werden.")}else{format!("Delete “{title}”? This cannot be undone.")}}else{t("Discard unsaved changes to this draft?","Ungespeicherte Änderungen an diesem Entwurf verwerfen?").to_owned()}}</p>
                <div class="native-confirm__actions ui-actions">
                <button autofocus on:click=move|_|{pending.set(None);deleting.set(false);}>{move||t("Keep note","Notiz behalten")}</button>
                <button class:native-danger=move||deleting.get() disabled=move||ui.busy.get() on:click=move|_|{if deleting.get(){confirm_editor.run("organizer_delete");}else if let Some(note)=pending.get_untracked(){confirm_editor.select_note(note);}pending.set(None);deleting.set(false);}>{move||if deleting.get(){t("Confirm deletion","Löschen bestätigen")}else{t("Discard changes","Änderungen verwerfen")}}</button>
                </div>
            </dialog>
        </section>
    }
}
