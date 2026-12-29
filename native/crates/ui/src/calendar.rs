use super::organizer_dates as dates;
use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use wasm_bindgen::JsCast;

#[derive(Clone)]
enum Action {
    Day(String, bool),
    Edit(Value),
    Close,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Validation {
    Date,
    Time,
}

impl Validation {
    fn message(self, locale: &str) -> &'static str {
        match (self, locale) {
            (Self::Date, "de-DE") => "Wähle ein gültiges Datum für diesen Termin.",
            (Self::Time, "de-DE") => "Wähle eine Endzeit nach dem Beginn an diesem Datum.",
            (Self::Date, _) => "Choose a valid date for this event.",
            (Self::Time, _) => "Choose an end time after the start time on this date.",
        }
    }
}

#[derive(Clone)]
struct Editor {
    ui: Ui,
    alive: Arc<AtomicBool>,
    data: RwSignal<Value>,
    selected: RwSignal<String>,
    month: RwSignal<String>,
    draft: RwSignal<Value>,
    original: RwSignal<Value>,
    pending: RwSignal<Option<Action>>,
    deleting: RwSignal<Value>,
    error: RwSignal<String>,
    validation: RwSignal<Option<Validation>>,
    message: RwSignal<String>,
    loaded: RwSignal<bool>,
    locale: RwSignal<&'static str>,
    week_start: RwSignal<u32>,
    add_button: NodeRef<leptos::html::Button>,
}
fn time_valid(value: &str) -> bool {
    let b = value.as_bytes();
    b.len() == 5
        && b[2] == b':'
        && [b[0], b[1], b[3], b[4]].iter().all(u8::is_ascii_digit)
        && value[..2].parse::<u32>().is_ok_and(|v| v < 24)
        && value[3..].parse::<u32>().is_ok_and(|v| v < 60)
}
impl Editor {
    fn dirty(&self) -> bool {
        !self.draft.get().is_null() && self.draft.get() != self.original.get()
    }
    fn guard(&self, action: Action) {
        if self.ui.busy.get_untracked() {
            return;
        }
        if self.dirty() {
            self.pending.set(Some(action));
        } else {
            self.apply(action);
        }
    }
    fn apply(&self, action: Action) {
        if self.loaded.get_untracked() {
            self.error.set(String::new());
        }
        self.validation.set(None);
        self.message.set(String::new());
        match action {
            Action::Day(day, focus) => {
                if !dates::valid(&day) {
                    return;
                }
                self.selected.set(day.clone());
                self.month.set(day[..7].into());
                self.draft.set(Value::Null);
                self.original.set(Value::Null);
                if focus {
                    let ui = self.ui;
                    let generation = ui.generation.get_untracked();
                    let alive = self.alive.clone();
                    gloo_timers::callback::Timeout::new(0, move || {
                        if !alive.load(Ordering::SeqCst)
                            || ui.generation.get_untracked() != generation
                        {
                            return;
                        }
                        if let Some(element) = web_sys::window()
                            .and_then(|w| w.document())
                            .and_then(|d| d.get_element_by_id(&format!("calendar-day-{day}")))
                            .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
                        {
                            let _ = element.focus();
                        }
                    })
                    .forget();
                }
            }
            Action::Edit(event) => {
                let draft = if event.is_null() {
                    json!({"title":"","date":self.selected.get_untracked(),"startTime":null,"endTime":null,"details":""})
                } else {
                    event
                };
                self.original.set(draft.clone());
                self.draft.set(draft);
            }
            Action::Close => {
                self.draft.set(Value::Null);
                self.original.set(Value::Null);
                if let Some(b) = self.add_button.get() {
                    let _ = b.focus();
                }
            }
        }
    }
    fn patch(&self, key: &str, value: Value) {
        self.draft.update(|draft| {
            if !draft.is_null() {
                draft[key] = value;
            }
        });
        if self.loaded.get_untracked() {
            self.error.set(String::new());
        }
        self.validation.set(None);
    }
    fn run(&self, action: &'static str, kind: &'static str, input: Value, outcome: &'static str) {
        if self.ui.busy.get_untracked()
            || (action != "organizer_list" && !self.loaded.get_untracked())
        {
            return;
        }
        let editor = self.clone();
        let generation = self.ui.generation.get_untracked();
        self.ui.busy.set(true);
        self.error.set(String::new());
        self.message.set(String::new());
        spawn_local(async move {
            let result = organizer_ui::submit(
                editor.ui,
                generation,
                json!({"action":action,"kind":kind,"input":input}),
            )
            .await;
            if editor.ui.generation.get_untracked() != generation {
                return;
            }
            editor.ui.busy.set(false);
            if !editor.alive.load(Ordering::SeqCst) {
                return;
            }
            match result {
                Ok(value) => {
                    if value["organizer"].is_object() {
                        editor.data.set(value["organizer"].clone());
                        editor.loaded.set(true);
                    }
                    editor
                        .locale
                        .set(if value["preferences"]["language"] == "en" {
                            "en-GB"
                        } else {
                            "de-DE"
                        });
                    editor
                        .week_start
                        .set(if value["preferences"]["weekStartsOn"] == 0 {
                            0
                        } else {
                            1
                        });
                    if kind == "events"
                        && action == "organizer_save"
                        && let Some(day) = value["saved"]["date"].as_str()
                    {
                        editor.apply(Action::Day(day.into(), false));
                    }
                    if kind == "events"
                        && matches!(action, "organizer_save" | "organizer_delete")
                        && let Some(b) = editor.add_button.get()
                    {
                        leptos::leptos_dom::helpers::request_animation_frame(move || {
                            let _ = b.focus();
                        });
                    }
                    editor.message.set(outcome.into());
                }
                Err((error, latest)) => {
                    if let Some(snapshot) = latest {
                        editor.data.set(snapshot);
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
    fn save(&self) {
        if !self.loaded.get_untracked() || !self.dirty() {
            return;
        }
        let draft = self.draft.get_untracked();
        if organizer_blank(draft["title"].as_str().unwrap_or("")) {
            return;
        }
        if !dates::valid(draft["date"].as_str().unwrap_or("")) {
            self.validation.set(Some(Validation::Date));
            return;
        }
        let start = draft["startTime"].as_str();
        let end = draft["endTime"].as_str();
        if start.is_some_and(|s| !time_valid(s))
            || end.is_some_and(|e| !time_valid(e) || start.is_none_or(|s| e <= s))
        {
            self.validation.set(Some(Validation::Time));
            return;
        }
        self.run("organizer_save", "events", draft, "Event saved");
    }
}

#[component]
pub fn Calendar(ui: Ui, active: Signal<bool>) -> impl IntoView {
    let today = dates::key(&js_sys::Date::new_0());
    let editor = Editor {
        ui,
        alive: Arc::new(AtomicBool::new(true)),
        data: RwSignal::new(json!({"events":[],"tasks":[]})),
        selected: RwSignal::new(today.clone()),
        month: RwSignal::new(today[..7].into()),
        draft: RwSignal::new(Value::Null),
        original: RwSignal::new(Value::Null),
        pending: RwSignal::new(None),
        deleting: RwSignal::new(Value::Null),
        error: RwSignal::new(String::new()),
        validation: RwSignal::new(None),
        message: RwSignal::new(String::new()),
        loaded: RwSignal::new(false),
        locale: RwSignal::new("de-DE"),
        week_start: RwSignal::new(1),
        add_button: NodeRef::new(),
    };
    let alive = editor.alive.clone();
    on_cleanup(move || alive.store(false, Ordering::SeqCst));
    let Editor {
        data,
        selected,
        month,
        draft,
        pending,
        deleting,
        error,
        validation,
        message,
        loaded,
        locale,
        week_start,
        add_button,
        ..
    } = editor.clone();
    let ed = StoredValue::new(editor);
    let today = RwSignal::new(today);
    let grid = Memo::new(move |_| dates::days(&month.get(), week_start.get()));
    let heading = Memo::new(move |_| {
        dates::label(
            &format!("{}-01", month.get()),
            locale.get(),
            json!({"month":"long","year":"numeric"}),
        )
    });
    let counts = Memo::new(move |_| {
        let mut counts = std::collections::BTreeMap::<String, usize>::new();
        let snapshot = data.get();
        for event in snapshot["events"].as_array().into_iter().flatten() {
            if let Some(day) = event["date"].as_str() {
                *counts.entry(day.into()).or_default() += 1;
            }
        }
        for task in snapshot["tasks"].as_array().into_iter().flatten() {
            if task["completed"] != true
                && let Some(day) = task["dueDate"].as_str()
            {
                *counts.entry(day.into()).or_default() += 1;
            }
        }
        counts
    });
    let events = Memo::new(move |_| {
        let mut found = data.get()["events"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|e| e["date"] == selected.get())
            .collect::<Vec<_>>();
        let locales = js_sys::Array::new();
        locales.push(&JsValue::from_str(locale.get()));
        let options = js_sys::Object::new();
        found.sort_by(|a, b| {
            a["startTime"]
                .as_str()
                .unwrap_or("")
                .cmp(b["startTime"].as_str().unwrap_or(""))
                .then_with(|| {
                    js_sys::JsString::from(a["title"].as_str().unwrap_or(""))
                        .locale_compare(b["title"].as_str().unwrap_or(""), &locales, &options)
                        .cmp(&0)
                })
        });
        found
    });
    let tasks = Memo::new(move |_| {
        data.get()["tasks"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|t| t["dueDate"] == selected.get())
            .collect::<Vec<_>>()
    });
    let visible = RwSignal::new(100usize);
    Effect::new(move |_| {
        selected.track();
        visible.set(100);
    });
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
    let generation = RwSignal::new(ui.generation.get_untracked());
    Effect::new(move |_| {
        let current = ui.generation.get();
        if current != generation.get_untracked() {
            generation.set(current);
            loaded.set(false);
            message.set(String::new());
            error.set("session_changed".into());
        }
    });
    Effect::new(move |_| {
        if active.get() && !ui.busy.get_untracked() {
            today.set(dates::key(&js_sys::Date::new_0()));
            ed.with_value(|e| e.run("organizer_list", "events", Value::Null, ""));
        }
        if !active.get() {
            pending.set(None);
            deleting.set(Value::Null);
        }
    });
    let t = move |en, de| organizer_ui::text(ui, en, de);
    view! {
        <section class="organizer" aria-label=move||t("Calendar","Kalender")>
            <header class="organizer__header"><div><h1>{move||t("Calendar","Kalender")}</h1><p>{move||t("Make room for your plans. Events and task due dates, together.","Platz für deine Pläne. Termine und fällige Aufgaben auf einen Blick.")}</p></div>
                {organizer_ui::reload_button(ui,"Reload saved calendar","Kalender neu laden",move||ed.with_value(|e|e.run("organizer_list","events",Value::Null,"")))}
            </header>
            <div class="organizer__calendar">
                <div class="organizer__month">
                    <div class="organizer__month-header"><h2 aria-live="polite">{move||heading.get()}</h2><div class="organizer__month-controls">
                        <button disabled=move||ui.busy.get() on:click=move|_|{let day=dates::key(&js_sys::Date::new_0());today.set(day.clone());ed.with_value(|e|e.guard(Action::Day(day,false)));}>{move||t("Today","Heute")}</button>
                        <button class="organizer__icon" aria-label=move||t("Previous month","Vorheriger Monat") disabled=move||ui.busy.get()||month.get()=="0001-01" on:click=move|_|ed.with_value(|e|e.guard(Action::Day(format!("{}-01",dates::move_month(&month.get_untracked(),-1)),false)))>"‹"</button>
                        <button class="organizer__icon" aria-label=move||t("Next month","Nächster Monat") disabled=move||ui.busy.get()||month.get()=="9999-12" on:click=move|_|ed.with_value(|e|e.guard(Action::Day(format!("{}-01",dates::move_month(&month.get_untracked(),1)),false)))>"›"</button>
                    </div></div>
                    <table class="organizer__month-grid"><caption class="sr-only">{move||heading.get()}</caption>
                        <thead><tr>{move||grid.get().into_iter().take(7).map(|day|view!{<th scope="col"><abbr title=dates::label(&day,locale.get(),json!({"weekday":"long"}))>{dates::label(&day,locale.get(),json!({"weekday":"short"}))}</abbr></th>}).collect_view()}</tr></thead>
                        <tbody>{move||grid.get().chunks(7).map(|week|view!{<tr>{week.iter().map(|day|{
                            let chosen=day.clone();let key_day=day.clone();let selected_day=day.clone();let tab_day=day.clone();let class_day=day.clone();let label_day=day.clone();let count_day=day.clone();
                            let number=dates::local(day).map(|d|d.get_date()).unwrap_or_default();let enabled=dates::valid(day);
                            view!{<td><button type="button" id=format!("calendar-day-{day}") data-day=day.clone()
                                class=move||format!("{} {}",if class_day.get(..7)!=Some(month.get().as_str()){"is-outside"}else{""},if class_day==today.get(){"is-today"}else{""})
                                aria-pressed=move||(selected.get()==selected_day).to_string() tabindex=move||if selected.get()==tab_day{0}else{-1}
                                aria-label=move||{let text=dates::label(&label_day,locale.get(),json!({"weekday":"long","day":"numeric","month":"long","year":"numeric"}));match counts.get().get(&label_day){Some(1)=>format!("{text}, 1 {}",t("item","geplanter Eintrag")),Some(n)=>format!("{text}, {n} {}",t("items","geplante Einträge")),None=>text}}
                                disabled=move||ui.busy.get()||!enabled on:click=move|_|ed.with_value(|e|e.guard(Action::Day(chosen.clone(),false)))
                                on:keydown=move|event:web_sys::KeyboardEvent|{
                                    let weekday=dates::local(&key_day).map(|d|d.get_day()).unwrap_or_default();let offset=(weekday+7-week_start.get_untracked())%7;
                                    let delta=match event.key().as_str(){"ArrowLeft"=>Some(-1),"ArrowRight"=>Some(1),"ArrowUp"=>Some(-7),"ArrowDown"=>Some(7),"Home"=>Some(-(offset as i32)),"End"=>Some(6-offset as i32),_=>None};
                                    if let Some(delta)=delta{event.prevent_default();ed.with_value(|e|e.guard(Action::Day(dates::move_day(&key_day,delta),true)));}
                                }><span>{number}</span>{move||counts.get().get(&count_day).copied().map(|n|view!{<small aria-hidden="true">{n}</small>})}</button></td>}
                        }).collect_view()}</tr>}).collect_view()}</tbody>
                    </table><p class="organizer__calendar-hint">{move||t("Saved in your vault. Calendar events stay local; reminders and account sync are not enabled.","In deinem Tresor gespeichert. Termine bleiben lokal; Erinnerungen und Kontosynchronisierung sind nicht aktiviert.")}</p><p class="organizer__calendar-hint">{move||t("Use arrow keys to move by day or week; Home and End move within the week.","Nutze die Pfeiltasten für Tage und Wochen sowie Pos1 und Ende innerhalb einer Woche.")}</p>
                </div>
                <div class="organizer__agenda">
                    <div class="organizer__agenda-heading"><div><span class="organizer__muted">{move||dates::label(&selected.get(),locale.get(),json!({"weekday":"long"}))}</span><h2>{move||dates::label(&selected.get(),locale.get(),json!({"day":"numeric","month":"long"}))}</h2></div><button node_ref=add_button class="organizer__primary" disabled=move||ui.busy.get()||!loaded.get() on:click=move|_|ed.with_value(|e|e.guard(Action::Edit(Value::Null)))>{move||t("Add event","Termin hinzufügen")}</button></div>
                    <Show when=move||!error.get().is_empty()><p class="error" role="alert">{move||organizer_ui::recovery(&error.get(),translation::language(ui))}</p></Show>
                    <p class="organizer__save-state" role="status">{move||match message.get().as_str(){"Event saved"=>t("Event saved","Termin gespeichert").into(),"Event deleted"=>t("Event deleted","Termin gelöscht").into(),"Task completed"=>t("To-do completed","Aufgabe erledigt").into(),"Task reopened"=>t("To-do marked as open","Aufgabe als offen markiert").into(),_=>message.get()}}</p>
                    <Show when=move||!draft.get().is_null()>
                        <form class="organizer__event-editor ui-stack" on:submit=move|event|{event.prevent_default();ed.with_value(Editor::save);} on:keydown=move|event:web_sys::KeyboardEvent|{if(event.ctrl_key()||event.meta_key())&&event.key().eq_ignore_ascii_case("s"){event.prevent_default();ed.with_value(Editor::save);}}>
                            <h3>{move||if draft.get()["id"].is_null(){t("New event","Neuer Termin")}else{t("Edit event","Termin bearbeiten")}}</h3>
                            <label class="organizer__field">{move||t("Event title","Titel des Termins")}<input name="event-title" autofocus required maxlength="200" autocomplete="off" prop:value=move||draft.get()["title"].as_str().unwrap_or("").to_string() disabled=move||ui.busy.get() on:input=move|e|ed.with_value(|ed|ed.patch("title",json!(event_target_value(&e))))/></label>
                            <label class="organizer__field">{move||t("Event date","Datum")}<input name="event-date" type="date" required min="0001-01-01" max="9999-12-31" prop:value=move||draft.get()["date"].as_str().unwrap_or("").to_string() disabled=move||ui.busy.get() aria-invalid=move||if validation.get()==Some(Validation::Date){"true"}else{"false"} aria-describedby=move||(validation.get()==Some(Validation::Date)).then_some("calendar-event-validation") on:input=move|e|ed.with_value(|ed|ed.patch("date",json!(event_target_value(&e))))/></label>
                            <label class="organizer__check"><input type="checkbox" prop:checked=move||draft.get()["startTime"].is_null() disabled=move||ui.busy.get() on:change=move|event|{if let Some(input)=event.target().and_then(|v|v.dyn_into::<web_sys::HtmlInputElement>().ok()){let all_day=input.checked();ed.with_value(|ed|{ed.patch("startTime",if all_day{Value::Null}else{json!("09:00")});ed.patch("endTime",if all_day{Value::Null}else{json!("10:00")});});}}/>{move||t("All day","Ganztägig")}</label>
                            <Show when=move||!draft.get()["startTime"].is_null()><div class="organizer__time-fields">
                                <label class="organizer__field">{move||t("Start time","Beginn")}<input name="event-start" type="time" required prop:value=move||draft.get()["startTime"].as_str().unwrap_or("").to_string() disabled=move||ui.busy.get() aria-invalid=move||if validation.get()==Some(Validation::Time){"true"}else{"false"} aria-describedby=move||(validation.get()==Some(Validation::Time)).then_some("calendar-event-validation") on:input=move|e|ed.with_value(|ed|ed.patch("startTime",json!(event_target_value(&e))))/></label>
                                <label class="organizer__field">{move||t("End time","Ende (optional)")}<input name="event-end" type="time" prop:value=move||draft.get()["endTime"].as_str().unwrap_or("").to_string() disabled=move||ui.busy.get() aria-invalid=move||if validation.get()==Some(Validation::Time){"true"}else{"false"} aria-describedby=move||(validation.get()==Some(Validation::Time)).then_some("calendar-event-validation") on:input=move|e|{let value=event_target_value(&e);ed.with_value(|ed|ed.patch("endTime",if value.is_empty(){Value::Null}else{json!(value)}));}/></label>
                            </div></Show>
                            <Show when=move||validation.get().is_some()><p class="error" id="calendar-event-validation" role="alert">{move||validation.get().map(|error|error.message(locale.get()))}</p></Show>
                            <label class="organizer__field">{move||t("Event details","Details (optional)")}<textarea name="event-details" rows="3" maxlength="10000" prop:value=move||draft.get()["details"].as_str().unwrap_or("").to_string() disabled=move||ui.busy.get() on:input=move|e|ed.with_value(|ed|ed.patch("details",json!(event_target_value(&e))))/></label>
                            <div class="organizer__editor-actions ui-actions"><button class="organizer__primary" disabled=move||ui.busy.get()||!loaded.get()||!ed.with_value(Editor::dirty)||organizer_blank(draft.get()["title"].as_str().unwrap_or(""))>{move||t("Save event","Termin speichern")}</button><button type="button" disabled=move||ui.busy.get() on:click=move|_|ed.with_value(|e|e.guard(Action::Close))>{move||t("Cancel event","Abbrechen")}</button></div>
                        </form>
                    </Show>
                    <Show when=move||draft.get().is_null()>
                        <Show when=move||loaded.get()&&events.get().is_empty()&&tasks.get().is_empty()><div class="organizer__empty organizer__day-empty">
                            <svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M8 2v4M16 2v4M3 10h18M8 14h.01M12 14h.01M16 14h.01M8 18h.01M12 18h.01M16 18h.01"/><rect width="18" height="18" x="3" y="4" rx="2"/></svg>
                            <h3>{move||t("Nothing planned for this day","Für diesen Tag ist nichts geplant")}</h3>
                            <p>{move||t("Add an event or give a to-do this due date.","Füge einen Termin hinzu oder lege dieses Fälligkeitsdatum für eine Aufgabe fest.")}</p>
                        </div></Show>
                        <ul class="organizer__events">{move||events.get().into_iter().take(visible.get()).map(|event|{
                            let event_copy=event.clone();let title=event["title"].as_str().unwrap_or("").to_string();let details=event["details"].as_str().unwrap_or("").to_string();
                            let delete_title=title.clone();let time=match event["startTime"].as_str(){Some(start)=>match event["endTime"].as_str(){Some(end)=>format!("{start}–{end}"),None=>start.into()},None=>t("All day","Ganztägig").into()};
                            view!{<li><button class="organizer__event" disabled=move||ui.busy.get() on:click=move|_|ed.with_value(|ed|ed.guard(Action::Edit(event_copy.clone())))><span>{time}</span><strong>{title.clone()}</strong><p>{details}</p></button><button class="organizer__icon organizer__delete" aria-label=move||if translation::language(ui)=="de"{format!("„{delete_title}“ löschen")}else{format!("Delete event {delete_title}")} disabled=move||ui.busy.get()||!loaded.get() on:click=move|_|deleting.set(event.clone())><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M3 6h18M9 6V3h6v3M5 6l1 15h12l1-15M10 10v7M14 10v7"/></svg></button></li>}
                        }).collect_view()}</ul>
                        <Show when=move||!tasks.get().is_empty()><div class="organizer__day-tasks"><h3>{move||t("To-dos due","Fällige Aufgaben")}</h3>{move||tasks.get().into_iter().take(visible.get()).map(|task|{
                            let completed=task["completed"]==true;let title=task["title"].as_str().unwrap_or("").to_string();
                            view!{<label class=if completed{"organizer__check is-completed"}else{"organizer__check"}><input type="checkbox" prop:checked=completed disabled=move||ui.busy.get()||!loaded.get() on:change=move|event|{
                                if let Some(input)=event.target().and_then(|v|v.dyn_into::<web_sys::HtmlInputElement>().ok()){input.set_checked(completed);}
                                let mut update=task.clone();update["completed"]=json!(!completed);ed.with_value(|e|e.run("organizer_save","tasks",update,if completed{"Task reopened"}else{"Task completed"}));
                            }/><span>{title}</span></label>}
                        }).collect_view()}</div></Show>
                        <Show when=move||{events.get().len()>visible.get()||tasks.get().len()>visible.get()}><button on:click=move|_|visible.update(|n|*n+=100)>{move||t("Show more items","Weitere Einträge anzeigen")}</button></Show>
                    </Show>
                </div>
            </div>
            <dialog node_ref=dialog class="native-settings native-confirm" aria-label=move||t("Confirm calendar change","Kalenderänderung bestätigen") on:cancel=move|_:web_sys::Event|{pending.set(None);deleting.set(Value::Null);}>
                <h2>{move||if deleting.get().is_null(){t("Discard unsaved changes?","Ungespeicherte Änderungen verwerfen?")}else{t("Delete event?","Termin löschen?")}}</h2>
                <p>{move||if deleting.get().is_null(){t("Discard unsaved event changes?","Ungespeicherte Terminänderungen verwerfen?").into()}else{let event=deleting.get();let title=event["title"].as_str().unwrap_or("");if translation::language(ui)=="de"{format!("„{title}“ löschen? Dies kann nicht rückgängig gemacht werden.")}else{format!("Delete “{title}”? This cannot be undone.")}}}</p>
                <div class="native-confirm__actions ui-actions">
                <button autofocus on:click=move|_|{pending.set(None);deleting.set(Value::Null);}>{move||t("Keep event","Termin behalten")}</button>
                <button class:native-danger=move||!deleting.get().is_null() disabled=move||ui.busy.get() on:click=move|_|{let event=deleting.get_untracked();if !event.is_null(){ed.with_value(|e|e.run("organizer_delete","events",event,"Event deleted"));}else if let Some(action)=pending.get_untracked(){ed.with_value(|e|e.apply(action));}pending.set(None);deleting.set(Value::Null);}>{move||if deleting.get().is_null(){t("Discard changes","Änderungen verwerfen")}else{t("Confirm deletion","Löschen bestätigen")}}</button>
                </div>
            </dialog>
        </section>
    }
}
