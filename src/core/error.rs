use std::path::PathBuf;

/// Errors shared by all layers. Messages never contain transcript text or audio (Art. 8.1).
/// `Display` is the English text for the log; the UI shows its own translation of each variant.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum CoreError {
    #[error("config error: {0}")]
    Config(String),

    #[error("could not save settings: {0}")]
    SettingsSave(String),

    #[error("theme file {}: {}; default colors are used for these", path.display(), problems.join("; "))]
    Theme { path: PathBuf, problems: Vec<String> },

    #[error("cannot open log {}: {detail}", path.display())]
    LogOpen { path: PathBuf, detail: String },

    #[error("unknown {0} provider: {1}")]
    UnknownProvider(&'static str, String),

    #[error("model file not found: {}", .0.display())]
    ModelFileMissing(PathBuf),

    #[error("failed to load model from {}: the files may be corrupted or incompatible", .0.display())]
    ModelLoad(PathBuf),

    #[error("failed to load VAD model from {}", .0.display())]
    VadLoad(PathBuf),

    #[error("models are not loaded")]
    ModelsNotLoaded,

    #[error("pipeline is not ready; reload models")]
    PipelineNotReady,

    #[error("segmenter crashed; reload models")]
    SegmenterCrashed,

    #[error("stop recording before reloading models")]
    BusyRecording,

    #[error("no default input device")]
    NoInputDevice,

    #[error("input device not found: {0}")]
    InputDeviceNotFound(String),

    #[error("input device disconnected: {0}")]
    InputDeviceDisconnected(String),

    #[error("audio device error: {0}")]
    Audio(String),

    #[error("speech recognition failed: {0}")]
    Stt(String),

    #[error("download failed: {0}")]
    Download(String),

    #[error("checksum mismatch for {0}: the file was rejected")]
    ChecksumMismatch(String),

    #[error("unsafe or damaged model archive: {0}")]
    UnsafeArchive(String),

    #[error("model archive has no {0}")]
    ArchiveIncomplete(String),

    #[error("download incomplete: {name}: got {done} of {total} bytes")]
    DownloadIncomplete { name: String, done: u64, total: u64 },

    #[error("clipboard error: {0}")]
    Clipboard(String),

    #[error("invalid hotkey {binding:?}: {reason}")]
    HotkeyInvalid { binding: String, reason: String },

    #[error("hotkey {0} is already used by another program or is not allowed")]
    #[cfg_attr(not(windows), allow(dead_code))]
    HotkeyTaken(String),

    #[cfg_attr(windows, allow(dead_code))]
    #[error("global hotkeys are implemented only on Windows")]
    HotkeyUnsupported,

    #[error("I/O error: {0}")]
    Io(String),

    #[error("LLM server is not reachable at {0}")]
    LlmUnreachable(String),

    #[error("LLM server answered HTTP {0}")]
    LlmHttp(u16),

    #[error("LLM request timed out after {0} s")]
    LlmTimeout(u32),

    #[error("LLM answer is malformed: {0}")]
    LlmMalformed(String),

    #[error("LLM answer is empty")]
    LlmEmpty,

    #[error("LLM answer is not written in the expected language")]
    LlmWrongScript,

    #[error("the LLM refused to rewrite the transcript")]
    LlmRefused,
}

impl From<std::io::Error> for CoreError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e.to_string())
    }
}

/// State of the global hotkey, published as `Event::HotkeyStatus`.
#[derive(Debug, Clone, PartialEq)]
pub enum HotkeyState {
    Active,
    Off,
    Failed(CoreError),
}
