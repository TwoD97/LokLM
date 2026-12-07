use crate::document_revisions::{parse, read_source, source_mime};
use loklm_core::{
    Error, Result,
    session::Ticket,
    store::{RevisionInput, RevisionMode, RevisionOutcome, Store},
};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

const MAX_SCAN_ENTRIES: usize = 100_000;

#[derive(Default, Serialize)]
pub struct Receipt {
    imported: usize,
    refreshed: usize,
    unchanged: usize,
    missing: usize,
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

fn key(path: &Path) -> String {
    let path = normalized(path).to_string_lossy().into_owned();
    if cfg!(windows) {
        path.to_lowercase()
    } else {
        path
    }
}

pub fn under(path: &Path, root: &Path) -> bool {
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

fn scan(roots: &[String], ticket: &Ticket) -> Result<(BTreeMap<String, PathBuf>, Vec<PathBuf>)> {
    let mut files = BTreeMap::new();
    let mut visited = BTreeSet::new();
    let mut stack: Vec<_> = roots.iter().map(PathBuf::from).collect();
    let mut unavailable = Vec::new();
    let mut entries = 0;
    while let Some(dir) = stack.pop() {
        ticket.check()?;
        if !visited.insert(key(&dir)) {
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
            if name.to_string_lossy().starts_with('.') || name == "node_modules" {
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
            if redirected(&metadata) {
                unavailable.push(path);
            } else if metadata.is_dir() {
                stack.push(path);
            } else if metadata.is_file() && source_mime(&path).is_ok() {
                files.insert(key(&path), path);
            }
        }
    }
    Ok((files, unavailable))
}

type Fingerprint = [u8; 32];

pub fn fingerprint(roots: &[String], ticket: &Ticket) -> Result<Fingerprint> {
    use sha2::{Digest, Sha256};
    let (files, mut unavailable) = scan(roots, ticket)?;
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
                hash.update(elapsed.unwrap_or_else(|error| error.duration()).as_nanos().to_le_bytes());
            }
        }
    }
    Ok(hash.finalize().into())
}

pub fn sync(store: &mut Store, roots: &[String], ticket: &Ticket) -> Result<Receipt> {
    let (files, unavailable) = scan(roots, ticket)?;
    let documents = store.list(ticket)?;
    let by_path: BTreeMap<_, _> = documents
        .iter()
        .map(|doc| (key(Path::new(&doc.source_path)), doc.id))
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
            let Some(source) = read_source(path, ticket)? else {
                return Ok(());
            };
            let hash = source.hash();
            if let Some(&id) = by_path.get(key) {
                let current = store.document_revision(id, ticket)?;
                let chunks = if current.content_hash() == Some(&hash) {
                    None
                } else {
                    Some(parse(&source.bytes, mime, ticket)?)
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
                let chunks = parse(&source.bytes, mime, ticket)?;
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
        if files.contains_key(&key(path))
            || unavailable.iter().any(|root| under(path, root))
            || !roots.iter().any(|root| under(path, Path::new(root)))
        {
            continue;
        }
        if !matches!(path.try_exists(), Ok(false)) {
            continue;
        }
        let revision = store.document_revision(doc.id, ticket)?;
        if revision.missing_at().is_none() {
            store.mark_document_missing(&revision, ticket)?;
            receipt.missing += 1;
        }
    }
    Ok(receipt)
}
