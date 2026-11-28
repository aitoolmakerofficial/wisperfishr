//! `HotkeyBinder`: keeps the global hotkeys bound to the current settings.
//! Start/stop sends `Command::Toggle` — the same path as the Record button (Art. 4.3);
//! cancel sends `Command::Cancel`.

use crate::core::error::HotkeyState;
use crate::core::events::{Command, Event};
use crate::core::interfaces::{Listener, ListenerContext};

use super::Registration;

#[derive(Default)]
pub struct HotkeyBinder {
    binding: Option<String>,
    registration: Option<Registration>,
    cancel_binding: Option<String>,
    cancel_registration: Option<Registration>,
}

impl HotkeyBinder {
    pub fn new() -> Self {
        Self::default()
    }

    fn rebind(&mut self, binding: &str, ctx: &ListenerContext) {
        self.registration = None; // unregister the old one first
        self.binding = Some(binding.to_owned());
        let commands = ctx.commands.clone();
        let state = match super::bind(binding, move || {
            commands.send(Command::Toggle);
        }) {
            Ok(Some(reg)) => {
                self.registration = Some(reg);
                HotkeyState::Active
            }
            Ok(None) => HotkeyState::Off,
            Err(e) => HotkeyState::Failed(e),
        };
        ctx.events.publish(Event::HotkeyStatus(state));
    }

    /// A cancel hotkey that cannot be registered is reported as an error; start/stop keeps working.
    fn rebind_cancel(&mut self, binding: &str, ctx: &ListenerContext) {
        self.cancel_registration = None;
        self.cancel_binding = Some(binding.to_owned());
        let commands = ctx.commands.clone();
        match super::bind(binding, move || {
            commands.send(Command::Cancel);
        }) {
            Ok(reg) => self.cancel_registration = reg,
            Err(e) => ctx.events.publish(Event::Error(e)),
        }
    }
}

impl Listener for HotkeyBinder {
    fn name(&self) -> &str {
        "hotkey"
    }

    fn on_event(&mut self, event: &Event, ctx: &ListenerContext) {
        if let Event::SettingsChanged(s) = event {
            if self.binding.as_deref() != Some(s.hotkey.binding.as_str()) {
                self.rebind(&s.hotkey.binding, ctx);
            }
            if self.cancel_binding.as_deref() != Some(s.hotkey.cancel_binding.as_str()) {
                self.rebind_cancel(&s.hotkey.cancel_binding, ctx);
            }
        }
    }
}
