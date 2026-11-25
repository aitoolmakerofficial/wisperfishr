//! Safe `.tar.bz2` unpacking: only the wanted regular files, written by their file name into a
//! fresh folder (no paths from the archive, no links), with size limits.

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use sha2::{Digest, Sha256};

use crate::core::error::CoreError;

use super::records::hex;
use super::Stop;

const MAX_FILE: u64 = 4 << 30;
const MAX_TOTAL: u64 = 8 << 30;

/// Unpacks the files named in `wanted` from `archive` into `into` (created). Returns their
/// SHA-256 by name. `progress(name, done)` is called about every MiB of output.
pub fn unpack(
    archive: &Path,
    into: &Path,
    wanted: &[String],
    cancel: &AtomicBool,
    mut progress: impl FnMut(&str, u64),
) -> Result<HashMap<String, String>, Stop> {
    let unsafe_archive = |e: String| Stop::Failed(CoreError::UnsafeArchive(e));
    std::fs::create_dir_all(into).map_err(|e| Stop::Failed(e.into()))?;
    let file = std::fs::File::open(archive).map_err(|e| Stop::Failed(e.into()))?;
    let decoder = bzip2::read::BzDecoder::new(io::BufReader::new(file));
    let mut tar = tar::Archive::new(decoder);
    let mut hashes = HashMap::new();
    let mut total = 0u64;
    for entry in tar.entries().map_err(|e| unsafe_archive(e.to_string()))? {
        if cancel.load(Ordering::Relaxed) {
            return Err(Stop::Cancelled);
        }
        let mut entry = entry.map_err(|e| unsafe_archive(e.to_string()))?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let path = entry.path().map_err(|e| unsafe_archive(e.to_string()))?.into_owned();
        let Some(name) = path.file_name().and_then(|n| n.to_str()).map(str::to_owned) else {
            continue;
        };
        if !wanted.contains(&name) {
            continue;
        }
        if hashes.contains_key(&name) {
            return Err(unsafe_archive(format!("{name} appears twice")));
        }
        let size = entry.size();
        total += size;
        if size > MAX_FILE || total > MAX_TOTAL {
            return Err(unsafe_archive(format!("{name} is too large")));
        }
        let sha = copy(&mut entry, &into.join(&name), size, cancel, |done| progress(&name, done))?;
        hashes.insert(name, sha);
    }
    if let Some(missing) = wanted.iter().find(|w| !hashes.contains_key(*w)) {
        return Err(Stop::Failed(CoreError::ArchiveIncomplete(missing.clone())));
    }
    Ok(hashes)
}

fn copy(
    from: &mut impl Read,
    to: &Path,
    size: u64,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64),
) -> Result<String, Stop> {
    let mut out = std::fs::File::create(to).map_err(|e| Stop::Failed(e.into()))?;
    let mut limited = from.take(size);
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    let (mut done, mut last_report) = (0u64, 0u64);
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Stop::Cancelled);
        }
        let n = limited.read(&mut buf).map_err(|e| Stop::Failed(CoreError::UnsafeArchive(e.to_string())))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(|e| Stop::Failed(e.into()))?;
        hasher.update(&buf[..n]);
        done += n as u64;
        if done - last_report >= 1 << 20 {
            last_report = done;
            progress(done);
        }
    }
    out.flush().map_err(|e| Stop::Failed(e.into()))?;
    if done != size {
        return Err(Stop::Failed(CoreError::UnsafeArchive("truncated archive".into())));
    }
    Ok(hex(&hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rustyfish-archive-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn make_archive(path: &Path, files: &[(&str, &[u8])], link: Option<&str>) {
        let out = std::fs::File::create(path).unwrap();
        let enc = bzip2::write::BzEncoder::new(out, bzip2::Compression::fast());
        let mut b = tar::Builder::new(enc);
        for (name, data) in files {
            let mut h = tar::Header::new_gnu();
            h.set_size(data.len() as u64);
            h.set_mode(0o644);
            h.set_cksum();
            b.append_data(&mut h, name, *data).unwrap();
        }
        if let Some(target) = link {
            let mut h = tar::Header::new_gnu();
            h.set_entry_type(tar::EntryType::Symlink);
            h.set_size(0);
            b.append_link(&mut h, "pkg/tokens.txt.link", target).unwrap();
        }
        b.into_inner().unwrap().finish().unwrap();
    }

    #[test]
    fn takes_only_wanted_files_by_name() {
        let dir = temp("ok");
        let archive = dir.join("m.tar.bz2");
        make_archive(&archive, &[("pkg/a.onnx", b"abc"), ("pkg/test_wavs/0.wav", b"x"), ("pkg/b.txt", b"tok")], Some("../../etc/passwd"));
        let into = dir.join("out");
        let wanted = vec!["a.onnx".to_owned(), "b.txt".to_owned()];
        let hashes = unpack(&archive, &into, &wanted, &AtomicBool::new(false), |_, _| {}).unwrap();
        assert_eq!(hashes["a.onnx"], "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let mut names: Vec<String> = std::fs::read_dir(&into).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        assert_eq!(names, vec!["a.onnx", "b.txt"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_file_and_cancel_are_reported() {
        let dir = temp("bad");
        let archive = dir.join("m.tar.bz2");
        make_archive(&archive, &[("pkg/a.onnx", b"abc")], None);
        let wanted = vec!["a.onnx".to_owned(), "tokens.txt".to_owned()];
        let r = unpack(&archive, &dir.join("out"), &wanted, &AtomicBool::new(false), |_, _| {});
        assert!(matches!(r, Err(Stop::Failed(CoreError::ArchiveIncomplete(n))) if n == "tokens.txt"));
        let r = unpack(&archive, &dir.join("out2"), &wanted, &AtomicBool::new(true), |_, _| {});
        assert!(matches!(r, Err(Stop::Cancelled)));
        std::fs::write(&archive, b"not an archive").unwrap();
        let r = unpack(&archive, &dir.join("out3"), &wanted, &AtomicBool::new(false), |_, _| {});
        assert!(matches!(r, Err(Stop::Failed(CoreError::UnsafeArchive(_)))));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
