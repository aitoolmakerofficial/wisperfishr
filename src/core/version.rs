//! Build version (see `build.rs`). Compile-time constants only.

/// Full build version, e.g. `0.2.0` or `0.2.0+3.g1a2b3c4.dirty`.
pub const VERSION: &str = env!("RUSTYFISH_VERSION");

/// Release part only (`Cargo.toml` version), e.g. `0.2.0`.
pub const RELEASE: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_version_starts_with_release() {
        assert!(VERSION.starts_with(RELEASE));
        let parts: Vec<&str> = RELEASE.split('.').collect();
        assert_eq!(parts.len(), 3);
        assert!(parts.iter().all(|p| p.parse::<u64>().is_ok()));
    }
}
