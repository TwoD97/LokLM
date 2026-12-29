use crate::{Error, Path, PathBuf, Result, Value, Vault, validate_on_demand_path};
use std::fs::{self, File, OpenOptions};

fn parent(root: &Path) -> Option<&Path> {
    (root.file_name()? == "preview-vault")
        .then(|| root.parent())
        .flatten()
}

/// Keep a second native instance from writing to the original location after
/// the directory has moved. The lease itself must live outside that directory.
pub fn lease(root: &Path) -> std::io::Result<File> {
    let dir = parent(root).ok_or(std::io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(dir)?;
    let lease = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("native-session.lock"))?;
    lease.try_lock()?;
    Ok(lease)
}

pub fn receipt(root: &Path) -> Option<Value> {
    let file = parent(root)?.join("setup.json");
    validate_on_demand_path(&file).ok()?;
    if file.metadata().ok()?.len() > 64 * 1024 {
        return None;
    }
    let value: Value = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
    (value["version"] == 1).then_some(value)
}

pub fn open_archives(root: &Path) -> Result<()> {
    let dir = parent(root).ok_or(Error::Revoked)?.join("Archived accounts");
    validate_on_demand_path(&dir)?;
    if !dir.is_dir() {
        return Err(Error::Revoked);
    }
    #[cfg(not(any(test, feature = "ui-test")))]
    crate::document_files::show_file(&dir, false).map_err(|_| Error::Revoked)?;
    Ok(())
}

pub fn archive(root: &Path, created: u64) -> Result<PathBuf> {
    let dir = parent(root).ok_or(Error::Revoked)?;
    validate_on_demand_path(root)?;
    if Vault::locked_info(&root.join("loklm.vault")).map(|v| v.1) != Some(created) {
        return Err(Error::Revoked);
    }
    // A unique new parent prevents overwriting an earlier archive. Keep
    // everything together, including backups and workspace keys. Never fall
    // back to copy/delete if the filesystem cannot rename atomically.
    let archives = dir.join("Archived accounts");
    fs::create_dir_all(&archives)?;
    validate_on_demand_path(&archives)?;
    let container = tempfile::Builder::new()
        .prefix(&format!("account-{created}-"))
        .tempdir_in(archives)?
        .keep();
    let target = container.join("preview-vault");
    fs::rename(root, &target)?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_matching_locked_native_account_can_move() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("preview-vault");
        let _lock = lease(&root).unwrap();
        assert!(lease(&root).is_err());
        let vault = Vault::register("Demo", b"Example-123", "en").unwrap().0;
        vault.persist(&root.join("loklm.vault")).unwrap();
        fs::create_dir(root.join("workspaces")).unwrap();
        fs::write(root.join("workspaces/sentinel"), b"keep").unwrap();
        assert!(archive(&root, 0).is_err());
        assert!(archive(d.path(), vault.header.created_at).is_err());
        let path = archive(&root, vault.header.created_at).unwrap();
        assert!(!root.exists());
        assert_eq!(fs::read(path.join("workspaces/sentinel")).unwrap(), b"keep");
        assert!(path.join("loklm.vault").is_file());
    }
}
