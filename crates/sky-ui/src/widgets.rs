// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Alidade's components (DESIGN.md section 4): chamfered plates and keys,
//! toggles shown by shape, graduated scales, fields and state squares.
//! Each takes its colours from the palette.

use crate::theme::{ALIDADE, KEY_CHAMFER, MIN_TARGET, Role, UI_CAPS_SPACING, size};
use egui::text::LayoutJob;
use egui::{Align2, Color32, Pos2, Rect, Response, Sense, Shape, Stroke, TextFormat, Ui, Vec2, pos2, vec2};

/// The corners of `rect` with each cut back by `cut`, clockwise from the
/// top left: an octagon for plates and keys.
pub fn chamfered(rect: Rect, cut: f32) -> Vec<Pos2> {
    let c = cut.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let (l, r, t, b) = (rect.left(), rect.right(), rect.top(), rect.bottom());
    vec![
        pos2(l + c, t),
        pos2(r - c, t),
        pos2(r, t + c),
        pos2(r, b - c),
        pos2(r - c, b),
        pos2(l + c, b),
        pos2(l, b - c),
        pos2(l, t + c),
    ]
}

/// A chamfered plate: filled, with a one-pixel edge.
pub fn plate(rect: Rect, cut: f32, fill: Color32, edge: Color32) -> Shape {
    Shape::convex_polygon(chamfered(rect, cut), fill, Stroke::new(1.0, edge))
}

/// Text in capitals with the `ui` letter spacing, for keys and captions.
pub fn caps(text: &str, size: f32, colour: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.append(
        &text.to_uppercase(),
        0.0,
        TextFormat {
            font_id: Role::Ui.font(size),
            color: colour,
            extra_letter_spacing: size * UI_CAPS_SPACING,
            ..Default::default()
        },
    );
    job
}

/// A key: chamfered, `rule` edge, `ui` capitals. Hover turns the edge to
/// `scale`; an active key gets a `select` edge and an index mark.
pub fn key(ui: &mut Ui, text: &str, active: bool) -> Response {
    let p = ALIDADE;
    let galley = ui.painter().layout_job(caps(text, size::SM, p.text));
    let pad = vec2(if active { 20.0 } else { 10.0 }, 6.0);
    let want = vec2(galley.size().x + pad.x + 10.0, MIN_TARGET.max(galley.size().y + 2.0 * pad.y));
    let (rect, response) = ui.allocate_exact_size(want, Sense::click());
    if ui.is_rect_visible(rect) {
        let enabled = ui.is_enabled();
        let edge = if active {
            p.select
        } else if response.hovered() && enabled {
            p.scale
        } else {
            p.rule
        };
        ui.painter().add(plate(rect.shrink(0.5), KEY_CHAMFER, p.surface, edge));
        if active {
            index_mark(ui, pos2(rect.left() + 9.0, rect.center().y), p.select);
        }
        let colour = if enabled { p.text } else { p.text_dim.gamma_multiply(0.5) };
        let galley = ui.painter().layout_job(caps(text, size::SM, colour));
        let at = pos2(rect.left() + pad.x, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(at, galley, colour);
        if response.has_focus() {
            ui.painter()
                .add(Shape::closed_line(chamfered(rect.expand(2.0), KEY_CHAMFER + 1.0), Stroke::new(1.0, p.text)));
        }
    }
    response
}

/// The ▸ index mark of an active key, drawn rather than set in type.
pub fn index_mark(ui: &Ui, centre: Pos2, colour: Color32) {
    let h = 4.0;
    ui.painter().add(Shape::convex_polygon(
        vec![
            pos2(centre.x - h * 0.6, centre.y - h),
            pos2(centre.x + h * 0.8, centre.y),
            pos2(centre.x - h * 0.6, centre.y + h),
        ],
        colour,
        Stroke::NONE,
    ));
}

/// A toggle: a square, filled when on and hollow when off, with its state
/// written beside it. Returns a response that is `changed()` when flipped.
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let p = ALIDADE;
    let (rect, mut response) = ui.allocate_exact_size(vec2(64.0, MIN_TARGET), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let square = Rect::from_center_size(pos2(rect.left() + 8.0, rect.center().y), Vec2::splat(13.0));
        let how_on = ui.ctx().animate_bool_responsive(response.id, *on);
        let edge = if response.hovered() { p.text } else { p.scale };
        ui.painter().rect_stroke(square, 0.0, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
        if how_on > 0.0 {
            let fill = square.shrink(3.0);
            let fill = Rect::from_min_size(fill.min, vec2(fill.width() * how_on, fill.height()));
            ui.painter().rect_filled(fill, 0.0, p.text);
        }
        let word = if *on { "On" } else { "Off" };
        let colour = if *on { p.text } else { p.text_dim };
        ui.painter().text(
            pos2(square.right() + 8.0, rect.center().y),
            Align2::LEFT_CENTER,
            word,
            Role::Ui.font(size::SM),
            colour,
        );
        if response.has_focus() {
            ui.painter().rect_stroke(square.expand(3.0), 0.0, Stroke::new(1.0, p.text), egui::StrokeKind::Outside);
        }
    }
    response
}

/// A graduated scale with an index: drag or click along it to set a value
/// between `min` and `max`, which snaps to `step`. Ticks are drawn at
/// `major` and between them at a fifth of it, or at every step if that is
/// coarser. `beside` is the width to leave for what follows on the row.
pub fn scale(ui: &mut Ui, value: &mut f64, min: f64, max: f64, step: f64, major: f64, beside: f32) -> Response {
    let p = ALIDADE;
    let width = (ui.available_width() - beside).clamp(80.0, 240.0);
    let (rect, mut response) = ui.allocate_exact_size(vec2(width, MIN_TARGET), Sense::click_and_drag());
    let track = rect.shrink2(vec2(6.0, 0.0));
    let x_of = |v: f64| track.left() + ((v - min) / (max - min)).clamp(0.0, 1.0) as f32 * track.width();
    if let Some(pointer) = response.interact_pointer_pos()
        && (response.dragged() || response.clicked())
    {
        let t = f64::from((pointer.x - track.left()) / track.width()).clamp(0.0, 1.0);
        let raw = min + t * (max - min);
        let snapped = if step > 0.0 { min + ((raw - min) / step).round() * step } else { raw };
        let snapped = snapped.clamp(min, max);
        if (snapped - *value).abs() > f64::EPSILON {
            *value = snapped;
            response.mark_changed();
        }
    }
    if response.has_focus() {
        let (left, right) = ui.input(|i| (i.key_pressed(egui::Key::ArrowLeft), i.key_pressed(egui::Key::ArrowRight)));
        let delta = if left {
            -step
        } else if right {
            step
        } else {
            0.0
        };
        if delta != 0.0 {
            *value = (*value + delta).clamp(min, max);
            response.mark_changed();
        }
    }
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let base = rect.center().y + 4.0;
        painter.line_segment([pos2(track.left(), base), pos2(track.right(), base)], Stroke::new(1.0, p.scale));
        let minor = (major / 5.0).max(step);
        if minor > 0.0 && (max - min) / minor <= 200.0 {
            let mut v = (min / minor).ceil() * minor;
            while v <= max + 1e-9 {
                let is_major = ((v / major).round() * major - v).abs() < minor * 0.01;
                let h = if is_major { 7.0 } else { 3.5 };
                let x = x_of(v);
                painter.line_segment([pos2(x, base - h), pos2(x, base)], Stroke::new(1.0, p.scale));
                v += minor;
            }
        }
        // The index: a triangle pointing down at the value.
        let x = x_of(*value);
        let colour = if response.dragged() || response.has_focus() { p.now } else { p.text };
        painter.add(Shape::convex_polygon(
            vec![pos2(x - 5.0, base - 13.0), pos2(x + 5.0, base - 13.0), pos2(x, base - 4.0)],
            colour,
            Stroke::NONE,
        ));
        painter.line_segment([pos2(x, base - 4.0), pos2(x, base + 3.0)], Stroke::new(2.0, colour));
    }
    response
}

/// The go, caution and no-go marks of section 4: a filled, half-filled or
/// crossed square, so colour is never the only signal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Go,
    Caution,
    NoGo,
}

pub fn state_square(ui: &Ui, centre: Pos2, state: State) {
    let p = ALIDADE;
    let square = Rect::from_center_size(centre, Vec2::splat(10.0));
    let colour = match state {
        State::Go => p.go,
        State::Caution => p.caution,
        State::NoGo => p.nogo,
    };
    let painter = ui.painter();
    painter.rect_stroke(square, 0.0, Stroke::new(1.0, colour), egui::StrokeKind::Inside);
    match state {
        State::Go => {
            painter.rect_filled(square, 0.0, colour);
        }
        State::Caution => {
            painter.rect_filled(Rect::from_min_max(square.min, pos2(square.center().x, square.max.y)), 0.0, colour);
        }
        State::NoGo => {
            painter.line_segment([square.left_top(), square.right_bottom()], Stroke::new(1.5, colour));
            painter.line_segment([square.right_top(), square.left_bottom()], Stroke::new(1.5, colour));
        }
    }
}

/// A caption above a group of sections: small `ui` capitals in `text.dim`.
pub fn group_caption(ui: &mut Ui, text: &str) {
    let job = caps(text, size::XS, ALIDADE.text_dim);
    ui.add(egui::Label::new(job).selectable(false));
}

/// A section title: `display` at the settings size, a rule beneath.
pub fn section_title(ui: &mut Ui, text: &str) {
    let p = ALIDADE;
    ui.add_space(4.0);
    ui.add(
        egui::Label::new(egui::RichText::new(text).font(Role::Display.font(size::XXL)).color(p.text)).selectable(false),
    );
    let rect = ui.available_rect_before_wrap();
    ui.painter()
        .line_segment([pos2(rect.left(), rect.top()), pos2(rect.right(), rect.top())], Stroke::new(1.0, p.rule));
    ui.add_space(6.0);
}
