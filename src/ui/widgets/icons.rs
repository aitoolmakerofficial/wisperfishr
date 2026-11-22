//! Vector icons drawn with the egui painter (decision Q4: no icon crate, no downloads).
//!
//! Each icon is designed on a 16×16 grid and scaled to the target rectangle.

use std::f32::consts::{PI, TAU};

use eframe::egui::{pos2, Color32, Painter, Pos2, Rect, Shape, Stroke};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Logo,
    Mic,
    Stop,
    Copy,
    Trash,
    Gear,
    Close,
    ChevronDown,
    Refresh,
    Wave,
    Check,
    Alert,
    Info,
    Keyboard,
    Sliders,
    Language,
    Chip,
    /// Favorite off (outline).
    Star,
    /// Favorite on (filled).
    StarFilled,
    /// The floating widget: a small pill window.
    Widget,
    /// The STT model is unloaded: a crescent moon with a "z".
    Sleep,
}

impl Icon {
    #[cfg(test)]
    pub const ALL: [Icon; 21] = [
        Icon::Logo,
        Icon::Mic,
        Icon::Stop,
        Icon::Copy,
        Icon::Trash,
        Icon::Gear,
        Icon::Close,
        Icon::ChevronDown,
        Icon::Refresh,
        Icon::Wave,
        Icon::Check,
        Icon::Alert,
        Icon::Info,
        Icon::Keyboard,
        Icon::Sliders,
        Icon::Language,
        Icon::Chip,
        Icon::Star,
        Icon::StarFilled,
        Icon::Widget,
        Icon::Sleep,
    ];
}

/// Paints `icon` into the square centered in `rect`.
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32, stroke_width: f32) {
    let side = rect.width().min(rect.height());
    let grid = Grid { origin: rect.center() - eframe::egui::vec2(side, side) / 2.0, unit: side / 16.0 };
    for shape in shapes(&grid, icon, color, stroke_width) {
        painter.add(shape);
    }
}

/// Maps 16×16 design coordinates into the target square.
struct Grid {
    origin: Pos2,
    unit: f32,
}

impl Grid {
    fn p(&self, x: f32, y: f32) -> Pos2 {
        self.origin + eframe::egui::vec2(x, y) * self.unit
    }

    fn r(&self, r: f32) -> f32 {
        r * self.unit
    }

    fn pts(&self, xy: &[(f32, f32)]) -> Vec<Pos2> {
        xy.iter().map(|&(x, y)| self.p(x, y)).collect()
    }

    /// Points on a circular arc (angles in radians, 0 = +x, clockwise on screen).
    fn arc(&self, cx: f32, cy: f32, r: f32, from: f32, to: f32) -> Vec<Pos2> {
        let steps = 24;
        (0..=steps)
            .map(|i| {
                let a = from + (to - from) * i as f32 / steps as f32;
                self.p(cx + r * a.cos(), cy + r * a.sin())
            })
            .collect()
    }
}

/// Shapes of one icon; separate from painting so tests can check every icon.
fn shapes(g: &Grid, icon: Icon, color: Color32, width: f32) -> Vec<Shape> {
    let s = Stroke::new(width, color);
    let line = |xy: &[(f32, f32)]| Shape::line(g.pts(xy), s);
    let closed = |xy: &[(f32, f32)]| Shape::closed_line(g.pts(xy), s);
    let dot = |x: f32, y: f32, r: f32| Shape::circle_filled(g.p(x, y), g.r(r), color);
    let ring = |x: f32, y: f32, r: f32| Shape::circle_stroke(g.p(x, y), g.r(r), s);

    match icon {
        Icon::Logo => {
            // Hexagon with a small fish inside.
            let hex: Vec<(f32, f32)> = (0..6)
                .map(|i| {
                    let a = -PI / 2.0 + i as f32 * TAU / 6.0;
                    (8.0 + 7.0 * a.cos(), 8.0 + 7.0 * a.sin())
                })
                .collect();
            let mut body = g.arc(7.5, 10.5, 4.2, -PI * 0.83, -PI * 0.17);
            body.extend(g.arc(7.5, 5.5, 4.2, PI * 0.17, PI * 0.83));
            vec![
                closed(&hex),
                Shape::closed_line(body, s),
                closed(&[(11.0, 8.0), (13.0, 6.3), (13.0, 9.7)]),
                dot(5.6, 7.6, 0.7),
            ]
        }
        Icon::Mic => {
            let cup = g.arc(8.0, 7.5, 4.5, 0.0, PI);
            vec![
                Shape::rect_stroke(
                    Rect::from_min_max(g.p(5.75, 1.5), g.p(10.25, 10.0)),
                    g.r(2.25),
                    s,
                    eframe::egui::StrokeKind::Middle,
                ),
                Shape::line(cup, s),
                line(&[(8.0, 12.0), (8.0, 14.5)]),
                line(&[(5.5, 14.5), (10.5, 14.5)]),
            ]
        }
        Icon::Stop => vec![Shape::rect_filled(
            Rect::from_min_max(g.p(4.0, 4.0), g.p(12.0, 12.0)),
            g.r(1.5),
            color,
        )],
        Icon::Copy => vec![
            line(&[(5.0, 4.5), (5.0, 2.0), (14.0, 2.0), (14.0, 11.0), (11.5, 11.0)]),
            Shape::rect_stroke(
                Rect::from_min_max(g.p(2.0, 5.0), g.p(11.0, 14.0)),
                g.r(1.5),
                s,
                eframe::egui::StrokeKind::Middle,
            ),
        ],
        Icon::Trash => vec![
            line(&[(2.5, 4.0), (13.5, 4.0)]),
            line(&[(6.0, 4.0), (6.0, 2.0), (10.0, 2.0), (10.0, 4.0)]),
            line(&[(3.75, 4.0), (4.75, 14.0), (11.25, 14.0), (12.25, 4.0)]),
            line(&[(6.75, 7.0), (6.75, 11.0)]),
            line(&[(9.25, 7.0), (9.25, 11.0)]),
        ],
        Icon::Gear => {
            let mut v = vec![ring(8.0, 8.0, 2.2), ring(8.0, 8.0, 4.8)];
            for i in 0..8 {
                let a = i as f32 * TAU / 8.0;
                v.push(line(&[
                    (8.0 + 4.8 * a.cos(), 8.0 + 4.8 * a.sin()),
                    (8.0 + 6.8 * a.cos(), 8.0 + 6.8 * a.sin()),
                ]));
            }
            v
        }
        Icon::Close => vec![line(&[(4.0, 4.0), (12.0, 12.0)]), line(&[(12.0, 4.0), (4.0, 12.0)])],
        Icon::ChevronDown => vec![line(&[(4.0, 6.0), (8.0, 10.0), (12.0, 6.0)])],
        Icon::Refresh => {
            let from = -PI / 3.0;
            let to = from + TAU * 0.82;
            let end = (8.0 + 5.5 * to.cos(), 8.0 + 5.5 * to.sin());
            vec![
                Shape::line(g.arc(8.0, 8.0, 5.5, from, to), s),
                line(&[(end.0 - 2.6, end.1 - 0.4), end, (end.0 - 0.2, end.1 - 2.8)]),
            ]
        }
        Icon::Wave => [(2.5, 2.0), (5.25, 4.5), (8.0, 6.5), (10.75, 4.0), (13.5, 2.5)]
            .iter()
            .map(|&(x, half)| line(&[(x, 8.0 - half), (x, 8.0 + half)]))
            .collect(),
        Icon::Star => vec![closed(&star_points())],
        Icon::Widget => vec![
            Shape::rect_stroke(
                Rect::from_min_max(g.p(1.5, 4.5), g.p(14.5, 11.5)),
                g.r(3.5),
                s,
                eframe::egui::StrokeKind::Middle,
            ),
            dot(4.8, 8.0, 1.2),
            line(&[(7.5, 8.0), (11.5, 8.0)]),
        ],
        Icon::StarFilled => {
            // A star is concave: fill the inner pentagon and the five convex tips, then outline.
            let pts = star_points();
            let inner: Vec<Pos2> = pts.iter().skip(1).step_by(2).map(|&(x, y)| g.p(x, y)).collect();
            let mut v = vec![Shape::convex_polygon(inner, color, Stroke::NONE)];
            for i in (0..pts.len()).step_by(2) {
                let prev = pts[(i + pts.len() - 1) % pts.len()];
                let tip = g.pts(&[prev, pts[i], pts[i + 1]]);
                v.push(Shape::convex_polygon(tip, color, Stroke::NONE));
            }
            v.push(closed(&pts));
            v
        }
        Icon::Sleep => {
            // Outer circle (6.5, 9.5) r 5.5 cut by (9, 7) r 4; they meet at -91.5° and 1.5°.
            let mut moon = g.arc(6.5, 9.5, 5.5, 1.5_f32.to_radians(), 268.5_f32.to_radians());
            moon.extend(g.arc(9.0, 7.0, 4.0, 228.5_f32.to_radians(), 41.5_f32.to_radians()));
            vec![Shape::closed_line(moon, s), line(&[(11.0, 1.5), (14.5, 1.5), (11.0, 5.0), (14.5, 5.0)])]
        }
        Icon::Check => vec![line(&[(3.0, 8.5), (6.5, 12.0), (13.0, 4.5)])],
        Icon::Alert => vec![ring(8.0, 8.0, 6.5), line(&[(8.0, 4.5), (8.0, 9.0)]), dot(8.0, 11.5, 0.9)],
        Icon::Info => vec![ring(8.0, 8.0, 6.5), line(&[(8.0, 7.5), (8.0, 11.5)]), dot(8.0, 5.0, 0.9)],
        Icon::Keyboard => {
            let mut v = vec![
                Shape::rect_stroke(
                    Rect::from_min_max(g.p(1.5, 4.0), g.p(14.5, 12.5)),
                    g.r(1.5),
                    s,
                    eframe::egui::StrokeKind::Middle,
                ),
                line(&[(5.0, 10.0), (11.0, 10.0)]),
            ];
            v.extend([4.0, 6.67, 9.33, 12.0].iter().map(|&x| dot(x, 6.75, 0.7)));
            v
        }
        Icon::Sliders => {
            let mut v = Vec::new();
            for (y, knob) in [(4.0, 10.5), (8.0, 5.5), (12.0, 9.0)] {
                v.push(line(&[(2.0, y), (14.0, y)]));
                v.push(dot(knob, y, 1.8));
            }
            v
        }
        Icon::Language => vec![
            ring(8.0, 8.0, 6.5),
            line(&[(1.5, 8.0), (14.5, 8.0)]),
            Shape::line(g.arc(8.0, 8.0, 6.5, -PI / 2.0, PI / 2.0).iter().map(|p| squeeze(g, *p)).collect(), s),
            Shape::line(g.arc(8.0, 8.0, 6.5, PI / 2.0, PI * 1.5).iter().map(|p| squeeze(g, *p)).collect(), s),
        ],
        Icon::Chip => {
            let mut v = vec![
                Shape::rect_stroke(
                    Rect::from_min_max(g.p(4.0, 4.0), g.p(12.0, 12.0)),
                    g.r(1.0),
                    s,
                    eframe::egui::StrokeKind::Middle,
                ),
                Shape::rect_filled(Rect::from_min_max(g.p(6.5, 6.5), g.p(9.5, 9.5)), 0.0, color),
            ];
            for c in [6.0, 8.0, 10.0] {
                v.push(line(&[(c, 1.5), (c, 4.0)]));
                v.push(line(&[(c, 12.0), (c, 14.5)]));
                v.push(line(&[(1.5, c), (4.0, c)]));
                v.push(line(&[(12.0, c), (14.5, c)]));
            }
            v
        }
    }
}

/// Five-pointed star in design coordinates: outer and inner points alternating, tip up.
fn star_points() -> Vec<(f32, f32)> {
    (0..10)
        .map(|i| {
            let r = if i % 2 == 0 { 6.8 } else { 2.9 };
            let a = -PI / 2.0 + i as f32 * TAU / 10.0;
            (8.0 + r * a.cos(), 8.6 + r * a.sin())
        })
        .collect()
}

/// Narrows a circle point horizontally around the center: a globe meridian.
fn squeeze(g: &Grid, p: Pos2) -> Pos2 {
    let center = g.p(8.0, 8.0);
    pos2(center.x + (p.x - center.x) * 0.45, p.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_stays_inside_its_square() {
        let rect = Rect::from_min_size(pos2(100.0, 50.0), eframe::egui::vec2(16.0, 16.0));
        let grid = Grid { origin: rect.min, unit: 1.0 };
        for icon in Icon::ALL {
            let shapes = shapes(&grid, icon, Color32::WHITE, 1.5);
            assert!(!shapes.is_empty(), "{icon:?}");
            for shape in shapes {
                let bounds = shape.visual_bounding_rect();
                assert!(rect.expand(1.0).contains_rect(bounds), "{icon:?} {bounds:?}");
            }
        }
    }
}
