//! Model files: first-launch download after user confirmation (Art. 8.2).

mod http_download;

use std::sync::mpsc::Sender;
use std::thread;

use crate::core::types::DownloadJob;

#[derive(Debug)]
pub enum Progress {
    File { name: String, done: u64, total: Option<u64> },
    Finished,
    Failed(String),
}

/// Download `jobs` on a background thread, reporting through `tx`.
pub fn spawn(jobs: Vec<DownloadJob>, tx: Sender<Progress>, notify: impl Fn() + Send + 'static) {
    thread::spawn(move || {
        let result = http_download::download_all(&jobs, |name, done, total| {
            let _ = tx.send(Progress::File { name: name.to_owned(), done, total });
            notify();
        });
        let _ = tx.send(match result {
            Ok(()) => Progress::Finished,
            Err(e) => Progress::Failed(e.to_string()),
        });
        notify();
    });
}
