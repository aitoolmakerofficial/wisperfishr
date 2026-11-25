//! `SettingsSaver`: persists settings whenever they change (Art. 7.2).

use crate::core::error::CoreError;
use crate::core::events::Event;
use crate::core::interfaces::{Listener, ListenerContext};
use crate::core::types::Settings;

use super::TomlProvider;

pub struct SettingsSaver {
    store: TomlProvider,
    /// Last saved/loaded state; the initial `SettingsChanged` does not rewrite the file.
    /// `None` on first launch: the first settings are always written.
    last: Option<Settings>,
}

impl SettingsSaver {
    pub fn new(store: TomlProvider, loaded: Option<Settings>) -> Self {
        Self { store, last: loaded }
    }
}

impl Listener for SettingsSaver {
    fn name(&self) -> &str {
        "settings-saver"
    }

    fn on_event(&mut self, event: &Event, ctx: &ListenerContext) {
        let Event::SettingsChanged(s) = event else {
            return;
        };
        if self.last.as_ref() == Some(s) {
            return;
        }
        match self.store.save(s) {
            Ok(()) => self.last = Some(s.clone()),
            Err(e) => ctx.events.publish(Event::Error(CoreError::SettingsSave(e.to_string()))),
        }
    }
}
