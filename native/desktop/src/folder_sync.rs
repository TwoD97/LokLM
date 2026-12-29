use crate::document_revisions::{parse, read_source, source_mime};
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use loklm_core::{
    Error, Result,
    session::Ticket,
    store::{RevisionInput, RevisionMode, RevisionOutcome, Store},
};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
};

const MAX_SCAN_ENTRIES: usize = 100_000;
const MAX_CLASSIFICATION_FILES: usize = 5000;

#[derive(Default, Serialize)]
pub struct Receipt {
    imported: usize,
    refreshed: usize,
    unchanged: usize,
    missing: usize,
    still_missing: usize,
    errors: Vec<String>,
}

impl Receipt {
    pub fn has_updates(&self) -> bool {
        self.imported + self.refreshed + self.missing + self.unchanged > 0
            || !self.errors.is_empty()
    }
}

fn normalized(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let path = path.to_string_lossy();
        if let Some(unc) = path.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{unc}"));
        }
        PathBuf::from(path.strip_prefix(r"\\?\").unwrap_or(&path))
    }
    #[cfg(not(windows))]
    path.to_owned()
}

// Electron matches documents by the walked source path, even on a case-only
// rename. Only containment checks use platform case folding.
fn source_key(path: &Path) -> String {
    normalized(path).to_string_lossy().into_owned()
}

fn key(path: &Path) -> String {
    let path = source_key(path);
    if cfg!(windows) {
        path.to_lowercase()
    } else {
        path
    }
}

fn under(path: &Path, root: &Path) -> bool {
    Path::new(&key(path)).starts_with(Path::new(&key(root)))
}

fn redirected(metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    false
}

pub fn root_directory(path: &Path) -> Result<PathBuf> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_dir() || redirected(&metadata) {
        return Err(Error::Invalid("Select a regular folder".into()));
    }
    Ok(normalized(&fs::canonicalize(path)?))
}

const IGNORED_CODE_DIRECTORIES: &[&str] = &[
    "node_modules",
    "bower_components",
    "vendor",
    "dist",
    "build",
    "out",
    "output",
    "coverage",
    "__pycache__",
    "venv",
    "env",
    "target",
    "bin",
    "obj",
    "pods",
    "deriveddata",
];

pub fn governed_by_gitignore(root: &Path) -> bool {
    fs::symlink_metadata(root.join(".gitignore"))
        .is_ok_and(|metadata| metadata.is_file() && !redirected(&metadata))
}

pub fn top_level_directories(root: &Path, ticket: &Ticket) -> Result<Vec<String>> {
    let root = root_directory(root)?;
    let mut directories = Vec::new();
    for entry in fs::read_dir(root)? {
        ticket.check()?;
        let entry = entry?;
        let metadata = fs::symlink_metadata(entry.path())?;
        if !metadata.is_dir() || redirected(&metadata) {
            continue;
        }
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if name.starts_with('.')
            || IGNORED_CODE_DIRECTORIES.contains(&name.to_ascii_lowercase().as_str())
        {
            continue;
        }
        directories.push(name.to_owned());
    }
    directories.sort_by_key(|name| name.to_lowercase());
    Ok(directories)
}

fn codebase_extension(path: &Path) -> bool {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        extension.as_str(),
        "md" | "markdown"
            | "rst"
            | "txt"
            | "yaml"
            | "yml"
            | "toml"
            | "ts"
            | "tsx"
            | "js"
            | "jsx"
            | "mjs"
            | "cjs"
            | "py"
            | "rs"
            | "go"
            | "java"
            | "kt"
            | "rb"
            | "php"
            | "c"
            | "h"
            | "cpp"
            | "hpp"
            | "cs"
            | "swift"
            | "sh"
            | "sql"
    )
}

fn add_ignore_file(builder: &mut GitignoreBuilder, path: &Path) -> Result<()> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    if !metadata.is_file() || redirected(&metadata) || metadata.len() > 262_144 {
        return Err(Error::Invalid("Unsupported codebase ignore file".into()));
    }
    let mut text = String::new();
    fs::File::open(path)?
        .take(262_145)
        .read_to_string(&mut text)?;
    if text.len() > 262_144 {
        return Err(Error::Invalid(
            "Codebase ignore file exceeds 256 KiB".into(),
        ));
    }
    for line in text.lines() {
        builder
            .add_line(Some(path.to_owned()), line)
            .map_err(|_| Error::Invalid("Invalid codebase ignore rule".into()))?;
    }
    Ok(())
}

fn ignore_layer(dir: &Path, root: bool) -> Result<Gitignore> {
    let mut builder = GitignoreBuilder::new(dir);
    add_ignore_file(&mut builder, &dir.join(".gitignore"))?;
    if root {
        let git = dir.join(".git");
        let info = git.join("info");
        if [&git, &info].into_iter().all(|path| {
            fs::symlink_metadata(path)
                .is_ok_and(|metadata| metadata.is_dir() && !redirected(&metadata))
        }) {
            add_ignore_file(&mut builder, &info.join("exclude"))?;
        }
    }
    builder
        .build()
        .map_err(|_| Error::Invalid("Invalid codebase ignore rules".into()))
}

type RootRules = BTreeMap<String, BTreeSet<String>>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ScanMode {
    Indexing,
    Classification,
}

pub fn root_rules(
    store: &Store,
    roots: &[String],
    codebase: bool,
    ticket: &Ticket,
) -> Result<RootRules> {
    if !codebase {
        return Ok(RootRules::new());
    }
    roots
        .iter()
        .map(|root| {
            ticket.check()?;
            Ok((
                source_key(Path::new(root)),
                if governed_by_gitignore(Path::new(root)) {
                    // Keep the stored selection for when the root rules are removed.
                    BTreeSet::new()
                } else {
                    store.sync_root_directories(root, ticket)?
                },
            ))
        })
        .collect()
}

fn scan(
    roots: &[String],
    rules: &RootRules,
    mode: ScanMode,
    ticket: &Ticket,
) -> Result<(BTreeMap<String, PathBuf>, Vec<PathBuf>)> {
    let mut files = BTreeMap::new();
    let mut visited = BTreeSet::new();
    let mut stack: Vec<_> = roots
        .iter()
        .map(|path| {
            let root = PathBuf::from(path);
            let include = rules.get(&source_key(&root));
            (root.clone(), root, include, Vec::<Arc<Gitignore>>::new())
        })
        .collect();
    let mut unavailable = Vec::new();
    let mut entries = 0;
    'scan: while let Some((dir, root, include, mut layers)) = stack.pop() {
        ticket.check()?;
        if !visited.insert((source_key(&root), source_key(&dir))) {
            continue;
        }
        let metadata = match fs::symlink_metadata(&dir) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => {
                unavailable.push(dir);
                continue;
            }
        };
        if !metadata.is_dir() || redirected(&metadata) {
            unavailable.push(dir);
            continue;
        }
        if include.is_some() {
            layers.push(Arc::new(ignore_layer(&dir, dir == root)?));
        }
        let read = match fs::read_dir(&dir) {
            Ok(read) => read,
            Err(_) => {
                unavailable.push(dir);
                continue;
            }
        };
        for entry in read {
            ticket.check()?;
            entries += 1;
            if entries > MAX_SCAN_ENTRIES {
                return Err(Error::Invalid("Folder scan exceeds 100000 entries".into()));
            }
            let entry = entry?;
            let name = entry.file_name();
            if (mode == ScanMode::Indexing && name.to_string_lossy().starts_with('.'))
                || name == "node_modules"
            {
                continue;
            }
            let path = entry.path();
            let metadata = match fs::symlink_metadata(&path) {
                Ok(metadata) => metadata,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(_) => {
                    unavailable.push(path);
                    continue;
                }
            };
            if let Some(include) = include {
                let excluded = dir == root
                    && !include.is_empty()
                    && !include.contains(name.to_string_lossy().as_ref());
                let name = name.to_string_lossy().to_ascii_lowercase();
                if metadata.is_dir()
                    && (IGNORED_CODE_DIRECTORIES.contains(&name.as_str())
                        || (mode == ScanMode::Classification
                            && matches!(
                                name.as_str(),
                                ".git"
                                    | ".svn"
                                    | ".hg"
                                    | ".pnpm-store"
                                    | ".next"
                                    | ".nuxt"
                                    | ".svelte-kit"
                                    | ".turbo"
                                    | ".parcel-cache"
                                    | ".cache"
                                    | ".nyc_output"
                                    | ".pytest_cache"
                                    | ".mypy_cache"
                                    | ".ruff_cache"
                                    | ".tox"
                                    | ".venv"
                                    | ".gradle"
                                    | ".idea"
                                    | ".vscode"
                                    | ".vs"
                                    | ".dart_tool"
                            ))
                        || excluded)
                {
                    continue;
                }
                if mode == ScanMode::Indexing
                    && metadata.is_file()
                    && (metadata.len() > 1_000_000
                        || !codebase_extension(&path)
                        || matches!(
                            name.as_str(),
                            "package-lock.json"
                                | "pnpm-lock.yaml"
                                | "bun.lockb"
                                | "go.sum"
                                | "thumbs.db"
                        )
                        || name.ends_with(".lock")
                        || name.ends_with(".min.js")
                        || name.ends_with(".min.css"))
                {
                    continue;
                }
                if layers
                    .iter()
                    .rev()
                    .map(|layer| layer.matched(&path, metadata.is_dir()))
                    .find(|matched| !matched.is_none())
                    .is_some_and(|matched| matched.is_ignore())
                {
                    continue;
                }
            }
            if redirected(&metadata) {
                unavailable.push(path);
            } else if metadata.is_dir() {
                stack.push((path, root.clone(), include, layers.clone()));
            } else if metadata.is_file() {
                let accepted = match mode {
                    ScanMode::Indexing => source_mime(&path).is_ok(),
                    ScanMode::Classification => classification_file(&path),
                };
                if accepted {
                    files.insert(source_key(&path), path);
                    if mode == ScanMode::Classification && files.len() == MAX_CLASSIFICATION_FILES {
                        break 'scan;
                    }
                }
            }
        }
    }
    Ok((files, unavailable))
}

fn classification_file(path: &Path) -> bool {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let extension = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    !matches!(
        name.as_str(),
        "package-lock.json" | "pnpm-lock.yaml" | "bun.lockb" | "go.sum" | "thumbs.db"
    ) && !matches!(
        extension.as_str(),
        "bin"
            | "exe"
            | "dll"
            | "so"
            | "dylib"
            | "o"
            | "a"
            | "lib"
            | "obj"
            | "class"
            | "pyc"
            | "pyo"
            | "wasm"
            | "zip"
            | "tar"
            | "gz"
            | "tgz"
            | "bz2"
            | "xz"
            | "7z"
            | "rar"
            | "jar"
            | "war"
            | "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "bmp"
            | "ico"
            | "webp"
            | "tiff"
            | "svg"
            | "psd"
            | "mp3"
            | "wav"
            | "flac"
            | "ogg"
            | "mp4"
            | "mov"
            | "avi"
            | "mkv"
            | "webm"
            | "ttf"
            | "otf"
            | "woff"
            | "woff2"
            | "eot"
            | "pdf"
            | "doc"
            | "docx"
            | "ppt"
            | "pptx"
            | "xls"
            | "xlsx"
            | "sqlite"
            | "db"
            | "gguf"
            | "onnx"
            | "npy"
            | "parquet"
            | "map"
            | "lock"
    ) && !name.starts_with(".env")
        && name != ".ds_store"
        && !name.ends_with(".min.js")
        && !name.ends_with(".min.css")
}

fn project_files(paths: impl IntoIterator<Item = PathBuf>) -> bool {
    let mut total = 0;
    let mut code = 0;
    for path in paths {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        let extension = path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        if matches!(
            name.as_str(),
            "package.json"
                | "tsconfig.json"
                | "deno.json"
                | "deno.jsonc"
                | "cargo.toml"
                | "go.mod"
                | "pyproject.toml"
                | "requirements.txt"
                | "setup.py"
                | "pipfile"
                | "pom.xml"
                | "build.gradle"
                | "build.gradle.kts"
                | "build.sbt"
                | "gemfile"
                | "composer.json"
                | "cmakelists.txt"
                | "makefile"
                | "mix.exs"
                | "pubspec.yaml"
                | "project.clj"
                | "dune-project"
        ) || matches!(
            extension.as_str(),
            "csproj" | "sln" | "fsproj" | "xcodeproj"
        ) {
            return true;
        }
        total += 1;
        if matches!(
            extension.as_str(),
            "ts" | "tsx"
                | "mts"
                | "cts"
                | "js"
                | "jsx"
                | "mjs"
                | "cjs"
                | "py"
                | "pyi"
                | "rs"
                | "go"
                | "java"
                | "kt"
                | "kts"
                | "scala"
                | "rb"
                | "php"
                | "c"
                | "h"
                | "cc"
                | "cpp"
                | "cxx"
                | "hpp"
                | "hh"
                | "cs"
                | "fs"
                | "swift"
                | "m"
                | "mm"
                | "dart"
                | "ex"
                | "exs"
                | "erl"
                | "clj"
                | "hs"
                | "ml"
                | "lua"
                | "r"
                | "jl"
                | "sh"
                | "bash"
                | "zsh"
                | "ps1"
                | "sql"
                | "vue"
                | "svelte"
        ) {
            code += 1;
        }
    }
    code >= 5 && code * 2 >= total
}

pub fn classify(roots: &[String], ticket: &Ticket) -> Result<bool> {
    let rules = roots
        .iter()
        .map(|root| (source_key(Path::new(root)), BTreeSet::new()))
        .collect();
    let (files, _) = scan(roots, &rules, ScanMode::Classification, ticket)?;
    Ok(project_files(files.into_values()))
}

type Fingerprint = [u8; 32];

pub fn fingerprint(roots: &[String], rules: &RootRules, ticket: &Ticket) -> Result<Fingerprint> {
    use sha2::{Digest, Sha256};
    let (files, mut unavailable) = scan(roots, rules, ScanMode::Indexing, ticket)?;
    let mut hash = Sha256::new();
    for root in roots {
        hash.update(root.as_bytes());
        hash.update([0]);
    }
    unavailable.sort();
    for path in unavailable {
        hash.update(key(&path).as_bytes());
        hash.update([1]);
    }
    for (key, path) in files {
        ticket.check()?;
        hash.update(key.as_bytes());
        hash.update([2]);
        if let Ok(metadata) = fs::symlink_metadata(path) {
            hash.update(metadata.len().to_le_bytes());
            if let Ok(modified) = metadata.modified() {
                let elapsed = modified.duration_since(std::time::UNIX_EPOCH);
                hash.update([u8::from(elapsed.is_err())]);
                hash.update(
                    elapsed
                        .unwrap_or_else(|error| error.duration())
                        .as_nanos()
                        .to_le_bytes(),
                );
            }
        }
    }
    Ok(hash.finalize().into())
}

/// Explicit disconnect removes only copies that no other root covers.
/// A change to the files seen during a regular sync never takes this path.
pub fn disconnect(store: &mut Store, path: &str, ticket: &Ticket) -> Result<()> {
    let roots = store.sync_roots(ticket)?;
    if !roots.iter().any(|root| root == path) {
        return Err(Error::Invalid("This folder is no longer connected".into()));
    }
    let documents: Vec<_> = store
        .list(ticket)?
        .into_iter()
        .filter(|doc| {
            let source = Path::new(&doc.source_path);
            under(source, Path::new(path))
                && !roots
                    .iter()
                    .any(|root| root != path && under(source, Path::new(root)))
        })
        .map(|doc| doc.id)
        .collect();
    store.disconnect_sync_root(path, &documents, ticket)
}

pub fn sync(
    store: &mut Store,
    roots: &[String],
    rules: &RootRules,
    options: loklm_core::chunking::ChunkOptions,
    ticket: &Ticket,
) -> Result<Receipt> {
    let (files, unavailable) = scan(roots, rules, ScanMode::Indexing, ticket)?;
    let documents = store.list(ticket)?;
    let by_path: BTreeMap<_, _> = documents
        .iter()
        .map(|doc| (source_key(Path::new(&doc.source_path)), doc.id))
        .collect();
    let mut receipt = Receipt::default();
    for path in &unavailable {
        if receipt.errors.len() == 50 {
            break;
        }
        receipt.errors.push(format!(
            "Skipped unavailable or redirected path {}",
            path.display()
        ));
    }
    for (key, path) in &files {
        ticket.check()?;
        let result: Result<()> = (|| {
            let mime = source_mime(path)?;
            let current = by_path
                .get(key)
                .map(|&id| {
                    let revision = store.document_revision(id, ticket)?;
                    if revision.missing_at().is_some() {
                        store.clear_document_missing(&revision, ticket)
                    } else {
                        Ok(revision)
                    }
                })
                .transpose()?;
            let Some(source) = read_source(path, ticket)? else {
                return Ok(());
            };
            let hash = source.hash();
            if let Some(current) = current {
                let chunks = if current.content_hash() == Some(&hash) {
                    None
                } else {
                    Some(parse(&source.bytes, mime, options, ticket)?)
                };
                match store.revise_document(
                    &current,
                    RevisionMode::Refresh,
                    RevisionInput {
                        source_bytes: &source.bytes,
                        chunks: chunks.as_deref(),
                        source_mtime: source.mtime,
                    },
                    ticket,
                )? {
                    RevisionOutcome::Unchanged { .. } => receipt.unchanged += 1,
                    RevisionOutcome::Reindexed { .. } => receipt.refreshed += 1,
                }
            } else {
                let title = path.file_name().unwrap_or_default().to_string_lossy();
                let chunks = parse(&source.bytes, mime, options, ticket)?;
                store.import_chunks(
                    &path.to_string_lossy(),
                    &title,
                    mime,
                    source.bytes.len(),
                    &hash,
                    &chunks,
                    ticket,
                )?;
                receipt.imported += 1;
            }
            Ok(())
        })();
        if let Err(error) = result {
            ticket.check()?;
            if receipt.errors.len() < 50 {
                receipt.errors.push(format!("{}: {error}", path.display()));
            }
        }
    }
    for doc in documents {
        ticket.check()?;
        let path = Path::new(&doc.source_path);
        // The union of the watched walks is authoritative. A file excluded
        // by a new ignore rule is absent from scope even if it still exists.
        // Never infer absence from an unreadable or redirected subtree.
        if files.contains_key(&source_key(path))
            || unavailable.iter().any(|root| under(path, root))
            || !roots.iter().any(|root| under(path, Path::new(root)))
        {
            continue;
        }
        if doc.missing_at.is_none() {
            let revision = store.document_revision(doc.id, ticket)?;
            store.mark_document_missing(&revision, ticket)?;
            receipt.missing += 1;
        } else {
            receipt.still_missing += 1;
        }
    }
    Ok(receipt)
}

#[cfg(test)]
mod tests {
    use super::*;
    use loklm_core::session::Sessions;

    fn reconcile(store: &mut Store, codebase: bool, ticket: &Ticket) -> Receipt {
        let roots = store.sync_roots(ticket).unwrap();
        let rules = root_rules(store, &roots, codebase, ticket).unwrap();
        sync(store, &roots, &rules, Default::default(), ticket).unwrap()
    }

    #[test]
    fn case_only_rename_changes_the_walked_path_and_fingerprint() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let roots = vec![dir.to_str().unwrap().to_owned()];
        let rules = RootRules::new();
        let sessions = Sessions::default();
        sessions.publish(sessions.epoch()).unwrap();
        let ticket = sessions.ticket().unwrap();
        fs::write(dir.join("Note.txt"), "constant").unwrap();
        let prior = fingerprint(&roots, &rules, &ticket).unwrap();
        fs::rename(dir.join("Note.txt"), dir.join("temporary")).unwrap();
        fs::rename(dir.join("temporary"), dir.join("note.txt")).unwrap();
        assert_ne!(prior, fingerprint(&roots, &rules, &ticket).unwrap());
        let (files, _) = scan(&roots, &rules, ScanMode::Indexing, &ticket).unwrap();
        assert!(files.contains_key(&source_key(&dir.join("note.txt"))));
        assert!(!files.contains_key(&source_key(&dir.join("Note.txt"))));
    }

    #[test]
    fn rename_delete_keep_and_recreate_reconcile_persistent_entries() {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("meta.db");
        let root = tmp.path().join("watched");
        fs::create_dir(&root).unwrap();
        let before = root.join("before.txt");
        let after = root.join("after.txt");
        fs::write(&before, "violet original").unwrap();
        let sessions = Sessions::default();
        sessions.publish(sessions.epoch()).unwrap();
        let ticket = sessions.ticket().unwrap();
        let mut store = Store::open(&db, &[41; 32], true).unwrap();
        store
            .connect_sync_root(root.to_str().unwrap(), &ticket)
            .unwrap();
        assert_eq!(reconcile(&mut store, false, &ticket).imported, 1);
        let old = store.list(&ticket).unwrap()[0].id;
        let chunk = store.document_page(old, 0, None, &ticket).unwrap().chunks[0].chunk_id;
        fs::rename(&before, &after).unwrap();
        let renamed = reconcile(&mut store, false, &ticket);
        assert_eq!((renamed.imported, renamed.missing), (1, 1));
        let marked = store.document_revision(old, &ticket).unwrap();
        assert!(marked.missing_at().is_some());
        store.dismiss_document_missing(&marked, &ticket).unwrap();
        assert!(store.clear_document_missing(&marked, &ticket).is_err());
        drop(store);

        let mut store = Store::open(&db, &[41; 32], false).unwrap();
        let rows = store.list(&ticket).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].id, old);
        assert_eq!(rows[0].missing_at, marked.missing_at());
        assert!(rows[0].missing_dismissed_at.is_some());
        assert_eq!(rows[1].title, "after.txt");
        assert_eq!(store.search("violet", 10, &ticket).unwrap().len(), 2);
        fs::remove_file(&after).unwrap();
        let deleted = reconcile(&mut store, false, &ticket);
        assert_eq!((deleted.missing, deleted.still_missing), (1, 1));
        fs::write(&before, "violet original").unwrap();
        fs::write(&after, "cobalt replacement").unwrap();
        let restored = reconcile(&mut store, false, &ticket);
        assert_eq!(
            (restored.unchanged, restored.refreshed, restored.imported),
            (1, 1, 0)
        );
        let restored = store.list(&ticket).unwrap();
        assert_eq!(restored.len(), 2);
        for (row, prior) in restored.iter().zip(&rows) {
            assert_eq!(row.id, prior.id);
            assert_eq!((row.missing_at, row.missing_dismissed_at), (None, None));
        }
        assert_eq!(
            store.search("violet", 10, &ticket).unwrap()[0].chunk_id,
            chunk
        );
        assert_eq!(
            store.search("cobalt", 10, &ticket).unwrap()[0].document_id,
            rows[1].id
        );

        fs::remove_file(&before).unwrap();
        assert_eq!(reconcile(&mut store, false, &ticket).missing, 1);
        fs::write(&before, "").unwrap();
        let invalid = reconcile(&mut store, false, &ticket);
        assert_eq!(invalid.errors.len(), 1);
        assert_eq!(
            store.document_revision(old, &ticket).unwrap().missing_at(),
            None
        );
        assert_eq!(
            store.search("violet", 10, &ticket).unwrap()[0].chunk_id,
            chunk
        );
    }

    #[test]
    fn scope_changes_use_all_watched_roots_and_restore_stored_selection() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("watched");
        let nested = root.join("Notes");
        fs::create_dir_all(&nested).unwrap();
        fs::create_dir(root.join("Source")).unwrap();
        fs::write(nested.join("draft.txt"), "azure").unwrap();
        fs::write(root.join("Source/main.txt"), "amber").unwrap();
        fs::write(root.join("overview.txt"), "scarlet").unwrap();
        let sessions = Sessions::default();
        sessions.publish(sessions.epoch()).unwrap();
        let ticket = sessions.ticket().unwrap();
        let mut store = Store::open(&tmp.path().join("meta.db"), &[42; 32], true).unwrap();
        let path = root.to_str().unwrap();
        store.connect_sync_root(path, &ticket).unwrap();
        let outside = tmp.path().join("watched-sibling/loose.txt");
        let loose = store
            .import_text(outside.to_str().unwrap(), "Loose", "green", &ticket)
            .unwrap();
        assert_eq!(reconcile(&mut store, true, &ticket).imported, 3);
        store
            .set_sync_root_directories(path, &["Source".into()], &ticket)
            .unwrap();
        assert_eq!(reconcile(&mut store, true, &ticket).missing, 1);
        let missing = |store: &Store| {
            store
                .list(&ticket)
                .unwrap()
                .into_iter()
                .filter(|row| row.missing_at.is_some())
                .map(|row| row.title)
                .collect::<Vec<_>>()
        };
        assert_eq!(missing(&store), ["draft.txt"]);
        fs::write(root.join(".gitignore"), "Source/\n").unwrap();
        let changed = reconcile(&mut store, true, &ticket);
        assert_eq!((changed.missing, changed.unchanged), (1, 2));
        assert_eq!(missing(&store), ["main.txt"]);
        fs::remove_file(root.join(".gitignore")).unwrap();
        reconcile(&mut store, true, &ticket);
        assert_eq!(missing(&store), ["draft.txt"]);
        store
            .connect_sync_root(nested.to_str().unwrap(), &ticket)
            .unwrap();
        assert_eq!(reconcile(&mut store, true, &ticket).unchanged, 3);
        assert!(missing(&store).is_empty());
        fs::write(nested.join(".gitignore"), "*.txt\n").unwrap();
        assert_eq!(reconcile(&mut store, true, &ticket).missing, 1);
        assert_eq!(missing(&store), ["draft.txt"]);
        assert_eq!(store.list(&ticket).unwrap().len(), 4);
        assert_eq!(
            store
                .document_revision(loose, &ticket)
                .unwrap()
                .missing_at(),
            None
        );
        assert_eq!(store.search("azure", 10, &ticket).unwrap().len(), 1);
        disconnect(&mut store, path, &ticket).unwrap();
        assert!(
            store
                .sync_root_directories(path, &ticket)
                .unwrap()
                .is_empty()
        );
        assert_eq!(store.list(&ticket).unwrap().len(), 2);
        assert_eq!(store.search("azure", 10, &ticket).unwrap().len(), 1);
        assert!(store.search("amber", 10, &ticket).unwrap().is_empty());
        disconnect(&mut store, nested.to_str().unwrap(), &ticket).unwrap();
        assert_eq!(store.list(&ticket).unwrap()[0].id, loose);
        assert!(store.search("azure", 10, &ticket).unwrap().is_empty());
        assert_eq!(
            fs::read_to_string(nested.join("draft.txt")).unwrap(),
            "azure"
        );
    }

    #[test]
    fn classification_ignores_vendor_markers_and_uses_original_code_ratio() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        let roots = vec![dir.to_string_lossy().into_owned()];
        let sessions = Sessions::default();
        sessions.publish(sessions.epoch()).unwrap();
        let ticket = sessions.ticket().unwrap();
        fs::create_dir(dir.join("vendor")).unwrap();
        fs::write(dir.join("vendor/package.json"), "{}").unwrap();
        for i in 0..5 {
            fs::write(dir.join(format!("note-{i}.md")), "fixture").unwrap();
        }
        for i in 0..4 {
            fs::write(dir.join(format!("code-{i}.rs")), "fn f() {}").unwrap();
        }
        assert!(!classify(&roots, &ticket).unwrap());
        fs::write(dir.join("code-4.rs"), "fn f() {}").unwrap();
        assert!(classify(&roots, &ticket).unwrap());
        fs::write(dir.join(".gitignore"), "*.rs\n").unwrap();
        assert!(!classify(&roots, &ticket).unwrap());
        fs::write(dir.join("Cargo.toml"), "[workspace]").unwrap();
        assert!(classify(&roots, &ticket).unwrap());
    }
}
