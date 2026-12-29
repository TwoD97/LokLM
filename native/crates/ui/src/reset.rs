use super::*;
#[path = "../../core/src/recovery.rs"]
pub(super) mod recovery;
use recovery::{PhraseError, WORDS};

fn cooldown(error: &str) -> Option<u32> {
    error.strip_prefix("Invalid input: Recovery cooldown ")?
        .parse().ok().filter(|n| (1..=300).contains(n))
}

fn feedback(error: &str, de: bool) -> &'static str {
    match error {
        "" => "",
        "Authentication failed or encrypted data is damaged" | "Invalid input: Invalid recovery phrase" => {
            if de { "Phrase oder Tresor konnte nicht bestätigt werden. Prüfe die Reihenfolge der Wörter." }
            else { "Could not verify the phrase or vault. Check the word order." }
        }
        _ if de => "Wiederherstellung fehlgeschlagen. Prüfe den Zugriff auf den Tresor und versuche es erneut.",
        _ => "Recovery failed. Check access to the vault and try again.",
    }
}

pub(super) fn registration_ready(name: &str, password: &str, confirm: &str) -> bool {
    (3..=32).contains(&name.trim().encode_utf16().count())
        && password == confirm && recovery::strong(password)
}

fn ready(valid: bool, password: &str, confirm: &str, busy: bool, seconds: u32) -> bool {
    valid && !busy && seconds == 0 && password == confirm && recovery::strong(password)
}

// WebView2 can leave a partly visible textarea clipped on reverse Tab.
// Align only the nearest edge and respect the card's scroll padding.
pub(super) fn reveal_control(event: web_sys::FocusEvent) {
    use wasm_bindgen::JsCast;
    if let Some(target) = event.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok())
        && target.matches(":focus-visible").unwrap_or(false)
    {
        let options = web_sys::ScrollIntoViewOptions::new();
        options.set_block(web_sys::ScrollLogicalPosition::Nearest);
        options.set_inline(web_sys::ScrollLogicalPosition::Nearest);
        target.scroll_into_view_with_scroll_into_view_options(&options);
    }
}

#[component]
pub(super) fn ResetForm(ui: Ui, recovering: RwSignal<bool>, german: RwSignal<bool>) -> impl IntoView {
    // These drafts belong to this mount only. Success and cancellation unmount it.
    let phrase = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let confirm = RwSignal::new(String::new());
    let seconds = RwSignal::new(0_u32);
    let lang = move || ui.status.with(|s| match s["recoveryLang"].as_str() {
        Some("de") => "de",
        Some("en") => "en",
        _ => "",
    });
    let masked = RwSignal::new(true);
    let deadline = RwSignal::new(0.0);
    let de = move || german.get();
    let checked = Memo::new(move |_| {
        phrase.with(|text| recovery::check(&recovery::normalize(text), lang()))
    });
    let enabled = move || password.with(|pw| confirm.with(|again| {
        ready(checked.get().is_ok(), pw, again, ui.busy.get(), seconds.get())
    }));
    Effect::new(move |_| {
        if let Some(wait) = cooldown(&ui.error.get()) {
            deadline.set(js_sys::Date::now() + f64::from(wait) * 1000.0);
            seconds.set(wait);
            ui.error.set(String::new());
        }
    });
    Effect::new(move |_| {
        let remaining = seconds.get();
        if remaining > 0 {
            let end = deadline.get_untracked();
            gloo_timers::callback::Timeout::new(1000, move || {
                let _ = seconds.try_set(((end - js_sys::Date::now()) / 1000.0).ceil() as u32);
            }).forget();
        }
    });
    view! {
        <section lang=move||if de(){"de"}else{"en"}>
        <button type="button" on:click=move|_|german.update(|v|*v = !*v)>{move||if de(){"English"}else{"Deutsch"}}</button>
        <h1>{move||if de(){"Passwort zurücksetzen"}else{"Reset password"}}</h1>
        <form class="native-reset" novalidate on:submit=move|event|{
            event.prevent_default();
            if !enabled() || ui.status.get_untracked()["registered"] != true { return; }
            ui.run(json!({"action":"recover","phrase":phrase.get_untracked(),"password":password.get_untracked()}));
        }>
            <label for="recovery">{move||match (de(),lang()) {
                (true,"en") => "1. Wiederherstellungsphrase (Englisch)",
                (true,"de") => "1. Wiederherstellungsphrase (Deutsch)",
                (false,"de") => "1. Recovery phrase (German)",
                (false,"en") => "1. Recovery phrase (English)",
                (true,_) => "1. Wiederherstellungsphrase",
                _ => "1. Recovery phrase",
            }}</label>
            <textarea id="recovery" rows="4" class:masked=move||masked.get() required autocomplete="off" spellcheck="false"
                autocapitalize="none" aria-describedby="phrase-check" disabled=move||ui.busy.get()
                prop:value=move||phrase.get() on:input=move|e|phrase.set(event_target_value(&e))></textarea>
            <small id="phrase-check" role="status">{move||match checked.get() {
                Err(PhraseError::Language) if de() => "Sprache der Phrase nicht lesbar. Prüfe die Tresordatei.".into(),
                Err(PhraseError::Language) => "Cannot read the vault’s recovery language. Check the vault file.".into(),
                Err(PhraseError::Count(n)) if de() => format!("{n} von {WORDS} Wörtern. Gib die Wörter in der gespeicherten Reihenfolge ein."),
                Err(PhraseError::Count(n)) => format!("{n} of {WORDS} words. Enter them in the saved order."),
                Err(PhraseError::Unknown(n)) if de() => format!("Wort {n} ist unbekannt."),
                Err(PhraseError::Unknown(n)) => format!("Word {n} is unrecognized."),
                Ok(()) if de() => format!("Alle {WORDS} Wörter erkannt."),
                Ok(()) => format!("All {WORDS} words recognized."),
            }}</small>
            <label class="reset-check"><input type="checkbox" disabled=move||ui.busy.get()
                on:change=move|e|masked.set(!event_target_checked(&e))/>
                {move||if de(){"Phrase anzeigen"}else{"Show phrase"}}
            </label>
            <label for="password">{move||if de(){"2. Neues Passwort"}else{"2. New password"}}</label>
            <input id="password" type="password" required autocomplete="new-password" minlength="10"
                aria-describedby="strength" disabled=move||ui.busy.get()
                prop:value=move||password.get() on:input=move|e|password.set(event_target_value(&e))/>
            <small id="strength" class:error=move||password.with(|p|!p.is_empty()&&!recovery::strong(p))>
                {move||if de(){"Mindestens 10 Zeichen aus 3 Gruppen — Großbuchstaben, Kleinbuchstaben, Zahlen und Sonderzeichen."}
                else{"Use at least 10 characters from 3 groups — uppercase, lowercase, digits and symbols."}}
            </small>
            <label for="reset-confirm">{move||if de(){"Neues Passwort wiederholen"}else{"Repeat new password"}}</label>
            <input id="reset-confirm" type="password" required autocomplete="new-password"
                aria-describedby="match-check" disabled=move||ui.busy.get()
                prop:value=move||confirm.get() on:input=move|e|confirm.set(event_target_value(&e))/>
            <small id="match-check" role="status">{move||{
                if confirm.with(String::is_empty) { "" }
                else if confirm.with(|again| password.with(|pw| pw == again)) {
                    if de(){"Passwörter stimmen überein."}else{"Passwords match."}
                } else if de(){"Passwörter stimmen nicht überein."}else{"Passwords do not match."}
            }}</small>
            <p class="muted">{move||if de(){"Die neue Phrase ersetzt die bisherige. Bewahre sie sicher auf."}
                else{"Save the new phrase after resetting. It replaces the old one."}}</p>
            <div class="error" role="alert">{move||feedback(&ui.error.get(), de())}</div>
            <Show when=move||seconds.get()!=0>
                <p class="error">{move||if de(){format!("Zu viele Versuche. Warte noch {} Sekunden.",seconds.get())}
                    else{format!("Too many attempts. Try again in {} seconds.",seconds.get())}}</p>
            </Show>
            <button type="submit" class="primary" disabled=move||!enabled()>{move||match (ui.busy.get(),de()) {
                (true,true) => "Passwort wird zurückgesetzt…",
                (true,false) => "Resetting password…",
                (false,true) => "Passwort zurücksetzen",
                (false,false) => "Reset password",
            }}</button>
            <button type="button" disabled=move||ui.busy.get() on:click=move|_|{
                if ui.busy.get_untracked() { return; }
                phrase.set(String::new());
                password.set(String::new());
                confirm.set(String::new());
                ui.error.set(String::new());
                recovering.set(false);
            }>{move||if de(){"Abbrechen"}else{"Cancel"}}</button>
        </form>
        </section>
    }
}

#[component]
pub(super) fn ReplacementPhrase(ui: Ui, recovering: RwSignal<bool>, german: RwSignal<bool>) -> impl IntoView {
    let confirmed = RwSignal::new(false);
    let copied = RwSignal::new(None::<bool>);
    let de = move || if ui.registration_phrase.get() { german.get() } else { translation::language(ui) == "de" };
    view! {
        <main class="auth-card native-auth" on:focusin=reveal_control>
            <Show when=move||ui.registration_phrase.get()><p class="onboarding-step">{move||if de(){"2 / 5 · Wiederherstellung"}else{"2 / 5 · Recovery"}}</p></Show>
            <h1>{move||match (ui.registration_phrase.get(),de()) {
                (true,true) => "Wiederherstellungsphrase speichern",
                (true,false) => "Save your recovery phrase",
                (false,true) => "Passwort zurückgesetzt",
                (false,false) => "Password reset",
            }}</h1>
            <p>{move||if ui.registration_phrase.get() {
                if de(){"Bewahre die Wörter privat in dieser Reihenfolge auf. Du brauchst sie, falls du dein Passwort vergisst."}
                else{"Keep these words private and in order. You’ll need them if you forget your password."}
            } else if de(){"Bewahre die neue Phrase sicher auf. Die alte Phrase ist ungültig."}
                else{"Save your new recovery phrase privately. The previous phrase no longer works."}}</p>
            <ol class="reset-words">{move||ui.recovery.with(|phrase|
                phrase.split_whitespace().map(|word|view!{<li>{word.to_owned()}</li>}).collect_view()
            )}</ol>
            <button type="button" on:click=move|_|{
                let result = ui.recovery.with_untracked(|words|write_clipboard(words));
                spawn_local(async move {
                    let ok = match result {
                        Ok(promise)=>JsFuture::from(promise).await.is_ok(),
                        Err(_)=>false,
                    };
                    let _ = copied.try_set(Some(ok));
                });
            }>{move||if de(){"Wörter kopieren"}else{"Copy words"}}</button>
            <small role="status">{move||match (copied.get(),de()) {
                (Some(false),true)=>"Kopieren fehlgeschlagen. Schreibe die Wörter auf.",
                (Some(false),false)=>"Copy failed. Write the words down.",
                (Some(true),true)=>"Kopiert. Leere danach die Zwischenablage und ihren Verlauf.",
                (Some(true),false)=>"Copied. Clear the clipboard and its history after saving.",
                (_,true)=>"Andere Apps können auf die Zwischenablage zugreifen.",
                (_,false)=>"Other apps may read the clipboard.",
            }}</small>
            <label class="reset-check"><input type="checkbox" on:change=move|e|confirmed.set(event_target_checked(&e))/>
                {move||if de(){"Ich habe die neue Phrase gespeichert."}else{"I saved the new phrase."}}
            </label>
            <button class="primary" disabled=move||!confirmed.get() on:click=move|_|{
                if confirmed.get_untracked() {
                    ui.recovery.set(String::new());
                    ui.registration_phrase.set(false);
                    recovering.set(false);
                }
            }>{move||if de(){"Weiter"}else{"Continue"}}</button>
            <button on:click=move|_|{
                recovering.set(false);
                ui.lock();
            }>{move||if de(){"Sperren"}else{"Lock"}}</button>
        </main>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registration_checks_trimmed_name_strength_and_confirmation() {
        let pw = "Example-123";
        assert!(registration_ready("  Ada  ", pw, pw));
        assert!(!registration_ready("  Ad  ", pw, pw));
        assert!(!registration_ready(&"🙂".repeat(17), pw, pw));
        assert!(!registration_ready("Ada", pw, "Example-124"));
        assert!(!registration_ready("Ada", "weak", "weak"));
    }

    #[test]
    fn recovery_requires_match_and_idle_valid_form() {
        let pw = "Example-123";
        assert!(ready(true, pw, pw, false, 0));
        assert!(!ready(true, pw, "Example-124", false, 0));
        assert!(!ready(true, pw, pw, true, 0));
        assert!(!ready(true, pw, pw, false, 1));
        assert!(!ready(false, pw, pw, false, 0));
        assert!(!ready(true, "", "", false, 0));
    }

    #[test]
    fn recovery_limits_cooldown_and_redacts_transport_errors() {
        assert_eq!(cooldown("Invalid input: Recovery cooldown 42"), Some(42));
        assert_eq!(cooldown("Invalid input: Recovery cooldown 301"), None);
        assert!(feedback("private/path", true).contains("Tresor"));
        assert!(!feedback("private/path", false).contains("private"));
    }
}
