//! Which input device the next recording uses: the favorite when it is connected, else the
//! current choice when it is connected, else the system default.

use crate::core::types::{ActiveDevice, DeviceSource};

/// Device names compared without the port number Windows inserts when the same device is
/// plugged into another port: `Микрофон (2- USB Audio)` is `Микрофон (USB Audio)`.
pub(super) fn same_device(a: &str, b: &str) -> bool {
    normalize(a) == normalize(b)
}

/// Drops every `N- ` right after an opening parenthesis and trims the name.
fn normalize(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut rest = name.trim();
    while let Some(i) = rest.find('(') {
        out.push_str(&rest[..=i]);
        rest = &rest[i + 1..];
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if digits > 0 && rest[digits..].starts_with("- ") {
            rest = &rest[digits + 2..];
        }
    }
    out.push_str(rest);
    out
}

fn find<'a>(wanted: &str, available: &'a [String]) -> Option<&'a String> {
    if wanted.trim().is_empty() {
        return None;
    }
    // An exact match wins over a match that differs only by the port number.
    available.iter().find(|n| *n == wanted).or_else(|| available.iter().find(|n| same_device(n, wanted)))
}

pub(super) fn resolve(favorite: &str, current: &str, available: &[String]) -> ActiveDevice {
    let fav = find(favorite, available);
    let cur = find(current, available);
    let favorite_missing = !favorite.trim().is_empty() && fav.is_none();
    let current_missing = !current.trim().is_empty() && cur.is_none();
    let (name, source) = match (fav, cur) {
        (Some(n), _) => (n.clone(), DeviceSource::Favorite),
        (None, Some(n)) => (n.clone(), DeviceSource::Current),
        (None, None) => (String::new(), DeviceSource::SystemDefault),
    };
    ActiveDevice { name, source, favorite_missing, current_missing }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| (*n).to_owned()).collect()
    }

    #[test]
    fn port_number_is_ignored() {
        assert!(same_device("Микрофон (USB Audio)", "Микрофон (2- USB Audio)"));
        assert!(same_device("Mic (12- USB Audio)", "Mic (3- USB Audio)"));
        assert!(same_device(" Mic (USB) ", "Mic (USB)"));
        assert!(!same_device("Mic (USB Audio)", "Mic (Realtek Audio)"));
        // Digits without the dash are part of the name.
        assert!(!same_device("Mic (2 USB)", "Mic (USB)"));
    }

    #[test]
    fn favorite_wins_when_connected() {
        let a = resolve("Mic (USB)", "Realtek", &list(&["Realtek", "Mic (2- USB)"]));
        assert_eq!(a.name, "Mic (2- USB)");
        assert_eq!(a.source, DeviceSource::Favorite);
        assert!(!a.favorite_missing && !a.current_missing);
    }

    #[test]
    fn exact_name_beats_port_variant() {
        let a = resolve("Mic (USB)", "", &list(&["Mic (2- USB)", "Mic (USB)"]));
        assert_eq!(a.name, "Mic (USB)");
    }

    #[test]
    fn current_when_favorite_is_missing() {
        let a = resolve("Mic (USB)", "Realtek", &list(&["Realtek"]));
        assert_eq!((a.name.as_str(), a.source), ("Realtek", DeviceSource::Current));
        assert!(a.favorite_missing && !a.current_missing);
    }

    #[test]
    fn system_default_when_nothing_matches() {
        let a = resolve("Mic (USB)", "Realtek", &list(&["Other"]));
        assert_eq!((a.name.as_str(), a.source), ("", DeviceSource::SystemDefault));
        assert!(a.favorite_missing && a.current_missing);

        let a = resolve("", "", &list(&["Other"]));
        assert_eq!(a, ActiveDevice::default());
    }
}
