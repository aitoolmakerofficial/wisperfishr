//! `ModelDownloader`: downloads model files only after `DownloadApproved` (Art. 8.2), accepts
//! them only with the expected SHA-256, installs a model folder in one rename, then asks the
//! controller to reload models. `DownloadCancelListener` stops it from another thread.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::core::error::CoreError;
use crate::core::events::{Command, Event};
use crate::core::interfaces::{Listener, ListenerContext};
use crate::core::types::{DownloadJob, DownloadStage};

use super::records::Records;
use super::{archive, http_download, Stop};

pub struct ModelDownloader {
    cancel: Arc<AtomicBool>,
    records: Arc<Records>,
}

impl ModelDownloader {
    pub fn new(cancel: Arc<AtomicBool>, records: Arc<Records>) -> Self {
        Self { cancel, records }
    }
}

impl Listener for ModelDownloader {
    fn name(&self) -> &str {
        "model-downloader"
    }

    fn on_event(&mut self, event: &Event, ctx: &ListenerContext) {
        let Event::DownloadApproved(jobs) = event else {
            return;
        };
        self.cancel.store(false, Ordering::Relaxed);
        let result = jobs.iter().try_for_each(|job| run(job, &self.cancel, &self.records, ctx));
        match result {
            Ok(()) => {
                ctx.events.publish(Event::DownloadFinished);
                ctx.commands.send(Command::ReloadModels);
            }
            Err(Stop::Cancelled) => ctx.events.publish(Event::DownloadCancelled),
            Err(Stop::Failed(e)) => ctx.events.publish(Event::DownloadFailed(e)),
        }
    }
}

/// Sets the flag `ModelDownloader` checks between chunks.
pub struct DownloadCancelListener {
    cancel: Arc<AtomicBool>,
}

impl DownloadCancelListener {
    pub fn new(cancel: Arc<AtomicBool>) -> Self {
        Self { cancel }
    }
}

impl Listener for DownloadCancelListener {
    fn name(&self) -> &str {
        "download-cancel"
    }

    fn on_event(&mut self, event: &Event, _ctx: &ListenerContext) {
        if *event == Event::DownloadCancelRequested {
            self.cancel.store(true, Ordering::Relaxed);
        }
    }
}

fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(suffix);
    path.with_file_name(name)
}

fn run(job: &DownloadJob, cancel: &AtomicBool, records: &Records, ctx: &ListenerContext) -> Result<(), Stop> {
    let publish = |name: &str, stage, done, total| {
        let dest = job.dest.clone();
        ctx.events.publish(Event::DownloadProgress { name: name.to_owned(), dest, stage, done, total });
    };
    let download_name = job.url.rsplit('/').next().unwrap_or_default().to_owned();
    let tmp = sibling(&job.dest, if job.unpack.is_empty() { ".part" } else { ".archive.part" });
    let fetched = http_download::fetch(&job.url, &tmp, cancel, |done, total| {
        publish(&download_name, DownloadStage::Downloading, done, total.or(job.bytes));
    });
    let result = fetched.and_then(|sha| {
        publish(&download_name, DownloadStage::Verifying, 0, None);
        if job.sha256.as_deref().is_some_and(|want| !want.eq_ignore_ascii_case(&sha)) {
            return Err(Stop::Failed(CoreError::ChecksumMismatch(download_name.clone())));
        }
        if job.unpack.is_empty() {
            install_file(&tmp, &job.dest, &sha, records)
        } else {
            install_archive(&tmp, job, cancel, records, |name, done| publish(name, DownloadStage::Installing, done, None))
        }
    });
    let _ = std::fs::remove_file(&tmp);
    result
}

fn install_file(tmp: &Path, dest: &Path, sha: &str, records: &Records) -> Result<(), Stop> {
    let failed = |e: std::io::Error| Stop::Failed(e.into());
    std::fs::rename(tmp, dest).map_err(failed)?;
    records.record(dest, sha).map_err(failed)
}

/// Unpacks into `<dest>.unpack`, records the hashes, then swaps it in for `dest`.
fn install_archive(
    tmp: &Path,
    job: &DownloadJob,
    cancel: &AtomicBool,
    records: &Records,
    progress: impl FnMut(&str, u64),
) -> Result<(), Stop> {
    let failed = |e: std::io::Error| Stop::Failed(e.into());
    let (staging, old) = (sibling(&job.dest, ".unpack"), sibling(&job.dest, ".old"));
    let _ = std::fs::remove_dir_all(&staging);
    let installed = (|| {
        let hashes = archive::unpack(tmp, &staging, &job.unpack, cancel, progress)?;
        let _ = std::fs::remove_dir_all(&old);
        let replaced = job.dest.exists();
        if replaced {
            std::fs::rename(&job.dest, &old).map_err(failed)?;
        }
        if let Err(e) = std::fs::rename(&staging, &job.dest) {
            if replaced {
                let _ = std::fs::rename(&old, &job.dest);
            }
            return Err(failed(e));
        }
        let _ = std::fs::remove_dir_all(&old);
        for (name, sha) in &hashes {
            records.record(&job.dest.join(name), sha).map_err(failed)?;
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&staging);
    installed
}
