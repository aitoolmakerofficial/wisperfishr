//! HTTPS download of one file. Called ONLY after explicit user confirmation (Art. 8.2).

use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use sha2::{Digest, Sha256};

use crate::core::error::CoreError;

use super::records::hex;
use super::Stop;

/// Downloads `url` into `tmp`, returning the SHA-256 of what was written.
/// `progress(done, total)` is called about every MiB.
pub fn fetch(
    url: &str,
    tmp: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64, Option<u64>),
) -> Result<String, Stop> {
    let fail = |e: String| Stop::Failed(CoreError::Download(format!("{url}: {e}")));
    if let Some(parent) = tmp.parent() {
        std::fs::create_dir_all(parent).map_err(|e| Stop::Failed(e.into()))?;
    }
    let mut resp = ureq::get(url).call().map_err(|e| fail(e.to_string()))?;
    let total = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    let mut reader = resp.body_mut().as_reader();

    let mut out = std::fs::File::create(tmp).map_err(|e| Stop::Failed(e.into()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    let (mut done, mut last_report) = (0u64, 0u64);
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Stop::Cancelled);
        }
        let n = reader.read(&mut buf).map_err(|e| fail(e.to_string()))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(|e| Stop::Failed(e.into()))?;
        hasher.update(&buf[..n]);
        done += n as u64;
        if done - last_report >= 1 << 20 {
            last_report = done;
            progress(done, total);
        }
    }
    out.flush().map_err(|e| Stop::Failed(e.into()))?;
    progress(done, total);
    if let Some(t) = total.filter(|t| *t != done) {
        let name = tmp.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        return Err(Stop::Failed(CoreError::DownloadIncomplete { name, done, total: t }));
    }
    Ok(hex(&hasher.finalize()))
}
