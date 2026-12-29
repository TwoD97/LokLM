use super::*;
use loklm_ui::writing_text::{meta, text};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

const MODES: [&str; 6] = ["improve", "formal", "casual", "concise", "expand", "simplify"];

#[derive(Clone)]
enum WritingFailure {
    Rewrite(String),
    Copy,
}

/// Original `writeErrorText`: match the service code anywhere in the rejection,
/// otherwise show only a localized diagnostic.
fn error_text(language: &str, raw: &str) -> String {
    if raw.contains("model_not_ready") {
        text(language, "writing.native.errorModelUnavailable").into()
    } else if raw.contains("too_long") {
        text(language, "writing.errorTooLong").into()
    } else if raw.contains("empty") {
        text(language, "writing.errorEmpty").into()
    } else {
        format!("{} ({})", text(language, "writing.errorGeneric"), loklm_ui::errors::backend(raw, language == "de"))
    }
}

#[component]
pub fn Writing(ui: Ui, active: Signal<bool>) -> impl IntoView {
    let mode = RwSignal::new("improve");
    let source = RwSignal::new(String::new());
    let result = RwSignal::new(Value::Null);
    let elapsed = RwSignal::new(0.0f64);
    let error = RwSignal::new(None::<WritingFailure>);
    let copied = RwSignal::new(false);
    let started = RwSignal::new(None::<u64>);
    // Changing tabs retires copy feedback, but the rewrite is still running.
    let pending = Signal::derive(move || started.get() == Some(ui.generation.get()));
    let revision = RwSignal::new(0u64);
    // Original useT: the account's UI language, German by default.
    let language = move || {
        loklm_ui::writing_text::language(ui.status.get()["language"].as_str().unwrap_or(""))
    };
    let t = move |key: &'static str| text(language(), key);
    let alive = Arc::new(AtomicBool::new(true));
    let cleanup = alive.clone();
    on_cleanup(move || cleanup.store(false, Ordering::SeqCst));
    // Both navigation away/back and epoch retirement invalidate clipboard replies.
    Effect::new(move |_| {
        let _ = active.get();
        let _ = ui.generation.get();
        revision.update(|n| *n = n.wrapping_add(1));
        copied.set(false);
    });
    let clear = move || {
        result.set(Value::Null);
        elapsed.set(0.0);
        copied.set(false);
        error.set(None);
        revision.update(|n| *n = n.wrapping_add(1));
    };
    let rewrite_alive = alive.clone();
    let rewrite = move |_| {
        if ui.busy.get_untracked()
            || pending.get_untracked()
            || organizer_blank(&source.get_untracked())
        {
            return;
        }
        let generation = ui.generation.get_untracked();
        started.set(Some(generation));
        ui.activity.task.set("write_text");
        ui.busy.set(true);
        ui.message.set(String::new());
        error.set(None);
        let start = js_sys::Date::now();
        let input = json!({"action":"write_text","text":source.get_untracked(),"mode":mode.get_untracked()});
        let live = rewrite_alive.clone();
        spawn_local(async move {
            let reply = request(input).await;
            if !ui.finish_utility(generation, live.load(Ordering::SeqCst)) {
                return;
            }
            started.set(None);
            match reply {
                Ok(value) => {
                    result.set(value["writing"].clone());
                    elapsed.set((js_sys::Date::now() - start) / 1000.0);
                    copied.set(false);
                    revision.update(|n| *n = n.wrapping_add(1));
                }
                Err(reason) => error.set(Some(WritingFailure::Rewrite(reason))),
            }
        });
    };
    let copy_alive = alive.clone();
    let copy = move |_| {
        let Some(text) = result.get_untracked()["text"].as_str().map(str::to_owned) else {
            return;
        };
        // A second click on the same result supersedes the first. Its late
        // rejection must not write through the native clipboard fallback.
        revision.update(|n| *n = n.wrapping_add(1));
        copied.set(false);
        if matches!(error.get_untracked(), Some(WritingFailure::Copy)) {
            error.set(None);
        }
        let generation = ui.generation.get_untracked();
        let view = revision.get_untracked();
        let live = copy_alive.clone();
        // Invoke the WebView clipboard during the click, like the original.
        let write = write_clipboard(&text);
        spawn_local(async move {
            let mut outcome = match write {
                Ok(promise) => JsFuture::from(promise).await.map(|_| ()),
                Err(_) => Err(JsValue::NULL),
            };
            let is_current = || {
                live.load(Ordering::SeqCst)
                    && ui.generation.get_untracked() == generation
                    && revision.get_untracked() == view
                    && active.get_untracked()
            };
            if !is_current() {
                return;
            }
            if outcome.is_err() {
                outcome = request(json!({"action":"copy_text","text":text}))
                    .await
                    .map(|_| ())
                    .map_err(|_| JsValue::NULL);
                if !is_current() {
                    return;
                }
            }
            if outcome.is_err() {
                error.set(Some(WritingFailure::Copy));
            } else {
                copied.set(true);
                gloo_timers::callback::Timeout::new(1500, move || {
                    if live.load(Ordering::SeqCst)
                        && ui.generation.get_untracked() == generation
                        && revision.get_untracked() == view
                    {
                        copied.set(false);
                    }
                })
                .forget();
            }
        });
    };
    view! {
        <section class="writing-view" aria-label=move||t("writing.title")>
            <header class="writing-view__header"><h1 class="writing-view__title">{move||t("writing.title")}</h1>
                <p class="writing-view__sub">{move||t("writing.subtitle")}</p></header>
            <div class="writing-view__toolbar"><div class="writing-view__modes" role="tablist" aria-label=move||t("writing.modeLabel")>
                {MODES.into_iter().map(|value|view!{
                    <button type="button" role="tab" aria-selected=move||(mode.get()==value).to_string()
                        disabled=move||ui.busy.get() class=move||if mode.get()==value{"writing-view__mode writing-view__mode--active"}else{"writing-view__mode"}
                        on:click=move|_|{if mode.get_untracked()!=value{clear();mode.set(value);}}>{move||text(language(),mode_key(value))}</button>
                }).collect_view()}
            </div><button class="writing-view__btn writing-view__btn--primary"
                disabled=move||ui.busy.get()||organizer_blank(&source.get()) on:click=rewrite>
                {move||if pending.get(){t("writing.rewriting")}else{t("writing.rewrite")}}
                <Show when=move||!pending.get()><svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12h14M12 5l7 7-7 7"/></svg></Show>
            </button></div>
            <Show when=move||pending.get()><p class="writing-view__meta" role="status">{move||t("writing.waiting")}</p></Show>
            <Show when=move||error.get().is_some()><p class="writing-view__output-error" role="alert">{move||match error.get() {
                Some(WritingFailure::Rewrite(reason)) => error_text(language(), &reason),
                Some(WritingFailure::Copy) => t("writing.copyFailed").into(),
                None => String::new(),
            }}</p></Show>
            <div class="writing-view__workbench"><div class="writing-view__pane">
                <div class="writing-view__pane-head"><span class="writing-view__pane-label">{move||t("writing.sourceLabel")}</span></div>
                <textarea class="writing-view__textarea" aria-label=move||t("writing.sourceLabel") prop:value=move||source.get()
                    readonly=move||ui.busy.get() on:input=move|e|{source.set(event_target_value(&e));clear();}
                    placeholder=move||t("writing.sourcePlaceholder") spellcheck="false"/>
            </div><div class="writing-view__pane">
                <div class="writing-view__pane-head"><span class="writing-view__pane-label">{move||t("writing.resultLabel")}</span>
                    <Show when=move||!result.get().is_null()><button type="button" class="writing-view__copy" aria-label=move||t("writing.copy") title=move||t("writing.copy") on:click=copy.clone()>
                        {move||if copied.get(){t("writing.native.copied")}else{t("writing.copy")}}</button></Show>
                </div>
                <div class="writing-view__output">{move||if let Some(text)=result.get()["text"].as_str(){view!{<span>{text.to_owned()}</span>}.into_any()}else{view!{<span class="writing-view__output-empty">{t("writing.outputEmpty")}</span>}.into_any()}}</div>
                <Show when=move||!result.get().is_null()><div class="writing-view__meta">{move||{
                    let value=result.get();let lang=language();
                    let mode_label=MODES.iter().find(|key|Some(**key)==value["mode"].as_str()).map(|key|text(lang,mode_key(key))).unwrap_or("");
                    let detected=text(lang,if value["detected"]=="de"{"writing.langDe"}else{"writing.langEn"});
                    let mut details=meta(lang,mode_label,detected,elapsed.get());
                    if let Some(provider)=utility_provider(&value["provider"],lang=="de"){details.push_str(" · ");details.push_str(provider);}
                    details
                }}</div></Show>
            </div></div>
        </section>
    }
}

fn mode_key(mode: &str) -> &'static str {
    match mode {
        "improve" => "writing.mode.improve",
        "formal" => "writing.mode.formal",
        "casual" => "writing.mode.casual",
        "concise" => "writing.mode.concise",
        "expand" => "writing.mode.expand",
        _ => "writing.mode.simplify",
    }
}
