#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Composition root (Art. 1.4): the only place that knows every part and wires them.

mod core;
mod features;
mod pipelines;
mod ui;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use eframe::egui;

use crate::core::bus::{CommandSender, EventBus};
use crate::core::error::CoreError;
use crate::core::events::Event;
use crate::core::types::Settings;
use crate::features::settings::{SettingsSaver, TomlProvider};
use crate::pipelines::dictation::{self, ProviderFactory};

type DynError = Box<dyn std::error::Error + Send + Sync>;

/// Config path: `--config <path>`, otherwise `config.toml` in the working directory.
fn config_path() -> PathBuf {
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--config" {
            if let Some(p) = args.next() {
                return PathBuf::from(p);
            }
        }
    }
    PathBuf::from("config.toml")
}

fn provider_factory() -> ProviderFactory {
    use crate::features::{capture, postprocess, preprocess, stt, vad};
    ProviderFactory {
        capture: Arc::new(|s: &Settings| capture::create(&s.capture)),
        resampler: Arc::new(preprocess::create),
        vad: Arc::new(vad::create),
        stt: Arc::new(stt::create),
        postprocess: Arc::new(|s: &Settings| postprocess::create_chain(&s.postprocess)),
        list_devices: Arc::new(capture::input_device_names),
    }
}

/// Build and connect everything. Runs once, inside eframe's creation callback, so the UI
/// subscribes to the bus before the controller publishes its first events.
fn wire(
    cc: &eframe::CreationContext<'_>,
    settings: Settings,
    store: TomlProvider,
    load_errors: Vec<CoreError>,
) -> Result<ui::RustyfishApp, DynError> {
    let bus = EventBus::new();
    let ctx = cc.egui_ctx.clone();
    let ui_events = bus.subscribe_with_waker(move || ui::request_repaint(&ctx));
    let (commands, command_rx) = CommandSender::channel();

    // Reactions (Art. 4.4).
    bus.spawn_listener(Box::new(features::logging::EventLogListener), commands.clone())?;
    bus.spawn_listener(Box::new(features::clipboard::AutoCopyListener::system()), commands.clone())?;
    bus.spawn_listener(Box::new(features::hotkey::HotkeyBinder::new()), commands.clone())?;
    bus.spawn_listener(Box::new(features::models::ModelDownloader), commands.clone())?;
    bus.spawn_listener(Box::new(SettingsSaver::new(store, settings.clone())), commands.clone())?;
    bus.spawn_listener(Box::new(features::sound_cues::SynthCueListener::new()), commands.clone())?;

    // Sources.
    features::metrics::spawn(bus.clone(), Duration::from_millis(500))?;
    dictation::spawn(settings, provider_factory(), bus.clone(), command_rx)?;

    for e in load_errors {
        bus.publish(Event::Error(e));
    }
    Ok(ui::RustyfishApp::new(&cc.egui_ctx, ui_events, commands))
}

fn main() -> eframe::Result {
    let store = TomlProvider::new(config_path());
    let mut load_errors = Vec::new();
    let mut settings = store.load().unwrap_or_else(|e| {
        load_errors.push(e);
        Settings::default()
    });
    load_errors.extend(store.load_theme(&mut settings));
    if let Err(e) = features::logging::init(&settings.logging) {
        load_errors.push(e);
    }
    log::info!("rustyfish {} starting", core::version::VERSION);

    let (size, min_size) = ui::window_sizes();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(format!("WhisperFish R {}", core::version::RELEASE))
        .with_inner_size(size)
        .with_min_inner_size(min_size);
    match eframe::icon_data::from_png_bytes(include_bytes!("../assets/brand/whisperfish-r-256.png")) {
        Ok(icon) => viewport = viewport.with_icon(icon),
        Err(e) => log::warn!("window icon: {e}"),
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        "rustyfish",
        options,
        Box::new(move |cc| Ok(Box::new(wire(cc, settings, store, load_errors)?))),
    )
}

/// End-to-end check with the real providers and a WAV file instead of the microphone.
/// Run: `cargo test -- --ignored e2e` with RUSTYFISH_E2E_MODELS_ROOT (the models folder),
/// RUSTYFISH_E2E_WAV and optionally RUSTYFISH_E2E_MODEL (catalog id, default parakeet) set.
#[cfg(test)]
mod e2e_tests {
    use std::sync::mpsc::Sender;
    use std::sync::Arc;
    use std::time::Duration;

    use crate::core::bus::{CommandSender, EventBus};
    use crate::core::error::CoreError;
    use crate::core::events::{Command, Event};
    use crate::core::interfaces::{CaptureMsg, CaptureProvider};
    use crate::core::types::{AudioFrame, CaptureInfo, Settings};

    struct WavCapture {
        samples: Vec<f32>,
        rate: u32,
        sink: Option<Sender<CaptureMsg>>,
    }

    impl CaptureProvider for WavCapture {
        fn start(&mut self, sink: Sender<CaptureMsg>) -> Result<CaptureInfo, CoreError> {
            let mut all = self.samples.clone();
            all.extend(std::iter::repeat_n(0.0, self.rate as usize)); // 1 s of silence
            for chunk in all.chunks(1600) {
                let frame = AudioFrame { samples: chunk.to_vec(), channels: 1, sample_rate: self.rate };
                let _ = sink.send(CaptureMsg::Frame(frame));
            }
            self.sink = Some(sink);
            Ok(CaptureInfo { device_name: "wav".into(), sample_rate: self.rate, channels: 1 })
        }
        fn stop(&mut self) {
            self.sink = None;
        }
    }

    #[test]
    #[ignore = "needs model files on disk"]
    fn e2e_real_models_transcribe_wav() {
        let env = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("set {k}"));
        let mut settings = Settings::default();
        settings.models.root = env("RUSTYFISH_E2E_MODELS_ROOT").into();
        if let Ok(model) = std::env::var("RUSTYFISH_E2E_MODEL") {
            let lang = settings.expected_language.clone();
            settings.models.languages.insert(lang, model);
        }
        let wave = sherpa_onnx::Wave::read(&env("RUSTYFISH_E2E_WAV")).expect("read wav");
        let (samples, rate) = (wave.samples().to_vec(), wave.sample_rate() as u32);

        let mut factory = super::provider_factory();
        factory.capture = Arc::new(move |_s: &Settings| {
            Ok(Box::new(WavCapture { samples: samples.clone(), rate, sink: None })
                as Box<dyn CaptureProvider>)
        });

        let bus = EventBus::new();
        let events = bus.subscribe();
        let (cmd, rx) = CommandSender::channel();
        crate::pipelines::dictation::spawn(settings, factory, bus, rx).unwrap();

        let next = || events.recv_timeout(Duration::from_secs(60)).expect("event timeout");
        loop {
            match next() {
                Event::ModelsReady { .. } => break,
                Event::ModelsFailed { error, .. } => panic!("models failed: {error}"),
                _ => {}
            }
        }
        cmd.send(Command::Start);
        std::thread::sleep(Duration::from_millis(500));
        cmd.send(Command::Stop);
        let transcript = loop {
            match next() {
                Event::SessionStopped { transcript } => break transcript,
                Event::Error(e) => panic!("error: {e}"),
                _ => {}
            }
        };
        println!("TRANSCRIPT: {transcript}");
        assert!(!transcript.trim().is_empty(), "empty transcript");
    }
}
