//! ALL interfaces of the system in one place (Art. 2.1).
//!
//! Pipeline stages are small typed interfaces; every reaction is a `Listener`.
//! Implementations live in `features/<feature>/<technology>.rs` (Art. 3).

use std::sync::mpsc::Sender;

use super::bus::CommandSender;
use super::error::CoreError;
use super::events::Event;
use super::types::{AudioFrame, CaptureInfo, Phrase, Segment};

/// Messages from the capture device.
#[derive(Debug, Clone, PartialEq)]
pub enum CaptureMsg {
    Frame(AudioFrame),
    Error(CoreError),
}

// ---------------------------------------------------------------------------
// Pipeline stages
// ---------------------------------------------------------------------------

/// Microphone (or any audio source).
pub trait CaptureProvider: Send {
    /// Start delivering frames to `sink`. Capture runs until `stop` or drop.
    fn start(&mut self, sink: Sender<CaptureMsg>) -> Result<CaptureInfo, CoreError>;
    fn stop(&mut self);
}

/// Device audio → mono 16 kHz.
pub trait ResamplerProvider: Send {
    fn process(&mut self, frame: &AudioFrame) -> Result<Vec<f32>, CoreError>;
    /// Return buffered tail at the end of a session and reset.
    fn flush(&mut self) -> Vec<f32>;
}

/// Speech segmentation of a mono 16 kHz stream.
pub trait VadProvider: Send {
    fn push(&mut self, samples_16k: &[f32]);
    /// Close any open segment (end of session).
    fn flush(&mut self);
    fn pop_segment(&mut self) -> Option<Segment>;
    fn speech_active(&self) -> bool;
    /// Forget all state for a new session.
    fn reset(&mut self);
}

/// Offline speech-to-text over one segment.
pub trait SttProvider: Send {
    fn name(&self) -> &str;
    fn transcribe(&self, segment: &Segment) -> Result<Phrase, CoreError>;
}

/// One link of the text post-processing chain (numbers, LLM cleanup, …).
pub trait PostProcessProvider: Send {
    fn name(&self) -> &str;
    fn process(&mut self, phrase: Phrase) -> Phrase;
}

// ---------------------------------------------------------------------------
// Reactions
// ---------------------------------------------------------------------------

/// Anything that reacts to events: auto-copy, sound cues, transcript file, logging, …
/// Each listener runs on its own thread (Art. 5.5).
pub trait Listener: Send {
    fn name(&self) -> &str;
    fn on_event(&mut self, event: &Event, ctx: &ListenerContext);
}

/// What a listener may do besides observing: publish events and send commands (Art. 4.5).
pub struct ListenerContext {
    pub commands: CommandSender,
    pub events: super::bus::EventBus,
}
