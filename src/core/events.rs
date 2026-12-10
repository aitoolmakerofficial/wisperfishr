//! The language of the system (Art. 4): commands in, events out.

use std::path::PathBuf;

use super::error::{CoreError, HotkeyState};
use super::onboarding::OnboardingState;
use super::types::{ActiveDevice, CaptureInfo, DownloadJob, DownloadStage, FileCheck, MetricsSnapshot, ModelStatus, Phrase, Settings};

/// What can be asked of the system. All commands go to `DictationController`.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Start,
    Stop,
    Toggle,
    Clear,
    /// (Re)load STT/VAD models with the current settings.
    ReloadModels,
    /// User confirmed Install of a catalog model in the settings window (Art. 8.2): its
    /// missing files and the VAD model when absent; `catalog::VAD_ID` = only the VAD.
    DownloadModels(String),
    RefreshDevices,
    /// Stop the running download; nothing partial stays installed.
    CancelDownload,
    /// Re-hash the files of a catalog model (or `catalog::VAD_ID`) against the official hashes.
    VerifyModel(String),
    /// Copy the current transcript to the clipboard (Copy button).
    CopyTranscript,
    /// Replace settings; published as `SettingsChanged`, persisted by a listener.
    ApplySettings(Settings),
    /// Cancel hotkey: ends a recording without the tail and without LLM processing, or aborts
    /// the running LLM processing. Nothing is copied automatically afterwards.
    Cancel,
}

/// What happened. Published to the `EventBus`.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    // Models
    ModelsLoading,
    ModelsReady { engine: String, load_secs: f32 },
    /// Loading failed. `files_missing`: model files are absent (a download can fix it),
    /// otherwise the files exist but did not load.
    ModelsFailed { error: CoreError, files_missing: bool },
    /// The STT model was unloaded after idle time; the next recording loads it again.
    ModelsSleeping,
    /// A recording woke the STT model; `ModelsReady` follows once it is loaded.
    ModelsWaking,
    /// Installed state of the catalog models in the models folder; published before every load.
    Catalog(Vec<ModelStatus>),
    /// The user confirmed; the downloader listener starts.
    DownloadApproved(Vec<DownloadJob>),
    DownloadProgress { name: String, dest: PathBuf, stage: DownloadStage, done: u64, total: Option<u64> },
    /// Cancel was pressed; the downloader stops at the next chunk.
    DownloadCancelRequested,
    DownloadCancelled,
    VerifyRequested { id: String, root: PathBuf },
    /// Result of `VerifyModel`, file by file.
    ModelVerified { id: String, files: Vec<(String, FileCheck)> },
    DownloadFinished,
    DownloadFailed(CoreError),

    // Configuration and environment
    SettingsChanged(Settings),
    /// Connected input devices and the one the next recording uses. Published at start, on
    /// request and whenever either changes (devices are polled while idle).
    Devices { names: Vec<String>, active: ActiveDevice },
    HotkeyStatus(HotkeyState),

    // Session
    SessionStarted(CaptureInfo),
    SpeechActive(bool),
    /// RMS of the latest 50 ms of captured audio at the model rate, 0..=1; at most 20 per
    /// second of audio. A level only, never samples (Art. 8.1).
    AudioLevel(f32),
    /// `appended`: the exact text the controller added to the transcript for this phrase,
    /// separator and paragraph breaks included.
    PhraseReady { phrase: Phrase, appended: String },
    /// Stop requested; the tail is being transcribed.
    SessionFinishing,
    /// Session finished, tail flushed. Carries the full session transcript (Art. 4.6).
    SessionStopped { transcript: String },
    TranscriptCleared,
    /// The pipeline is complete; carries the final text (the transcript, or the processed text
    /// when LLM processing ran). Never published after cancel or a processing failure (Art. 4.6).
    PipelineFinished { text: String },

    // LLM processing of the whole transcript
    ProcessingRequested { transcript: String, language: String, profile: String },
    ProcessingStarted,
    ProcessingFinished { text: String },
    ProcessingFailed(CoreError),
    /// Cancel was pressed; the processor closes the stream at the next chunk.
    ProcessingCancelRequested,
    ProcessingCancelled,

    // Clipboard
    /// Explicit copy request carrying the transcript (from `Command::CopyTranscript`).
    CopyRequested { transcript: String },
    Copied,

    Metrics(MetricsSnapshot),
    Error(CoreError),

    // First launch
    Onboarding(OnboardingState),
    /// Start pressed: the settings to save and run the app with.
    OnboardingFinished(Settings),
}
