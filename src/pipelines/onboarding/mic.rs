//! Microphone check: capture → resample → level, published as `Event::AudioLevel`.

use std::sync::mpsc::{self, Sender};
use std::thread;

use crate::core::bus::EventBus;
use crate::core::error::CoreError;
use crate::core::events::Event;
use crate::core::interfaces::{CaptureMsg, CaptureProvider, ResamplerProvider};
use crate::core::level::LevelMeter;

/// Running check; dropping it stops the capture.
pub(super) struct MicCheck {
    capture: Box<dyn CaptureProvider>,
}

impl MicCheck {
    /// `failed` receives a capture error (device gone, stream error).
    pub(super) fn start(
        mut capture: Box<dyn CaptureProvider>,
        mut resampler: Box<dyn ResamplerProvider>,
        bus: EventBus,
        failed: Sender<CoreError>,
    ) -> Result<Self, CoreError> {
        let (tx, rx) = mpsc::channel();
        capture.start(tx)?;
        thread::Builder::new().name("onboarding-mic".into()).spawn(move || {
            let mut meter = LevelMeter::default();
            for msg in rx {
                match msg {
                    CaptureMsg::Frame(frame) => match resampler.process(&frame) {
                        Ok(samples) => {
                            if let Some(level) = meter.push(&samples) {
                                bus.publish(Event::AudioLevel(level));
                            }
                        }
                        Err(e) => {
                            let _ = failed.send(e);
                            return;
                        }
                    },
                    CaptureMsg::Error(e) => {
                        let _ = failed.send(e);
                        return;
                    }
                }
            }
        })?;
        Ok(Self { capture })
    }
}

impl Drop for MicCheck {
    fn drop(&mut self) {
        self.capture.stop();
    }
}
