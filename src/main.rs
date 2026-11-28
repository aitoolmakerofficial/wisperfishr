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
use crate::core::onboarding::OnboardingSender;
use crate::core::types::Settings;
use crate::features::models::{FsModelStore, Records};
use crate::features::settings::{SettingsSaver, TomlProvider};
use crate::pipelines::dictation::{self, ProviderFactory};
use crate::pipelines::onboarding::{self, OnboardingFactory, OnboardingStart};

type DynError = Box<dyn std::error::Error + Send + Sync>;

/// Folder of the executable; the working directory when unknown.
fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
}

/// Config path: `--config <path>`, otherwise `config.toml` next to the executable.
fn config_path() -> PathBuf {
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--config" {
            if let Some(p) = args.next() {
                return PathBuf::from(p);
            }
        }
    }
    exe_dir().join("config.toml")
}

fn provider_factory(models: FsModelStore) -> ProviderFactory {
    use crate::features::{capture, postprocess, preprocess, stt, vad};
    ProviderFactory {
        capture: Arc::new(|s: &Settings| capture::create(&s.capture)),
        resampler: Arc::new(preprocess::create),
        vad: Arc::new(vad::create),
        stt: Arc::new(stt::create),
        postprocess: Arc::new(|s: &Settings| postprocess::create_chain(&s.postprocess)),
        list_devices: Arc::new(capture::input_device_names),
        models: Arc::new(models),
    }
}

fn onboarding_factory(store: FsModelStore) -> OnboardingFactory {
    use crate::features::{capture, preprocess};
    OnboardingFactory {
        capture: Arc::new(|s: &Settings| capture::create(&s.capture)),
        resampler: Arc::new(preprocess::create),
        list_devices: Arc::new(capture::input_device_names),
        models: Arc::new(store),
    }
}

/// Build and connect everything. Runs once, inside eframe's creation callback, so the UI
/// subscribes to the bus before the controller publishes its first events.
/// On first launch the onboarding runs first; the dictation pipeline starts with its settings.
fn wire(
    cc: &eframe::CreationContext<'_>,
    settings: Settings,
    store: TomlProvider,
    load_errors: Vec<CoreError>,
    first_launch: bool,
    records: Arc<Records>,
) -> Result<ui::RootApp, DynError> {
    let model_store = FsModelStore::new(records.clone());
    let bus = EventBus::new();
    let ctx = cc.egui_ctx.clone();
    let ui_events = bus.subscribe_with_waker(move || ui::request_repaint(&ctx));
    let (commands, command_rx) = CommandSender::channel();

    // Reactions (Art. 4.4).
    bus.spawn_listener(Box::new(features::logging::EventLogListener), commands.clone())?;
    bus.spawn_listener(Box::new(features::clipboard::AutoCopyListener::system()), commands.clone())?;
    bus.spawn_listener(Box::new(features::hotkey::HotkeyBinder::new()), commands.clone())?;
    let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
    bus.spawn_listener(Box::new(features::models::ModelDownloader::new(cancel.clone(), records)), commands.clone())?;
    bus.spawn_listener(Box::new(features::models::ModelVerifier::new(model_store.clone())), commands.clone())?;
    bus.spawn_listener(Box::new(features::models::DownloadCancelListener::new(cancel)), commands.clone())?;
    let saved = (!first_launch).then(|| settings.clone());
    bus.spawn_listener(Box::new(SettingsSaver::new(store, saved)), commands.clone())?;
    bus.spawn_listener(Box::new(features::sound_cues::SynthCueListener::new()), commands.clone())?;
    let processing_cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let processor = features::transcript_processing::TranscriptProcessor::new(&settings.llm, processing_cancel.clone());
    bus.spawn_listener(Box::new(processor), commands.clone())?;
    let cancel_listener = features::transcript_processing::ProcessingCancelListener::new(processing_cancel);
    bus.spawn_listener(Box::new(cancel_listener), commands.clone())?;

    // Sources.
    features::metrics::spawn(bus.clone(), Duration::from_millis(500))?;
    if !first_launch {
        dictation::spawn(settings, provider_factory(model_store), bus.clone(), command_rx)?;
        for e in load_errors {
            bus.publish(Event::Error(e));
        }
        return Ok(ui::RootApp::main(&cc.egui_ctx, ui_events, commands));
    }

    let finished = bus.subscribe();
    let dictation_bus = bus.clone();
    let dictation_store = model_store.clone();
    std::thread::Builder::new().name("onboarding-handover".into()).spawn(move || {
        let settings = finished.iter().find_map(|ev| match ev {
            Event::OnboardingFinished(s) => Some(s),
            _ => None,
        });
        if let Some(s) = settings {
            if let Err(e) = dictation::spawn(s, provider_factory(dictation_store), dictation_bus.clone(), command_rx) {
                dictation_bus.publish(Event::Error(e.into()));
            }
        }
    })?;
    let (onboarding_tx, onboarding_rx) = OnboardingSender::channel();
    let start = OnboardingStart {
        system_language: features::locale::system_language(),
        default_root: exe_dir().join("models"),
        version: core::version::RELEASE.to_owned(),
    };
    onboarding::spawn(start, onboarding_factory(model_store), bus.clone(), onboarding_rx)?;
    for e in load_errors {
        bus.publish(Event::Error(e));
    }
    Ok(ui::RootApp::onboarding(&cc.egui_ctx, ui_events, commands, onboarding_tx))
}

fn main() -> eframe::Result {
    let path = config_path();
    let records = Arc::new(Records::new(path.with_file_name(features::models::RECORDS_FILE)));
    let first_launch = !path.exists();
    let store = TomlProvider::new(path);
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
        Box::new(move |cc| Ok(Box::new(wire(cc, settings, store, load_errors, first_launch, records)?))),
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

        let records = std::env::temp_dir().join("rustyfish-e2e-verified-models.toml");
        let store = crate::features::models::FsModelStore::new(Arc::new(crate::features::models::Records::new(records)));
        let mut factory = super::provider_factory(store);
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
