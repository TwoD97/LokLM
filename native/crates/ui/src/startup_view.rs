use super::*;

// The bridge can throw synchronously during startup or reject its promise.
#[wasm_bindgen]
unsafe extern "C" {
    #[wasm_bindgen(catch, js_namespace=["window","__TAURI__","core"], js_name=invoke)]
    fn invoke_bootstrap(command: &str, args: JsValue) -> Result<js_sys::Promise, JsValue>;
}

fn message(error: JsValue) -> String {
    error
        .as_string()
        .or_else(|| {
            js_sys::Reflect::get(&error, &"message".into())
                .ok()?
                .as_string()
        })
        .unwrap_or_else(|| "Operation failed".into())
}

pub(super) async fn request_startup(input: Value) -> Result<Value, String> {
    let args = json!({"input":input})
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .map_err(|_| "Invalid request")?;
    let promise = invoke_bootstrap("dispatch", args).map_err(message)?;
    let reply = JsFuture::from(promise).await.map_err(message)?;
    serde_wasm_bindgen::from_value(reply).map_err(|_| "Invalid response".into())
}

pub(super) fn load_language(ui: Ui, german: RwSignal<bool>) {
    let generation = ui.generation.get_untracked();
    // A login/reset language change or an unlock supersedes the initial read.
    let changed = StoredValue::new(false);
    let watch = Effect::watch(
        move || german.get(),
        move |_, _, _| changed.set_value(true),
        false,
    );
    spawn_local(async move {
        let language = request_startup(json!({"action":"startup_language"})).await;
        watch.stop();
        if let Ok(language) = language
            && ui.generation.try_get_untracked() == Some(generation)
            && !changed.get_value()
            && ui.status.with_untracked(|s| s["unlocked"] != true)
        {
            german.set(language == "de");
        }
    });
}

#[component]
pub(super) fn Pending(ui: Ui, german: RwSignal<bool>) -> impl IntoView {
    let retry = move |_| ui.run(json!({"action":"bootstrap"}));
    view! {
        <Show when=move||ui.startup.with(|s| s.error().is_some())
            fallback=move||view!{
                <main class="auth-card native-auth startup-loading" role="status">
                    <p>{move||if german.get() {"Lade …"} else {"Loading …"}}</p>
                </main>
            }>
            <main class="auth-card native-auth startup-failure">
                <h1>{move||if german.get() {"Fehler"} else {"Error"}}</h1>
                <p class="auth-card__error error" role="alert">
                    {move||loklm_ui::errors::backend(ui.startup.with(|s| s.error().unwrap_or_default().to_owned()).as_str(),german.get())}
                </p>
                <button class="startup-retry" type="button" on:click=retry>
                    {move||if german.get() {"Erneut versuchen"} else {"Retry"}}
                </button>
            </main>
        </Show>
    }
}
