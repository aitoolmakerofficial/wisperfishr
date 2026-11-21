use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("config error: {0}")]
    Config(String),

    #[error("model file not found: {}", .0.display())]
    ModelFileMissing(PathBuf),

    #[error("failed to load model from {}: the files may be corrupted or incompatible", .0.display())]
    ModelLoad(PathBuf),

    #[error("failed to load VAD model from {}", .0.display())]
    VadLoad(PathBuf),

    #[error("audio device error: {0}")]
    Audio(String),

    #[error("download failed: {0}")]
    Download(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, AppError>;
