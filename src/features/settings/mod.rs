//! Settings persistence (Art. 7).

mod saver;
mod toml;

pub use self::toml::TomlProvider;
pub use saver::SettingsSaver;
