//! Domain layer (Constitution Art. 1–2, 4).
//!
//! Depends only on `std` and `thiserror`. Everything else in the app depends on this.
//! Always reference it as `crate::core::...` (a bare `core::` means the std `core` crate).

pub mod about;
pub mod bus;
pub mod catalog;
pub mod error;
pub mod events;
pub mod interfaces;
pub mod level;
pub mod llm_profiles;
pub mod onboarding;
pub mod paragraphs;
pub mod types;
pub mod version;
pub mod whats_new;
