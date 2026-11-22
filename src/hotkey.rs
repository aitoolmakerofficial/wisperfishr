//! System-wide hotkey (works when the window is not focused).
//!
//! Windows: `RegisterHotKey` on a dedicated thread with its own message loop.

use std::sync::mpsc::Sender;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    /// Windows virtual-key code.
    pub vk: u32,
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

/// A registered hotkey; dropping it unregisters.
pub struct Registration {
    #[cfg(windows)]
    thread_id: u32,
}

#[cfg(windows)]
pub fn register(
    hk: Hotkey,
    tx: Sender<()>,
    notify: impl Fn() + Send + 'static,
) -> Result<Registration, String> {
    use std::sync::mpsc;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};

    const ID: i32 = 1;
    let (ready_tx, ready_rx) = mpsc::channel::<Result<u32, String>>();
    std::thread::Builder::new()
        .name("hotkey".into())
        .spawn(move || {
            let mut mods = MOD_NOREPEAT;
            if hk.ctrl {
                mods |= MOD_CONTROL;
            }
            if hk.alt {
                mods |= MOD_ALT;
            }
            if hk.shift {
                mods |= MOD_SHIFT;
            }
            if hk.win {
                mods |= MOD_WIN;
            }
            // SAFETY: plain Win32 calls; the hotkey is bound to this thread's queue.
            unsafe {
                if RegisterHotKey(std::ptr::null_mut(), ID, mods, hk.vk) == 0 {
                    let _ = ready_tx.send(Err(
                        "hotkey is already used by another program or is not allowed".into(),
                    ));
                    return;
                }
                let _ = ready_tx.send(Ok(GetCurrentThreadId()));
                let mut msg: MSG = std::mem::zeroed();
                // GetMessageW returns 0 on WM_QUIT, -1 on error.
                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                    if msg.message == WM_HOTKEY {
                        let _ = tx.send(());
                        notify();
                    }
                }
                UnregisterHotKey(std::ptr::null_mut(), ID);
            }
        })
        .map_err(|e| e.to_string())?;
    let thread_id = ready_rx.recv().map_err(|e| e.to_string())??;
    Ok(Registration { thread_id })
}

#[cfg(not(windows))]
pub fn register(
    _hk: Hotkey,
    _tx: Sender<()>,
    _notify: impl Fn() + Send + 'static,
) -> Result<Registration, String> {
    Err("global hotkeys are implemented only on Windows".into())
}

#[cfg(windows)]
impl Drop for Registration {
    fn drop(&mut self) {
        use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_QUIT};
        // SAFETY: posting WM_QUIT to our own hotkey thread ends its loop.
        unsafe {
            PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0);
        }
    }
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
}
