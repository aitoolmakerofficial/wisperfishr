# Changelog

All notable changes to rustyfish. Format: [Keep a Changelog](https://keepachangelog.com/),
versions: [Semantic Versioning](https://semver.org/). `scripts/release.ps1` turns
"Unreleased" into the new version section.

## [Unreleased]

## [2.1.0] - 2026-12-10

### Added
- Release notes ("Updates"): after an update the notes of every newer release with notes open once
  over the transcript, newest first, with a "Got it" button; an exclamation badge on the app mark
  of the header and the floating widget opens them (the widget badge restores the main window).
  "Got it" or starting a recording stores `last_seen_version` in `config.toml`; a first launch shows
  nothing. Settings → About → "All changes" shows the whole history. Notes live in
  `whats-new/<version>.<lang>.md` for every interface language and are built into the binary;
  `scripts/release.ps1` refuses a minor or major release without them.

### Changed
- GitHub Actions builds run only for `vX.Y.Z` tags (and by hand), not on every push.

## [2.0.0] - 2026-11-30

### Added
- GitHub Actions builds for Windows x64, Linux x64 and macOS arm64 on every push; a `vX.Y.Z`
  tag publishes a GitHub Release with the three archives. On Linux and macOS there are no global
  hotkeys yet.
- LLM processing of the whole transcript: with Settings → Post-processing → LLM processing on,
  the transcript is rewritten after Stop by the built-in profile
  "For a human" through an OpenAI-compatible server such as LM Studio. The answer is streamed,
  cleaned and checked to be in the expected language; only the processed text is shown and
  auto-copied, marked in the status. Reasoning is off by default; time limit 120 s.
  A refusal of the model ("I can't rewrite this message…") is not taken as the result: the
  transcript stays and an error is shown.
- Cancel hotkey (default `Ctrl+Shift+X`, Settings → Hotkeys): ends a recording without the last
  phrase or aborts LLM processing and closes the connection, so the server stops generating.
  Nothing is copied automatically after cancel or a processing error.
- `[features.llm]` section and `features.hotkey.cancel_binding` in `config.toml`.
- Settings → About: version, author, a link to the original repository and the license terms.
- `LICENSE`: free use and distribution, no sale, attribution welcome; Russian `README.ru.md`.

### Changed
- The status bar and Settings → About show only the release version (`v1.7.0`); the build
  suffix with the commit stays in the log.
- Auto-copy fires once when the pipeline finishes (after Stop, or after LLM processing when it
  is on) instead of on Stop.
- A new recording cannot start while LLM processing runs.
- The section list of the settings window scrolls in a short window.
- License changed from MIT OR Apache-2.0 to the WhisperFish R license (free distribution, no sale).

## [1.7.0] - 2026-11-25

### Added
- First-launch onboarding: when there is no `config.toml` next to the executable, a larger
  window walks through the interface language, models, how to use the app and a microphone check,
  then writes the config (with `created_with`) and turns into the main window.
- Model card in Settings → Models → catalog: developer, distribution, size, sources, licenses
  (Parakeet CC BY 4.0, sherpa-onnx Apache 2.0, ONNX Runtime MIT, Silero VAD MIT), the expected
  SHA-256 and a Verify button that checks every file against the version verified by the developers.
- Cancel for model downloads.
- The main window shows a download indicator while the model of the current speech language is
  downloading, and says so when no recognition model is installed for it.

### Changed
- Parakeet is downloaded only from the official k2-fsa/sherpa-onnx GitHub release archive and
  accepted only with the pinned SHA-256; it is unpacked safely and installed in one step. Silero
  VAD is checked by its SHA-256 too. Other model files still work, marked as not matching.
- File hashes are cached in `verified-models.toml` next to the config; model folders are not
  written to.
- `config.toml` is looked up next to the executable instead of the working directory.
- No "After each pause · during recording" label; the word and character counts sit lower.

## [1.6.0] - 2026-11-24

### Changed
- No "Transcript" title and status row above the transcript; hovering over Start/Stop recording
  shows the status and the microphone in use.
- No separator lines in the main window; the header, the recording row, the transcript and the
  bottom bar are separated by equal 16 pt gaps, the same as the window sides.

## [1.5.0] - 2026-11-23

### Added
- A faint golden koi carp engraving behind the transcript, in the new `illustration` theme color;
  Settings → General → Background illustration turns it off (`[ui] background_art`).

### Changed
- No separator line above the bottom bar and none between the transcript text and its counters.

## [1.4.1] - 2026-11-23

### Changed
- The release executable is named `WhisperFish-R-X.Y.Z-win-x64.exe`.

## [1.4.0] - 2026-11-23

### Changed
- The application is called WhisperFish R in the interface, the window title and the executable's
  version information; files, the executable and the config keep the name rustyfish.
- New mark: the WhisperFish R shield, an SVG recolored from the theme accent, in the header and
  the floating widget.

### Added
- Executable, window and taskbar icon.

## [1.3.0] - 2026-11-23

### Added
- Qwen3-ASR 0.6B (int8) recognition next to Parakeet TDT 0.6B v3.
- Settings → Models: one models folder, a model per language for ru, en, de and el
  (Languages and models), and the model catalog with installed state and Install.

### Changed
- `[features.models] root` and `[features.models.languages]` replace `[features.stt] provider`,
  `model_dir`, `[features.vad] model` and the download URLs; an older config takes the models
  folder from its Parakeet directory.
- Models are downloaded only from Settings → Models; the main window shows the status and a
  shortcut there instead of the download dialog.

## [1.2.2] - 2026-11-22

## [1.2.1] - 2026-11-22

## [1.2.0] - 2026-11-22

### Added
- Interface in German, Greek and Slovak (`[ui] language` = `de`, `el`, `sk`), next to Russian
  and English; switches in Settings → Language without restart.

### Changed
- Error messages in the window, the hotkey status and the log level names are shown in the
  interface language; the log stays in English. The core publishes typed errors
  (`CoreError` in `Event::Error`, `ModelsFailed`, `DownloadFailed`, `HotkeyStatus`) instead of
  English strings.

## [1.1.0] - 2026-11-22

## [1.0.0] - 2026-11-22

## [0.4.0] - 2026-11-22

## [0.3.0] - 2026-11-22

### Added
- Amber UI theme: warm dark surfaces, cream text, amber accent, applied through one egui
  style adapter (`ui/theme`).
- Optional `theme.toml` color overrides (`[ui] theme_file`, see `theme.example.toml`);
  invalid roles or colors are reported in the window and fall back to the default.
- Main screen after the amber prototype: header with model status, Record/Stop with a live
  level meter and timer, transcript block with per-phase empty states and counters, bottom
  bar with Copy/Clear, metrics, local engine and hotkey.
- Interface in Russian and English (`[ui] language`, default `ru`).

## [0.2.0] - 2026-11-22

### Changed
- Architecture refactor per the constitution: `core/` (all interfaces), feature providers,
  `pipelines/dictation` as the single command entry point, event bus with listeners,
  UI as view model + components.
- Auto-copy copies the whole transcript once after Stop, never per phrase.
- `config.toml` format v2 (one section per feature); v1 is migrated with a `.bak` backup.

### Added
- Build version embedded in the binary (window title, status bar, log); release script.
- Global start/stop hotkey (default Ctrl+Shift+Space), works while minimized.
- Clear-on-start toggle.
- Sound cues: tick after copying, double tone on errors.
- Technical file log (`rustyfish.log`), never containing transcript text or audio.

### Fixed
- Audio buffer xruns from the capture device no longer count as errors (no error sound
  after every phrase).

## [0.1.0] - 2026-11-21

### Added
- MVP: CPU-only offline speech-to-text with Parakeet TDT 0.6B v3 (int8) via sherpa-onnx,
  Silero VAD segmentation for unlimited-length dictation, egui window, model download after
  confirmation, CPU/RAM/RTF metrics, offline build via `SHERPA_ONNX_LIB_DIR`.
