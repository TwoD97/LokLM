//! File lengths for the active workspace. No file contents or original source
//! directories are read. Native SQLCipher pages are decrypted on demand.
use loklm_core::{Error, Result, session::Ticket};
use std::path::Path;

#[derive(Default)]
struct Files {
    database: Option<u64>,
    sidecar: Option<u64>,
    journals: u64,
    legacy: u64,
    partial: bool,
}

pub(super) struct Footprint {
    pub closed: u64,
    pub open: u64,
    pub journals: u64,
    pub legacy: u64,
    pub partial: bool,
    pub estimated_closed: bool,
}

fn total(values: &[u64]) -> Result<u64> {
    values.iter().try_fold(0_u64, |sum, n| {
        sum.checked_add(*n).ok_or(Error::Authentication)
    })
}

impl Files {
    fn footprint(self, database_pages: u64, vector_pages: Option<u64>) -> Result<Footprint> {
        // After a WAL checkpoint the logical SQLite page count describes the
        // main file. While open, count physical file lengths and journals.
        // Payload bytes already live in these pages, never add them again.
        let closed = total(&[database_pages, vector_pages.unwrap_or(0), self.legacy])?;
        let open = total(&[
            self.database.unwrap_or(database_pages),
            self.sidecar.or(vector_pages).unwrap_or(0),
            self.journals,
            self.legacy,
        ])?;
        let partial = self.partial
            || self.database.is_none()
            || self.sidecar.is_some() != vector_pages.is_some();
        Ok(Footprint {
            closed,
            open,
            journals: self.journals,
            legacy: self.legacy,
            partial,
            estimated_closed: partial || self.journals != 0 || open != closed,
        })
    }
}

fn redirected(metadata: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    metadata.file_type().is_symlink()
}

pub(super) fn measure(
    root: &Path,
    database_pages: i64,
    vector_pages: Option<i64>,
    ticket: &Ticket,
) -> Result<Footprint> {
    let mut files = Files::default();
    let mut pending = vec![(root.to_owned(), 0usize)];
    // Imported Lance directories can have many generations. Bound the work
    // under the workspace lock and label incomplete measurements explicitly.
    let mut budget = 1024usize;
    'measure: while let Some((path, depth)) = pending.pop() {
        ticket.check()?;
        if !path
            .symlink_metadata()
            .is_ok_and(|m| m.is_dir() && !redirected(&m))
        {
            files.partial = true;
            continue;
        }
        let Ok(entries) = path.read_dir() else {
            files.partial = true;
            continue;
        };
        for entry in entries {
            ticket.check()?;
            if budget == 0 {
                files.partial = true;
                break 'measure;
            }
            budget -= 1;
            let Ok(entry) = entry else {
                files.partial = true;
                continue;
            };
            let name = entry.file_name();
            let name = name.to_str().unwrap_or_default();
            if depth == 0
                && !matches!(
                    name,
                    "meta.db"
                        | "native-vectors.sqlite"
                        | "enc"
                        | "work"
                        | "meta.db-wal"
                        | "meta.db-shm"
                        | "meta.db-journal"
                        | "native-vectors.sqlite-wal"
                        | "native-vectors.sqlite-shm"
                        | "native-vectors.sqlite-journal"
                )
            {
                continue;
            }
            let Ok(metadata) = entry.metadata() else {
                files.partial = true;
                continue;
            };
            if redirected(&metadata) {
                files.partial = true;
            } else if metadata.is_dir()
                && depth < 16
                && (depth > 0 || matches!(name, "enc" | "work"))
            {
                pending.push((entry.path(), depth + 1));
            } else if !metadata.is_file() {
                files.partial = true;
            } else if depth > 0 || matches!(name, "enc" | "work") {
                files.legacy = total(&[files.legacy, metadata.len()])?;
            } else {
                match name {
                    "meta.db" => files.database = Some(metadata.len()),
                    "native-vectors.sqlite" => files.sidecar = Some(metadata.len()),
                    _ => files.journals = total(&[files.journals, metadata.len()])?,
                }
            }
        }
    }
    ticket.check()?;
    files.footprint(
        database_pages
            .try_into()
            .map_err(|_| Error::Authentication)?,
        vector_pages
            .map(u64::try_from)
            .transpose()
            .map_err(|_| Error::Authentication)?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypted_pages_and_plaintext_sidecar_count_once() {
        for sidecar in [None, Some(12288)] {
            let footprint = Files {
                database: Some(184320),
                sidecar,
                ..Files::default()
            }
            .footprint(184320, sidecar)
            .unwrap();
            assert_eq!(footprint.open, 184320 + sidecar.unwrap_or(0));
            assert_eq!(footprint.closed, footprint.open);
            assert!(!footprint.partial && !footprint.estimated_closed);
        }
    }

    #[test]
    fn checkpoint_estimate_and_live_files_include_retained_indexes() {
        let footprint = Files {
            database: Some(4096),
            journals: 9000,
            legacy: 300,
            ..Files::default()
        }
        .footprint(8192, None)
        .unwrap();
        assert_eq!(footprint.open, 13396);
        assert_eq!(footprint.closed, 8492);
        assert!(footprint.estimated_closed && !footprint.partial);
        assert!(Files::default().footprint(100, None).unwrap().partial);
        assert!(Files::default().footprint(u64::MAX, Some(1)).is_err());
    }
}
