//! Audio level of model-rate samples, shared by every pipeline that shows a level meter.

use super::types::MODEL_SAMPLE_RATE;

/// Model-rate samples per level window: 50 ms, so at most 20 levels per second of audio.
pub const LEVEL_WINDOW: usize = MODEL_SAMPLE_RATE as usize / 20;

/// RMS over consecutive `LEVEL_WINDOW` windows. When one push completes several windows,
/// only the newest level is reported, so bursts never exceed the rate.
#[derive(Default)]
pub struct LevelMeter {
    sum_sq: f64,
    count: usize,
}

impl LevelMeter {
    pub fn push(&mut self, samples: &[f32]) -> Option<f32> {
        let mut level = None;
        for &s in samples {
            let s = if s.is_finite() { f64::from(s) } else { 0.0 };
            self.sum_sq += s * s;
            self.count += 1;
            if self.count == LEVEL_WINDOW {
                level = Some(((self.sum_sq / LEVEL_WINDOW as f64).sqrt() as f32).clamp(0.0, 1.0));
                self.sum_sq = 0.0;
                self.count = 0;
            }
        }
        level
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn at_most_twenty_levels_per_second_of_audio() {
        let mut m = LevelMeter::default();
        let second = vec![0.1_f32; MODEL_SAMPLE_RATE as usize];
        // 10 ms frames, as a capture device delivers them.
        let n = second.chunks(160).filter_map(|c| m.push(c)).count();
        assert_eq!(n, 20);
        // One burst of a whole second reports a single (newest) level.
        let mut m = LevelMeter::default();
        assert!(m.push(&second).is_some());
        assert_eq!(m.push(&second[..LEVEL_WINDOW - 1]), None);
    }

    #[test]
    fn silence_is_zero_and_rms_is_measured() {
        let mut m = LevelMeter::default();
        assert_eq!(m.push(&vec![0.0; LEVEL_WINDOW]), Some(0.0));
        let level = m.push(&vec![0.5; LEVEL_WINDOW]).unwrap();
        assert!((level - 0.5).abs() < 1e-6);
        let alternating: Vec<f32> = (0..LEVEL_WINDOW).map(|i| if i % 2 == 0 { 1.0 } else { -1.0 }).collect();
        assert!((m.push(&alternating).unwrap() - 1.0).abs() < 1e-6);
        assert_eq!(m.push(&vec![f32::NAN; LEVEL_WINDOW]), Some(0.0));
    }
}
