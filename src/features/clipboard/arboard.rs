//! `AutoCopyListener`: system clipboard via arboard.
//!
//! Copies the final text once on `PipelineFinished` when auto-copy is enabled
//! (never per phrase, never after cancel, Art. 4.6), and on every explicit `CopyRequested`.

use crate::core::error::CoreError;
use crate::core::events::Event;
use crate::core::interfaces::{Listener, ListenerContext};

type Writer = Box<dyn FnMut(&str) -> Result<(), String> + Send>;

pub struct AutoCopyListener {
    auto_copy: bool,
    write: Writer,
}

impl AutoCopyListener {
    /// Listener backed by the system clipboard.
    pub fn system() -> Self {
        let mut clipboard: Option<::arboard::Clipboard> = None;
        Self::with_writer(Box::new(move |text: &str| {
            if clipboard.is_none() {
                clipboard = Some(::arboard::Clipboard::new().map_err(|e| e.to_string())?);
            }
            let Some(cb) = clipboard.as_mut() else {
                return Err("clipboard unavailable".into());
            };
            cb.set_text(text.to_owned()).map_err(|e| {
                // Drop a broken handle so the next attempt reopens it.
                clipboard = None;
                e.to_string()
            })
        }))
    }

    fn with_writer(write: Writer) -> Self {
        Self { auto_copy: false, write }
    }

    fn copy(&mut self, text: &str, ctx: &ListenerContext) {
        if text.is_empty() {
            return;
        }
        match (self.write)(text) {
            Ok(()) => ctx.events.publish(Event::Copied),
            Err(e) => ctx.events.publish(Event::Error(CoreError::Clipboard(e.to_string()))),
        }
    }
}

impl Listener for AutoCopyListener {
    fn name(&self) -> &str {
        "clipboard"
    }

    fn on_event(&mut self, event: &Event, ctx: &ListenerContext) {
        match event {
            Event::SettingsChanged(s) => self.auto_copy = s.clipboard.auto_copy,
            Event::PipelineFinished { text } if self.auto_copy => self.copy(text, ctx),
            Event::CopyRequested { transcript } => self.copy(transcript, ctx),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::bus::{CommandSender, EventBus};
    use crate::core::types::{Phrase, Settings};
    use std::sync::{Arc, Mutex};

    fn setup(auto: bool) -> (AutoCopyListener, Arc<Mutex<Vec<String>>>, ListenerContext) {
        let log = Arc::new(Mutex::new(Vec::new()));
        let l = log.clone();
        let mut listener = AutoCopyListener::with_writer(Box::new(move |t: &str| {
            l.lock().unwrap().push(t.to_owned());
            Ok(())
        }));
        let ctx = ListenerContext { commands: CommandSender::channel().0, events: EventBus::new() };
        let mut s = Settings::default();
        s.clipboard.auto_copy = auto;
        listener.on_event(&Event::SettingsChanged(s), &ctx);
        (listener, log, ctx)
    }

    #[test]
    fn auto_copy_only_when_the_pipeline_finishes() {
        let (mut l, log, ctx) = setup(true);
        let phrase = Phrase { text: "hello".into(), audio_secs: 1.0, decode_secs: 0.1, pause_before_secs: 0.0 };
        l.on_event(&Event::PhraseReady { phrase, appended: String::new() }, &ctx);
        l.on_event(&Event::SessionStopped { transcript: "hello world".into() }, &ctx);
        assert!(log.lock().unwrap().is_empty(), "must not copy per phrase or on Stop");
        l.on_event(&Event::PipelineFinished { text: "Hello, world.".into() }, &ctx);
        assert_eq!(*log.lock().unwrap(), ["Hello, world."]);
    }

    #[test]
    fn auto_copy_off_ignores_stop_but_copy_button_works() {
        let (mut l, log, ctx) = setup(false);
        l.on_event(&Event::PipelineFinished { text: "x".into() }, &ctx);
        assert!(log.lock().unwrap().is_empty());
        l.on_event(&Event::CopyRequested { transcript: "y".into() }, &ctx);
        assert_eq!(*log.lock().unwrap(), ["y"]);
    }

    #[test]
    fn copied_event_published() {
        let (mut l, _log, ctx) = setup(true);
        let rx = ctx.events.subscribe();
        l.on_event(&Event::PipelineFinished { text: "z".into() }, &ctx);
        assert_eq!(rx.try_recv(), Ok(Event::Copied));
    }
}
