//! Windows UI language (`GetUserDefaultUILanguage`).

use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

pub fn ui_language() -> Option<String> {
    // SAFETY: no arguments, returns a LANGID.
    let langid = unsafe { GetUserDefaultUILanguage() };
    code(langid).map(str::to_owned)
}

fn code(langid: u16) -> Option<&'static str> {
    match langid & 0x3ff {
        0x07 => Some("de"),
        0x08 => Some("el"),
        0x09 => Some("en"),
        0x19 => Some("ru"),
        0x1b => Some("sk"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn primary_language_is_mapped() {
        assert_eq!(super::code(0x0419), Some("ru"));
        assert_eq!(super::code(0x0809), Some("en"));
        assert_eq!(super::code(0x041b), Some("sk"));
        assert_eq!(super::code(0x040c), None);
    }
}
