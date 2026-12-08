use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[wasm_bindgen(inline_js = r#"
export async function beginCapture() {
  if (!navigator.mediaDevices?.getUserMedia || !globalThis.MediaRecorder) {
    throw new Error('Microphone capture is unavailable in this desktop WebView.')
  }
  const stream = await navigator.mediaDevices.getUserMedia({ audio: true })
  try {
    const recorder = new MediaRecorder(stream)
    const parts = []
    let size = 0
    const capture = { recorder, stream, discarded: false, overflow: false }
    const timer = setTimeout(() => {
      if (recorder.state !== 'inactive') recorder.stop()
    }, 300000)
    capture.output = new Promise((resolve, reject) => {
      recorder.ondataavailable = ({ data }) => {
        size += data.size
        if (!capture.discarded && size <= 8 * 1024 * 1024) parts.push(data)
        if (size > 8 * 1024 * 1024) {
          capture.overflow = true
          if (recorder.state !== 'inactive') recorder.stop()
        }
      }
      recorder.onstop = () => {
        clearTimeout(timer)
        stream.getTracks().forEach(track => track.stop())
        if (capture.discarded) return resolve('')
        if (capture.overflow) return reject(new Error('Microphone recording exceeded 8 MiB.'))
        const reader = new FileReader()
        reader.onload = () => resolve(String(reader.result).split(',', 2)[1] || '')
        reader.onerror = () => reject(new Error('Could not read the microphone recording.'))
        reader.readAsDataURL(new Blob(parts, { type: recorder.mimeType }))
      }
      recorder.onerror = () => {
        clearTimeout(timer)
        stream.getTracks().forEach(track => track.stop())
        reject(new Error('Microphone recording failed.'))
      }
    })
    capture.output.catch(() => {})
    recorder.start(250)
    return capture
  } catch (error) {
    stream.getTracks().forEach(track => track.stop())
    throw error
  }
}
export function finishCapture(capture, discard) {
  capture.discarded = discard
  if (capture.recorder.state !== 'inactive') capture.recorder.stop()
  if (discard) capture.stream.getTracks().forEach(track => track.stop())
  return capture.output
}
"#)]
unsafe extern "C" {
    #[wasm_bindgen(js_name = beginCapture)]
    fn begin_capture() -> js_sys::Promise;
    #[wasm_bindgen(js_name = finishCapture)]
    fn finish_capture(capture: &JsValue, discard: bool) -> js_sys::Promise;
}

fn microphone_error(error: &JsValue) -> String {
    js_sys::Reflect::get(error, &"message".into())
        .ok()
        .and_then(|message| message.as_string())
        .unwrap_or_else(|| "Could not capture microphone audio.".into())
}

fn named_segments(data: &Value, names: &BTreeMap<String, String>) -> Vec<Value> {
    let mut previous = None::<String>;
    data["segments"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|original| {
            let mut segment = original.clone();
            let original_speaker = original["speaker"].as_str();
            let label = original_speaker.map(|speaker| {
                names
                    .get(speaker)
                    .map(String::as_str)
                    .filter(|name| !name.is_empty())
                    .unwrap_or(speaker)
            });
            if label == previous.as_deref() {
                segment["speaker"] = Value::Null;
            } else {
                segment["speaker"] = json!(label);
            }
            previous = label.map(str::to_owned);
            segment
        })
        .collect()
}

fn transcript_text(segments: &[Value]) -> String {
    segments
        .iter()
        .filter_map(|segment| {
            let text = segment["text"].as_str()?;
            Some(match segment["speaker"].as_str() {
                Some(speaker) => format!("{speaker}: {text}"),
                None => text.to_owned(),
            })
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[component]
pub fn Transcription(ui: Ui) -> impl IntoView {
    let german = move || translation::language(ui) == "de";
    let language = RwSignal::new("auto".to_owned());
    let model = RwSignal::new("base".to_owned());
    let translate = RwSignal::new(false);
    let diarize = RwSignal::new(false);
    let speakers = RwSignal::new("0".to_owned());
    let pending = RwSignal::new(false);
    let progress = RwSignal::new(Value::Null);
    let result = RwSignal::new(Value::Null);
    let queue = RwSignal::new(Vec::<Value>::new());
    let selected = RwSignal::new(0usize);
    let recording = RwSignal::new(false);
    let capture = StoredValue::new_local(None::<JsValue>);
    let error = RwSignal::new(String::new());
    let saved = RwSignal::new(false);
    let names = RwSignal::new(BTreeMap::<String, String>::new());
    let display = move || named_segments(&result.get(), &names.get());
    let display_snapshot = move || named_segments(&result.get_untracked(), &names.get_untracked());
    Effect::new(move |_| {
        let _ = ui.generation.get();
        if let Some(handle) = capture.get_value() {
            let _ = finish_capture(&handle, true);
            capture.set_value(None);
        }
        recording.set(false);
        ui.speech_active.set(false);
        ui.speech_cancelled.set(false);
        pending.set(false);
        progress.set(Value::Null);
        result.set(Value::Null);
        queue.set(vec![]);
        selected.set(0);
        error.set(String::new());
        saved.set(false);
        names.set(BTreeMap::new());
    });
    let start = move |multiple: bool, recording: Option<String>| {
        if ui.busy.get_untracked() {
            return;
        }
        let epoch = ui.generation.get_untracked();
        ui.busy.set(true);
        ui.speech_active.set(true);
        ui.speech_cancelled.set(false);
        pending.set(true);
        progress.set(Value::Null);
        result.set(Value::Null);
        queue.set(vec![]);
        selected.set(0);
        error.set(String::new());
        saved.set(false);
        names.set(BTreeMap::new());
        let options = json!({"model":model.get_untracked(),"language":language.get_untracked(),
            "translate":translate.get_untracked(),"diarize":diarize.get_untracked(),
            "speakers":speakers.get_untracked().parse::<u8>().unwrap_or_default()});
        let current = move || {
            ui.generation.try_get_untracked() == Some(epoch)
                && pending.try_get_untracked().is_some()
        };
        spawn_local(async move {
            let response = request_stream(
                json!({"action":"transcribe_audio","options":options,"multiple":multiple,"recording":recording}),
                move |value| {
                    if current()
                        && !ui.speech_cancelled.get_untracked()
                        && let Ok(value) = serde_wasm_bindgen::from_value::<Value>(value)
                    {
                        if value["transcript"].is_object() {
                            result.set(value["transcript"].clone());
                        }
                        progress.set(value);
                    }
                },
            )
            .await;
            if !current() {
                return;
            }
            ui.busy.set(false);
            ui.speech_active.set(false);
            pending.set(false);
            if ui.speech_cancelled.get_untracked() {
                return;
            }
            match response {
                Ok(value) if value["queue"].is_array() => {
                    let entries = value["queue"].as_array().cloned().unwrap_or_default();
                    if let Some(first) = entries.first() {
                        result.set(first["transcript"].clone());
                        error.set(first["error"].as_str().unwrap_or_default().to_owned());
                    }
                    queue.set(entries);
                }
                Ok(value) if value["cancelled"] != true => result.set(value["transcript"].clone()),
                Ok(_) => {}
                Err(reason) => error.set(reason),
            }
        });
    };
    let record = move |_| {
        let epoch = ui.generation.get_untracked();
        if let Some(handle) = capture.get_value() {
            capture.set_value(None);
            recording.set(false);
            spawn_local(async move {
                let output = JsFuture::from(finish_capture(&handle, false)).await;
                if ui.generation.get_untracked() == epoch {
                    ui.busy.set(false);
                    match output {
                        Ok(data) => start(false, data.as_string()),
                        Err(reason) => error.set(microphone_error(&reason)),
                    }
                }
            });
        } else if !ui.busy.get_untracked() {
            ui.busy.set(true);
            error.set(String::new());
            let opening = begin_capture();
            spawn_local(async move {
                match JsFuture::from(opening).await {
                    Ok(handle) if ui.generation.get_untracked() == epoch => {
                        capture.set_value(Some(handle));
                        recording.set(true);
                    }
                    Ok(handle) => {
                        let _ = finish_capture(&handle, true);
                    }
                    Err(reason) if ui.generation.get_untracked() == epoch => {
                        ui.busy.set(false);
                        error.set(microphone_error(&reason));
                    }
                    Err(_) => {}
                }
            });
        }
    };
    let save = move |_| {
        if ui.busy.get_untracked() || saved.get_untracked() {
            return;
        }
        let data = result.get_untracked();
        let text = transcript_text(&display_snapshot());
        if text.is_empty() {
            return;
        }
        let markdown = data["segments"].as_array().is_some_and(|segments| {
            segments
                .iter()
                .any(|segment| segment["speaker"].is_string())
        });
        let workspace = ui.workspace();
        let generation = ui.generation.get_untracked();
        ui.busy.set(true);
        spawn_local(async move {
            let reply=request(json!({"action":"save_transcript","workspace":workspace,"text":text,"markdown":markdown})).await;
            if ui.generation.try_get_untracked() != Some(generation)
                || saved.try_get_untracked().is_none()
            {
                return;
            }
            ui.busy.set(false);
            match reply {
                Ok(value) => {
                    if let Some(documents) = value["documents"].as_array() {
                        ui.docs.set(documents.clone());
                    }
                    saved.set(true);
                    ui.message
                        .set(value["message"].as_str().unwrap_or_default().to_owned());
                }
                Err(reason) => error.set(reason),
            }
        });
    };
    view! {
        <section class="transcription">
            <header class="transcription__header"><h1>{move||if german(){"Transkription"}else{"Transcription"}}</h1></header>
            <div class="transcription__body">
                <div class="transcription__controls">
                    <label class="transcription__field">{move||if german(){"Sprache"}else{"Audio language"}}
                        <select disabled=move||ui.busy.get() prop:value=move||language.get() on:change=move|event|language.set(event_target_value(&event))>
                            <option value="auto">{move||if german(){"Automatisch"}else{"Automatic"}}</option>
                            {["en","de","fr","es","it","pt","nl","pl","ru","ja","zh","ko"].into_iter().zip(["English","Deutsch","Français","Español","Italiano","Português","Nederlands","Polski","Русский","日本語","中文","한국어"]).map(|(value,name)|view!{<option value=value>{name}</option>}).collect_view()}
                        </select>
                    </label>
                    <label class="transcription__field">{move||if german(){"Sprachmodell"}else{"Speech model"}}
                        <select disabled=move||ui.busy.get() prop:value=move||model.get() on:change=move|event|model.set(event_target_value(&event))>
                            <option value="tiny">"Tiny"</option><option value="base">"Base"</option><option value="small">"Small"</option><option value="medium">"Medium"</option>
                        </select>
                    </label>
                    <label><input type="checkbox" disabled=move||ui.busy.get() prop:checked=move||translate.get() on:change=move|_|translate.update(|v|*v= !*v)/>{move||if german(){"Ins Englische übersetzen"}else{"Translate to English"}}</label>
                    <label><input type="checkbox" disabled=move||ui.busy.get() prop:checked=move||diarize.get() on:change=move|_|diarize.update(|v|*v= !*v)/>{move||if german(){"Sprechende unterscheiden"}else{"Identify speakers"}}</label>
                    <Show when=move||diarize.get()>
                        <label class="transcription__field">{move||if german(){"Anzahl Sprechende (0 = automatisch)"}else{"Speaker count (0 = automatic)"}}
                            <input type="number" min="0" max="20" disabled=move||ui.busy.get() prop:value=move||speakers.get() on:input=move|event|speakers.set(event_target_value(&event))/>
                        </label>
                    </Show>
                    <button class="transcription__btn" disabled=move||ui.busy.get() on:click=move|_|start(false,None)>{move||if german(){"Audiodatei auswählen"}else{"Choose audio file"}}</button>
                    <button class="transcription__btn" disabled=move||ui.busy.get() on:click=move|_|start(true,None)>{move||if german(){"Audiodateien einreihen"}else{"Queue audio files"}}</button>
                    <button class="transcription__btn" disabled=move||ui.busy.get()&&!recording.get() on:click=record>
                        {move||match (german(),recording.get()){
                            (true,true)=>"Aufnahme beenden",(false,true)=>"Stop recording",
                            (true,false)=>"Aufnehmen",(false,false)=>"Record audio",
                        }}
                    </button>
                </div>
                <Show when=move||pending.get()>
                    <p role="status">{move||{
                        let stage=progress.get();
                        match (german(),stage["phase"].as_str()){
                            (true,Some("decoding"))=>"Audio wird vorbereitet…".into(),
                            (false,Some("decoding"))=>"Preparing audio…".into(),
                            (true,Some("transcribing"))=>format!("Transkription… {} %",stage["progress"]),
                            (false,Some("transcribing"))=>format!("Transcribing… {}%",stage["progress"]),
                            (true,Some("diarizing"))=>"Sprechende werden erkannt…".into(),
                            (false,Some("diarizing"))=>"Identifying speakers…".into(),
                            (true,_)=>"Audiodatei auswählen…".into(),
                            (false,_)=>"Choose an audio file…".into(),
                        }
                    }}</p>
                </Show>
                <Show when=move||!pending.get()&&ui.speech_cancelled.get()>
                    <p role="status">{move||match (german(),result.get().is_null()){
                        (true,false)=>"Transkription abgebrochen. Bereits erkannte Abschnitte bleiben erhalten.",
                        (false,false)=>"Transcription cancelled. Previously recognized segments are retained.",
                        (true,true)=>"Transkription abgebrochen.",
                        (false,true)=>"Transcription cancelled.",
                    }}</p>
                </Show>
                <Show when=move||queue.with(|items|!items.is_empty())>
                    <label class="transcription__field">{move||if german(){"Datei in Warteschlange"}else{"Queued recording"}}
                        <select disabled=move||ui.busy.get()
                            prop:value=move||selected.get().to_string()
                            on:change=move|event|{
                                let index=event_target_value(&event).parse::<usize>().unwrap_or_default();
                                if let Some(item)=queue.with(|items|items.get(index).cloned()){
                                    selected.set(index);
                                    names.set(BTreeMap::new());
                                    saved.set(false);
                                    result.set(item["transcript"].clone());
                                    error.set(item["error"].as_str().unwrap_or_default().to_owned());
                                }
                            }>
                            {move||queue.get().into_iter().enumerate().map(|(index,item)|view!{
                                <option value=index.to_string()>{item["name"].as_str().unwrap_or_default().to_owned()}</option>
                            }).collect_view()}
                        </select>
                    </label>
                </Show>
                <Show when=move||!error.get().is_empty()><p role="alert" class="transcription__error">{move||error.get()}</p></Show>
                <Show when=move||!result.get().is_null()>
                    <div class="transcription__result">
                        <Show when=move||result.get()["warning"].is_string()>
                            <p role="status">{move||format!("{} {}",if german(){"Sprechererkennung fehlgeschlagen."}else{"Speaker identification failed."},result.get()["warning"].as_str().unwrap_or_default())}</p>
                        </Show>
                        <Show when=move||result.get()["text"].as_str().is_some_and(|text| !text.is_empty()) fallback=move||view!{<p role="status">{if german(){"Keine Sprache erkannt."}else{"No speech detected."}}</p>}>
                            <div class="transcription__actions">
                                <button class="transcription__btn" disabled=move||ui.busy.get() on:click=move|_|ui.run(json!({"action":"copy_text","text":transcript_text(&display_snapshot())}))>{move||if german(){"Kopieren"}else{"Copy"}}</button>
                                {["txt","srt","vtt"].into_iter().map(|format|view!{<button class="transcription__btn" disabled=move||ui.busy.get() on:click=move|_|ui.run(json!({"action":"export_transcript","format":format,"segments":display_snapshot()}))>{format.to_ascii_uppercase()}</button>}).collect_view()}
                                <button class="transcription__btn" disabled=move||ui.busy.get()||saved.get()||ui.status.get()["workspace"].is_null() on:click=save>{move||match (german(),saved.get()){(true,true)=>"Gespeichert",(false,true)=>"Saved",(true,false)=>"In Bibliothek speichern",(false,false)=>"Save to library"}}</button>
                            </div>
                            {move||{
                                let originals = result.get()["segments"].as_array().into_iter().flatten()
                                    .filter_map(|segment|segment["speaker"].as_str().map(str::to_owned))
                                    .collect::<BTreeSet<_>>();
                                (!originals.is_empty()).then(||view!{
                                    <fieldset class="transcription__speaker-fieldset" disabled=move||ui.busy.get()>
                                        <legend>{move||if german(){"Sprechende benennen"}else{"Speaker names"}}</legend>
                                        <div class="transcription__speakers-edit">
                                            {originals.into_iter().map(|speaker|{
                                                let initial = speaker.clone();
                                                let key = speaker.clone();
                                                view!{
                                                    <input class="transcription__speaker-input" aria-label=speaker.clone()
                                                        placeholder=speaker.clone() maxlength="20"
                                                        prop:value=move||names.with(|map|map.get(&initial).cloned().unwrap_or_else(||initial.clone()))
                                                        on:input=move|event|{
                                                            names.update(|map| { map.insert(key.clone(),event_target_value(&event)); });
                                                            saved.set(false);
                                                        }/>
                                                }
                                            }).collect_view()}
                                        </div>
                                    </fieldset>
                                })
                            }}
                            <ol class="transcription__segments">
                                {move||display().into_iter().map(|segment|view!{
                                    <li><time>{format!("{:.1} s",segment["start"].as_f64().unwrap_or_default())}</time>
                                        <span><strong>{segment["speaker"].as_str().map(|speaker|format!("{speaker}: ")).unwrap_or_default()}</strong>
                                        {segment["text"].as_str().unwrap_or_default().to_owned()}</span></li>
                                }).collect_view()}
                            </ol>
                        </Show>
                    </div>
                </Show>
            </div>
        </section>
    }
}
