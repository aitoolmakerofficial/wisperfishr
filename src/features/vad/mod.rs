//! Voice activity detection providers (Art. 3).

mod silero;

use crate::core::error::CoreError;
use crate::core::interfaces::VadProvider;
use crate::core::types::VadSettings;

pub fn create(s: &VadSettings) -> Result<Box<dyn VadProvider>, CoreError> {
    match s.provider.as_str() {
        "silero" => Ok(Box::new(silero::SileroProvider::load(s)?)),
        other => Err(CoreError::UnknownProvider("vad", other.into())),
    }
}
