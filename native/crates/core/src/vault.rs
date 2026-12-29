use crate::{
    Error, Result,
    crypto::{self, Secret, WrappedKey},
    session::Ticket,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use zeroize::{Zeroize, Zeroizing};

#[path = "recovery.rs"]
mod recovery;

const MAGIC: &[u8; 8] = b"LOKLM06\0";
pub(crate) const MAGIC_V4: &[u8; 8] = b"LOKLM04\0";
pub(crate) const MAGIC_V5: &[u8; 8] = b"LOKLM05\0";
const MAX_VAULT: u64 = 32 * 1024 * 1024;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Header {
    pub version: u32,
    pub display_name: String,
    pub password_salt: String,
    pub password_wrapped_dek: WrappedKey,
    pub recovery_entries: Vec<RecoveryEntry>,
    pub recovery_lang: String,
    pub created_at: u64,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryEntry {
    pub salt: String,
    pub wrapped_dek: WrappedKey,
    pub created_at: u64,
    pub used_at: Option<u64>,
}

impl Header {
    fn replace_recovery(&mut self, entry: RecoveryEntry) {
        // Do not keep old wrapped keys in the header, even marked as used.
        self.recovery_entries = vec![entry];
    }
}

/// Preserve unknown manifest/KV fields verbatim when writing v6. No implicit
/// legacy migration during unlock. The copy path preserves the legacy encrypted archive.
pub struct Vault {
    pub header: Header,
    pub body: Value,
    pub(crate) dek: Secret,
    pub loaded_from_backup: bool,
    // Only an authenticated backup-only reset may create a missing primary.
    // Consume this guard on commit so later session saves work normally.
    pending_backup_reset: std::sync::Mutex<Option<[u8; 32]>>,
}

impl Drop for Vault {
    fn drop(&mut self) {
        fn wipe(value: &mut Value) {
            match value {
                Value::String(s) => s.zeroize(),
                Value::Array(a) => a.iter_mut().for_each(wipe),
                Value::Object(o) => o.values_mut().for_each(wipe),
                _ => {}
            }
        }
        wipe(&mut self.body);
    }
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub(crate) fn check_file_size(bytes: u64) -> Result<()> {
    if bytes > MAX_VAULT {
        return Err(Error::Invalid(
            "Vault exceeds the native 32 MiB limit. Keep the original and open it in Electron. / Tresor größer als 32 MiB. Original aufbewahren und in Electron öffnen.".into()
        ));
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn rejects_oversized_vault_before_reading() {
    assert!(check_file_size(32 * 1024 * 1024).is_ok());
    assert!(check_file_size(32 * 1024 * 1024 + 1).is_err());
    assert!(check_file_size(u64::MAX).is_err());
}

fn read_limited(path: &Path) -> Result<Vec<u8>> {
    let f = fs::File::open(path)?;
    check_file_size(f.metadata()?.len())?;
    let mut bytes = Vec::new();
    f.take(MAX_VAULT + 1).read_to_end(&mut bytes)?;
    check_file_size(bytes.len() as u64)?;
    Ok(bytes)
}

pub fn backup_path(path: &Path) -> PathBuf {
    path.with_extension("vault.bak")
}

// Never retry a rejected credential against an older generation. Even a
// dangling link is an existing primary that recovery must leave alone.
fn recovery_source(path: &Path) -> Result<PathBuf> {
    let source = match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => backup_path(path),
        Err(e) => return Err(e.into()),
        Ok(_) => path.to_owned(),
    };
    if !fs::symlink_metadata(&source)?.is_file() {
        return Err(Error::Invalid("Expected a regular vault file".into()));
    }
    Ok(source)
}

impl Vault {
    pub fn recovery_language(path: &Path) -> Option<String> {
        Self::locked_info(path).map(|(language, _)| language)
    }

    /// Display hints only. These fields are unauthenticated until unlock.
    pub fn locked_info(path: &Path) -> Option<(String, u64)> {
        let mut file = fs::File::open(recovery_source(path).ok()?).ok()?;
        let len = file.metadata().ok()?.len();
        check_file_size(len).ok()?;
        let mut prefix = [0; 12];
        file.read_exact(&mut prefix).ok()?;
        if &prefix[..8] != MAGIC {
            return None;
        }
        let size = u32::from_be_bytes(prefix[8..].try_into().ok()?) as usize;
        if size > 1024 * 1024 || len < 40 + size as u64 {
            return None;
        }
        let mut bytes = vec![0; size];
        file.read_exact(&mut bytes).ok()?;
        let header: Header = serde_json::from_slice(&bytes).ok()?;
        recovery::dictionary(&header.recovery_lang)?;
        (header.version == 6).then_some((header.recovery_lang, header.created_at))
    }

    /// Recovery is a credential rotation, not a new vault. Preserve DEK/body,
    /// invalidate used recovery entries, and create a fresh recovery phrase.
    pub fn reset_copy(path: &Path, phrase: &[u8], password: &[u8]) -> Result<(Self, String)> {
        validate_password(password)?;
        let source = recovery_source(path)?;
        let bytes = read_limited(&source)?;
        let mut vault = Self::decode(&bytes, phrase, true)?;
        if source != path {
            vault.pending_backup_reset = std::sync::Mutex::new(Some(Sha256::digest(&bytes).into()));
        }
        let salt = crypto::random::<32>();
        let kek = crypto::derive(password, &salt)?;
        vault.header.password_salt = crypto::encode(&salt);
        vault.header.password_wrapped_dek = crypto::wrap(&kek, &vault.dek)?;
        let new_phrase = Self::recovery_phrase_for(&vault.header.recovery_lang)?;
        let salt = crypto::random::<32>();
        let kek = crypto::derive(new_phrase.as_bytes(), &salt)?;
        vault.header.replace_recovery(RecoveryEntry {
            salt: crypto::encode(&salt),
            wrapped_dek: crypto::wrap(&kek, &vault.dek)?,
            created_at: now_ms(),
            used_at: None,
        });
        Ok((vault, new_phrase))
    }
    pub fn new_recovery_phrase() -> String {
        Self::recovery_phrase_for("en").expect("built-in English recovery dictionary")
    }

    fn recovery_phrase_for(language: &str) -> Result<String> {
        let list = recovery::dictionary(language)
            .ok_or_else(|| Error::Invalid("Unsupported recovery language".into()))?;
        let words = list.lines().collect::<Vec<_>>();
        assert_eq!(words.len(), 2048);
        let bytes = crypto::random::<{ recovery::WORDS * 2 }>();
        Ok(bytes
            .chunks_exact(2)
            .map(|b| words[usize::from(u16::from_be_bytes([b[0], b[1]]) & 2047)])
            .collect::<Vec<_>>()
            .join(" "))
    }
    pub fn add_workspace(&mut self, name: &str) -> Result<u64> {
        self.add_workspace_with_vector_storage(name, false)
    }

    pub fn add_workspace_with_vector_storage(&mut self, name: &str, plaintext_vectors: bool) -> Result<u64> {
        let name = Self::validated_workspace_name(name)?;
        let deleted_id = self.body["manifest"]["nativeDeletedWorkspaceId"].as_u64().unwrap_or(0);
        let entries = self.body["manifest"]["workspaces"]
            .as_array_mut()
            .ok_or(Error::Authentication)?;
        let id = entries
            .iter()
            .filter_map(|e| e["id"].as_u64())
            .max()
            .unwrap_or(0)
            .max(deleted_id)
            .checked_add(1)
            .ok_or(Error::Authentication)?;
        let key = Zeroizing::new(crypto::random::<32>());
        entries.push(json!({"id":id,"name":name,"createdAt":now_ms()/1000,"encryptionLevel":"full","type":"library","dir":format!("ws-{id}"),"wrappedKey":crypto::wrap(&self.dek,key.as_ref())?,"vectorCount":0,"indexConfig":{"metric":"cosine","dims":1024,"numPartitions":1,"numSubVectors":0}}));
        if plaintext_vectors {
            let entry = entries.last_mut().ok_or(Error::Authentication)?;
            entry["encryptionLevel"] = json!("none");
            entry["nativePlaintextVectors"] = json!(true);
        }
        if self.body["manifest"]["defaultWorkspaceId"].is_null() {
            self.body["manifest"]["defaultWorkspaceId"] = json!(id);
        }
        Ok(id)
    }

    pub fn workspace_plaintext_vectors(&self, id: u64) -> bool {
        self.body["manifest"]["workspaces"].as_array().into_iter().flatten()
            .find(|entry| entry["id"].as_u64() == Some(id))
            .is_some_and(|entry| entry["nativePlaintextVectors"].as_bool() == Some(true))
    }

    pub fn classify_workspace_as_codebase(
        &mut self,
        id: u64,
        path: &Path,
        ticket: &Ticket,
    ) -> Result<()> {
        ticket.check()?;
        let entries = self.body["manifest"]["workspaces"].as_array_mut().ok_or(Error::Authentication)?;
        let index = entries.iter().position(|workspace| workspace["id"].as_u64() == Some(id))
            .ok_or_else(|| Error::Invalid("This workspace no longer exists".into()))?;
        if entries[index]["type"] == "codebase" {
            return Ok(());
        }
        let previous = entries[index].as_object_mut().ok_or(Error::Authentication)?
            .insert("type".into(), json!("codebase"));
        let result = ticket.check().and_then(|_| self.persist(path));
        if result.is_err() {
            let entry = self.body["manifest"]["workspaces"][index].as_object_mut().unwrap();
            if let Some(previous) = previous {
                entry.insert("type".into(), previous);
            } else {
                entry.remove("type");
            }
        }
        result
    }

    fn validated_workspace_name(name: &str) -> Result<&str> {
        // Match WorkspaceService's String.trim() and UTF-16 length check.
        let name = name.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}');
        if name.is_empty() || name.encode_utf16().count() > 128 {
            return Err(Error::Invalid(
                "Workspace name must contain 1–128 characters after trimming".into(),
            ));
        }
        Ok(name)
    }

    pub fn rename_workspace(
        &mut self,
        id: u64,
        name: &str,
        path: &Path,
        ticket: &Ticket,
    ) -> Result<()> {
        let name = Self::validated_workspace_name(name)?;
        ticket.check()?;
        let entries = self.body["manifest"]["workspaces"]
            .as_array_mut()
            .ok_or(Error::Authentication)?;
        let index = entries
            .iter()
            .position(|entry| entry["id"].as_u64() == Some(id))
            .ok_or(Error::Revoked)?;
        if entries[index]["name"] == name {
            return Ok(());
        }
        let previous = std::mem::replace(&mut entries[index]["name"], json!(name));
        if let Err(error) = self.persist(path) {
            self.body["manifest"]["workspaces"][index]["name"] = previous;
            return Err(error);
        }
        Ok(())
    }

    pub fn default_workspace(&self) -> Option<u64> {
        self.body["manifest"]["defaultWorkspaceId"].as_u64()
    }

    pub fn startup_workspace(&self) -> Option<u64> {
        let entries = self.body["manifest"]["workspaces"].as_array()?;
        self.default_workspace()
            .filter(|id| entries.iter().any(|entry| entry["id"].as_u64() == Some(*id)))
            .or_else(|| self.newest_workspace())
    }

    /// Like WorkspaceService.getDefault, promote the sole survivor on unlock.
    /// A failed open or a backup-only unlock must never rewrite the vault.
    pub fn promote_sole_workspace(
        &mut self,
        opened: u64,
        path: &Path,
        ticket: &Ticket,
    ) -> Result<()> {
        if !self.loaded_from_backup && self.default_workspace().is_none()
            && let Some([only]) = self.body["manifest"]["workspaces"].as_array().map(Vec::as_slice)
            && only["id"].as_u64() == Some(opened)
        {
            self.set_default_workspace(Some(opened), path, ticket)?;
        }
        Ok(())
    }

    pub fn newest_workspace(&self) -> Option<u64> {
        self.body["manifest"]["workspaces"]
            .as_array()?
            .iter()
            .min_by_key(|entry| std::cmp::Reverse(entry["createdAt"].as_u64().unwrap_or(0)))?
            .get("id")?
            .as_u64()
    }

    pub fn remove_workspace(
        &mut self,
        id: u64,
        expected_name: &str,
        path: &Path,
        ticket: &Ticket,
    ) -> Result<()> {
        ticket.check()?;
        let mut next = self.body["manifest"].clone();
        let entries = next["workspaces"].as_array_mut().ok_or(Error::Authentication)?;
        let index = entries.iter()
            .position(|entry| entry["id"].as_u64() == Some(id) && entry["name"] == expected_name)
            .ok_or_else(|| Error::Invalid("Workspace changed. Review it before deleting.".into()))?;
        entries.remove(index);
        if next["defaultWorkspaceId"].as_u64() == Some(id) {
            next["defaultWorkspaceId"] = Value::Null;
        }
        let retired = next["nativeDeletedWorkspaceId"].as_u64().unwrap_or(0);
        next["nativeDeletedWorkspaceId"] = json!(retired.max(id));
        let previous = std::mem::replace(&mut self.body["manifest"], next);
        if let Err(error) = self.persist(path) {
            self.body["manifest"] = previous;
            return Err(error);
        }
        Ok(())
    }

    pub fn set_default_workspace(
        &mut self,
        id: Option<u64>,
        path: &Path,
        ticket: &Ticket,
    ) -> Result<()> {
        ticket.check()?;
        if let Some(id) = id {
            self.workspace_key(id)?;
        }
        if id == self.default_workspace() {
            return Ok(());
        }
        let previous = std::mem::replace(&mut self.body["manifest"]["defaultWorkspaceId"], json!(id));
        if let Err(error) = self.persist(path) {
            self.body["manifest"]["defaultWorkspaceId"] = previous;
            return Err(error);
        }
        Ok(())
    }

    pub fn open(path: &Path, password: &[u8]) -> Result<Self> {
        Self::open_for_login(path, password, || {})
    }

    /// Notify the login limiter only when password unwrapping fails. A missing
    /// file, unsupported schema or damaged body is not a rejected password.
    pub fn open_for_login(
        path: &Path,
        password: &[u8],
        rejected: impl FnOnce(),
    ) -> Result<Self> {
        let authenticate = |header: &Header| Self::password_dek(header, password, rejected);
        // A readable primary header is authoritative even when a crash left
        // older password wraps in .bak. Authenticate once, then try only the
        // backup body under that same DEK, retaining the current header.
        let bytes = match read_limited(path) {
            Ok(bytes) => bytes,
            Err(error) => return Self::open_backup(path, authenticate, error),
        };
        let (header, frame) = match Self::split_frame(&bytes, 6) {
            Ok(parts) => parts,
            Err(error @ Error::Unsupported(_)) => return Err(error),
            Err(error) => return Self::open_backup(path, authenticate, error),
        };
        let dek = authenticate(&header)?;
        let (clear, from_backup) = match Self::open_frame(frame, &dek) {
            Ok(clear) => (clear, false),
            Err(_) => {
                let bytes = read_limited(&backup_path(path)).map_err(|_| Error::Authentication)?;
                let (_, frame) = Self::split_frame(&bytes, 6).map_err(|_| Error::Authentication)?;
                (Self::open_frame(frame, &dek)?, true)
            }
        };
        let mut vault = Self::from_clear(header, dek, clear, 6)?;
        vault.loaded_from_backup = from_backup;
        Ok(vault)
    }
    fn open_backup(
        path: &Path,
        authenticate: impl FnOnce(&Header) -> Result<Secret>,
        error: Error,
    ) -> Result<Self> {
        // Missing or unreadable primary. A backup session must never persist
        // automatically over an existing file.
        let mut vault = read_limited(&backup_path(path))
            .and_then(|bytes| {
                let (header, frame) = Self::split_frame(&bytes, 6)?;
                let dek = authenticate(&header)?;
                let clear = Self::open_frame(frame, &dek)?;
                Self::from_clear(header, dek, clear, 6)
            })
            .map_err(|_| error)?;
        vault.loaded_from_backup = true;
        Ok(vault)
    }
    pub fn decode(bytes: &[u8], secret: &[u8], recovery: bool) -> Result<Self> {
        Self::decode_version(bytes, secret, recovery, 6)
    }
    pub(crate) fn read_legacy_copy(path: &Path, password: &[u8], version: u32) -> Result<Self> {
        Self::decode_version(&read_limited(path)?, password, false, version)
    }
    fn decode_version(bytes: &[u8], secret: &[u8], recovery: bool, version: u32) -> Result<Self> {
        let (header, dek, clear) = Self::decrypt_version(bytes, secret, recovery, version)?;
        Self::from_clear(header, dek, clear, version)
    }
    fn from_clear(mut header: Header, dek: Secret, clear: Secret, version: u32) -> Result<Self> {
        let body = if version == 4 {
            // AuthService.parseVaultBody starts v4 with an empty manifest.
            // Never attempt to interpret or unpack the retired database here.
            Self::validate_archive(&clear)?;
            json!({"manifest":{"version":1,"defaultWorkspaceId":null,"workspaces":[]},"kv":{}})
        } else if version == 5 {
            // Electron v5 stored a framed manifest followed by the retired
            // PGlite tar. Migration keeps the original ciphertext separately.
            let length: [u8; 4] = clear
                .get(..4)
                .ok_or(Error::Authentication)?
                .try_into()
                .map_err(|_| Error::Authentication)?;
            let length =
                usize::try_from(u32::from_be_bytes(length)).map_err(|_| Error::Authentication)?;
            let end = 4usize.checked_add(length).ok_or(Error::Authentication)?;
            let manifest: Value =
                serde_json::from_slice(clear.get(4..end).ok_or(Error::Authentication)?)?;
            json!({"manifest":manifest,"kv":{}})
        } else {
            serde_json::from_slice(&clear)?
        };
        if body.pointer("/manifest/version") != Some(&json!(1))
            || !body["manifest"]["workspaces"].is_array()
            || !body["kv"].is_object()
        {
            return Err(Error::Unsupported(
                "Vault manifest or key/value schema".into(),
            ));
        }
        header.version = 6;
        Ok(Self {
            header,
            body,
            dek,
            loaded_from_backup: false,
            pending_backup_reset: Default::default(),
        })
    }
    pub fn legacy_v4_archive(path: &Path, password: &[u8]) -> Result<Secret> {
        let (_, _, archive) = Self::decrypt_version(&read_limited(path)?, password, false, 4)?;
        Self::validate_archive(&archive)?;
        Ok(archive)
    }

    fn validate_archive(archive: &[u8]) -> Result<()> {
        if archive.len() < 1024 || !archive.len().is_multiple_of(512) {
            return Err(Error::Invalid(
                "Legacy vault does not contain a complete tar archive".into(),
            ));
        }
        Ok(())
    }

    fn decrypt_version(
        bytes: &[u8],
        secret: &[u8],
        recovery: bool,
        version: u32,
    ) -> Result<(Header, Secret, Secret)> {
        let (header, frame) = Self::split_frame(bytes, version)?;
        let dek = Self::unwrap_secret(&header, secret, recovery)?;
        let clear = Self::open_frame(frame, &dek)?;
        Ok((header, dek, clear))
    }
    fn split_frame(bytes: &[u8], version: u32) -> Result<(Header, &[u8])> {
        if bytes.len() < 40 || bytes.len() as u64 > MAX_VAULT {
            return Err(Error::Authentication);
        }
        let magic = match version {
            4 => MAGIC_V4,
            5 => MAGIC_V5,
            _ => MAGIC,
        };
        if &bytes[..8] != magic {
            return Err(Error::Unsupported(
                "Unlock requires v6. Use legacy account copy for v4 or v5.".into(),
            ));
        }
        let n = u32::from_be_bytes(bytes[8..12].try_into().unwrap()) as usize;
        if n > 1024 * 1024 || 12 + n > bytes.len() {
            return Err(Error::Authentication);
        }
        let header: Header = serde_json::from_slice(&bytes[12..12 + n])?;
        if header.version != version || header.recovery_entries.len() > 32 {
            return Err(Error::Authentication);
        }
        Ok((header, &bytes[12 + n..]))
    }
    fn unwrap_secret(header: &Header, secret: &[u8], recovery: bool) -> Result<Secret> {
        if recovery {
            let text = std::str::from_utf8(secret).map_err(|_| Error::Authentication)?;
            let normalized = Zeroizing::new(recovery::normalize(text));
            recovery::check(&normalized, &header.recovery_lang)
                .map_err(|_| Error::Invalid("Invalid recovery phrase".into()))?;
            let mut recovered = None;
            for entry in header
                .recovery_entries
                .iter()
                .filter(|e| e.used_at.is_none())
            {
                let key = crypto::derive(normalized.as_bytes(), &crypto::decode(&entry.salt)?)?;
                if let Ok(dek) = crypto::unwrap(&key, &entry.wrapped_dek) {
                    recovered = Some(dek);
                    break;
                }
            }
            recovered.ok_or(Error::Authentication)
        } else {
            Self::password_dek(header, secret, || {})
        }
    }
    fn password_dek(header: &Header, password: &[u8], rejected: impl FnOnce()) -> Result<Secret> {
        let kek = crypto::derive(password, &crypto::decode(&header.password_salt)?)?;
        crypto::unwrap_with_rejection(&kek, &header.password_wrapped_dek, rejected)
    }
    fn open_frame(frame: &[u8], dek: &Secret) -> Result<Secret> {
        if frame.len() < 28 {
            return Err(Error::Authentication);
        }
        let mut ct = frame[28..].to_vec();
        ct.extend(&frame[12..28]);
        crypto::decrypt(dek, &frame[..12], &ct, &[])
    }
    /// Keep the language and the generated words together from registration onward.
    pub fn register(name: &str, password: &[u8], language: &str) -> Result<(Self, Zeroizing<String>)> {
        let name = name.trim();
        if !(3..=32).contains(&name.encode_utf16().count()) {
            return Err(Error::Invalid("Display name must contain 3–32 characters".into()));
        }
        let phrase = Zeroizing::new(Self::recovery_phrase_for(language)?);
        let mut vault = Self::create(name, password, phrase.as_bytes())?;
        vault.header.recovery_lang = language.to_owned();
        Ok((vault, phrase))
    }

    pub fn create(name: &str, password: &[u8], recovery: &[u8]) -> Result<Self> {
        validate_password(password)?;
        if name.trim().is_empty() || name.len() > 200 || recovery.len() < 32 {
            return Err(Error::Invalid("Display name or recovery phrase".into()));
        }
        let dek = Zeroizing::new(crypto::random::<32>().to_vec());
        let salt = crypto::random::<32>();
        let recovery_salt = crypto::random::<32>();
        let kek = crypto::derive(password, &salt)?;
        let recovery_kek = crypto::derive(recovery, &recovery_salt)?;
        Ok(Self {
            header: Header {
                version: 6,
                display_name: name.trim().into(),
                password_salt: crypto::encode(&salt),
                password_wrapped_dek: crypto::wrap(&kek, &dek)?,
                recovery_lang: "en".into(),
                created_at: now_ms(),
                extra: Default::default(),
                recovery_entries: vec![RecoveryEntry {
                    salt: crypto::encode(&recovery_salt),
                    wrapped_dek: crypto::wrap(&recovery_kek, &dek)?,
                    created_at: now_ms(),
                    used_at: None,
                }],
            },
            body: json!({"manifest":{"version":1,"defaultWorkspaceId":null,"workspaces":[]},"kv":{}}),
            dek,
            loaded_from_backup: false,
            pending_backup_reset: Default::default(),
        })
    }
    pub fn encode(&self) -> Result<Vec<u8>> {
        let header = serde_json::to_vec(&self.header)?;
        let clear = Zeroizing::new(serde_json::to_vec(&self.body)?);
        // Never replace both generations with a frame the reader rejects.
        if header.len() > 1024 * 1024 || 40 + header.len() + clear.len() > MAX_VAULT as usize {
            return Err(Error::Invalid("Vault exceeds size limit".into()));
        }
        let nonce = crypto::random::<12>();
        let ct = crypto::encrypt(&self.dek, &nonce, &clear, &[])?;
        let mut out = MAGIC.to_vec();
        out.extend((header.len() as u32).to_be_bytes());
        out.extend(header);
        out.extend(nonce);
        out.extend(&ct[ct.len() - 16..]);
        out.extend(&ct[..ct.len() - 16]);
        Ok(out)
    }
    pub fn persist(&self, path: &Path) -> Result<()> {
        if self.loaded_from_backup {
            return Err(Error::Invalid(
                "Backup recovery requires an explicit copy; primary preserved".into(),
            ));
        }
        let bytes = self.encode()?;
        let mut pending = self.pending_backup_reset.lock().map_err(|_| Error::Revoked)?;
        if let Some(expected) = *pending {
            // Stage both files before publishing either. A failed reset must
            // leave the sole authenticated backup usable with the old phrase.
            let backup = backup_path(path);
            let primary_temp = stage_write(path, &bytes)?;
            let backup_temp = stage_write(&backup, &bytes)?;
            if recovery_source(path)? != backup
                || <[u8; 32]>::from(Sha256::digest(read_limited(&backup)?)) != expected
            {
                return Err(Error::Revoked);
            }
            primary_temp.persist_noclobber(path).map_err(|e| Error::Io(e.error))?;
            if let Err(e) = backup_temp.persist(&backup) {
                // Never remove a primary replaced by another writer.
                if read_limited(path).is_ok_and(|current| current == bytes) {
                    fs::remove_file(path)?;
                }
                return Err(Error::Io(e.error));
            }
            *pending = None;
            #[cfg(unix)]
            fs::File::open(path.parent().unwrap())?.sync_all()?;
            return Ok(());
        }
        // Prepare the recoverable next generation before replacing the primary.
        // Backup failure leaves the authoritative primary untouched. If the
        // final primary rename fails, the old primary and new backup both
        // remain recoverable; never delete a backup to hide partial failure.
        atomic_write(&backup_path(path), &bytes)?;
        atomic_write(path, &bytes)
    }
    pub fn change_password(
        &mut self,
        current: &[u8],
        replacement: &[u8],
        path: &Path,
        ticket: &Ticket,
    ) -> Result<()> {
        ticket.check()?;
        let key = crypto::derive(current, &crypto::decode(&self.header.password_salt)?)?;
        crypto::unwrap(&key, &self.header.password_wrapped_dek)?;
        validate_password(replacement)?;
        let salt = crypto::random::<32>();
        let wrapped = crypto::wrap(&crypto::derive(replacement, &salt)?, &self.dek)?;
        ticket.check()?;
        let old_salt = std::mem::replace(&mut self.header.password_salt, crypto::encode(&salt));
        let old_wrap = std::mem::replace(&mut self.header.password_wrapped_dek, wrapped);
        if let Err(error) = self.persist(path) {
            self.header.password_salt = old_salt;
            self.header.password_wrapped_dek = old_wrap;
            return Err(error);
        }
        Ok(())
    }

    pub fn regenerate_profile_recovery(
        &mut self,
        current: &[u8],
        path: &Path,
        ticket: &Ticket,
    ) -> Result<Zeroizing<String>> {
        ticket.check()?;
        let key = crypto::derive(current, &crypto::decode(&self.header.password_salt)?)?;
        crypto::unwrap(&key, &self.header.password_wrapped_dek)?;
        let phrase = Zeroizing::new(Self::recovery_phrase_for(&self.header.recovery_lang)?);
        let salt = crypto::random::<32>();
        let entry = RecoveryEntry {
            salt: crypto::encode(&salt),
            wrapped_dek: crypto::wrap(&crypto::derive(phrase.as_bytes(), &salt)?, &self.dek)?,
            created_at: now_ms(),
            used_at: None,
        };
        ticket.check()?;
        let previous = std::mem::replace(&mut self.header.recovery_entries, vec![entry]);
        if let Err(error) = self.persist(path) {
            self.header.recovery_entries = previous;
            return Err(error);
        }
        Ok(phrase)
    }

    pub fn rename_profile(&mut self, name: &str, path: &Path, ticket: &Ticket) -> Result<()> {
        let name = name.trim();
        if name.is_empty() || name.encode_utf16().count() > 40 {
            return Err(Error::Invalid(
                "Display name must contain 1–40 characters after trimming".into(),
            ));
        }
        ticket.check()?;
        let previous = std::mem::replace(&mut self.header.display_name, name.to_owned());
        if let Err(error) = self.persist(path) {
            self.header.display_name = previous;
            return Err(error);
        }
        Ok(())
    }

    pub fn workspace_key(&self, id: u64) -> Result<(String, Secret)> {
        let entry = self.body["manifest"]["workspaces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["id"].as_u64() == Some(id))
            .ok_or(Error::Revoked)?;
        let dir = entry["dir"].as_str().ok_or(Error::Authentication)?;
        // Stored paths are untrusted. Only a single normal component is accepted.
        if dir.is_empty()
            || !dir
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
        {
            return Err(Error::Authentication);
        }
        let wrapped: WrappedKey = serde_json::from_value(entry["wrappedKey"].clone())?;
        Ok((dir.into(), crypto::unwrap(&self.dek, &wrapped)?))
    }
}

pub fn validate_password(password: &[u8]) -> Result<()> {
    let s =
        std::str::from_utf8(password).map_err(|_| Error::Invalid("Password encoding".into()))?;
    if !recovery::strong(s) {
        return Err(Error::Invalid(
            "Use at least 10 characters and 3 of uppercase, lowercase, digits, symbols".into(),
        ));
    }
    Ok(())
}

fn stage_write(path: &Path, bytes: &[u8]) -> Result<tempfile::NamedTempFile> {
    let parent = path
        .parent()
        .ok_or_else(|| Error::Invalid("Missing parent directory".into()))?;
    fs::create_dir_all(parent)?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    Ok(temp)
}

pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    stage_write(path, bytes)?.persist(path).map_err(|e| Error::Io(e.error))?;
    #[cfg(unix)]
    fs::File::open(path.parent().unwrap())?.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod recovery_tests {
    use super::*;

    #[test]
    fn unknown_language_cannot_generate_an_unusable_replacement() {
        assert!(Vault::recovery_phrase_for("unknown").is_err());
    }

    #[test]
    fn recovery_rotation_discards_full_history_and_preserves_header() {
        let wrapped = WrappedKey { nonce: String::new(), ciphertext: String::new() };
        let entry = RecoveryEntry {
            salt: "old".into(),
            wrapped_dek: wrapped.clone(),
            created_at: 1,
            used_at: None,
        };
        let mut header = Header {
            version: 6,
            display_name: "Synthetic".into(),
            password_salt: "synthetic".into(),
            password_wrapped_dek: wrapped,
            recovery_entries: vec![entry.clone(); 32],
            recovery_lang: "de".into(),
            created_at: 1,
            extra: serde_json::Map::new(),
        };
        header.extra.insert("future".into(), json!(true));
        header.replace_recovery(RecoveryEntry { salt: "new".into(), ..entry });
        assert_eq!(header.recovery_entries.len(), 1);
        assert_eq!(header.recovery_entries[0].salt, "new");
        assert_eq!(header.recovery_lang, "de");
        assert_eq!(header.extra["future"], true);
    }
}
