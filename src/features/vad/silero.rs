//! Silero VAD via sherpa-onnx.

use std::path::Path;

use sherpa_onnx::{SileroVadModelConfig, VadModelConfig, VoiceActivityDetector};

use crate::core::error::CoreError;
use crate::core::interfaces::VadProvider;
use crate::core::types::{Segment, VadSettings, MODEL_SAMPLE_RATE};

/// Silero VAD window at 16 kHz.
const WINDOW: usize = 512;

pub struct SileroProvider {
    vad: VoiceActivityDetector,
    pending: Vec<f32>,
    /// End of the previous segment in samples since `reset`; `None` before the first one.
    prev_end: Option<i64>,
}

impl SileroProvider {
    pub fn load(s: &VadSettings, model: &Path) -> Result<Self, CoreError> {
        if !model.is_file() {
            return Err(CoreError::ModelFileMissing(model.to_path_buf()));
        }
        let cfg = VadModelConfig {
            silero_vad: SileroVadModelConfig {
                model: Some(model.to_string_lossy().into_owned()),
                threshold: s.threshold,
                min_silence_duration: s.min_silence_duration,
                min_speech_duration: s.min_speech_duration,
                window_size: WINDOW as i32,
                max_speech_duration: s.max_speech_duration,
            },
            sample_rate: MODEL_SAMPLE_RATE as i32,
            num_threads: 1,
            provider: Some("cpu".into()),
            ..Default::default()
        };
        // Buffer must hold the longest possible segment plus slack.
        let buffer_secs = s.max_speech_duration.max(1.0) + 10.0;
        let vad = VoiceActivityDetector::create(&cfg, buffer_secs)
            .ok_or_else(|| CoreError::VadLoad(model.to_path_buf()))?;
        Ok(Self { vad, pending: Vec::with_capacity(WINDOW * 4), prev_end: None })
    }
}

impl VadProvider for SileroProvider {
    fn push(&mut self, samples_16k: &[f32]) {
        self.pending.extend_from_slice(samples_16k);
        let full = self.pending.len() / WINDOW * WINDOW;
        for window in self.pending[..full].chunks_exact(WINDOW) {
            self.vad.accept_waveform(window);
        }
        self.pending.drain(..full);
    }

    fn flush(&mut self) {
        if !self.pending.is_empty() {
            // Pad the last partial window with silence.
            self.pending.resize(WINDOW, 0.0);
            let last = std::mem::take(&mut self.pending);
            self.vad.accept_waveform(&last);
        }
        self.vad.flush();
    }

    fn pop_segment(&mut self) -> Option<Segment> {
        let seg = self.vad.front()?;
        let samples_16k = seg.samples().to_vec();
        let start = seg.start();
        drop(seg);
        self.vad.pop();
        let gap = self.prev_end.map_or(start, |end| (start - end).max(0));
        self.prev_end = Some(start + samples_16k.len() as i64);
        Some(Segment { samples_16k, pause_before_secs: gap as f32 / MODEL_SAMPLE_RATE as f32 })
    }

    fn speech_active(&self) -> bool {
        self.vad.detected()
    }

    fn reset(&mut self) {
        self.vad.clear();
        self.vad.reset();
        self.pending.clear();
        self.prev_end = None;
    }
}
