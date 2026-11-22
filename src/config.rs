//! Persistent user configuration stored in `config.toml`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, Result};

/// Sample rate required by the Parakeet model and Silero VAD.
pub const MODEL_SAMPLE_RATE: u32 = 16_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Directory with encoder.int8.onnx, decoder.int8.onnx, joiner.int8.onnx, tokens.txt.
    pub model_dir: PathBuf,
    /// Path to silero_vad.onnx.
    pub vad_model: PathBuf,
    /// Expected spoken language (ISO 639-1, e.g. "en"). Parakeet does not take a
    /// language hint; this is stored as session metadata and shown in the UI.
    pub expected_language: String,
    /// Inference threads. 0 = number of logical cores / 2 (at least 1).
    pub num_threads: u32,
    /// Input device name; empty = system default.
    pub input_device: String,
    /// Copy the transcript to the clipboard after every recognized phrase.
    pub auto_copy: bool,
    /// Clear the transcript when a new recording starts.
    pub clear_on_start: bool,
    /// System-wide start/stop hotkey, e.g. "Ctrl+Shift+Space" or "F9". Empty = off.
    pub hotkey: String,
    pub vad: VadConfig,
    pub download: DownloadConfig,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VadConfig {
    pub threshold: f32,
    /// Silence (seconds) that closes a speech segment.
    pub min_silence_duration: f32,
    pub min_speech_duration: f32,
    /// Hard cap for one segment (seconds) when the speaker never pauses.
    pub max_speech_duration: f32,
}

/// Sources for the first-launch download. Used only after user confirmation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DownloadConfig {
    /// Files downloaded into `model_dir`: (file name, url).
    pub model_files: Vec<DownloadFile>,
    /// URL for `vad_model`.
    pub vad_url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DownloadFile {
    pub name: String,
    pub url: String,
}

pub const MODEL_FILES: [&str; 4] = [
    "encoder.int8.onnx",
    "decoder.int8.onnx",
    "joiner.int8.onnx",
    "tokens.txt",
];

impl Default for Config {
    fn default() -> Self {
        Self {
            model_dir: PathBuf::from("models/parakeet-tdt-0.6b-v3-int8"),
            vad_model: PathBuf::from("models/silero_vad.onnx"),
            expected_language: "en".to_owned(),
            num_threads: 0,
            input_device: String::new(),
            auto_copy: false,
            clear_on_start: true,
            hotkey: "Ctrl+Shift+Space".to_owned(),
            vad: VadConfig::default(),
            download: DownloadConfig::default(),
        }
    }
}

impl Default for VadConfig {
    fn default() -> Self {
        Self {
            threshold: 0.5,
            min_silence_duration: 0.5,
            min_speech_duration: 0.25,
            max_speech_duration: 20.0,
        }
    }
}

impl Default for DownloadConfig {
    fn default() -> Self {
        const HF: &str =
            "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/main";
        Self {
            model_files: MODEL_FILES
                .iter()
                .map(|name| DownloadFile {
                    name: (*name).to_owned(),
                    url: format!("{HF}/{name}"),
                })
                .collect(),
            vad_url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/silero_vad.onnx"
                .to_owned(),
        }
    }
}

impl Config {
    /// Load config from `path`; a missing file yields defaults.
    pub fn load(path: &Path) -> Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::from_toml(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn from_toml(text: &str) -> Result<Self> {
        toml::from_str(text).map_err(|e| AppError::Config(e.to_string()))
    }

    pub fn to_toml(&self) -> Result<String> {
        toml::to_string_pretty(self).map_err(|e| AppError::Config(e.to_string()))
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, self.to_toml()?)?;
        Ok(())
    }

    pub fn effective_threads(&self) -> i32 {
        if self.num_threads > 0 {
            return self.num_threads as i32;
        }
        let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
        (cores / 2).max(1) as i32
    }

    /// Model files that are absent on disk.
    pub fn missing_model_files(&self) -> Vec<PathBuf> {
        MODEL_FILES
            .iter()
            .map(|f| self.model_dir.join(f))
            .filter(|p| !p.is_file())
            .collect()
    }

    pub fn vad_missing(&self) -> bool {
        !self.vad_model.is_file()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let mut c = Config::default();
        c.expected_language = "sk".into();
        c.num_threads = 3;
        let back = Config::from_toml(&c.to_toml().unwrap()).unwrap();
        assert_eq!(c, back);
    }

    #[test]
    fn partial_file_uses_defaults() {
        let c = Config::from_toml("expected_language = \"de\"\n").unwrap();
        assert_eq!(c.expected_language, "de");
        assert_eq!(c.vad, VadConfig::default());
    }

    #[test]
    fn invalid_toml_is_error() {
        assert!(Config::from_toml("num_threads = \"x\"").is_err());
    }

    #[test]
    fn missing_files_detected() {
        let mut c = Config::default();
        c.model_dir = PathBuf::from("this/does/not/exist");
        assert_eq!(c.missing_model_files().len(), 4);
    }

    #[test]
    fn threads_at_least_one() {
        assert!(Config::default().effective_threads() >= 1);
    }
}
