//! Saved retrieval selections belong to the encrypted vault. The renderer
//! can remember an already admitted file, but cannot supply a path.
use super::{DeviceId, Error, Live, Path, PathBuf, Result, Ticket, Value, json, model_profile, validate_on_demand_path};
use serde::Deserialize;
use std::sync::Arc;

pub(super) mod automatic;

pub(super) type Selection = (String, PathBuf);

#[derive(Default)]
pub(super) struct Sources {
    pub embedding: Option<Selection>,
    pub reranker: Option<Selection>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Role {
    Embedding,
    Reranker,
}

impl Role {
    fn key(self) -> &'static str {
        match self {
            Self::Embedding => "native.preparation.embedding",
            Self::Reranker => "native.preparation.reranker",
        }
    }

    fn current(self, live: &Live) -> Option<&Selection> {
        match self {
            Self::Embedding if live.embedder.is_some() => live.retrieval_sources.embedding.as_ref(),
            Self::Reranker if live.reranker.is_some() => live.retrieval_sources.reranker.as_ref(),
            _ => None,
        }
    }

    fn saved(self, kv: &Value) -> Option<Selection> {
        let value = &kv[self.key()];
        let profile = value["profile"].as_str()?;
        if !matches!((self, profile),
            (Self::Embedding, "bge" | "qwen_embedding") | (Self::Reranker, "reranker"))
        {
            return None;
        }
        let path = PathBuf::from(value["path"].as_str()?);
        path.is_absolute().then(|| (profile.to_owned(), path))
    }
}

pub(super) fn status(live: &Live) -> Value {
    let Some(vault) = &live.vault else { return Value::Null };
    let describe = |role: Role| {
        let current = role.current(live);
        let saved = role.saved(&vault.body["kv"]);
        json!({
            "saved":saved.as_ref().map(|(profile, _)| profile),
            "loaded":current.map(|(profile, _)| profile),
            "matches":saved.is_some() && saved.as_ref()==current
        })
    };
    json!({"embedding":describe(Role::Embedding),"reranker":describe(Role::Reranker)})
}

pub(super) fn remember(live: &mut Live, role: Role, enabled: bool, path: &Path, ticket: &Ticket) -> Result<()> {
    let target = match role { Role::Embedding => Target::Embedding, Role::Reranker => Target::Reranker };
    automatic::save(live, &[target], enabled, path, ticket)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Target { Embedding, Reranker, Generator }

impl Target {
    const ORDER: [Self; 3] = [Self::Embedding, Self::Reranker, Self::Generator];
    fn name(self) -> &'static str {
        match self {
            Self::Embedding => "embedding",
            Self::Reranker => "reranker",
            Self::Generator => "generator",
        }
    }
}

// Each failure is local to one role. Cancellation or lock retires the whole
// attempt, including the next role, even if the last operation also failed.
fn run(
    ticket: &Ticket,
    selections: [Option<Selection>; 3],
    mut load: impl FnMut(Target, Selection) -> Result<()>,
) -> Result<Vec<&'static str>> {
    let mut failures = Vec::new();
    for (role, selection) in Target::ORDER.into_iter().zip(selections) {
        ticket.check()?;
        let Some(selection) = selection else { continue };
        match load(role, selection) {
            Ok(()) => {}
            Err(Error::Revoked) => return Err(Error::Revoked),
            Err(_) => failures.push(role.name()),
        }
    }
    ticket.check()?;
    Ok(failures)
}

fn plan(
    kv: &Value,
    generator: Option<PathBuf>,
    preferred: loklm_core::provider_settings::OllamaPreferences,
    resident: [bool; 3],
    refinement_allowed: bool,
) -> [Option<Selection>; 3] {
    // A configured but currently unavailable external service is not consent
    // to switch to a local model. HTTP roles have no local preload.
    [
        Role::Embedding.saved(kv).filter(|_| !preferred.embedder && !resident[0]),
        Role::Reranker.saved(kv).filter(|_| !preferred.reranker && !resident[1] && refinement_allowed),
        generator.filter(|_| !preferred.llm && !resident[2]).map(|path| ("generator".to_owned(), path)),
    ]
}

// Electron ModelResidency releases other weights before a constrained load.
// This threshold controls residency only. The loader still does a fresh dry
// allocation budget check and may refuse the requested profile.
fn pressure(total: u64, free: u64, weights: u64) -> bool {
    const GIB: f64 = (1_u64 << 30) as f64;
    // ResourcePlanner rounds observations to one decimal GiB before comparing.
    let observed = |bytes: u64| (bytes as f64 / GIB * 10.0).round() / 10.0;
    observed(total) <= 6.0 || observed(free) < weights as f64 / GIB + 1.5
}

fn park(live: &mut Live, role: Target) -> bool {
    // Retain the already verified selections for demand loading.
    let mut changed = false;
    if role != Target::Generator { changed |= live.generator.take().is_some(); }
    if role != Target::Embedding { changed |= live.embedder.take().is_some(); }
    if role != Target::Reranker { changed |= live.reranker.take().is_some(); }
    changed
}

fn memory_error(error: &Error) -> bool {
    let message = error.to_string().to_ascii_lowercase();
    ["insufficient gpu memory", "gpu memory budget", "out of memory", "allocation failed"]
        .iter().any(|needle| message.contains(needle))
}

fn open(device: &loklm_inference::GpuDeviceInfo, selection: &Selection, ticket: &Ticket,
        mut verified: Option<loklm_inference::PendingGpuLoad>,
        mut release: impl FnMut() -> Result<bool>) -> Result<loklm_inference::Model> {
    validate_on_demand_path(&selection.1)?;
    let (kind, _, requested_layers) = model_profile(&selection.0)?;
    let weights = std::fs::metadata(&selection.1)?.len();
    let devices = loklm_inference::enumerate_gpu_devices(ticket)?;
    let gpu = devices.iter().find(|gpu| gpu.id() == device.id()
        && gpu.hardware_id() == device.hardware_id() && gpu.description() == device.description()
        && gpu.total_bytes() == device.total_bytes() && gpu.integrated() == device.integrated())
        .ok_or_else(|| Error::Invalid("Selected GPU is unavailable".into()))?;
    if pressure(gpu.total_bytes(), gpu.free_bytes(), weights) {
        release()?;
    }
    let load = || match verified.take() {
        Some(load) => load(),
        None => loklm_inference::Model::load_on_gpu(
            &selection.1, kind, loklm_inference::GpuLoadRequest { device: device.id(), requested_layers }, ticket,
        ),
    };
    retry_memory(load, release)
}

fn retry_memory<T>(mut load: impl FnMut() -> Result<T>, mut release: impl FnMut() -> Result<bool>) -> Result<T> {
    match load() {
        Err(error) if memory_error(&error) && release()? => load(),
        result => result,
    }
}

pub(super) fn foreground(live: &mut Live, device: DeviceId, role: Target, selection: Selection, ticket: &Ticket) -> Result<()> {
    let selected = live.gpu.devices.iter().find(|gpu| gpu.id() == device).cloned().ok_or(Error::Revoked)?;
    let model = open(&selected, &selection, ticket, None, || {
        ticket.check()?;
        Ok(park(live, role))
    })?;
    ticket.check()?;
    publish(live, role, selection, model);
    Ok(())
}

pub(super) fn restore(live: &mut Live, role: Target, ticket: &Ticket) -> Result<()> {
    let selection = match role {
        Target::Embedding if live.embedder.is_none() => live.retrieval_sources.embedding.as_ref(),
        Target::Reranker if live.reranker.is_none() => live.retrieval_sources.reranker.as_ref(),
        _ => None,
    };
    let Some(selection) = selection.cloned() else { return Ok(()) };
    let vault = live.vault.as_ref().ok_or(Error::Revoked)?;
    let preferences = vault.ollama_preferences()?;
    if (role == Target::Embedding && preferences.embedder)
        || (role == Target::Reranker && (preferences.reranker
            || !vault.desktop_settings()?.reranker_decision(false, live.gpu.selected_memory()).allows_bundled())) {
        return Ok(());
    }
    let device = live.gpu.load_device(live.gpu.revision, ticket.epoch(), live.workspace)?;
    foreground(live, device, role, selection, ticket)
}

fn publish(live: &mut Live, role: Target, (profile, path): Selection, model: loklm_inference::Model) {
    live.gpu.failures.retain(|name| *name != role.name());
    match role {
        Target::Embedding => {
            live.embedder = Some(Arc::new(model));
            live.retrieval_sources.embedding = Some((profile, path));
        }
        Target::Reranker => {
            live.reranker = Some(model);
            live.retrieval_sources.reranker = Some((profile, path));
        }
        Target::Generator => {
            live.generator = Some(Arc::new(model));
            live.generator_source = Some(path);
        }
    }
}

pub(super) fn load(live: &mut Live, device: DeviceId, ticket: &Ticket, path: &Path) -> Result<Vec<&'static str>> {
    let vault = live.vault.as_ref().ok_or(Error::Revoked)?;
    let refinement_allowed = vault.desktop_settings().is_ok_and(|settings|
        settings.reranker_decision(false, live.gpu.selected_memory()).allows_bundled()
    );
    let selections = plan(
        &vault.body["kv"], live.prepared_generator(), vault.ollama_preferences()?,
        [live.embedder.is_some(), live.reranker.is_some(), live.generator.is_some()],
        refinement_allowed,
    );
    let mut loaded = Vec::new();
    let failures = run(ticket, selections, |role, selection| {
        foreground(live, device, role, selection, ticket)?;
        loaded.push(role);
        Ok(())
    })?;
    if !loaded.is_empty() && !live.vault.as_ref().is_some_and(|v| v.loaded_from_backup) {
        automatic::save(live, &loaded, true, path, ticket)?;
    }
    Ok(failures)
}

#[cfg(test)]
mod tests {
    use super::*;
    use loklm_core::{provider_settings::OllamaPreferences, session::Sessions};

    #[test]
    fn memory_pressure_parks_others_without_inventing_a_hard_failure() {
        let gib = 1u64 << 30;
        let free = 5 * gib / 2;
        assert!(pressure(32 * gib, free, 2_740_937_888));
        assert!(!pressure(32 * gib, free, gib / 2));
        assert!(!pressure(32 * gib, free, gib));
        assert!(!pressure(32 * gib, free - 1, gib));
        assert!(pressure(32 * gib, free - gib / 10, gib));
        assert!(pressure(6 * gib, 6 * gib, gib));
        assert!(memory_error(&Error::Invalid("Insufficient GPU memory for the requested profile".into())));
        assert!(!memory_error(&Error::Invalid("Model checksum mismatch".into())));
    }

    #[test]
    fn memory_retry_requires_released_weights_and_never_repeats() {
        for (error, resident, expected_loads, expected_releases) in [
            ("Insufficient GPU memory", true, 2, 1),
            ("Insufficient GPU memory", false, 1, 1),
            ("Model checksum mismatch", true, 1, 0),
        ] {
            let mut loads = 0;
            let mut releases = 0;
            let result: Result<()> = retry_memory(|| {
                loads += 1;
                Err(Error::Invalid(error.into()))
            }, || {
                releases += 1;
                Ok(resident)
            });
            assert!(result.is_err());
            assert_eq!((loads, releases), (expected_loads, expected_releases));
        }
    }

    fn saved() -> (Value, Option<PathBuf>) {
        let dir = std::env::temp_dir();
        (json!({
            "native.preparation.embedding":{"profile":"qwen_embedding","path":dir.join("selected.gguf")},
            "native.preparation.reranker":{"profile":"reranker","path":dir.join("optional.gguf")},
        }), Some(dir.join("chat.gguf")))
    }

    #[test]
    fn preparation_missing_legacy_choices_or_mismatched_profiles_never_guess_files() {
        let legacy = json!({"native.generatorPath":"untouched"});
        assert_eq!(plan(&legacy, None, Default::default(), [false; 3], true), [None, None, None]);
        let (mut kv, _) = saved();
        kv[Role::Embedding.key()]["profile"] = json!("reranker");
        kv[Role::Reranker.key()]["path"] = json!("relative.gguf");
        assert!(Role::Embedding.saved(&kv).is_none());
        assert!(Role::Reranker.saved(&kv).is_none());
    }

    #[test]
    fn preparation_mixed_providers_and_policy_never_reload_resident_roles() {
        let (kv, chat) = saved();
        let external = OllamaPreferences { llm:true, embedder:true, reranker:false };
        let selected = plan(&kv, chat.clone(), external, [false; 3], true);
        assert_eq!(selected, [None, Role::Reranker.saved(&kv), None]);
        let selected = plan(&kv, chat.clone(), Default::default(), [true, false, false], false);
        assert_eq!(selected, [None, None, Some(("generator".into(), chat.unwrap()))]);
        let external = OllamaPreferences { reranker:true, ..Default::default() };
        let selected = plan(&kv, None, external, [false; 3], true);
        assert_eq!(selected[0].as_ref().unwrap().0, "qwen_embedding");
        assert!(selected[1].is_none());
    }

    #[test]
    fn preparation_failure_is_local_and_retry_keeps_successes() {
        let sessions = Sessions::default();
        sessions.publish(0).unwrap();
        let ticket = sessions.ticket().unwrap();
        let (kv, chat) = saved();
        let mut order = Vec::new();
        let failures = run(&ticket, plan(&kv, chat.clone(), Default::default(), [false; 3], true), |role, _| {
            order.push(role);
            if role == Target::Reranker { Err(Error::Invalid("synthetic".into())) } else { Ok(()) }
        }).unwrap();
        assert_eq!(order, [Target::Embedding, Target::Reranker, Target::Generator]);
        assert_eq!(failures, ["reranker"]);
        let retry = plan(&kv, chat, Default::default(), [true, false, true], true);
        assert_eq!(retry, [None, Role::Reranker.saved(&kv), None]);
    }

    #[test]
    fn preparation_cancel_and_lock_stop_before_the_next_role() {
        let (kv, chat) = saved();
        for lock in [false, true] {
            let sessions = Sessions::default();
            sessions.publish(0).unwrap();
            let ticket = sessions.ticket().unwrap();
            let mut seen = Vec::new();
            let result = run(&ticket, plan(&kv, chat.clone(), Default::default(), [false; 3], true), |role, _| {
                seen.push(role);
                if lock { sessions.revoke() } else { ticket.cancel() }
                Err(Error::Invalid("synthetic".into()))
            });
            assert!(matches!(result, Err(Error::Revoked)));
            assert_eq!(seen, [Target::Embedding]);
        }
    }
}
