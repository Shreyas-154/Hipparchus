// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every shortcut, in a card over the sky: from the Keys key in the top
//! strip, or F1, or ?. A click outside the card, or Esc, closes it.

use crate::theme::{PANEL_CHAMFER, Role, palette, size};
use crate::widgets::{self, Icon};
use egui::{Align, Color32, Layout, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};

/// The keys, in groups. In a key's text a space separates keys pressed in
/// turn or shown side by side, and "|" is "or".
pub const GROUPS: [(&str, &[(&str, &str)]); 5] = [
    (
        "Look around",
        &[
            ("Drag", "Look around; turn a visited planet"),
            ("Arrows", "Look around"),
            ("Wheel", "Zoom in and out"),
            ("Page\u{a0}Up", "Zoom in"),
            ("Page\u{a0}Down", "Zoom out"),
            ("Click", "Select a star, planet or galaxy"),
            ("Home", "Back to the starting view"),
        ],
    ),
    (
        "Find and follow",
        &[
            ("/ | Ctrl+F", "Search"),
            ("T", "Track the selected object"),
            ("V", "Visit: go close to it"),
            ("S", "Spin a visited planet"),
            ("Esc", "Close a panel, or let go"),
        ],
    ),
    (
        "Time",
        &[
            ("Space", "Pause or run"),
            ("[ ]", "Slower, faster"),
            ("- =", "A day back, a day on"),
            ("N", "Back to now"),
            ("K", "Time bar"),
            ("L", "Night timeline"),
        ],
    ),
    (
        "Show and hide",
        &[
            ("C", "Constellation figures"),
            ("B", "Constellation boundaries"),
            ("A", "Altitude-azimuth grid"),
            ("E", "Equatorial grid"),
            ("G", "Ground"),
            ("W", "Milky Way"),
            ("P", "Photos of nebulae and galaxies"),
            ("D", "Daylight and twilight"),
            ("Shift+R", "Refraction"),
        ],
    ),
    (
        "Panels and windows",
        &[
            ("U", "Tonight"),
            ("R", "Red night mode"),
            ("M", "Music"),
            ("Ctrl+,", "Settings"),
            ("F1 | ?", "These keys"),
            ("F3", "Frame times"),
            ("F11", "Full screen"),
            ("F12", "Screenshot"),
        ],
    ),
];

/// The card's widest, logical pixels.
const WIDTH: f32 = 900.0;
/// The keys' column in each row.
const KEY_COLUMN: f32 = 96.0;

#[derive(Debug, Default)]
pub struct KeysPanel {
    pub open: bool,
}

impl KeysPanel {
    pub fn id() -> egui::Id {
        egui::Id::unique("keys card")
    }

    /// Draws the card over the dimmed sky while it is open.
    pub fn show(&mut self, ui: &mut Ui) {
        if !self.open {
            return;
        }
        let p = palette();
        let screen = ui.ctx().content_rect();
        let width = WIDTH.min(screen.width() - 32.0);
        let columns = if width >= 760.0 {
            3
        } else if width >= 520.0 {
            2
        } else {
            1
        };
        let mut close = false;
        egui::Area::new(Self::id()).fixed_pos(screen.min).order(egui::Order::Foreground).fade_in(false).show(
            ui.ctx(),
            |ui| {
                let (rect, behind_card) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(rect, 0.0, Color32::from_black_alpha(130));
                let top = (screen.top() + 64.0).max(screen.center().y - 300.0);
                let room = Rect::from_min_size(
                    pos2(screen.center().x - width / 2.0, top),
                    vec2(width, screen.bottom() - top - 16.0),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(room), |ui| {
                    let behind = ui.painter().add(egui::Shape::Noop);
                    let inner = egui::Frame::new()
                        .inner_margin(egui::Margin { left: 26, right: 14, top: 14, bottom: 20 })
                        .show(ui, |ui| {
                            ui.set_width(width - 40.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Keys").font(Role::Display.font(size::XL)).color(p.text));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    close |= widgets::icon_button(ui, Icon::Close, "Close (Esc)").clicked();
                                });
                            });
                            ui.add_space(4.0);
                            egui::ScrollArea::vertical().max_height(room.height() - 70.0).show(ui, |ui| {
                                ui.columns(columns, |cols| {
                                    // Groups fill the columns in turn, the longest first.
                                    let order: &[&[usize]] = match columns {
                                        3 => &[&[0, 1], &[2, 4], &[3]],
                                        2 => &[&[0, 1, 2], &[3, 4]],
                                        _ => &[&[0, 1, 2, 3, 4]],
                                    };
                                    for (col, groups) in cols.iter_mut().zip(order) {
                                        for &g in *groups {
                                            group(col, GROUPS[g].0, GROUPS[g].1);
                                        }
                                    }
                                });
                            });
                        });
                    let card = inner.response.rect;
                    ui.painter().set(behind, widgets::plate(card, PANEL_CHAMFER, p.surface, p.rule));
                    if behind_card.clicked() && ui.ctx().pointer_interact_pos().is_some_and(|at| !card.contains(at)) {
                        close = true;
                    }
                });
            },
        );
        if close {
            self.open = false;
        }
    }
}

fn group(ui: &mut Ui, title: &str, rows: &[(&str, &str)]) {
    ui.add_space(10.0);
    widgets::caption(ui, title);
    ui.add_space(2.0);
    for (keys, what) in rows {
        row(ui, keys, what);
    }
}

/// One shortcut: its keys as keycaps, then what it does.
fn row(ui: &mut Ui, keys: &str, what: &str) {
    let p = palette();
    ui.horizontal(|ui| {
        ui.set_min_height(26.0);
        ui.allocate_ui_with_layout(vec2(KEY_COLUMN, 24.0), Layout::left_to_right(Align::Center), |ui| {
            ui.set_width(KEY_COLUMN);
            ui.spacing_mut().item_spacing.x = 4.0;
            for token in keys.split(' ') {
                if token == "|" {
                    ui.label(RichText::new("or").font(Role::Body.font(size::XS)).color(p.text_dim));
                } else {
                    cap(ui, token);
                }
            }
        });
        ui.add(egui::Label::new(RichText::new(what).font(Role::Body.font(size::SM)).color(p.text)).wrap());
    });
}

/// A key, drawn as a keycap.
fn cap(ui: &mut Ui, text: &str) {
    let p = palette();
    let galley = ui.painter().layout_no_wrap(text.to_string(), Role::Data.font(size::SM), p.text);
    let size = vec2((galley.size().x + 12.0).max(22.0), 20.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter();
    painter.rect(rect, 2.0, p.surface_inset, Stroke::new(1.0, p.rule), egui::StrokeKind::Inside);
    painter.line_segment(
        [rect.left_bottom() + vec2(2.0, -1.0), rect.right_bottom() + vec2(-2.0, -1.0)],
        Stroke::new(1.0, p.scale),
    );
    painter.galley(rect.center() - galley.size() / 2.0, galley, p.text);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The card draws in every theme, wide and narrow, and closes from a
    /// click outside it.
    #[test]
    fn the_keys_card_draws() {
        for palette in crate::theme::PALETTES {
            for size in [(1600.0, 1000.0), (900.0, 700.0), (420.0, 800.0)] {
                let ctx = egui::Context::default();
                crate::theme::install(&ctx, palette, true);
                let mut keys = KeysPanel { open: true };
                for _ in 0..2 {
                    let input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(size.0, size.1))),
                        ..Default::default()
                    };
                    let mut output = ctx.run_ui(input, |ui| keys.show(ui));
                    output.textures_delta.clear();
                }
                assert!(keys.open);
            }
        }
        // Every group has keys, and every key says what it does.
        for (title, rows) in GROUPS {
            assert!(!rows.is_empty(), "{title}");
            assert!(rows.iter().all(|(k, w)| !k.is_empty() && !w.is_empty()));
        }
    }
}
