# WhisperFish R

<p align="center"><img src="assets/brand/whisperfish-r-readme.png" alt="WhisperFish R" width="256"></p>

<p align="center"><b>English</b> · <a href="README.ru.md">Русский</a></p>

WhisperFish R is an offline speech-to-text desktop app for Windows. It runs on the CPU, with no
GPU and no cloud: your audio never leaves the computer. You dictate, it writes, and the text is
copied to the clipboard.

Author: [aitoolmakerofficial](https://github.com/aitoolmakerofficial) ·
Repository: <https://github.com/aitoolmakerofficial/wisperfishr>

## Features

- **Offline recognition.** NVIDIA Parakeet TDT 0.6B v3 (INT8) or Qwen3-ASR 0.6B through
  [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx), with
  [Silero VAD](https://github.com/snakers4/silero-vad) cutting the speech at pauses, so a
  recording can be as long as you like.
- **Speech languages:** Russian, English, German, Greek, Spanish, Hungarian, Slovak. Each
  language can use its own model.
- **Interface languages:** Russian, English, German, Greek, Slovak.
- **Global hotkeys:** start/stop recording (`Ctrl+Alt+Space` by default) and cancel
  (`Ctrl+Shift+X`), even while the window is minimized.
- **Auto-copy** of the whole transcript after Stop, with an optional sound cue.
- **Floating widget:** a small always-on-top window with recording controls and a level meter.
- **First-launch onboarding:** interface language, models, a short how-to and a microphone check.
- **Verified model install:** models are downloaded only after you confirm, only from the
  official sherpa-onnx release, and accepted only if their SHA-256 matches.
- **LLM processing (optional, off by default):** after Stop, the whole transcript can be
  rewritten by a local OpenAI-compatible server (LM Studio, Ollama, llama-server).
- **Privacy:** the log never contains audio or transcript text.

## Requirements

- Windows 10/11 x64 (main platform), Linux x64 or macOS on Apple Silicon.
- A modern CPU and about 1 GB of free RAM for the Parakeet model.
- About 700 MB of disk space for the models.

## Getting started

1. Download the archive for your system from the
   [releases page](https://github.com/aitoolmakerofficial/wisperfishr/releases)
   (`win-x64.zip`, `linux-x64.tar.gz` or `macos-arm64.tar.gz`), unpack it into its own folder
   and start `whisperfish_vX.Y.Z`, or build it yourself (see below).
2. Start it. On the first launch the onboarding asks for the interface language and the models
   folder, offers to download the recognition model and checks your microphone. It then writes
   `config.toml` next to the executable.
3. Press **Start recording** or the hotkey, speak, press **Stop recording**. The text is already in the clipboard.

All settings are in the **Settings** window; `config.example.toml` documents every option of
`config.toml`. Colors can be overridden with `theme.toml` (see `theme.example.toml`).

### Models

All models live in one models folder at fixed places (`src/core/catalog.rs`).
**Settings → Models** assigns a model to each speech language and shows the catalog; a model
card lists its sources, licenses and expected SHA-256 and has a **Verify** button.
Qwen3-ASR is not downloaded by the app yet: unpack its sherpa-onnx package into
`<models folder>/stt/qwen3-asr/qwen3-asr-0.6b/sherpa-onnx-int8`.

### LLM processing

**Settings → Post-processing → LLM processing.** Start any OpenAI-compatible server on your
computer (LM Studio uses `http://127.0.0.1:1234` by default) and turn the switch on. After Stop
the transcript is rewritten by the built-in "For a human" profile, and only the processed text
is copied. The cancel hotkey aborts processing.

### Linux and macOS

The Linux and macOS builds are new and less tested than Windows. Not available there yet:
the global hotkeys (use the buttons and the widget), detection of the system language and of free
disk space. The macOS build is not signed: after unpacking run
`xattr -dr com.apple.quarantine <folder>`, start `whisperfish_vX.Y.Z` from Terminal and allow microphone
access when asked.

## Build from source

GitHub Actions (`.github/workflows/build.yml`) builds Windows, Linux and macOS only when a
`vX.Y.Z` tag is pushed, and publishes a GitHub Release with the three archives. Commits to
`master` build nothing. To build a branch without a release, start the workflow by hand
(Actions → Build → Run workflow); the archives are attached to that run.

Locally: Rust 1.85+. On Windows the MSVC toolchain (Windows SDK for the icon resources); on Linux
`pkg-config` and the ALSA, xkbcommon and xcb development packages (see the workflow).

`sherpa-onnx-sys` normally downloads prebuilt native libraries in its build script. To build
without network access, point it at a local copy of the static `/MT` libraries:

```powershell
$env:SHERPA_ONNX_LIB_DIR = "<dir with the sherpa-onnx .lib files>"
cargo build --release
.\target\release\rustyfish.exe          # or: rustyfish.exe --config <path>
```

Without `SHERPA_ONNX_LIB_DIR` (or `SHERPA_ONNX_ARCHIVE_DIR`) the build tries to download them.
File, crate and executable names stay `rustyfish`.

### Architecture

```text
src/
├── main.rs        composition root: creates providers, wires bus, listeners, controllers, UI
├── core/          interfaces, events, bus, types, errors, model catalog, version, about
├── pipelines/     dictation and onboarding controllers (single entry for commands), stage threads
├── features/      providers only: capture, preprocess, vad, stt, clipboard, sound cues, logging,
│                  hotkey, metrics, models, settings, transcript processing
└── ui/            view model (state from events), components, widgets, theme, i18n
```

- The window, hotkeys and the widget send `Command`s to `DictationController`.
- Pipeline: microphone → mono 16 kHz → Silero VAD (cuts at pauses) → STT model of the current
  language → `Event::PhraseReady` → optional LLM processing of the whole transcript. Each heavy
  stage runs on its own thread.
- Reactions are bus listeners: auto-copy, sound cues, file log, settings saver, hotkey binder,
  model downloader.

### Tests

`cargo test` covers code only: bus, pipeline on fake providers, view model, config migration,
clipboard rules, log privacy, settings layout. Recognition quality is not tested.

End-to-end with real models (ignored by default):

```powershell
$env:RUSTYFISH_E2E_MODELS_ROOT = "<models folder>"
$env:RUSTYFISH_E2E_MODEL = "qwen3"      # optional; default parakeet
$env:RUSTYFISH_E2E_WAV = "<models folder>\stt\parakeet\parakeet-tdt-0.6b-v3\sherpa-onnx-int8\test_wavs\en.wav"
cargo test -- --ignored e2e --nocapture
```

### Versioning and releases

[Semantic Versioning](https://semver.org/); the single source is `version` in `Cargo.toml`.
The window title, status bar and Settings → About show the release version (`1.7.0`); the log
also records the build from `build.rs` (`1.7.0+3.g1a2b3c4` after a release, `.dirty` suffix for
uncommitted changes).
Changes are listed in [CHANGELOG.md](CHANGELOG.md).

Release (clean tree, `SHERPA_ONNX_LIB_DIR` set): `.\scripts\release.ps1 -Bump patch|minor|major`.

## License

WhisperFish R is **free**: you may use it and distribute it, modified or not, but only free of
charge. **Selling it is prohibited**, including charging for copies, downloads or installation,
or bundling it into a paid product or service. Crediting the author with a link to this
repository is welcome. See [LICENSE](LICENSE).

Speech models and libraries keep their own licenses: Parakeet TDT 0.6B v3 — CC BY 4.0
(NVIDIA), sherpa-onnx — Apache 2.0, ONNX Runtime — MIT, Silero VAD — MIT.

© 2026 [aitoolmakerofficial](https://github.com/aitoolmakerofficial)
