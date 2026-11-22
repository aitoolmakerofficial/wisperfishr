//! HTTP download of model files. Called ONLY after explicit user confirmation (Art. 8.2).

use std::io::{Read, Write};

use crate::core::error::CoreError;
use crate::core::types::DownloadJob;

/// Download every job in order. `progress(name, done_bytes, total_bytes)` is called ~every MiB.
pub fn download_all(
    jobs: &[DownloadJob],
    mut progress: impl FnMut(&str, u64, Option<u64>),
) -> Result<(), CoreError> {
    for job in jobs {
        fetch(job, &mut progress)?;
    }
    Ok(())
}

fn fetch(job: &DownloadJob, progress: &mut impl FnMut(&str, u64, Option<u64>)) -> Result<(), CoreError> {
    let url = &job.url;
    let dest = &job.dest;
    let name = dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut resp = ureq::get(url)
        .call()
        .map_err(|e| CoreError::Download(format!("{url}: {e}")))?;
    let total = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    let mut reader = resp.body_mut().as_reader();

    // Write to a temp file and rename at the end so a partial file never looks valid.
    let tmp = dest.with_extension("part");
    let mut out = std::fs::File::create(&tmp)?;
    let mut buf = vec![0u8; 1 << 16];
    let mut done = 0u64;
    let mut last_report = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|e| CoreError::Download(format!("{url}: {e}")))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])?;
        done += n as u64;
        if done - last_report >= 1 << 20 {
            last_report = done;
            progress(&name, done, total);
        }
    }
    out.flush()?;
    drop(out);
    if let Some(t) = total {
        if t != done {
            let _ = std::fs::remove_file(&tmp);
            return Err(CoreError::DownloadIncomplete { name: name.to_owned(), done, total: t });
        }
    }
    std::fs::rename(&tmp, dest)?;
    progress(&name, done, total);
    Ok(())
}
