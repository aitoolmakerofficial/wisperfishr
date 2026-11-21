//! STT engine abstraction and the sherpa-onnx Parakeet implementation.

use std::path::Path;

use sherpa_onnx::{OfflineRecognizer, OfflineRecognizerConfig, OfflineTransducerModelConfig};

use crate::config::{Config, MODEL_SAMPLE_RATE};
use crate::error::{AppError, Result};

/// Offline speech-to-text over a finished mono 16 kHz segment.
pub trait SttEngine: Send {
    fn transcribe(&self, samples_16k: &[f32]) -> String;
    fn name(&self) -> &str;
}

pub struct ParakeetEngine {
    recognizer: OfflineRecognizer,
    name: String,
}

fn path_str(p: &Path) -> Option<String> {
    Some(p.to_string_lossy().into_owned())
}

impl ParakeetEngine {
    pub fn load(cfg: &Config) -> Result<Self> {
        if let Some(missing) = cfg.missing_model_files().into_iter().next() {
            return Err(AppError::ModelFileMissing(missing));
        }
        let dir = &cfg.model_dir;
        let mut rc = OfflineRecognizerConfig::default();
        rc.model_config.transducer = OfflineTransducerModelConfig {
            encoder: path_str(&dir.join("encoder.int8.onnx")),
            decoder: path_str(&dir.join("decoder.int8.onnx")),
            joiner: path_str(&dir.join("joiner.int8.onnx")),
        };
        rc.model_config.tokens = path_str(&dir.join("tokens.txt"));
        rc.model_config.model_type = Some("nemo_transducer".into());
        rc.model_config.provider = Some("cpu".into());
        rc.model_config.num_threads = cfg.effective_threads();
        rc.decoding_method = Some("greedy_search".into());

        let recognizer =
            OfflineRecognizer::create(&rc).ok_or_else(|| AppError::ModelLoad(dir.clone()))?;
        Ok(Self {
            recognizer,
            name: "parakeet-tdt-0.6b-v3 (int8, sherpa-onnx, CPU)".into(),
        })
    }
}

impl SttEngine for ParakeetEngine {
    fn transcribe(&self, samples_16k: &[f32]) -> String {
        let stream = self.recognizer.create_stream();
        stream.accept_waveform(MODEL_SAMPLE_RATE as i32, samples_16k);
        self.recognizer.decode(&stream);
        stream
            .get_result()
            .map(|r| r.text.trim().to_owned())
            .unwrap_or_default()
    }

    fn name(&self) -> &str {
        &self.name
    }
}
