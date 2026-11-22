//! System-wide start/stop hotkey (works when the window is not focused).

mod binder;
#[cfg(windows)]
mod win32;

pub use binder::HotkeyBinder;

use crate::core::error::CoreError;

/// Keeps the hotkey registered while alive.
pub struct Registration {
    #[cfg(windows)]
    _inner: win32::Registration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    /// Windows virtual-key code.
    pub vk: u32,
}

/// Register `binding` (e.g. "Ctrl+Shift+Space"); `on_press` runs on every press.
/// Empty binding = off (`Ok(None)`).
pub fn bind(binding: &str, on_press: impl Fn() + Send + 'static) -> Result<Option<Registration>, CoreError> {
    let text = binding.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let hk = parse(text).map_err(|reason| CoreError::HotkeyInvalid { binding: text.to_owned(), reason })?;
    register(hk, text, on_press).map(Some)
}

#[cfg(windows)]
fn register(hk: Hotkey, binding: &str, on_press: impl Fn() + Send + 'static) -> Result<Registration, CoreError> {
    Ok(Registration { _inner: win32::register(hk, binding, on_press)? })
}

#[cfg(not(windows))]
fn register(_hk: Hotkey, _binding: &str, _on_press: impl Fn() + Send + 'static) -> Result<Registration, CoreError> {
    Err(CoreError::HotkeyUnsupported)
}

/// Parse e.g. "Ctrl+Shift+Space", "F9", "Alt+R".
pub fn parse(text: &str) -> Result<Hotkey, String> {
    let mut hk = Hotkey { ctrl: false, alt: false, shift: false, win: false, vk: 0 };
    let parts: Vec<&str> = text.split('+').map(str::trim).collect();
    if parts.iter().any(|p| p.is_empty()) {
        return Err(format!("invalid hotkey: {text:?}"));
    }
    let (key, mods) = parts.split_last().ok_or_else(|| "empty hotkey".to_owned())?;
    for m in mods {
        match m.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => hk.ctrl = true,
            "alt" => hk.alt = true,
            "shift" => hk.shift = true,
            "win" | "super" => hk.win = true,
            other => return Err(format!("unknown modifier: {other}")),
        }
    }
    hk.vk = key_code(key).ok_or_else(|| format!("unknown key: {key}"))?;
    Ok(hk)
}

fn key_code(key: &str) -> Option<u32> {
    let k = key.to_ascii_uppercase();
    if k.len() == 1 {
        let c = k.as_bytes()[0];
        if c.is_ascii_uppercase() || c.is_ascii_digit() {
            return Some(u32::from(c));
        }
    }
    if let Some(n) = k.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()) {
        if (1..=24).contains(&n) {
            return Some(0x70 + n - 1);
        }
    }
    Some(match k.as_str() {
        "SPACE" => 0x20,
        "PAUSE" => 0x13,
        "SCROLLLOCK" => 0x91,
        "INSERT" => 0x2D,
        "HOME" => 0x24,
        "END" => 0x23,
        "PAGEUP" => 0x21,
        "PAGEDOWN" => 0x22,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_combo() {
        let h = parse("Ctrl+Shift+Space").unwrap();
        assert!(h.ctrl && h.shift && !h.alt && !h.win);
        assert_eq!(h.vk, 0x20);
    }

    #[test]
    fn parse_function_key_and_case() {
        assert_eq!(parse("f9").unwrap().vk, 0x78);
        assert_eq!(parse("alt + r").unwrap().vk, u32::from(b'R'));
    }

    #[test]
    fn parse_errors() {
        assert!(parse("").is_err());
        assert!(parse("Ctrl+").is_err());
        assert!(parse("Hyper+A").is_err());
        assert!(parse("F25").is_err());
        assert!(parse("Ctrl+Banana").is_err());
    }

    #[test]
    fn empty_binding_is_off() {
        assert!(bind("  ", || {}).unwrap().is_none());
    }
}

#[cfg(all(test, windows))]
mod system_tests {
    /// Diagnostic: which bindings can be registered on this machine right now.
    #[test]
    #[ignore = "touches system-wide hotkeys"]
    fn probe_bindings() {
        for b in ["Ctrl+Shift+Space", "Ctrl+Alt+Space", "Ctrl+Shift+F9", "F13"] {
            let r = super::bind(b, || {});
            println!("PROBE {b}: {}", match &r {
                Ok(Some(_)) => "free".to_owned(),
                Ok(None) => "off".to_owned(),
                Err(e) => e.to_string(),
            });
        }
    }
}
