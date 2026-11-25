//! Dictation pipeline: capture → resample + VAD → STT → post-processing → bus (Art. 5).
//!
//! The pipeline knows providers only through `core::interfaces`. Concrete providers are
//! created by factories that `main.rs` passes in (`ProviderFactory`), so this module never
//! depends on `features/` (Art. 1.3).

mod controller;
mod devices;
mod session;
mod stages;

#[cfg(test)]
mod tests;

pub use controller::spawn;

use crate::core::error::CoreError;
use crate::core::interfaces::{
    CaptureProvider, ModelStore, PostProcessProvider, ResamplerProvider, SttProvider, VadProvider,
};
use crate::core::types::Settings;

use std::sync::Arc;

type Make<T> = Arc<dyn Fn(&Settings) -> Result<T, CoreError> + Send + Sync>;

/// How to build providers. Filled in by the composition root.
pub struct ProviderFactory {
    pub capture: Make<Box<dyn CaptureProvider>>,
    pub resampler: Arc<dyn Fn() -> Box<dyn ResamplerProvider> + Send + Sync>,
    pub vad: Make<Box<dyn VadProvider>>,
    pub stt: Make<Box<dyn SttProvider>>,
    pub postprocess: Make<Vec<Box<dyn PostProcessProvider>>>,
    pub list_devices: Arc<dyn Fn() -> Vec<String> + Send + Sync>,
    pub models: Arc<dyn ModelStore>,
}
