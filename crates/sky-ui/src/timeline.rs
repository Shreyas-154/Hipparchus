// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The night timeline (DESIGN.md section 4.1), bottom left of the sky: the
//! night from sunset to sunrise in its twilight tones, the Moon's hours
//! above the horizon, the selected object's altitude over a dashed
//! horizon, and an index at the displayed time. Dragging along it scrubs
//! the time, snapping to rise, transit and set within 6 pixels.

use crate::theme::{PANEL_CHAMFER, Role, palette, size};
use crate::widgets;
use egui::{Align2, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};

/// The plate's height, logical pixels.
pub const TIMELINE_HEIGHT: f32 = 104.0;
const MIN_WIDTH: f32 = 480.0;
const MAX_WIDTH: f32 = 900.0;
const INSET: f32 = 12.0;
/// The index snaps to a mark this close, pixels.
const SNAP: f32 = 6.0;
/// The altitude band runs from this many degrees below the horizon to 90.
const BELOW: f64 = 10.0;

/// How dark the sky is, by twilight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shade {
    Day,
    Civil,
    Nautical,
    Astronomical,
    Night,
}

/// What the timeline shows, worked out by the app.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TimelineView {
    /// The span shown, Julian dates: sunset to sunrise.
    pub start: f64,
    pub end: f64,
    /// The sky's darkness through the span, in order.
    pub shades: Vec<(f64, f64, Shade)>,
    /// When the Moon is up, and what to say of it on hover.
    pub moon: Vec<(f64, f64)>,
    pub moon_label: String,
    /// The selected object's altitude (degrees) through the span, and its
    /// name.
    pub curve: Vec<(f64, f64)>,
    pub curve_label: String,
    /// Times the index snaps to, with what they are: "Rises 21:18".
    pub marks: Vec<(f64, String)>,
    /// Whole hours on the local clock, with their labels.
    pub hours: Vec<(f64, String)>,
    /// What each end says: "Sunset 15:50", "Sunrise 07:57".
    pub left: String,
    pub right: String,
    /// The displayed time, and its label.
    pub now: f64,
    pub now_label: String,
}

/// Draws the timeline; `right_gap` is kept clear at the right (for the
/// object nameplate) and `lift` below it (for the time bar). Returns the
/// time chosen by clicking or dragging.
pub fn night_timeline(ui: &mut Ui, view: &TimelineView, right_gap: f32, lift: f32) -> Option<f64> {
    let p = palette();
    let sky = ui.available_rect_before_wrap();
    let width = (sky.width() - 2.0 * INSET - right_gap).clamp(MIN_WIDTH, MAX_WIDTH);
    let plate = Rect::from_min_size(
        pos2(sky.left() + INSET, sky.bottom() - INSET - TIMELINE_HEIGHT - lift),
        vec2(width, TIMELINE_HEIGHT),
    );
    let span = (view.end - view.start).max(1e-6);
    let inner = plate.shrink2(vec2(14.0, 8.0));
    let band = Rect::from_min_max(pos2(inner.left(), inner.top() + 18.0), pos2(inner.right(), inner.bottom() - 16.0));
    let x_of = |jd: f64| band.left() + ((jd - view.start) / span) as f32 * band.width();
    let y_of = |alt: f64| band.bottom() - ((alt + BELOW) / (90.0 + BELOW)).clamp(0.0, 1.0) as f32 * band.height();
    let mut chosen = None;

    egui::Area::new(egui::Id::unique("night timeline"))
        .fixed_pos(plate.min)
        .order(egui::Order::Middle)
        .fade_in(false)
        .show(ui.ctx(), |ui| {
            let (_, response) = ui.allocate_exact_size(plate.size(), Sense::click_and_drag());
            let painter = ui.painter();
            painter.add(widgets::plate(plate, PANEL_CHAMFER, p.surface, p.rule));

            // The night's tones, darkest in the middle.
            for &(a, b, shade) in &view.shades {
                let tone = match shade {
                    Shade::Day => 0.6,
                    Shade::Civil => 0.45,
                    Shade::Nautical => 0.28,
                    Shade::Astronomical => 0.14,
                    Shade::Night => 0.0,
                };
                let r = Rect::from_x_y_ranges(x_of(a.max(view.start))..=x_of(b.min(view.end)), band.y_range());
                painter.rect_filled(r, 0.0, widgets::tint(p.surface_inset, p.scale, tone));
            }
            // The horizon, dashed.
            let horizon = y_of(0.0);
            painter.extend(Shape::dashed_line(
                &[pos2(band.left(), horizon), pos2(band.right(), horizon)],
                Stroke::new(1.0, p.scale),
                4.0,
                3.0,
            ));
            // The Moon's hours, a bar along the top.
            for &(a, b) in &view.moon {
                let r = Rect::from_x_y_ranges(x_of(a)..=x_of(b), band.top() + 1.0..=band.top() + 4.0);
                painter.rect_filled(r, 1.0, p.text_dim);
            }
            // Whole hours along the foot.
            let mut last = f32::NEG_INFINITY;
            for (jd, label) in &view.hours {
                let x = x_of(*jd);
                painter.line_segment([pos2(x, band.bottom()), pos2(x, band.bottom() + 3.0)], Stroke::new(1.0, p.scale));
                if x - last >= 30.0 && x > band.left() + 8.0 && x < band.right() - 8.0 {
                    painter.text(
                        pos2(x, band.bottom() + 4.0),
                        Align2::CENTER_TOP,
                        label,
                        Role::Data.font(size::XS),
                        p.text_dim,
                    );
                    last = x;
                }
            }
            // The selected object's altitude, and its marks.
            if view.curve.len() > 1 {
                let points: Vec<Pos2> = view.curve.iter().map(|&(t, alt)| pos2(x_of(t), y_of(alt))).collect();
                painter.add(Shape::line(points, Stroke::new(1.5, p.select)));
                for (jd, _) in &view.marks {
                    let x = x_of(*jd);
                    painter.circle_filled(pos2(x, y_of(curve_at(&view.curve, *jd))), 2.5, p.select);
                }
            }
            // The index at the displayed time.
            let now_x = (view.start..=view.end).contains(&view.now).then(|| x_of(view.now));
            if let Some(x) = now_x {
                painter.line_segment([pos2(x, band.top() - 2.0), pos2(x, band.bottom())], Stroke::new(1.5, p.now));
            }
            // The labels along the top: the ends, and the time at the index.
            let font = Role::Ui.font(size::XS);
            let top = inner.top() + 7.0;
            let now_text = painter.layout_no_wrap(view.now_label.clone(), Role::Data.font(size::SM), p.now);
            let now_rect = now_x.map(|x| {
                let half = now_text.size().x / 2.0;
                let cx = x.clamp(inner.left() + half, inner.right() - half);
                Rect::from_center_size(pos2(cx, top), now_text.size())
            });
            for (text, align, x) in
                [(&view.left, Align2::LEFT_CENTER, inner.left()), (&view.right, Align2::RIGHT_CENTER, inner.right())]
            {
                let galley = painter.layout_no_wrap(text.clone(), font.clone(), p.text_dim);
                let r = align.anchor_size(pos2(x, top), galley.size());
                if now_rect.is_none_or(|n| !n.expand(6.0).intersects(r)) {
                    painter.galley(r.min, galley, p.text_dim);
                }
            }
            if let Some(r) = now_rect {
                painter.galley(r.min, now_text, p.now);
            }
            if !view.curve_label.is_empty() && now_x.is_none() {
                painter.text(pos2(inner.center().x, top), Align2::CENTER_CENTER, &view.curve_label, font, p.select);
            }

            // Hovering the Moon's bar names it; clicking or dragging moves
            // the time.
            if let Some(pointer) = response.hover_pos() {
                let on_moon = (band.top()..=band.top() + 8.0).contains(&pointer.y)
                    && view.moon.iter().any(|&(a, b)| (x_of(a)..=x_of(b)).contains(&pointer.x));
                if on_moon && !view.moon_label.is_empty() {
                    response.clone().on_hover_text(&view.moon_label);
                }
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
            if (response.dragged() || response.clicked())
                && let Some(pointer) = response.interact_pointer_pos()
            {
                let x = pointer.x.clamp(band.left(), band.right());
                let snapped = view.marks.iter().map(|(t, _)| (*t, x_of(*t))).find(|(_, mx)| (mx - x).abs() <= SNAP);
                chosen = Some(
                    snapped.map_or_else(|| view.start + f64::from((x - band.left()) / band.width()) * span, |(t, _)| t),
                );
            }
        });
    chosen
}

/// The curve's altitude at `jd`, between its samples.
fn curve_at(curve: &[(f64, f64)], jd: f64) -> f64 {
    let i = curve.partition_point(|(t, _)| *t < jd).clamp(1, curve.len().saturating_sub(1).max(1));
    let ((t0, a0), (t1, a1)) = (curve[i - 1], curve[i.min(curve.len() - 1)]);
    if t1 > t0 { a0 + (a1 - a0) * (jd - t0) / (t1 - t0) } else { a0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> TimelineView {
        let start = 2_461_386.66;
        TimelineView {
            start,
            end: start + 0.67,
            shades: vec![
                (start, start + 0.03, Shade::Civil),
                (start + 0.03, start + 0.06, Shade::Nautical),
                (start + 0.06, start + 0.61, Shade::Night),
            ],
            moon: vec![(start, start + 0.12)],
            moon_label: "Moon, 13% lit".into(),
            curve: (0..=40).map(|i| (start + 0.67 * f64::from(i) / 40.0, 60.0 * (f64::from(i) / 12.0).sin())).collect(),
            curve_label: "Jupiter".into(),
            marks: vec![(start + 0.2, "Rises 21:18".into())],
            hours: (0..16).map(|h| (start + 0.02 + f64::from(h) / 24.0, format!("{:02}", (16 + h) % 24))).collect(),
            left: "Sunset 15:50".into(),
            right: "Sunrise 07:57".into(),
            now: start + 0.2,
            now_label: "21:00".into(),
        }
    }

    #[test]
    fn the_timeline_draws_in_every_theme() {
        for palette in crate::theme::PALETTES {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx, palette, true);
            for _ in 0..2 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 800.0))),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| {
                    assert_eq!(night_timeline(ui, &view(), 292.0, 0.0), None, "nothing chosen without a click");
                });
                output.textures_delta.clear();
            }
        }
    }

    #[test]
    fn curve_between_samples() {
        let c = [(0.0, 0.0), (1.0, 10.0), (2.0, 30.0)];
        assert_eq!(curve_at(&c, 0.5), 5.0);
        assert_eq!(curve_at(&c, 1.5), 20.0);
        assert_eq!(curve_at(&c, -1.0), -10.0);
    }
}
