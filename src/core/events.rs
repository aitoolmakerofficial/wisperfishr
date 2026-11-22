//! The language of the system (Art. 4): commands in, events out.

use super::types::{CaptureInfo, MetricsSnapshot, Phrase};

/// What can be asked of the system. All commands go to `DictationController`.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Start,
    Stop,
    Toggle,
    Clear,
    ReloadModels,
}

/// What happened. Published to the `EventBus`.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    ModelsLoading,
    ModelsReady { engine: String, load_secs: f32 },
    ModelsFailed(String),
    SessionStarted(CaptureInfo),
    SpeechActive(bool),
    PhraseReady(Phrase),
    /// Session finished, tail flushed. Carries the full session transcript (Art. 4.6).
    SessionStopped { transcript: String },
    TranscriptCleared,
    Copied,
    Metrics(MetricsSnapshot),
    Error(String),
}
