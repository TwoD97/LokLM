//! Original Quiz workflow, with owned IPC replies and immutable completed receipts.
use super::*;
use loklm_ui::quiz_order;
use std::collections::BTreeMap;
use wasm_bindgen::JsCast;

fn text(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or("").into()
}
fn rows(value: &Value) -> Vec<Value> {
    value.as_array().cloned().unwrap_or_default()
}
fn number(value: &Value, key: &str) -> i64 {
    value[key].as_i64().unwrap_or(0)
}
fn percent(score: i64, total: usize) -> i64 {
    if total == 0 {
        0
    } else {
        (score as f64 / total as f64 * 100.0).round() as i64
    }
}
#[derive(Clone, Copy)]
struct Editor {
    ui: Ui,
    active: Signal<bool>,
    serial: RwSignal<u64>,
    page: RwSignal<&'static str>,
    decks: RwSignal<Value>,
    documents: RwSignal<Vec<Value>>,
    job: RwSignal<Value>,
    progress: RwSignal<Value>,
    error: RwSignal<String>,
    waiting: RwSignal<bool>,
    loading: RwSignal<bool>,
    generating: RwSignal<bool>,
    name: RwSignal<String>,
    selected: RwSignal<Vec<i64>>,
    language: RwSignal<&'static str>,
    locale: RwSignal<&'static str>,
    estimate: RwSignal<Option<usize>>,
    estimate_serial: RwSignal<u64>,
    data: RwSignal<Value>,
    attempt: RwSignal<Value>,
    order: RwSignal<Vec<Value>>,
    picks: RwSignal<BTreeMap<i64, usize>>,
    mode: RwSignal<&'static str>,
    cursor: RwSignal<usize>,
    clock: RwSignal<i64>,
    history_serial: RwSignal<u64>,
    history: RwSignal<Value>,
    history_deck: RwSignal<i64>,
    deleting: RwSignal<i64>,
}
impl Editor {
    fn workspace(self) -> u64 {
        self.ui.workspace().as_u64().unwrap_or(0)
    }
    fn stamp(self) -> (u64, u64, u64) {
        (
            self.ui.generation.get_untracked(),
            self.workspace(),
            self.serial.get_untracked(),
        )
    }
    fn scope(self, s: (u64, u64, u64)) -> bool {
        self.serial.try_get_untracked().is_some()
            && self.ui.generation.get_untracked() == s.0
            && self.workspace() == s.1
    }
    fn valid(self, s: (u64, u64, u64)) -> bool {
        self.scope(s) && self.serial.get_untracked() == s.2
    }
    fn t(self, key: &str) -> String {
        thread_local! {static DICT:Value=serde_json::from_str(include_str!("../../../quiz-reference-dict.json")).expect("pinned quiz dictionary");}
        let language = if self.locale.get() == "de" {
            "de"
        } else {
            "en"
        };
        match (language, key) {
            ("de", "quiz.create.languageAuto") => "Dokumentsprache".into(),
            ("de", "quiz.create.languageDe") => "Ins Deutsche übersetzen".into(),
            ("de", "quiz.create.languageEn") => "Ins Englische übersetzen".into(),
            (_, "quiz.create.languageAuto") => "Document language".into(),
            (_, "quiz.create.languageDe") => "Translate to German".into(),
            (_, "quiz.create.languageEn") => "Translate to English".into(),
            _ => DICT.with(|d| d[language][key].as_str().unwrap_or(key).into()),
        }
    }
    fn change(self, page: &'static str) {
        self.serial.update(|v| *v = v.wrapping_add(1));
        self.page.set(page);
        self.waiting.set(false);
        self.error.set(String::new());
        self.deleting.set(0);
        if page == "create" {
            self.language.set("auto");
        }
        if page == "list" {
            self.data.set(Value::Null);
            self.attempt.set(Value::Null);
            self.order.set(vec![]);
            self.picks.set(BTreeMap::new());
            self.load(0);
        }
    }
    fn input(self, command: &str) -> Value {
        json!({"action":"quiz","command":command,"workspace":self.ui.workspace()})
    }
    fn load(self, offset: usize) {
        if self.loading.get_untracked() || self.workspace() == 0 {
            return;
        }
        let stamp = self.stamp();
        self.loading.set(true);
        let mut input = self.input("list");
        input["offset"] = json!(offset);
        spawn_local(async move {
            let reply = request(input).await;
            if !self.scope(stamp) {
                return;
            }
            self.loading.set(false);
            match reply {
                Ok(v) => {
                    self.locale.set(if v["quiz_language"] == "de" {
                        "de"
                    } else {
                        "en"
                    });
                    self.decks.set(v["quizzes"].clone());
                    self.documents.set(rows(&v["quiz_documents"]));
                    self.job.set(v["quiz_job"].clone());
                }
                Err(e) => self.error.set(e),
            }
        });
    }
    fn estimate(self) {
        self.estimate_serial.update(|v| *v = v.wrapping_add(1));
        let revision = self.estimate_serial.get_untracked();
        self.estimate.set(None);
        if self.selected.get_untracked().is_empty() {
            return;
        }
        let stamp = self.stamp();
        let mut input = self.input("estimate");
        input["documents"] = json!(self.selected.get_untracked());
        // Same 150 ms debounce as the original create dialog; a changed
        // selection retires both scheduled callbacks and in-flight replies.
        gloo_timers::callback::Timeout::new(150, move || {
            if !self.valid(stamp) || self.estimate_serial.get_untracked() != revision {
                return;
            }
            spawn_local(async move {
                let reply = request(input).await;
                if !self.valid(stamp) || self.estimate_serial.get_untracked() != revision {
                    return;
                }
                match reply {
                    Ok(v) => self
                        .estimate
                        .set(v["estimate"]["unitCount"].as_u64().map(|n| n as usize)),
                    Err(e) => self.error.set(e),
                }
            });
        })
        .forget();
    }
    fn create(self) {
        if self.waiting.get_untracked()
            || self.generating.get_untracked()
            || self.ui.busy.get_untracked()
        {
            return;
        }
        let stamp = self.stamp();
        let mut input = self.input("create");
        input["name"] = json!(self.name.get_untracked());
        input["documents"] = json!(self.selected.get_untracked());
        input["language"] = json!(self.language.get_untracked());
        self.waiting.set(true);
        self.error.set(String::new());
        spawn_local(async move {
            let reply = request(input).await;
            if !self.valid(stamp) {
                return;
            }
            self.waiting.set(false);
            match reply {
                Ok(v) => {
                    self.change("list");
                    self.generate(v["quiz"].clone());
                }
                Err(e) => self.error.set(e),
            }
        });
    }
    fn generate(self, data: Value) {
        if self.generating.get_untracked() {
            return;
        }
        let stamp = self.stamp();
        let deck = number(&data["deck"], "id");
        let mut input = self.input("generate");
        input["deck"] = json!(deck);
        input["revision"] = data["revision"].clone();
        self.generating.set(true);
        self.progress.set(json!({"type":"starting","deck":deck}));
        spawn_local(async move {
            let result = request_stream(input, move |value| {
                if !self.scope(stamp) {
                    return;
                }
                if let Ok(v) = serde_wasm_bindgen::from_value::<Value>(value)
                    && v["workspace"] == json!(stamp.1)
                    && v["deck"] == json!(deck)
                    && v["epoch"] == self.ui.status.get_untracked()["epoch"]
                {
                    self.job
                        .set(json!({"deck":deck,"operation":v["operation"],"epoch":v["epoch"]}));
                    self.progress.update(|old| {
                        if old["deck"] != v["deck"] {
                            *old = json!({});
                        }
                        if let (Some(old), Some(new)) = (old.as_object_mut(), v.as_object()) {
                            old.extend(new.clone());
                        }
                    });
                }
            })
            .await;
            if !self.scope(stamp) {
                return;
            }
            self.generating.set(false);
            self.job.set(Value::Null);
            if let Err(e) = result {
                self.error.set(e);
            }
            self.load(0);
        });
    }
    fn cancel(self) {
        let job = self.job.get_untracked();
        let Some(operation) = job["operation"].as_u64() else {
            return;
        };
        let stamp = self.stamp();
        let mut input = self.input("cancel");
        input["deck"] = job["deck"].clone();
        input["operation"] = json!(operation);
        spawn_local(async move {
            let result = request(input).await;
            if !self.scope(stamp) {
                return;
            }
            match result {
                Ok(_) => self.job.update(|j| j["stopping"] = json!(true)),
                Err(e) => self.error.set(e),
            }
        });
    }
    fn deck_action(self, deck: i64, command: &'static str) {
        if self.waiting.get_untracked() || self.ui.busy.get_untracked() {
            return;
        }
        let stamp = self.stamp();
        self.waiting.set(true);
        self.error.set(String::new());
        let mut get = self.input("get");
        get["deck"] = json!(deck);
        spawn_local(async move {
            let result = async {
                let found = request(get).await?;
                if !self.valid(stamp) {
                    return Err("Quiz view retired".into());
                }
                let mut input = self.input(command);
                input["deck"] = json!(deck);
                input["revision"] = found["quiz"]["revision"].clone();
                request(input).await
            }
            .await;
            if !self.valid(stamp) {
                return;
            }
            self.waiting.set(false);
            match result {
                Err(e) => self.error.set(e),
                Ok(v) => match command {
                    "start" => {
                        self.serial.update(|n| *n = n.wrapping_add(1));
                        self.page.set("run");
                        self.data.set(v["started"]["data"].clone());
                        self.attempt.set(v["started"]["attempt"].clone());
                        self.order.set(quiz_order::shuffle(
                            &rows(&v["started"]["data"]["questions"]),
                            number(&v["started"]["attempt"], "id") as f64,
                        ));
                        self.picks.set(BTreeMap::new());
                        self.cursor.set(0);
                        self.mode.set("practice");
                        self.history_deck.set(0);
                    }
                    "retry" => {
                        self.generate(v["quiz"].clone());
                        self.load(0);
                    }
                    "delete" => {
                        self.deleting.set(0);
                        self.history_deck.set(0);
                        self.load(0);
                    }
                    _ => {}
                },
            }
        });
    }
    fn history(self, deck: i64, offset: usize) {
        self.history_serial.update(|n| *n = n.wrapping_add(1));
        let history_serial = self.history_serial.get_untracked();
        let stamp = self.stamp();
        self.history_deck.set(deck);
        self.history.set(Value::Null);
        let mut input = self.input("history");
        input["deck"] = json!(deck);
        input["offset"] = json!(offset);
        spawn_local(async move {
            let reply = request(input).await;
            if !self.valid(stamp)
                || self.history_deck.get_untracked() != deck
                || self.history_serial.get_untracked() != history_serial
            {
                return;
            }
            match reply {
                Ok(v) => self.history.set(v["history"].clone()),
                Err(e) => self.error.set(e),
            }
        });
    }
    fn choose(self, index: usize) {
        if self.waiting.get_untracked()
            || self.page.get_untracked() != "run"
            || !self.active.get_untracked()
        {
            return;
        }
        let order = self.order.get_untracked();
        let Some(q) = order.get(self.cursor.get_untracked()) else {
            return;
        };
        let id = number(q, "id");
        if index >= rows(&q["options"]).len()
            || self.mode.get_untracked() == "practice"
                && self.picks.get_untracked().contains_key(&id)
        {
            return;
        }
        self.picks.update(|p| {
            p.insert(id, index);
        });
    }
    fn advance(self) {
        if self.waiting.get_untracked() {
            return;
        }
        let order = self.order.get_untracked();
        let cursor = self.cursor.get_untracked();
        let Some(q) = order.get(cursor) else {
            return;
        };
        if self.mode.get_untracked() == "practice"
            && !self.picks.get_untracked().contains_key(&number(q, "id"))
        {
            return;
        }
        if cursor + 1 < order.len() {
            self.cursor.set(cursor + 1);
        } else if self.mode.get_untracked() == "practice" {
            self.finish();
        }
    }
    fn finish(self) {
        if self.waiting.get_untracked() {
            return;
        }
        let order = self.order.get_untracked();
        let picks = self.picks.get_untracked();
        let attempt = self.attempt.get_untracked();
        if picks.len() != order.len() || order.is_empty() {
            return;
        }
        let mut answers = Vec::new();
        for q in &order {
            let id = number(q, "id");
            let Some(display) = picks.get(&id) else {
                return;
            };
            let perm = quiz_order::options(rows(&q["options"]).len(), number(&attempt, "id"), id);
            let Some(original) = perm.get(*display) else {
                return;
            };
            answers.push(json!({"questionId":id,"selectedIndex":original}));
        }
        let stamp = self.stamp();
        let data = self.data.get_untracked();
        let deck = number(&data["deck"], "id");
        let mut input = self.input("finish");
        input["deck"] = json!(deck);
        input["attempt"] = attempt["id"].clone();
        input["revision"] = data["revision"].clone();
        input["answers"] = json!(answers);
        self.waiting.set(true);
        self.error.set(String::new());
        spawn_local(async move {
            let reply = request(input).await;
            if !self.valid(stamp) {
                return;
            }
            self.waiting.set(false);
            match reply {Ok(v)=>{self.attempt.set(v["attempt"].clone());self.page.set("results");self.history(deck,0);},Err(e)=>self.error.set(format!("{e} Your answers are retained; retry submission to recover the committed receipt."))}
        });
    }
    fn source(self, q: &Value) {
        if let Some(id) = q["sourceChunkIds"][0].as_i64() {
            self.ui
                .run(json!({"action":"source","workspace":self.ui.workspace(),"chunk_id":id}));
        }
    }
}

#[component]
pub fn Quiz(ui: Ui, active: Signal<bool>) -> impl IntoView {
    let e = Editor {
        ui,
        active,
        serial: RwSignal::new(0),
        page: RwSignal::new("list"),
        decks: RwSignal::new(Value::Null),
        documents: RwSignal::new(vec![]),
        job: RwSignal::new(Value::Null),
        progress: RwSignal::new(Value::Null),
        error: RwSignal::new(String::new()),
        waiting: RwSignal::new(false),
        loading: RwSignal::new(false),
        generating: RwSignal::new(false),
        name: RwSignal::new(String::new()),
        selected: RwSignal::new(vec![]),
        language: RwSignal::new("auto"),
        locale: RwSignal::new("en"),
        estimate: RwSignal::new(None),
        estimate_serial: RwSignal::new(0),
        data: RwSignal::new(Value::Null),
        attempt: RwSignal::new(Value::Null),
        order: RwSignal::new(vec![]),
        picks: RwSignal::new(BTreeMap::new()),
        mode: RwSignal::new("practice"),
        cursor: RwSignal::new(0),
        clock: RwSignal::new(0),
        history_serial: RwSignal::new(0),
        history: RwSignal::new(Value::Null),
        history_deck: RwSignal::new(0),
        deleting: RwSignal::new(0),
    };
    let owner = Memo::new(move |_| {
        (
            ui.generation.get(),
            ui.status.get()["workspace"].as_u64(),
            ui.status.get()["epoch"].as_u64(),
        )
    });
    Effect::new(move |_| {
        let _ = owner.get();
        e.serial.update(|n| *n = n.wrapping_add(1));
        e.page.set("list");
        e.decks.set(Value::Null);
        e.documents.set(vec![]);
        e.data.set(Value::Null);
        e.attempt.set(Value::Null);
        e.order.set(vec![]);
        e.picks.set(BTreeMap::new());
        e.job.set(Value::Null);
        e.progress.set(Value::Null);
        e.history.set(Value::Null);
        e.history_deck.set(0);
        e.deleting.set(0);
        e.waiting.set(false);
        e.loading.set(false);
        e.generating.set(false);
        e.name.set(String::new());
        e.selected.set(vec![]);
        e.estimate.set(None);
        e.error.set(String::new());
        if active.get_untracked() {
            e.load(0);
        }
    });
    Effect::new(move |_| {
        if active.get() {
            e.load(e.decks.get_untracked()["offset"].as_u64().unwrap_or(0) as usize);
        }
    });
    let timer = gloo_timers::callback::Interval::new(1000, move || {
        let now = (js_sys::Date::now() / 1000.0).floor() as i64;
        e.clock.set(now);
        if active.get_untracked()
            && now % 4 == 0
            && e.page.get_untracked() == "list"
            && !e.waiting.get_untracked()
        {
            e.load(e.decks.get_untracked()["offset"].as_u64().unwrap_or(0) as usize);
        }
    });
    let timer = StoredValue::new_local(Some(timer));
    on_cleanup(move || {
        timer.update_value(|timer| {
            timer.take();
        })
    });
    // Scoped to the visible runner, excluding editable controls and the source
    // reader. No global numeric shortcut may consume a text-entry keystroke.
    let key = move |event: web_sys::KeyboardEvent| {
        if !active.get_untracked()
            || e.page.get_untracked() != "run"
            || !ui.document_page.get_untracked().is_null()
        {
            return;
        }
        if event
            .target()
            .and_then(|v| v.dyn_into::<web_sys::Element>().ok())
            .is_some_and(|v| {
                matches!(v.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT")
                    || v.get_attribute("contenteditable").is_some()
            })
        {
            return;
        }
        match event.key().as_str() {
            "1" => {
                event.prevent_default();
                e.choose(0)
            }
            "2" => {
                event.prevent_default();
                e.choose(1)
            }
            "3" => {
                event.prevent_default();
                e.choose(2)
            }
            "4" => {
                event.prevent_default();
                e.choose(3)
            }
            "Enter" if e.mode.get_untracked() == "practice" => {
                event.prevent_default();
                e.advance()
            }
            _ => {}
        }
    };
    if let Some(window) = web_sys::window() {
        let listener = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(key);
        let _ =
            window.add_event_listener_with_callback("keydown", listener.as_ref().unchecked_ref());
        let listener = StoredValue::new_local((window, listener));
        on_cleanup(move || {
            listener.with_value(|(window, listener)| {
                let _ = window.remove_event_listener_with_callback(
                    "keydown",
                    listener.as_ref().unchecked_ref(),
                );
            })
        });
    }
    view! {<div>
        <Show when=move||!e.error.get().is_empty()><p class="quiz-create__error" role="alert">{move||e.error.get()}</p></Show>
        {move||match e.page.get(){"create"=>view!{<Create e=e/>}.into_any(),"run"=>view!{<Runner e=e/>}.into_any(),"results"=>view!{<Results e=e/>}.into_any(),_=>view!{<List e=e/>}.into_any()}}
    </div>}
}

#[component]
fn Create(e: Editor) -> impl IntoView {
    view! {<section class="quiz-create"><header class="quiz-create__header"><h2>{move||e.t("quiz.create.heading")}</h2><button class="quiz-btn" disabled=move||e.waiting.get() on:click=move|_|e.change("list")>{move||e.t("common.cancel")}</button></header>
        <label class="quiz-field"><span class="quiz-field__label">{move||e.t("quiz.create.nameLabel")}</span><input class="quiz-field__input" maxlength="128" prop:value=move||e.name.get() placeholder=move||e.t("quiz.create.namePlaceholder") on:input=move|v|e.name.set(event_target_value(&v))/></label>
        <div class="quiz-field"><span class="quiz-field__label">{move||e.t("quiz.create.documentsLabel")}</span><Show when=move||e.documents.get().is_empty()><p class="quiz-create__empty">{move||e.t("quiz.create.noDocuments")}</p></Show><ul class="quiz-create__docs">{move||e.documents.get().into_iter().map(|d|{let id=number(&d,"id");view!{<li><label class="quiz-create__doc-row"><input type="checkbox" prop:checked=move||e.selected.get().contains(&id) on:change=move|_|{e.selected.update(|ids|if let Some(i)=ids.iter().position(|v|*v==id){ids.remove(i);}else{ids.push(id);});e.estimate();}/><span class="quiz-create__doc-title">{text(&d,"title")}</span></label></li>}}).collect_view()}</ul>
        <p class="quiz-create__estimate">{move||e.estimate.get().map(|n|if n==0{e.t("quiz.create.estimateEmpty")}else{e.t("quiz.create.estimate").replace("{sections}",&n.to_string())})}</p></div>
        <div class="quiz-field">
          <span id="quiz-create-language" class="quiz-field__label">{move || e.t("quiz.create.languageLabel")}</span>
          <div class="quiz-segmented" role="group" aria-labelledby="quiz-create-language">
            {[
                ("auto", "quiz.create.languageAuto"),
                ("de", "quiz.create.languageDe"),
                ("en", "quiz.create.languageEn"),
            ].into_iter().map(|(lang, label)| {
                let selected = move || e.language.get() == lang;
                view! {
                    <button
                        class="quiz-segmented__btn"
                        class:quiz-segmented__btn--active=selected
                        aria-pressed=move || if selected() { "true" } else { "false" }
                        on:click=move |_| e.language.set(lang)
                    >{move || e.t(label)}</button>
                }
            }).collect_view()}
          </div>
        </div>
        <div class="quiz-create__footer"><button class="quiz-btn quiz-btn--primary" disabled=move||e.waiting.get()||e.generating.get()||e.ui.busy.get()||organizer_blank(&e.name.get())||e.selected.get().is_empty()||e.estimate.get().is_none_or(|n|n==0) on:click=move|_|e.create()>{move||e.t(if e.waiting.get(){"quiz.create.generating"}else{"quiz.create.generate"})}</button></div>
    </section>}
}

#[component]
fn List(e: Editor) -> impl IntoView {
    view! {<section class="quiz-list"><header class="quiz-list__header"><h2>{move||e.t("quiz.list.heading")}</h2><button class="quiz-btn quiz-btn--primary" disabled=move||e.waiting.get()||e.generating.get()||!e.job.get().is_null()||e.workspace()==0 on:click=move|_|{e.change("create");e.estimate();}>{move||e.t("quiz.list.newQuiz")}</button></header>
        <Show when=move||rows(&e.decks.get()["items"]).is_empty()&&!e.loading.get()><p class="quiz-list__empty">{move||e.t("quiz.list.empty")}</p></Show>
        <ul class="quiz-list__items">{move||rows(&e.decks.get()["items"]).into_iter().map(|deck|view!{<DeckCard e=e deck=deck/>}).collect_view()}</ul>
        <Show when={move||number(&e.decks.get(),"offset")>0||number(&e.decks.get(),"total")>50}>
            <div class="toolbar">
                <button class="quiz-btn" disabled=move||e.loading.get()||number(&e.decks.get(),"offset")==0 on:click=move|_|e.load((number(&e.decks.get_untracked(),"offset") as usize).saturating_sub(50))>{move||e.t("common.back")}</button>
                <button class="quiz-btn" disabled={move||e.loading.get()||number(&e.decks.get(),"offset")+50>=number(&e.decks.get(),"total")} on:click=move|_|e.load(number(&e.decks.get_untracked(),"offset") as usize+50)>{move||e.t("common.next")}</button>
            </div>
        </Show>
    </section>}
}
#[component]
fn DeckCard(e: Editor, deck: Value) -> impl IntoView {
    let id = number(&deck, "id");
    let status = text(&deck, "status");
    let ready = status == "ready";
    let failed = status == "failed";
    let generating = status == "generating";
    let total = number(&deck, "questionCount").max(0) as usize;
    let question_count = e
        .t(if total == 1 {
            "quiz.list.question"
        } else {
            "quiz.list.questions"
        })
        .replace("{count}", &total.to_string());
    let score = deck["lastScore"].as_i64();
    let tone = score
        .map(|s| quiz_order::score_tone(percent(s, total)))
        .unwrap_or("");
    view! {<li class=format!("quiz-card quiz-card--{status} quiz-card--tone-{tone}")><div class="quiz-card__head"><h3 class="quiz-card__name">{text(&deck,"name")}</h3><span class=format!("quiz-badge quiz-badge--{status}")>{e.t(if ready{"quiz.list.statusReady"}else if failed{"quiz.list.statusFailed"}else{"quiz.list.statusGenerating"})}</span></div>
        <div class="quiz-card__meta">{(total>0).then(||view!{<span class="quiz-card__meta-chip">{question_count}</span>})}<span class="quiz-card__meta-chip">{e.t(if rows(&deck["documentIds"]).len()==1{"quiz.list.fileCount"}else{"quiz.list.fileCountPlural"}).replace("{count}",&rows(&deck["documentIds"]).len().to_string())}</span><span class="quiz-card__meta-chip">{text(&deck,"language").to_uppercase()}</span></div>
        {score.map(|s|view!{<div class="quiz-card__score-strip"><div class="quiz-card__score-bar"><div class=format!("quiz-card__score-bar-fill quiz-card__score-bar-fill--{tone}") style:width=format!("{}%",percent(s,total).clamp(0,100))></div></div><span>{format!("{s}/{total}")}</span><span>{format!("{}%",percent(s,total))}</span></div>})}
        {failed.then(||view!{<p class="quiz-card__error">{text(&deck,"error")}</p>})}
        {generating.then(||view!{<p class="quiz-card__step" role="status">{move||{let p=e.progress.get();if p["deck"]!=json!(id){return e.t("quiz.list.stepStarting");}format!("{} · {} · {}/{} · {}",e.t("quiz.list.stepGenerating"),text(&p,"unitTitle"),number(&p,"unitIndex"),number(&p,"unitTotal"),number(&p,"ordinal"))}}</p>})}
        <div class="quiz-card__actions"><button class="quiz-btn quiz-btn--ghost" on:click=move|_|if e.history_deck.get_untracked()==id{e.history_deck.set(0)}else{e.history(id,0)}>{move||e.t("quiz.list.history")}</button><div class="quiz-card__actions-spacer"></div>
        {ready.then(||view!{<button class="quiz-btn quiz-btn--primary" disabled=move||e.waiting.get()||e.ui.busy.get() on:click=move|_|e.deck_action(id,"start")>{move||e.t("quiz.list.start")}</button>})}
        {failed.then(||view!{<button class="quiz-btn" disabled=move||e.waiting.get()||e.generating.get()||!e.job.get().is_null() on:click=move|_|e.deck_action(id,"retry")>{move||e.t("common.retry")}</button>})}
        {generating.then(||view!{<button class="quiz-btn" disabled=move||e.job.get()["deck"]!=json!(id)||e.job.get()["stopping"]==true on:click=move|_|e.cancel()>{move||e.t("common.cancel")}</button>})}
        <button class="quiz-btn quiz-btn--danger" disabled=move||e.waiting.get() on:click=move|_|e.deleting.set(id)>{move||e.t("quiz.list.deleteDeck")}</button></div>
        <Show when=move||e.deleting.get()==id><p>"Delete this quiz and its attempts?"</p><button class="quiz-btn quiz-btn--danger" disabled=move||e.waiting.get() on:click=move|_|e.deck_action(id,"delete")>{move||e.t("common.delete")}</button><button class="quiz-btn" on:click=move|_|e.deleting.set(0)>{move||e.t("common.cancel")}</button></Show>
        <Show when=move||e.history_deck.get()==id><History e=e total=total/></Show>
    </li>}
}

#[component]
fn Runner(e: Editor) -> impl IntoView {
    view! {<section class="quiz-runner"><header class="quiz-runner__header"><h2>{move||text(&e.data.get()["deck"],"name")}</h2><span class="quiz-runner__time">{move||quiz_order::duration(number(&e.attempt.get(),"startedAt"),Some(e.clock.get()))}</span><button class="quiz-btn" disabled=move||e.waiting.get() on:click=move|_|e.change("list")>{move||e.t("common.close")}</button></header>
        <div class="quiz-runner__mode" role="group" aria-label=move||e.t("quiz.runner.modeAria")>{[("practice","quiz.runner.modePractice"),("test","quiz.runner.modeTest")].into_iter().map(|(mode,label)|view!{<button class=move||format!("quiz-runner__mode-btn{}",if e.mode.get()==mode{" quiz-runner__mode-btn--active"}else{""}) disabled=move||!e.picks.get().is_empty()||e.waiting.get() on:click=move|_|e.mode.set(mode)>{move||e.t(label)}</button>}).collect_view()}</div>
        <p class="quiz-runner__progress">{move||e.t("quiz.runner.progress").replace("{current}",&(e.cursor.get()+1).to_string()).replace("{total}",&e.order.get().len().to_string())}</p>
        <div class="quiz-runner__body">{move||e.order.get().get(e.cursor.get()).cloned().map(|q|view!{<Question e=e question=q/>})}</div>
        <footer class="quiz-runner__footer quiz-runner__footer--test">
        <Show when=move||e.mode.get()=="test"><button class="quiz-btn" disabled=move||e.cursor.get()==0||e.waiting.get() on:click=move|_|e.cursor.update(|n|*n=n.saturating_sub(1))>{move||e.t("common.back")}</button><span class="quiz-runner__answered">{move||e.t("quiz.runner.answered").replace("{answered}",&e.picks.get().len().to_string()).replace("{total}",&e.order.get().len().to_string())}</span></Show>
        <button class="quiz-btn quiz-btn--primary" disabled=move||e.waiting.get()||{let q=e.order.get().get(e.cursor.get()).cloned().unwrap_or(Value::Null);if e.mode.get()=="practice"{!e.picks.get().contains_key(&number(&q,"id"))}else{e.cursor.get()+1>=e.order.get().len()}} on:click=move|_|e.advance()>{move||if e.mode.get()=="practice"&&e.cursor.get()+1==e.order.get().len(){e.t(if e.waiting.get(){"quiz.runner.scoring"}else{"quiz.runner.finish"})}else{e.t("common.next")}}</button>
        <Show when=move||e.mode.get()=="test"><button class="quiz-btn quiz-btn--primary" disabled=move||e.waiting.get()||e.picks.get().len()!=e.order.get().len() on:click=move|_|e.finish()>{move||e.t(if e.waiting.get(){"quiz.runner.scoring"}else{"quiz.runner.submit"})}</button></Show></footer>
    </section>}
}
#[component]
fn Question(e: Editor, question: Value) -> impl IntoView {
    let id = number(&question, "id");
    let correct = number(&question, "correctIndex") as usize;
    let opts = rows(&question["options"]);
    let perm = quiz_order::options(opts.len(), number(&e.attempt.get_untracked(), "id"), id);
    let reveal = move || e.mode.get() == "practice" && e.picks.get().contains_key(&id);
    view! {<article class="quiz-card-q"><p class="quiz-card-q__stem">{text(&question,"stem")}</p><ul class="quiz-card-q__opts">{perm.into_iter().enumerate().map(|(display,original)|{let label=opts[original].as_str().unwrap_or("").to_string();view!{<li><button class=move||{let picked=e.picks.get().get(&id).copied()==Some(display);let state=if reveal(){if original==correct{"correct"}else if picked{"wrong"}else{"dimmed"}}else if picked{"picked"}else{"idle"};format!("quiz-opt quiz-opt--{state}")} disabled=move||reveal()||e.waiting.get() on:click=move|_|e.choose(display)><span class="quiz-opt__key">{display+1}</span><span class="quiz-opt__text">{label}</span></button></li>}}).collect_view()}</ul>
        <Show when=reveal><Explanation e=e question=question.clone()/></Show>
    </article>}
}
#[component]
fn Explanation(e: Editor, question: Value) -> impl IntoView {
    let source = question.clone();
    view! {<div class="quiz-card-q__reveal"><p class="quiz-card-q__explanation">{text(&question,"explanation")}</p><button class="quiz-citation" on:click=move|_|e.source(&source)>{move||e.t("quiz.card.viewSource")}</button></div>}
}
#[component]
fn History(e: Editor, total: usize) -> impl IntoView {
    view! {<div class="quiz-card__history-wrap"><Show when=move||e.history.get().is_null()><p class="quiz-history__empty">{move||e.t("quiz.history.loading")}</p></Show><Show when=move||!e.history.get().is_null()&&rows(&e.history.get()["items"]).is_empty()><p class="quiz-history__empty">{move||e.t("quiz.history.empty")}</p></Show>
        <ol class="quiz-history">{move||rows(&e.history.get()["items"]).into_iter().map(|a|{let score=number(&a,"score");view!{<li class=format!("quiz-history__row quiz-history__row--{}",quiz_order::score_tone(percent(score,total)))><span class="quiz-history__date">{date(number(&a,"finishedAt"))}</span><span class="quiz-history__score">{format!("{score}/{total}")}</span><span class="quiz-history__pct">{format!("{}%",percent(score,total))}</span><span class="quiz-history__duration">{quiz_order::duration(number(&a,"startedAt"),a["finishedAt"].as_i64())}</span></li>}}).collect_view()}</ol>
        <Show when={move||number(&e.history.get(),"offset")>0||number(&e.history.get(),"total")>50}>
            <div class="toolbar">
                <button class="quiz-btn" disabled=move||number(&e.history.get(),"offset")==0 on:click=move|_|e.history(e.history_deck.get_untracked(),(number(&e.history.get_untracked(),"offset") as usize).saturating_sub(50))>{move||e.t("common.back")}</button>
                <button class="quiz-btn" disabled={move||number(&e.history.get(),"offset")+50>=number(&e.history.get(),"total")} on:click=move|_|e.history(e.history_deck.get_untracked(),number(&e.history.get_untracked(),"offset") as usize+50)>{move||e.t("common.next")}</button>
            </div>
        </Show>
    </div>}
}
fn date(seconds: i64) -> String {
    let d = js_sys::Date::new(&JsValue::from_f64(seconds as f64 * 1000.0));
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        d.get_full_year(),
        d.get_month() + 1,
        d.get_date(),
        d.get_hours(),
        d.get_minutes()
    )
}
#[component]
fn Results(e: Editor) -> impl IntoView {
    let attempt = e.attempt.get_untracked();
    let questions = e.order.get_untracked();
    let total = questions.len();
    let score = number(&attempt, "score");
    let answers = rows(&attempt["answers"]);
    view! {<section class="quiz-runner"><header class="quiz-runner__header"><h2>{move||e.t("quiz.results.heading")}</h2><button class="quiz-btn" on:click=move|_|e.change("list")>{move||e.t("quiz.results.backToList")}</button></header>
        <div class=format!("quiz-results__summary quiz-results__summary--{}",quiz_order::score_tone(percent(score,total)))><div class="quiz-results__score"><span class="quiz-results__score-num">{format!("{score}/{total}")}</span><span class="quiz-results__score-pct">{format!("{}%",percent(score,total))}</span></div><span class="quiz-results__time">{e.t("quiz.results.completedIn").replace("{duration}",&quiz_order::duration(number(&attempt,"startedAt"),attempt["finishedAt"].as_i64()))}</span></div>
        <section class="quiz-results__history-section"><h3 class="quiz-results__history-title">{move||e.t("quiz.results.yourAttempts")}</h3><History e=e total=total/></section>
        <ol class="quiz-results__list">{questions.into_iter().enumerate().map(|(index,q)|{let answer=answers.iter().find(|a|a["questionId"]==q["id"]).cloned().unwrap_or(Value::Null);let correct=answer["correct"]==true;let source=q.clone();view!{<li class=if correct{"quiz-results__row is-correct"}else{"quiz-results__row is-wrong"}><span class="quiz-results__row-num">{index+1}</span><div><p class="quiz-results__row-stem">{text(&q,"stem")}</p><p class="quiz-results__row-detail">{if correct{e.t("quiz.results.correct")}else{e.t("quiz.results.yourAnswer").replace("{answer}",q["options"][number(&answer,"selectedIndex").max(0) as usize].as_str().unwrap_or(""))}}</p><p class="quiz-results__row-detail">{e.t("quiz.results.correctAnswer").replace("{answer}",q["options"][number(&q,"correctIndex").max(0) as usize].as_str().unwrap_or(""))}</p><p>{text(&q,"explanation")}</p><button class="quiz-citation" on:click=move|_|e.source(&source)>{move||e.t("quiz.card.viewSource")}</button></div></li>}}).collect_view()}</ol>
    </section>}
}
