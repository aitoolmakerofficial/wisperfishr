//! `SynthCueListener`: short synthesized tones on the default output device.
//! Tick after the transcript is copied, double low tone on error.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ::cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use ::cpal::{FromSample, SampleFormat, SizedSample};

use crate::core::events::Event;
use crate::core::interfaces::{Listener, ListenerContext};
use crate::core::types::SoundCuesSettings;

/// (frequency Hz, duration ms); frequency 0 = silence.
type Tone = (f32, u32);

const TICK: &[Tone] = &[(1200.0, 60)];
const ERROR: &[Tone] = &[(300.0, 120), (0.0, 60), (300.0, 120)];

/// Do not repeat the error sound more often than this.
const ERROR_COOLDOWN: Duration = Duration::from_secs(1);

pub struct SynthCueListener {
    settings: Option<SoundCuesSettings>,
    last_error: Option<Instant>,
}

impl SynthCueListener {
    pub fn new() -> Self {
        Self { settings: None, last_error: None }
    }

    /// Best-effort: a failed sound is logged, never reported as an app error
    /// (that would trigger the error sound again).
    fn play(&self, tones: &[Tone]) {
        let Some(s) = &self.settings else { return };
        if let Err(e) = play_blocking(tones, s.volume.clamp(0.0, 1.0)) {
            log::warn!("sound cue failed: {e}");
        }
    }
}

impl Listener for SynthCueListener {
    fn name(&self) -> &str {
        "sound-cues"
    }

    fn on_event(&mut self, event: &Event, _ctx: &ListenerContext) {
        match event {
            Event::SettingsChanged(s) => {
                self.settings = (s.sound_cues.enabled && s.sound_cues.provider == "synth")
                    .then(|| s.sound_cues.clone());
            }
            Event::Copied if self.settings.as_ref().is_some_and(|s| s.on_copied) => {
                self.play(TICK);
            }
            Event::Error(_) | Event::ModelsFailed { .. } | Event::DownloadFailed(_)
                if self.settings.as_ref().is_some_and(|s| s.on_error) =>
            {
                let now = Instant::now();
                if self.last_error.is_none_or(|t| now.duration_since(t) >= ERROR_COOLDOWN) {
                    self.last_error = Some(now);
                    self.play(ERROR);
                }
            }
            _ => {}
        }
    }
}

/// Render tones to mono samples with short fades (no clicks).
pub fn render(tones: &[Tone], rate: u32, volume: f32) -> Vec<f32> {
    let mut out = Vec::new();
    for &(freq, ms) in tones {
        let n = (rate as u64 * ms as u64 / 1000) as usize;
        let fade = (rate as usize / 200).min(n / 2).max(1); // 5 ms
        for i in 0..n {
            let env = (i.min(n - 1 - i) as f32 / fade as f32).min(1.0);
            let t = i as f32 / rate as f32;
            let v = if freq > 0.0 { (2.0 * std::f32::consts::PI * freq * t).sin() } else { 0.0 };
            out.push(v * env * volume);
        }
    }
    out
}

fn play_blocking(tones: &[Tone], volume: f32) -> Result<(), String> {
    let device = ::cpal::default_host()
        .default_output_device()
        .ok_or_else(|| "no output device".to_owned())?;
    let supported = device.default_output_config().map_err(|e| e.to_string())?;
    let format = supported.sample_format();
    let config = supported.config();
    let samples = Arc::new(render(tones, config.sample_rate, volume));
    let duration = Duration::from_secs_f32(samples.len() as f32 / config.sample_rate as f32);

    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, config, samples),
        SampleFormat::I16 => build::<i16>(&device, config, samples),
        SampleFormat::I32 => build::<i32>(&device, config, samples),
        SampleFormat::U16 => build::<u16>(&device, config, samples),
        other => return Err(format!("unsupported output format {other:?}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    std::thread::sleep(duration + Duration::from_millis(60));
    Ok(())
}

fn build<T>(
    device: &::cpal::Device,
    config: ::cpal::StreamConfig,
    samples: Arc<Vec<f32>>,
) -> Result<::cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = usize::from(config.channels.max(1));
    let pos = AtomicUsize::new(0);
    device
        .build_output_stream::<T, _, _>(
            config,
            move |data: &mut [T], _| {
                for frame in data.chunks_mut(channels) {
                    let i = pos.fetch_add(1, Ordering::Relaxed);
                    let v = samples.get(i).copied().unwrap_or(0.0);
                    for s in frame {
                        *s = T::from_sample(v);
                    }
                }
            },
            |err| log::warn!("sound output error: {err}"),
            None,
        )
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_length_volume_and_fades() {
        let s = render(&[(1000.0, 100)], 16_000, 0.5);
        assert_eq!(s.len(), 1600);
        assert!(s.iter().all(|v| v.abs() <= 0.5 + 1e-6));
        assert!(s[0].abs() < 1e-6 && s[1599].abs() < 0.05, "fades in and out");
    }

    #[test]
    fn silence_segment_is_silent() {
        assert!(render(&[(0.0, 50)], 16_000, 1.0).iter().all(|v| *v == 0.0));
    }

    #[test]
    fn disabled_settings_mean_no_sound() {
        let mut l = SynthCueListener::new();
        let ctx = ListenerContext {
            commands: crate::core::bus::CommandSender::channel().0,
            events: crate::core::bus::EventBus::new(),
        };
        let mut s = crate::core::types::Settings::default();
        s.sound_cues.enabled = false;
        l.on_event(&Event::SettingsChanged(s), &ctx);
        assert!(l.settings.is_none());
    }
}
