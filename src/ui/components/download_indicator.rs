//! Download indicator: progress bar with the file, done and total. Used in the main window
//! and on the onboarding screen.

use std::path::PathBuf;

use eframe::egui::{self, RichText, Sense, Stroke, StrokeKind};

use crate::core::events::Event;
use crate::core::types::DownloadStage;
use crate::ui::i18n::Strings;
use crate::ui::theme::UiTheme;
use crate::ui::widgets::button::{Button, Kind, Size};
use crate::ui::widgets::state::corner;

/// Latest download progress, from `DownloadApproved` / `DownloadProgress`.
#[derive(Debug, Clone, PartialEq)]
pub struct DownloadProgress {
    pub name: String,
    pub stage: DownloadStage,
    /// Destination of the current file; `None` before anything is known.
    pub dest: Option<PathBuf>,
    pub done: u64,
    pub total: Option<u64>,
}

impl Default for DownloadProgress {
    fn default() -> Self {
        Self { name: String::new(), stage: DownloadStage::Downloading, dest: None, done: 0, total: None }
    }
}

impl DownloadProgress {
    /// Progress from a download event; `None` for other events.
    pub fn from_event(event: &Event) -> Option<Self> {
        match event {
            Event::DownloadApproved(jobs) => Some(Self {
                name: jobs.first().and_then(|j| j.url.rsplit('/').next()).unwrap_or_default().to_owned(),
                stage: DownloadStage::Downloading,
                dest: jobs.first().map(|j| j.dest.clone()),
                done: 0,
                total: jobs.first().and_then(|j| j.bytes),
            }),
            Event::DownloadProgress { name, dest, stage, done, total } => {
                Some(Self { name: name.clone(), stage: *stage, dest: Some(dest.clone()), done: *done, total: *total })
            }
            _ => None,
        }
    }

    pub fn fraction(&self) -> Option<f32> {
        self.total.filter(|t| *t > 0).map(|t| (self.done as f64 / t as f64).clamp(0.0, 1.0) as f32)
    }

    /// `encoder.int8.onnx · 120.5 / 622.0 MiB · 19%`.
    pub fn line(&self) -> String {
        let mib = |b: u64| b as f64 / 1_048_576.0;
        match (self.total, self.fraction()) {
            (Some(t), Some(f)) => format!("{} · {:.1} / {:.1} MiB · {:.0}%", self.name, mib(self.done), mib(t), f * 100.0),
            _ if self.done > 0 => format!("{} · {:.1} MiB", self.name, mib(self.done)),
            _ => self.name.clone(),
        }
    }
}

pub fn stage_label(stage: DownloadStage, s: &Strings) -> &'static str {
    match stage {
        DownloadStage::Downloading => s.download_stage_downloading,
        DownloadStage::Verifying => s.download_stage_verifying,
        DownloadStage::Installing => s.download_stage_installing,
    }
}

/// Title with the stage, bar and progress line, `width` wide, and Cancel while downloading.
/// Returns true when Cancel was clicked.
pub fn show(ui: &mut egui::Ui, theme: &UiTheme, s: &Strings, title: &str, progress: &DownloadProgress, width: f32) -> bool {
    let (sp, g, t, p) = (&theme.spacing, &theme.geometry, &theme.typography, &theme.palette);
    let mut cancel = false;
    ui.vertical(|ui| {
        ui.set_width(width);
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).size(t.body).color(p.text).strong());
            ui.label(RichText::new(stage_label(progress.stage, s)).size(t.caption).color(p.muted));
            if progress.stage != DownloadStage::Verifying {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    cancel = Button::new(Kind::Ghost, s.cancel).size(Size::Small).show(ui, theme).clicked();
                });
            }
        });
        ui.add_space(sp.xs);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, sp.sm), Sense::hover());
        let painter = ui.painter();
        painter.rect(rect, corner(g.radius_small), p.desktop, Stroke::new(g.stroke, p.border), StrokeKind::Inside);
        let fraction = progress.fraction().unwrap_or(0.0);
        if fraction > 0.0 {
            let mut fill = rect;
            fill.set_width(rect.width() * fraction);
            painter.rect_filled(fill, corner(g.radius_small), p.accent);
        }
        ui.add_space(sp.xs);
        ui.label(RichText::new(progress.line()).size(t.caption).color(p.muted).monospace());
    });
    cancel
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::types::DownloadJob;

    #[test]
    fn progress_from_events() {
        let job = DownloadJob::file("https://x/encoder.onnx", PathBuf::from("m/encoder.onnx"));
        let p = DownloadProgress::from_event(&Event::DownloadApproved(vec![job])).unwrap();
        assert_eq!((p.name.as_str(), p.line().as_str()), ("encoder.onnx", "encoder.onnx"));
        let ev = Event::DownloadProgress { name: "a.onnx".into(), dest: "m/a.onnx".into(), stage: DownloadStage::Downloading, done: 1_048_576, total: Some(4_194_304) };
        let p = DownloadProgress::from_event(&ev).unwrap();
        assert_eq!(p.line(), "a.onnx · 1.0 / 4.0 MiB · 25%");
        let ev = Event::DownloadProgress { name: "a.onnx".into(), dest: "m/a.onnx".into(), stage: DownloadStage::Installing, done: 1_048_576, total: None };
        assert_eq!(DownloadProgress::from_event(&ev).unwrap().line(), "a.onnx · 1.0 MiB");
        assert!(DownloadProgress::from_event(&Event::DownloadFinished).is_none());
    }
}
