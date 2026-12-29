use crate::{Result, check, local};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Model {
    pub filename: String,
    url: String,
    size_bytes: u64,
    #[serde(rename = "sha256")]
    hash: &'static str,
}

pub fn catalog() -> [Model; 3] {
    serde_json::from_str(include_str!("../models.json")).unwrap()
}

pub fn verify(path: &Path, size: u64, hash: &str) -> Result<bool> {
    if !local(path) || !path.is_file() || path.metadata()?.len() != size {
        return Ok(false);
    }
    let mut file = File::open(path)?;
    let mut sha = Sha256::new();
    let mut buf = vec![0; 1024 * 1024];
    loop {
        check()?;
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        sha.update(&buf[..n]);
    }
    Ok(format!("{:x}", sha.finalize()) == hash)
}

pub fn space(free: u64, needed: u64) -> Result<()> {
    if free < needed {
        Err("disk".into())
    } else {
        Ok(())
    }
}

impl Model {
    fn partial(&self, cache: &Path) -> PathBuf {
        cache.join(format!("{}.partial", self.filename))
    }
    fn remaining(&self, cache: &Path) -> u64 {
        let n = self
            .partial(cache)
            .metadata()
            .map(|m| m.len())
            .unwrap_or_default();
        if n < self.size_bytes {
            self.size_bytes - n
        } else {
            self.size_bytes
        }
    }
    fn find(&self, dirs: &[PathBuf]) -> Result<Option<PathBuf>> {
        for dir in dirs {
            let path = dir.join(&self.filename);
            if verify(&path, self.size_bytes, self.hash)? {
                return Ok(Some(path));
            }
        }
        Ok(None)
    }
    // A pause during the final hash can leave a complete file. Verify it
    // locally before budgeting or requesting any additional network bytes.
    fn recover(&self, cache: &Path) -> Result<Option<PathBuf>> {
        let partial = self.partial(cache);
        if !verify(&partial, self.size_bytes, self.hash)? {
            return Ok(None);
        }
        let dest = cache.join(&self.filename);
        fs::rename(partial, &dest)?;
        Ok(Some(dest))
    }
    fn fetch(&self, cache: &Path, progress: &impl Fn(&str, u64)) -> Result<PathBuf> {
        let partial = self.partial(cache);
        let dest = cache.join(&self.filename);
        if partial.try_exists()? && !local(&partial) {
            return Err("failed".into());
        }
        let mut offset = self.size_bytes - self.remaining(cache);
        let client = reqwest::blocking::Client::builder()
            .connect_timeout(Duration::from_secs(12))
            .timeout(Duration::from_secs(3600))
            .https_only(!cfg!(test))
            .build()
            .map_err(|_| "network")?;
        let mut req = client.get(&self.url);
        if offset > 0 {
            req = req.header("Range", format!("bytes={offset}-"))
        }
        check()?;
        let mut response = req.send().map_err(|_| "network")?;
        match response.status().as_u16() {
            200 => offset = 0,
            206 if response
                .headers()
                .get("content-range")
                .and_then(|v| v.to_str().ok())
                == Some(&format!(
                    "bytes {offset}-{}/{}",
                    self.size_bytes - 1,
                    self.size_bytes
                )) => {}
            _ => return Err("network".into()),
        }
        let mut out = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(offset == 0)
            .append(offset != 0)
            .open(&partial)?;
        let mut buf = vec![0; 256 * 1024];
        let mut last = 0;
        loop {
            check()?;
            let n = response.read(&mut buf).map_err(|_| "network")?;
            if n == 0 {
                break;
            }
            offset += n as u64;
            if offset > self.size_bytes {
                return Err("checksum".into());
            }
            out.write_all(&buf[..n])?;
            let pct = offset * 100 / self.size_bytes;
            if pct != last {
                progress(&format!("model-progress:{}", self.filename), offset);
                last = pct;
            }
        }
        out.sync_all()?;
        drop(out);
        if offset != self.size_bytes {
            return Err("network".into());
        }
        progress("verify", self.size_bytes);
        if !verify(&partial, self.size_bytes, self.hash)? {
            fs::remove_file(partial)?;
            return Err("checksum".into());
        }
        fs::rename(partial, &dest)?;
        Ok(dest)
    }
}

pub fn prepare(
    selected: [bool; 3],
    dirs: &[PathBuf],
    cache: &Path,
    free: u64,
    reserve: u64,
    progress: impl Fn(&str, u64, u64, u64),
) -> Result<Vec<PathBuf>> {
    progress("verify", 3, 0, 0);
    let mut plan = Vec::new();
    let mut required = reserve;
    for (model, take) in catalog().into_iter().zip(selected) {
        if take {
            let found = match model.find(dirs)? {
                Some(path) => Some(path),
                None => model.recover(cache)?,
            };
            if found.is_none() {
                required += model.remaining(cache)
            }
            plan.push((model, found));
        }
    }
    space(free, required)?;
    let mut paths = Vec::new();
    // Reserve 5% for staging and discovery and the last 10% for NSIS.
    let total = plan.iter().map(|(model, _)| model.size_bytes).sum::<u64>();
    let mut completed = 0;
    for (model, found) in plan {
        let report = |key: &str, bytes: u64| {
            progress(
                key,
                5 + (completed + bytes) * 85 / total,
                bytes,
                model.size_bytes,
            )
        };
        paths.push(if let Some(path) = found {
            report(&format!("model-skip:{}", model.filename), model.size_bytes);
            path
        } else {
            model.fetch(cache, &report)?
        });
        completed += model.size_bytes;
    }
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader},
        net::TcpListener,
    };
    static TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
    fn fixture(port: u16) -> Model {
        Model {
            filename: "demo.gguf".into(),
            url: format!("http://127.0.0.1:{port}/"),
            size_bytes: 3,
            hash: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        }
    }
    #[test]
    fn cancellation_keeps_partial_for_retry() {
        let _lock = TEST.lock().unwrap();
        let d = tempfile::tempdir().unwrap();
        let model = fixture(0);
        let partial = model.partial(d.path());
        fs::write(&partial, b"a").unwrap();
        crate::cancel();
        assert_eq!(
            model.fetch(d.path(), &|_, _| {}).unwrap_err().to_string(),
            "cancelled"
        );
        crate::CANCEL.store(false, std::sync::atomic::Ordering::Release);
        assert_eq!(fs::read(&partial).unwrap(), b"a");
        fs::write(&partial, b"abc").unwrap();
        assert_eq!(
            model.recover(d.path()).unwrap(),
            Some(d.path().join("demo.gguf"))
        );
        assert!(!partial.exists());
    }
    #[test]
    fn pause_during_transfer_then_resume_from_exact_offset() {
        let _lock = TEST.lock().unwrap();
        let d = tempfile::tempdir().unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let m = fixture(listener.local_addr().unwrap().port());
        let server = std::thread::spawn(move || {
            for resume in [false, true] {
                let (mut stream, _) = listener.accept().unwrap();
                let headers = BufReader::new(&stream)
                    .lines()
                    .map(|s| s.unwrap().to_lowercase())
                    .take_while(|s| !s.is_empty())
                    .collect::<Vec<_>>();
                assert_eq!(headers.contains(&"range: bytes=1-".to_owned()), resume);
                let response = if resume {
                    "206 Partial Content\r\nContent-Range: bytes 1-2/3\r\nContent-Length: 2\r\n\r\nbc"
                } else {
                    "200 OK\r\nContent-Length: 3\r\n\r\na"
                };
                write!(stream, "HTTP/1.1 {response}").unwrap();
            }
        });
        let error = m
            .fetch(d.path(), &|_, n| {
                assert_eq!(n, 1);
                crate::cancel();
            })
            .unwrap_err();
        crate::CANCEL.store(false, std::sync::atomic::Ordering::Release);
        assert_eq!(error.to_string(), "cancelled");
        assert_eq!(fs::read(m.partial(d.path())).unwrap(), b"a");
        let done = m.fetch(d.path(), &|_, _| {}).unwrap();
        assert_eq!(fs::read(done).unwrap(), b"abc");
        server.join().unwrap();
    }
    #[test]
    fn offline_reuse_and_disk() {
        let _lock = TEST.lock().unwrap();
        let d = tempfile::tempdir().unwrap();
        let m = fixture(0);
        let path = d.path().join(&m.filename);
        fs::write(&path, b"abc").unwrap();
        assert_eq!(m.find(&[d.path().into()]).unwrap(), Some(path));
        assert!(m.fetch(d.path(), &|_, _| {}).is_err());
        assert!(space(8, 9).is_err());
        assert!(space(9, 9).is_ok());
        assert!(
            catalog()
                .iter()
                .all(|m| m.url.starts_with("https://") && m.hash.len() == 64)
        );
    }
    #[test]
    fn resume_or_restart_and_reject_corruption() {
        let _lock = TEST.lock().unwrap();
        for (status, body) in [
            ("206 Partial Content\r\nContent-Range: bytes 1-2/3", "bc"),
            ("200 OK", "abc"),
            ("200 OK", "bad"),
        ] {
            let d = tempfile::tempdir().unwrap();
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let m = fixture(listener.local_addr().unwrap().port());
            fs::write(m.partial(d.path()), b"a").unwrap();
            let server = std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                let mut lines = BufReader::new(&stream)
                    .lines()
                    .map(|s| s.unwrap())
                    .take_while(|s| !s.is_empty());
                assert!(lines.any(|s| s.to_lowercase() == "range: bytes=1-"));
                write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            });
            assert_eq!(m.fetch(d.path(), &|_, _| {}).is_ok(), body != "bad");
            server.join().unwrap();
            assert!(!m.partial(d.path()).exists());
        }
    }
}
