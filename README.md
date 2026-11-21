# rustyfish

CPU-only offline speech-to-text desktop app. Parakeet TDT 0.6B v3 (int8) via sherpa-onnx,
Silero VAD for segmenting unlimited-length speech, egui UI.

## How it works

Microphone (cpal) → mono → resample to 16 kHz → Silero VAD cuts speech at pauses
(max 20 s per segment) → each segment is transcribed in a background thread →
text is appended to the window as you speak. Stop flushes the tail.

## Build (no network during build)

`sherpa-onnx-sys` normally downloads prebuilt native libraries in its build script.
To keep the build offline, put the static libs (`sherpa-onnx-v2.0.2-win-x64-static-MT-Release-lib`)
locally once and point the build at them:

```powershell
$env:SHERPA_ONNX_LIB_DIR = "<dir with the .lib files>"
cargo build --release
```

Without `SHERPA_ONNX_LIB_DIR` (or `SHERPA_ONNX_ARCHIVE_DIR`) the build will try to download.

## Run

```powershell
copy config.example.toml config.toml   # edit paths
.\target\release\rustyfish.exe          # or: rustyfish.exe --config <path>
```

If model or VAD files are missing, the window lists them with URLs and downloads them
only after you press **Download**. No other network access.

## Tests

`cargo test` covers code only (config, downmix, RTF, CPU normalization).
Recognition quality is not tested.
