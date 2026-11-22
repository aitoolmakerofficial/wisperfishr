//! `config.toml` persistence. The file format is a DTO; the app works with `core::Settings`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::core::error::CoreError;
use crate::core::types::{DownloadSource, Settings};

pub struct TomlProvider {
    path: PathBuf,
}

impl TomlProvider {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// Missing file = defaults.
    pub fn load(&self) -> Result<Settings, CoreError> {
        match std::fs::read_to_string(&self.path) {
            Ok(text) => from_toml(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn save(&self, s: &Settings) -> Result<(), CoreError> {
        if let Some(parent) = self.path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&self.path, to_toml(s)?)?;
        Ok(())
    }
}

pub fn from_toml(text: &str) -> Result<Settings, CoreError> {
    let dto: FileV1 = ::toml::from_str(text).map_err(|e| CoreError::Config(e.to_string()))?;
    Ok(dto.into())
}

pub fn to_toml(s: &Settings) -> Result<String, CoreError> {
    ::toml::to_string_pretty(&FileV1::from(s)).map_err(|e| CoreError::Config(e.to_string()))
}

// ---------------------------------------------------------------------------
// File format v1 (flat, as written by the MVP).
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct FileV1 {
    model_dir: PathBuf,
    vad_model: PathBuf,
    expected_language: String,
    num_threads: u32,
    input_device: String,
    auto_copy: bool,
    clear_on_start: bool,
    hotkey: String,
    vad: VadV1,
    download: DownloadV1,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct VadV1 {
    threshold: f32,
    min_silence_duration: f32,
    min_speech_duration: f32,
    max_speech_duration: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct DownloadV1 {
    model_files: Vec<FileSourceV1>,
    vad_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct FileSourceV1 {
    name: String,
    url: String,
}

impl Default for FileV1 {
    fn default() -> Self {
        (&Settings::default()).into()
    }
}

impl Default for VadV1 {
    fn default() -> Self {
        FileV1::default().vad
    }
}

impl Default for DownloadV1 {
    fn default() -> Self {
        FileV1::default().download
    }
}

impl From<&Settings> for FileV1 {
    fn from(s: &Settings) -> Self {
        Self {
            model_dir: s.stt.model_dir.clone(),
            vad_model: s.vad.model.clone(),
            expected_language: s.expected_language.clone(),
            num_threads: s.stt.num_threads,
            input_device: s.capture.device.clone(),
            auto_copy: s.clipboard.auto_copy,
            clear_on_start: s.ui.clear_on_start,
            hotkey: s.hotkey.binding.clone(),
            vad: VadV1 {
                threshold: s.vad.threshold,
                min_silence_duration: s.vad.min_silence_duration,
                min_speech_duration: s.vad.min_speech_duration,
                max_speech_duration: s.vad.max_speech_duration,
            },
            download: DownloadV1 {
                model_files: s
                    .models
                    .stt_files
                    .iter()
                    .map(|f| FileSourceV1 { name: f.name.clone(), url: f.url.clone() })
                    .collect(),
                vad_url: s.models.vad_url.clone(),
            },
        }
    }
}

impl From<FileV1> for Settings {
    fn from(f: FileV1) -> Self {
        let mut s = Settings::default();
        s.stt.model_dir = f.model_dir;
        s.stt.num_threads = f.num_threads;
        s.vad.model = f.vad_model;
        s.vad.threshold = f.vad.threshold;
        s.vad.min_silence_duration = f.vad.min_silence_duration;
        s.vad.min_speech_duration = f.vad.min_speech_duration;
        s.vad.max_speech_duration = f.vad.max_speech_duration;
        s.expected_language = f.expected_language;
        s.capture.device = f.input_device;
        s.clipboard.auto_copy = f.auto_copy;
        s.ui.clear_on_start = f.clear_on_start;
        s.hotkey.binding = f.hotkey;
        s.models.stt_files = f
            .download
            .model_files
            .into_iter()
            .map(|x| DownloadSource { name: x.name, url: x.url })
            .collect();
        s.models.vad_url = f.download.vad_url;
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let mut s = Settings::default();
        s.expected_language = "sk".into();
        s.stt.num_threads = 3;
        s.hotkey.binding = "F9".into();
        assert_eq!(from_toml(&to_toml(&s).unwrap()).unwrap(), s);
    }

    #[test]
    fn partial_file_uses_defaults() {
        let s = from_toml("expected_language = \"de\"\n").unwrap();
        assert_eq!(s.expected_language, "de");
        assert_eq!(s.vad, Settings::default().vad);
    }

    #[test]
    fn invalid_toml_is_error() {
        assert!(from_toml("num_threads = \"x\"").is_err());
    }
}
