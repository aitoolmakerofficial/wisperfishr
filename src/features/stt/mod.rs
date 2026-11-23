//! Speech-to-text providers (Art. 3).

mod parakeet;
mod qwen3;

use crate::core::error::CoreError;
use crate::core::interfaces::SttProvider;
use crate::core::types::Settings;

/// The provider of the catalog model assigned to the current speech language.
pub fn create(s: &Settings) -> Result<Box<dyn SttProvider>, CoreError> {
    let model = s.stt_model();
    let dir = model.dir(&s.models.root);
    let threads = s.stt.effective_threads();
    match model.id {
        "parakeet" => Ok(Box::new(parakeet::ParakeetProvider::load(model, &dir, threads)?)),
        "qwen3" => Ok(Box::new(qwen3::Qwen3Provider::load(model, &dir, threads)?)),
        other => Err(CoreError::UnknownProvider("stt", other.into())),
    }
}
