//! Data that flows through the dictation pipeline and the event bus.

/// Sample rate required by the STT and VAD models.
pub const MODEL_SAMPLE_RATE: u32 = 16_000;

/// Raw audio from the capture device, interleaved, at the device rate.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioFrame {
    pub samples: Vec<f32>,
    pub channels: u16,
    pub sample_rate: u32,
}

/// Result of starting audio capture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureInfo {
    pub device_name: String,
    pub sample_rate: u32,
    pub channels: u16,
}

/// One speech segment cut by the VAD: mono, 16 kHz.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub samples_16k: Vec<f32>,
}

impl Segment {
    pub fn duration_secs(&self) -> f32 {
        self.samples_16k.len() as f32 / MODEL_SAMPLE_RATE as f32
    }
}

/// Recognized text of one segment.
#[derive(Debug, Clone, PartialEq)]
pub struct Phrase {
    pub text: String,
    pub audio_secs: f32,
    pub decode_secs: f32,
}

impl Phrase {
    /// Real-time factor: decode time / audio duration (< 1 is faster than real time).
    pub fn rtf(&self) -> f32 {
        rtf(self.decode_secs, self.audio_secs)
    }
}

pub fn rtf(decode_secs: f32, audio_secs: f32) -> f32 {
    if audio_secs > 0.0 {
        decode_secs / audio_secs
    } else {
        0.0
    }
}

/// Resource usage sample.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MetricsSnapshot {
    /// Process CPU, % of all logical cores (0..=100).
    pub process_cpu: f32,
    /// System CPU, % of all logical cores (0..=100).
    pub system_cpu: f32,
    /// Process resident memory, MiB.
    pub process_mem_mib: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rtf_basic() {
        assert!((rtf(1.0, 4.0) - 0.25).abs() < 1e-6);
        assert_eq!(rtf(1.0, 0.0), 0.0);
    }

    #[test]
    fn segment_duration() {
        let s = Segment { samples_16k: vec![0.0; 8_000] };
        assert!((s.duration_secs() - 0.5).abs() < 1e-6);
    }
}
