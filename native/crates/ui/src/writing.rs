use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

const MODES: [(&str, &str); 6] = [
    ("improve", "Improve"),
    ("formal", "Formal"),
    ("casual", "Casual"),
    ("concise", "Concise"),
    ("expand", "Expand"),
    ("simplify", "Simplify"),
];

fn error_text(raw: &str) -> String {
    if raw.contains("model_not_ready") {
        "Load the generation model in Settings, then try again. Your text is preserved.".into()
    } else if raw.contains("too_long") {
        "The text is too long. Shorten it and try again.".into()
    } else if raw.contains("empty") {
        "Enter some text to rewrite.".into()
    } else {
        format!("Could not rewrite the text. ({raw})")
    }
}

#[component]
pub fn Writing(ui: Ui, active: Signal<bool>) -> impl IntoView {
    let mode = RwSignal::new("improve");
    let source = RwSignal::new(String::new());
    let result = RwSignal::new(Value::Null);
    let elapsed = RwSignal::new(0.0f64);
    let error = RwSignal::new(String::new());
    let copied = RwSignal::new(false);
    let pending = RwSignal::new(false);
    let revision = RwSignal::new(0u64);
    let alive = Arc::new(AtomicBool::new(true));
    let cleanup = alive.clone();
    on_cleanup(move || cleanup.store(false, Ordering::SeqCst));
    // Both navigation away/back and epoch retirement invalidate clipboard replies.
    Effect::new(move |_| {
        let _ = active.get();
        let _ = ui.generation.get();
        revision.update(|n| *n = n.wrapping_add(1));
        copied.set(false);
        pending.set(false);
    });
    let clear = move || {
        result.set(Value::Null);
        elapsed.set(0.0);
        copied.set(false);
        error.set(String::new());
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
        pending.set(true);
        ui.busy.set(true);
        error.set(String::new());
        let generation = ui.generation.get_untracked();
        let start = js_sys::Date::now();
        let input = json!({"action":"write_text","text":source.get_untracked(),"mode":mode.get_untracked()});
        let live = rewrite_alive.clone();
        spawn_local(async move {
            let reply = request(input).await;
            if ui.generation.get_untracked() != generation {
                return;
            }
            ui.busy.set(false);
            if !live.load(Ordering::SeqCst) {
                return;
            }
            pending.set(false);
            match reply {
                Ok(value) => {
                    result.set(value["writing"].clone());
                    elapsed.set((js_sys::Date::now() - start) / 1000.0);
                    copied.set(false);
                    revision.update(|n| *n = n.wrapping_add(1));
                }
                Err(reason) => error.set(error_text(&reason)),
            }
        });
    };
    let copy_alive = alive.clone();
    let copy = move |_| {
        let Some(text) = result.get_untracked()["text"].as_str().map(str::to_owned) else {
            return;
        };
        let generation = ui.generation.get_untracked();
        let view = revision.get_untracked();
        let live = copy_alive.clone();
        spawn_local(async move {
            let outcome = match write_clipboard(&text) {
                Ok(promise) => JsFuture::from(promise).await.map(|_| ()),
                Err(error) => Err(error),
            };
            if !live.load(Ordering::SeqCst)
                || ui.generation.get_untracked() != generation
                || revision.get_untracked() != view
                || !active.get_untracked()
            {
                return;
            }
            if outcome.is_err() {
                error.set("Could not copy. Select the result to copy it manually.".into());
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
        <section class="writing-view" aria-label="Writing">
            <header class="writing-view__header"><h1 class="writing-view__title">"Write"</h1>
                <p class="writing-view__sub">"Improve and rephrase text in the same language with your selected model."</p></header>
            <div class="writing-view__toolbar"><div class="writing-view__modes" role="tablist" aria-label="Rewrite style">
                {MODES.into_iter().map(|(value,label)|view!{
                    <button type="button" role="tab" aria-selected=move||(mode.get()==value).to_string()
                        disabled=move||ui.busy.get() class=move||if mode.get()==value{"writing-view__mode writing-view__mode--active"}else{"writing-view__mode"}
                        on:click=move|_|{if mode.get_untracked()!=value{clear();mode.set(value);}}>{label}</button>
                }).collect_view()}
            </div><button class="writing-view__btn writing-view__btn--primary"
                disabled=move||ui.busy.get()||organizer_blank(&source.get()) on:click=rewrite>
                {move||if pending.get(){"Rewriting…"}else{"Rewrite"}}
            </button></div>
            <Show when=move||pending.get()><p class="writing-view__meta" role="status">"Waiting for the model or rewriting. Your text stays here until this finishes."</p></Show>
            <Show when=move||!error.get().is_empty()><p class="writing-view__output-error" role="alert">{move||error.get()}</p></Show>
            <div class="writing-view__workbench"><div class="writing-view__pane">
                <div class="writing-view__pane-head"><span class="writing-view__pane-label">"Your text"</span></div>
                <textarea class="writing-view__textarea" aria-label="Your text" prop:value=move||source.get()
                    readonly=move||ui.busy.get() on:input=move|e|{source.set(event_target_value(&e));clear();}
                    placeholder="Type or paste text to improve…" spellcheck="false"/>
            </div><div class="writing-view__pane">
                <div class="writing-view__pane-head"><span class="writing-view__pane-label">"Rewrite"</span>
                    <Show when=move||!result.get().is_null()><button type="button" class="writing-view__copy" aria-label="Copy rewrite" title="Copy rewrite" on:click=copy.clone()>
                        {move||if copied.get(){"Copied"}else{"Copy"}}</button></Show>
                </div>
                <div class="writing-view__output">{move||if let Some(text)=result.get()["text"].as_str(){view!{<span>{text.to_owned()}</span>}.into_any()}else{view!{<span class="writing-view__output-empty">"The rewritten text appears here."</span>}.into_any()}}</div>
                <Show when=move||!result.get().is_null()><div class="writing-view__meta">{move||{
                    let value=result.get();let name=MODES.iter().find(|(key,_)|Some(*key)==value["mode"].as_str()).map(|(_,label)|*label).unwrap_or("");
                    format!("{} · {} · {:.1} s",name,if value["detected"]=="de"{"German"}else{"English"},elapsed.get())
                }}</div></Show>
            </div></div>
        </section>
    }
}
