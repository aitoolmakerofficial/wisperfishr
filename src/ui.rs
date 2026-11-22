//! egui window: record / stop, live transcript, language, model path, metrics.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui;

use crate::core::interfaces::CaptureProvider;
use crate::core::types::{rtf, DownloadJob, MetricsSnapshot, Settings};
use crate::features::capture;
use crate::features::hotkey;
use crate::features::metrics::SysinfoProvider;
use crate::features::models::{self, Progress};
use crate::features::settings::TomlProvider;
use crate::pipeline::{self, Command, Event, Worker};

const LANGUAGES: &[(&str, &str)] = &[
    ("en", "English"),
    ("de", "German"),
    ("es", "Spanish"),
    ("fr", "French"),
    ("el", "Greek"),
    ("sk", "Slovak"),
    ("ru", "Russian"),
];

enum ModelState {
    NotLoaded,
    Loading,
    Ready { engine: String, load_secs: f32 },
    Failed(String),
}

enum DownloadState {
    Idle,
    /// Waiting for the user to confirm.
    Asking(Vec<DownloadJob>),
    Running { rx: Receiver<Progress>, line: String },
}

pub struct RustyfishApp {
    cfg: Settings,
    store: TomlProvider,
    worker: Worker,
    model: ModelState,
    download: DownloadState,

    capture: Option<Box<dyn CaptureProvider>>,
    /// Stop pressed; waiting for the worker to transcribe the tail.
    finishing: bool,
    speech: bool,

    transcript: String,
    audio_secs: f32,
    decode_secs: f32,
    last_rtf: Option<f32>,

    devices: Vec<String>,
    model_dir_edit: String,
    vad_edit: String,

    monitor: SysinfoProvider,
    snapshot: MetricsSnapshot,
    last_sample: Instant,

    status: String,

    ctx: egui::Context,
    hotkey_tx: Sender<()>,
    hotkey_rx: Receiver<()>,
    hotkey_reg: Option<hotkey::Registration>,
    hotkey_edit: String,
    hotkey_status: String,
    clipboard: Option<arboard::Clipboard>,
}

impl RustyfishApp {
    pub fn new(cc: &eframe::CreationContext<'_>, cfg: Settings, store: TomlProvider) -> Self {
        let ctx = cc.egui_ctx.clone();
        let worker = pipeline::spawn(move || ctx.request_repaint());
        let (hotkey_tx, hotkey_rx) = mpsc::channel();
        let mut app = Self {
            ctx: cc.egui_ctx.clone(),
            hotkey_tx,
            hotkey_rx,
            hotkey_reg: None,
            hotkey_edit: cfg.hotkey.binding.clone(),
            hotkey_status: String::new(),
            clipboard: None,
            model_dir_edit: cfg.stt.model_dir.display().to_string(),
            vad_edit: cfg.vad.model.display().to_string(),
            cfg,
            store,
            worker,
            model: ModelState::NotLoaded,
            download: DownloadState::Idle,
            capture: None,
            finishing: false,
            speech: false,
            transcript: String::new(),
            audio_secs: 0.0,
            decode_secs: 0.0,
            last_rtf: None,
            devices: capture::input_device_names(),
            monitor: SysinfoProvider::new(),
            snapshot: MetricsSnapshot::default(),
            last_sample: Instant::now(),
            status: String::new(),
        };
        app.apply_hotkey();
        app.load_or_ask();
        app
    }

    /// (Re)register the global hotkey from `cfg.hotkey`.
    fn apply_hotkey(&mut self) {
        self.hotkey_reg = None; // unregister the old one first
        let ctx = self.ctx.clone();
        let tx = self.hotkey_tx.clone();
        match hotkey::bind(&self.cfg.hotkey.binding, move || {
            let _ = tx.send(());
            ctx.request_repaint();
        }) {
            Ok(Some(reg)) => {
                self.hotkey_reg = Some(reg);
                self.hotkey_status = "active".into();
            }
            Ok(None) => self.hotkey_status = "off".into(),
            Err(e) => self.hotkey_status = e,
        }
    }

    fn toggle_recording(&mut self) {
        if self.recording() {
            self.stop();
        } else if matches!(self.model, ModelState::Ready { .. }) && !self.finishing {
            self.start();
        }
    }

    fn clear_transcript(&mut self) {
        self.transcript.clear();
        self.audio_secs = 0.0;
        self.decode_secs = 0.0;
        self.last_rtf = None;
    }

    fn load_or_ask(&mut self) {
        let jobs = self.cfg.missing_downloads();
        if jobs.is_empty() {
            self.model = ModelState::Loading;
            let _ = self.worker.commands.send(Command::Load(self.cfg.clone()));
        } else {
            self.model = ModelState::NotLoaded;
            self.download = DownloadState::Asking(jobs);
        }
    }

    fn save_cfg(&mut self) {
        if let Err(e) = self.store.save(&self.cfg) {
            self.status = format!("could not save config: {e}");
        }
    }

    fn recording(&self) -> bool {
        self.capture.is_some()
    }

    fn start(&mut self) {
        if self.cfg.ui.clear_on_start {
            self.clear_transcript();
        }
        let (tx, rx) = mpsc::channel();
        let started = capture::create(&self.cfg.capture).and_then(|mut cap| {
            let info = cap.start(tx)?;
            Ok((cap, info))
        });
        match started {
            Ok((cap, info)) => {
                let _ = self.worker.commands.send(Command::Start { audio: rx });
                self.status = format!("recording: {} @ {} Hz", info.device_name, info.sample_rate);
                self.capture = Some(cap);
            }
            Err(e) => self.status = e.to_string(),
        }
    }

    fn stop(&mut self) {
        // Dropping the stream stops capture; worker drains and flushes.
        self.capture = None;
        self.finishing = true;
        let _ = self.worker.commands.send(Command::Stop);
        self.status = "finishing transcription…".into();
    }

    fn copy_to_clipboard(&mut self) -> std::result::Result<(), String> {
        if self.clipboard.is_none() {
            self.clipboard = Some(arboard::Clipboard::new().map_err(|e| e.to_string())?);
        }
        let cb = self.clipboard.as_mut().expect("clipboard initialized above");
        cb.set_text(self.transcript.clone()).map_err(|e| {
            // Drop a broken handle so the next attempt reopens it.
            self.clipboard = None;
            e.to_string()
        })
    }

    fn poll_worker(&mut self) {
        while let Ok(ev) = self.worker.events.try_recv() {
            match ev {
                Event::Loading => self.model = ModelState::Loading,
                Event::Loaded { engine, load_secs } => {
                    self.model = ModelState::Ready { engine, load_secs }
                }
                Event::LoadFailed(e) => self.model = ModelState::Failed(e),
                Event::Speech(s) => self.speech = s,
                Event::Segment(seg) => {
                    if !self.transcript.is_empty() {
                        self.transcript.push(' ');
                    }
                    self.transcript.push_str(&seg.text);
                    self.audio_secs += seg.audio_secs;
                    self.decode_secs += seg.decode_secs;
                    self.last_rtf = Some(seg.rtf());
                    if self.cfg.clipboard.auto_copy {
                        self.status = match self.copy_to_clipboard() {
                            Ok(()) => "phrase recognized, transcript copied to clipboard".into(),
                            Err(e) => format!("clipboard error: {e}"),
                        };
                    }
                }
                Event::SessionDone => {
                    self.finishing = false;
                    self.speech = false;
                    self.status = "done".into();
                }
                Event::Error(e) => self.status = e,
            }
        }
    }

    fn poll_download(&mut self) {
        let DownloadState::Running { rx, line } = &mut self.download else {
            return;
        };
        let mut finished = None;
        while let Ok(p) = rx.try_recv() {
            match p {
                Progress::File { name, done, total } => {
                    let mib = done as f64 / 1048576.0;
                    *line = match total {
                        Some(t) => format!("{name}: {mib:.1} / {:.1} MiB", t as f64 / 1048576.0),
                        None => format!("{name}: {mib:.1} MiB"),
                    };
                }
                Progress::Finished => finished = Some(Ok(())),
                Progress::Failed(e) => finished = Some(Err(e)),
            }
        }
        match finished {
            Some(Ok(())) => {
                self.download = DownloadState::Idle;
                self.status = "download complete".into();
                self.load_or_ask();
            }
            Some(Err(e)) => {
                self.download = DownloadState::Idle;
                self.model = ModelState::Failed(e);
            }
            None => {}
        }
    }

    fn sample_metrics(&mut self) {
        if self.last_sample.elapsed() >= Duration::from_millis(500) {
            self.snapshot = self.monitor.sample();
            self.last_sample = Instant::now();
        }
    }

    fn download_dialog(&mut self, ctx: &egui::Context) {
        let DownloadState::Asking(jobs) = &self.download else {
            return;
        };
        let mut decision = None;
        egui::Window::new("Model files missing")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label("These files are not on disk. Download them now?");
                ui.label("This is the only time rustyfish uses the network.");
                ui.add_space(6.0);
                for job in jobs {
                    ui.monospace(format!("{}\n  ← {}", job.dest.display(), job.url));
                }
                ui.add_space(6.0);
                ui.label("Or cancel and set existing paths below.");
                ui.horizontal(|ui| {
                    if ui.button("Download").clicked() {
                        decision = Some(true);
                    }
                    if ui.button("Cancel").clicked() {
                        decision = Some(false);
                    }
                });
            });
        match decision {
            Some(true) => {
                let jobs = match std::mem::replace(&mut self.download, DownloadState::Idle) {
                    DownloadState::Asking(j) => j,
                    _ => unreachable!(),
                };
                let (tx, rx) = mpsc::channel();
                let ctx = ctx.clone();
                models::spawn(jobs, tx, move || ctx.request_repaint());
                self.download = DownloadState::Running {
                    rx,
                    line: "starting…".into(),
                };
            }
            Some(false) => {
                self.download = DownloadState::Idle;
                self.model = ModelState::Failed("model files missing; set paths and press Load".into());
            }
            None => {}
        }
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui) {
        let busy = self.recording() || self.finishing;
        ui.horizontal(|ui| {
            ui.label("Expected language:");
            let current = LANGUAGES
                .iter()
                .find(|(c, _)| *c == self.cfg.expected_language)
                .map_or(self.cfg.expected_language.clone(), |(c, n)| format!("{n} ({c})"));
            let mut changed = false;
            egui::ComboBox::from_id_salt("lang")
                .selected_text(current)
                .show_ui(ui, |ui| {
                    for (code, name) in LANGUAGES {
                        changed |= ui
                            .selectable_value(
                                &mut self.cfg.expected_language,
                                (*code).to_owned(),
                                format!("{name} ({code})"),
                            )
                            .changed();
                    }
                });
            if changed {
                self.save_cfg();
            }
            ui.weak("(metadata only: the model detects language itself)");
        });

        ui.horizontal(|ui| {
            ui.label("Microphone:");
            let current = if self.cfg.capture.device.is_empty() {
                "System default".to_owned()
            } else {
                self.cfg.capture.device.clone()
            };
            let mut changed = false;
            ui.add_enabled_ui(!busy, |ui| {
                egui::ComboBox::from_id_salt("dev")
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        changed |= ui
                            .selectable_value(&mut self.cfg.capture.device, String::new(), "System default")
                            .changed();
                        for d in &self.devices {
                            changed |= ui
                                .selectable_value(&mut self.cfg.capture.device, d.clone(), d)
                                .changed();
                        }
                    });
            });
            if changed {
                self.save_cfg();
            }
            if ui.add_enabled(!busy, egui::Button::new("⟳")).clicked() {
                self.devices = capture::input_device_names();
            }
        });

        ui.horizontal(|ui| {
            ui.label("Start/stop hotkey:");
            ui.add(
                egui::TextEdit::singleline(&mut self.hotkey_edit)
                    .hint_text("e.g. Ctrl+Shift+Space, F9; empty = off")
                    .desired_width(180.0),
            );
            if ui.button("Apply").clicked() {
                self.cfg.hotkey.binding = self.hotkey_edit.trim().to_owned();
                self.save_cfg();
                self.apply_hotkey();
            }
            let color = if self.hotkey_reg.is_some() {
                egui::Color32::LIGHT_GREEN
            } else {
                egui::Color32::GRAY
            };
            ui.colored_label(color, &self.hotkey_status);
        });

        ui.horizontal(|ui| {
            ui.label("Model dir:");
            ui.add_enabled(!busy, egui::TextEdit::singleline(&mut self.model_dir_edit).desired_width(420.0));
        });
        ui.horizontal(|ui| {
            ui.label("VAD model:");
            ui.add_enabled(!busy, egui::TextEdit::singleline(&mut self.vad_edit).desired_width(420.0));
            let loading = matches!(self.model, ModelState::Loading)
                || matches!(self.download, DownloadState::Running { .. });
            if ui.add_enabled(!busy && !loading, egui::Button::new("Load")).clicked() {
                self.cfg.stt.model_dir = PathBuf::from(self.model_dir_edit.trim());
                self.cfg.vad.model = PathBuf::from(self.vad_edit.trim());
                self.save_cfg();
                self.load_or_ask();
            }
        });
    }

    fn status_ui(&self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            match &self.model {
                ModelState::NotLoaded => ui.label("Model: not loaded"),
                ModelState::Loading => ui.label("Model: loading…"),
                ModelState::Ready { engine, load_secs } => {
                    ui.label(format!("Model: {engine} (loaded in {load_secs:.1} s)"))
                }
                ModelState::Failed(e) => ui.colored_label(egui::Color32::LIGHT_RED, format!("Model: {e}")),
            };
        });
        if let DownloadState::Running { line, .. } = &self.download {
            ui.label(format!("Downloading: {line}"));
        }
        let s = &self.snapshot;
        ui.horizontal_wrapped(|ui| {
            ui.label(format!(
                "CPU (process): {:.0}%   CPU (system): {:.0}%   RAM: {:.0} MiB",
                s.process_cpu, s.system_cpu, s.process_mem_mib
            ))
            .on_hover_text("CPU is % of all logical cores (0–100%).");
        });
        ui.horizontal_wrapped(|ui| {
            let total = rtf(self.decode_secs, self.audio_secs);
            ui.label(format!(
                "Speech transcribed: {:.1} s   RTF total: {}   RTF last: {}",
                self.audio_secs,
                if self.audio_secs > 0.0 { format!("{total:.3}") } else { "—".into() },
                self.last_rtf.map_or("—".into(), |r| format!("{r:.3}")),
            ))
            .on_hover_text("RTF = decode time / audio duration; below 1 is faster than real time.");
        });
        if !self.status.is_empty() {
            ui.weak(&self.status);
        }
    }
}

impl eframe::App for RustyfishApp {
    /// Runs before every frame and also while the window is minimized,
    /// so the hotkey and auto-copy work in the background.
    fn logic(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_worker();
        let mut presses = 0;
        while self.hotkey_rx.try_recv().is_ok() {
            presses += 1;
        }
        if presses % 2 == 1 {
            self.toggle_recording();
        }
        self.poll_download();
        self.sample_metrics();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.download_dialog(&ctx);

        egui::Panel::top("controls").show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let ready = matches!(self.model, ModelState::Ready { .. });
                if self.recording() {
                    if ui.button("⏹ Stop").clicked() {
                        self.stop();
                    }
                    let (color, label) = if self.speech {
                        (egui::Color32::LIGHT_GREEN, "● speech")
                    } else {
                        (egui::Color32::GRAY, "● listening")
                    };
                    ui.colored_label(color, label);
                } else if ui
                    .add_enabled(ready && !self.finishing, egui::Button::new("⏺ Record"))
                    .clicked()
                {
                    self.start();
                }
                if self.finishing {
                    ui.spinner();
                }
                ui.separator();
                if ui
                    .add_enabled(!self.transcript.is_empty(), egui::Button::new("Copy"))
                    .clicked()
                {
                    self.status = match self.copy_to_clipboard() {
                        Ok(()) => "copied to clipboard".into(),
                        Err(e) => format!("clipboard error: {e}"),
                    };
                }
                if ui
                    .toggle_value(&mut self.cfg.clipboard.auto_copy, "Auto-copy")
                    .on_hover_text("Copy the transcript to the clipboard as soon as each phrase is recognized.")
                    .changed()
                {
                    self.save_cfg();
                }
                if ui
                    .add_enabled(!self.recording() && !self.finishing, egui::Button::new("Clear"))
                    .clicked()
                {
                    self.clear_transcript();
                }
                if ui
                    .toggle_value(&mut self.cfg.ui.clear_on_start, "Clear on start")
                    .on_hover_text("Clear the transcript when a new recording starts.")
                    .changed()
                {
                    self.save_cfg();
                }
            });
            ui.add_space(4.0);
            self.settings_ui(ui);
            ui.add_space(4.0);
        });

        egui::Panel::bottom("status").show(ui, |ui| {
            ui.add_space(4.0);
            self.status_ui(ui);
            ui.add_space(4.0);
        });

        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical()
                .stick_to_bottom(true)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut self.transcript)
                            .hint_text("Transcript appears here while you speak.")
                            .desired_width(f32::INFINITY)
                            .desired_rows(12),
                    );
                });
        });

        // Keep metrics and indicators fresh.
        ui.ctx().request_repaint_after(Duration::from_millis(500));
    }
}
