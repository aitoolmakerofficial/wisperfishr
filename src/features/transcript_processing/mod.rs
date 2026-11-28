//! LLM processing of the whole transcript after Stop (Art. 3): the processor listener, prompts,
//! answer checks and the backends behind `TranscriptLlmBackend`. Built-in profiles are data in
//! `core::llm_profiles`.

mod backends;
mod processor;
mod prompt;
mod sanitize;

use crate::core::error::CoreError;
use crate::core::interfaces::TranscriptLlmBackend;
use crate::core::types::LlmSettings;

pub use processor::{ProcessingCancelListener, TranscriptProcessor};

pub fn create_backend(s: &LlmSettings) -> Result<Box<dyn TranscriptLlmBackend>, CoreError> {
    match s.backend.as_str() {
        "openai_compat" => Ok(Box::new(backends::OpenAiCompatBackend::new(&s.base_url, &s.model))),
        other => Err(CoreError::UnknownProvider("llm backend", other.to_owned())),
    }
}
