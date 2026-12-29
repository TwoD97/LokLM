use super::*;
use loklm_ui::preparation_state::{Availability, Retry, checklist, finish_load, organizer, retry};
use wasm_bindgen::JsCast;

pub use loklm_ui::preparation_state::Drain;

pub fn listen(ui: Ui) {
    let Some(window) = web_sys::window() else { return };
    let handler = Closure::<dyn FnMut(web_sys::Event)>::new(move |_: web_sys::Event| {
        ui.hide_for_drain(Drain::Quit);
    });
    if window.add_event_listener_with_callback("loklm-quitting", handler.as_ref().unchecked_ref()).is_ok() {
        // One listener for the lifetime of the root webview.
        handler.forget();
    }
}

#[component]
pub fn Overlay(ui: Ui, german: RwSignal<bool>) -> impl IntoView {
    view! {
        <div class="quit-overlay" role="status" aria-live="polite">
            <div class="quit-overlay__spinner" aria-hidden="true"></div>
            <span>{move || match (ui.drain.get(), german.get()) {
                (Drain::Quit, true) => "Wird abgeschlossen und gespeichert …",
                (Drain::Quit, false) => "Finishing up and saving …",
                (_, true) => "Wird gespeichert und gesperrt …",
                (_, false) => "Saving and locking …",
            }}</span>
        </div>
    }
}

pub(super) fn cancel_warmup() {
    spawn_local(async move { let _ = request(json!({"action":"stop_preparation"})).await; });
}

#[component]
pub fn Workspace(ui: Ui) -> impl IntoView {
    let german = move || translation::language(ui) == "de";
    let entered = RwSignal::new(ui.status.with_untracked(|s| organizer(&s["settings"])));
    let first = ui.status.with_untracked(|s|s["workspaces"].as_array().is_some_and(Vec::is_empty));
    let finished = RwSignal::new(!first);
    let settings = RwSignal::new(false);
    let pending = RwSignal::new(false);
    let loading = RwSignal::new(None::<u64>);
    let failed = RwSignal::new(false);
    let slow = RwSignal::new(false);
    let rows = RwSignal::new([Availability::Checking; 3]);
    let count = move || rows.with(|r|r.iter().filter(|s|s.usable()).count());
    let ready = move || !ui.status.with(|s|s["gpu"]["warming"]==true) && count()==3;
    let problem = move || failed.get() || rows.with(|r| r[..2].iter().any(|state| !state.usable() && *state != Availability::Checking));
    let enter = move |models| {
        if !entered.get_untracked() {
            if models { finished.set(true); }
            settings.set(models);
            entered.set(true);
        }
    };
    let warming = move || ui.status.with(|s| s["gpu"]["warming"] == true);
    // The root status poll also follows the job after the workspace opens.
    let automatic = StoredValue::new(ui.status.with_untracked(|s| s["gpu"]["warming"] == true));
    let check = move || {
        if entered.get_untracked() || pending.get_untracked() || ui.busy.get_untracked() { return; }
        pending.set(true);
        let generation = ui.generation.get_untracked();
        spawn_local(async move {
            let reply = request(json!({"action":"status"})).await;
            if entered.try_get_untracked() != Some(false) || ui.generation.try_get_untracked() != Some(generation) {
                return;
            }
            pending.set(false);
            match reply {
                Ok(status) if status["unlocked"] == false => {
                    ui.generation.update(|n| *n += 1);
                    ui.clear();
                    ui.status.set(status);
                }
                Ok(status) if status["unlocked"] == true => {
                    let Some(states) = checklist(&status) else {
                        failed.set(true);
                        return;
                    };
                    failed.set(false);
                    rows.set(states);
                    ui.status.set(status);
                    if !first && !ui.status.with_untracked(|s| s["gpu"]["warming"] == true) && states[0].usable() && states[1].usable() { enter(false); }
                }
                _ => failed.set(true),
            }
        });
    };
    let next = Memo::new(move |_| ui.status.with(|status| retry(status, failed.get())));
    let retry_now = move |_| {
        if entered.get_untracked() || pending.get_untracked() || ui.busy.get_untracked()
            || loading.get_untracked().is_some() { return; }
        let action = next.get_untracked();
        if action == Retry::ReadStatus {
            check();
        } else if let Some(input) = action.load_request() {
            // Use the ordinary foreground model action so Stop, Lock, the
            // activity panel and the desktop's Quiz exclusion all apply.
            loading.set(Some(ui.generation.get_untracked()));
            ui.run(input);
        }
    };
    // The original backfills vectors on its own once the embedder is ready.
    let indexed = StoredValue::new(None::<u64>);
    Effect::new(move |_| {
        if !entered.get() || ui.busy.get() || warming() || ui.activity.pending_imports.get()
            || ui.activity.importing.get() || ui.activity.paused.get() { return; }
        let (ready, workspace) = ui.status.with(|s| (
            s["unlocked"] == true && s["models"]["embedding"] == true,
            s["workspace"].as_u64(),
        ));
        if !ready {
            indexed.set_value(None);
            return;
        }
        let Some(workspace) = workspace else { return };
        match indexed.get_value() {
            Some(last) if last == workspace => {}
            // Models stay loaded across a workspace change. The background
            // worker catches up that workspace without blocking the app.
            Some(_) => {
                indexed.set_value(Some(workspace));
                ui.activity.pending_imports.set(true);
            }
            None => {
                indexed.set_value(Some(workspace));
                let error = ui.error.get_untracked();
                ui.run(json!({"action":"backfill"}));
                ui.error.set(error);
            }
        }
    });
    Effect::new(move |_| {
        if entered.get() || pending.get() || failed.get() || ui.busy.get() { return; }
        let status = ui.status.get();
        let Some(mut states) = checklist(&status) else {
            loading.set(None);
            failed.set(true);
            return;
        };
        if automatic.get_value() && status["gpu"]["warming"] != true {
            automatic.set_value(false);
            if !first && states[0].usable() && states[1].usable() { enter(false); }
        }
        if let Some(generation) = loading.get_untracked() {
            loading.set(None);
            if !first && finish_load(generation, ui.generation.get_untracked(), !ui.error.get_untracked().is_empty(), &mut states) {
                enter(false);
            }
        }
        rows.set(states);
    });
    if !entered.get_untracked() {
        check();
        let _timer = StoredValue::new_local(gloo_timers::callback::Timeout::new(15_000, move || {
            if entered.try_get_untracked() == Some(false) { slow.set(true); }
        }));
    }
    view! {
        <Show when=move||entered.get() fallback=move||view!{
            <main class="auth-card native-auth startup" aria-labelledby="warming-title">
                {first.then(||view!{<p class="onboarding-step">{move||if german(){"3 / 5 · GPU und Modelle"}else{"3 / 5 · GPU and models"}}</p>})}
                <div class="startup__vault">
                    <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1zM9 12l2 2 4-4"/></svg>
                    {move||if german(){"Tresor entsperrt"}else{"Vault unlocked"}}
                </div>
                <h1 id="warming-title">{move||if ready(){if german(){"Deine Modelle sind bereit"}else{"Your models are ready"}}else{match (problem(), german()) {
                    (false,false)=>"Preparing your AI tools",(true,false)=>"Some AI tools need attention",
                    (false,true)=>"Deine KI-Werkzeuge werden vorbereitet",(true,true)=>"Einige KI-Werkzeuge benötigen Aufmerksamkeit",
                }}}</h1>
                <p class="startup__lead">{move||if ready(){if german(){"Du kannst jetzt deinen Workspace einrichten."}else{"You can set up your workspace now."}}else{match (problem(), german()) {
                    (false,false)=>"Your vault is unlocked. You can open the workspace while we check your AI tools.",
                    (true,false)=>"Your workspace is available. Check model settings for tools that could not start.",
                    (false,true)=>"Dein Tresor ist entsperrt. Du kannst den Workspace während der Prüfung öffnen.",
                    (true,true)=>"Dein Workspace ist verfügbar. Prüfe die Modelleinstellungen für Werkzeuge, die nicht starten konnten.",
                }}}</p>
                <p role="status">{move||ui.status.with(|s|{
                    let gpu=&s["gpu"];
                    if let Some(device)=gpu["devices"].as_array().and_then(|list|list.iter().find(|d|d["device"]==gpu["selected"])) {
                        return format!("{} · {}",if german(){"GPU gefunden"}else{"GPU detected"},device["description"].as_str().unwrap_or_default());
                    }
                    if gpu["warming"]==true {
                        return if german(){"GPU wird geprüft …"}else{"Checking GPU…"}.to_owned();
                    }
                    if !loklm_ui::preparation_state::gpu_supported(s) || s["preparationFailures"].as_array().is_some_and(|v|v.iter().any(|r|r=="gpu")) {
                        return if german(){"Keine geeignete GPU verfügbar. Du kannst ohne lokale KI fortfahren."}else{"No suitable GPU is available. You can continue without local AI."}.to_owned();
                    }
                    String::new()
                })}</p>
                <Show when=move||first && (warming()||ready())>
                    <label class="setup-load">{move||if german(){format!("{} von 3 Modellen bereit",count())}else{format!("{} of 3 models ready",count())}}
                        <progress max="3" prop:value=move||count()></progress>
                    </label>
                </Show>
                <ul class="startup__models">
                    {move||rows.get().into_iter().enumerate().map(|(i,state)| {
                        let de = german();
                        let title = if de { ["Chat","Dokumentsuche","Trefferprüfung"] } else { ["Chat","Document search","Search refinement"] };
                        // A failed status read leaves nothing to report per row.
                        let unread = failed.get() && !pending.get();
                        let state = if unread { Availability::Unavailable } else { state };
                        view!{<li class="startup__model"><div class="startup__model-content">
                            <div class="startup__model-head">
                                <strong>{title[i]}</strong>
                                {(i==2).then(||view!{<span class="startup__optional">"Optional"</span>})}
                                <span class="startup__state" role="status">{state.label(de)}</span>
                            </div>
                            {state.hint(de).filter(|_|!unread).map(|hint|view!{<p>{hint}</p>})}
                        </div></li>}
                    }).collect_view()}
                </ul>
                <Show when=move||failed.get()>
                    <p class="startup__error" role="alert">{move||if german(){"Der Status konnte nicht geprüft werden. Versuche es erneut oder öffne die Modelleinstellungen."}else{"Status could not be checked. Try again or open model settings."}}</p>
                </Show>
                <Show when=move||slow.get()&&!problem()>
                    <p class="startup__slow" role="status">{move||if german(){"Die Prüfung dauert länger. Du kannst den Workspace jetzt öffnen."}else{"Checking is taking longer. You can open the workspace now."}}</p>
                </Show>
                <Show when=move||!warming() && !pending.get() && next.get()==Retry::ChooseDevice>
                    <p class="startup__lead">{move||if german(){"Wähle eine GPU für die gespeicherten lokalen Modelle."}else{"Choose a GPU for your saved local models."}}</p>
                    <views::GpuChooser ui=ui/>
                </Show>
                <Show when=move||!warming() && !pending.get() && matches!(next.get(),Retry::LoadSaved{..})>
                    <p class="startup__lead">{move||if german(){"Die Vorbereitung lädt fehlende gespeicherte Modelle für Suche, Trefferprüfung und Chat auf die ausgewählte GPU."}else{"Retry loads missing saved models for search, optional refinement and chat on the selected GPU."}}</p>
                </Show>
                <Show when=move||!ui.error.with(String::is_empty)>
                    <p role="alert" class="startup__error">{move||shown(ui,&ui.error.get())}</p>
                </Show>
                <div class="startup__actions">
                    <button class="startup__open primary" on:click=move|_|enter(false)>{move||if first{if german(){"Weiter"}else{"Continue"}}else if german(){"Workspace öffnen"}else{"Open workspace"}}</button>
                    <button class="startup__settings" on:click=move|_|enter(true)>{move||if german(){"Modelleinstellungen"}else{"Model settings"}}</button>
                    <Show when=move||failed.get() || loading.get().is_some() || (!warming() && !pending.get() && matches!(next.get(),Retry::LoadSaved{..}))>
                        <button class="startup__retry" disabled=move||pending.get()||ui.busy.get()||loading.get().is_some() on:click=retry_now>{move||match (pending.get()||loading.get().is_some(),german()){
                            (true,true)=>"Wird erneut gestartet…",(true,false)=>"Retrying…",
                            (false,true)=>"Vorbereitung erneut starten",(false,false)=>"Retry preparation",
                        }}</button>
                    </Show>
                    <Show when=move||warming()>
                        <button on:click=move|_|cancel_warmup()>{move||if german(){"Abbrechen"}else{"Cancel"}}</button>
                    </Show>
                    <Show when=move||ui.busy.get() && loading.get()==Some(ui.generation.get())>
                        <button on:click=move|_|ui.cancel()>{move||if german(){"Abbrechen"}else{"Cancel"}}</button>
                    </Show>
                    <button on:click=move|_|ui.lock()>{move||if german(){"Sperren"}else{"Lock"}}</button>
                </div>
                <p class="startup__continue-hint">{move||if german(){"Kalender, Notizen und Aufgaben funktionieren ohne KI."}else{"Calendar, notes and to-dos work without waiting for AI."}}</p>
            </main>
        }>
            <Show when=move||finished.get() fallback=move||view!{<onboarding::FirstWorkspace ui=ui done=finished/>}>
                <views::Desktop ui=ui open_settings=settings.get_untracked()/>
            </Show>
        </Show>
    }
}
