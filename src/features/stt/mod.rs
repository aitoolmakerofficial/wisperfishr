//! Speech-to-text providers (Art. 3).

mod parakeet;

use crate::core::error::CoreError;
use crate::core::interfaces::SttProvider;
use crate::core::types::SttSettings;

pub fn create(s: &SttSettings) -> Result<Box<dyn SttProvider>, CoreError> {
    match s.provider.as_str() {
        "parakeet" => Ok(Box::new(parakeet::ParakeetProvider::load(s)?)),
        other => Err(CoreError::UnknownProvider("stt", other.into())),
    }
}
