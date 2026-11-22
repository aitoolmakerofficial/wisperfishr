//! Audio capture providers (Art. 3).

mod cpal;

pub use self::cpal::input_device_names;

use crate::core::error::CoreError;
use crate::core::interfaces::CaptureProvider;
use crate::core::types::CaptureSettings;

pub fn create(s: &CaptureSettings) -> Result<Box<dyn CaptureProvider>, CoreError> {
    match s.provider.as_str() {
        "cpal" => Ok(Box::new(self::cpal::CpalProvider::new(&s.device))),
        other => Err(CoreError::UnknownProvider("capture", other.into())),
    }
}
