//! `verified-models.toml` next to the config: SHA-256, size and modification time of every model
//! file that matched a trusted hash. Model folders are never written to; a file is re-hashed
//! only when its size or time changes.

use std::collections::BTreeMap;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const FILE_NAME: &str = "verified-models.toml";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Entry {
    sha256: String,
    size: u64,
    mtime: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct FileFormat {
    #[serde(default)]
    files: BTreeMap<String, Entry>,
}

pub struct Records {
    path: PathBuf,
    lock: Mutex<()>,
}

fn stat(file: &Path) -> Option<(u64, u64)> {
    let meta = std::fs::metadata(file).ok()?;
    let nanos = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos();
    Some((meta.len(), u64::try_from(nanos).ok()?))
}

fn key(file: &Path) -> String {
    std::path::absolute(file).unwrap_or_else(|_| file.to_path_buf()).display().to_string()
}

impl Records {
    pub fn new(path: PathBuf) -> Self {
        Self { path, lock: Mutex::new(()) }
    }

    fn read(&self) -> FileFormat {
        std::fs::read_to_string(&self.path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }

    /// The recorded SHA-256 when the record still describes the file on disk.
    pub fn current(&self, file: &Path) -> Option<String> {
        let _guard = self.lock.lock().unwrap_or_else(|p| p.into_inner());
        let entry = self.read().files.remove(&key(file))?;
        (stat(file) == Some((entry.size, entry.mtime))).then_some(entry.sha256)
    }

    /// Records `file` as matching `sha256`.
    pub fn record(&self, file: &Path, sha256: &str) -> io::Result<()> {
        let (size, mtime) = stat(file).ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        let _guard = self.lock.lock().unwrap_or_else(|p| p.into_inner());
        let mut data = self.read();
        data.files.insert(key(file), Entry { sha256: sha256.to_owned(), size, mtime });
        let text = toml::to_string_pretty(&data).map_err(io::Error::other)?;
        std::fs::write(&self.path, text)
    }
}

pub fn hex(digest: &[u8]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha256_file(path: &Path) -> io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex(&hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorded_file_stays_current_until_it_changes() {
        let dir = std::env::temp_dir().join(format!("rustyfish-records-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.onnx");
        std::fs::write(&file, b"abc").unwrap();
        let sha = sha256_file(&file).unwrap();
        assert_eq!(sha, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let records = Records::new(dir.join(FILE_NAME));
        assert_eq!(records.current(&file), None);
        records.record(&file, &sha).unwrap();
        assert_eq!(records.current(&file), Some(sha));
        std::fs::write(&file, b"abcd").unwrap();
        assert_eq!(records.current(&file), None);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "only the model file and the records file");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
