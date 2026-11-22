//! Text post-processing providers (Art. 3). None yet; the chain is empty by default.
//! Planned: `numbers.rs` (digits), `llm.rs` (local LLM cleanup).

use crate::core::error::CoreError;
use crate::core::interfaces::PostProcessProvider;
use crate::core::types::PostProcessSettings;

pub fn create_chain(s: &PostProcessSettings) -> Result<Vec<Box<dyn PostProcessProvider>>, CoreError> {
    s.chain
        .iter()
        .map(|name| Err(CoreError::UnknownProvider("postprocess", name.clone())))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_chain_ok_unknown_fails() {
        assert!(create_chain(&PostProcessSettings::default()).unwrap().is_empty());
        let s = PostProcessSettings { chain: vec!["nope".into()] };
        assert!(create_chain(&s).is_err());
    }
}
