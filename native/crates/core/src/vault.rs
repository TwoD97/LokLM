use crate::{
    Error, Result,
    crypto::{self, Secret, WrappedKey},
    session::Ticket,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use unicode_normalization::UnicodeNormalization;
use zeroize::Zeroize;
use zeroize::Zeroizing;

const MAGIC: &[u8; 8] = b"LOKLM06\0";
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

/// Preserve unknown manifest/KV fields verbatim when writing v6. No implicit
/// legacy migration during unlock. The copy path preserves the v5 original archive.
pub struct Vault {
    pub header: Header,
    pub body: Value,
    pub(crate) dek: Secret,
    pub loaded_from_backup: bool,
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

fn read_limited(path: &Path) -> Result<Vec<u8>> {
    let f = fs::File::open(path)?;
    if f.metadata()?.len() > MAX_VAULT {
        return Err(Error::Invalid("Vault exceeds size limit".into()));
    }
    let mut bytes = Vec::new();
    f.take(MAX_VAULT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_VAULT {
        return Err(Error::Invalid("Vault exceeds size limit".into()));
    }
    Ok(bytes)
}

pub fn backup_path(path: &Path) -> PathBuf {
    path.with_extension("vault.bak")
}

impl Vault {
    /// Recovery is a credential rotation, not a new vault. Preserve DEK/body,
    /// invalidate used recovery entries, and create a fresh recovery phrase.
    pub fn reset_copy(path: &Path, phrase: &[u8], password: &[u8]) -> Result<(Self, String)> {
        validate_password(password)?;
        let mut vault = Self::decode(&read_limited(path)?, phrase, true)?;
        let salt = crypto::random::<32>();
        let kek = crypto::derive(password, &salt)?;
        vault.header.password_salt = crypto::encode(&salt);
        vault.header.password_wrapped_dek = crypto::wrap(&kek, &vault.dek)?;
        // Retain history but cap it to the existing bounded envelope size.
        for entry in &mut vault.header.recovery_entries {
            if entry.used_at.is_none() {
                entry.used_at = Some(now_ms());
            }
        }
        if vault.header.recovery_entries.len() >= 32 {
            return Err(Error::Invalid(
                "Recovery history is full; explicit maintenance required".into(),
            ));
        }
        let new_phrase = Self::new_recovery_phrase();
        let salt = crypto::random::<32>();
        let kek = crypto::derive(new_phrase.as_bytes(), &salt)?;
        vault.header.recovery_entries.push(RecoveryEntry {
            salt: crypto::encode(&salt),
            wrapped_dek: crypto::wrap(&kek, &vault.dek)?,
            created_at: now_ms(),
            used_at: None,
        });
        vault.header.recovery_lang = "en".into();
        Ok((vault, new_phrase))
    }
    pub fn new_recovery_phrase() -> String {
        Self::recovery_phrase_for("en")
    }

    fn recovery_phrase_for(language: &str) -> String {
        let list = if language == "de" {
            include_str!("recovery-words-de.txt")
        } else {
            include_str!("recovery-words.txt")
        };
        let words = list.lines()
            .collect::<Vec<_>>();
        assert_eq!(words.len(), 2048);
        let bytes = crypto::random::<36>();
        bytes
            .chunks_exact(2)
            .map(|b| words[usize::from(u16::from_be_bytes([b[0], b[1]]) & 2047)])
            .collect::<Vec<_>>()
            .join(" ")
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
        let name = name.trim();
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
        let primary = read_limited(path).and_then(|b| Self::decode(&b, password, false));
        match primary {
            Ok(v) => Ok(v),
            Err(e @ Error::Unsupported(_)) => Err(e),
            Err(primary_error) => {
                // A backup is never automatically written back over the primary.
                if let Ok(mut v) =
                    read_limited(&backup_path(path)).and_then(|b| Self::decode(&b, password, false))
                {
                    v.loaded_from_backup = true;
                    Ok(v)
                } else {
                    Err(primary_error)
                }
            }
        }
    }
    pub fn decode(bytes: &[u8], secret: &[u8], recovery: bool) -> Result<Self> {
        Self::decode_version(bytes, secret, recovery, 6)
    }
    pub(crate) fn read_v5_copy(path: &Path, password: &[u8]) -> Result<Self> {
        Self::decode_version(&read_limited(path)?, password, false, 5)
    }
    fn decode_version(bytes: &[u8], secret: &[u8], recovery: bool, version: u32) -> Result<Self> {
        let (mut header, dek, clear) = Self::decrypt_version(bytes, secret, recovery, version)?;
        let body = if version == 5 {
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
        })
    }
    pub fn legacy_v4_archive(path: &Path, password: &[u8]) -> Result<Secret> {
        let (_, _, archive) = Self::decrypt_version(&read_limited(path)?, password, false, 4)?;
        if archive.len() < 1024 || archive.len() % 512 != 0 {
            return Err(Error::Invalid(
                "Legacy vault does not contain a complete tar archive".into(),
            ));
        }
        Ok(archive)
    }

    fn decrypt_version(
        bytes: &[u8],
        secret: &[u8],
        recovery: bool,
        version: u32,
    ) -> Result<(Header, Secret, Secret)> {
        if bytes.len() < 40 || bytes.len() as u64 > MAX_VAULT {
            return Err(Error::Authentication);
        }
        let magic = match version {
            4 => b"LOKLM04\0",
            5 => MAGIC_V5,
            _ => MAGIC,
        };
        if &bytes[..8] != magic {
            return Err(Error::Unsupported(
                "Unlock requires v6. Use account copy for v5; earlier archives require separate export.".into(),
            ));
        }
        let n = u32::from_be_bytes(bytes[8..12].try_into().unwrap()) as usize;
        if n > 1024 * 1024 || 12 + n + 28 > bytes.len() {
            return Err(Error::Authentication);
        }
        let header: Header = serde_json::from_slice(&bytes[12..12 + n])?;
        if header.version != version || header.recovery_entries.len() > 32 {
            return Err(Error::Authentication);
        }
        let dek = if recovery {
            let text = std::str::from_utf8(secret).map_err(|_| Error::Authentication)?;
            let normalized = Zeroizing::new(
                text.nfc()
                    .collect::<String>()
                    .to_lowercase()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" "),
            );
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
            recovered.ok_or(Error::Authentication)?
        } else {
            let kek = crypto::derive(secret, &crypto::decode(&header.password_salt)?)?;
            crypto::unwrap(&kek, &header.password_wrapped_dek)?
        };
        let frame = &bytes[12 + n..];
        let mut ct = frame[28..].to_vec();
        ct.extend(&frame[12..28]);
        let clear = crypto::decrypt(&dek, &frame[..12], &ct, &[])?;
        Ok((header, dek, clear))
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
        })
    }
    pub fn encode(&self) -> Result<Vec<u8>> {
        let header = serde_json::to_vec(&self.header)?;
        let clear = Zeroizing::new(serde_json::to_vec(&self.body)?);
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
        let phrase = Zeroizing::new(Self::recovery_phrase_for(&self.header.recovery_lang));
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
    let classes = [
        s.chars().any(|c| c.is_ascii_uppercase()),
        s.chars().any(|c| c.is_ascii_lowercase()),
        s.chars().any(|c| c.is_ascii_digit()),
        s.chars().any(|c| !c.is_ascii_alphanumeric()),
    ];
    if s.chars().count() < 10 || s.len() > 4096 || classes.iter().filter(|&&b| b).count() < 3 {
        return Err(Error::Invalid(
            "Use at least 10 characters and 3 of uppercase, lowercase, digits, symbols".into(),
        ));
    }
    Ok(())
}

pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| Error::Invalid("Missing parent directory".into()))?;
    fs::create_dir_all(parent)?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    temp.persist(path).map_err(|e| Error::Io(e.error))?;
    #[cfg(unix)]
    fs::File::open(parent)?.sync_all()?;
    Ok(())
}
