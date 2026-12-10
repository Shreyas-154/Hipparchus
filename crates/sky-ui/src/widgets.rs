// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The interface's components (DESIGN.md section 4): plates, keys, drawn
//! icons, switches, segmented choices, sliders and state squares. Each
//! takes its colours from the palette in use. States are shown by shape
//! and position as well as colour.

use crate::theme::{CONTROL_HEIGHT, MIN_TARGET, Role, UI_CAPS_SPACING, palette, size};
use egui::text::LayoutJob;
use egui::{Align2, Color32, Pos2, Rect, Response, Sense, Shape, Stroke, TextFormat, Ui, Vec2, pos2, vec2};

/// The corners of `rect` with each cut back by `cut`, clockwise from the
/// top left.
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

/// Text in capitals with the `ui` letter spacing, for captions.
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

/// `colour` laid over `ground` at `alpha`, as an opaque colour.
pub fn tint(ground: Color32, colour: Color32, alpha: f32) -> Color32 {
    let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * alpha).round() as u8;
    Color32::from_rgb(mix(ground.r(), colour.r()), mix(ground.g(), colour.g()), mix(ground.b(), colour.b()))
}

/// A key: words on a plate with a thin edge. An active key takes the
/// accent for its edge and words.
pub fn key(ui: &mut Ui, text: &str, active: bool) -> Response {
    let p = palette();
    let font = Role::Body.font(size::MD);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font.clone(), p.text);
    let want = vec2(galley.size().x + 24.0, CONTROL_HEIGHT.max(galley.size().y + 8.0));
    let (rect, response) = ui.allocate_exact_size(want, Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered() && ui.is_enabled();
        let (fill, edge, words) = match (active, hovered) {
            (true, _) => (tint(p.surface, p.now, 0.12), p.now, p.now),
            (false, true) => (p.surface_hover, p.scale, p.text),
            (false, false) => (p.surface, p.rule, p.text),
        };
        let words = if ui.is_enabled() { words } else { p.text_dim.gamma_multiply(0.5) };
        ui.painter().add(plate(rect.shrink(0.5), crate::theme::KEY_CHAMFER, fill, edge));
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, font, words);
        focus_ring(ui, &response, rect);
    }
    response
}

/// Words that act as a button: the accent colour, underlined on hover.
pub fn text_button(ui: &mut Ui, text: &str) -> Response {
    let p = palette();
    let font = Role::Body.font(size::MD);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font.clone(), p.now);
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 4.0, CONTROL_HEIGHT), Sense::click());
    if ui.is_rect_visible(rect) {
        let at = pos2(rect.left() + 2.0, rect.center().y);
        let text_rect = ui.painter().text(at, Align2::LEFT_CENTER, text, font, p.now);
        if response.hovered() {
            let y = text_rect.bottom() + 1.0;
            ui.painter().line_segment([pos2(text_rect.left(), y), pos2(text_rect.right(), y)], Stroke::new(1.0, p.now));
        }
        focus_ring(ui, &response, rect);
    }
    response
}

/// Icons drawn for Hipparchus: 1.5 px strokes on a small square
/// (DESIGN.md section 10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Close,
    Search,
    Chevron,
}

pub fn paint_icon(ui: &Ui, centre: Pos2, icon: Icon, colour: Color32) {
    let stroke = Stroke::new(1.5, colour);
    let painter = ui.painter();
    match icon {
        Icon::Close => {
            let r = 4.5;
            painter.line_segment([centre + vec2(-r, -r), centre + vec2(r, r)], stroke);
            painter.line_segment([centre + vec2(r, -r), centre + vec2(-r, r)], stroke);
        }
        Icon::Search => {
            let c = centre + vec2(-1.5, -1.5);
            painter.circle_stroke(c, 4.0, stroke);
            painter.line_segment([c + vec2(2.9, 2.9), c + vec2(6.5, 6.5)], stroke);
        }
        Icon::Chevron => {
            painter.line_segment([centre + vec2(-4.0, -2.0), centre + vec2(0.0, 2.0)], stroke);
            painter.line_segment([centre + vec2(0.0, 2.0), centre + vec2(4.0, -2.0)], stroke);
        }
    }
}

/// A square button holding an icon, lit on hover.
pub fn icon_button(ui: &mut Ui, icon: Icon, tooltip: &str) -> Response {
    let p = palette();
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(MIN_TARGET), Sense::click());
    if ui.is_rect_visible(rect) {
        if response.hovered() {
            ui.painter().rect_filled(rect, 0.0, p.surface_hover);
        }
        let colour = if response.hovered() { p.text } else { p.text_dim };
        paint_icon(ui, rect.center(), icon, colour);
        focus_ring(ui, &response, rect);
    }
    response.on_hover_text(tooltip)
}

fn focus_ring(ui: &Ui, response: &Response, rect: Rect) {
    if response.has_focus() {
        ui.painter().rect_stroke(rect.expand(2.0), 0.0, Stroke::new(1.0, palette().text), egui::StrokeKind::Outside);
    }
}

/// A switch: a square-cornered track with a block that moves to the right
/// and takes the accent when on. Returns a response that is `changed()`
/// when flipped.
pub fn switch(ui: &mut Ui, on: &mut bool) -> Response {
    let p = palette();
    let (rect, mut response) = ui.allocate_exact_size(vec2(34.0, CONTROL_HEIGHT), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool_responsive(response.id, *on);
        let track = Rect::from_center_size(rect.center(), vec2(32.0, 16.0));
        let hovered = response.hovered();
        let fill = tint(p.surface_inset, p.now, 0.28 * t);
        let edge = if t > 0.5 {
            p.now
        } else if hovered {
            p.scale
        } else {
            p.scale.gamma_multiply(0.8)
        };
        ui.painter().rect(track, 0.0, fill, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
        let block = 10.0;
        let x = track.left() + 3.0 + (track.width() - 6.0 - block) * t;
        let knob = Rect::from_min_size(pos2(x, track.center().y - block / 2.0), Vec2::splat(block));
        let knob_colour = if t > 0.5 {
            p.now
        } else if hovered {
            p.text
        } else {
            p.text_dim
        };
        ui.painter().rect_filled(knob, 0.0, knob_colour);
        focus_ring(ui, &response, track);
    }
    response
}

/// A row of options joined into one control; the chosen one takes the
/// accent. Returns true if the choice changed.
pub fn segmented(ui: &mut Ui, value: &mut String, options: &[(&str, &str)]) -> bool {
    let p = palette();
    let font = Role::Body.font(size::MD);
    let widths: Vec<f32> = options
        .iter()
        .map(|(_, label)| ui.painter().layout_no_wrap((*label).to_string(), font.clone(), p.text).size().x + 20.0)
        .collect();
    let total: f32 = widths.iter().sum();
    let (rect, _) = ui.allocate_exact_size(vec2(total, CONTROL_HEIGHT), Sense::hover());
    let mut changed = false;
    let mut x = rect.left();
    for ((key, label), w) in options.iter().zip(&widths) {
        let cell = Rect::from_min_size(pos2(x, rect.top()), vec2(*w, rect.height()));
        let response = ui.interact(cell, ui.scope_id().with(("segment", *key)), Sense::click());
        let chosen = value == key;
        if response.clicked() && !chosen {
            *value = (*key).to_string();
            changed = true;
        }
        let (fill, words) = if chosen {
            (tint(p.surface_inset, p.now, 0.16), p.now)
        } else if response.hovered() {
            (p.surface_hover, p.text)
        } else {
            (p.surface_inset, p.text_dim)
        };
        ui.painter().rect_filled(cell, 0.0, fill);
        ui.painter().text(cell.center(), Align2::CENTER_CENTER, *label, font.clone(), words);
        if chosen {
            // A bar along the foot marks the choice by shape as well.
            let bar = Rect::from_min_max(pos2(cell.left(), cell.bottom() - 2.0), cell.right_bottom());
            ui.painter().rect_filled(bar, 0.0, p.now);
        }
        if x > rect.left() {
            ui.painter()
                .line_segment([pos2(x, rect.top() + 1.0), pos2(x, rect.bottom() - 1.0)], Stroke::new(1.0, p.rule));
        }
        focus_ring(ui, &response, cell);
        x += w;
    }
    ui.painter().rect_stroke(rect, 0.0, Stroke::new(1.0, p.rule), egui::StrokeKind::Inside);
    changed
}

/// A slider across `width`: a thin track, filled up to the value, with a
/// square handle. Drag or click to set; arrow keys step when it has focus.
pub fn slider(ui: &mut Ui, value: &mut f64, min: f64, max: f64, step: f64, width: f32) -> Response {
    let p = palette();
    let (rect, mut response) = ui.allocate_exact_size(vec2(width.max(60.0), 22.0), Sense::click_and_drag());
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
        let y = rect.center().y;
        let x = x_of(*value);
        let active = response.dragged() || response.has_focus() || response.hovered();
        painter.line_segment([pos2(track.left(), y), pos2(track.right(), y)], Stroke::new(2.0, p.rule));
        painter.line_segment([pos2(track.left(), y), pos2(x, y)], Stroke::new(2.0, p.now.gamma_multiply(0.85)));
        let handle = Rect::from_center_size(pos2(x, y), vec2(10.0, 14.0));
        painter.rect_filled(handle, 0.0, if active { p.now } else { p.text });
        painter.rect_stroke(handle, 0.0, Stroke::new(1.0, p.surface), egui::StrokeKind::Outside);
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
    let p = palette();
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

/// A caption over a group of settings: small `ui` capitals in `text.dim`.
pub fn caption(ui: &mut Ui, text: &str) {
    let job = caps(text, size::XS, palette().text_dim);
    ui.add(egui::Label::new(job).selectable(false));
}
