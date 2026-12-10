//! Technical log to a file via the `log` facade, plus `EventLogListener` that records
//! bus events. Transcript text and audio are never written (Art. 8.1).

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use log::{Level, LevelFilter, Log, Metadata, Record};

use crate::core::error::{CoreError, HotkeyState};
use crate::core::events::Event;
use crate::core::interfaces::{Listener, ListenerContext};
use crate::core::types::LoggingSettings;

struct FileLogger {
    file: Mutex<File>,
}

impl Log for FileLogger {
    /// Our own records follow the configured level; third-party crates (wgpu, drivers, …)
    /// only warnings and errors, so the log stays readable.
    fn enabled(&self, metadata: &Metadata) -> bool {
        let own = metadata.target().starts_with(env!("CARGO_PKG_NAME"));
        metadata.level() <= log::max_level() && (own || metadata.level() <= Level::Warn)
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format!("{} {:<5} {}\n", timestamp_utc(SystemTime::now()), record.level(), record.args());
        if let Ok(mut f) = self.file.lock() {
            let _ = f.write_all(line.as_bytes());
        }
    }

    fn flush(&self) {
        if let Ok(mut f) = self.file.lock() {
            let _ = f.flush();
        }
    }
}

pub fn parse_level(s: &str) -> LevelFilter {
    match s.to_ascii_lowercase().as_str() {
        "off" => LevelFilter::Off,
        "error" => LevelFilter::Error,
        "warn" => LevelFilter::Warn,
        "debug" => LevelFilter::Debug,
        "trace" => LevelFilter::Trace,
        _ => LevelFilter::Info,
    }
}

/// Install the file logger once per process. Empty path = logging off.
pub fn init(s: &LoggingSettings) -> Result<(), CoreError> {
    if s.path.as_os_str().is_empty() {
        log::set_max_level(LevelFilter::Off);
        return Ok(());
    }
    let file = open(&s.path).map_err(|e| CoreError::LogOpen { path: s.path.clone(), detail: e.to_string() })?;
    let logger: &'static FileLogger = Box::leak(Box::new(FileLogger { file: Mutex::new(file) }));
    log::set_logger(logger).map_err(|e| CoreError::Io(e.to_string()))?;
    log::set_max_level(parse_level(&s.level));
    Ok(())
}

fn open(path: &Path) -> std::io::Result<File> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    OpenOptions::new().create(true).append(true).open(path)
}

/// Writes bus events to the log. The level follows settings on the fly.
#[derive(Default)]
pub struct EventLogListener;

impl Listener for EventLogListener {
    fn name(&self) -> &str {
        "event-log"
    }

    fn on_event(&mut self, event: &Event, _ctx: &ListenerContext) {
        if let Event::SettingsChanged(s) = event {
            if !s.logging.path.as_os_str().is_empty() {
                log::set_max_level(parse_level(&s.logging.level));
            }
        }
        if let Some((level, line)) = describe(event) {
            log::log!(level, "{line}");
        }
    }
}

/// Human-readable log line for an event, WITHOUT transcript text (Art. 8.1).
pub fn describe(event: &Event) -> Option<(Level, String)> {
    use Level::{Debug, Error, Info};
    Some(match event {
        Event::ModelsLoading => (Info, "models loading".into()),
        Event::ModelsSleeping => (Info, "stt model unloaded after idle time".into()),
        Event::ModelsWaking => (Info, "stt model waking".into()),
        Event::ModelsReady { engine, load_secs } => {
            (Info, format!("models ready: {engine} in {load_secs:.1} s"))
        }
        Event::ModelsFailed { error, files_missing } => {
            let what = if *files_missing { "model files missing" } else { "models failed to load" };
            (Error, format!("{what}: {error}"))
        }
        Event::Catalog(_) => return None,
        Event::Onboarding(st) => (Debug, format!("onboarding: {:?}", st.step)),
        Event::OnboardingFinished(_) => (Info, "onboarding finished".into()),
        Event::DownloadApproved(jobs) => (Info, format!("download approved: {} file(s)", jobs.len())),
        Event::DownloadProgress { .. } => return None,
        Event::DownloadCancelRequested => (Info, "download cancel requested".into()),
        Event::DownloadCancelled => (Info, "download cancelled".into()),
        Event::VerifyRequested { id, .. } => (Info, format!("verify requested: {id}")),
        Event::ModelVerified { id, files } => {
            let official = files.iter().filter(|(_, c)| *c == crate::core::types::FileCheck::Official).count();
            (Info, format!("verified {id}: {official}/{} files official", files.len()))
        }
        Event::DownloadFinished => (Info, "download finished".into()),
        Event::DownloadFailed(e) => (Error, format!("download failed: {e}")),
        Event::SettingsChanged(_) => (Info, "settings applied".into()),
        Event::Devices { names, active } => {
            let next = if active.name.is_empty() { "system default" } else { active.name.as_str() };
            (Info, format!("input devices: {}; next recording: {next} ({:?})", names.len(), active.source))
        }
        Event::HotkeyStatus(state) => match state {
            HotkeyState::Active => (Info, "hotkey: on".into()),
            HotkeyState::Off => (Info, "hotkey: off".into()),
            HotkeyState::Failed(e) => (Info, format!("hotkey: off ({e})")),
        },
        Event::SessionStarted(info) => (
            Info,
            format!("session started: {} @ {} Hz, {} ch", info.device_name, info.sample_rate, info.channels),
        ),
        Event::SpeechActive(on) => (Debug, format!("speech {}", if *on { "on" } else { "off" })),
        // 20 per second: too frequent for the log, and derived from audio.
        Event::AudioLevel(_) => return None,
        Event::PhraseReady { phrase: p, .. } => (
            Info,
            format!(
                "phrase: {} chars, audio {:.1} s, decode {:.2} s, rtf {:.3}",
                p.text.chars().count(),
                p.audio_secs,
                p.decode_secs,
                p.rtf()
            ),
        ),
        Event::SessionFinishing => (Info, "session finishing".into()),
        Event::SessionStopped { transcript } => {
            (Info, format!("session stopped: {} chars", transcript.chars().count()))
        }
        Event::TranscriptCleared => (Info, "transcript cleared".into()),
        Event::PipelineFinished { text } => (Info, format!("pipeline finished: {} chars", text.chars().count())),
        Event::ProcessingRequested { transcript, language, profile } => (
            Info,
            format!("llm processing requested: {} chars, language {language}, profile {profile}", transcript.chars().count()),
        ),
        Event::ProcessingStarted => (Info, "llm processing started".into()),
        Event::ProcessingFinished { text } => (Info, format!("llm processing finished: {} chars", text.chars().count())),
        Event::ProcessingFailed(e) => (Error, format!("llm processing failed: {e}")),
        Event::ProcessingCancelRequested => (Info, "llm processing cancel requested".into()),
        Event::ProcessingCancelled => (Info, "llm processing cancelled".into()),
        Event::CopyRequested { .. } => (Info, "copy requested".into()),
        Event::Copied => (Info, "copied to clipboard".into()),
        Event::Metrics(m) => (
            Debug,
            format!("cpu proc {:.0}% sys {:.0}% ram {:.0} MiB", m.process_cpu, m.system_cpu, m.process_mem_mib),
        ),
        Event::Error(e) => (Error, format!("error: {e}")),
    })
}

/// "YYYY-MM-DD HH:MM:SS" in UTC, without external crates.
fn timestamp_utc(t: SystemTime) -> String {
    let secs = t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Civil-from-days (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::types::Phrase;
    use std::time::Duration;

    const SECRET: &str = "my secret dictation";

    #[test]
    fn transcript_text_never_logged() {
        let p = Phrase { text: SECRET.into(), audio_secs: 2.0, decode_secs: 0.2, pause_before_secs: 0.0 };
        let events = [
            Event::PhraseReady { phrase: p, appended: String::new() },
            Event::SessionStopped { transcript: SECRET.into() },
            Event::CopyRequested { transcript: SECRET.into() },
            Event::PipelineFinished { text: SECRET.into() },
            Event::ProcessingRequested { transcript: SECRET.into(), language: "en".into(), profile: "for-human".into() },
            Event::ProcessingFinished { text: SECRET.into() },
        ];
        for e in &events {
            let (_, line) = describe(e).expect("logged");
            assert!(!line.contains("secret"), "leaked text: {line}");
        }
    }

    #[test]
    fn timestamp_format() {
        let t = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        assert_eq!(timestamp_utc(t), "2023-11-14 22:13:20");
        assert_eq!(timestamp_utc(UNIX_EPOCH), "1970-01-01 00:00:00");
    }

    #[test]
    fn levels() {
        assert_eq!(parse_level("DEBUG"), LevelFilter::Debug);
        assert_eq!(parse_level("whatever"), LevelFilter::Info);
    }
}
