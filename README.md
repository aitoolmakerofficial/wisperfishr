# WhisperFish R

<p align="center"><img src="assets/brand/whisperfish-r-readme.png" alt="WhisperFish R" width="256"></p>

WhisperFish R is a CPU-only offline speech-to-text desktop app. Parakeet TDT 0.6B v3 or Qwen3-ASR 0.6B (int8) via sherpa-onnx,
Silero VAD for segmenting unlimited-length speech, egui UI.

Architecture rules: `features/architecture-refactoring/README.md` in the spec repository
(the "constitution"). Short version below.

## Architecture

```text
src/
├── main.rs        composition root: creates providers, wires bus, listeners, controller, UI
├── core/          interfaces.rs (ALL interfaces), events.rs, bus.rs, types.rs, error.rs,
│                  catalog.rs (built-in models, models folder layout)
├── pipelines/
│   └── dictation/ DictationController (single entry for commands), session, stage threads
├── features/      providers only: capture/cpal, preprocess/sherpa_resampler, vad/silero,
│                  stt/parakeet, stt/qwen3, clipboard, sound_cues, logging, hotkey, metrics, models, settings
└── ui/            view_model.rs (state from events) + components/
```

- Window, hotkey (and later a widget) send `Command`s to `DictationController`.
- Pipeline: microphone → mono + 16 kHz → Silero VAD (cuts at pauses) → STT model of the current language → post-processing
  chain → `Event::PhraseReady`. Each heavy stage runs on its own thread.
- Reactions are bus listeners: auto-copy (once, after Stop), sound cues, file log, settings saver,
  hotkey binder, model downloader.
- Switching a provider is one line in `config.toml` (`provider = "..."`).

## Brand assets

`assets/brand/`: `whisperfish-r.ico` (executable icon, linked by `build.rs` with `rc.exe` from the
Windows SDK together with the WhisperFish R version information), `whisperfish-r-256.png` (window
icon), `whisperfish-r-mark.svg` (the in-app mark, recolored from the theme accent at runtime) and
`whisperfish-r-readme.png`. File, crate and executable names stay `rustyfish`.

## Build (no network during build)

`sherpa-onnx-sys` normally downloads prebuilt native libraries in its build script.
Point the build at a local copy instead:

```powershell
$env:SHERPA_ONNX_LIB_DIR = "<dir with the sherpa-onnx .lib files>"
cargo build --release
```

Without `SHERPA_ONNX_LIB_DIR` (or `SHERPA_ONNX_ARCHIVE_DIR`) the build will try to download.

## Run

```powershell
copy config.example.toml config.toml   # set [features.models] root
.\target\release\rustyfish.exe          # or: rustyfish.exe --config <path>
```

All models live in one models folder (`[features.models] root`) at fixed places
(`src/core/catalog.rs`). Settings → Models assigns a model to ru, en, de and el and shows the
catalog; **Install** lists the missing files with URLs and downloads them only after you press
**Download**. Qwen3-ASR is not downloaded by the app yet: unpack its sherpa-onnx package into
`stt/qwen3-asr/qwen3-asr-0.6b/sherpa-onnx-int8`. No other network access.

## Versioning

[Semantic Versioning](https://semver.org/). The single source is `version` in `Cargo.toml`;
`build.rs` embeds the build version shown in the window title, status bar and log:

| Build | Version |
|---|---|
| release commit (tag `vX.Y.Z`), clean tree | `0.2.0` |
| 3 commits after the release | `0.2.0+3.g1a2b3c4` |
| uncommitted changes | `.dirty` suffix, e.g. `0.2.0+3.g1a2b3c4.dirty` |

Release (clean tree, `SHERPA_ONNX_LIB_DIR` set): `.\scripts\release.ps1 -Bump patch|minor|major`.
It bumps `Cargo.toml`, turns "Unreleased" in `CHANGELOG.md` into the version, builds and tests,
commits `release: vX.Y.Z`, tags `vX.Y.Z`, rebuilds and copies `WhisperFish-R-X.Y.Z-win-x64.exe`
to `-OutDir` (default `target\dist`).

## Tests

`cargo test` covers code only: bus, pipeline on fake providers, view model, config v1→v2
migration, clipboard rules, log privacy. Recognition quality is not tested.

End-to-end with real models (ignored by default):

```powershell
$env:RUSTYFISH_E2E_MODELS_ROOT = "<models folder>"
$env:RUSTYFISH_E2E_MODEL = "qwen3"      # optional; default parakeet
$env:RUSTYFISH_E2E_WAV = "<models folder>\stt\parakeet\parakeet-tdt-0.6b-v3\sherpa-onnx-int8\test_wavs\en.wav"
cargo test -- --ignored e2e --nocapture
```
