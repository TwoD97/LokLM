//! The renderer can request the application's own folder, never supply a path.
//! Never send request data, error strings or vault paths to the support log.
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const CAP: u64 = 5_000_000;
const RETENTION: Duration = Duration::from_secs(14 * 24 * 60 * 60);

pub struct SupportLog(Option<PathBuf>, Mutex<()>);

fn checked_metadata(path: &Path) -> io::Result<fs::Metadata> {
    let meta = path.symlink_metadata()?;
    #[cfg(windows)]
    let redirected = {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes()
            & windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT
            != 0
    };
    #[cfg(not(windows))]
    let redirected = meta.is_symlink();
    if redirected {
        return Err(io::Error::other("Redirected log path"));
    }
    Ok(meta)
}

fn initialize(dir: PathBuf) -> io::Result<PathBuf> {
    if !dir.is_absolute() {
        return Err(io::Error::other("Expected an absolute log directory"));
    }
    fs::create_dir_all(&dir)?;
    if !checked_metadata(&dir)?.is_dir() {
        return Err(io::Error::other("Invalid log directory"));
    }
    let path = dir.join("main.log");
    match checked_metadata(&path) {
        Ok(meta) if !meta.is_file() => return Err(io::Error::other("Invalid log file")),
        Ok(meta)
            if meta.len() >= CAP - 128
                || meta.modified()?.elapsed().is_ok_and(|age| age > RETENTION) =>
        {
            tempfile::NamedTempFile::new_in(&dir)?
                .persist(&path)
                .map_err(|e| e.error)?;
        }
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    };
    let mut file = OpenOptions::new().create(true).append(true).open(&path)?;
    writeln!(
        file,
        "{} desktop started {}",
        timestamp(),
        env!("CARGO_PKG_VERSION")
    )?;
    Ok(dir)
}

fn timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

impl SupportLog {
    pub fn new(dir: Option<PathBuf>) -> Self {
        Self(dir.and_then(|path| initialize(path).ok()), Mutex::new(()))
    }

    pub fn record_error(&self, error: &loklm_core::Error) {
        let event = match error {
            loklm_core::Error::Io(_) => "storage error",
            loklm_core::Error::Json(_) => "data format error",
            _ => return,
        };
        let Ok(_guard) = self.1.lock() else { return };
        let Ok(dir) = self.directory() else { return };
        if let Ok(mut file) = OpenOptions::new().append(true).open(dir.join("main.log"))
            && file.metadata().is_ok_and(|m| m.len() <= CAP - 64)
        {
            let _ = writeln!(file, "{} {event}", timestamp());
        }
    }

    fn directory(&self) -> io::Result<&Path> {
        let dir = self
            .0
            .as_deref()
            .ok_or_else(|| io::Error::other("No application log"))?;
        if !checked_metadata(dir)?.is_dir() || !checked_metadata(&dir.join("main.log"))?.is_file() {
            return Err(io::Error::other("Log folder unavailable"));
        }
        Ok(dir)
    }

    fn open_with(&self, opener: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<()> {
        opener(self.directory()?)
    }

    pub fn open(&self) -> io::Result<()> {
        self.open_with(open_folder)
    }
}

#[cfg(any(test, feature = "ui-test"))]
fn open_folder(dir: &Path) -> io::Result<()> {
    // This build cannot start a file manager. The integration harness checks the receipt.
    fs::write(dir.join("test-opened.txt"), b"requested")
}

#[cfg(not(any(test, feature = "ui-test")))]
fn open_folder(dir: &Path) -> io::Result<()> {
    crate::document_files::show_file(dir, false)
        .map_err(|_| io::Error::other("File manager unavailable"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use loklm_core::Error;

    #[test]
    fn opener_receives_only_the_directory_containing_the_real_log() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("Protokolle für Tests");
        let log = SupportLog::new(Some(dir.clone()));
        log.record_error(&Error::Io(io::Error::other("private file name")));
        log.record_error(&Error::Invalid("private input".into()));
        let lines = fs::read_to_string(dir.join("main.log")).unwrap();
        assert!(lines.contains("desktop started"));
        assert!(lines.contains("storage error"));
        assert!(!lines.contains("private"));
        assert_eq!(lines.lines().count(), 2);
        log.open_with(|path| {
            assert_eq!(path, dir);
            Ok(())
        })
        .unwrap();
        let err = log
            .open_with(|_| Err(io::ErrorKind::PermissionDenied.into()))
            .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
    }

    #[test]
    fn unavailable_or_replaced_paths_never_reach_the_opener() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("logs");
        let never = |_: &Path| -> io::Result<()> { panic!("unexpected opener call") };
        assert!(SupportLog::new(None).open_with(never).is_err());
        fs::write(&dir, b"existing file").unwrap();
        assert!(SupportLog::new(Some(dir.clone())).open_with(never).is_err());
        assert_eq!(fs::read(&dir).unwrap(), b"existing file");
        fs::remove_file(&dir).unwrap();
        let log = SupportLog::new(Some(dir.clone()));
        fs::rename(&dir, root.path().join("moved")).unwrap();
        assert!(log.open_with(never).is_err());
        fs::create_dir(&dir).unwrap();
        assert!(log.open_with(never).is_err());
        fs::create_dir(dir.join("main.log")).unwrap();
        assert!(log.open_with(never).is_err());
    }

    #[test]
    fn full_log_stops_growing_until_next_start() {
        let root = tempfile::tempdir().unwrap();
        let log = SupportLog::new(Some(root.path().to_owned()));
        let path = root.path().join("main.log");
        OpenOptions::new()
            .write(true)
            .open(&path)
            .unwrap()
            .set_len(CAP)
            .unwrap();
        log.record_error(&Error::Io(io::Error::other("ignored")));
        assert_eq!(path.metadata().unwrap().len(), CAP);
        let next = SupportLog::new(Some(root.path().to_owned()));
        assert!(next.directory().is_ok());
        assert!(path.metadata().unwrap().len() < 128);
    }

    #[test]
    fn inactive_log_is_replaced_without_touching_other_files() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("main.log");
        let other = root.path().join("other.log");
        fs::write(&path, "old entry").unwrap();
        fs::write(&other, "other file").unwrap();
        OpenOptions::new()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(SystemTime::now() - RETENTION - Duration::from_secs(60))
            .unwrap();
        let log = SupportLog::new(Some(root.path().to_owned()));
        assert!(log.directory().is_ok());
        assert!(!fs::read_to_string(path).unwrap().contains("old entry"));
        assert_eq!(fs::read_to_string(other).unwrap(), "other file");
    }
}
