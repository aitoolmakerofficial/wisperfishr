//! One recording session: capture + per-session segmenter thread.

use std::sync::mpsc::{self, Sender};
use std::thread::JoinHandle;

use crate::core::bus::EventBus;
use crate::core::error::CoreError;
use crate::core::interfaces::CaptureProvider;
use crate::core::types::CaptureInfo;

use super::stages::{self, RecIn, SegmenterParts};

pub(super) struct Session {
    capture: Option<Box<dyn CaptureProvider>>,
    segmenter: JoinHandle<SegmenterParts>,
}

impl Session {
    /// Start capture and the segmenter. On failure the parts are handed back when possible.
    pub(super) fn start(
        mut capture: Box<dyn CaptureProvider>,
        parts: SegmenterParts,
        recognizer: Sender<RecIn>,
        bus: EventBus,
    ) -> Result<(Self, CaptureInfo), (CoreError, Option<SegmenterParts>)> {
        let (tx, rx) = mpsc::channel();
        let info = match capture.start(tx) {
            Ok(info) => info,
            Err(e) => return Err((e, Some(parts))),
        };
        // The segmenter only gets the receiver: when capture stops, the channel
        // disconnects and the segmenter flushes (Art. 5.4).
        match stages::spawn_segmenter(rx, parts, recognizer, bus) {
            Ok(segmenter) => Ok((Self { capture: Some(capture), segmenter }, info)),
            Err(e) => {
                capture.stop();
                // The parts moved into the failed spawn are gone; the controller reloads.
                Err((CoreError::from(e), None))
            }
        }
    }

    /// Stop capture; the segmenter will flush the tail and finish.
    pub(super) fn stop(&mut self) {
        if let Some(mut c) = self.capture.take() {
            c.stop();
        }
    }

    /// Wait for the segmenter and take back its providers. Call after `stop`.
    pub(super) fn finish(mut self) -> Option<SegmenterParts> {
        self.stop();
        self.segmenter.join().ok()
    }
}
