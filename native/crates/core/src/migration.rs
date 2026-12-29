//! Copy-only staging. Never rewrites an original vault or vector index. A
//! complete tree is hash-verified before the destination directory is published.
use crate::{
    Error, Result,
    session::Ticket,
    vault::{self, Vault},
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

#[derive(Serialize)]
pub struct CopyReceipt {
    pub version: u32,
    pub files: Vec<FileReceipt>,
    pub total_bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legacy: Option<LegacyVaultReceipt>,
}
#[derive(Serialize)]
pub struct LegacyVaultReceipt {
    pub source_version: u32,
    pub original_archive: String,
    pub original_backup_archive: Option<String>,
    pub published_vault_sha256: String,
}
#[derive(Serialize)]
pub struct FileReceipt {
    pub relative_path: String,
    pub bytes: u64,
    pub sha256: String,
}

fn files(root: &Path, relative: &Path, out: &mut Vec<PathBuf>, account_only: bool) -> Result<()> {
    for entry in fs::read_dir(root.join(relative))? {
        let entry = entry?;
        if account_only
            && relative.as_os_str().is_empty()
            && !matches!(
                entry.file_name().to_str(),
                Some("loklm.vault" | "loklm.vault.bak" | "workspaces" | "legacy-v4" | "legacy-v5")
            )
        {
            continue;
        }
        // Preserve the encrypted originals on subsequent account copies too.
        if account_only && matches!(relative.to_str(), Some("legacy-v4" | "legacy-v5"))
            && !matches!(entry.file_name().to_str(), Some("loklm.vault" | "loklm.vault.bak"))
        {
            continue;
        }
        if account_only
            && relative.starts_with("workspaces")
            && relative.components().count() == 2
            && entry.file_name() == "work"
        {
            continue;
        }
        let metadata = fs::symlink_metadata(entry.path())?;
        if metadata.file_type().is_symlink() {
            return Err(Error::Invalid("Migration refuses symbolic links".into()));
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if metadata.file_attributes() & 0x400 != 0 {
                return Err(Error::Invalid("Migration refuses reparse points".into()));
            }
        }
        let rel = relative.join(entry.file_name());
        if account_only && !relative.as_os_str().is_empty() && !relative.starts_with("workspaces")
            && !metadata.is_file()
        {
            return Err(Error::Invalid("Unexpected legacy archive directory".into()));
        }
        if metadata.is_dir() {
            files(root, &rel, out, account_only)?;
        } else if metadata.is_file() {
            out.push(rel);
        } else {
            return Err(Error::Invalid("Unsupported filesystem entry".into()));
        }
    }
    Ok(())
}
fn hash_file(path: &Path, ticket: &Ticket) -> Result<(u64, String)> {
    let mut file = fs::File::open(path)?;
    let mut digest = Sha256::new();
    let mut buffer = [0u8; 65536];
    let mut size = 0;
    loop {
        ticket.check()?;
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        digest.update(&buffer[..n]);
        size += n as u64;
    }
    Ok((size, hex::encode(digest.finalize())))
}
/// Caller must first close the original application. Concurrent source changes
/// fail validation; originals remain untouched. No schema/index conversion occurs.
pub fn copy_snapshot(
    source: &Path,
    destination: &Path,
    max_bytes: u64,
    ticket: &Ticket,
) -> Result<CopyReceipt> {
    copy_verified(source, destination, max_bytes, ticket, false, |_| Ok(None))
}

fn verify_workspaces(stage: &Path, vault: &Vault, ticket: &Ticket) -> Result<()> {
    use std::collections::BTreeSet;
    let german = vault.organizer_preferences().language == "de";
    let mut ids = BTreeSet::new();
    let mut dirs = BTreeSet::new();
    let entries = vault.body["manifest"]["workspaces"].as_array().ok_or(Error::Authentication)?;
    for entry in entries {
        ticket.check()?;
        let id = entry["id"].as_u64().filter(|id| *id != 0).ok_or(Error::Authentication)?;
        let (dir, key) = vault.workspace_key(id)?;
        if !ids.insert(id) || !dirs.insert(dir.to_ascii_lowercase()) {
            return Err(Error::Invalid(if german {
                "Doppelte Arbeitsbereichskennung oder doppelter Ordner. Sicherung prüfen."
            } else {
                "Duplicate workspace ID or directory. Check the original backup."
            }.into()));
        }
        let db = stage.join("workspaces").join(dir).join("meta.db");
        let verified = crate::store::Store::verify_workspace_copy(&db, &key, vault.workspace_plaintext_vectors(id), ticket);
        ticket.check()?;
        if verified.is_err() {
            return Err(Error::Invalid(if german {
                format!("Arbeitsbereich {id}: Datenbank oder Indexdatei fehlt, ist veraltet oder nicht lesbar. Keine Kopie erstellt. Vollständigen Ordner workspaces aus der Sicherung prüfen. Bei alten Datenbanken oder sicher leeren Arbeitsbereichen zuerst eine separate Kopie in LokLM v0.7.4 öffnen und die App schließen.")
            } else {
                format!("Workspace {id}: the database or its required sidecar is missing, outdated or unreadable. No copy published. Check the full workspaces folder in the backup. For an older schema or a known empty workspace, open a separate duplicate in LokLM v0.7.4 and close the app first.")
            }));
        }
    }
    Ok(())
}

/// Validate the staged account. For explicitly accepted v4/v5 copies, publish a v6 vault beside the original encrypted archive.
pub fn copy_account(
    source: &Path,
    destination: &Path,
    password: &[u8],
    convert_legacy: bool,
    max_bytes: u64,
    ticket: &Ticket,
) -> Result<CopyReceipt> {
    copy_verified(source, destination, max_bytes, ticket, true, |stage| {
        let primary = stage.join("loklm.vault");
        let mut magic = [0; 8];
        fs::File::open(&primary)?.read_exact(&mut magic)?;
        let (version, directory) = match &magic {
            vault::MAGIC_V4 => (4, "legacy-v4"),
            vault::MAGIC_V5 => (5, "legacy-v5"),
            _ => {
                let vault = Vault::open(&primary, password)?;
                if vault.loaded_from_backup {
                    return Err(Error::Invalid(if vault.organizer_preferences().language == "de" {
                        "Nur die Sicherung lässt sich öffnen. Primären Tresor vor dem Kopieren prüfen."
                    } else {
                        "Only the backup opened. Verify the primary vault before copying."
                    }.into()));
                }
                verify_workspaces(stage, &vault, ticket)?;
                return Ok(None);
            }
        };
        if !convert_legacy {
            return Err(Error::Invalid(format!(
                "This is a v{version} account. Review and enable legacy conversion before copying."
            )));
        }
        let converted = Vault::read_legacy_copy(&primary, password, version)?;
        ticket.check()?;
        let archive = stage.join(directory);
        fs::create_dir(&archive)?;
        let original_archive = format!("{directory}/loklm.vault");
        fs::rename(&primary, stage.join(&original_archive))?;
        let backup = vault::backup_path(&primary);
        let original_backup_archive = if backup.try_exists()? {
            let path = format!("{directory}/loklm.vault.bak");
            fs::rename(&backup, stage.join(&path))?;
            Some(path)
        } else {
            None
        };
        verify_workspaces(stage, &converted, ticket)?;
        converted.persist(&primary)?;
        Vault::open(&primary, password)?;
        Ok(Some(LegacyVaultReceipt {
            source_version: version,
            original_archive,
            original_backup_archive,
            published_vault_sha256: hash_file(&primary, ticket)?.1,
        }))
    })
}

fn copy_verified(
    source: &Path,
    destination: &Path,
    max_bytes: u64,
    ticket: &Ticket,
    account_only: bool,
    verify: impl FnOnce(&Path) -> Result<Option<LegacyVaultReceipt>>,
) -> Result<CopyReceipt> {
    ticket.check()?;
    let source = fs::canonicalize(source)?;
    if destination.exists() {
        return Err(Error::Invalid(
            "Migration destination already exists".into(),
        ));
    }
    let parent = destination
        .parent()
        .ok_or(Error::Invalid("Destination parent required".into()))?;
    fs::create_dir_all(parent)?;
    let parent = fs::canonicalize(parent)?;
    if parent.starts_with(&source) {
        return Err(Error::Invalid(
            "Destination must be outside the source".into(),
        ));
    }
    let target = parent.join(
        destination
            .file_name()
            .ok_or(Error::Invalid("Destination name required".into()))?,
    );
    if !source.join("loklm.vault").is_file() {
        return Err(Error::Invalid("Missing vault snapshot".into()));
    }
    // Live SQLite journal files indicate that the application may still own it.
    let mut before = vec![];
    files(&source, Path::new(""), &mut before, account_only)?;
    before.sort();
    if account_only {
        vault::check_file_size(fs::metadata(source.join("loklm.vault"))?.len())?;
    }
    if before
        .iter()
        .any(|p| p.to_string_lossy().ends_with("-wal") || p.to_string_lossy().ends_with("-journal"))
    {
        return Err(Error::Invalid(
            "Close the source app and checkpoint SQLite before copying".into(),
        ));
    }
    let stage = tempfile::Builder::new()
        .prefix(".loklm-copy-")
        .tempdir_in(&parent)?;
    let mut receipt = CopyReceipt {
        version: 1,
        files: vec![],
        total_bytes: 0,
        legacy: None,
    };
    for relative in &before {
        ticket.check()?;
        let (bytes, sha256) = hash_file(&source.join(relative), ticket)?;
        receipt.total_bytes = receipt
            .total_bytes
            .checked_add(bytes)
            .ok_or(Error::Invalid("Copy size overflow".into()))?;
        if receipt.total_bytes > max_bytes {
            return Err(Error::Invalid("Copy exceeds configured size limit".into()));
        }
        let dest = stage.path().join(relative);
        fs::create_dir_all(dest.parent().unwrap())?;
        // Keep a growing source from consuming more than its admitted size.
        let mut input = fs::File::open(source.join(relative))?.take(bytes);
        let mut output = fs::OpenOptions::new().write(true).create_new(true).open(&dest)?;
        let mut buffer = [0; 65536];
        loop {
            ticket.check()?;
            let n = input.read(&mut buffer)?;
            if n == 0 { break; }
            output.write_all(&buffer[..n])?;
        }
        output.sync_all()?;
        drop(output);
        if hash_file(&dest, ticket)? != (bytes, sha256.clone())
            || hash_file(&source.join(relative), ticket)? != (bytes, sha256.clone())
        {
            return Err(Error::Invalid(
                "Source changed during copy; original preserved".into(),
            ));
        }
        receipt.files.push(FileReceipt {
            relative_path: relative.to_string_lossy().replace('\\', "/"),
            bytes,
            sha256,
        });
    }
    let mut after = vec![];
    files(&source, Path::new(""), &mut after, account_only)?;
    after.sort();
    if before != after {
        return Err(Error::Invalid("Source tree changed during copy".into()));
    }
    receipt.legacy = verify(stage.path())?;
    for f in &receipt.files {
        if hash_file(&source.join(&f.relative_path), ticket)? != (f.bytes, f.sha256.clone()) {
            return Err(Error::Invalid("Source changed before publication".into()));
        }
    }
    let mut manifest = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(stage.path().join("native-copy-receipt.json"))?;
    manifest.write_all(&serde_json::to_vec_pretty(&receipt)?)?;
    manifest.sync_all()?;
    drop(manifest);
    // A journal, backup or new workspace may appear during credential verification.
    let mut final_paths = vec![];
    files(&source, Path::new(""), &mut final_paths, account_only)?;
    final_paths.sort();
    if final_paths != before || target.try_exists()? {
        return Err(Error::Invalid("Migration source or destination changed".into()));
    }
    ticket.check()?;
    fs::rename(stage.path(), &target)?;
    #[cfg(unix)]
    fs::File::open(&parent)?.sync_all()?;
    Ok(receipt)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Sessions;
    #[test]
    fn copy_preserves_all_bytes_and_refuses_overwrite() {
        let root = tempfile::tempdir().unwrap();
        let src = root.path().join("source");
        let dst = root.path().join("candidate");
        fs::create_dir_all(src.join("workspaces/ws-1/enc")).unwrap();
        fs::write(src.join("loklm.vault"), b"synthetic opaque vault").unwrap();
        fs::write(
            src.join("workspaces/ws-1/enc/all-records"),
            b"embeddings metadata citations",
        )
        .unwrap();
        let sessions = Sessions::default();
        sessions.publish(sessions.epoch()).unwrap();
        let t = sessions.ticket().unwrap();
        let receipt = copy_snapshot(&src, &dst, 1024, &t).unwrap();
        assert_eq!(receipt.files.len(), 2);
        assert_eq!(
            fs::read(src.join("loklm.vault")).unwrap(),
            fs::read(dst.join("loklm.vault")).unwrap()
        );
        assert!(copy_snapshot(&src, &dst, 1024, &t).is_err());
        let cancel = sessions.ticket().unwrap();
        cancel.cancel();
        assert!(copy_snapshot(&src, &root.path().join("cancelled"), 1024, &cancel).is_err());
        assert!(!root.path().join("cancelled").exists());
        assert!(copy_snapshot(&src, &root.path().join("too-small"), 1, &t).is_err());
        assert!(!root.path().join("too-small").exists());
    }
    #[test]
    fn v6_copy_never_publishes_backup_only_or_missing_workspace_data() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        fs::create_dir(&source).unwrap();
        let path = source.join("loklm.vault");
        let target = root.path().join("target");
        let password = b"Test-only-47!";
        let (mut original, _) = Vault::register("Example", password, "en").unwrap();
        let backup = original.encode().unwrap();
        fs::write(vault::backup_path(&path), &backup).unwrap();
        original.add_workspace("Missing").unwrap();
        let primary = original.encode().unwrap();
        let sessions = Sessions::default();
        sessions.publish(sessions.epoch()).unwrap();
        let ticket = sessions.ticket().unwrap();
        for bytes in [&primary[..], &primary[..35]] {
            fs::write(&path, bytes).unwrap();
            assert!(copy_account(&source, &target, password, false, 8192, &ticket).is_err());
            assert!(!target.exists());
            assert_eq!(fs::read(&path).unwrap(), bytes);
            assert_eq!(fs::read(vault::backup_path(&path)).unwrap(), backup);
        }
    }

    #[test]
    fn v4_conversion_needs_consent_and_preserves_auth_and_archive() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("old");
        let target = root.path().join("new");
        fs::create_dir(&source).unwrap();
        let password = b"Legacy-synthetic-47!";
        let (mut original, phrase) = Vault::register("Old account", password, "de").unwrap();
        original.header.version = 4;
        let header = serde_json::to_vec(&original.header).unwrap();
        let nonce = [11; 12];
        let archive = [0; 1024];
        let cipher = crate::crypto::encrypt(&original.dek, &nonce, &archive, &[]).unwrap();
        let (body, tag) = cipher.split_at(cipher.len() - 16);
        let mut bytes = vault::MAGIC_V4.to_vec();
        bytes.extend((header.len() as u32).to_be_bytes());
        bytes.extend(header);
        bytes.extend(nonce);
        bytes.extend(tag);
        bytes.extend(body);
        let path = source.join("loklm.vault");
        fs::write(&path, &bytes).unwrap();
        let sessions = Sessions::default();
        sessions.publish(sessions.epoch()).unwrap();
        let ticket = sessions.ticket().unwrap();
        assert!(Vault::open(&path, password).is_err());
        assert!(copy_account(&source, &target, password, false, 4096, &ticket).is_err());
        assert!(!target.exists());
        let receipt = copy_account(&source, &target, password, true, 4096, &ticket).unwrap();
        let legacy = receipt.legacy.unwrap();
        assert_eq!(legacy.source_version, 4);
        assert!(legacy.original_backup_archive.is_none());
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert_eq!(fs::read(target.join(&legacy.original_archive)).unwrap(), bytes);
        let converted = fs::read(target.join("loklm.vault")).unwrap();
        let restored = Vault::decode(&converted, phrase.as_bytes(), true).unwrap();
        assert_eq!(restored.header.display_name, "Old account");
        assert_eq!(restored.body, serde_json::json!({
            "manifest":{"version":1,"defaultWorkspaceId":null,"workspaces":[]}, "kv":{}
        }));
        let second = root.path().join("second");
        copy_account(&target, &second, password, false, 4096, &ticket).unwrap();
        assert_eq!(fs::read(second.join(legacy.original_archive)).unwrap(), bytes);
    }

    #[test]
    fn v5_conversion_archives_originals_and_preserves_workspace_key() {
        use crate::crypto;
        use serde_json::json;

        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        fs::create_dir(&source).unwrap();
        let destination = root.path().join("candidate");
        let password = b"Synthetic-local-47!";
        let mut original = Vault::create("Old account", password, b"synthetic recovery phrase for v5 fixture").unwrap();
        let id = original.add_workspace("Original workspace").unwrap();
        let (directory, key) = original.workspace_key(id).unwrap();
        original.header.version = 5;
        original.body["manifest"]["future"] = json!("preserved");
        let manifest = serde_json::to_vec(&original.body["manifest"]).unwrap();
        let mut clear = (manifest.len() as u32).to_be_bytes().to_vec();
        clear.extend(&manifest);
        clear.extend(b"synthetic encrypted archive tail");
        let nonce = [35; 12];
        let cipher = crypto::encrypt(&original.dek, &nonce, &clear, &[]).unwrap();
        let header = serde_json::to_vec(&original.header).unwrap();
        let mut bytes = vault::MAGIC_V5.to_vec();
        bytes.extend((header.len() as u32).to_be_bytes());
        bytes.extend(header);
        bytes.extend(nonce);
        let (encrypted, tag) = cipher.split_at(cipher.len() - 16);
        bytes.extend(tag);
        bytes.extend(encrypted);
        let primary = source.join("loklm.vault");
        fs::write(&primary, &bytes).unwrap();
        fs::write(vault::backup_path(&primary), b"previous generation").unwrap();
        let workspace = Path::new("workspaces").join(directory).join("meta.db");
        fs::create_dir_all(source.join(&workspace).parent().unwrap()).unwrap();


        let sessions = Sessions::default();
        sessions.publish(sessions.epoch()).unwrap();
        let ticket = sessions.ticket().unwrap();
        let limit = 2 * 1024 * 1024;
        let copy = || copy_account(&source, &destination, password, true, limit, &ticket);
        assert!(copy_account(&source, &destination, password, false, limit, &ticket).is_err());
        assert!(copy_account(&source, &destination, b"incorrect", true, limit, &ticket).is_err());
        assert!(copy().is_err()); // missing database
        let db = source.join(&workspace);
        fs::write(&db, b"truncated").unwrap();
        assert!(copy().is_err());
        fs::remove_file(&db).unwrap();
        drop(crate::store::Store::open(&db, &[73; 32], true).unwrap());
        assert!(copy().is_err()); // valid schema, wrong workspace key
        assert!(!destination.exists());
        fs::remove_file(&db).unwrap();
        let store = crate::store::Store::open(&db, &key, true).unwrap();
        assert!(!store.needs_initial_index().unwrap());
        assert!(crate::store::Store::verify_workspace_copy(&db, &key, true, &ticket).is_err());
        assert!(!db.with_file_name("native-vectors.sqlite").exists());
        drop(store);
        let snapshot = fs::read(&db).unwrap();
        let receipt = copy().unwrap();
        assert_eq!(receipt.legacy.unwrap().source_version, 5);
        assert_eq!(fs::read(&primary).unwrap(), bytes);
        assert_eq!(
            fs::read(destination.join("legacy-v5/loklm.vault")).unwrap(),
            bytes
        );
        assert_eq!(
            fs::read(destination.join("legacy-v5/loklm.vault.bak")).unwrap(),
            b"previous generation"
        );
        assert_eq!(
            fs::read(destination.join(workspace)).unwrap(),
            snapshot
        );
        let new_vault = Vault::open(&destination.join("loklm.vault"), password).unwrap();
        assert_eq!(new_vault.header.version, 6);
        assert_eq!(new_vault.body["manifest"], original.body["manifest"]);
        assert_eq!(
            new_vault.workspace_key(id).unwrap().1.as_slice(),
            key.as_slice()
        );
    }
}
