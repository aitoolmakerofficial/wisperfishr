//! `TranscriptProcessor` blocks its listener thread for the whole request, so cancel is caught
//! by `ProcessingCancelListener` and passed through a shared flag, like model downloads.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::core::error::CoreError;
use crate::core::events::Event;
use crate::core::interfaces::{Listener, ListenerContext, LlmOutcome, TranscriptLlmBackend};
use crate::core::types::LlmSettings;

use crate::core::llm_profiles as profiles;

use super::{create_backend, prompt, sanitize};

type BackendFactory = Box<dyn Fn(&LlmSettings) -> Result<Box<dyn TranscriptLlmBackend>, CoreError> + Send>;

pub struct TranscriptProcessor {
    settings: LlmSettings,
    backend: Option<Box<dyn TranscriptLlmBackend>>,
    factory: BackendFactory,
    cancel: Arc<AtomicBool>,
}

impl TranscriptProcessor {
    pub fn new(settings: &LlmSettings, cancel: Arc<AtomicBool>) -> Self {
        Self::with_factory(settings, cancel, Box::new(create_backend))
    }

    fn with_factory(settings: &LlmSettings, cancel: Arc<AtomicBool>, factory: BackendFactory) -> Self {
        Self { settings: settings.clone(), backend: None, factory, cancel }
    }

    fn process(&mut self, transcript: &str, language: &str, profile: &str) -> Event {
        let Some(profile) = profiles::find(profile) else {
            return Event::ProcessingFailed(CoreError::UnknownProvider("llm profile", profile.to_owned()));
        };
        if self.backend.is_none() {
            match (self.factory)(&self.settings) {
                Ok(b) => {
                    log::info!("llm backend: {} at {}", b.name(), self.settings.base_url);
                    self.backend = Some(b);
                }
                Err(e) => return Event::ProcessingFailed(e),
            }
        }
        let request = prompt::build(profile, language, transcript, &self.settings);
        let backend = self.backend.as_ref().expect("created above");
        match backend.stream_completion(&request, &self.cancel) {
            Ok(LlmOutcome::Cancelled) => Event::ProcessingCancelled,
            Ok(LlmOutcome::Completed(answer)) => {
                let text = sanitize::clean(&answer);
                if text.is_empty() {
                    Event::ProcessingFailed(CoreError::LlmEmpty)
                } else if sanitize::looks_like_refusal(&text, transcript) {
                    Event::ProcessingFailed(CoreError::LlmRefused)
                } else if !sanitize::script_matches(&text, language) {
                    Event::ProcessingFailed(CoreError::LlmWrongScript)
                } else {
                    Event::ProcessingFinished { text }
                }
            }
            Err(e) => Event::ProcessingFailed(e),
        }
    }
}

impl Listener for TranscriptProcessor {
    fn name(&self) -> &str {
        "transcript-processor"
    }

    fn on_event(&mut self, event: &Event, ctx: &ListenerContext) {
        match event {
            Event::SettingsChanged(s) if s.llm != self.settings => {
                self.settings = s.llm.clone();
                self.backend = None;
            }
            Event::ProcessingRequested { transcript, language, profile } if !transcript.trim().is_empty() => {
                ctx.events.publish(Event::ProcessingStarted);
                let result = self.process(transcript, language, profile);
                self.cancel.store(false, Ordering::Relaxed);
                if let Event::ProcessingFailed(e) = &result {
                    ctx.events.publish(Event::Error(e.clone()));
                }
                ctx.events.publish(result);
            }
            _ => {}
        }
    }
}

pub struct ProcessingCancelListener {
    cancel: Arc<AtomicBool>,
}

impl ProcessingCancelListener {
    pub fn new(cancel: Arc<AtomicBool>) -> Self {
        Self { cancel }
    }
}

impl Listener for ProcessingCancelListener {
    fn name(&self) -> &str {
        "processing-cancel"
    }

    fn on_event(&mut self, event: &Event, _ctx: &ListenerContext) {
        if *event == Event::ProcessingCancelRequested {
            self.cancel.store(true, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::bus::{CommandSender, EventBus};
    use crate::core::interfaces::LlmRequest;
    use std::sync::mpsc::Receiver;
    use std::sync::Mutex;

    struct Fake {
        answer: Result<LlmOutcome, CoreError>,
        seen: Arc<Mutex<Vec<LlmRequest>>>,
    }

    impl TranscriptLlmBackend for Fake {
        fn name(&self) -> &str {
            "fake"
        }
        fn stream_completion(&self, request: &LlmRequest, cancel: &AtomicBool) -> Result<LlmOutcome, CoreError> {
            self.seen.lock().unwrap().push(request.clone());
            if cancel.load(Ordering::Relaxed) {
                return Ok(LlmOutcome::Cancelled);
            }
            self.answer.clone()
        }
    }

    fn setup(answer: Result<LlmOutcome, CoreError>) -> (TranscriptProcessor, Arc<Mutex<Vec<LlmRequest>>>, ListenerContext, Receiver<Event>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let s = seen.clone();
        let factory: BackendFactory = Box::new(move |_| Ok(Box::new(Fake { answer: answer.clone(), seen: s.clone() })));
        let p = TranscriptProcessor::with_factory(&LlmSettings::default(), Arc::new(AtomicBool::new(false)), factory);
        let ctx = ListenerContext { commands: CommandSender::channel().0, events: EventBus::new() };
        let rx = ctx.events.subscribe();
        (p, seen, ctx, rx)
    }

    fn request(text: &str, language: &str) -> Event {
        Event::ProcessingRequested { transcript: text.into(), language: language.into(), profile: "for-human".into() }
    }

    #[test]
    fn success_is_cleaned_and_finished() {
        let (mut p, seen, ctx, rx) = setup(Ok(LlmOutcome::Completed("<think>x</think>\n\nПривет.\n\nПока.".into())));
        p.on_event(&request("ну привет короче", "ru"), &ctx);
        let events: Vec<Event> = rx.try_iter().collect();
        assert_eq!(events, [Event::ProcessingStarted, Event::ProcessingFinished { text: "Привет.\nПока.".into() }]);
        let r = &seen.lock().unwrap()[0];
        assert!(r.system.contains("Answer in Russian") && r.user.contains("ну привет короче"));
    }

    #[test]
    fn wrong_script_empty_answer_and_backend_error_fail_with_error_event() {
        for (answer, error) in [
            (Ok(LlmOutcome::Completed("Hello there.".into())), CoreError::LlmWrongScript),
            (Ok(LlmOutcome::Completed("  \n".into())), CoreError::LlmEmpty),
            (
                Ok(LlmOutcome::Completed("Я не могу переписать это сообщение, так как оно содержит ненормативную лексику.".into())),
                CoreError::LlmRefused,
            ),
            (Err(CoreError::LlmTimeout(120)), CoreError::LlmTimeout(120)),
        ] {
            let (mut p, _, ctx, rx) = setup(answer);
            p.on_event(&request("привет", "ru"), &ctx);
            let events: Vec<Event> = rx.try_iter().collect();
            assert_eq!(events, [Event::ProcessingStarted, Event::Error(error.clone()), Event::ProcessingFailed(error)]);
        }
    }

    #[test]
    fn cancel_flag_cancels_and_is_reset() {
        let (mut p, _, ctx, rx) = setup(Ok(LlmOutcome::Completed("Привет.".into())));
        let mut c = ProcessingCancelListener::new(p.cancel.clone());
        c.on_event(&Event::ProcessingCancelRequested, &ctx);
        p.on_event(&request("привет", "ru"), &ctx);
        assert_eq!(rx.try_iter().last(), Some(Event::ProcessingCancelled));
        p.on_event(&request("привет", "ru"), &ctx);
        assert_eq!(rx.try_iter().last(), Some(Event::ProcessingFinished { text: "Привет.".into() }));
    }

    #[test]
    fn empty_transcript_is_ignored_and_unknown_profile_fails() {
        let (mut p, seen, ctx, rx) = setup(Ok(LlmOutcome::Completed("x".into())));
        p.on_event(&request("  ", "ru"), &ctx);
        assert!(rx.try_iter().next().is_none() && seen.lock().unwrap().is_empty());
        let unknown = Event::ProcessingRequested { transcript: "a".into(), language: "en".into(), profile: "nope".into() };
        p.on_event(&unknown, &ctx);
        assert!(matches!(rx.try_iter().last(), Some(Event::ProcessingFailed(CoreError::UnknownProvider(..)))));
    }
}
