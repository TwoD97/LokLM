use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use wasm_bindgen::JsCast;

#[derive(Clone)]
enum Action {
    Choose(Value),
    Filter(&'static str),
    Toggle(Value),
    Add,
}

#[derive(Clone)]
struct Editor {
    ui: Ui,
    alive: Arc<AtomicBool>,
    tasks: RwSignal<Vec<Value>>,
    selected: RwSignal<Value>,
    title: RwSignal<String>,
    due: RwSignal<String>,
    new_title: RwSignal<String>,
    new_due: RwSignal<String>,
    new_input: NodeRef<leptos::html::Input>,
    filter: RwSignal<&'static str>,
    error: RwSignal<String>,
    message: RwSignal<String>,
    loaded: RwSignal<bool>,
    locale: RwSignal<&'static str>,
}

fn date_value(value: String) -> Value {
    if value.is_empty() {
        Value::Null
    } else {
        Value::String(value)
    }
}

impl Editor {
    fn choose(&self, task: Value) {
        self.title.set(task["title"].as_str().unwrap_or("").into());
        self.due.set(task["dueDate"].as_str().unwrap_or("").into());
        self.selected.set(task);
        self.error.set(String::new());
    }
    fn dirty(&self) -> bool {
        let task = self.selected.get();
        !task.is_null()
            && (self.title.get() != task["title"].as_str().unwrap_or("")
                || self.due.get() != task["dueDate"].as_str().unwrap_or(""))
    }
    fn run(&self, action: &'static str, input: Value, outcome: &'static str) {
        if self.ui.busy.get_untracked() {
            return;
        }
        let editor = self.clone();
        let generation = self.ui.generation.get_untracked();
        let changed_id = input["id"].clone();
        self.ui.busy.set(true);
        self.error.set(String::new());
        self.message.set(String::new());
        spawn_local(async move {
            let result = request(json!({"action":action,"kind":"tasks","input":input})).await;
            if editor.ui.generation.get_untracked() != generation {
                return;
            }
            editor.ui.busy.set(false);
            if !editor.alive.load(Ordering::SeqCst) {
                return;
            }
            match result {
                Ok(value) => {
                    editor.locale.set(if value["preferences"]["language"] == "en" { "en-GB" } else { "de-DE" });
                    if let Some(tasks) = value["organizer"]["tasks"].as_array() {
                        editor.tasks.set(tasks.clone());
                        editor.loaded.set(true);
                    }
                    if outcome == "Task added" {
                        editor.new_title.set(String::new());
                        editor.new_due.set(String::new());
                        if editor.filter.get_untracked() == "completed" {
                            editor.filter.set("open");
                            editor.choose(Value::Null);
                        }
                        if let Some(input) = editor.new_input.get() { let _ = input.focus(); }
                    } else if action != "organizer_list" && editor.selected.get_untracked()["id"] == changed_id {
                        editor.choose(Value::Null);
                    }
                    editor.message.set(outcome.into());
                }
                Err(error) => editor.error.set(format!("{error} Your draft is retained. Reload saved tasks before retrying if the result is uncertain.")),
            }
        });
    }
    fn apply(&self, action: Action) {
        match action {
            Action::Choose(task) => self.choose(task),
            Action::Filter(filter) => {
                self.filter.set(filter);
                self.choose(Value::Null);
            }
            Action::Toggle(mut task) => {
                let completed = task["completed"] != true;
                task["completed"] = json!(completed);
                self.run(
                    "organizer_save",
                    task,
                    if completed {
                        "Task completed"
                    } else {
                        "Task reopened"
                    },
                );
            }
            Action::Add => self.run(
                "organizer_save",
                json!({"title":self.new_title.get_untracked(),
                "dueDate":date_value(self.new_due.get_untracked()),"completed":false}),
                "Task added",
            ),
        }
    }
    fn save(&self) {
        if !self.dirty() || organizer_blank(&self.title.get_untracked()) {
            return;
        }
        let mut task = self.selected.get_untracked();
        task["title"] = json!(self.title.get_untracked());
        task["dueDate"] = date_value(self.due.get_untracked());
        self.run("organizer_save", task, "Task saved");
    }
}

#[component]
pub fn Tasks(ui: Ui, active: Signal<bool>) -> impl IntoView {
    let editor = Editor {
        ui,
        alive: Arc::new(AtomicBool::new(true)),
        tasks: RwSignal::new(vec![]),
        selected: RwSignal::new(Value::Null),
        title: RwSignal::new(String::new()),
        due: RwSignal::new(String::new()),
        new_title: RwSignal::new(String::new()),
        new_due: RwSignal::new(String::new()),
        new_input: NodeRef::new(),
        filter: RwSignal::new("open"),
        error: RwSignal::new(String::new()),
        message: RwSignal::new(String::new()),
        loaded: RwSignal::new(false),
        locale: RwSignal::new("de-DE"),
    };
    let alive = editor.alive.clone();
    on_cleanup(move || alive.store(false, Ordering::SeqCst));
    let Editor {
        tasks,
        selected,
        title,
        due,
        new_title,
        new_due,
        filter,
        error,
        message,
        loaded,
        locale,
        ..
    } = editor.clone();
    let pending = RwSignal::new(None::<Action>);
    let deleting = RwSignal::new(Value::Null);
    let visible = RwSignal::new(100usize);
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    Effect::new(move |_| {
        let open = pending.get().is_some() || !deleting.get().is_null();
        if let Some(d) = dialog.get() {
            if open && !d.open() {
                let _ = d.show_modal();
            } else if !open && d.open() {
                d.close();
            }
        }
    });
    let filtered = Memo::new(move |_| {
        let mut found = tasks
            .get()
            .into_iter()
            .filter(|task| match filter.get() {
                "completed" => task["completed"] == true,
                "open" => task["completed"] != true,
                _ => true,
            })
            .collect::<Vec<_>>();
        found.sort_by(|a, b| {
            (a["completed"] == true)
                .cmp(&(b["completed"] == true))
                .then_with(|| {
                    a["dueDate"]
                        .as_str()
                        .unwrap_or("9999")
                        .cmp(b["dueDate"].as_str().unwrap_or("9999"))
                })
                .then_with(|| b["createdAt"].as_str().cmp(&a["createdAt"].as_str()))
        });
        found
    });
    let initial = editor.clone();
    let generation = RwSignal::new(ui.generation.get_untracked());
    Effect::new(move |_| {
        let current = ui.generation.get();
        if current != generation.get_untracked() {
            generation.set(current);
            loaded.set(false);
            message.set(String::new());
            error.set("Session or operation changed. Reload saved tasks before retrying.".into());
        }
    });
    Effect::new(move |_| {
        if active.get() && !ui.busy.get_untracked() {
            initial.run("organizer_list", Value::Null, "");
        }
        if !active.get() {
            pending.set(None);
            deleting.set(Value::Null);
        }
    });
    let new_input = editor.new_input;
    let add = editor.clone();
    let filters = editor.clone();
    let rows = editor.clone();
    let reload = editor.clone();
    let confirm = editor.clone();
    view! {
        <section class="organizer" aria-label="Todos">
            <header class="organizer__header"><h1>"Todos"</h1><p>"Tasks saved in your encrypted account."</p></header>
            <div class="organizer__todos">
                <form class="organizer__quick-add" on:submit=move|event|{
                    event.prevent_default();
                    if !loaded.get_untracked() || organizer_blank(&new_title.get_untracked()) {return;}
                    if add.dirty() && filter.get_untracked()=="completed" {pending.set(Some(Action::Add));}
                    else {add.apply(Action::Add);}
                }>
                    <label class="organizer__field organizer__grow">"New task"<input node_ref=new_input name="task-title" required maxlength="200" autocomplete="off" prop:value=move||new_title.get() disabled=move||ui.busy.get() on:input=move|e|new_title.set(event_target_value(&e))/></label>
                    <label class="organizer__field">"Due date"<input name="task-due" type="date" min="0001-01-01" max="9999-12-31" prop:value=move||new_due.get() disabled=move||ui.busy.get() on:input=move|e|new_due.set(event_target_value(&e))/></label>
                    <button class="organizer__primary" disabled=move||ui.busy.get()||!loaded.get()||organizer_blank(&new_title.get())>"Add task"</button>
                </form>
                <Show when=move||!error.get().is_empty()><p class="error" role="alert">{move||error.get()}</p></Show>
                <p class="organizer__save-state" role="status">{move||if ui.busy.get(){"Working…".into()}else{message.get()}}</p>
                <div class="organizer__list-toolbar"><div class="organizer__filters" role="group" aria-label="Task filter">
                    {[ ("open","Open"),("all","All"),("completed","Completed") ].into_iter().map(|(value,label)|{let ed=filters.clone();view!{<button aria-pressed=move||(filter.get()==value).to_string() disabled=move||ui.busy.get() on:click=move|_|{
                        if filter.get_untracked()==value{return;}
                        visible.set(100);
                        if ed.dirty(){pending.set(Some(Action::Filter(value)));}else{ed.apply(Action::Filter(value));}
                    }>{label}</button>}}).collect_view()}
                </div><span>{move||format!("{} open tasks",tasks.get().iter().filter(|t|t["completed"]!=true).count())}</span></div>
                <Show when=move||loaded.get()&&filtered.get().is_empty()><p class="organizer__empty organizer__empty-large">"No tasks in this view."</p></Show>
                <ul class="organizer__tasks">
                    {move||filtered.get().into_iter().take(visible.get()).map(|task|{
                        let label=task["title"].as_str().unwrap_or("").to_string();
                        let date=task["dueDate"].as_str().unwrap_or("").to_string();
                        let completed=task["completed"]==true;
                        let now=js_sys::Date::new_0();let today=format!("{:04}-{:02}-{:02}",now.get_full_year(),now.get_month()+1,now.get_date());
                        let overdue=!completed&&!date.is_empty()&&date<today;
                        let id=task["id"].clone();let toggle_task=task.clone();let choose_task=task.clone();let edit_task=task.clone();let delete_task=task.clone();
                        let toggle=rows.clone();let choose=rows.clone();let edit=rows.clone();let save=StoredValue::new(rows.clone());let cancel=save;let dirty_editor=save;
                        view!{<li class=if completed{"is-completed"}else{""}>
                            <div class="organizer__task-row">
                                <input type="checkbox" prop:checked=completed aria-label=format!("{} {label}",if completed{"Reopen"}else{"Complete"}) disabled=move||ui.busy.get()||!loaded.get() on:change=move|event|{
                                    // Keep the durable state visible until the guarded write succeeds.
                                    if let Some(input)=event.target().and_then(|v|v.dyn_into::<web_sys::HtmlInputElement>().ok()){input.set_checked(completed);}
                                    let action=Action::Toggle(toggle_task.clone());
                                    if toggle.selected.get_untracked()["id"]==toggle_task["id"]&&toggle.dirty(){pending.set(Some(action));}else{toggle.apply(action);}
                                }/>
                                <button class="organizer__task-title" disabled=move||ui.busy.get() on:click=move|_|{let action=Action::Choose(choose_task.clone());if choose.dirty(){pending.set(Some(action));}else{choose.apply(action);}}>{label.clone()}</button>
                                {(!date.is_empty()).then(||view!{<span class=if overdue{"organizer__due is-overdue"}else{"organizer__due"}>{if overdue{"Overdue: "}else{""}}<time datetime=date.clone()>{organizer_dates::label(&date,locale.get(),json!({"day":"numeric","month":"short","year":"numeric"}))}</time></span>})}
                                <button class="organizer__icon" aria-label=format!("Edit task {label}") disabled=move||ui.busy.get() on:click=move|_|{let action=Action::Choose(edit_task.clone());if edit.dirty(){pending.set(Some(action));}else{edit.apply(action);}}><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="m16 3 5 5M3 21l5-1L21 7a2.1 2.1 0 0 0-5-5L3 15z"/></svg></button>
                                <button class="organizer__icon organizer__delete" aria-label=format!("Delete {label}") disabled=move||ui.busy.get()||!loaded.get() on:click=move|_|deleting.set(delete_task.clone())><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M3 6h18M9 6V3h6v3M5 6l1 15h12l1-15M10 10v7M14 10v7"/></svg></button>
                            </div>
                            <Show when=move||selected.get()["id"]==id>
                                <form class="organizer__task-edit" on:submit=move|e|{e.prevent_default();if loaded.get_untracked(){save.with_value(Editor::save);}}>
                                    <label class="organizer__field organizer__grow">"Task title"<input name="edit-task-title" required maxlength="200" autocomplete="off" prop:value=move||title.get() disabled=move||ui.busy.get() on:input=move|e|title.set(event_target_value(&e))/></label>
                                    <label class="organizer__field">"Edit due date"<input name="edit-task-due" type="date" min="0001-01-01" max="9999-12-31" prop:value=move||due.get() disabled=move||ui.busy.get() on:input=move|e|due.set(event_target_value(&e))/></label>
                                    <button class="organizer__primary" disabled=move||ui.busy.get()||!loaded.get()||!dirty_editor.with_value(Editor::dirty)||organizer_blank(&title.get())>"Save task"</button>
                                    <button type="button" disabled=move||ui.busy.get() on:click=move|_|cancel.with_value(|ed|{if ed.dirty(){pending.set(Some(Action::Choose(Value::Null)));}else{ed.choose(Value::Null);}})>"Cancel edit"</button>
                                </form>
                            </Show>
                        </li>}
                    }).collect_view()}
                </ul>
                <Show when=move||{filtered.get().len()>visible.get()}><button on:click=move|_|visible.update(|n|*n+=100)>"Show more tasks"</button></Show>
                <button disabled=move||ui.busy.get() on:click=move|_|reload.run("organizer_list",Value::Null,"")>"Reload saved tasks"</button>
            </div>
            <dialog node_ref=dialog class="native-settings" aria-label="Confirm task change" on:cancel=move|_:web_sys::Event|{pending.set(None);deleting.set(Value::Null);}>
                <p>{move||if deleting.get().is_null(){"Discard unsaved task edits?".into()}else{format!("Delete task ‘{}’?",deleting.get()["title"].as_str().unwrap_or(""))}}</p>
                <button disabled=move||ui.busy.get() on:click=move|_|{
                    let task=deleting.get_untracked();
                    if !task.is_null(){confirm.run("organizer_delete",task,"Task deleted");}
                    else if let Some(action)=pending.get_untracked(){confirm.apply(action);}
                    pending.set(None);deleting.set(Value::Null);
                }>{move||if deleting.get().is_null(){"Discard changes"}else{"Confirm deletion"}}</button>
                <button autofocus on:click=move|_|{pending.set(None);deleting.set(Value::Null);}>"Keep task"</button>
            </dialog>
        </section>
    }
}
