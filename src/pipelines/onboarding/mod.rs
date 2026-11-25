//! First-launch pipeline (Art. 4.1.1, 5.1): interface language, models, microphone check.
//! Works through shared services only: `ModelStore`, the downloader listener (via the bus),
//! the capture provider and the level computation in `core`.

mod controller;
mod mic;

#[cfg(test)]
mod tests;

pub use controller::spawn;

use std::path::PathBuf;
use std::sync::Arc;

use crate::core::error::CoreError;
use crate::core::interfaces::{CaptureProvider, ModelStore, ResamplerProvider};
use crate::core::types::Settings;

type Make<T> = Arc<dyn Fn(&Settings) -> Result<T, CoreError> + Send + Sync>;

/// Shared services, filled in by the composition root.
pub struct OnboardingFactory {
    pub capture: Make<Box<dyn CaptureProvider>>,
    pub resampler: Arc<dyn Fn() -> Box<dyn ResamplerProvider> + Send + Sync>,
    pub list_devices: Arc<dyn Fn() -> Vec<String> + Send + Sync>,
    pub models: Arc<dyn ModelStore>,
}

/// Starting point of the onboarding.
pub struct OnboardingStart {
    /// System UI language code, if known.
    pub system_language: Option<String>,
    /// Models folder offered first: `models` next to the executable.
    pub default_root: PathBuf,
    /// App version written as `created_with`.
    pub version: String,
}
