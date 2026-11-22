//! Stage threads (Art. 5.3). Each heavy stage owns its providers and talks through channels.
//!
//! End of session travels down the chain (Art. 5.4): the capture channel disconnects →
//! segmenter flushes and sends `End` → recognizer finishes its queue and sends `End` →
//! post-processing finishes and reports `SessionEnded` to the controller.

use std::io;
use std::sync::mpsc::{Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use crate::core::bus::EventBus;
use crate::core::error::CoreError;
use crate::core::events::Event;
use crate::core::interfaces::{
    CaptureMsg, PostProcessProvider, ResamplerProvider, SttProvider, VadProvider,
};
use crate::core::types::{Phrase, Segment, MODEL_SAMPLE_RATE};

pub(super) enum RecIn {
    Segment(Segment),
    End,
}

pub(super) enum PostIn {
    Phrase(Phrase),
    End,
}

/// Messages from stages back to the controller.
pub(super) enum StageOut {
    Phrase(Phrase),
    SessionEnded,
}

pub(super) type SegmenterParts = (Box<dyn ResamplerProvider>, Box<dyn VadProvider>);

/// Per-session segmenter. Runs until the capture channel disconnects (Stop) or capture
/// reports that the device is gone, then flushes and returns its providers. Silence never
/// ends a session (operator decision): only Stop or a missing device does.
pub(super) fn spawn_segmenter(
    audio: Receiver<CaptureMsg>,
    (mut resampler, mut vad): SegmenterParts,
    out: Sender<RecIn>,
    bus: EventBus,
) -> io::Result<JoinHandle<SegmenterParts>> {
    thread::Builder::new().name("segmenter".into()).spawn(move || {
        vad.reset();
        let mut speech = false;
        let mut meter = LevelMeter::default();
        for msg in audio {
            match msg {
                CaptureMsg::Frame(frame) => match resampler.process(&frame) {
                    Ok(samples) => {
                        if let Some(level) = meter.push(&samples) {
                            bus.publish(Event::AudioLevel(level));
                        }
                        vad.push(&samples);
                        let now = vad.speech_active();
                        if now != speech {
                            speech = now;
                            bus.publish(Event::SpeechActive(now));
                        }
                        drain(vad.as_mut(), &out);
                    }
                    Err(e) => bus.publish(Event::Error(e.to_string())),
                },
                CaptureMsg::Error(e) => {
                    // Capture is gone (e.g. the microphone was unplugged): end the session
                    // like Stop, keeping everything recognized so far.
                    bus.publish(Event::Error(format!("audio: {e}")));
                    break;
                }
            }
        }
        let tail = resampler.flush();
        vad.push(&tail);
        vad.flush();
        drain(vad.as_mut(), &out);
        if speech {
            bus.publish(Event::SpeechActive(false));
        }
        let _ = out.send(RecIn::End);
        (resampler, vad)
    })
}

/// Model-rate samples per level window: 50 ms, so at most 20 levels per second of audio.
const LEVEL_WINDOW: usize = MODEL_SAMPLE_RATE as usize / 20;

/// RMS over consecutive `LEVEL_WINDOW` windows. When one push completes several windows,
/// only the newest level is reported, so bursts never exceed the rate.
#[derive(Default)]
struct LevelMeter {
    sum_sq: f64,
    count: usize,
}

impl LevelMeter {
    fn push(&mut self, samples: &[f32]) -> Option<f32> {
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

fn drain(vad: &mut dyn VadProvider, out: &Sender<RecIn>) {
    while let Some(seg) = vad.pop_segment() {
        let _ = out.send(RecIn::Segment(seg));
    }
}

pub(super) type LoadStt = Box<dyn FnOnce() -> Result<Box<dyn SttProvider>, CoreError> + Send>;

/// Long-lived recognizer: loads the model, reports the engine name or the error, then lives
/// until its input is dropped. Segments queued during loading wait in the input channel.
/// Without a model it only passes end markers on, so sessions still end.
pub(super) fn spawn_recognizer(
    load: LoadStt,
    loaded: impl FnOnce(Result<String, CoreError>, f32) + Send + 'static,
    input: Receiver<RecIn>,
    out: Sender<PostIn>,
    bus: EventBus,
) -> io::Result<JoinHandle<()>> {
    thread::Builder::new().name("recognizer".into()).spawn(move || {
        let t = Instant::now();
        let stt = match load() {
            Ok(stt) => {
                loaded(Ok(stt.name().to_owned()), t.elapsed().as_secs_f32());
                stt
            }
            Err(e) => {
                loaded(Err(e), t.elapsed().as_secs_f32());
                for msg in input {
                    if let RecIn::End = msg {
                        let _ = out.send(PostIn::End);
                    }
                }
                return;
            }
        };
        for msg in input {
            match msg {
                RecIn::Segment(seg) => match stt.transcribe(&seg) {
                    Ok(p) if !p.text.is_empty() => {
                        let _ = out.send(PostIn::Phrase(p));
                    }
                    Ok(_) => {}
                    Err(e) => bus.publish(Event::Error(e.to_string())),
                },
                RecIn::End => {
                    let _ = out.send(PostIn::End);
                }
            }
        }
    })
}

/// Long-lived post-processing chain (may be slow, e.g. a local LLM).
pub(super) fn spawn_postprocess(
    mut chain: Vec<Box<dyn PostProcessProvider>>,
    input: Receiver<PostIn>,
    out: Sender<StageOut>,
) -> io::Result<JoinHandle<()>> {
    thread::Builder::new().name("postprocess".into()).spawn(move || {
        for msg in input {
            let sent = match msg {
                PostIn::Phrase(mut p) => {
                    for link in chain.iter_mut() {
                        p = link.process(p);
                    }
                    out.send(StageOut::Phrase(p))
                }
                PostIn::End => out.send(StageOut::SessionEnded),
            };
            if sent.is_err() {
                return;
            }
        }
    })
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
