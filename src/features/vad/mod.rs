//! Voice activity detection providers (Art. 3).

mod silero;

use crate::core::error::CoreError;
use crate::core::interfaces::VadProvider;
use crate::core::types::Settings;

pub fn create(s: &Settings) -> Result<Box<dyn VadProvider>, CoreError> {
    match s.vad.provider.as_str() {
        "silero" => Ok(Box::new(silero::SileroProvider::load(&s.vad, &s.vad_path())?)),
        other => Err(CoreError::UnknownProvider("vad", other.into())),
    }
}
