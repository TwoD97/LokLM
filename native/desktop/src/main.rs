#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod answers;
mod clipboard;
mod document_revisions;
mod embedding_provider;
mod folder_sync;
mod generation_provider;
mod ocr;
mod ollama_http;
mod ollama_stream;
mod provider_diagnostics;
mod provider_endpoint;
mod reranking_provider;
mod speech;
mod quiz;
use loklm_core::{
    Error, Result,
    provider_settings::OllamaEmbeddingSelection,
    session::{Sessions, Ticket},
    store::{DocumentRevision, LibrarySort, RevisionInput, RevisionMode, RevisionOutcome, Store},
    vault::Vault,
};
use loklm_inference::gpu_policy::{DeviceId, GpuBackend};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};
use tauri::{Manager, State};
use tauri_plugin_dialog::DialogExt;
use zeroize::Zeroizing;

#[derive(Default)]
struct GpuSession {
    revision: u64,
    epoch: Option<u64>,
    workspace: Option<u64>,
    devices: Vec<loklm_inference::GpuDeviceInfo>,
    selected: Option<DeviceId>,
}
impl GpuSession {
    fn retire(&mut self) -> Result<()> {
        self.epoch = None;
        self.workspace = None;
        self.devices.clear();
        self.selected = None;
        self.revision = self.revision.checked_add(1).ok_or_else(|| {
            Error::Invalid("GPU discovery revision exhausted; restart the app".into())
        })?;
        Ok(())
    }
    fn validate(&self, revision: u64, epoch: u64, workspace: Option<u64>) -> Result<()> {
        if self.revision != revision || self.epoch != Some(epoch) || self.workspace != workspace {
            return Err(Error::Invalid(
                "GPU list changed; find and select a GPU again".into(),
            ));
        }
        Ok(())
    }
    fn load_device(&self, revision: u64, epoch: u64, workspace: Option<u64>) -> Result<DeviceId> {
        self.validate(revision, epoch, workspace)?;
        let selected = self
            .selected
            .ok_or_else(|| Error::Invalid("Select a GPU first".into()))?;
        validate_gpu_member(self.devices.iter().map(|d| d.id()), selected)?;
        Ok(selected)
    }
    fn commit_selection(&mut self, selected: DeviceId) -> Result<()> {
        self.revision = self.revision.checked_add(1).ok_or_else(|| {
            Error::Invalid("GPU discovery revision exhausted; restart the app".into())
        })?;
        self.selected = Some(selected);
        Ok(())
    }
}
fn validate_gpu_member(devices: impl Iterator<Item = DeviceId>, selected: DeviceId) -> Result<()> {
    if devices.filter(|id| *id == selected).count() != 1 {
        return Err(Error::Invalid(
            "Selected GPU is not in the current device list".into(),
        ));
    }
    Ok(())
}

fn validate_on_demand_path(path: &Path) -> Result<()> {
    use std::path::Component;

    let invalid = || Error::Invalid("Choose a local model file without links for on-demand use".into());
    if !path.is_absolute() || path.components().any(|part| matches!(part, Component::ParentDir)) {
        return Err(invalid());
    }
    #[cfg(windows)]
    {
        use std::{os::windows::fs::MetadataExt, path::Prefix};
        let Some(Component::Prefix(prefix)) = path.components().next() else {
            return Err(invalid());
        };
        if !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)) {
            return Err(invalid());
        }
        for ancestor in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
            // A bare drive prefix is not an absolute path on Windows.
            if ancestor.is_absolute()
                && std::fs::symlink_metadata(ancestor)?.file_attributes() & 0x400 != 0
            {
                return Err(invalid());
            }
        }
    }
    #[cfg(not(windows))]
    for ancestor in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
        if std::fs::symlink_metadata(ancestor)?.is_symlink() {
            return Err(invalid());
        }
    }
    Ok(())
}
fn gpu_backend(name: &str) -> Result<GpuBackend> {
    match name {
        "cuda" => Ok(GpuBackend::Cuda),
        "vulkan" => Ok(GpuBackend::Vulkan),
        _ => Err(Error::Invalid("Unsupported GPU backend".into())),
    }
}
fn gpu_backend_name(backend: GpuBackend) -> &'static str {
    match backend {
        GpuBackend::Cuda => "cuda",
        GpuBackend::Vulkan => "vulkan",
    }
}
fn model_profile(name: &str) -> Result<(loklm_inference::ModelKind, &'static str, u32)> {
    use loklm_inference::ModelKind;
    // Pinned GGUF block counts plus output slot. Loader independently verifies
    // digest and dry native layer limits; no user layer setting or silent retry.
    match name {
        "generator" => Ok((ModelKind::Qwen4B, "Qwen3.5-4B-Q4_K_M.gguf", 33)),
        "bge" => Ok((ModelKind::BgeM3, "bge-m3-Q4_K_M.gguf", 25)),
        "qwen_embedding" => Ok((
            ModelKind::Qwen3Embedding,
            "Qwen3-Embedding-0.6B-Q8_0.gguf",
            29,
        )),
        "reranker" => Ok((ModelKind::BgeReranker, "bge-reranker-v2-m3-Q4_K_M.gguf", 25)),
        _ => Err(Error::Invalid("Unknown model profile".into())),
    }
}

struct Live {
    vault: Option<Vault>,
    store: Option<Store>,
    workspace: Option<u64>,
    conversation: Option<i64>,
    last_activity: Instant,
    sync_fingerprint: Option<[u8; 32]>,
    failures: Vec<Instant>,
    generator: Option<Arc<loklm_inference::Model>>,
    generator_source: Option<PathBuf>,
    embedder: Option<loklm_inference::Model>,
    reranker: Option<loklm_inference::Model>,
    gpu: GpuSession,
    /// Language and codebase prompt mode the last chat turn left on the shared
    /// generation session, as the original `LlamaService` held them. `None`
    /// until the first turn after unlock; lock clears it with the vault.
    session_prompt: Option<(loklm_core::qa::Language, bool)>,
}
impl Live {
    fn unload_models(&mut self) {
        self.generator = None;
        self.generator_source = None;
        self.embedder = None;
        self.reranker = None;
    }
    fn prepared_generator(&self) -> Option<PathBuf> {
        self.vault.as_ref()?.body["kv"]["native.generatorPath"]
            .as_str()
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    }

    fn generation_model(&mut self, ticket: &Ticket) -> Result<Option<generation_provider::Generator>> {
        let vault = self.vault.as_ref().ok_or(Error::Revoked)?;
        if let Some(model) = vault.ollama_llm_model()? {
            let generator = generation_provider::OllamaGenerator::new(&vault.provider_settings()?, &model)?;
            return Ok(Some(generation_provider::Generator::Ollama(Arc::new(generator))));
        }
        self.bundled_generation(ticket)
    }

    fn generate_utility<T>(
        &mut self,
        model: &generation_provider::Generator,
        ticket: &Ticket,
        generate: impl Fn(&generation_provider::Generator) -> Result<T>,
    ) -> Result<(T, &'static str)> {
        match generate(model) {
            Err(error @ Error::ProviderUnavailable(_))
                if matches!(model, generation_provider::Generator::Ollama(_)) =>
            {
                ticket.check()?;
                match self.bundled_generation(ticket)? {
                    Some(bundled) => generate(&bundled).map(|result| (result, "bundled-fallback")),
                    None => Err(error),
                }
            }
            result => result.map(|value| {
                let provider = match model {
                    generation_provider::Generator::Bundled(_) => "bundled",
                    generation_provider::Generator::Ollama(_) => "ollama",
                };
                (value, provider)
            }),
        }
    }

    fn bundled_generation(&mut self, ticket: &Ticket) -> Result<Option<generation_provider::Generator>> {
        if let Some(model) = &self.generator {
            return Ok(Some(generation_provider::Generator::Bundled(model.clone())));
        }
        let Some(path) = self.prepared_generator() else {
            return Ok(None);
        };
        if self.gpu.selected.is_none() {
            return Ok(None);
        }
        validate_on_demand_path(&path)?;
        let device = self.gpu.load_device(self.gpu.revision, ticket.epoch(), self.workspace)?;
        let (kind, _, requested_layers) = model_profile("generator")?;
        let model = loklm_inference::Model::load_on_gpu(
            &path,
            kind,
            loklm_inference::GpuLoadRequest { device, requested_layers },
            ticket,
        )?;
        ticket.check()?;
        let model = Arc::new(model);
        self.generator = Some(model.clone());
        self.generator_source = Some(path);
        Ok(Some(generation_provider::Generator::Bundled(model)))
    }

    fn retire_gpu(&mut self) -> Result<()> {
        self.unload_models();
        self.gpu.retire()
    }
}
struct Runtime {
    root: PathBuf,
    sessions: Sessions,
    live: Mutex<Live>,
    active: Mutex<Option<Ticket>>,
    cancellations: AtomicU64,
    pending_auth: AtomicUsize,
    quiz_job: Mutex<Option<quiz::Job>>,
    quiz_serial: AtomicU64,
    dropped_documents: Mutex<Option<DroppedDocuments>>,
}
struct DroppedDocuments {
    epoch: u64,
    workspace: u64,
    paths: Vec<PathBuf>,
}

fn import_documents(live: &mut Live, paths: Vec<PathBuf>, ticket: &Ticket) -> Result<Value> {
    if paths.len() > 128 {
        return Err(Error::Invalid("Select up to 128 document files".into()));
    }
    let store = live.store.as_mut().ok_or(Error::Revoked)?;
    let mut failures = Vec::new();
    let mut limitation = None;
    for path in paths {
        ticket.check()?;
        let title = path.file_name().unwrap_or_default().to_string_lossy();
        let mime = document_revisions::source_mime(&path);
        let parse = || -> Result<_> {
            let mime = mime.as_ref().map_err(|_| Error::Unsupported("Unsupported document file type".into()))?;
            let source = document_revisions::read_source(&path, ticket)?
                .ok_or_else(|| Error::Invalid("The source file is missing".into()))?;
            let chunks = document_revisions::parse(&source.bytes, mime, ticket)?;
            Ok((mime, source, chunks))
        };
        match parse() {
            Ok((mime, source, chunks)) => {
                match store.import_chunks(&path.to_string_lossy(), &title, mime, source.bytes.len(), &source.hash(), &chunks, ticket) {
                    Ok(id) => {
                        limitation = store.document_embedding_limitation(id, ticket)?.or(limitation);
                    }
                    Err(error @ Error::Invalid(_)) => failures.push(format!("{title}: {error}")),
                    Err(error) => return Err(error),
                }
            }
            Err(error @ (Error::Unsupported(_) | Error::Invalid(_) | Error::Io(_))) => {
                store.record_failed_import(&path.to_string_lossy(), &title, mime.ok(), ticket)?;
                failures.push(format!("{title}: {error}"));
            }
            Err(error) => return Err(error),
        }
    }
    Ok(json!({
        "documents": store.list(ticket)?,
        "message": limitation,
        "import_failures": failures,
    }))
}

struct AuthGuard(Arc<Runtime>);
impl Drop for AuthGuard {
    fn drop(&mut self) {
        self.0.pending_auth.fetch_sub(1, Ordering::SeqCst);
    }
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
enum Request {
    Quiz {
        workspace: u64,
        #[serde(flatten)]
        request: quiz::Request,
    },
    Status,
    Activity,
    OrganizerList,
    OrganizerSave {
        kind: loklm_core::organizer::Kind,
        input: Value,
    },
    OrganizerDelete {
        kind: loklm_core::organizer::Kind,
        input: Value,
    },
    ChangeProfilePassword {
        current: String,
        replacement: String,
    },
    RegenerateProfileRecovery { current: String },
    RenameProfile {
        name: String,
    },
    SaveSettings {
        settings: loklm_core::settings::DesktopSettings,
    },
    SaveOllamaEndpoint {
        url: String,
        allow_remote: bool,
        password: Option<String>,
        bearer_token: Option<String>,
        #[serde(default)]
        clear_bearer_token: bool,
    },
    ProbeSavedOllamaEndpoint,
    SaveOllamaEmbedder {
        model: Option<String>,
    },
    SaveOllamaReranker {
        model: Option<String>,
    },
    SaveOllamaLlm {
        model: Option<String>,
    },
    Register {
        name: String,
        password: String,
    },
    ExportLegacyArchive {
        password: String,
    },
    ImportAccount {
        password: String,
    },
    Unlock {
        password: String,
    },
    Recover {
        phrase: String,
        password: String,
    },
    Lock,
    CreateWorkspace {
        name: String,
        #[serde(default)]
        plaintext_vectors: bool,
    },
    SelectWorkspace {
        id: u64,
    },
    RenameWorkspace {
        id: u64,
        name: String,
    },
    SetDefaultWorkspace {
        id: Option<u64>,
    },
    DeleteWorkspace {
        id: u64,
        expected_name: String,
    },
    RefreshWorkspace {
        workspace: u64,
    },
    CreateConversation {
        workspace: u64,
        name: String,
    },
    SelectConversation {
        workspace: u64,
        id: i64,
        before: Option<i64>,
    },
    ListConversations {
        workspace: u64,
        offset: usize,
    },
    RenameConversation {
        workspace: u64,
        id: i64,
        name: String,
    },
    RemoveConversation {
        workspace: u64,
        id: i64,
    },
    SetConversationDocuments {
        workspace: u64,
        id: i64,
        documents: Vec<i64>,
    },
    DeleteLatestTurn {
        workspace: u64,
        conversation: i64,
        user_message: i64,
        assistant_message: i64,
        revision: String,
    },
    Import,
    ImportDropped { workspace: u64 },
    RetryFailedImports { workspace: u64 },
    LibraryOrganization {
        workspace: u64,
        request: loklm_core::library_organization::Command,
    },
    ConnectSyncFolder {
        workspace: u64,
    },
    SyncFolderDirectories {
        workspace: u64,
        path: String,
    },
    SaveSyncFolderDirectories {
        workspace: u64,
        path: String,
        directories: Vec<String>,
    },
    PollSyncFolders {
        workspace: u64,
    },
    SyncFolders {
        workspace: u64,
    },
    DisconnectSyncFolder {
        workspace: u64,
        path: String,
    },
    Search {
        query: String,
        #[serde(default)]
        sort: LibrarySort,
        added_after: Option<i64>,
    },
    WorkspaceStorage {
        workspace: u64,
    },
    ProbeLocalProvider {
        port: u16,
    },
    Source {
        chunk_id: i64,
        workspace: u64,
    },
    Document {
        document_id: i64,
        workspace: u64,
        offset: usize,
    },
    DocumentRevision {
        document_id: i64,
        workspace: u64,
    },
    RefreshDocument {
        document_id: i64,
        workspace: u64,
        revision: String,
    },
    ReindexDocument {
        document_id: i64,
        workspace: u64,
        revision: String,
    },
    ReplaceDocumentSource {
        document_id: i64,
        workspace: u64,
        revision: String,
    },
    RemoveDocument {
        document_id: i64,
        workspace: u64,
    },
    Cancel,
    Close,
    SetGeneratorOnDemand { enabled: bool },
    LoadModel {
        kind: String,
        gpu_revision: u64,
        workspace: Option<u64>,
    },
    DiscoverGpu {
        workspace: Option<u64>,
    },
    SelectGpu {
        revision: u64,
        backend: String,
        registry_index: u32,
        workspace: Option<u64>,
    },
    UnloadModels,
    WriteText {
        text: String,
        mode: loklm_core::writing::Mode,
    },
    SummarizeDocument {
        workspace: u64,
        document_id: i64,
    },
    TranslationLanguages,
    TranslationDocumentText {
        workspace: u64,
        document_id: i64,
    },
    TranslateText {
        text: String,
        target: String,
        locale: String,
        /// The original chat panel translates an answer's prose without its
        /// citation markers; references stay on the original message.
        #[serde(default)]
        strip_citations: bool,
        stream: tauri::ipc::JavaScriptChannelId,
    },
    SaveTranslation {
        workspace: u64,
        title: String,
        text: String,
        target: String,
    },
    CopyText {
        text: String,
    },
    TranscribeAudio {
        options: speech::Options,
        #[serde(default)]
        multiple: bool,
        #[serde(default)]
        recording: Option<String>,
        stream: tauri::ipc::JavaScriptChannelId,
    },
    ExportTranscript {
        segments: Vec<speech::Segment>,
        format: speech::Format,
    },
    SaveTranscript {
        workspace: u64,
        text: String,
        markdown: bool,
    },
    Index,
    Ask {
        workspace: u64,
        conversation: Option<i64>,
        query: String,
        language: Option<loklm_core::qa::Language>,
        stream: tauri::ipc::JavaScriptChannelId,
    },
}
impl Runtime {
    fn document_summary(
        live: &mut Live,
        document_id: i64,
        turn: Option<(loklm_core::qa::Language, bool)>,
        ticket: &Ticket,
    ) -> Result<loklm_core::context_budget::Summary> {
        let input = live.store.as_ref().ok_or(Error::Revoked)?.summary_input(document_id, ticket)?;
        if let Some(summary) = input.cached {
            return Ok(loklm_core::context_budget::Summary { title: input.title, summary });
        }
        let model = live.generation_model(ticket)?.ok_or_else(|| Error::Invalid(
            "model_not_ready: Load a language model first".into()
        ))?;
        let baseline = live.vault.as_ref().ok_or(Error::Revoked)?.response_language();
        let system = writing_session_prompt(turn.or(live.session_prompt), baseline);
        let summary=loklm_core::summary::summarize(&input.title,&input.chunks,ticket,|prompt|
            model.generate_session_utility(system,prompt,loklm_core::summary::OUTPUT_TOKENS,ticket)
        )?;
        live.store.as_mut().ok_or(Error::Revoked)?.save_summary(document_id,&input,&summary,ticket)?;
        Ok(loklm_core::context_budget::Summary{title:input.title,summary})
    }

    fn revision_metadata(snapshot: &DocumentRevision) -> Value {
        json!({"document_id":snapshot.document_id(),"digest":snapshot.digest(),
            "generated":document_revisions::generated(snapshot.source_path()),
            "missing_at":snapshot.missing_at()})
    }
    fn reader_revision_metadata(store: &Store, document: i64, ticket: &Ticket) -> Result<Value> {
        // Bounded revision admission must not take away read-only access to an
        // older, larger document that the ordinary paged reader can still open.
        let result = store.document_revision(document, ticket);
        ticket.check()?;
        Ok(match result {
            Ok(snapshot) => Self::revision_metadata(&snapshot),
            Err(_) => json!({"document_id":document,"digest":null,"unavailable":true}),
        })
    }
    fn revision_view(&self, live: &Live, document: i64, ticket: &Ticket) -> Result<Value> {
        let mut value = self.workspace_view(live, ticket)?;
        let store = live.store.as_ref().ok_or(Error::Revoked)?;
        value["document_page"] =
            serde_json::to_value(store.document_page(document, 0, None, ticket)?)
                .map_err(|_| Error::Invalid("Document response".into()))?;
        value["document_revision"] =
            Self::revision_metadata(&store.document_revision(document, ticket)?);
        Ok(value)
    }
    fn revise_document(
        &self,
        live: &mut Live,
        app: &tauri::AppHandle,
        target: (i64, u64, &str),
        action: &'static str,
        ticket: &Ticket,
    ) -> Result<Value> {
        let (document, workspace, revision) = target;
        Self::require_workspace(live, workspace)?;
        if revision.len() != 64 || !revision.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::Invalid("Invalid document revision".into()));
        }
        let snapshot = live
            .store
            .as_ref()
            .ok_or(Error::Revoked)?
            .document_revision(document, ticket)?;
        if snapshot.digest() != revision {
            return Err(Error::Invalid(
                "This document changed. Reopen it and try again.".into(),
            ));
        }
        // Runtime::perform holds the whole Live mutex across this operation.
        // Native Index cannot retain a concurrent model/store publication task.
        // The Store capability remains private across picker, read and parser.
        let generated = document_revisions::generated(snapshot.source_path());
        if generated && action == "refresh" {
            let mut value = self.revision_view(live, document, ticket)?;
            value["revision_outcome"] = json!("unchanged");
            value["message"] = json!("Generated source unchanged.");
            return Ok(value);
        }
        let replacement = if action == "replace" {
            #[cfg(feature = "ui-test")]
            let fixture = std::env::var_os("LOKLM_NATIVE_TEST_REPLACE_FILE").map(PathBuf::from);
            #[cfg(not(feature = "ui-test"))]
            let fixture: Option<PathBuf> = None;
            #[cfg(feature = "ui-test")]
            let cancelled_fixture = std::env::var_os("LOKLM_NATIVE_TEST_REPLACE_CANCEL").is_some();
            #[cfg(not(feature = "ui-test"))]
            let cancelled_fixture = false;
            let picked = if cancelled_fixture {
                None
            } else if let Some(path) = fixture {
                let test_root = self.root.parent().ok_or(Error::Revoked)?;
                if !test_root
                    .file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with("native-ui-"))
                    || !std::fs::canonicalize(&path)?.starts_with(std::fs::canonicalize(test_root)?)
                {
                    return Err(Error::Revoked);
                }
                Some(path)
            } else {
                app.dialog()
                    .file()
                    .set_title("Replace document source")
                    .add_filter(
                        "Documents",
                        &document_revisions::supported_extensions(),
                    )
                    .add_filter("All files", &["*"])
                    .blocking_pick_file()
                    .map(|p| p.into_path())
                    .transpose()
                    .map_err(|_| Error::Invalid("File path".into()))?
            };
            ticket.check()?;
            Self::require_workspace(live, workspace)?;
            let Some(path) = picked else {
                return Ok(
                    json!({"revision_outcome":"cancelled","message":"Replacement cancelled. Source unchanged.","epoch":ticket.epoch()}),
                );
            };
            let path = path
                .to_str()
                .ok_or_else(|| Error::Invalid("Source path is not valid Unicode".into()))?
                .to_owned();
            if live
                .store
                .as_ref()
                .ok_or(Error::Revoked)?
                .replacement_path_owner(&path, ticket)?
                .is_some_and(|id| id != document)
            {
                return Err(Error::Invalid(
                    "This source is already in the library".into(),
                ));
            }
            Some(path)
        } else {
            None
        };
        let path = replacement.as_deref().unwrap_or(snapshot.source_path());
        let mime = if generated && replacement.is_none() {
            match snapshot.mime_type() {
                Some("text/plain") => "text/plain",
                Some("text/markdown") => "text/markdown",
                _ => {
                    return Err(Error::Unsupported(
                        "Unsupported stored generated document type".into(),
                    ));
                }
            }
        } else {
            document_revisions::source_mime(std::path::Path::new(path))?
        };
        let source = if generated && replacement.is_none() {
            document_revisions::Source::stored(
                snapshot.generated_text().ok_or_else(|| {
                    Error::Invalid("The stored generated source is unavailable.".into())
                })?,
                snapshot.source_mtime(),
                ticket,
            )?
        } else {
            match document_revisions::read_source(std::path::Path::new(path), ticket)? {
                Some(source) => source,
                None if action == "refresh" => {
                    live.store
                        .as_mut()
                        .ok_or(Error::Revoked)?
                        .mark_document_missing(&snapshot, ticket)?;
                    let mut value = self.revision_view(live, document, ticket)?;
                    value["revision_outcome"] = json!("missing");
                    value["message"] =
                        json!("Source file missing. The stored indexed copy is still available.");
                    return Ok(value);
                }
                None => {
                    return Err(Error::Invalid(
                        "The source file is missing. Replace its source to continue.".into(),
                    ));
                }
            }
        };
        let unchanged =
            action == "refresh" && snapshot.content_hash() == Some(source.hash().as_str());
        let chunks = if unchanged {
            None
        } else {
            Some(document_revisions::parse(&source.bytes, mime, ticket)?)
        };
        ticket.check()?;
        Self::require_workspace(live, workspace)?;
        let title = std::path::Path::new(path)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(snapshot.title());
        let mode = match action {
            "refresh" => RevisionMode::Refresh,
            "reindex" => RevisionMode::Reindex,
            "replace" => RevisionMode::ReplaceSource {
                source_path: path,
                title,
                mime_type: Some(mime),
            },
            _ => return Err(Error::Invalid("Unknown document action".into())),
        };
        let outcome = live.store.as_mut().ok_or(Error::Revoked)?.revise_document(
            &snapshot,
            mode,
            RevisionInput {
                source_bytes: &source.bytes,
                chunks: chunks.as_deref(),
                source_mtime: source.mtime,
            },
            ticket,
        )?;
        ticket.check()?;
        let changed = matches!(outcome, RevisionOutcome::Reindexed { .. });
        let mut value = self.revision_view(live, document, ticket)?;
        value["revision_outcome"] = json!(if changed { "reindexed" } else { "unchanged" });
        value["revision_receipt"] = json!(outcome);
        value["revised_document"] = json!(if changed { Some(document) } else { None });
        let message = if !changed {
            "Source unchanged."
        } else {
            match action {
                "replace" => "Source replaced. Index this workspace to update semantic search.",
                "refresh" => "Source refreshed. Index this workspace to update semantic search.",
                _ => "Passages rebuilt. Index this workspace to update semantic search.",
            }
        };
        value["message"] = json!(message);
        if let Some(limitation) = live
            .store
            .as_ref()
            .ok_or(Error::Revoked)?
            .document_embedding_limitation(document, ticket)?
        {
            value["message"] = json!(format!("{message} {limitation}"));
        }
        Ok(value)
    }
    fn gpu_status(live: &Live) -> Value {
        let device_json = |id: DeviceId| json!({"backend":gpu_backend_name(id.backend),"registry_index":id.ordinal});
        let loaded = |model: Option<&loklm_inference::Model>| {
            model.map(|model| {
                let report = model.gpu_load_report();
                json!({"device":device_json(report.request().device),"name":report.device_name(),
                    "requested_layers":report.request().requested_layers,
                    "allocated_weight_bytes":report.allocated_weight_bytes(),"weight_regions":report.weight_regions(),
                    "observation":"load_placement","execution_proof":"not_reported_by_status","full_offload_proven":false})
            })
        };
        json!({"build":loklm_inference::capabilities::build_capabilities(),
            "revision":live.gpu.revision,"inventory_current":live.gpu.epoch.is_some(),
            "selected":live.gpu.selected.map(device_json),
            "devices":live.gpu.devices.iter().map(|d| json!({"device":device_json(d.id()),
                "name":d.name(),"description":d.description(),"hardware_id":d.hardware_id(),
                "integrated":d.integrated(),"free_bytes":d.free_bytes(),"total_bytes":d.total_bytes(),
                "memory_is_reserved":false})).collect::<Vec<_>>(),
            "loaded":{"generator":loaded(live.generator.as_deref()),"embedding":loaded(live.embedder.as_ref()),"reranker":loaded(live.reranker.as_ref())},
            "acceptance":"gpu_runtime_validation_pending"})
    }
    /// Embed every pending chunk of the given documents (all documents when
    /// empty) with the loaded embedder. Completed chunks are restart checkpoints.
    fn embed_documents(
        store: &mut Store,
        model: &embedding_provider::Embedder<'_>,
        documents: &[i64],
        ticket: &Ticket,
    ) -> Result<usize> {
        let fingerprint = model.fingerprint()?;
        store.initialize_native_index(ticket)?;
        let mut count = 0;
        loop {
            let pending = store.pending_vectors_scoped(&fingerprint, 8, documents, ticket)?;
            if pending.is_empty() {
                break;
            }
            for chunk in pending {
                let input = store.embedding_input(chunk.chunk_id, ticket)?;
                let vector = model.embed(&input.model_text()?, false, false, ticket)?;
                store.put_provider_vector_for_input(&input, &fingerprint, &vector, model.dimensions(), ticket)?;
                count += 1;
            }
        }
        Ok(count)
    }
    fn require_workspace(live: &Live, workspace: u64) -> Result<()> {
        if live.workspace != Some(workspace) {
            return Err(Error::Revoked);
        }
        Ok(())
    }
    fn workspace_view(&self, live: &Live, ticket: &Ticket) -> Result<Value> {
        let store = live.store.as_ref().ok_or(Error::Revoked)?;
        Ok(
            json!({"status":self.status(live),"documents":store.list(ticket)?,"sync_folders":store.sync_roots(ticket)?,"conversations":store.conversations(0,ticket)?,"conversation_page":live.conversation.map(|id|store.conversation_page(id,None,ticket)).transpose()?,"epoch":ticket.epoch()}),
        )
    }
    fn status(&self, live: &Live) -> Value {
        let workspaces = live
            .vault
            .as_ref()
            .map(|v| {
                v.body["manifest"]["workspaces"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|e| json!({"id":e["id"],"name":e["name"],"type":e["type"].as_str().unwrap_or("library")}))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let default_workspace = live.vault.as_ref().and_then(Vault::default_workspace);
        let ollama_endpoint = live.vault.as_ref().and_then(|vault| {
            let settings = vault.provider_settings().ok()?;
            provider_endpoint::parse(&settings.base_url).ok()?;
            Some(json!({"url":settings.base_url,"allowRemote":settings.allow_remote_ollama,
                "hasBearerToken":settings.bearer_token.is_some()}))
        });
        let ollama_embedder = live.vault.as_ref().and_then(|vault| {
            let settings = vault.provider_settings().ok()?;
            let selection = vault.ollama_embedding_selection().ok()?;
            let (source, dimensions) = match selection {
                OllamaEmbeddingSelection::Bundled => ("bundled", None),
                OllamaEmbeddingSelection::Unverified => ("ollama", None),
                OllamaEmbeddingSelection::Verified(dimensions) => ("ollama", Some(dimensions)),
            };
            let endpoint_available = provider_endpoint::parse(&settings.base_url).ok()
                .is_some_and(|url| provider_endpoint::is_local(&url) || settings.allow_remote_ollama);
            let ready = source=="ollama" && dimensions.is_some() && endpoint_available;
            Some(json!({"source":source,"model":settings.embedder_model,"dimensions":dimensions,"ready":ready}))
        });
        let embedding_ready = match &ollama_embedder {
            Some(settings) if settings["source"] == "ollama" => settings["ready"] == true,
            _ => live.embedder.is_some(),
        };
        let ollama_reranker = live.vault.as_ref().and_then(|vault| {
            let settings = vault.provider_settings().ok()?;
            let selected = vault.ollama_reranker_model();
            let source = if matches!(selected, Ok(None)) { "bundled" } else { "ollama" };
            let ready = selected.ok().flatten().is_some()
                && vault.desktop_settings().ok()?.reranker_enabled != Some(false)
                && provider_endpoint::parse(&settings.base_url).ok().is_some_and(|url| {
                    provider_endpoint::is_local(&url) || settings.allow_remote_ollama
                });
            Some(json!({"source":source,"model":settings.reranker_model,"ready":ready}))
        });
        let reranker_ready = match &ollama_reranker {
            Some(settings) if settings["source"] == "ollama" => settings["ready"] == true,
            _ => live.reranker.is_some(),
        };
        let ollama_llm = live.vault.as_ref().and_then(|vault| {
            let settings = vault.provider_settings().ok()?;
            let selected = vault.ollama_llm_model();
            let source = if matches!(selected, Ok(None)) { "bundled" } else { "ollama" };
            let ready = selected.ok().flatten().is_some()
                && provider_endpoint::parse(&settings.base_url).ok().is_some_and(|url| {
                    provider_endpoint::is_local(&url) || settings.allow_remote_ollama
                });
            Some(json!({"source":source,"model":settings.llm_model,"ready":ready}))
        });
        let bundled_on_demand = live.prepared_generator().is_some()
            && ollama_llm.as_ref().is_none_or(|settings|settings["source"]!="ollama");
        let generation_ready = match &ollama_llm {
            Some(settings) if settings["source"] == "ollama" => settings["ready"] == true,
            _ => live.generator.is_some() || (live.gpu.selected.is_some() && bundled_on_demand),
        };
        json!({"ollamaEndpoint":ollama_endpoint,"ollamaEmbedder":ollama_embedder,"ollamaReranker":ollama_reranker,"ollamaLlm":ollama_llm,"registered":self.root.join("loklm.vault").exists(),"unlocked":live.vault.is_some(),"workspace":live.workspace,"workspaces":workspaces,"defaultWorkspaceId":default_workspace,"epoch":self.sessions.epoch(),"backup":live.vault.as_ref().is_some_and(|v|v.loaded_from_backup),"settings":live.vault.as_ref().and_then(|v|v.desktop_settings().ok()),"displayName":live.vault.as_ref().map(|v|&v.header.display_name),"language":live.vault.as_ref().map(|v|v.organizer_preferences().language),"models":{"generator":live.generator.is_some(),"embedding":embedding_ready,"reranker":reranker_ready},"generation":{"on_demand":bundled_on_demand,"ready":generation_ready},"gpu":Self::gpu_status(live)})
    }
    fn open_startup_workspace(&self, live: &mut Live) -> Result<Value> {
        let id = live.vault.as_ref().and_then(Vault::startup_workspace);
        self.open_workspace_or_status(live, id)
    }

    fn open_workspace_or_status(&self, live: &mut Live, id: Option<u64>) -> Result<Value> {
        let Some(id) = id else {
            return Ok(json!({"status":self.status(live)}));
        };
        let ticket = self.sessions.ticket()?;
        match self
            .open_workspace(live, id, &ticket)
            .and_then(|()| self.workspace_view(live, &ticket))
        {
            Ok(view) => Ok(view),
            Err(error) => {
                ticket.check()?;
                Ok(json!({"status":self.status(live),"workspaceError":error.to_string()}))
            }
        }
    }

    fn removable_workspace_path(&self, dir: &str) -> Result<Option<std::path::PathBuf>> {
        let account = self.root.canonicalize()?;
        let container = account.join("workspaces");
        let workspace = container.join(dir);
        for path in [&container, &workspace] {
            let metadata = match std::fs::symlink_metadata(path) {
                Ok(metadata) => metadata,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                Err(error) => return Err(error.into()),
            };
            if !metadata.is_dir() || metadata.file_type().is_symlink() || path.canonicalize()? != *path {
                return Err(Error::Invalid("Workspace storage is redirected".into()));
            }
        }
        Ok(Some(workspace))
    }

    fn delete_workspace(&self, live: &mut Live, id: u64, name: &str, ticket: &Ticket) -> Result<Value> {
        let vault = live.vault.as_ref().ok_or(Error::Revoked)?;
        let (dir, _) = vault.workspace_key(id)?;
        let entries = vault.body["manifest"]["workspaces"].as_array().ok_or(Error::Authentication)?;
        if !entries.iter().any(|entry| entry["id"].as_u64() == Some(id) && entry["name"] == name) {
            return Err(Error::Invalid("Workspace changed. Review it before deleting.".into()));
        }
        if entries.iter().any(|entry| entry["id"].as_u64() != Some(id)
            && entry["dir"].as_str().is_some_and(|other| other.eq_ignore_ascii_case(&dir))) {
            return Err(Error::Invalid("Workspace storage is shared".into()));
        }
        self.removable_workspace_path(&dir)?;
        let active = live.workspace == Some(id);
        if active {
            live.retire_gpu()?;
        }
        live.vault.as_mut().ok_or(Error::Revoked)?
            .remove_workspace(id, name, &self.root.join("loklm.vault"), ticket)?;
        if active {
            quiz::retire(self);
            live.store = None;
            live.workspace = None;
            live.sync_fingerprint = None;
            live.conversation = None;
        }
        // The manifest change is durable before removing files. A cleanup error
        // must never leave a referenced workspace with partially removed data.
        let cleanup = self.removable_workspace_path(&dir).and_then(|path| {
            if let Some(path) = path {
                std::fs::remove_dir_all(path)?;
            }
            Ok(())
        });
        let mut response = if active {
            let fallback = live.vault.as_ref().and_then(Vault::newest_workspace);
            self.open_workspace_or_status(live, fallback)?
        } else {
            json!({"status":self.status(live)})
        };
        response["message"] = json!(if cleanup.is_ok() {
            "Workspace deleted."
        } else {
            "Workspace removed from the vault. Its storage directory could not be fully removed."
        });
        Ok(response)
    }
    fn prepare_workspace(&self, live: &Live, id: u64, ticket: &Ticket) -> Result<Store> {
        let vault = live.vault.as_ref().ok_or(Error::Revoked)?;
        self.open_workspace_store(vault, id, ticket)
    }

    fn open_workspace_store(&self, vault: &Vault, id: u64, ticket: &Ticket) -> Result<Store> {
        ticket.check()?;
        let (dir, key) = vault.workspace_key(id)?;
        let root = self.root.join("workspaces");
        std::fs::create_dir_all(&root)?;
        if !std::fs::canonicalize(&root)?.starts_with(std::fs::canonicalize(&self.root)?) {
            return Err(Error::Revoked);
        }
        let path = root.join(dir);
        std::fs::create_dir_all(&path)?;
        // Refuse redirected directories (including junctions) escaping the scope.
        let path = std::fs::canonicalize(path)?;
        let scope = std::fs::canonicalize(root)?;
        if !path.starts_with(&scope) {
            return Err(Error::Revoked);
        }
        let file = path.join("meta.db");
        if file.exists() && !std::fs::canonicalize(&file)?.starts_with(&scope) {
            return Err(Error::Revoked);
        }
        let mut store = Store::open_with_vector_storage(
            &file, &key, !file.exists(), vault.workspace_plaintext_vectors(id)
        )?;
        store.quiz_reconcile_interrupted(ticket)?;
        ticket.check()?;
        Ok(store)
    }

    fn backfill_workspaces(&self, live: &mut Live, ticket: &Ticket) -> Result<Vec<Value>> {
        let Live { vault, embedder, store, workspace, .. } = live;
        let vault = vault.as_ref().ok_or(Error::Revoked)?;
        let Some(model) = embedding_provider::Embedder::selected(vault, embedder.as_ref())? else {
            return Ok(Vec::new());
        };
        let ids = vault.body["manifest"]["workspaces"].as_array().ok_or(Error::Authentication)?;
        let fingerprint = model.fingerprint()?;
        let index = |store: &mut Store| {
            store.initialize_native_index(ticket)?;
            store.preflight_pending_inputs(&fingerprint, ticket)?;
            Self::embed_documents(store, &model, &[], ticket)
        };
        let mut results = Vec::with_capacity(ids.len());
        for id in ids.iter().filter_map(|entry| entry["id"].as_u64()) {
            ticket.check()?;
            let result = if Some(id) == *workspace {
                store.as_mut().ok_or(Error::Revoked).and_then(index)
            } else {
                self.open_workspace_store(vault, id, ticket)
                    .and_then(|mut store| index(&mut store))
            };
            ticket.check()?;
            results.push(match result {
                Ok(passages) => json!({"workspace":id,"passages":passages}),
                Err(error) => json!({"workspace":id,"error":error.to_string()}),
            });
        }
        Ok(results)
    }
    fn publish_workspace(
        &self,
        live: &mut Live,
        id: u64,
        store: Store,
        ticket: &Ticket,
    ) -> Result<()> {
        ticket.check()?;
        if live.workspace != Some(id) {
            live.retire_gpu()?;
        }
        // Only a validated, prepared transition retires current work. Failed
        // target lookup/open leaves the old workspace and Quiz untouched.
        quiz::retire(self);
        live.store = Some(store);
        live.workspace = Some(id);
        live.sync_fingerprint = None;
        live.conversation = None;
        Ok(())
    }
    fn open_workspace(&self, live: &mut Live, id: u64, ticket: &Ticket) -> Result<()> {
        ticket.check()?;
        live.vault
            .as_ref()
            .ok_or(Error::Revoked)?
            .workspace_key(id)?;
        // Selecting the current workspace must not replace its Store identity
        // or reconcile an actively owned Quiz as if it were an interrupted job.
        if live.workspace == Some(id) && live.store.is_some() {
            return Ok(());
        }
        let store = self.prepare_workspace(live, id, ticket)?;
        self.publish_workspace(live, id, store, ticket)
    }
    fn codebase_workspace(live: &Live, workspace: u64) -> bool {
        live.vault.as_ref()
            .and_then(|vault| vault.body["manifest"]["workspaces"].as_array())
            .and_then(|entries| entries.iter().find(|entry| entry["id"].as_u64() == Some(workspace)))
            .is_some_and(|entry| entry["type"] == "codebase")
    }

    fn sync_folder_scope(live: &Live, workspace: u64, path: &str, ticket: &Ticket) -> Result<Value> {
        Self::require_workspace(live, workspace)?;
        if !Self::codebase_workspace(live, workspace) {
            return Err(Error::Invalid("Directory selection is available for codebase workspaces".into()));
        }
        let store = live.store.as_ref().ok_or(Error::Revoked)?;
        if !store.sync_roots(ticket)?.iter().any(|root| root == path) {
            return Err(Error::Invalid("This folder is no longer connected".into()));
        }
        let root = Path::new(path);
        let directories = folder_sync::top_level_directories(root, ticket)?;
        let stored = store.sync_root_directories(path, ticket)?;
        let selected = directories.iter().filter(|name| stored.is_empty() || stored.contains(&name.to_ascii_lowercase()))
            .cloned().collect::<Vec<_>>();
        Ok(json!({"path":path,"directories":directories,"selected":selected,"mode":"edit",
            "governed":folder_sync::governed_by_gitignore(root)}))
    }

    fn sync_folders_view(&self, live: &mut Live, ticket: &Ticket) -> Result<Value> {
        let workspace = live.workspace.ok_or(Error::Revoked)?;
        let codebase = Self::codebase_workspace(live, workspace);
        let store = live.store.as_mut().ok_or(Error::Revoked)?;
        let roots = store.sync_roots(ticket)?;
        let rules = folder_sync::root_rules(store, &roots, codebase, ticket)?;
        let receipt = folder_sync::sync(store, &roots, &rules, ticket)?;
        let mut value = self.workspace_view(live, ticket)?;
        value["sync_receipt"] = json!(receipt);
        Ok(value)
    }

    fn poll_sync_folders(&self, workspace: u64) -> Result<Value> {
        let Ok(mut live) = self.live.try_lock() else {
            return Ok(Value::Null);
        };
        if live.workspace != Some(workspace) || live.store.is_none() || quiz::busy(self) {
            return Ok(Value::Null);
        }
        let ticket = self.sessions.ticket()?;
        let roots = live.store.as_ref().ok_or(Error::Revoked)?.sync_roots(&ticket)?;
        if roots.is_empty() {
            live.sync_fingerprint = None;
            return Ok(Value::Null);
        }
        let rules = folder_sync::root_rules(live.store.as_ref().ok_or(Error::Revoked)?, &roots, Self::codebase_workspace(&live, workspace), &ticket)?;
        let fingerprint = folder_sync::fingerprint(&roots, &rules, &ticket)?;
        if live.sync_fingerprint == Some(fingerprint) {
            return Ok(Value::Null);
        }
        let store = live.store.as_mut().ok_or(Error::Revoked)?;
        let receipt = folder_sync::sync(store, &roots, &rules, &ticket)?;
        let documents = receipt.has_updates().then(|| store.list(&ticket)).transpose()?;
        live.sync_fingerprint = Some(fingerprint);
        ticket.check()?;
        Ok(json!({"documents":documents,"sync_receipt":receipt,"epoch":ticket.epoch()}))
    }

    fn perform(
        &self,
        request: Request,
        app: &tauri::AppHandle,
        admitted: u64,
        auth_epoch: u64,
    ) -> Result<Value> {
        if let Request::PollSyncFolders { workspace } = request {
            return self.poll_sync_folders(workspace);
        }
        let mut live = self.live.lock().map_err(|_| Error::Revoked)?;
        if !matches!(request, Request::Lock)
            && self.cancellations.load(Ordering::SeqCst) != admitted
        {
            return Err(Error::Revoked);
        }
        // The Quiz lease permits read/navigation requests during decode, not
        // simultaneous model use or model replacement. Recheck under Live so a
        // queued request cannot race admission of the owned Quiz job.
        if matches!(
            request,
            Request::Ask { .. }
                | Request::WriteText { .. }
                | Request::SummarizeDocument { .. }
                | Request::TranslateText { .. }
                | Request::Index
                | Request::SaveOllamaEmbedder { .. }
                | Request::LoadModel { .. }
                | Request::SetGeneratorOnDemand { .. }
                | Request::UnloadModels
                | Request::DiscoverGpu { .. }
                | Request::SelectGpu { .. }
        ) && quiz::busy(self)
        {
            return Err(Error::Invalid(
                "Wait for the quiz operation to finish stopping before using or replacing models"
                    .into(),
            ));
        }
        match request {
            Request::Status => Ok(self.status(&live)),
            Request::Lock => {
                let _ = live.retire_gpu();
                live.store = None;
                live.workspace = None;
                live.conversation = None;
                live.vault = None;
                live.session_prompt = None;
                Ok(self.status(&live))
            }
            Request::Cancel => Ok(json!({"cancelled":true})),
            Request::ExportLegacyArchive { password } => {
                let password = Zeroizing::new(password);
                if live.vault.is_some() {
                    return Err(Error::Invalid("Lock the native account before exporting a legacy archive".into()));
                }
                let Some(source) = app.dialog().file().set_title("Select the original v4 LokLM vault")
                    .add_filter("LokLM vault", &["vault"]).blocking_pick_file() else {
                        return Ok(json!({"cancelled":true}));
                    };
                let source = source.into_path().map_err(|_|Error::Invalid("Vault file path".into()))?;
                let archive = Vault::legacy_v4_archive(&source, password.as_bytes())?;
                if self.cancellations.load(Ordering::SeqCst) != admitted {
                    return Err(Error::Revoked);
                }
                let Some(destination) = app.dialog().file().set_title("Export legacy PGlite archive")
                    .set_file_name("loklm-v4-pglite.tar").add_filter("PGlite archive", &["tar"]).blocking_save_file() else {
                        return Ok(json!({"cancelled":true}));
                    };
                let destination = destination.into_path().map_err(|_|Error::Invalid("Archive file path".into()))?;
                let folder = destination.parent().ok_or_else(||Error::Invalid("Archive destination".into()))?;
                let mut staging = tempfile::NamedTempFile::new_in(folder)?;
                std::io::Write::write_all(staging.as_file_mut(), &archive)?;
                staging.as_file().sync_all()?;
                if self.cancellations.load(Ordering::SeqCst) != admitted {
                    return Err(Error::Revoked);
                }
                staging.persist_noclobber(&destination).map_err(|error| error.error)?;
                Ok(json!({"message":"Legacy PGlite archive exported."}))
            }
            Request::ImportAccount { password } => {
                let password = Zeroizing::new(password);
                if live.vault.is_some() || self.root.exists() {
                    return Err(Error::Invalid("Account import requires a fresh native vault directory".into()));
                }
                let source = app.dialog().file()
                    .set_title("Select the original LokLM vault")
                    .add_filter("LokLM vault", &["vault"])
                    .blocking_pick_file()
                    .map(|path| path.into_path()).transpose()
                    .map_err(|_| Error::Invalid("Vault file path".into()))?;
                let Some(source) = source else { return Ok(self.status(&live)); };
                if source.file_name().and_then(|name| name.to_str()) != Some("loklm.vault") {
                    return Err(Error::Invalid("Choose the original loklm.vault".into()));
                }
                let source = source.parent().ok_or_else(|| Error::Invalid("Vault directory required".into()))?;
                let sessions = Sessions::default();
                sessions.publish(sessions.epoch())?;
                let ticket = sessions.ticket()?;
                *self.active.lock().map_err(|_|Error::Revoked)? = Some(ticket.clone());
                let result = (|| {
                    if self.cancellations.load(Ordering::SeqCst) != admitted || self.sessions.epoch() != auth_epoch {
                        return Err(Error::Revoked);
                    }
                    loklm_core::migration::copy_account(source, &self.root, password.as_bytes(), 64 * 1024 * 1024 * 1024, &ticket)?;
                    Ok(json!({"status":self.status(&live),"message":"Existing account copied. Unlock the native copy with your password."}))
                })();
                self.active.lock().map_err(|_|Error::Revoked)?.take();
                result
            }
            Request::Register { name, password } => {
                let password = Zeroizing::new(password);
                if live.vault.is_some()
                    || self.root.join("loklm.vault").exists()
                    || self.root.join("loklm.vault.bak").exists()
                {
                    return Err(Error::Invalid("A vault already exists".into()));
                }
                let epoch = auth_epoch;
                let recovery = Zeroizing::new(Vault::new_recovery_phrase());
                let vault = Vault::create(&name, password.as_bytes(), recovery.as_bytes())?;
                if epoch != self.sessions.epoch() {
                    return Err(Error::Revoked);
                }
                vault.persist(&self.root.join("loklm.vault"))?;
                self.sessions.publish(epoch)?;
                live.vault = Some(vault);
                live.last_activity = Instant::now();
                Ok(json!({"status":self.status(&live),"recovery":recovery.as_str()}))
            }
            Request::Unlock { password } => {
                let password = Zeroizing::new(password);
                if live.vault.is_some() {
                    return Err(Error::Invalid("Already unlocked".into()));
                }
                live.failures
                    .retain(|t| t.elapsed() < Duration::from_secs(300));
                if live.failures.len() >= 5 {
                    return Err(Error::Invalid(
                        "Too many attempts; wait five minutes".into(),
                    ));
                }
                let epoch = auth_epoch;
                let vault = match Vault::open(&self.root.join("loklm.vault"), password.as_bytes()) {
                    Ok(v) => v,
                    Err(e) => {
                        live.failures.push(Instant::now());
                        return Err(e);
                    }
                };
                self.sessions.publish(epoch)?;
                live.vault = Some(vault);
                live.failures.clear();
                live.last_activity = Instant::now();
                self.open_startup_workspace(&mut live)
            }
            Request::Recover { phrase, password } => {
                let phrase = Zeroizing::new(phrase);
                let password = Zeroizing::new(password);
                if live.vault.is_some() {
                    return Err(Error::Invalid("Lock before recovery".into()));
                }
                live.failures
                    .retain(|t| t.elapsed() < Duration::from_secs(300));
                if live.failures.len() >= 5 {
                    return Err(Error::Invalid(
                        "Too many attempts; wait five minutes".into(),
                    ));
                }
                let epoch = auth_epoch;
                let (vault, recovery) = match Vault::reset_copy(
                    &self.root.join("loklm.vault"),
                    phrase.as_bytes(),
                    password.as_bytes(),
                ) {
                    Ok(v) => v,
                    Err(e) => {
                        live.failures.push(Instant::now());
                        return Err(e);
                    }
                };
                let recovery = Zeroizing::new(recovery);
                if epoch != self.sessions.epoch() {
                    return Err(Error::Revoked);
                }
                vault.persist(&self.root.join("loklm.vault"))?;
                self.sessions.publish(epoch)?;
                live.vault = Some(vault);
                live.failures.clear();
                live.last_activity = Instant::now();
                let mut value = self.open_startup_workspace(&mut live)?;
                value["recovery"] = json!(recovery.as_str());
                Ok(value)
            }
            request => {
                let ticket = self.sessions.ticket()?;
                *self.active.lock().map_err(|_| Error::Revoked)? = Some(ticket.clone());
                live.last_activity = Instant::now();
                let result = (|| {
                    if self.cancellations.load(Ordering::SeqCst) != admitted {
                        return Err(Error::Revoked);
                    }
                    match request {
                        Request::Quiz { workspace, request } => {
                            quiz::request(self, &mut live, workspace, request, &ticket)
                        }
                        Request::Activity => Ok(json!({"active":true})),
                        Request::OrganizerList => Ok(
                            json!({"organizer":live.vault.as_ref().ok_or(Error::Revoked)?.organizer(&ticket)?,"preferences":live.vault.as_ref().ok_or(Error::Revoked)?.organizer_preferences(),"epoch":ticket.epoch()}),
                        ),
                        Request::OrganizerSave { kind, input } => {
                            let vault = live.vault.as_mut().ok_or(Error::Revoked)?;
                            let saved = vault.save_organizer(
                                kind,
                                &input,
                                &self.root.join("loklm.vault"),
                                &ticket,
                            )?;
                            Ok(
                                json!({"saved":saved,"organizer":vault.organizer(&ticket)?,"preferences":vault.organizer_preferences(),"epoch":ticket.epoch()}),
                            )
                        }
                        Request::OrganizerDelete { kind, input } => {
                            let vault = live.vault.as_mut().ok_or(Error::Revoked)?;
                            vault.delete_organizer(
                                kind,
                                &input,
                                &self.root.join("loklm.vault"),
                                &ticket,
                            )?;
                            Ok(
                                json!({"organizer":vault.organizer(&ticket)?,"preferences":vault.organizer_preferences(),"epoch":ticket.epoch()}),
                            )
                        }
                        Request::ChangeProfilePassword { current, replacement } => {
                            let current = Zeroizing::new(current);
                            let replacement = Zeroizing::new(replacement);
                            live.failures.retain(|attempt| attempt.elapsed() < Duration::from_secs(300));
                            if live.failures.len() >= 5 {
                                return Err(Error::Invalid("Too many attempts; wait five minutes".into()));
                            }
                            let change = live.vault.as_mut().ok_or(Error::Revoked)?
                                .change_password(current.as_bytes(), replacement.as_bytes(), &self.root.join("loklm.vault"), &ticket);
                            match change {
                                Ok(()) => {
                                    live.failures.clear();
                                    Ok(json!({"message":"Password changed."}))
                                }
                                Err(Error::Authentication) => {
                                    live.failures.push(Instant::now());
                                    Err(Error::Invalid("Current password is incorrect".into()))
                                }
                                Err(error) => Err(error),
                            }
                        }
                        Request::RegenerateProfileRecovery { current } => {
                            let current = Zeroizing::new(current);
                            live.failures.retain(|attempt| attempt.elapsed() < Duration::from_secs(300));
                            if live.failures.len() >= 5 {
                                return Err(Error::Invalid("Too many attempts; wait five minutes".into()));
                            }
                            let change = live.vault.as_mut().ok_or(Error::Revoked)?
                                .regenerate_profile_recovery(current.as_bytes(), &self.root.join("loklm.vault"), &ticket);
                            match change {
                                Ok(phrase) => {
                                    live.failures.clear();
                                    Ok(json!({"recovery":phrase.as_str(),"message":"Recovery phrase replaced."}))
                                }
                                Err(Error::Authentication) => {
                                    live.failures.push(Instant::now());
                                    Err(Error::Invalid("Current password is incorrect".into()))
                                }
                                Err(error) => Err(error),
                            }
                        }
                        Request::RenameProfile { name } => {
                            live.vault.as_mut().ok_or(Error::Revoked)?
                                .rename_profile(&name, &self.root.join("loklm.vault"), &ticket)?;
                            Ok(json!({"status":self.status(&live),"message":"Display name saved."}))
                        }
                        Request::SaveSettings { settings } => {
                            live.vault
                                .as_mut()
                                .ok_or(Error::Revoked)?
                                .save_desktop_settings(
                                    &settings,
                                    &self.root.join("loklm.vault"),
                                    &ticket,
                                )?;
                            if settings.reranker_enabled == Some(false) {
                                live.reranker = None;
                            }
                            Ok(json!({"status":self.status(&live),"message":"Settings saved"}))
                        }
                        Request::SaveOllamaEndpoint { url, allow_remote, password, bearer_token, clear_bearer_token } => {
                            let password = password.map(Zeroizing::new);
                            let endpoint = provider_endpoint::parse(&url)?;
                            let mut settings = live.vault.as_ref().ok_or(Error::Revoked)?.provider_settings()?;
                            let remote = allow_remote && !provider_endpoint::is_local(&endpoint);
                            let endpoint = endpoint.to_string();
                            let endpoint_changed = !provider_endpoint::parse(&settings.base_url)
                                .is_ok_and(|previous| previous.as_str() == endpoint);
                            let needs_password = remote && (!settings.allow_remote_ollama || endpoint_changed);
                            if needs_password {
                                live.failures.retain(|attempt| attempt.elapsed() < Duration::from_secs(300));
                                if live.failures.len() >= 5 {
                                    return Err(Error::Invalid("Too many attempts; wait five minutes".into()));
                                }
                                if password.as_ref().is_none_or(|value| value.is_empty()) {
                                    return Err(Error::Invalid("Enter your current password to confirm this remote endpoint".into()));
                                }
                            }
                            let token = if clear_bearer_token {
                                None
                            } else if let Some(token) = bearer_token {
                                Some(token)
                            } else if endpoint_changed {
                                None
                            } else {
                                settings.bearer_token.clone()
                            };
                            let connection_changed = endpoint_changed || settings.allow_remote_ollama != remote
                                || settings.bearer_token != token;
                            settings.base_url = endpoint;
                            settings.bearer_token = token;
                            settings.allow_remote_ollama = remote;
                            let result = live.vault.as_mut().ok_or(Error::Revoked)?.save_provider_settings(
                                settings,
                                password.as_ref().filter(|_| needs_password).map(|p| p.as_bytes()),
                                &self.root.join("loklm.vault"),
                                &ticket,
                            );
                            match result {
                                Ok(()) => {
                                    if connection_changed {
                                        quiz::retire(self);
                                    }
                                    if needs_password {
                                        live.failures.clear();
                                    }
                                    Ok(json!({"status":self.status(&live),"message":"Ollama endpoint saved."}))
                                }
                                Err(Error::Authentication) if needs_password => {
                                    live.failures.push(Instant::now());
                                    Err(Error::Invalid("Current password is incorrect".into()))
                                }
                                Err(error) => Err(error),
                            }
                        }
                        Request::SaveOllamaEmbedder { model } => {
                            let vault = live.vault.as_mut().ok_or(Error::Revoked)?;
                            let selection = if let Some(model) = model.as_deref() {
                                let model = model.trim();
                                let settings = vault.provider_settings()?;
                                let provider = embedding_provider::OllamaEmbedder::new(&settings, model)?;
                                let dimensions = provider.calibrate(&ticket)?;
                                Some((model, dimensions))
                            } else {
                                None
                            };
                            vault.save_ollama_embedding_selection(selection, &self.root.join("loklm.vault"), &ticket)?;
                            let backfill = self.backfill_workspaces(&mut live, &ticket)?;
                            let failed = backfill.iter().filter(|row| row["error"].is_string()).count();
                            let passages = backfill.iter().filter_map(|row| row["passages"].as_u64()).sum::<u64>();
                            let message = if selection.is_none() && backfill.is_empty() {
                                "Bundled embedding selected. Load its model to index workspaces.".into()
                            } else if failed > 0 {
                                format!("Indexed {passages} passages. {failed} workspaces need a retry.")
                            } else {
                                format!("Indexed {passages} passages across {} workspaces.", backfill.len())
                            };
                            Ok(json!({"status":self.status(&live),"message":message,"embedding_backfill":backfill}))
                        }
                        Request::SaveOllamaReranker { model } => {
                            let vault = live.vault.as_mut().ok_or(Error::Revoked)?;
                            let model = model.as_deref().map(str::trim);
                            if let Some(model) = model {
                                let provider = reranking_provider::OllamaReranker::new(&vault.provider_settings()?, model)?;
                                provider.verify(&ticket)?;
                            }
                            vault.save_ollama_reranker_selection(model, &self.root.join("loklm.vault"), &ticket)?;
                            let message = if model.is_some() {
                                "Ollama reranking selected."
                            } else {
                                "Bundled reranking selected."
                            };
                            Ok(json!({"status":self.status(&live),"message":message}))
                        }
                        Request::SaveOllamaLlm { model } => {
                            let vault = live.vault.as_mut().ok_or(Error::Revoked)?;
                            let model = model.as_deref().map(str::trim);
                            let previous = vault.ollama_llm_model();
                            if let Some(model) = model {
                                let provider = generation_provider::OllamaGenerator::new(&vault.provider_settings()?, model)?;
                                provider.verify(&ticket)?;
                            }
                            vault.save_ollama_llm_selection(model, &self.root.join("loklm.vault"), &ticket)?;
                            if previous.as_ref().map(|value|value.as_deref()).ok() != Some(model) {
                                quiz::retire(self);
                            }
                            let message = if model.is_some() {
                                "Ollama generation selected."
                            } else {
                                "Bundled generation selected."
                            };
                            Ok(json!({"status":self.status(&live),"message":message}))
                        }
                        Request::CreateWorkspace { name, plaintext_vectors } => {
                            let old = live.vault.as_ref().ok_or(Error::Revoked)?.body.clone();
                            let id = live.vault.as_mut().unwrap().add_workspace_with_vector_storage(&name, plaintext_vectors)?;
                            let prepared =
                                self.prepare_workspace(&live, id, &ticket)
                                    .and_then(|store| {
                                        ticket.check()?;
                                        live.vault
                                            .as_ref()
                                            .unwrap()
                                            .persist(&self.root.join("loklm.vault"))?;
                                        Ok(store)
                                    });
                            let store = match prepared {
                                Ok(store) => store,
                                Err(error) => {
                                    live.vault.as_mut().unwrap().body = old;
                                    // No Live replacement has occurred. Keep the
                                    // old connection, conversation and Quiz owner.
                                    return Err(error);
                                }
                            };
                            // The vault entry is durable now. Cancellation may
                            // prevent selection, but must not undo it only in RAM.
                            self.publish_workspace(&mut live, id, store, &ticket)?;
                            self.workspace_view(&live, &ticket)
                        }
                        Request::SelectWorkspace { id } => {
                            self.open_workspace(&mut live, id, &ticket)?;
                            self.workspace_view(&live, &ticket)
                        }
                        Request::RenameWorkspace { id, name } => {
                            live.vault.as_mut().ok_or(Error::Revoked)?
                                .rename_workspace(id, &name, &self.root.join("loklm.vault"), &ticket)?;
                            Ok(json!({"status":self.status(&live),"message":"Workspace name saved."}))
                        }
                        Request::SetDefaultWorkspace { id } => {
                            live.vault.as_mut().ok_or(Error::Revoked)?
                                .set_default_workspace(id, &self.root.join("loklm.vault"), &ticket)?;
                            Ok(json!({"status":self.status(&live),"message":"Default workspace updated."}))
                        }
                        Request::DeleteWorkspace { id, expected_name } => {
                            self.delete_workspace(&mut live, id, &expected_name, &ticket)
                        }
                        Request::RefreshWorkspace { workspace } => {
                            Self::require_workspace(&live, workspace)?;
                            self.workspace_view(&live, &ticket)
                        }
                        Request::CreateConversation { workspace, name } => {
                            Self::require_workspace(&live, workspace)?;
                            let id = live
                                .store
                                .as_mut()
                                .ok_or(Error::Revoked)?
                                .create_conversation(&name, &ticket)?;
                            live.conversation = Some(id);
                            self.workspace_view(&live, &ticket)
                        }
                        Request::SelectConversation {
                            workspace,
                            id,
                            before,
                        } => {
                            Self::require_workspace(&live, workspace)?;
                            let page = live
                                .store
                                .as_ref()
                                .ok_or(Error::Revoked)?
                                .conversation_page(id, before, &ticket)?;
                            live.conversation = Some(id);
                            Ok(json!({"conversation_page":page,"epoch":ticket.epoch()}))
                        }
                        Request::ListConversations { workspace, offset } => {
                            Self::require_workspace(&live, workspace)?;
                            Ok(
                                json!({"conversations":live.store.as_ref().ok_or(Error::Revoked)?.conversations(offset,&ticket)?,"epoch":ticket.epoch()}),
                            )
                        }
                        Request::RenameConversation {
                            workspace,
                            id,
                            name,
                        } => {
                            Self::require_workspace(&live, workspace)?;
                            live.store
                                .as_mut()
                                .ok_or(Error::Revoked)?
                                .rename_conversation(id, &name, &ticket)?;
                            self.workspace_view(&live, &ticket)
                        }
                        Request::RemoveConversation { workspace, id } => {
                            Self::require_workspace(&live, workspace)?;
                            live.store
                                .as_mut()
                                .ok_or(Error::Revoked)?
                                .remove_conversation(id, &ticket)?;
                            if live.conversation == Some(id) {
                                live.conversation = None;
                            }
                            let mut value = self.workspace_view(&live, &ticket)?;
                            value["removed_conversation"] = json!(id);
                            Ok(value)
                        }
                        Request::SetConversationDocuments { workspace, id, documents } => {
                            Self::require_workspace(&live, workspace)?;
                            if live.conversation != Some(id) {
                                return Err(Error::Invalid("Select that conversation before editing its sources".into()));
                            }
                            live.store.as_mut().ok_or(Error::Revoked)?
                                .set_conversation_documents(id, &documents, &ticket)?;
                            self.workspace_view(&live, &ticket)
                        }
                        Request::DeleteLatestTurn {
                            workspace,
                            conversation,
                            user_message,
                            assistant_message,
                            revision,
                        } => {
                            Self::require_workspace(&live, workspace)?;
                            if live.conversation != Some(conversation) {
                                return Err(Error::Revoked);
                            }
                            live.store
                                .as_mut()
                                .ok_or(Error::Revoked)?
                                .delete_latest_turn(
                                    conversation,
                                    user_message,
                                    assistant_message,
                                    &revision,
                                    &ticket,
                                )?;
                            self.workspace_view(&live, &ticket)
                        }
                        Request::LibraryOrganization { workspace, request } => {
                            Self::require_workspace(&live, workspace)?;
                            let organization = live.store.as_mut().ok_or(Error::Revoked)?
                                .library_organization(request, &ticket)?;
                            Ok(json!({"organization":organization,"epoch":ticket.epoch()}))
                        }
                        Request::ConnectSyncFolder { workspace } => {
                            Self::require_workspace(&live, workspace)?;
                            #[cfg(feature = "ui-test")]
                            let fixture = std::env::var_os("LOKLM_NATIVE_TEST_PICK_FOLDER").map(PathBuf::from);
                            #[cfg(not(feature = "ui-test"))]
                            let fixture: Option<PathBuf> = None;
                            let folder = if let Some(path) = fixture {
                                let folder = folder_sync::root_directory(&path)?;
                                let scratch = self.root.parent().ok_or(Error::Revoked)?.canonicalize()?;
                                if !folder.canonicalize()?.starts_with(scratch) {
                                    return Err(Error::Revoked);
                                }
                                Some(folder)
                            } else {
                                app.dialog().file().set_title("Select a folder to sync")
                                    .blocking_pick_folder().map(|path| path.into_path()).transpose()
                                    .map_err(|_| Error::Invalid("Sync folder path".into()))?
                            };
                            ticket.check()?;
                            let mut classification_error = None;
                            let mut folder_scope = Value::Null;
                            if let Some(folder) = folder {
                                let folder = folder_sync::root_directory(&folder)?;
                                let path = folder.to_str().ok_or_else(|| Error::Invalid("Sync folder path must be Unicode".into()))?;
                                let codebase = Self::codebase_workspace(&live, workspace);
                                let store = live.store.as_mut().ok_or(Error::Revoked)?;
                                store.connect_sync_root(path, &ticket)?;
                                if !codebase {
                                    let classified = folder_sync::classify(&store.sync_roots(&ticket)?, &ticket)
                                        .and_then(|codebase| {
                                            if codebase {
                                                live.vault.as_mut().ok_or(Error::Revoked)?
                                                    .classify_workspace_as_codebase(workspace, &self.root.join("loklm.vault"), &ticket)?;
                                            }
                                            Ok(())
                                        });
                                    if let Err(error) = classified {
                                        ticket.check()?;
                                        classification_error = Some(error.to_string());
                                    }
                                }
                                live.sync_fingerprint = None;
                                if Self::codebase_workspace(&live, workspace) {
                                    let mut scope = Self::sync_folder_scope(&live, workspace, path, &ticket)?;
                                    if scope["governed"] == true
                                        || scope["directories"].as_array().is_none_or(Vec::is_empty)
                                    {
                                        return self.sync_folders_view(&mut live, &ticket);
                                    }
                                    scope["mode"] = json!("add");
                                    folder_scope = scope;
                                }
                            }
                            let mut value = self.workspace_view(&live, &ticket)?;
                            value["sync_folder_scope"] = folder_scope;
                            if let Some(error) = classification_error {
                                value["message"] = json!(format!("Folder connected. Could not classify workspace: {error}"));
                            }
                            Ok(value)
                        }
                        Request::SyncFolders { workspace } => {
                            Self::require_workspace(&live, workspace)?;
                            self.sync_folders_view(&mut live, &ticket)
                        }
                        Request::SyncFolderDirectories { workspace, path } => {
                            let scope = Self::sync_folder_scope(&live, workspace, &path, &ticket)?;
                            Ok(json!({"sync_folder_scope":scope,"epoch":ticket.epoch()}))
                        }
                        Request::SaveSyncFolderDirectories { workspace, path, directories } => {
                            let scope = Self::sync_folder_scope(&live, workspace, &path, &ticket)?;
                            let allowed = scope["directories"].as_array().ok_or(Error::Authentication)?;
                            let selected: std::collections::BTreeSet<_> = directories.iter().map(|name| name.to_ascii_lowercase()).collect();
                            if scope["governed"] == true
                                || selected.len() != directories.len()
                                || directories.iter().any(|name| !allowed.contains(&json!(name)))
                            {
                                return Err(Error::Invalid("Reload the available directories and choose again".into()));
                            }
                            let store = live.store.as_mut().ok_or(Error::Revoked)?;
                            store.set_sync_root_directories(&path, &directories, &ticket)?;
                            let mut value = self.sync_folders_view(&mut live, &ticket)?;
                            value["sync_folder_scope"] = Value::Null;
                            Ok(value)
                        }
                        Request::DisconnectSyncFolder { workspace, path } => {
                            Self::require_workspace(&live, workspace)?;
                            let store = live.store.as_mut().ok_or(Error::Revoked)?;
                            let roots = store.sync_roots(&ticket)?;
                            if !roots.contains(&path) {
                                return Err(Error::Invalid("This folder is no longer connected".into()));
                            }
                            let documents: Vec<_> = store.list(&ticket)?.into_iter().filter(|doc| {
                                let source = std::path::Path::new(&doc.source_path);
                                folder_sync::under(source, std::path::Path::new(&path))
                                    && !roots.iter().filter(|root| **root != path).any(|root| folder_sync::under(source, std::path::Path::new(root)))
                            }).map(|doc| doc.id).collect();
                            store.disconnect_sync_root(&path, &documents, &ticket)?;
                            self.workspace_view(&live, &ticket)
                        }
                        Request::Import => {
                            if live.store.is_none() {
                                return Err(Error::Invalid("Select a workspace".into()));
                            }
                            #[cfg(feature = "ui-test")]
                            let fixture =
                                std::env::var_os("LOKLM_NATIVE_TEST_PICK_FILE").map(PathBuf::from);
                            #[cfg(not(feature = "ui-test"))]
                            let fixture: Option<PathBuf> = None;
                            let picked = if let Some(path) = fixture {
                                let test_root = self.root.parent().ok_or(Error::Revoked)?;
                                if !test_root
                                    .file_name()
                                    .is_some_and(|n| n.to_string_lossy().starts_with("native-ui-"))
                                    || !std::fs::canonicalize(&path)?
                                        .starts_with(std::fs::canonicalize(test_root)?)
                                {
                                    return Err(Error::Revoked);
                                }
                                vec![path]
                            } else {
                                app.dialog()
                                    .file()
                                    .set_title("Import document")
                                    .add_filter(
                                        "Text, Markdown, HTML source, PDF and DOCX",
                                        &document_revisions::supported_extensions(),
                                    )
                                    .blocking_pick_files()
                                    .unwrap_or_default()
                                    .into_iter()
                                    .map(|p| p.into_path())
                                    .collect::<std::result::Result<Vec<_>, _>>()
                                    .map_err(|_| Error::Invalid("File path".into()))?
                            };
                            import_documents(&mut live, picked, &ticket)
                        }
                        Request::ImportDropped { workspace } => {
                            Self::require_workspace(&live, workspace)?;
                            let batch = self.dropped_documents.lock().map_err(|_| Error::Revoked)?.take();
                            let paths = batch.filter(|batch| batch.epoch == ticket.epoch() && batch.workspace == workspace)
                                .map_or_else(Vec::new, |batch| batch.paths);
                            import_documents(&mut live, paths, &ticket)
                        }
                        Request::RetryFailedImports { workspace } => {
                            Self::require_workspace(&live, workspace)?;
                            let paths = live.store.as_ref().ok_or(Error::Revoked)?
                                .list(&ticket)?.into_iter().filter(|document| document.status == "failed" && document.chunk_count == 0)
                                .take(128).map(|document| PathBuf::from(document.source_path)).collect();
                            import_documents(&mut live, paths, &ticket)
                        }
                        Request::Search { query, sort, added_after } => {
                            let hits = live
                                .store
                                .as_ref()
                                .ok_or(Error::Invalid("Select a workspace".into()))?
                                .search_library(&query, added_after, sort, &ticket)?;
                            Ok(json!({"hits":hits,"mode":"lexical","epoch":ticket.epoch()}))
                        }
                        Request::WorkspaceStorage { workspace } => {
                            Self::require_workspace(&live, workspace)?;
                            let store = live.store.as_ref().ok_or(Error::Revoked)?;
                            let (documents, source_bytes, metadata_bytes) = store.storage_details(&ticket)?;
                            let (stored_vectors, vector_bytes) = store.native_vector_storage(&ticket)?;
                            let vector_file = store.plaintext_vector_file_bytes(&ticket)?;
                            Ok(json!({"documents":documents,"sourceBytes":source_bytes,
                                "databaseBytes":metadata_bytes,"storedNativeVectors":stored_vectors,
                                "vectorPayloadBytes":vector_bytes,"plaintextVectorFileBytes":vector_file,
                                "atRestBytes":metadata_bytes+vector_file.unwrap_or(0),
                                "openBytes":metadata_bytes+vector_file.unwrap_or(0),
                                "estDecryptOnOpenMs":vector_file.map(|_| 0)}))
                        }
                        Request::DiscoverGpu { workspace } => {
                            if live.workspace != workspace {
                                return Err(Error::Revoked);
                            }
                            // Retire the server-issued revision before any fallible native work.
                            live.retire_gpu()?;
                            let devices = loklm_inference::enumerate_gpu_devices(&ticket)?;
                            ticket.check()?;
                            live.gpu.devices = devices;
                            live.gpu.epoch = Some(ticket.epoch());
                            live.gpu.workspace = workspace;
                            Ok(
                                json!({"status":self.status(&live),"message":"Choose a GPU from the list"}),
                            )
                        }
                        Request::SelectGpu {
                            revision,
                            backend,
                            registry_index,
                            workspace,
                        } => {
                            if live.workspace != workspace {
                                return Err(Error::Revoked);
                            }
                            live.gpu.validate(revision, ticket.epoch(), workspace)?;
                            let device = DeviceId {
                                backend: gpu_backend(&backend)?,
                                ordinal: registry_index,
                            };
                            validate_gpu_member(live.gpu.devices.iter().map(|d| d.id()), device)?;
                            ticket.check()?;
                            // Every explicit reselection retires old loaded models, never stored rows.
                            live.gpu.commit_selection(device)?;
                            live.unload_models();
                            Ok(json!({"status":self.status(&live),"message":"GPU selected"}))
                        }
                        Request::SetGeneratorOnDemand { enabled } => {
                            let path = if enabled {
                                let path = live.generator_source.as_deref()
                                    .ok_or_else(|| Error::Invalid("Load the pinned generation model before enabling on-demand use".into()))?;
                                validate_on_demand_path(path)?;
                                Some(path.to_str().ok_or_else(|| Error::Invalid("Model path must be valid Unicode".into()))?.to_owned())
                            } else {
                                None
                            };
                            let vault = live.vault.as_mut().ok_or(Error::Revoked)?;
                            let kv = vault.body["kv"].as_object_mut().ok_or(Error::Authentication)?;
                            let previous = kv.remove("native.generatorPath");
                            if let Some(path) = path {
                                kv.insert("native.generatorPath".into(), json!(path));
                            }
                            if let Err(error) = ticket.check().and_then(|_| vault.persist(&self.root.join("loklm.vault"))) {
                                if let Some(previous) = previous {
                                    vault.body["kv"]["native.generatorPath"] = previous;
                                } else {
                                    vault.body["kv"].as_object_mut().unwrap().remove("native.generatorPath");
                                }
                                return Err(error);
                            }
                            Ok(json!({"status":self.status(&live),"message":"Model preference saved"}))
                        }
                        Request::LoadModel {
                            kind,
                            gpu_revision,
                            workspace,
                        } => {
                            if live.workspace != workspace {
                                return Err(Error::Revoked);
                            }
                            let device =
                                live.gpu
                                    .load_device(gpu_revision, ticket.epoch(), workspace)?;
                            let (kind, filename, requested_layers) = model_profile(&kind)?;
                            if matches!(kind, loklm_inference::ModelKind::BgeReranker)
                                && live.vault.as_ref().ok_or(Error::Revoked)?
                                    .desktop_settings()?.reranker_enabled == Some(false)
                            {
                                return Err(Error::Invalid("Reranking is disabled in Settings".into()));
                            }
                            #[cfg(feature = "ui-test")]
                            let fixture = std::env::var_os("LOKLM_NATIVE_TEST_MODELS_DIR")
                                .filter(|p| !p.is_empty())
                                .map(|p| PathBuf::from(p).join(filename));
                            #[cfg(not(feature = "ui-test"))]
                            let fixture: Option<PathBuf> = None;
                            let path = match fixture {
                                Some(p) => Some(p),
                                None => app
                                    .dialog()
                                    .file()
                                    .set_title(format!("Select {filename}"))
                                    .add_filter("GGUF", &["gguf"])
                                    .blocking_pick_file()
                                    .map(|p| p.into_path())
                                    .transpose()
                                    .map_err(|_| Error::Invalid("Model path".into()))?,
                            };
                            if let Some(path) = path {
                                // Release only our own idle slot; no shared service is contacted.
                                if matches!(kind, loklm_inference::ModelKind::Qwen4B) {
                                    live.generator = None;
                                    live.generator_source = None;
                                } else if matches!(kind, loklm_inference::ModelKind::BgeReranker) {
                                    live.reranker = None;
                                } else {
                                    live.embedder = None;
                                }
                                ticket.check()?;
                                let model = loklm_inference::Model::load_on_gpu(
                                    &path,
                                    kind,
                                    loklm_inference::GpuLoadRequest {
                                        device,
                                        requested_layers,
                                    },
                                    &ticket,
                                )?;
                                // Native admission/placement validates selection again; late results
                                // must not publish a model into a cancelled or locked session.
                                ticket.check()?;
                                if matches!(kind, loklm_inference::ModelKind::Qwen4B) {
                                    live.generator = Some(Arc::new(model));
                                    live.generator_source = Some(path);
                                } else if matches!(kind, loklm_inference::ModelKind::BgeReranker) {
                                    live.reranker = Some(model);
                                } else {
                                    live.embedder = Some(model);
                                }
                            } else {
                                return Ok(json!({"message":"Model selection cancelled"}));
                            }
                            Ok(json!({"message":"Model loaded","status":self.status(&live)}))
                        }
                        Request::UnloadModels => {
                            live.unload_models();
                            Ok(json!({"message":"Models unloaded","status":self.status(&live)}))
                        }
                        Request::SummarizeDocument { workspace, document_id } => {
                            Self::require_workspace(&live, workspace)?;
                            let summary = Self::document_summary(&mut live,document_id,None,&ticket)?;
                            Ok(json!({"summary":summary.summary,"epoch":ticket.epoch()}))
                        }
                        Request::TranslationLanguages => Ok(
                            json!({"languages":loklm_core::translation::LANGUAGES.iter().map(|(code,name)|json!({"code":code,"name":name})).collect::<Vec<_>>()}),
                        ),
                        Request::TranslationDocumentText {
                            workspace,
                            document_id,
                        } => {
                            Self::require_workspace(&live, workspace)?;
                            let (title, text) = live
                                .store
                                .as_ref()
                                .ok_or(Error::Revoked)?
                                .translation_document_text(document_id, &ticket)?;
                            Ok(
                                json!({"title":title,"text":text,"document_id":document_id,"workspace":workspace,"epoch":ticket.epoch()}),
                            )
                        }
                        Request::TranslateText {
                            text,
                            target,
                            locale,
                            strip_citations,
                            stream,
                        } => {
                            use loklm_core::translation;
                            let text = Zeroizing::new(if strip_citations {
                                loklm_core::citation_markers::strip_citation_markers(&text)
                            } else {
                                text
                            });
                            translation::admit(&text, &target)
                                .map_err(|e| Error::Invalid(e.to_string()))?;
                            if locale.len() > 80 {
                                return Err(Error::Invalid("Invalid sentence locale".into()));
                            }
                            let started = Instant::now();
                            let blank = loklm_core::writing::source(&text).is_err();
                            let model = if blank {
                                None
                            } else {
                                Some(live.generation_model(&ticket)?.ok_or_else(||Error::Invalid("model_not_ready: Load the selected generation model in Settings first.".into()))?)
                            };
                            let plan =
                                translation::prepare_with_locale(&text, &target, 4096, &locale)
                                    .map_err(|e| Error::Invalid(e.to_string()))?;
                            let window = app.get_webview_window("main").ok_or(Error::Revoked)?;
                            let stream = stream.channel_on::<_, Value>(window.as_ref().clone());
                            let progress = |completed| -> Result<()> {
                                ticket.check()?;
                                stream.send(json!({"completed":completed,"total":plan.requests.len(),"epoch":ticket.epoch()})).map_err(|_|Error::Revoked)?;
                                ticket.check()
                            };
                            progress(0)?;
                            let mut output = Zeroizing::new(Vec::<String>::new());
                            let mut bytes = 0usize;
                            let mut provider = None;
                            for chunk in &plan.requests {
                                ticket.check()?;
                                let (raw, used) = live.generate_utility(
                                    model.as_ref().ok_or(Error::Revoked)?,
                                    &ticket,
                                    |generator| generator.generate_translation(
                                        translation::SYSTEM_PROMPT,
                                        &chunk.prompt,
                                        chunk.max_tokens,
                                        &ticket,
                                    ),
                                )?;
                                let raw = Zeroizing::new(raw);
                                provider = Some(match provider {
                                    Some(previous) if previous != used => "mixed-fallback",
                                    _ => used,
                                });
                                bytes = bytes.saturating_add(raw.len());
                                if bytes > 16 * 1024 * 1024 {
                                    return Err(Error::Invalid(
                                        "Translation output exceeds 16 MiB".into(),
                                    ));
                                }
                                output.push(raw.to_string());
                                progress(output.len())?;
                            }
                            let result = Zeroizing::new(
                                plan.finish(&output)
                                    .map_err(|e| Error::Invalid(e.to_string()))?,
                            );
                            ticket.check()?;
                            Ok(
                                json!({"translation":{"text":result.as_str(),"detected":plan.detected,"sentences":plan.sentences,"ms":if blank {0}else{started.elapsed().as_millis()},"provider":provider},"epoch":ticket.epoch()}),
                            )
                        }
                        Request::SaveTranslation {
                            workspace,
                            title,
                            text,
                            target,
                        } => {
                            Self::require_workspace(&live, workspace)?;
                            let text = Zeroizing::new(text);
                            if title.encode_utf16().count() > 4096 {
                                return Err(Error::Invalid(
                                    "Translation title exceeds limit".into(),
                                ));
                            }
                            let title = loklm_core::translation::saved_title(&title, &target)
                                .map_err(|e| Error::Invalid(e.to_string()))?;
                            let Live { store, embedder, vault, .. } = &mut *live;
                            let store = store.as_mut().ok_or(Error::Revoked)?;
                            // Source commit deliberately precedes indexing. Cancel/lock after
                            // this point can suppress the reply but cannot lose the only copy.
                            let id = store.create_generated_markdown(&title, &text, &ticket)?;
                            let indexing = (|| -> Result<()> {
                                let revision = store.document_revision(id, &ticket)?;
                                let chunks =
                                    loklm_core::chunking::chunk_markdown_checked(&text, &ticket)?;
                                store.revise_document(
                                    &revision,
                                    RevisionMode::Reindex,
                                    RevisionInput {
                                        source_bytes: text.as_bytes(),
                                        chunks: Some(&chunks),
                                        source_mtime: None,
                                    },
                                    &ticket,
                                )?;
                                Ok(())
                            })();
                            ticket.check()?;
                            // The original import pipeline embeds every saved document. The
                            // native app embeds only the new document, and only while an
                            // embedding model is already loaded; it never loads one here.
                            let embedding = if indexing.is_ok() {
                                embedding_provider::Embedder::selected(vault.as_ref().ok_or(Error::Revoked)?, embedder.as_ref())
                                    .and_then(|model| model.as_ref().map(|model| Self::embed_documents(store, model, &[id], &ticket)).transpose())
                            } else {
                                Ok(None)
                            };
                            if matches!(embedding, Err(Error::Revoked)) {
                                return Err(Error::Revoked);
                            }
                            ticket.check()?;
                            let message = match (indexing, embedding) {
                                (Err(e), _) => format!("Saved source safely; indexing failed: {e}. Reindex the new document to retry."),
                                (Ok(()), Ok(Some(count))) => format!("Saved as a new document and embedded {count} passages for semantic search."),
                                (Ok(()), Ok(None)) => "Saved as a new document. Load an embedding model and index the workspace to add semantic search.".to_owned(),
                                (Ok(()), Err(e)) => format!("Saved as a new document; embedding failed: {e}. Index the workspace to retry."),
                            };
                            Ok(
                                json!({"saved_title":title,"saved_document":id,"documents":store.list(&ticket)?,"message":message,"epoch":ticket.epoch()}),
                            )
                        }
                        Request::WriteText { text, mode } => {
                            use loklm_core::writing;
                            let text = Zeroizing::new(text);
                            let writing_error = |error: writing::WritingError| {
                                Error::Invalid(format!("{}: {error}", error.code()))
                            };
                            writing::source(&text).map_err(writing_error)?;
                            let model = live.generation_model(&ticket)?.ok_or_else(|| Error::Invalid(
                                "model_not_ready: Load the selected generation model in Settings first.".into()
                            ))?;
                            let (plan, detected) =
                                writing::prepare_native_rewrite(&text, mode, 8192)
                                    .map_err(writing_error)?;
                            ticket.check()?;
                            // The original generateRaw ran inside the shared chat session and
                            // inherited whatever system prompt the last chat turn left there;
                            // before any turn that is the persisted answer-language baseline in
                            // document mode. The rewrite instruction itself follows the detected
                            // text language. Configurable providers remain a separate gate.
                            let baseline = live
                                .vault
                                .as_ref()
                                .ok_or(Error::Revoked)?
                                .response_language();
                            let system = writing_session_prompt(live.session_prompt, baseline);
                            let (raw, provider) = live.generate_utility(
                                &model,
                                &ticket,
                                |generator| generator.generate_session_utility(
                                    system,
                                    &plan.prompt,
                                    plan.max_tokens,
                                    &ticket,
                                ),
                            )?;
                            let raw = Zeroizing::new(raw);
                            let result =
                                writing::finish(&raw, detected, mode).map_err(writing_error)?;
                            ticket.check()?;
                            let mut result = serde_json::to_value(result)?;
                            result["provider"] = json!(provider);
                            Ok(json!({"writing":result,"epoch":ticket.epoch()}))
                        }
                        Request::CopyText { text } => {
                            // Same bound as a published answer; the original renderer wrote
                            // the exact result string through the WebView clipboard API.
                            if text.is_empty() || text.len() > 1_048_576 {
                                return Err(Error::Invalid(
                                    "Clipboard text must contain 1–1048576 bytes".into(),
                                ));
                            }
                            clipboard::write_text(&text)?;
                            Ok(json!({"copied":true,"epoch":ticket.epoch()}))
                        }
                        Request::TranscribeAudio { options, stream, multiple, recording } => {
                            options.validate()?;
                            let recording = if let Some(data) = recording {
                                let data = Zeroizing::new(data);
                                if multiple || data.len() > 12 * 1024 * 1024 {
                                    return Err(Error::Invalid("Microphone recording exceeds its size limit".into()));
                                }
                                let bytes = Zeroizing::new(loklm_core::crypto::decode(&data)?);
                                if bytes.is_empty() || bytes.len() > 8 * 1024 * 1024 {
                                    return Err(Error::Invalid("Microphone recording is empty or too large".into()));
                                }
                                let mut recording = tempfile::NamedTempFile::new()?;
                                std::io::Write::write_all(recording.as_file_mut(), &bytes)?;
                                Some(recording)
                            } else {
                                None
                            };
                            let files: Vec<PathBuf> = if let Some(recording) = &recording {
                                vec![recording.path().to_owned()]
                            } else {
                                let picker = app.dialog().file()
                                    .set_title(if multiple {"Select audio files to queue"} else {"Select audio to transcribe"})
                                    .add_filter("Audio and video", &["wav","mp3","m4a","aac","flac","ogg","opus","webm","mp4","mkv","aiff","wma"]);
                                let picked = if multiple {
                                    picker.blocking_pick_files().unwrap_or_default()
                                } else {
                                    picker.blocking_pick_file().into_iter().collect()
                                };
                                picked.into_iter().map(|file| file.into_path()
                                    .map_err(|_|Error::Invalid("Audio file path".into())))
                                    .collect::<Result<_>>()?
                            };
                            ticket.check()?;
                            if files.is_empty() {return Ok(json!({"cancelled":true}));}
                            if files.len() > 8 {return Err(Error::Invalid("Select up to eight audio files".into()));}
                            let window = app.get_webview_window("main").ok_or(Error::Revoked)?;
                            let stream = stream.channel_on::<_, Value>(window.as_ref().clone());
                            let total = files.len();
                            let mut completed = Vec::new();
                            let mut output_size = 0usize;
                            for (index, file) in files.into_iter().enumerate() {
                                ticket.check()?;
                                let name = file.file_name().unwrap_or_default().to_string_lossy();
                                let transcript = speech::transcribe(&file, options.clone(), &ticket, |phase,progress,partial| {
                                    ticket.check()?;
                                    stream.send(json!({"phase":phase,"progress":progress,"index":index+1,"total":total,
                                        "transcript": if multiple { None } else { partial },
                                    })).map_err(|_|Error::Revoked)
                                });
                                ticket.check()?;
                                if !multiple {
                                    return Ok(json!({"transcript":transcript?,"epoch":ticket.epoch()}));
                                }
                                match transcript {
                                    Ok(value) => {
                                        let size = serde_json::to_vec(&value)?.len();
                                        if output_size.saturating_add(size) <= 8 * 1024 * 1024 {
                                            output_size += size;
                                            completed.push(json!({"name":name,"transcript":value}));
                                        } else {
                                            completed.push(json!({"name":name,"error":"Queue result exceeds 8 MiB"}));
                                        }
                                    }
                                    Err(error) => completed.push(json!({"name":name,"error":error.to_string()})),
                                }
                            }
                            Ok(json!({"queue":completed,"epoch":ticket.epoch()}))
                        }
                        Request::ExportTranscript { segments, format } => {
                            let extension = format.extension();
                            let path = app.dialog().file().set_title("Export transcript")
                                .set_file_name(format!("transcript.{extension}")).add_filter("Transcript", &[extension])
                                .blocking_save_file().map(|path| path.into_path()).transpose()
                                .map_err(|_| Error::Invalid("Transcript path".into()))?;
                            if let Some(path)=path {
                                speech::export(&path,format,&segments,&ticket)?;
                                Ok(json!({"exported":true}))
                            } else {
                                Ok(json!({"cancelled":true}))
                            }
                        }
                        Request::SaveTranscript { workspace, text, markdown } => {
                            Self::require_workspace(&live, workspace)?;
                            let text = Zeroizing::new(text);
                            let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
                                .map_err(|_|Error::Invalid("System clock is invalid".into()))?.as_millis();
                            let (ext,mime) = if markdown {("md","text/markdown")} else {("txt","text/plain")};
                            let title = format!("transcript-{time}.{ext}");
                            let store = live.store.as_mut().ok_or(Error::Revoked)?;
                            let id = store.create_generated_text(&title,&text,markdown,&ticket)?;
                            let indexing = (|| {
                                let revision = store.document_revision(id,&ticket)?;
                                let chunks = document_revisions::parse(text.as_bytes(),mime,&ticket)?;
                                store.revise_document(&revision,RevisionMode::Reindex,RevisionInput {
                                    source_bytes:text.as_bytes(),chunks:Some(&chunks),source_mtime:None
                                },&ticket)
                            })();
                            ticket.check()?;
                            let message = match indexing {
                                Ok(_) => "Transcript saved to the library.".into(),
                                Err(error) => format!("Transcript saved, but passage indexing failed: {error}. Reindex the document to retry.")
                            };
                            Ok(json!({"saved_document":id,"documents":store.list(&ticket)?,"message":message}))
                        }
                        Request::Index => {
                            let Live { store, embedder, vault, .. } = &mut *live;
                            let model = embedding_provider::Embedder::selected(vault.as_ref().ok_or(Error::Revoked)?, embedder.as_ref())?
                                .ok_or(Error::Invalid("Load an embedding model first".into()))?;
                            let fingerprint = model.fingerprint()?;
                            let store = store
                                .as_mut()
                                .ok_or(Error::Invalid("Select a workspace".into()))?;
                            store.initialize_native_index(&ticket)?;
                            store.preflight_pending_inputs(&fingerprint, &ticket)?;
                            let count = Self::embed_documents(store, &model, &[], &ticket)?;
                            Ok(
                                json!({"message":format!("Indexed {count} passages. Completed chunks are restart checkpoints.")}),
                            )
                        }
                        Request::Ask {
                            workspace,
                            conversation,
                            query,
                            language,
                            stream,
                        } => {
                            Self::require_workspace(&live, workspace)?;
                            if conversation != live.conversation {
                                return Err(Error::Revoked);
                            }
                            let window = app.get_webview_window("main").ok_or(Error::Revoked)?;
                            let stream = stream.channel_on::<_, String>(window.as_ref().clone());
                            use loklm_core::{
                                qa,
                                retrieval::{RankedHit, fuse_rrf},
                            };
                            if query.trim().is_empty() || query.len() > 4096 {
                                return Err(Error::Invalid(
                                    "Question must contain 1–4096 bytes".into(),
                                ));
                            }
                            let language = language.unwrap_or_else(|| live.vault.as_ref().unwrap().response_language_for_query(&query));
                            let conversation = if let Some(id) = conversation {
                                id
                            } else {
                                let id = live
                                    .store
                                    .as_mut()
                                    .ok_or(Error::Revoked)?
                                    .create_conversation("", &ticket)?;
                                live.conversation = Some(id);
                                id
                            };
                            let scope = live
                                .store
                                .as_ref()
                                .unwrap()
                                .conversation_page(conversation, None, &ticket)?
                                .conversation
                                .active_document_ids;
                            let history = live
                                .store
                                .as_ref()
                                .unwrap()
                                .conversation_history(conversation, &ticket)?;
                            let codebase =
                                live.vault.as_ref().unwrap().body["manifest"]["workspaces"]
                                    .as_array()
                                    .and_then(|entries| {
                                        entries.iter().find(|w| w["id"].as_u64() == Some(workspace))
                                    })
                                    .is_some_and(|w| w["type"] == "codebase");
                            // Original QAService default: standalone bundled native
                            // retrieval uses checked generation; history/codebase keep
                            // their existing prompt contracts.
                            let checked = history.is_empty() && !codebase;
                            // Preserve the user's question before retrieval/generation,
                            // just as the original chat:stream admission does.
                            live.store.as_mut().unwrap().append_user_message(
                                conversation,
                                &query,
                                &ticket,
                            )?;
                            let mut partial = Zeroizing::new(String::new());
                            let mut offered_sources = Vec::new();
                            // QAService.setLanguage/setCodebaseMode ran before every ask,
                            // whether or not the model was loaded; the checked route set
                            // document mode, which `checked` already implies here.
                            let mut session_turn = None;
                            let outcome = (|| -> Result<Value> {
                                use loklm_core::query_router as router;
                                if let Some((intent, theme)) = router::corpus_intent(&query) {
                                    let store = live.store.as_ref().ok_or(Error::Revoked)?;
                                    let documents = store.corpus_documents(&theme,&scope,&ticket)?;
                                    let sources = documents.iter().take(router::CORPUS_LIMIT)
                                        .filter_map(|doc|doc.first_chunk)
                                        .map(|chunk|store.source(chunk,&ticket)).collect::<Result<Vec<_>>>()?;
                                    let answer=router::render_corpus(language,intent,&theme,&documents,!scope.is_empty());
                                    let citations=loklm_core::citation_markers::find_citation_matches(&answer);
                                    ticket.check()?;
                                    stream.send(answer.clone()).map_err(|_|Error::Revoked)?;
                                    return Ok(json!({"answer":answer,"citations":citations,"hits":sources,"mode":"corpus","answer_route":"corpus","epoch":ticket.epoch()}));
                                }
                                if std::env::var("LOKLM_EVIDENCE_ASSESSMENT").as_deref() == Ok("1")
                                {
                                    return Err(Error::Unsupported(
                                        "Experimental evidence-assessment routing is not migrated"
                                            .into(),
                                    ));
                                }
                                let pins = live.store.as_ref().ok_or(Error::Revoked)?.pinned_documents(&scope,&ticket)?;
                                let mut summary = None;
                                if router::summary_intent(&query) {
                                    let store=live.store.as_ref().ok_or(Error::Revoked)?;
                                    let documents=store.list(&ticket)?.into_iter().map(|doc|(doc.id,doc.title));
                                    let fallback = if let [only]=pins.as_slice(){Some(*only)}else{None};
                                    if let Some(document)=router::summary_target(&query,documents,&scope,fallback) {
                                        match Self::document_summary(&mut live,document,Some((language,codebase)),&ticket) {
                                            Ok(calculated) => summary=Some((document,calculated)),
                                            Err(Error::Revoked) => return Err(Error::Revoked),
                                            Err(_) => {}
                                        }
                                    }
                                }
                                let summary_scope = summary.as_ref().map(|(id,_)|[*id]);
                                let search_scope = summary_scope.as_ref().map_or(scope.as_slice(), |ids|ids.as_slice());
                                let store = live
                                    .store
                                    .as_ref()
                                    .ok_or(Error::Invalid("Select a workspace".into()))?;
                                let retrieval_query = if summary.is_none() {
                                    router::contextualize(&history, &query, |probe| {
                                        store.search_scoped(probe, 1, search_scope, &ticket)
                                            .map(|hits| hits.first().map_or(0.0, |hit| hit.score))
                                    })?
                                } else {
                                    query.clone()
                                };
                                let lexical = store.search_scoped(&retrieval_query, 16, search_scope, &ticket)?;
                                let mut hits = lexical.clone();
                                let mut mode = "lexical";
                                let vault = live.vault.as_ref().ok_or(Error::Revoked)?;
                                let reranker = reranking_provider::Reranker::selected(vault, live.reranker.as_ref());
                                if let Some(model) = embedding_provider::Embedder::selected(
                                    vault, live.embedder.as_ref()
                                )? {
                                    let fingerprint = model.fingerprint()?;
                                    store.initialize_native_index(&ticket)?;
                                    if !store
                                        .pending_vectors_scoped(&fingerprint, 1, search_scope, &ticket)?
                                        .is_empty()
                                        && summary.is_none()
                                    {
                                        return Err(Error::Invalid(
                                            "Index this workspace with the selected embedder first"
                                                .into(),
                                        ));
                                    }
                                    let vector = model.embed(&retrieval_query, true, codebase, &ticket)?;
                                    let dense = store.dense_provider_scoped(
                                        &vector,
                                        &fingerprint,
                                        16,
                                        search_scope,
                                        model.dimensions(),
                                        &ticket,
                                    )?;
                                    // A dense-only score is not a calibrated relevance gate.
                                    // Without a reranker require lexical overlap. Dense-only
                                    // candidates can enter the real reranker when loaded.
                                    if !lexical.is_empty() || reranker.as_ref().is_ok_and(Option::is_some) {
                                        let lex = lexical
                                            .iter()
                                            .map(|h| RankedHit {
                                                chunk_id: h.chunk_id,
                                                score: h.score,
                                            })
                                            .collect();
                                        hits = fuse_rrf(&[(lex, 1.0), (dense, 1.0)], 12)
                                            .into_iter()
                                            .map(|h| store.source(h.chunk_id, &ticket))
                                            .collect::<Result<Vec<_>>>()?;
                                    }
                                    mode = "hybrid-preview-no-reranker";
                                }
                                // Existing conversation document scope must not silently
                                // widen when resuming an Electron conversation.
                                hits.retain(|h| search_scope.is_empty() || search_scope.contains(&h.document_id));
                                if !hits.is_empty() {
                                    let scores = match reranker {
                                        Ok(Some(ref selected)) => {
                                            let documents = hits.iter().map(|hit| hit.text.clone()).collect::<Vec<_>>();
                                            let scores = selected.rank(&retrieval_query, &documents, &ticket);
                                            if matches!(selected, reranking_provider::Reranker::Bundled(_)) {
                                                Ok(Some(scores?))
                                            } else {
                                                scores.map(Some)
                                            }
                                        }
                                        Ok(None) => Ok(None),
                                        Err(error) => Err(error),
                                    };
                                    match scores {
                                        Ok(Some(scores)) => {
                                            for (hit, score) in hits.iter_mut().zip(scores) {
                                                hit.score = score;
                                            }
                                            hits.sort_by(|a, b| {
                                                b.score.total_cmp(&a.score).then(a.chunk_id.cmp(&b.chunk_id))
                                            });
                                            if hits.first().is_some_and(|h| h.score < 0.2) {
                                                hits.truncate(1);
                                            } else {
                                                hits.retain(|h| h.score >= 0.2);
                                            }
                                            mode = "reranked-preview";
                                        }
                                        Ok(None) => (),
                                        Err(Error::Revoked) => return Err(Error::Revoked),
                                        Err(_) => {
                                            if lexical.is_empty() {
                                                hits.clear();
                                            }
                                            mode = "reranker-fallback";
                                        }
                                    }
                                }
                                let top_k = if summary.is_some() {4}else{router::top_k(&query,codebase)};
                                hits.truncate(top_k);
                                let pinned_sources = pins.into_iter().filter(|id|search_scope.is_empty() || search_scope.contains(id))
                                    .take(64).map(|id|{
                                        store.document_page(id,0,None,&ticket).map(|page|page.chunks)
                                    }).collect::<Result<Vec<_>>>()?;
                                if hits.is_empty() && pinned_sources.iter().all(Vec::is_empty) && summary.is_none() {
                                    return Ok(
                                        json!({"answer":qa::refusal(language),"hits":[],"mode":mode}),
                                    );
                                }
                                session_turn = Some((language, codebase));
                                let model = live.generation_model(&ticket)?.ok_or(Error::Invalid(
                                    "Load the Qwen3.5-4B answer model first".into(),
                                ))?;
                                let to_context = |h: &loklm_core::store::SourceHit| {
                                    let passage = qa::Passage {
                                        document_id: h.document_id,
                                        chunk_id: h.chunk_id,
                                        document_title: h.title.clone(),
                                        text: h.text.clone(),
                                        heading_path: h.heading_path.clone(),
                                        page_from: h.page_from.and_then(|p| p.try_into().ok()),
                                        page_to: h.page_to.and_then(|p| p.try_into().ok()),
                                        language: h.language.clone(),
                                        origin: None,
                                    };
                                    loklm_core::context_budget::ContextHit::try_from(serde_json::to_value(passage)?)
                                };
                                let summary_route = summary.is_some();
                                let checked = checked
                                    && !summary_route
                                    && matches!(&model, generation_provider::Generator::Bundled(_));
                                // Reuse the original, fixture-tested complete-context
                                // allocator rather than invent a separate history cap.
                                let input = loklm_core::context_budget::ContextInput {
                                    context_tokens: Some(8192.0),
                                    question: query.clone(),
                                    language,
                                    codebase,
                                    history: history.clone(),
                                    hits: hits
                                        .iter()
                                        .map(to_context)
                                        .collect::<std::result::Result<Vec<_>, serde_json::Error>>(
                                        )?,
                                    pinned_groups: pinned_sources.iter().map(|group|
                                        group.iter().map(to_context).collect::<std::result::Result<Vec<_>,serde_json::Error>>()
                                    ).collect::<std::result::Result<Vec<_>,serde_json::Error>>()?,
                                    summary: summary.map(|(_,summary)|summary),
                                    answer_mode: checked
                                        .then_some(loklm_core::context_budget::AnswerMode::Checked),
                                };
                                let plan =
                                    loklm_core::context_budget::plan(&input).map_err(|_| {
                                        Error::Invalid(
                                            "Conversation context could not be allocated".into(),
                                        )
                                    })?;
                                let supplied = plan
                                    .hits()
                                    .iter()
                                    .chain(plan.pinned_hits())
                                    .map(|h| h.passage().clone())
                                    .collect::<Vec<_>>();
                                if !plan.fits() || supplied.is_empty() && plan.context_preamble().is_none() {
                                    return Err(Error::Invalid(
                                        "No complete passage fits the context window".into(),
                                    ));
                                }
                                offered_sources = hits
                                    .iter()
                                    .chain(pinned_sources.iter().flatten())
                                    .filter(|h| {
                                        supplied.iter().any(|p| {
                                            p.chunk_id == h.chunk_id
                                                && p.document_id == h.document_id
                                        })
                                    })
                                    .cloned()
                                    .collect();
                                let answer = answers::generate(
                                    &model,
                                    &plan,
                                    &query,
                                    language,
                                    codebase,
                                    &ticket,
                                    |text| {
                                        ticket.check()?;
                                        partial.push_str(text);
                                        stream.send(text.to_owned()).map_err(|_| Error::Revoked)
                                    },
                                );
                                let answer = match answer {
                                    Err(Error::ProviderUnavailable(_))
                                        if partial.is_empty()
                                            && matches!(&model, generation_provider::Generator::Ollama(_)) =>
                                    {
                                        if let Some(bundled) = live.bundled_generation(&ticket)? {
                                            answers::generate(&bundled, &plan, &query, language, codebase, &ticket, |text| {
                                                ticket.check()?;
                                                partial.push_str(text);
                                                stream.send(text.to_owned()).map_err(|_| Error::Revoked)
                                            })?
                                        } else {
                                            let answer = qa::render_fallback(&query, &supplied, language);
                                            qa::validate_citations(&answer, &supplied)?;
                                            ticket.check()?;
                                            stream.send(answer.clone()).map_err(|_| Error::Revoked)?;
                                            answer
                                        }
                                    }
                                    result => result?,
                                };
                                let cited = qa::validate_citations(&answer, &supplied)?;
                                let citations =
                                    loklm_core::citation_markers::find_citation_matches(&answer);
                                let sources = offered_sources
                                    .iter()
                                    .filter(|h| {
                                        cited.iter().any(|c| {
                                            c.chunk_id == h.chunk_id
                                                && c.document_id == h.document_id
                                        })
                                    })
                                    .cloned().collect::<Vec<_>>();
                                Ok(
                                    json!({"answer":answer,"citations":citations,"hits":sources,"mode":mode,"answer_route":if summary_route {"document-summary"}else if checked {"checked-native-bounded128"}else{"ordinary-history-or-codebase"},"epoch":ticket.epoch()}),
                                )
                            })();
                            if let Some(turn) = session_turn {
                                live.session_prompt = Some(turn);
                            }
                            match outcome {
                                Ok(answer) => {
                                    let sources: Vec<loklm_core::store::SourceHit> =
                                        serde_json::from_value(answer["hits"].clone())?;
                                    live.store.as_mut().unwrap().append_assistant_message(
                                        conversation,
                                        answer["answer"].as_str().ok_or(Error::Revoked)?,
                                        &sources,
                                        &ticket,
                                    )?;
                                    let mut value = self.workspace_view(&live, &ticket)?;
                                    for (key, item) in answer.as_object().unwrap() {
                                        value[key] = item.clone();
                                    }
                                    Ok(value)
                                }
                                Err(error) => {
                                    // Cancel can persist an interrupted turn while the
                                    // same session is open; lock must never reopen a
                                    // revoked epoch to publish or save late output.
                                    if let Ok(save_ticket) = self.sessions.ticket()
                                        && save_ticket.epoch() == ticket.epoch()
                                    {
                                        let note = match (language, matches!(error, Error::Revoked))
                                        {
                                            (qa::Language::En, true) => "Answer interrupted.",
                                            (qa::Language::De, true) => {
                                                "Antwort wurde unterbrochen."
                                            }
                                            (qa::Language::En, false) => {
                                                "The answer could not be completed."
                                            }
                                            (qa::Language::De, false) => {
                                                "Die Antwort konnte nicht abgeschlossen werden."
                                            }
                                        };
                                        if !partial.is_empty() {
                                            partial.push_str("\n\n");
                                        }
                                        partial.push_str(&format!("_[{note}]_"));
                                        live.store.as_mut().unwrap().append_assistant_message(
                                            conversation,
                                            &partial,
                                            &offered_sources,
                                            &save_ticket,
                                        )?;
                                    }
                                    Err(error)
                                }
                            }
                        }
                        Request::Source {
                            chunk_id,
                            workspace,
                        } => {
                            if live.workspace != Some(workspace) {
                                return Err(Error::Revoked);
                            }
                            let store = live.store.as_ref().ok_or(Error::Revoked)?;
                            let source = store.source(chunk_id, &ticket)?;
                            let page = store.document_page(
                                source.document_id,
                                0,
                                Some(chunk_id),
                                &ticket,
                            )?;
                            let revision =
                                Self::reader_revision_metadata(store, source.document_id, &ticket)?;
                            Ok(
                                json!({"source":source,"document_page":page,"document_revision":revision,"epoch":ticket.epoch()}),
                            )
                        }
                        Request::Document {
                            document_id,
                            workspace,
                            offset,
                        } => {
                            if live.workspace != Some(workspace) {
                                return Err(Error::Revoked);
                            }
                            let page = live.store.as_ref().ok_or(Error::Revoked)?.document_page(
                                document_id,
                                offset,
                                None,
                                &ticket,
                            )?;
                            let revision = Self::reader_revision_metadata(
                                live.store.as_ref().ok_or(Error::Revoked)?,
                                document_id,
                                &ticket,
                            )?;
                            Ok(
                                json!({"source":null,"document_page":page,"document_revision":revision,"epoch":ticket.epoch()}),
                            )
                        }
                        Request::DocumentRevision {
                            document_id,
                            workspace,
                        } => {
                            Self::require_workspace(&live, workspace)?;
                            let snapshot = live
                                .store
                                .as_ref()
                                .ok_or(Error::Revoked)?
                                .document_revision(document_id, &ticket)?;
                            Ok(
                                json!({"document_revision":Self::revision_metadata(&snapshot),"epoch":ticket.epoch()}),
                            )
                        }
                        Request::RefreshDocument {
                            document_id,
                            workspace,
                            revision,
                        } => self.revise_document(
                            &mut live,
                            app,
                            (document_id, workspace, &revision),
                            "refresh",
                            &ticket,
                        ),
                        Request::ReindexDocument {
                            document_id,
                            workspace,
                            revision,
                        } => self.revise_document(
                            &mut live,
                            app,
                            (document_id, workspace, &revision),
                            "reindex",
                            &ticket,
                        ),
                        Request::ReplaceDocumentSource {
                            document_id,
                            workspace,
                            revision,
                        } => self.revise_document(
                            &mut live,
                            app,
                            (document_id, workspace, &revision),
                            "replace",
                            &ticket,
                        ),
                        Request::RemoveDocument {
                            document_id,
                            workspace,
                        } => {
                            if live.workspace != Some(workspace) {
                                return Err(Error::Revoked);
                            }
                            live.store
                                .as_mut()
                                .ok_or(Error::Revoked)?
                                .remove_document(document_id, &ticket)?;
                            let mut value = self.workspace_view(&live, &ticket)?;
                            value["removed_document"] = json!(document_id);
                            value["message"] =
                                json!("Removed from this library. The original file is unchanged.");
                            Ok(value)
                        }
                        _ => unreachable!(),
                    }
                })();
                *self.active.lock().map_err(|_| Error::Revoked)? = None;
                ticket.check()?;
                result
            }
        }
    }
}
fn globally_retires_quiz(request: &Request) -> bool {
    matches!(request, Request::Close | Request::Lock | Request::Cancel)
}
/// The original Writing call ran on the shared chat session: its system prompt
/// was the one the last chat turn set (`setLanguage`/`setCodebaseMode`), or the
/// persisted answer-language baseline in document mode before any turn. Depth is
/// the original `standard` for the 4B profile at this 8192-token window.
fn writing_session_prompt(
    session: Option<(loklm_core::qa::Language, bool)>,
    baseline: loklm_core::qa::Language,
) -> &'static str {
    let (language, codebase) = session.unwrap_or((baseline, false));
    loklm_core::qa::system_prompt(language, loklm_core::qa::Depth::Standard, codebase)
}
#[tauri::command]
async fn dispatch(
    input: Request,
    state: State<'_, Arc<Runtime>>,
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
) -> std::result::Result<Value, String> {
    if window.label() != "main" {
        return Err("Unauthorized window".into());
    }
    if let Request::ProbeLocalProvider { port } = &input {
        let ticket = state.sessions.ticket().map_err(|error| error.to_string())?;
        return provider_diagnostics::probe_ollama(*port, &ticket).await.map_err(|error| error.to_string());
    }
    if matches!(input, Request::ProbeSavedOllamaEndpoint) {
        let ticket = state.sessions.ticket().map_err(|error| error.to_string())?;
        let settings = {
            let live = state.live.lock().map_err(|_| Error::Revoked.to_string())?;
            live.vault.as_ref().ok_or_else(|| Error::Revoked.to_string())?
                .provider_settings().map_err(|error| error.to_string())?
        };
        return provider_diagnostics::probe_endpoint(&settings, &ticket)
            .await.map_err(|error| error.to_string());
    }
    if globally_retires_quiz(&input) {
        quiz::retire(&state);
    }
    if let Request::Quiz {
        workspace,
        request: quiz::Request::Cancel { deck, operation },
    } = &input
    {
        return quiz::cancel(&state, *workspace, *deck, *operation).map_err(|e| e.to_string());
    }
    if matches!(input, Request::Close) {
        window
            .close()
            .map_err(|_| "Could not close window".to_string())?;
        return Ok(json!({"closing":true}));
    }
    if matches!(input, Request::Lock) {
        state.sessions.revoke();
    }
    if matches!(input, Request::Cancel | Request::Lock) {
        state.cancellations.fetch_add(1, Ordering::SeqCst);
        if state.pending_auth.load(Ordering::SeqCst) > 0 {
            state.sessions.revoke();
        }
        if let Ok(active) = state.active.lock()
            && let Some(t) = active.as_ref()
        {
            t.cancel();
        }
    }
    if matches!(input, Request::Cancel) {
        return Ok(json!({"cancelled":true}));
    }
    let state = state.inner().clone();
    let admitted = state.cancellations.load(Ordering::SeqCst);
    let auth_epoch = state.sessions.epoch();
    if let Request::Quiz {
        workspace,
        request:
            quiz::Request::Generate {
                deck,
                revision,
                stream,
            },
    } = input
    {
        return tauri::async_runtime::spawn_blocking(move || {
            quiz::generate(
                state,
                quiz::GenerationInput {
                    workspace,
                    deck,
                    revision,
                    stream,
                },
                app,
                admitted,
                auth_epoch,
            )
        })
        .await
        .map_err(|_| "Quiz operation stopped".to_string())?
        .map_err(|e| e.to_string());
    }
    let auth = if matches!(
        input,
        Request::Register { .. } | Request::Unlock { .. } | Request::Recover { .. } | Request::ImportAccount { .. }
    ) {
        state.pending_auth.fetch_add(1, Ordering::SeqCst);
        Some(AuthGuard(state.clone()))
    } else {
        None
    };
    tauri::async_runtime::spawn_blocking(move || {
        let _auth = auth;
        state.perform(input, &app, admitted, auth_epoch)
    })
    .await
    .map_err(|_| "Operation stopped".to_string())?
    .map_err(|e| e.to_string())
}
fn main() {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|a| a == loklm_documents::HTML_WORKER_ARGUMENT)
    {
        std::process::exit(loklm_documents::html_worker_main());
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|a| a == loklm_documents::DOCX_WORKER_ARGUMENT)
    {
        std::process::exit(loklm_documents::docx_worker_main());
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|a| a == loklm_documents::WORKER_ARGUMENT)
    {
        std::process::exit(loklm_documents::worker_main());
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Preview identifier and data root never discover or open Electron data.
            let root = std::env::var_os("LOKLM_NATIVE_DATA_DIR")
                .map(PathBuf::from)
                .unwrap_or(app.path().app_local_data_dir()?.join("preview-vault"));
            let runtime = Arc::new(Runtime {
                root,
                sessions: Sessions::default(),
                live: Mutex::new(Live {
                    vault: None,
                    store: None,
                    workspace: None,
                    conversation: None,
                    last_activity: Instant::now(),
                    sync_fingerprint: None,
                    failures: vec![],
                    generator: None,
                    generator_source: None,
                    embedder: None,
                    reranker: None,
                    gpu: GpuSession::default(),
                    session_prompt: None,
                }),
                active: Mutex::new(None),
                cancellations: AtomicU64::new(0),
                pending_auth: AtomicUsize::new(0),
                quiz_job: Mutex::new(None),
                quiz_serial: AtomicU64::new(0),
                dropped_documents: Mutex::new(None),
            });
            app.manage(runtime.clone());
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                loop {
                    std::thread::sleep(Duration::from_secs(5));
                    let expired = runtime
                        .live
                        .lock()
                        .map(|v| {
                            v.vault.as_ref().is_some_and(|vault| {
                                let minutes = vault
                                    .desktop_settings()
                                    .unwrap_or_default()
                                    .auto_lock_minutes;
                                minutes > 0
                                    && v.last_activity.elapsed()
                                        >= Duration::from_secs(minutes * 60)
                            })
                        })
                        .unwrap_or(true);
                    if expired {
                        runtime.sessions.revoke();
                        quiz::retire(&runtime);
                        let _ = runtime.perform(
                            Request::Lock,
                            &handle,
                            runtime.cancellations.load(Ordering::SeqCst),
                            runtime.sessions.epoch(),
                        );
                    }
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::DragDrop(event) = event
                && window.label() == "main"
                && let Some(webview) = window.app_handle().get_webview_window("main")
            {
                use tauri::DragDropEvent;
                let runtime = window.state::<Arc<Runtime>>();
                let event_name = match event {
                    DragDropEvent::Enter { .. } => {
                        if let Ok(mut batch) = runtime.dropped_documents.lock() { *batch = None; }
                        "loklm-library-drag-enter"
                    }
                    DragDropEvent::Leave => "loklm-library-drag-leave",
                    DragDropEvent::Drop { paths, .. } => {
                        if let Ok(live) = runtime.live.try_lock()
                            && let Some(workspace) = live.workspace
                            && let Ok(mut batch) = runtime.dropped_documents.lock()
                        {
                            *batch = Some(DroppedDocuments {
                                epoch: runtime.sessions.epoch(), workspace,
                                paths: paths.iter().take(129).cloned().collect(),
                            });
                        }
                        "loklm-library-drag-drop"
                    }
                    _ => return,
                };
                let _ = webview.eval(format!("window.dispatchEvent(new Event('{event_name}'))"));
            }
            if matches!(event, tauri::WindowEvent::CloseRequested { .. }) {
                let runtime = window.state::<Arc<Runtime>>();
                runtime.sessions.revoke();
                if let Ok(active) = runtime.active.lock()
                    && let Some(ticket) = active.as_ref()
                {
                    ticket.cancel();
                }
                quiz::retire(&runtime);
                if let Ok(mut live) = runtime.live.lock() {
                    live.store = None;
                    let _ = live.retire_gpu();
                    live.vault = None;
                    live.workspace = None;
                    live.conversation = None;
                }
            }
        })
        .invoke_handler(tauri::generate_handler![dispatch])
        .run(tauri::generate_context!())
        .expect("LokLM native runtime failed");
}

#[cfg(test)]
mod writing_session_tests {
    use super::*;
    use loklm_core::qa::{Depth, Language};

    #[test]
    fn writing_inherits_last_chat_turn_or_persisted_baseline_in_document_mode() {
        for baseline in [Language::En, Language::De] {
            assert_eq!(
                writing_session_prompt(None, baseline),
                loklm_core::qa::system_prompt(baseline, Depth::Standard, false)
            );
            for language in [Language::En, Language::De] {
                for codebase in [false, true] {
                    let prompt = writing_session_prompt(Some((language, codebase)), baseline);
                    assert_eq!(
                        prompt,
                        loklm_core::qa::system_prompt(language, Depth::Standard, codebase)
                    );
                    assert_eq!(prompt.contains("CODE"), codebase);
                }
            }
        }
        // Standard depth, never the concise or thorough chat variants.
        assert_ne!(
            writing_session_prompt(None, Language::En),
            loklm_core::qa::system_prompt(Language::En, Depth::Thorough, false)
        );
    }

    #[test]
    fn copy_text_request_requires_text_and_write_text_requires_mode() {
        assert!(matches!(
            serde_json::from_value::<Request>(json!({"action":"copy_text","text":"x"})).unwrap(),
            Request::CopyText { .. }
        ));
        assert!(serde_json::from_value::<Request>(json!({"action":"copy_text"})).is_err());
        assert!(
            serde_json::from_value::<Request>(json!({"action":"write_text","text":"x"})).is_err()
        );
        assert!(
            serde_json::from_value::<Request>(
                json!({"action":"write_text","text":"x","mode":"translate"})
            )
            .is_err()
        );
    }
}

#[cfg(test)]
mod document_revision_request_tests {
    use super::*;

    #[test]
    fn scoped_or_fallible_requests_cannot_cancel_quiz_before_admission() {
        for value in [
            json!({"action":"select_gpu","revision":0,"backend":"cuda","registry_index":0,"workspace":99}),
            json!({"action":"load_model","kind":"generator","gpu_revision":0,"workspace":99}),
            json!({"action":"discover_gpu","workspace":99}),
            json!({"action":"select_workspace","id":99}),
            json!({"action":"create_workspace","name":""}),
            json!({"action":"unload_models"}),
        ] {
            let request: Request = serde_json::from_value(value).unwrap();
            assert!(!globally_retires_quiz(&request));
        }
        for request in [Request::Close, Request::Lock, Request::Cancel] {
            assert!(globally_retires_quiz(&request));
        }
    }

    #[test]
    fn explicit_actions_require_workspace_document_and_expected_revision() {
        for action in [
            "refresh_document",
            "reindex_document",
            "replace_document_source",
        ] {
            let valid =
                json!({"action":action,"workspace":1,"document_id":2,"revision":"a".repeat(64)});
            assert!(serde_json::from_value::<Request>(valid.clone()).is_ok());
            for field in ["workspace", "document_id", "revision"] {
                let mut missing = valid.clone();
                missing.as_object_mut().unwrap().remove(field);
                assert!(serde_json::from_value::<Request>(missing).is_err());
            }
            let mut invalid = valid;
            invalid["revision"] = json!(true);
            assert!(serde_json::from_value::<Request>(invalid).is_err());
        }
        assert!(
            serde_json::from_value::<Request>(
                json!({"action":"document_revision","workspace":1,"document_id":2})
            )
            .is_ok()
        );
        // Ordinary import remains a distinct action with its existing semantics.
        assert!(matches!(
            serde_json::from_value::<Request>(json!({"action":"import"})).unwrap(),
            Request::Import
        ));
    }
}

#[cfg(test)]
mod gpu_selection_tests {
    use super::*;

    fn id(backend: GpuBackend, ordinal: u32) -> DeviceId {
        DeviceId { backend, ordinal }
    }
    fn current() -> GpuSession {
        GpuSession {
            revision: 4,
            epoch: Some(7),
            workspace: Some(9),
            ..GpuSession::default()
        }
    }

    #[test]
    fn request_parsing_requires_revision_and_exact_index_type() {
        assert!(
            serde_json::from_value::<Request>(json!({"action":"load_model","kind":"generator"}))
                .is_err()
        );
        assert!(
            serde_json::from_value::<Request>(
                json!({"action":"select_gpu","revision":4,"backend":"cuda","registry_index":-1})
            )
            .is_err()
        );
        assert!(
            serde_json::from_value::<Request>(
                json!({"action":"select_gpu","revision":4,"backend":"cuda","registry_index":true})
            )
            .is_err()
        );
        assert!(gpu_backend("cpu").is_err());
        assert!(gpu_backend("CUDA").is_err());
    }

    #[test]
    fn stale_inventory_epoch_and_workspace_are_rejected() {
        let mut state = current();
        assert!(state.validate(4, 7, Some(9)).is_ok());
        assert!(state.validate(3, 7, Some(9)).is_err());
        assert!(state.validate(4, 8, Some(9)).is_err());
        assert!(state.validate(4, 7, Some(10)).is_err());
        state.retire().unwrap(); // Also the first action before fallible discovery.
        assert_eq!(state.revision, 5);
        assert!(state.validate(4, 7, Some(9)).is_err());
        assert!(state.validate(5, 7, Some(9)).is_err()); // Failed discovery cannot revive it.
    }

    #[test]
    fn backend_and_index_must_match_exactly_one_retained_snapshot() {
        let known = id(GpuBackend::Cuda, 7);
        assert!(validate_gpu_member([known].into_iter(), known).is_ok());
        assert!(validate_gpu_member([known].into_iter(), id(GpuBackend::Vulkan, 7)).is_err());
        assert!(validate_gpu_member([known].into_iter(), id(GpuBackend::Cuda, 0)).is_err());
        assert!(validate_gpu_member([known, known].into_iter(), known).is_err());
    }

    #[test]
    fn lock_and_reselection_retire_old_load_requests() {
        let mut state = current();
        state.commit_selection(id(GpuBackend::Cuda, 7)).unwrap();
        assert_eq!(state.revision, 5);
        assert!(state.validate(4, 7, Some(9)).is_err());
        state.commit_selection(id(GpuBackend::Cuda, 7)).unwrap();
        assert_eq!(state.revision, 6); // Even an explicit same-device reselection.
        state.retire().unwrap();
        assert!(state.selected.is_none());
        assert!(state.epoch.is_none());
        assert!(state.devices.is_empty());
        assert!(state.load_device(7, 7, Some(9)).is_err());
    }

    #[test]
    fn loading_needs_selection_and_revision_exhaustion_fails_closed() {
        let mut state = current();
        assert!(state.load_device(4, 7, Some(9)).is_err());
        state.selected = Some(id(GpuBackend::Cuda, 7));
        assert!(state.load_device(4, 7, Some(9)).is_err()); // No retained matching snapshot.
        state.revision = u64::MAX;
        assert!(state.retire().is_err());
        assert!(state.selected.is_none());
        assert!(state.epoch.is_none());
    }

    #[test]
    fn pinned_profiles_request_all_repeating_blocks_and_output_slot() {
        for (name, expected, filename) in [
            ("generator", 33, "Qwen3.5-4B-Q4_K_M.gguf"),
            ("bge", 25, "bge-m3-Q4_K_M.gguf"),
            ("qwen_embedding", 29, "Qwen3-Embedding-0.6B-Q8_0.gguf"),
            ("reranker", 25, "bge-reranker-v2-m3-Q4_K_M.gguf"),
        ] {
            let (_, actual_file, actual_layers) = model_profile(name).unwrap();
            assert_eq!((actual_file, actual_layers), (filename, expected));
        }
        assert!(model_profile("999").is_err());
    }
}

#[cfg(test)]
mod translation_request_tests {
    use super::*;

    #[test]
    fn translation_actions_require_their_scope_fields_and_exact_types() {
        assert!(matches!(
            serde_json::from_value::<Request>(json!({"action":"translation_languages"})).unwrap(),
            Request::TranslationLanguages
        ));
        let translate = json!({"action":"translate_text","text":"Guten Morgen","target":"en","locale":"de-AT","stream":"__CHANNEL__:7"});
        assert!(serde_json::from_value::<Request>(translate.clone()).is_ok());
        for field in ["text", "target", "locale", "stream"] {
            let mut missing = translate.clone();
            missing.as_object_mut().unwrap().remove(field);
            assert!(serde_json::from_value::<Request>(missing).is_err(), "{field}");
        }
        let mut invalid = translate.clone();
        invalid["stream"] = json!(7);
        assert!(serde_json::from_value::<Request>(invalid).is_err());
        // The chat panel strips citation markers; the page view keeps text literal.
        assert!(matches!(
            serde_json::from_value::<Request>(translate.clone()).unwrap(),
            Request::TranslateText { strip_citations: false, .. }
        ));
        let mut stripped = translate.clone();
        stripped["strip_citations"] = json!(true);
        assert!(matches!(
            serde_json::from_value::<Request>(stripped).unwrap(),
            Request::TranslateText { strip_citations: true, .. }
        ));
        let mut wrong = translate.clone();
        wrong["strip_citations"] = json!("yes");
        assert!(serde_json::from_value::<Request>(wrong).is_err());
        let read = json!({"action":"translation_document_text","workspace":1,"document_id":2});
        assert!(serde_json::from_value::<Request>(read.clone()).is_ok());
        for field in ["workspace", "document_id"] {
            let mut missing = read.clone();
            missing.as_object_mut().unwrap().remove(field);
            assert!(serde_json::from_value::<Request>(missing).is_err(), "{field}");
        }
        let mut negative = read.clone();
        negative["workspace"] = json!(-1);
        assert!(serde_json::from_value::<Request>(negative).is_err());
        let save = json!({"action":"save_translation","workspace":1,"title":"report.pdf","text":"# Bericht","target":"de"});
        assert!(serde_json::from_value::<Request>(save.clone()).is_ok());
        for field in ["workspace", "title", "text", "target"] {
            let mut missing = save.clone();
            missing.as_object_mut().unwrap().remove(field);
            assert!(serde_json::from_value::<Request>(missing).is_err(), "{field}");
        }
    }
}
