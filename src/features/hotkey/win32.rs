//! Global hotkey via Win32 `RegisterHotKey` on a dedicated thread with its own message loop.

use super::Hotkey;

/// A registered hotkey; dropping it unregisters.
pub struct Registration {
    thread_id: u32,
}

pub fn register(hk: Hotkey, on_press: impl Fn() + Send + 'static) -> Result<Registration, String> {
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
                        on_press();
                    }
                }
                UnregisterHotKey(std::ptr::null_mut(), ID);
            }
        })
        .map_err(|e| e.to_string())?;
    let thread_id = ready_rx.recv().map_err(|e| e.to_string())??;
    Ok(Registration { thread_id })
}

impl Drop for Registration {
    fn drop(&mut self) {
        use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_QUIT};
        // SAFETY: posting WM_QUIT to our own hotkey thread ends its loop.
        unsafe {
            PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0);
        }
    }
}
