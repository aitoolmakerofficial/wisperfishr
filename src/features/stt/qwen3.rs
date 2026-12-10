//! Qwen3-ASR 0.6B (int8) via sherpa-onnx, CPU.

use std::path::Path;
use std::time::Instant;

use sherpa_onnx::{OfflineQwen3ASRModelConfig, OfflineRecognizer, OfflineRecognizerConfig};

use crate::core::catalog::CatalogModel;
use crate::core::error::CoreError;
use crate::core::interfaces::SttProvider;
use crate::core::types::{Phrase, Segment, MODEL_SAMPLE_RATE};

const MAX_NEW_TOKENS: i32 = 256;

pub struct Qwen3Provider {
    recognizer: OfflineRecognizer,
}

impl Qwen3Provider {
    pub fn load(model: &CatalogModel, dir: &Path, threads: i32) -> Result<Self, CoreError> {
        if let Some(missing) = model.files.iter().map(|f| dir.join(f)).find(|p| !p.is_file()) {
            return Err(CoreError::ModelFileMissing(missing));
        }
        let path = |f: &str| Some(dir.join(f).to_string_lossy().into_owned());
        let mut rc = OfflineRecognizerConfig::default();
        rc.model_config.qwen3_asr = OfflineQwen3ASRModelConfig {
            conv_frontend: path("conv_frontend.onnx"),
            encoder: path("encoder.int8.onnx"),
            decoder: path("decoder.int8.onnx"),
            tokenizer: path("tokenizer"),
            max_new_tokens: MAX_NEW_TOKENS,
            ..Default::default()
        };
        rc.model_config.provider = Some("cpu".into());
        rc.model_config.num_threads = threads;
        rc.decoding_method = Some("greedy_search".into());

        let recognizer =
            OfflineRecognizer::create(&rc).ok_or_else(|| CoreError::ModelLoad(dir.to_path_buf()))?;
        Ok(Self { recognizer })
    }
}

impl SttProvider for Qwen3Provider {
    fn name(&self) -> &str {
        "qwen3-asr-0.6b (int8, sherpa-onnx, CPU)"
    }

    fn transcribe(&self, segment: &Segment) -> Result<Phrase, CoreError> {
        let t = Instant::now();
        let stream = self.recognizer.create_stream();
        stream.accept_waveform(MODEL_SAMPLE_RATE as i32, &segment.samples_16k);
        self.recognizer.decode(&stream);
        let text = stream
            .get_result()
            .map(|r| r.text.trim().to_owned())
            .ok_or_else(|| CoreError::Stt("recognizer returned no result".into()))?;
        Ok(Phrase {
            text,
            audio_secs: segment.duration_secs(),
            decode_secs: t.elapsed().as_secs_f32(),
            pause_before_secs: segment.pause_before_secs,
        })
    }
}
