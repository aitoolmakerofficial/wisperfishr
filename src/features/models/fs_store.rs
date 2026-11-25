//! `FsModelStore`: the models folder on the local disk.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::core::catalog;
use crate::core::interfaces::ModelStore;
use crate::core::types::{DownloadJob, FileCheck, FolderReport};

use super::records::{self, Records};

/// The models folder; compares files with the official hashes of the supported release in
/// `catalog`, caching the computed hashes in `Records`.
#[derive(Clone)]
pub struct FsModelStore {
    records: Arc<Records>,
}

/// File name, path and official SHA-256 of every file of `id`.
fn files(root: &Path, id: &str) -> Vec<(String, PathBuf, Option<&'static str>)> {
    if id == catalog::VAD_ID {
        let path = catalog::vad_path(root);
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        return vec![(name, path, Some(catalog::VAD_SHA256))];
    }
    catalog::model(id)
        .map(|m| m.files.iter().map(|f| ((*f).to_owned(), m.dir(root).join(f), m.file_sha256(f))).collect())
        .unwrap_or_default()
}

impl FsModelStore {
    pub fn new(records: Arc<Records>) -> Self {
        Self { records }
    }

    /// SHA-256 of `path`: the cached one while the file is unchanged, unless `fresh`.
    fn sha256(&self, path: &Path, fresh: bool) -> Option<String> {
        if !fresh {
            if let Some(sha) = self.records.current(path) {
                return Some(sha);
            }
        }
        let sha = records::sha256_file(path).ok()?;
        if let Err(e) = self.records.record(path, &sha) {
            log::warn!("cannot record the hash of {}: {e}", path.display());
        }
        Some(sha)
    }
}

impl ModelStore for FsModelStore {
    fn installed(&self, root: &Path, id: &str) -> bool {
        if id == catalog::VAD_ID {
            return catalog::vad_path(root).is_file();
        }
        catalog::model(id).is_some_and(|m| {
            let dir = m.dir(root);
            m.files.iter().all(|f| dir.join(f).is_file())
        })
    }

    fn verified(&self, root: &Path, id: &str) -> bool {
        let list = files(root, id);
        !list.is_empty()
            && list.iter().all(|(_, path, official)| {
                path.is_file() && official.is_some_and(|o| self.sha256(path, false).as_deref() == Some(o))
            })
    }

    fn check(&self, root: &Path, id: &str) -> Vec<(String, FileCheck)> {
        files(root, id)
            .into_iter()
            .map(|(name, path, official)| {
                let result = match (path.is_file().then(|| self.sha256(&path, true)).flatten(), official) {
                    (None, _) => FileCheck::Missing,
                    (Some(sha), Some(o)) if sha == o => FileCheck::Official,
                    (Some(sha), Some(_)) => FileCheck::Different { sha256: sha },
                    (Some(sha), None) => FileCheck::NoReference { sha256: sha },
                };
                (name, result)
            })
            .collect()
    }

    fn install_jobs(&self, root: &Path, id: &str) -> Vec<DownloadJob> {
        let mut jobs = Vec::new();
        if let Some((m, archive)) = catalog::model(id).and_then(|m| m.archive.as_ref().map(|a| (m, a))) {
            if !self.installed(root, id) {
                jobs.push(DownloadJob {
                    url: archive.url.into(),
                    dest: m.dir(root),
                    sha256: Some(archive.sha256.into()),
                    bytes: Some(archive.bytes),
                    unpack: m.files.iter().map(|f| (*f).to_owned()).collect(),
                });
            }
        }
        if !self.installed(root, catalog::VAD_ID) {
            jobs.push(DownloadJob {
                sha256: Some(catalog::VAD_SHA256.into()),
                bytes: Some(catalog::VAD_BYTES),
                ..DownloadJob::file(catalog::VAD_URL, catalog::vad_path(root))
            });
        }
        jobs
    }

    fn inspect(&self, root: &Path) -> FolderReport {
        let exists = root.is_dir();
        let foreign = exists && is_foreign(root);
        let base = nearest_existing(root);
        FolderReport {
            exists,
            foreign,
            writable: base.as_deref().is_some_and(writable),
            free_bytes: base.as_deref().and_then(free_bytes),
        }
    }
}

/// Not empty and without `stt` or `vad` inside.
fn is_foreign(root: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(root) else {
        return false;
    };
    let names: Vec<String> = entries.flatten().map(|e| e.file_name().to_string_lossy().to_lowercase()).collect();
    !names.is_empty() && !names.iter().any(|n| n == "stt" || n == "vad")
}

fn nearest_existing(path: &Path) -> Option<PathBuf> {
    let absolute = std::path::absolute(path).ok()?;
    absolute.ancestors().find(|p| p.is_dir()).map(Path::to_path_buf)
}

fn writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".rustyfish-write-test-{}", std::process::id()));
    let ok = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

#[cfg(windows)]
fn free_bytes(dir: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut free = 0u64;
    // SAFETY: `wide` is a NUL-terminated path; the out pointer is valid for the call.
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    (ok != 0).then_some(free)
}

#[cfg(not(windows))]
fn free_bytes(_dir: &Path) -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::types::Settings;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rustyfish-store-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn store(dir: &Path) -> FsModelStore {
        std::fs::create_dir_all(dir).unwrap();
        FsModelStore::new(Arc::new(Records::new(dir.join(records::FILE_NAME))))
    }

    #[test]
    fn install_jobs_list_absent_files() {
        let tmp = temp("jobs");
        let store = store(&tmp);
        let root = Path::new("this/does/not/exist");
        let jobs = store.install_jobs(root, "parakeet");
        assert_eq!(jobs.len(), 2, "the archive and the VAD model");
        assert_eq!(jobs[0].unpack.len(), 4);
        assert!(jobs[0].sha256.is_some() && jobs[1].sha256.is_some() && jobs[1].unpack.is_empty());
        assert_eq!(store.install_jobs(root, "qwen3").len(), 1);
        assert_eq!(store.install_jobs(root, catalog::VAD_ID).len(), 1);
        let mut s = Settings::default();
        s.models.root = root.into();
        assert!(store.files_missing(&s));
        let status = store.catalog_status(root);
        assert_eq!(status.len(), catalog::MODELS.len() + 1);
        assert!(status.iter().all(|m| !m.installed));
        assert!(status.iter().find(|m| m.id == "qwen3").unwrap().downloads.is_empty());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn installed_when_every_file_is_there() {
        let root = temp("installed");
        let store = store(&root);
        let m = catalog::default_model();
        for f in m.files {
            let p = m.dir(&root).join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"x").unwrap();
        }
        assert!(store.installed(&root, m.id));
        assert!(!store.verified(&root, m.id), "not the official files");
        let checks = store.check(&root, m.id);
        assert_eq!(checks.len(), 4);
        assert!(checks.iter().all(|(_, c)| matches!(c, FileCheck::Different { .. })));
        std::fs::remove_file(m.dir(&root).join(m.files[0])).unwrap();
        assert_eq!(store.check(&root, m.id)[0].1, FileCheck::Missing);
        std::fs::write(m.dir(&root).join(m.files[0]), b"x").unwrap();
        assert!(!store.installed(&root, catalog::VAD_ID));
        assert_eq!(store.install_jobs(&root, m.id).len(), 1, "only the VAD model");

        let vad = catalog::vad_path(&root);
        std::fs::create_dir_all(vad.parent().unwrap()).unwrap();
        std::fs::write(&vad, b"not the real model").unwrap();
        assert!(store.installed(&root, catalog::VAD_ID) && !store.verified(&root, catalog::VAD_ID));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn cached_hash_counts_until_the_file_changes() {
        let root = temp("cache");
        let store = store(&root);
        let vad = catalog::vad_path(&root);
        std::fs::create_dir_all(vad.parent().unwrap()).unwrap();
        std::fs::write(&vad, b"x").unwrap();
        store.records.record(&vad, catalog::VAD_SHA256).unwrap();
        assert!(store.verified(&root, catalog::VAD_ID), "the cached hash is the official one");
        assert_eq!(store.check(&root, catalog::VAD_ID)[0].1, FileCheck::Different { sha256: records::sha256_file(&vad).unwrap() }, "Verify re-hashes");
        assert!(!store.verified(&root, catalog::VAD_ID), "the cache now holds the real hash");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn folder_report() {
        let root = temp("report");
        let store = store(&root.with_extension("records"));
        let missing = store.inspect(&root.join("models"));
        assert!(!missing.exists && !missing.foreign && missing.writable);

        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("photo.jpg"), b"x").unwrap();
        assert!(store.inspect(&root).foreign);

        std::fs::create_dir_all(root.join("stt")).unwrap();
        assert!(!store.inspect(&root).foreign);
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(root.with_extension("records"));
    }
}
