//! Window components (Art. 6.4): one file per screen block. Each renders a part of the view
//! model from widgets and pushes `Command`s into the outbox; none touches providers or devices.
//! Colors and sizes come only from the theme.

pub mod action_bar;
pub mod bottom_bar;
pub mod download_indicator;
pub mod floating_widget;
pub mod header;
pub mod settings_window;
pub mod transcript;
pub mod whats_new;
