//! Stage threads (Art. 5.3). Each heavy stage owns its providers and talks through channels.
//!
//! End of session travels down the chain (Art. 5.4): the capture channel disconnects →
//! segmenter flushes and sends `End` → recognizer finishes its queue and sends `End` →
//! post-processing finishes and reports `SessionEnded` to the controller.

use std::io;
use std::sync::mpsc::{Receiver, Sender};
use std::thread::{self, JoinHandle};

use crate::core::bus::EventBus;
use crate::core::events::Event;
use crate::core::interfaces::{
    CaptureMsg, PostProcessProvider, ResamplerProvider, SttProvider, VadProvider,
};
use crate::core::types::{Phrase, Segment};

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

/// Per-session segmenter. Runs until the capture channel disconnects, then flushes and
/// returns its providers for the next session.
pub(super) fn spawn_segmenter(
    audio: Receiver<CaptureMsg>,
    (mut resampler, mut vad): SegmenterParts,
    out: Sender<RecIn>,
    bus: EventBus,
) -> io::Result<JoinHandle<SegmenterParts>> {
    thread::Builder::new().name("segmenter".into()).spawn(move || {
        vad.reset();
        let mut speech = false;
        for msg in audio {
            match msg {
                CaptureMsg::Frame(frame) => match resampler.process(&frame) {
                    Ok(samples) => {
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
                CaptureMsg::Error(e) => bus.publish(Event::Error(format!("audio: {e}"))),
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

fn drain(vad: &mut dyn VadProvider, out: &Sender<RecIn>) {
    while let Some(seg) = vad.pop_segment() {
        let _ = out.send(RecIn::Segment(seg));
    }
}

/// Long-lived recognizer: lives as long as the loaded model (until its input is dropped).
pub(super) fn spawn_recognizer(
    stt: Box<dyn SttProvider>,
    input: Receiver<RecIn>,
    out: Sender<PostIn>,
    bus: EventBus,
) -> io::Result<JoinHandle<()>> {
    thread::Builder::new().name("recognizer".into()).spawn(move || {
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
