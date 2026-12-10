//! Number field: typed by hand (applied on Enter or focus loss) or stepped with up/down arrows;
//! the value is clamped to its range. No slider.

use eframe::egui::{self, Margin, Sense, Stroke, StrokeKind};

use super::icons::{self, Icon};
use super::state::corner;
use crate::ui::theme::UiTheme;

pub struct Spec {
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub decimals: usize,
}

impl Spec {
    fn clamp(&self, v: f64) -> f64 {
        let k = 10f64.powi(self.decimals as i32);
        ((v.clamp(self.min, self.max) * k).round() / k).clamp(self.min, self.max)
    }

    fn format(&self, v: f64) -> String {
        format!("{v:.*}", self.decimals)
    }

    fn parse(&self, text: &str) -> Option<f64> {
        text.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite())
    }
}

/// Returns true when `value` changed.
pub fn show(ui: &mut egui::Ui, theme: &UiTheme, id_salt: &str, value: &mut f64, spec: &Spec, width: f32) -> bool {
    let (s, g, p) = (&theme.spacing, &theme.geometry, &theme.palette);
    let before = *value;
    let id = ui.make_persistent_id(id_salt);
    let arrows = g.control_small * 0.75;
    let pad = |v: f32| v.round().clamp(0.0, i8::MAX as f32) as i8;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = s.xs;
        let mut text: String = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| spec.format(*value));
        let field = ui.add(
            egui::TextEdit::singleline(&mut text)
                .id(id)
                .align(egui::Align2::LEFT_CENTER)
                .margin(Margin::symmetric(pad(s.md), pad(s.xs)))
                .min_size(egui::vec2(width - arrows - s.xs, g.control_default))
                .desired_width(width - arrows - s.xs),
        );
        if field.has_focus() {
            ui.data_mut(|d| d.insert_temp(id, text.clone()));
        } else {
            if field.lost_focus() {
                if let Some(v) = spec.parse(&text) {
                    *value = spec.clamp(v);
                }
            }
            ui.data_mut(|d| d.remove::<String>(id));
        }

        let enabled = ui.is_enabled();
        let (rect, _) = ui.allocate_exact_size(egui::vec2(arrows, g.control_default), Sense::hover());
        let halves = [
            (egui::Rect::from_min_max(rect.min, egui::pos2(rect.max.x, rect.center().y)), Icon::ChevronUp, spec.step),
            (egui::Rect::from_min_max(egui::pos2(rect.min.x, rect.center().y), rect.max), Icon::ChevronDown, -spec.step),
        ];
        ui.painter().rect(rect, corner(g.radius_control), p.surface_raised, Stroke::new(g.stroke, p.border), StrokeKind::Inside);
        for (i, (half, icon, delta)) in halves.into_iter().enumerate() {
            let r = ui.interact(half, id.with(i), if enabled { Sense::click() } else { Sense::hover() });
            if enabled && r.hovered() {
                ui.painter().rect_filled(half.shrink(g.stroke), corner(g.radius_small), p.surface_hover);
            }
            let color = if enabled { p.muted } else { p.faint };
            let side = g.icon * 0.75;
            icons::paint(ui.painter(), egui::Rect::from_center_size(half.center(), egui::vec2(side, side)), icon, color, g.icon_stroke);
            if r.clicked() {
                *value = spec.clamp(*value + delta);
                ui.data_mut(|d| d.remove::<String>(id));
            }
        }
    });
    *value != before
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_rounds_and_accepts_a_comma() {
        let spec = Spec { min: 0.5, max: 10.0, step: 0.5, decimals: 1 };
        assert_eq!(spec.parse("1,5").map(|v| spec.clamp(v)), Some(1.5));
        assert_eq!(spec.clamp(0.1), 0.5);
        assert_eq!(spec.clamp(42.0), 10.0);
        assert_eq!(spec.clamp(1.26), 1.3);
        assert_eq!(spec.parse("abc"), None);
        assert_eq!(spec.format(2.0), "2.0");
    }
}
