//! Window components (Art. 6.4). Each renders a part of the view model and pushes
//! `Command`s into the outbox; none touches providers or devices.

pub mod controls;
pub mod download_dialog;
pub mod settings_panel;
pub mod status_bar;
pub mod transcript;
