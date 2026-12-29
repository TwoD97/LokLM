//! Automatic preparation uses interactive selections or a native setup receipt.
//! The encrypted vault owns the binding after initial device discovery.
use super::{Role, Selection, Target, plan, run};
use crate::Request;
use crate::{
    Error, Live, Path, Result, Runtime, Ticket, Value, gpu_backend_name, json, model_profile,
    validate_on_demand_path,
};
use loklm_inference::GpuDeviceInfo;
use std::sync::{Arc, Condvar, Mutex};

const AUTO: &str = "native.preparation.auto.v1";
const CHAT: &str = "native.generatorPath";

fn identity(device: &GpuDeviceInfo) -> Option<Value> {
    // CUDA reports the PCI bus address here. The registry name ("CUDA0")
    // changes on reordering. Never fall back to a name or ordinal.
    (!device.hardware_id().trim().is_empty()).then(|| {
        json!({
            "backend": gpu_backend_name(device.id().backend),
            "hardware": device.hardware_id(),
            "description": device.description(),
            "integrated": device.integrated(),
            "total": device.total_bytes(),
        })
    })
}

fn unique<T: Copy>(wanted: &Value, devices: impl Iterator<Item = (T, Option<Value>)>) -> Option<T> {
    if !wanted.is_object() {
        return None;
    }
    let mut matches = devices.filter(|(_, key)| key.as_ref() == Some(wanted));
    let first = matches.next()?.0;
    matches.next().is_none().then_some(first)
}

fn binding((profile, path): &Selection) -> Option<Value> {
    let (kind, _, _) = model_profile(profile).ok()?;
    // The loader hashes the guarded file against this exact pin on every load.
    Some(json!({"path": path.to_str()?, "profile": profile, "sha256": kind.sha()}))
}

fn update(
    kv: &mut Value,
    device: Option<&Value>,
    role: Target,
    selection: Option<Selection>,
) -> Result<()> {
    let key = match role {
        Target::Generator => CHAT,
        Target::Embedding => Role::Embedding.key(),
        Target::Reranker => Role::Reranker.key(),
    };
    let map = kv.as_object_mut().ok_or(Error::Authentication)?;
    map.remove(key);
    if let Some(obj) = map.get_mut(AUTO).and_then(Value::as_object_mut) {
        obj.remove(role.name());
        if obj.len() <= 1 {
            map.remove(AUTO);
        }
    }
    if let Some(selection) = selection {
        let file = binding(&selection)
            .ok_or_else(|| Error::Invalid("Invalid local model selection".into()))?;
        kv[key] = if role == Target::Generator {
            file["path"].clone()
        } else {
            json!({"profile": file["profile"], "path": file["path"]})
        };
        if let Some(device) = device {
            if kv[AUTO]["device"] != *device {
                kv[AUTO] = json!({"device":device});
            }
            kv[AUTO][role.name()] = file;
        }
    }
    Ok(())
}

fn preferences(kv: &Value) -> Result<Value> {
    let source = kv.as_object().ok_or(Error::Authentication)?;
    let mut result = json!({});
    for key in [CHAT, AUTO, Role::Embedding.key(), Role::Reranker.key()] {
        if let Some(value) = source.get(key) {
            result[key] = value.clone();
        }
    }
    Ok(result)
}

fn replace(kv: &mut Value, next: Value) -> Result<()> {
    let object = kv.as_object_mut().ok_or(Error::Authentication)?;
    for key in [CHAT, AUTO, Role::Embedding.key(), Role::Reranker.key()] {
        if let Some(value) = next.get(key) {
            object.insert(key.into(), value.clone());
        } else {
            object.remove(key);
        }
    }
    Ok(())
}

pub(crate) fn save(
    live: &mut Live,
    roles: &[Target],
    enabled: bool,
    path: &Path,
    ticket: &Ticket,
) -> Result<()> {
    ticket.check()?;
    let devices = &live.gpu.devices;
    let device = devices
        .iter()
        .find(|d| Some(d.id()) == live.gpu.selected)
        .and_then(identity)
        .filter(|key| unique(key, devices.iter().map(|d| (d.id(), identity(d)))).is_some());
    let vault = live.vault.as_ref().ok_or(Error::Revoked)?;
    let previous = preferences(&vault.body["kv"])?;
    let mut kv = previous.clone();
    for &role in roles {
        let selection = if enabled {
            let current = match role {
                Target::Generator => live
                    .generator_source
                    .clone()
                    .map(|p| ("generator".into(), p)),
                Target::Embedding => live.retrieval_sources.embedding.clone(),
                Target::Reranker => live.retrieval_sources.reranker.clone(),
            }
            .ok_or_else(|| Error::Invalid("Load the model before remembering it".into()))?;
            validate_on_demand_path(&current.1)?;
            Some(current)
        } else {
            None
        };
        update(&mut kv, device.as_ref(), role, selection)?;
    }
    let vault = live.vault.as_mut().ok_or(Error::Revoked)?;
    if kv == previous {
        return Ok(());
    }
    replace(&mut vault.body["kv"], kv)?;
    if let Err(error) = ticket.check().and_then(|_| vault.persist(path)) {
        replace(&mut vault.body["kv"], previous)?;
        return Err(error);
    }
    Ok(())
}

pub(crate) fn enabled(live: &Live) -> bool {
    live.vault
        .as_ref()
        .is_some_and(|v| v.body["kv"][AUTO]["device"].is_object())
}

struct Attempt {
    ticket: Ticket,
    interrupted: bool,
    foreground: usize,
}

#[derive(Default)]
pub(crate) struct Warmup {
    active: Mutex<Option<Attempt>>,
    idle: Condvar,
    // Only the background task and lock/quit wait on this mutex.
    drain: Mutex<()>,
}

// A request may return early or fail. Its last guard always wakes the worker,
// including Quiz generation, which releases Live while running inference.
pub(crate) struct Foreground<'a> {
    warmup: &'a Warmup,
    epoch: u64,
}

impl Drop for Foreground<'_> {
    fn drop(&mut self) {
        if let Ok(mut active) = self.warmup.active.lock()
            && let Some(job) = active.as_mut()
            && job.ticket.epoch() == self.epoch
        {
            job.foreground -= 1;
            if job.foreground == 0 {
                self.warmup.idle.notify_one();
            }
        }
    }
}

impl Warmup {
    // Cancel is terminal. A subsequent foreground request cannot re-arm it.
    pub(crate) fn cancel(&self) {
        if let Ok(mut active) = self.active.lock()
            && let Some(job) = active.as_mut()
        {
            job.interrupted = false;
            job.ticket.cancel();
            self.idle.notify_one();
        }
    }

    pub(crate) fn before(&self, request: &Request) -> Option<Foreground<'_>> {
        match request {
            Request::Ask { .. }
            | Request::WriteText { .. }
            | Request::SummarizeDocument { .. }
            | Request::TranslateText { .. }
            | Request::Index { .. }
            | Request::Backfill { .. }
            | Request::SaveSettings { .. }
            | Request::SelectWorkspace { .. }
            | Request::CreateWorkspace { .. }
            | Request::DeleteWorkspace { .. }
            | Request::SaveTranslation { .. } => self.interrupt(),
            Request::RememberRetrievalModel { .. }
            | Request::LoadModel { .. }
            | Request::SetGeneratorOnDemand { .. }
            | Request::UnloadModels
            | Request::DiscoverGpu { .. }
            | Request::SelectGpu { .. }
            | Request::SaveOllamaLlm { .. }
            | Request::SaveOllamaReranker { .. }
            | Request::SaveOllamaEndpoint { .. }
            | Request::PickOllamaModel { .. }
            | Request::SaveOllamaEmbedder { .. }
            | Request::SwitchAllProviders { .. } => {
                self.cancel();
                None
            }
            _ => None,
        }
    }

    pub(crate) fn interrupt(&self) -> Option<Foreground<'_>> {
        let mut active = self.active.lock().ok()?;
        let job = active.as_mut()?;
        if !job.interrupted && job.ticket.check().is_err() {
            return None;
        }
        job.interrupted = true;
        job.foreground += 1;
        job.ticket.cancel();
        Some(Foreground {
            warmup: self,
            epoch: job.ticket.epoch(),
        })
    }

    pub(crate) fn stop(&self) {
        self.cancel();
        drop(self.drain.lock());
    }

    fn register(&self, ticket: Ticket) -> bool {
        let Ok(mut active) = self.active.lock() else {
            return false;
        };
        if ticket.check().is_err() {
            return false;
        }
        *active = Some(Attempt {
            ticket,
            interrupted: false,
            foreground: 0,
        });
        true
    }

    pub(crate) fn start(runtime: Arc<Runtime>, epoch: u64) -> bool {
        let Ok(ticket) = runtime.sessions.ticket() else {
            return false;
        };
        if ticket.epoch() != epoch {
            return false;
        }
        {
            let Ok(mut live) = runtime.live.lock() else {
                return false;
            };
            let setup = pending_setup(&live, &runtime.root).is_some();
            if (!enabled(&live) && !setup)
                || live.gpu.epoch.is_some()
                || !runtime.warmup.register(ticket)
            {
                return false;
            }
            live.gpu.warming = true;
        }
        tauri::async_runtime::spawn_blocking(move || {
            runtime
                .warmup
                .drive(&runtime, epoch, |ticket| prepare(&runtime, ticket));
        });
        true
    }

    fn drive(
        &self,
        runtime: &Runtime,
        epoch: u64,
        mut load: impl FnMut(&Ticket) -> Result<Vec<&'static str>>,
    ) {
        let Ok(_guard) = self.drain.lock() else {
            return;
        };
        loop {
            let ticket = {
                let Ok(active) = self.active.lock() else {
                    return;
                };
                let Ok(mut active) = self.idle.wait_while(active, |slot| {
                    slot.as_ref().is_some_and(|job| {
                        job.ticket.epoch() == epoch && job.interrupted && job.foreground != 0
                    })
                }) else {
                    return;
                };
                let Some(job) = active.as_mut() else { return };
                if job.ticket.epoch() != epoch {
                    return;
                }
                if job.interrupted {
                    let Ok(next) = runtime.sessions.ticket() else {
                        return;
                    };
                    if next.epoch() != epoch {
                        return;
                    }
                    job.ticket = next;
                    job.interrupted = false;
                }
                job.ticket.clone()
            };
            let result = ticket.check().and_then(|_| load(&ticket));
            // Decide whether to replan and publish completion under the same
            // locks as foreground admission. No temporary "done" between runs.
            let Ok(mut live) = runtime.live.lock() else {
                return;
            };
            let Ok(mut active) = self.active.lock() else {
                return;
            };
            if runtime.sessions.epoch() != epoch {
                return;
            }
            if active.as_ref().is_some_and(|job| job.interrupted) {
                continue;
            }
            active.take();
            live.gpu.warming = false;
            if let Ok(failures) = result
                && ticket.check().is_ok()
            {
                live.gpu.failures = failures;
            }
            return;
        }
    }
}

// A foreground question may arrive before the first discovery publishes.
// It needs the same explicitly bound device, never the first device by index.
fn select(
    live: &mut Live,
    devices: Vec<GpuDeviceInfo>,
    ticket: &Ticket,
) -> Result<Option<crate::DeviceId>> {
    ticket.check()?;
    let vault = live.vault.as_ref().ok_or(Error::Revoked)?;
    let saved = &vault.body["kv"][AUTO];
    let selected = unique(
        &saved["device"],
        devices.iter().map(|d| (d.id(), identity(d))),
    );
    if live.gpu.selected.is_some() && live.gpu.selected != selected {
        return Err(Error::Revoked);
    }
    live.gpu.devices = devices;
    live.gpu.epoch = Some(ticket.epoch());
    live.gpu.workspace = live.workspace;
    if let Some(device) = selected
        && live.gpu.selected != selected
    {
        live.gpu.commit_selection(device)?;
    }
    Ok(selected)
}

pub(crate) fn discover_for_chat(live: &mut Live, ticket: &Ticket) -> Result<()> {
    if !live.gpu.warming || live.gpu.epoch.is_some() {
        return Ok(());
    }
    let vault = live.vault.as_ref().ok_or(Error::Revoked)?;
    let choice = live
        .prepared_generator()
        .map(|p| ("generator".to_owned(), p));
    if approved(&vault.body["kv"][AUTO], Target::Generator, choice.as_ref()) {
        select(
            live,
            loklm_inference::enumerate_gpu_devices(ticket)?,
            ticket,
        )?;
    }
    Ok(())
}

// Only bootstrap an unconfigured vault. A later Forget must remain sticky.
fn pending_setup(live: &Live, root: &Path) -> Option<Value> {
    let vault = live.vault.as_ref()?;
    let kv = &vault.body["kv"];
    if vault.loaded_from_backup
        || kv.get("native.setup.applied").is_some()
        || !preferences(kv).ok()?.as_object()?.is_empty()
    {
        return None;
    }
    let receipt = crate::onboarding::receipt(root)?;
    let paths = receipt["paths"].as_array()?;
    (1..=3).contains(&paths.len()).then_some(receipt)
}

fn setup_catalog() -> [Value; 3] {
    serde_json::from_str(include_str!("../../../setup-models.json")).unwrap()
}

fn apply_setup(kv: &mut Value, setup: &Value, device: &Value) -> Result<bool> {
    let mut bound = false;
    for (role, spec) in [Target::Generator, Target::Embedding, Target::Reranker]
        .into_iter().zip(setup_catalog())
    {
        let profile = spec["profile"].as_str().ok_or(Error::Revoked)?;
        let (kind, filename, _) = model_profile(profile)?;
        if spec["filename"] != filename || spec["sha256"] != kind.sha() {
            return Err(Error::Revoked);
        }
        let path = setup["paths"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| p.as_str().map(Path::new))
            .find(|p| {
                p.file_name().is_some_and(|name| name == filename)
                    && validate_on_demand_path(p).is_ok()
                    && p.is_file()
            });
        if let Some(path) = path {
            update(kv, Some(device), role, Some((profile.into(), path.into())))?;
            bound = true;
        }
    }
    Ok(bound)
}

fn bind_setup(
    runtime: &Runtime,
    live: &mut Live,
    devices: &[GpuDeviceInfo],
    ticket: &Ticket,
) -> Result<bool> {
    let Some(setup) = pending_setup(live, &runtime.root) else {
        return Ok(true);
    };
    // Stable unique hardware identity is required by the normal warmup path.
    // The engine still independently verifies the GGUF pin, memory and device.
    let candidate = devices
        .iter()
        .filter(|d| d.free_bytes() > 0)
        .filter_map(|d| Some((d, identity(d)?)))
        .filter(|(_, key)| unique(key, devices.iter().map(|d| (d.id(), identity(d)))).is_some())
        .max_by_key(|(d, _)| (d.free_bytes(), !d.integrated()));
    let Some((_, device)) = candidate else {
        return Ok(false);
    };
    let vault = live.vault.as_mut().ok_or(Error::Revoked)?;
    let mut kv = vault.body["kv"].clone();
    if apply_setup(&mut kv, &setup, &device)? {
        ticket.check()?;
        kv["native.setup.applied"] = json!(true);
        let previous = std::mem::replace(&mut vault.body["kv"], kv);
        if let Err(e) = vault.persist(&runtime.root.join("loklm.vault")) {
            vault.body["kv"] = previous;
            return Err(e);
        }
    }
    Ok(true)
}

fn prepare(runtime: &Runtime, ticket: &Ticket) -> Result<Vec<&'static str>> {
    ticket.check()?;
    let devices = match loklm_inference::enumerate_gpu_devices(ticket) {
        Ok(devices) => devices,
        Err(_) => {
            ticket.check()?;
            return Ok(vec!["gpu"]);
        }
    };
    let (device, selections, chat_loaded) = {
        let mut live = runtime.live.lock().map_err(|_| Error::Revoked)?;
        ticket.check()?;
        if !bind_setup(runtime, &mut live, &devices, ticket)? {
            return Ok(vec!["gpu"]);
        }
        let Some(device) = select(&mut live, devices, ticket)? else {
            return Ok(vec!["gpu"]);
        };
        let vault = live.vault.as_ref().ok_or(Error::Revoked)?;
        let kv = &vault.body["kv"];
        let saved = &kv[AUTO];
        let devices = &live.gpu.devices;
        let selected = devices
            .iter()
            .find(|d| d.id() == device)
            .cloned()
            .ok_or(Error::Revoked)?;
        let memory = Some(selected.total_bytes());
        let allowed = vault
            .desktop_settings()?
            .reranker_decision(false, memory)
            .allows_bundled();
        let mut selections = plan(
            kv,
            live.prepared_generator(),
            vault.ollama_preferences()?,
            // Include Chat in the plan even if already loaded. A constrained
            // retrieval load may park it before the last step.
            [
                live.retrieval_sources.embedding.is_some(),
                live.retrieval_sources.reranker.is_some(),
                false,
            ],
            allowed,
        );
        for (role, choice) in Target::ORDER.into_iter().zip(&mut selections) {
            if !approved(saved, role, choice.as_ref()) {
                *choice = None;
            }
        }
        (selected, selections, live.generator.is_some())
    };
    // Never hold Live across filesystem checks, hashing or native allocations.
    // Qwen is the largest file. Verify it while the retrieval models load,
    // but admit it to the GPU only on its normal turn. A scoped thread cannot
    // survive cancellation or lock. If spawning fails, verify inline as usual.
    std::thread::scope(|scope| {
        let mut pending = selections[2]
            .clone()
            .filter(|_| !chat_loaded && selections[..2].iter().any(Option::is_some))
            .and_then(|(profile, path)| {
                let device = device.id();
                std::thread::Builder::new()
                    .spawn_scoped(scope, move || {
                        validate_on_demand_path(&path)?;
                        let (kind, _, requested_layers) = model_profile(&profile)?;
                        loklm_inference::Model::prepare_on_gpu(
                            &path,
                            kind,
                            loklm_inference::GpuLoadRequest {
                                device,
                                requested_layers,
                            },
                            ticket,
                        )
                    })
                    .ok()
            });
        run(ticket, selections, |role, selection| {
            if role == Target::Generator
                && runtime
                    .live
                    .lock()
                    .map_err(|_| Error::Revoked)?
                    .generator
                    .is_some()
            {
                return Ok(());
            }
            let verified = if role == Target::Generator {
                match pending.take() {
                    Some(task) => Some(task.join().map_err(|_| Error::Revoked)??),
                    None => None,
                }
            } else {
                None
            };
            let model = super::open(&device, &selection, ticket, verified, || {
                let mut live = runtime.live.lock().map_err(|_| Error::Revoked)?;
                ticket.check()?;
                Ok(super::park(&mut live, role))
            })?;
            let mut live = runtime.live.lock().map_err(|_| Error::Revoked)?;
            ticket.check()?;
            super::publish(&mut live, role, selection, model);
            Ok(())
        })
    })
}

fn approved(saved: &Value, role: Target, choice: Option<&Selection>) -> bool {
    choice
        .and_then(binding)
        .is_some_and(|file| saved[role.name()] == file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use loklm_core::session::Sessions;

    #[test]
    fn wizard_catalog_matches_native_profiles_and_download_pins() {
        use loklm_core::models::{EMBEDDING_DIM, Embedder, fingerprint};
        let published: Value = serde_json::from_str(include_str!(
            "../../../../installer-wizard/model-manifest.json"
        )).unwrap();
        let (search, _, _) = model_profile("bge").unwrap();
        assert!(matches!(search, loklm_inference::ModelKind::BgeM3));
        assert_eq!(
            fingerprint(search.sha(), EMBEDDING_DIM, Embedder::BgeM3, false).unwrap(),
            "94d064024bde1dea8666d9b09f6d2fd3577996f472b32d2b00fbcdd82c94a2fe"
        );
        for (i, model) in setup_catalog().iter().enumerate() {
            let profile = ["generator", "bge", "reranker"][i];
            let (kind, file, _) = model_profile(profile).unwrap();
            assert_eq!(model["profile"], profile);
            assert_eq!(model["filename"], file);
            assert_eq!(model["sha256"], kind.sha());
            for key in ["role", "filename", "url", "sizeBytes"] {
                assert_eq!(model[key], published["tiers"]["lite"]["models"][i][key]);
            }
        }
    }

    #[test]
    fn setup_binds_the_three_known_roles_to_the_engine_pins() {
        let d = tempfile::tempdir().unwrap();
        let device = json!({"hardware":"synthetic"});
        let mut kv = json!({"other":"preserve"});
        let mut paths = Vec::new();
        for profile in ["generator", "bge", "reranker"] {
            let path = d.path().join(model_profile(profile).unwrap().1);
            // Exercise the handoff only. The loader will reject synthetic content.
            std::fs::write(&path, b"synthetic").unwrap();
            paths.push(path);
        }
        paths.reverse();
        assert!(apply_setup(&mut kv, &json!({"paths":paths}), &device).unwrap());
        assert_eq!(kv["other"], "preserve");
        assert_eq!(kv[AUTO]["device"], device);
        assert!(approved(
            &kv[AUTO],
            Target::Embedding,
            Role::Embedding.saved(&kv).as_ref()
        ));
        assert!(approved(
            &kv[AUTO],
            Target::Reranker,
            Role::Reranker.saved(&kv).as_ref()
        ));
        assert!(approved(
            &kv[AUTO],
            Target::Generator,
            Some(&("generator".into(), paths[2].clone()))
        ));
        assert_eq!(kv[CHAT], json!(paths[2]));
        assert!(!apply_setup(&mut json!({}), &json!({"paths":["missing.gguf"]}), &device).unwrap());
    }

    #[test]
    fn setup_without_a_device_preserves_the_receipt_and_never_uses_cpu() {
        let d = tempfile::tempdir().unwrap();
        let runtime = Runtime::new(d.path().join("preview-vault"));
        runtime.sessions.publish(0).unwrap();
        let ticket = runtime.sessions.ticket().unwrap();
        let mut live = runtime.live.lock().unwrap();
        live.vault = Some(
            crate::Vault::register("Demo", b"Example-123", "en")
                .unwrap()
                .0,
        );
        let receipt = d.path().join("setup.json");
        std::fs::write(&receipt, br#"{"version":1,"paths":["demo.gguf"]}"#).unwrap();
        assert!(pending_setup(&live, &runtime.root).is_some());
        assert!(!bind_setup(&runtime, &mut live, &[], &ticket).unwrap());
        assert!(live.gpu.selected.is_none());
        assert!(!enabled(&live));
        assert!(receipt.is_file());
        assert!(pending_setup(&live, &runtime.root).is_some());
        live.vault.as_mut().unwrap().body["kv"]["native.setup.applied"] = json!(true);
        assert!(pending_setup(&live, &runtime.root).is_none());
    }

    #[test]
    fn reorder_rebinds_only_a_unique_stable_identity() {
        let key = json!({"hardware":"0000:01:00.0","description":"Example GPU"});
        let other = json!({"hardware":"0000:02:00.0","description":"Example GPU"});
        let select = |keys: Vec<Option<Value>>| unique(&key, keys.into_iter().enumerate());
        assert_eq!(
            select(vec![Some(other.clone()), Some(key.clone())]),
            Some(1)
        );
        assert_eq!(select(vec![Some(other), None]), None);
        assert_eq!(select(vec![Some(key.clone()), Some(key.clone())]), None);
        assert_eq!(select(vec![]), None);
    }

    #[test]
    fn legacy_paths_are_never_silently_bound_and_changes_require_a_new_load() {
        let device = json!({"hardware":"a"});
        let file = ("bge".into(), std::env::temp_dir().join("selected.gguf"));
        let mut kv = json!({"native.generatorPath":"untouched","other":{"preserve":true}});
        let original = kv.clone();
        let before = preferences(&kv).unwrap();
        assert!(!approved(&kv[AUTO], Target::Embedding, Some(&file)));
        update(
            &mut kv,
            Some(&device),
            Target::Embedding,
            Some(file.clone()),
        )
        .unwrap();
        let restart: Value = serde_json::from_slice(&serde_json::to_vec(&kv).unwrap()).unwrap();
        assert!(approved(
            &restart[AUTO],
            Target::Embedding,
            Role::Embedding.saved(&restart).as_ref()
        ));
        assert!(!approved(&restart[AUTO], Target::Generator, Some(&file)));
        let replacement = ("bge".into(), file.1.with_file_name("new.gguf"));
        assert!(!approved(
            &restart[AUTO],
            Target::Embedding,
            Some(&replacement)
        ));
        kv[AUTO]["embedding"]["sha256"] = json!("old pin");
        assert!(!approved(&kv[AUTO], Target::Embedding, Some(&file)));
        replace(&mut kv, before).unwrap();
        assert_eq!(kv, original);
    }

    #[test]
    fn forgetting_one_role_preserves_others_and_reselection_never_moves_unloaded_roles() {
        let mut kv = json!({});
        let d = json!({"hardware":"one"});
        let dir = std::env::temp_dir();
        let chat = ("generator".into(), dir.join("chat.gguf"));
        let embed = ("bge".into(), dir.join("embed.gguf"));
        update(&mut kv, Some(&d), Target::Generator, Some(chat.clone())).unwrap();
        update(&mut kv, Some(&d), Target::Embedding, Some(embed.clone())).unwrap();
        update(&mut kv, None, Target::Embedding, None).unwrap();
        assert!(approved(&kv[AUTO], Target::Generator, Some(&chat)));
        assert!(Role::Embedding.saved(&kv).is_none());
        update(
            &mut kv,
            Some(&json!({"hardware":"two"})),
            Target::Embedding,
            Some(embed),
        )
        .unwrap();
        assert!(!approved(&kv[AUTO], Target::Generator, Some(&chat)));
        assert_eq!(kv[CHAT], json!(chat.1));
        update(&mut kv, None, Target::Embedding, None).unwrap();
        assert!(kv.get(AUTO).is_none());
    }

    #[test]
    fn encrypted_restart_preserves_only_the_approved_binding() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("loklm.vault");
        let password = b"Warmup-test-account-42!";
        let (mut vault, _) = crate::Vault::register("Synthetic", password, "en").unwrap();
        assert!(vault.body["kv"].get(AUTO).is_none());
        let file = ("bge".into(), dir.path().join("synthetic-selection.gguf"));
        let device = json!({"hardware":"synthetic-pci-bus"});
        update(
            &mut vault.body["kv"],
            Some(&device),
            Target::Embedding,
            Some(file.clone()),
        )
        .unwrap();
        vault.persist(&path).unwrap();
        drop(vault);
        let bytes = std::fs::read(&path).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("synthetic-selection"));
        let reopened = crate::Vault::open(&path, password).unwrap();
        let kv = &reopened.body["kv"];
        assert_eq!(kv[AUTO]["device"], device);
        assert!(approved(
            &kv[AUTO],
            Target::Embedding,
            Role::Embedding.saved(kv).as_ref()
        ));
        assert!(!approved(&kv[AUTO], Target::Reranker, Some(&file)));
    }

    fn interrupted_request_resumes(request: Request) {
        let runtime = Runtime::new(std::env::temp_dir());
        runtime.sessions.publish(0).unwrap();
        let warmup = &runtime.warmup;
        assert!(warmup.register(runtime.sessions.ticket().unwrap()));
        runtime.live.lock().unwrap().gpu.warming = true;
        let mut attempts = 0;
        warmup.drive(&runtime, 0, |ticket| {
            ticket.check()?;
            attempts += 1;
            let mut live = runtime.live.lock().unwrap();
            assert!(live.gpu.warming);
            if attempts == 1 {
                let _guard = warmup.before(&request).expect("foreground priority");
                if let Request::SelectWorkspace { id } = &request {
                    live.retire_gpu()?;
                    live.workspace = Some(*id);
                }
                assert!(ticket.check().is_err());
                return Err(Error::Revoked);
            }
            if let Request::SelectWorkspace { id } = &request {
                assert_eq!(live.workspace, Some(*id));
            }
            Ok(vec!["reranker"])
        });
        let live = runtime.live.lock().unwrap();
        assert_eq!(attempts, 2);
        assert!(!live.gpu.warming);
        assert_eq!(live.gpu.failures, ["reranker"]);
    }

    #[test]
    fn question_yields_then_preparation_resumes() {
        let request = serde_json::from_value(json!({"action":"ask","workspace":1,
            "query":"Synthetic question","stream":"__CHANNEL__:1"}))
        .unwrap();
        interrupted_request_resumes(request);
    }

    #[test]
    fn workspace_switch_replans_after_device_retirement() {
        interrupted_request_resumes(Request::SelectWorkspace { id: 2 });
    }

    #[test]
    fn settings_save_resumes_with_current_policy() {
        interrupted_request_resumes(Request::SaveSettings {
            settings: Default::default(),
        });
    }

    #[test]
    fn a_workspace_change_keeps_the_gpu_selection_and_retires_old_requests() {
        let mut gpu = crate::GpuSession {
            warming: false,
            failures: vec!["reranker"],
            revision: 4,
            epoch: Some(0),
            workspace: Some(1),
            devices: Vec::new(),
            selected: None,
        };
        gpu.rebind(Some(1)).unwrap();
        assert_eq!(gpu.revision, 4);
        gpu.rebind(Some(2)).unwrap();
        assert!(gpu.validate(4, 0, Some(1)).is_err());
        gpu.validate(5, 0, Some(2)).unwrap();
        assert_eq!(gpu.failures, ["reranker"]);
    }

    #[test]
    fn explicit_cancel_during_foreground_prevents_retry() {
        let runtime = Runtime::new(std::env::temp_dir());
        runtime.sessions.publish(0).unwrap();
        let warmup = &runtime.warmup;
        assert!(warmup.register(runtime.sessions.ticket().unwrap()));
        let mut attempts = 0;
        warmup.drive(&runtime, 0, |_| {
            attempts += 1;
            let _guard = warmup.interrupt().unwrap();
            warmup.cancel();
            assert!(warmup.interrupt().is_none());
            Err(Error::Revoked)
        });
        assert_eq!(attempts, 1);
    }

    #[test]
    fn yielding_cancels_only_background_and_lock_retires_both() {
        let session = Sessions::default();
        session.publish(0).unwrap();
        let foreground = session.ticket().unwrap();
        let background = session.ticket().unwrap();
        let job = Warmup::default();
        assert!(job.register(background.clone()));
        job.cancel();
        assert!(background.check().is_err());
        foreground.check().unwrap();
        session.revoke();
        job.stop();
        assert!(foreground.check().is_err());
        session.publish(session.epoch()).unwrap();
        assert!(background.check().is_err());
    }
}
