use std::path::PathBuf;

/// Errors shared by all layers. Messages never contain transcript text or audio (Art. 8.1).
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("config error: {0}")]
    Config(String),

    #[error("unknown {0} provider: {1}")]
    UnknownProvider(&'static str, String),

    #[error("model file not found: {}", .0.display())]
    ModelFileMissing(PathBuf),

    #[error("failed to load model from {}: the files may be corrupted or incompatible", .0.display())]
    ModelLoad(PathBuf),

    #[error("failed to load VAD model from {}", .0.display())]
    VadLoad(PathBuf),

    #[error("audio device error: {0}")]
    Audio(String),

    #[error("speech recognition failed: {0}")]
    Stt(String),

    #[error("clipboard error: {0}")]
    Clipboard(String),

    #[error("download failed: {0}")]
    Download(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}
