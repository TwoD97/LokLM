use super::*;

#[wasm_bindgen(inline_js = r#"
export async function renderAvatar(input, hue, name) {
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = 256
  const ctx = canvas.getContext('2d')
  if (input) {
    const file = input.files[0]
    input.value = ''
    if (!file || file.size > 2 * 1024 * 1024 ||
        !['image/png','image/jpeg','image/webp'].includes(file.type)) throw Error()
    const bitmap = await createImageBitmap(file)
    try {
      const side = Math.min(bitmap.width, bitmap.height)
      ctx.drawImage(bitmap, (bitmap.width-side)/2, (bitmap.height-side)/2,
                    side, side, 0, 0, 256, 256)
    } finally { bitmap.close() }
  } else {
    ctx.fillStyle = 'hsl(' + hue + ',55%,35%)'
    ctx.fillRect(0,0,256,256)
    ctx.fillStyle = 'white'
    ctx.font = 'bold 136px sans-serif'
    ctx.textAlign = 'center'
    ctx.textBaseline = 'middle'
    ctx.fillText((Array.from(name.trim())[0] || '?').toUpperCase(),128,136,224)
  }
  return canvas.toDataURL('image/png').split(',')[1]
}
"#)]
unsafe extern "C" {
    #[wasm_bindgen(js_name = renderAvatar)]
    fn render_avatar(input: JsValue, hue: u32, name: &str) -> js_sys::Promise;
}

#[derive(Clone, Copy)]
enum Change {
    Load,
    Remove,
    Render,
}

#[component]
pub(super) fn ProfileAvatar(ui: Ui) -> impl IntoView {
    let german = move || translation::language(ui) == "de";
    let picture = RwSignal::new(None::<String>);
    let pending = RwSignal::new(false);
    let failed = RwSignal::new(false);
    let saved = RwSignal::new(false);
    let disabled = move || pending.get() || ui.busy.get();
    let update = move |change: Change, input: JsValue, hue: u32| {
        if pending.get_untracked() { return; }
        let generation = ui.generation.get_untracked();
        let current = move || pending.try_get_untracked().is_some()
            && ui.generation.try_get_untracked() == Some(generation);
        pending.set(true);
        failed.set(false);
        saved.set(false);
        let name = ui.status.get_untracked()["displayName"].as_str().unwrap_or_default().to_owned();
        spawn_local(async move {
            let result: Result<Option<String>, String> = async {
                if !current() { return Err(String::new()); }
                match change {
                    Change::Load => {
                        let value = request(json!({"action":"profile_avatar"})).await?;
                        Ok(value["avatar"].as_str().map(str::to_owned))
                    }
                    Change::Remove => {
                        request(json!({"action":"remove_profile_avatar"})).await?;
                        Ok(None)
                    }
                    Change::Render => {
                        let raw = JsFuture::from(render_avatar(input, hue, &name)).await
                            .ok().and_then(|v| v.as_string()).ok_or_else(String::new)?;
                        if !current() { return Err(String::new()); }
                        request(json!({"action":"save_profile_avatar","avatar":raw})).await?;
                        Ok(Some(raw))
                    }
                }
            }.await;
            if current() {
                pending.set(false);
                match result {
                    Ok(raw) => {
                        picture.set(raw);
                        saved.set(!matches!(change, Change::Load));
                    }
                    Err(_) => failed.set(true),
                }
            } else {
                let _ = pending.try_set(false);
            }
        });
    };
    let load = move || update(Change::Load, JsValue::NULL, 0);
    load();
    view! {
        <section class="native-profile-picture">
            <label for="profile-avatar">{move||if german(){"Profilbild"}else{"Profile picture"}}</label>
            {move||picture.get().map(|raw|view!{
                <img width="96" height="96" alt="" src=format!("data:image/png;base64,{raw}")/>
            })}
            <div class="native-picture-input">
                <span>{move||if german(){"Bild auswählen…"}else{"Choose picture…"}}</span>
                <input id="profile-avatar" type="file" accept="image/png,image/jpeg,image/webp"
                disabled=disabled on:change=move|event|{
                    if let Some(target) = event.target() { update(Change::Render, target.into(), 0); }
                }/>
            </div>
            <div class="toolbar">
                {[212_u32,268,320,16,142,192].into_iter().enumerate().map(|(index,hue)|view!{
                    <button type="button" disabled=disabled
                        style:background-color=format!("hsl({hue},55%,35%)")
                        aria-label=move||format!("{} {}",if german(){"Profilbild"}else{"Avatar"},index+1)
                        on:click=move|_|update(Change::Render, JsValue::NULL, hue)></button>
                }).collect_view()}
                <button type="button" disabled=move||disabled()||picture.with(Option::is_none)
                    on:click=move|_|update(Change::Remove, JsValue::NULL, 0)>
                    {move||if german(){"Bild entfernen"}else{"Remove picture"}}
                </button>
            </div>
            <Show when=move||failed.get()>
                <p role="alert" class="error">{move||if german(){
                    "Profilbild konnte nicht geladen oder gespeichert werden. PNG, JPEG oder WebP bis 2 MB verwenden."
                }else{"Could not load or save the picture. Use a PNG, JPEG or WebP up to 2 MB."}}</p>
                <button type="button" disabled=disabled on:click=move|_|load()>
                    {move||if german(){"Gespeichertes Bild neu laden"}else{"Reload saved picture"}}
                </button>
            </Show>
            <Show when=move||saved.get()><p role="status">{move||if german(){"Profilbild aktualisiert."}else{"Profile picture updated."}}</p></Show>
        </section>
    }
}
