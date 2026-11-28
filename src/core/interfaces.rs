//! ALL interfaces of the system in one place (Art. 2.1).
//!
//! Pipeline stages are small typed interfaces; every reaction is a `Listener`.
//! Implementations live in `features/<feature>/<technology>.rs` (Art. 3).

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Sender;
use std::time::Duration;

use super::bus::CommandSender;
use super::error::CoreError;
use super::events::Event;
use super::catalog;
use super::types::{AudioFrame, CaptureInfo, DownloadJob, FileCheck, FolderReport, ModelStatus, Phrase, Segment, Settings};

/// Messages from the capture device.
#[derive(Debug, Clone, PartialEq)]
pub enum CaptureMsg {
    Frame(AudioFrame),
    Error(CoreError),
}

// ---------------------------------------------------------------------------
// Pipeline stages
// ---------------------------------------------------------------------------

/// Microphone (or any audio source).
pub trait CaptureProvider: Send {
    /// Start delivering frames to `sink`. Capture runs until `stop` or drop.
    fn start(&mut self, sink: Sender<CaptureMsg>) -> Result<CaptureInfo, CoreError>;
    fn stop(&mut self);
}

/// Device audio → mono 16 kHz.
pub trait ResamplerProvider: Send {
    fn process(&mut self, frame: &AudioFrame) -> Result<Vec<f32>, CoreError>;
    /// Return buffered tail at the end of a session and reset.
    fn flush(&mut self) -> Vec<f32>;
}

/// Speech segmentation of a mono 16 kHz stream.
pub trait VadProvider: Send {
    fn push(&mut self, samples_16k: &[f32]);
    /// Close any open segment (end of session).
    fn flush(&mut self);
    fn pop_segment(&mut self) -> Option<Segment>;
    fn speech_active(&self) -> bool;
    /// Forget all state for a new session.
    fn reset(&mut self);
}

/// Offline speech-to-text over one segment.
pub trait SttProvider: Send {
    fn name(&self) -> &str;
    fn transcribe(&self, segment: &Segment) -> Result<Phrase, CoreError>;
}

/// One link of the text post-processing chain (numbers, LLM cleanup, …).
pub trait PostProcessProvider: Send {
    fn name(&self) -> &str;
    fn process(&mut self, phrase: Phrase) -> Phrase;
}

// ---------------------------------------------------------------------------
// Services
// ---------------------------------------------------------------------------

/// The models folder (Art. 2.3.1), for any pipeline. Downloads themselves are the
/// `ModelDownloader` listener reacting to `Event::DownloadApproved`.
pub trait ModelStore: Send + Sync {
    /// `id` is a catalog model id or `catalog::VAD_ID`.
    fn installed(&self, root: &Path, id: &str) -> bool;
    /// Installed and every file matches the official SHA-256 (cached while unchanged).
    fn verified(&self, root: &Path, id: &str) -> bool;
    /// Re-hashes every file and compares it with the official SHA-256.
    fn check(&self, root: &Path, id: &str) -> Vec<(String, FileCheck)>;
    /// What Install of `id` downloads: its missing files and the VAD model when absent;
    /// `catalog::VAD_ID` downloads only the VAD model.
    fn install_jobs(&self, root: &Path, id: &str) -> Vec<DownloadJob>;
    fn inspect(&self, root: &Path) -> FolderReport;

    /// Installed state of every catalog model and of the VAD model.
    fn catalog_status(&self, root: &Path) -> Vec<ModelStatus> {
        let ids = catalog::MODELS.iter().map(|m| m.id).chain(std::iter::once(catalog::VAD_ID));
        ids.map(|id| {
            let downloadable = catalog::model(id).is_none_or(|m| m.downloadable());
            let installed = self.installed(root, id);
            ModelStatus {
                id: id.to_owned(),
                installed,
                verified: installed && self.verified(root, id),
                downloads: if downloadable { self.install_jobs(root, id) } else { Vec::new() },
            }
        })
        .collect()
    }

    /// Files of the current STT model or of the VAD model are missing.
    fn files_missing(&self, s: &Settings) -> bool {
        let root = &s.models.root;
        !self.installed(root, s.stt_model().id) || !self.installed(root, catalog::VAD_ID)
    }
}

// ---------------------------------------------------------------------------
// LLM processing of the whole transcript
// ---------------------------------------------------------------------------

/// One request of the transcript processor to its LLM backend.
#[derive(Debug, Clone, PartialEq)]
pub struct LlmRequest {
    pub system: String,
    pub user: String,
    pub temperature: f32,
    pub reasoning: bool,
    pub timeout: Duration,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LlmOutcome {
    Completed(String),
    /// `cancel` was set: the stream was closed and the server told to stop generating.
    Cancelled,
}

/// LLM backend of the transcript processor. One streamed completion per call; the stream stops
/// as soon as `cancel` is set. Partial text is never returned.
pub trait TranscriptLlmBackend: Send {
    fn name(&self) -> &str;
    fn stream_completion(&self, request: &LlmRequest, cancel: &AtomicBool) -> Result<LlmOutcome, CoreError>;
}

// ---------------------------------------------------------------------------
// Reactions
// ---------------------------------------------------------------------------

/// Anything that reacts to events: auto-copy, sound cues, transcript file, logging, …
/// Each listener runs on its own thread (Art. 5.5).
pub trait Listener: Send {
    fn name(&self) -> &str;
    fn on_event(&mut self, event: &Event, ctx: &ListenerContext);
}

/// What a listener may do besides observing: publish events and send commands (Art. 4.5).
pub struct ListenerContext {
    pub commands: CommandSender,
    pub events: super::bus::EventBus,
}
