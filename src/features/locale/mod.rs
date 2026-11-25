//! System interface language, used to preselect the app language on first launch.

#[cfg(windows)]
mod win32;

/// ISO 639-1 code of the system UI language; `None` when unknown or not a language we know.
pub fn system_language() -> Option<String> {
    #[cfg(windows)]
    return win32::ui_language();
    #[cfg(not(windows))]
    None
}
