//! `ModelDownloader`: downloads model files only after `DownloadApproved` (Art. 8.2),
//! then asks the controller to reload models.

use crate::core::events::{Command, Event};
use crate::core::interfaces::{Listener, ListenerContext};

use super::http_download;

#[derive(Default)]
pub struct ModelDownloader;

impl Listener for ModelDownloader {
    fn name(&self) -> &str {
        "model-downloader"
    }

    fn on_event(&mut self, event: &Event, ctx: &ListenerContext) {
        let Event::DownloadApproved(jobs) = event else {
            return;
        };
        let result = http_download::download_all(jobs, |name, done, total| {
            ctx.events.publish(Event::DownloadProgress { name: name.to_owned(), done, total });
        });
        match result {
            Ok(()) => {
                ctx.events.publish(Event::DownloadFinished);
                ctx.commands.send(Command::ReloadModels);
            }
            Err(e) => ctx.events.publish(Event::DownloadFailed(e.to_string())),
        }
    }
}
