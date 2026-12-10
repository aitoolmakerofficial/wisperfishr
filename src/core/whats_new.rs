//! Release notes built in from `whats-new/<version>.<language>.md` (see `build.rs`).

include!(concat!(env!("OUT_DIR"), "/whats_new.rs"));

const FALLBACK_LANG: &str = "en";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReleaseNotes {
    pub version: &'static str,
    pub text: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span<'a> {
    pub text: &'a str,
    pub bold: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block<'a> {
    Heading(Vec<Span<'a>>),
    Point(Vec<Span<'a>>),
    Paragraph(Vec<Span<'a>>),
}

fn parse(version: &str) -> Option<(u64, u64, u64)> {
    let core = version.trim().split(['+', '-']).next()?;
    let mut parts = core.split('.').map(|p| p.parse::<u64>().ok());
    let v = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(v)
}

fn select(notes: &[(&'static str, &'static str, &'static str)], lang: &str, newer_than: Option<(u64, u64, u64)>) -> Vec<ReleaseNotes> {
    let mut versions: Vec<((u64, u64, u64), &'static str)> = notes
        .iter()
        .filter_map(|(v, _, _)| parse(v).map(|p| (p, *v)))
        .filter(|(p, _)| newer_than.is_none_or(|n| *p > n))
        .collect();
    versions.sort_by(|a, b| b.0.cmp(&a.0));
    versions.dedup_by_key(|(p, _)| *p);
    versions
        .into_iter()
        .filter_map(|(_, version)| {
            let find = |l: &str| notes.iter().find(|(v, nl, _)| *v == version && *nl == l).map(|(_, _, t)| *t);
            find(lang).or_else(|| find(FALLBACK_LANG)).map(|text| ReleaseNotes { version, text })
        })
        .collect()
}

/// Notes of every release newer than `last_seen`, newest first; all notes when `last_seen` is empty.
pub fn unseen(last_seen: &str, lang: &str) -> Vec<ReleaseNotes> {
    select(NOTES, lang, parse(last_seen))
}

/// Notes of every release, newest first.
pub fn history(lang: &str) -> Vec<ReleaseNotes> {
    select(NOTES, lang, None)
}

/// Version to store as seen: the running release, or the newest notes when they are newer
/// (a development build before the version bump).
pub fn seen_mark(release: &str) -> String {
    newest_of(NOTES, release)
}

fn newest_of(notes: &[(&'static str, &'static str, &'static str)], release: &str) -> String {
    let newest = notes.iter().filter_map(|(v, _, _)| parse(v).map(|p| (p, *v))).max_by_key(|(p, _)| *p);
    match (parse(release), newest) {
        (Some(r), Some((n, v))) if n > r => v.to_owned(),
        (None, Some((_, v))) => v.to_owned(),
        _ => release.to_owned(),
    }
}

fn spans(line: &str) -> Vec<Span<'_>> {
    line.split("**")
        .enumerate()
        .filter(|(_, t)| !t.is_empty())
        .map(|(i, text)| Span { text, bold: i % 2 == 1 })
        .collect()
}

/// Minimal Markdown: `#` headings, `-`/`*` points, other lines as paragraphs, `**bold**` spans.
pub fn blocks(text: &str) -> Vec<Block<'_>> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| {
            if l.starts_with('#') {
                Block::Heading(spans(l.trim_start_matches('#').trim()))
            } else if let Some(rest) = l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) {
                Block::Point(spans(rest.trim()))
            } else {
                Block::Paragraph(spans(l))
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const N: &[(&str, &str, &str)] = &[
        ("2.1.0", "en", "a-en"),
        ("2.1.0", "ru", "a-ru"),
        ("2.3.0", "en", "c-en"),
        ("2.2.0", "en", "b-en"),
        ("2.2.0", "de", "b-de"),
    ];

    fn versions(r: Vec<ReleaseNotes>) -> Vec<&'static str> {
        r.into_iter().map(|n| n.version).collect()
    }

    #[test]
    fn unseen_lists_newer_releases_newest_first() {
        assert_eq!(versions(select(N, "en", parse("2.1.0"))), vec!["2.3.0", "2.2.0"]);
        assert_eq!(versions(select(N, "en", parse("2.3.0"))), Vec::<&str>::new());
        assert_eq!(versions(select(N, "en", parse(""))), vec!["2.3.0", "2.2.0", "2.1.0"]);
    }

    #[test]
    fn language_falls_back_to_english() {
        let r = select(N, "de", None);
        assert_eq!(r.iter().map(|n| n.text).collect::<Vec<_>>(), vec!["c-en", "b-de", "a-en"]);
        assert_eq!(select(N, "ru", None)[2].text, "a-ru");
    }

    #[test]
    fn seen_mark_takes_the_newer_of_release_and_notes() {
        assert_eq!(newest_of(N, "2.0.0"), "2.3.0");
        assert_eq!(newest_of(N, "2.3.1"), "2.3.1");
        assert_eq!(newest_of(N, "2.3.0+4.gabc.dirty"), "2.3.0+4.gabc.dirty");
        assert_eq!(newest_of(&[], "2.0.0"), "2.0.0");
    }

    #[test]
    fn parse_versions() {
        assert_eq!(parse("2.10.3"), Some((2, 10, 3)));
        assert_eq!(parse("2.1.0+3.g1a2b.dirty"), Some((2, 1, 0)));
        assert_eq!(parse("2.1"), None);
        assert_eq!(parse(""), None);
    }

    #[test]
    fn blocks_parse_headings_points_and_bold() {
        let b = blocks("# Title\n\n- **New** thing\nplain");
        assert_eq!(b[0], Block::Heading(vec![Span { text: "Title", bold: false }]));
        assert_eq!(b[1], Block::Point(vec![Span { text: "New", bold: true }, Span { text: " thing", bold: false }]));
        assert_eq!(b[2], Block::Paragraph(vec![Span { text: "plain", bold: false }]));
    }

    #[test]
    fn every_release_has_english_notes() {
        for (v, _, _) in NOTES {
            assert!(NOTES.iter().any(|(nv, l, _)| nv == v && *l == FALLBACK_LANG), "{v} has no English notes");
        }
    }
}
