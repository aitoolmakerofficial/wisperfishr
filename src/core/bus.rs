//! Event bus and command channel (Art. 4, 5.5).
//!
//! `EventBus::publish` puts a copy of the event into every subscriber's channel and never
//! blocks on subscribers. Closed subscribers are dropped silently.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

use super::events::{Command, Event};
use super::interfaces::{Listener, ListenerContext};

type Waker = Box<dyn Fn() + Send>;

struct Subscriber {
    tx: Sender<Event>,
    /// Called after each delivered event, e.g. to repaint the UI.
    waker: Option<Waker>,
}

#[derive(Clone, Default)]
pub struct EventBus {
    subscribers: Arc<Mutex<Vec<Subscriber>>>,
}

impl EventBus {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn subscribe(&self) -> Receiver<Event> {
        self.add(None)
    }

    /// Subscribe and get `waker` called after every delivered event.
    pub fn subscribe_with_waker(&self, waker: impl Fn() + Send + 'static) -> Receiver<Event> {
        self.add(Some(Box::new(waker)))
    }

    fn add(&self, waker: Option<Waker>) -> Receiver<Event> {
        let (tx, rx) = mpsc::channel();
        self.lock().push(Subscriber { tx, waker });
        rx
    }

    pub fn publish(&self, event: Event) {
        let mut subs = self.lock();
        subs.retain(|s| {
            let alive = s.tx.send(event.clone()).is_ok();
            if alive {
                if let Some(w) = &s.waker {
                    w();
                }
            }
            alive
        });
    }

    #[cfg(test)]
    pub fn subscriber_count(&self) -> usize {
        self.lock().len()
    }

    /// Run `listener` on its own thread, fed by its own subscription.
    pub fn spawn_listener(
        &self,
        mut listener: Box<dyn Listener>,
        commands: CommandSender,
    ) -> std::io::Result<thread::JoinHandle<()>> {
        let rx = self.subscribe();
        let ctx = ListenerContext {
            commands,
            events: self.clone(),
        };
        thread::Builder::new()
            .name(format!("listener-{}", listener.name()))
            .spawn(move || {
                for event in rx {
                    listener.on_event(&event, &ctx);
                }
            })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Subscriber>> {
        // A panic while holding the lock leaves the list itself consistent; keep going.
        self.subscribers.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// Cloneable handle for sending commands to the controller.
#[derive(Clone)]
pub struct CommandSender {
    tx: Sender<Command>,
}

impl CommandSender {
    pub fn channel() -> (Self, Receiver<Command>) {
        let (tx, rx) = mpsc::channel();
        (Self { tx }, rx)
    }

    /// Returns false if the controller is gone.
    pub fn send(&self, cmd: Command) -> bool {
        self.tx.send(cmd).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    #[test]
    fn every_subscriber_gets_the_event() {
        let bus = EventBus::new();
        let a = bus.subscribe();
        let b = bus.subscribe();
        bus.publish(Event::TranscriptCleared);
        assert_eq!(a.try_recv(), Ok(Event::TranscriptCleared));
        assert_eq!(b.try_recv(), Ok(Event::TranscriptCleared));
    }

    #[test]
    fn dropped_subscriber_does_not_break_publish() {
        let bus = EventBus::new();
        let alive = bus.subscribe();
        drop(bus.subscribe());
        bus.publish(Event::SpeechActive(true));
        bus.publish(Event::SpeechActive(false));
        assert_eq!(bus.subscriber_count(), 1);
        assert_eq!(alive.try_recv(), Ok(Event::SpeechActive(true)));
        assert_eq!(alive.try_recv(), Ok(Event::SpeechActive(false)));
    }

    #[test]
    fn waker_called_per_event() {
        let bus = EventBus::new();
        let hits = Arc::new(AtomicUsize::new(0));
        let h = hits.clone();
        let _rx = bus.subscribe_with_waker(move || {
            h.fetch_add(1, Ordering::SeqCst);
        });
        bus.publish(Event::TranscriptCleared);
        bus.publish(Event::TranscriptCleared);
        assert_eq!(hits.load(Ordering::SeqCst), 2);
    }

    struct Echo;
    impl Listener for Echo {
        fn name(&self) -> &str {
            "echo"
        }
        fn on_event(&mut self, event: &Event, ctx: &ListenerContext) {
            if *event == Event::TranscriptCleared {
                ctx.commands.send(Command::Clear);
            }
        }
    }

    #[test]
    fn listener_runs_on_own_thread_and_can_send_commands() {
        let bus = EventBus::new();
        let (cmd_tx, cmd_rx) = CommandSender::channel();
        bus.spawn_listener(Box::new(Echo), cmd_tx).unwrap();
        bus.publish(Event::TranscriptCleared);
        assert_eq!(cmd_rx.recv_timeout(Duration::from_secs(2)), Ok(Command::Clear));
    }
}
