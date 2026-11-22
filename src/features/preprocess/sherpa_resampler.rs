//! Downmix to mono and resample to 16 kHz with the sherpa-onnx (Kaldi-style) resampler.

use sherpa_onnx::LinearResampler;

use crate::core::error::CoreError;
use crate::core::interfaces::ResamplerProvider;
use crate::core::types::{AudioFrame, MODEL_SAMPLE_RATE};

#[derive(Default)]
pub struct SherpaResamplerProvider {
    resampler: Option<LinearResampler>,
    input_rate: u32,
}

impl SherpaResamplerProvider {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ResamplerProvider for SherpaResamplerProvider {
    fn process(&mut self, frame: &AudioFrame) -> Result<Vec<f32>, CoreError> {
        let mono = downmix(&frame.samples, frame.channels);
        if frame.sample_rate == MODEL_SAMPLE_RATE {
            return Ok(mono);
        }
        if self.resampler.is_none() || self.input_rate != frame.sample_rate {
            let r = LinearResampler::create(frame.sample_rate as i32, MODEL_SAMPLE_RATE as i32)
                .ok_or_else(|| {
                    CoreError::Audio(format!("cannot resample {} Hz to 16 kHz", frame.sample_rate))
                })?;
            self.resampler = Some(r);
            self.input_rate = frame.sample_rate;
        }
        Ok(self.resampler.as_ref().map(|r| r.resample(&mono, false)).unwrap_or_default())
    }

    fn flush(&mut self) -> Vec<f32> {
        self.input_rate = 0;
        self.resampler.take().map(|r| r.resample(&[], true)).unwrap_or_default()
    }
}

/// Average interleaved channels into mono.
pub fn downmix(samples: &[f32], channels: u16) -> Vec<f32> {
    let ch = usize::from(channels.max(1));
    if ch == 1 {
        return samples.to_vec();
    }
    samples
        .chunks_exact(ch)
        .map(|frame| frame.iter().sum::<f32>() / ch as f32)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downmix_stereo() {
        assert_eq!(downmix(&[1.0, 0.0, 0.5, 0.5, -1.0, 1.0], 2), vec![0.5, 0.5, 0.0]);
    }

    #[test]
    fn downmix_mono_passthrough() {
        assert_eq!(downmix(&[0.1, -0.2, 0.3], 1), vec![0.1, -0.2, 0.3]);
    }

    #[test]
    fn downmix_drops_partial_frame() {
        assert_eq!(downmix(&[0.0, 0.0, 1.0], 2).len(), 1);
    }

    #[test]
    fn passthrough_at_16k() {
        let mut r = SherpaResamplerProvider::new();
        let frame = AudioFrame { samples: vec![0.25; 320], channels: 1, sample_rate: 16_000 };
        assert_eq!(r.process(&frame).unwrap().len(), 320);
        assert!(r.flush().is_empty());
    }
}
