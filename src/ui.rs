//! egui window. Sends `Command`s, renders state built from `Event`s.
//! TEMPORARY (plan step 3): one file, auto-copy still here. Split in steps 4–5.

use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use eframe::egui;

use crate::core::bus::CommandSender;
use crate::core::events::{Command, Event};
use crate::core::types::{rtf, CaptureInfo, DownloadJob, MetricsSnapshot, Settings};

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

enum DownloadUi {
    Hidden,
    Offer(Vec<DownloadJob>),
    Running(String),
}

enum SessionUi {
    Idle,
    Recording(CaptureInfo),
    Finishing,
}

pub struct RustyfishApp {
    events: Receiver<Event>,
    commands: CommandSender,

    settings: Option<Settings>,
    model: ModelState,
    download: DownloadUi,
    session: SessionUi,
    speech: bool,

    transcript: String,
    audio_secs: f32,
    decode_secs: f32,
    last_rtf: Option<f32>,

    devices: Vec<String>,
    hotkey_active: bool,
    hotkey_status: String,
    hotkey_edit: String,
    model_dir_edit: String,
    vad_edit: String,

    metrics: MetricsSnapshot,
    status: String,
    clipboard: Option<arboard::Clipboard>,
}

impl RustyfishApp {
    pub fn new(events: Receiver<Event>, commands: CommandSender) -> Self {
        Self {
            events,
            commands,
            settings: None,
            model: ModelState::NotLoaded,
            download: DownloadUi::Hidden,
            session: SessionUi::Idle,
            speech: false,
            transcript: String::new(),
            audio_secs: 0.0,
            decode_secs: 0.0,
            last_rtf: None,
            devices: Vec::new(),
            hotkey_active: false,
            hotkey_status: String::new(),
            hotkey_edit: String::new(),
            model_dir_edit: String::new(),
            vad_edit: String::new(),
            metrics: MetricsSnapshot::default(),
            status: String::new(),
            clipboard: None,
        }
    }

    fn send(&self, cmd: Command) {
        self.commands.send(cmd);
    }

    /// Change settings through the controller (Art. 7.2).
    fn apply(&self, change: impl FnOnce(&mut Settings)) {
        if let Some(s) = &self.settings {
            let mut s = s.clone();
            change(&mut s);
            self.send(Command::ApplySettings(s));
        }
    }

    fn recording(&self) -> bool {
        matches!(self.session, SessionUi::Recording(_))
    }

    fn busy(&self) -> bool {
        !matches!(self.session, SessionUi::Idle)
    }

    fn copy_to_clipboard(&mut self) -> Result<(), String> {
        if self.clipboard.is_none() {
            self.clipboard = Some(arboard::Clipboard::new().map_err(|e| e.to_string())?);
        }
        let Some(cb) = self.clipboard.as_mut() else {
            return Err("clipboard unavailable".into());
        };
        cb.set_text(self.transcript.clone()).map_err(|e| {
            self.clipboard = None;
            e.to_string()
        })
    }

    fn on_event(&mut self, ev: Event) {
        match ev {
            Event::ModelsLoading => self.model = ModelState::Loading,
            Event::ModelsReady { engine, load_secs } => {
                self.model = ModelState::Ready { engine, load_secs }
            }
            Event::ModelsFailed(e) => self.model = ModelState::Failed(e),
            Event::DownloadOffer(jobs) => self.download = DownloadUi::Offer(jobs),
            Event::DownloadApproved(_) => self.download = DownloadUi::Running("starting…".into()),
            Event::DownloadProgress { name, done, total } => {
                let mib = done as f64 / 1_048_576.0;
                self.download = DownloadUi::Running(match total {
                    Some(t) => format!("{name}: {mib:.1} / {:.1} MiB", t as f64 / 1_048_576.0),
                    None => format!("{name}: {mib:.1} MiB"),
                });
            }
            Event::DownloadFinished => {
                self.download = DownloadUi::Hidden;
                self.status = "download complete".into();
            }
            Event::DownloadFailed(e) => {
                self.download = DownloadUi::Hidden;
                self.model = ModelState::Failed(format!("download failed: {e}"));
            }
            Event::SettingsChanged(s) => {
                self.hotkey_edit = s.hotkey.binding.clone();
                self.model_dir_edit = s.stt.model_dir.display().to_string();
                self.vad_edit = s.vad.model.display().to_string();
                self.settings = Some(s);
            }
            Event::Devices(d) => self.devices = d,
            Event::HotkeyStatus { active, message } => {
                self.hotkey_active = active;
                self.hotkey_status = message;
            }
            Event::SessionStarted(info) => {
                self.status = format!("recording: {} @ {} Hz", info.device_name, info.sample_rate);
                self.session = SessionUi::Recording(info);
            }
            Event::SpeechActive(s) => self.speech = s,
            Event::PhraseReady(p) => {
                if !self.transcript.is_empty() {
                    self.transcript.push(' ');
                }
                self.transcript.push_str(&p.text);
                self.audio_secs += p.audio_secs;
                self.decode_secs += p.decode_secs;
                self.last_rtf = Some(p.rtf());
                let auto = self.settings.as_ref().is_some_and(|s| s.clipboard.auto_copy);
                if auto {
                    self.status = match self.copy_to_clipboard() {
                        Ok(()) => "phrase recognized, transcript copied to clipboard".into(),
                        Err(e) => format!("clipboard error: {e}"),
                    };
                }
            }
            Event::SessionFinishing => {
                self.session = SessionUi::Finishing;
                self.status = "finishing transcription…".into();
            }
            Event::SessionStopped { .. } => {
                self.session = SessionUi::Idle;
                self.speech = false;
                self.status = "done".into();
            }
            Event::TranscriptCleared => {
                self.transcript.clear();
                self.audio_secs = 0.0;
                self.decode_secs = 0.0;
                self.last_rtf = None;
            }
            Event::Metrics(m) => self.metrics = m,
            Event::Error(e) => self.status = e,
        }
    }

    fn download_dialog(&mut self, ctx: &egui::Context) {
        let DownloadUi::Offer(jobs) = &self.download else {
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
            Some(true) => self.send(Command::DownloadModels),
            Some(false) => self.download = DownloadUi::Hidden,
            None => {}
        }
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui) {
        let Some(settings) = self.settings.clone() else {
            ui.label("loading settings…");
            return;
        };
        let busy = self.busy();
        ui.horizontal(|ui| {
            ui.label("Expected language:");
            let current = LANGUAGES
                .iter()
                .find(|(c, _)| *c == settings.expected_language)
                .map_or(settings.expected_language.clone(), |(c, n)| format!("{n} ({c})"));
            let mut lang = settings.expected_language.clone();
            egui::ComboBox::from_id_salt("lang").selected_text(current).show_ui(ui, |ui| {
                for (code, name) in LANGUAGES {
                    ui.selectable_value(&mut lang, (*code).to_owned(), format!("{name} ({code})"));
                }
            });
            if lang != settings.expected_language {
                self.apply(|s| s.expected_language = lang);
            }
            ui.weak("(metadata only: the model detects language itself)");
        });

        ui.horizontal(|ui| {
            ui.label("Microphone:");
            let mut device = settings.capture.device.clone();
            let current = if device.is_empty() { "System default".to_owned() } else { device.clone() };
            ui.add_enabled_ui(!busy, |ui| {
                egui::ComboBox::from_id_salt("dev").selected_text(current).show_ui(ui, |ui| {
                    ui.selectable_value(&mut device, String::new(), "System default");
                    for d in &self.devices {
                        ui.selectable_value(&mut device, d.clone(), d);
                    }
                });
            });
            if device != settings.capture.device {
                self.apply(|s| s.capture.device = device);
            }
            if ui.add_enabled(!busy, egui::Button::new("⟳")).clicked() {
                self.send(Command::RefreshDevices);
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
                let binding = self.hotkey_edit.trim().to_owned();
                self.apply(|s| s.hotkey.binding = binding);
            }
            let color = if self.hotkey_active { egui::Color32::LIGHT_GREEN } else { egui::Color32::GRAY };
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
                || matches!(self.download, DownloadUi::Running(_));
            if ui.add_enabled(!busy && !loading, egui::Button::new("Load")).clicked() {
                let model_dir = PathBuf::from(self.model_dir_edit.trim());
                let vad = PathBuf::from(self.vad_edit.trim());
                if model_dir == settings.stt.model_dir && vad == settings.vad.model {
                    self.send(Command::ReloadModels);
                } else {
                    self.apply(|s| {
                        s.stt.model_dir = model_dir;
                        s.vad.model = vad;
                    });
                }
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
        if let DownloadUi::Running(line) = &self.download {
            ui.label(format!("Downloading: {line}"));
        }
        let m = &self.metrics;
        ui.horizontal_wrapped(|ui| {
            ui.label(format!(
                "CPU (process): {:.0}%   CPU (system): {:.0}%   RAM: {:.0} MiB",
                m.process_cpu, m.system_cpu, m.process_mem_mib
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
    /// Runs before every frame and also while the window is minimized (Art. 5.6).
    fn logic(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(ev) = self.events.try_recv() {
            self.on_event(ev);
        }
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
                        self.send(Command::Stop);
                    }
                    let (color, label) = if self.speech {
                        (egui::Color32::LIGHT_GREEN, "● speech")
                    } else {
                        (egui::Color32::GRAY, "● listening")
                    };
                    let device = match &self.session {
                        SessionUi::Recording(info) => {
                            format!("{} @ {} Hz", info.device_name, info.sample_rate)
                        }
                        _ => String::new(),
                    };
                    ui.colored_label(color, label).on_hover_text(device);
                } else if ui
                    .add_enabled(ready && !self.busy(), egui::Button::new("⏺ Record"))
                    .clicked()
                {
                    self.send(Command::Start);
                }
                if matches!(self.session, SessionUi::Finishing) {
                    ui.spinner();
                }
                ui.separator();
                if ui.add_enabled(!self.transcript.is_empty(), egui::Button::new("Copy")).clicked() {
                    self.status = match self.copy_to_clipboard() {
                        Ok(()) => "copied to clipboard".into(),
                        Err(e) => format!("clipboard error: {e}"),
                    };
                }
                if let Some(s) = self.settings.clone() {
                    let mut auto = s.clipboard.auto_copy;
                    if ui
                        .toggle_value(&mut auto, "Auto-copy")
                        .on_hover_text("Copy the transcript to the clipboard automatically.")
                        .changed()
                    {
                        self.apply(|s| s.clipboard.auto_copy = auto);
                    }
                }
                if ui.add_enabled(!self.busy(), egui::Button::new("Clear")).clicked() {
                    self.send(Command::Clear);
                }
                if let Some(s) = self.settings.clone() {
                    let mut clear = s.ui.clear_on_start;
                    if ui
                        .toggle_value(&mut clear, "Clear on start")
                        .on_hover_text("Clear the transcript when a new recording starts.")
                        .changed()
                    {
                        self.apply(|s| s.ui.clear_on_start = clear);
                    }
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
