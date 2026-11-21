//! First-launch model download. Runs ONLY after explicit user confirmation in the UI.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::thread;

use crate::config::Config;
use crate::error::{AppError, Result};

#[derive(Debug)]
pub enum Progress {
    File { name: String, done: u64, total: Option<u64> },
    Finished,
    Failed(String),
}

/// Files that are missing and would be downloaded: (url, destination).
pub fn plan(cfg: &Config) -> Vec<(String, PathBuf)> {
    let mut jobs: Vec<(String, PathBuf)> = cfg
        .download
        .model_files
        .iter()
        .map(|f| (f.url.clone(), cfg.model_dir.join(&f.name)))
        .filter(|(_, dest)| !dest.is_file())
        .collect();
    if cfg.vad_missing() {
        jobs.push((cfg.download.vad_url.clone(), cfg.vad_model.clone()));
    }
    jobs
}

pub fn spawn(jobs: Vec<(String, PathBuf)>, tx: Sender<Progress>, notify: impl Fn() + Send + 'static) {
    thread::spawn(move || {
        for (url, dest) in &jobs {
            if let Err(e) = fetch(url, dest, &tx, &notify) {
                let _ = tx.send(Progress::Failed(e.to_string()));
                notify();
                return;
            }
        }
        let _ = tx.send(Progress::Finished);
        notify();
    });
}

fn fetch(url: &str, dest: &Path, tx: &Sender<Progress>, notify: &impl Fn()) -> Result<()> {
    let name = dest
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut resp = ureq::get(url)
        .call()
        .map_err(|e| AppError::Download(format!("{url}: {e}")))?;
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
        let n = reader
            .read(&mut buf)
            .map_err(|e| AppError::Download(format!("{url}: {e}")))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])?;
        done += n as u64;
        if done - last_report >= 1 << 20 {
            last_report = done;
            let _ = tx.send(Progress::File { name: name.clone(), done, total });
            notify();
        }
    }
    out.flush()?;
    drop(out);
    if let Some(t) = total {
        if t != done {
            let _ = std::fs::remove_file(&tmp);
            return Err(AppError::Download(format!("{name}: got {done} of {t} bytes")));
        }
    }
    std::fs::rename(&tmp, dest)?;
    let _ = tx.send(Progress::File { name, done, total });
    notify();
    Ok(())
}
