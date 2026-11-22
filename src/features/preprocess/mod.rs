//! Audio preprocessing providers: mono + 16 kHz (Art. 3).

mod sherpa_resampler;

use crate::core::interfaces::ResamplerProvider;

pub fn create() -> Box<dyn ResamplerProvider> {
    Box::new(sherpa_resampler::SherpaResamplerProvider::new())
}
