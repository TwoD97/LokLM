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
        self.error.set(String::new());
    }
    fn run(&self, action: &'static str) {
        if self.ui.busy.get_untracked() {
            return;
        }
        let mut input =
            json!({"title":self.title.get_untracked(),"body":self.body.get_untracked()});
        let selected = self.selected.get_untracked();
        if !selected.is_null() {
            input["id"] = selected["id"].clone();
            input["revision"] = selected["revision"].clone();
        }
        let request_body = json!({"action":action,"kind":"notes","input":input});
        let editor = self.clone();
        let generation = self.ui.generation.get_untracked();
        self.ui.busy.set(true);
        self.error.set(String::new());
        self.saved.set(false);
        spawn_local(async move {
            let result = request(request_body).await;
            if editor.ui.generation.get_untracked() != generation {
                return;
            }
            editor.ui.busy.set(false);
            if !editor.alive.load(Ordering::SeqCst) {
                return;
            }
            match result {
                Ok(value)=>{
                    if let Some(notes)=value["organizer"]["notes"].as_array() {editor.notes.set(notes.clone());editor.loaded.set(true);}
                    if action=="organizer_save" {editor.choose(value["saved"].clone());editor.saved.set(true);}
                    if action=="organizer_delete" {editor.choose(Value::Null);}
                }
                Err(error)=>editor.error.set(format!("{error} Your draft is retained. Reload saved notes before retrying if the result is uncertain.")),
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
            error.set("Session or operation changed. Your draft is retained while unlocked; reload saved notes before retrying.".into());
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
    view! {
        <section class="organizer" aria-label="Notes">
            <header class="organizer__header"><h1>"Notes"</h1><p>"Private notes, saved in your encrypted account."</p></header>
            <div class="organizer__notes">
                <aside class="organizer__note-list" aria-label="Saved notes">
                    <button class="organizer__primary" disabled=move||ui.busy.get() on:click=move|_|{if dirty(){pending.set(Some(Value::Null));}else{new_editor.choose(Value::Null);}}>"New note"</button>
                    <label class="organizer__search"><input type="search" aria-label="Search notes" placeholder="Search notes" prop:value=move||query.get() on:input=move|e|{query.set(event_target_value(&e));visible.set(100);}/></label>
                    <div class="organizer__note-items">
                        <Show when=move||loaded.get()&&filtered.get().is_empty()><p class="organizer__empty">"No notes found."</p></Show>
                        {move||filtered.get().into_iter().take(visible.get()).map(|note|{
                            let id=note["id"].clone();let label=note["title"].as_str().unwrap_or("").to_owned();
                            let preview=note["body"].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ").chars().take(110).collect::<String>();
                            let date=note["updatedAt"].as_str().unwrap_or("").to_owned();let ed=list_editor.clone();
                            view!{<button class=move||if selected.get()["id"]==id{"organizer__note-item is-selected"}else{"organizer__note-item"} disabled=move||ui.busy.get() on:click=move|_|{if dirty(){pending.set(Some(note.clone()));}else{ed.choose(note.clone());}}><strong>{label}</strong><span>{preview}</span><time>{date.chars().take(10).collect::<String>()}</time></button>}
                        }).collect_view()}
                    </div>
                    <Show when=move||{filtered.get().len()>visible.get()}><button on:click=move|_|visible.update(|n|*n+=100)>"Show more notes"</button></Show>
                    <p class="organizer__list-count">{move||format!("{} notes",notes.get().len())}</p>
                    <button disabled=move||ui.busy.get() on:click=move|_|reload_editor.run("organizer_list")>"Reload saved notes"</button>
                </aside>
                <form class="organizer__note-editor" on:submit=move|e|{e.prevent_default();if dirty()&&!organizer_blank(&title.get_untracked())&&loaded.get_untracked(){save_editor.run("organizer_save");}} on:keydown=move|e:web_sys::KeyboardEvent|{if (e.ctrl_key()||e.meta_key())&&e.key().eq_ignore_ascii_case("s"){e.prevent_default();if dirty()&&!organizer_blank(&title.get_untracked())&&loaded.get_untracked(){key_editor.run("organizer_save");}}}>
                    <div class="organizer__editor-heading"><h2>{move||if selected.get().is_null(){"New note"}else{"Edit note"}}</h2><span class="organizer__save-state" role="status">{move||if ui.busy.get(){"Working…"}else if dirty(){"Unsaved changes"}else if saved.get(){"Saved"}else{"Save with Ctrl+S"}}</span></div>
                    <Show when=move||!error.get().is_empty()><p class="error" role="alert">{move||error.get()}</p></Show>
                    <label class="organizer__field">"Title"<input name="note-title" required maxlength="200" autocomplete="off" prop:value=move||title.get() disabled=move||ui.busy.get() on:input=move|e|{title.set(event_target_value(&e));saved.set(false);}/></label>
                    <label class="organizer__field organizer__note-body">"Content"<textarea name="note-body" maxlength="100000" prop:value=move||body.get() disabled=move||ui.busy.get() on:input=move|e|{body.set(event_target_value(&e));saved.set(false);}/></label>
                    <div class="organizer__editor-actions"><button type="submit" class="organizer__primary" disabled=move||ui.busy.get()||!loaded.get()||!dirty()||organizer_blank(&title.get())>"Save note"</button><Show when=move||!selected.get().is_null()><button type="button" class="organizer__delete" disabled=move||ui.busy.get() on:click=move|_|deleting.set(true)>"Delete note"</button></Show></div>
                </form>
            </div>
            <dialog node_ref=dialog class="native-settings" aria-label="Confirm note change" on:cancel=move|_:web_sys::Event|{pending.set(None);deleting.set(false);}>
                <p>{move||if deleting.get(){"Delete this saved note?"}else{"Discard unsaved changes to this draft?"}}</p>
                <button disabled=move||ui.busy.get() on:click=move|_|{if deleting.get(){confirm_editor.run("organizer_delete");}else if let Some(note)=pending.get_untracked(){confirm_editor.choose(note);}pending.set(None);deleting.set(false);}>{move||if deleting.get(){"Confirm deletion"}else{"Discard changes"}}</button>
                <button autofocus on:click=move|_|{pending.set(None);deleting.set(false);}>"Keep note"</button>
            </dialog>
        </section>
    }
}
