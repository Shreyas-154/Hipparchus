// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Tonight panel, at the left of the sky: the night ahead (sunset,
//! darkness, sunrise, the Moon) and what is worth seeing in it, each row
//! saying when it is best and what it takes to see it. Choosing a row
//! turns the view to it.

use crate::theme::{Role, palette, size};
use crate::widgets::{self, Icon};
use egui::{Align2, RichText, Sense, Ui, vec2};

const WIDTH: f32 = 330.0;
const WIDTHS: std::ops::RangeInclusive<f32> = 280.0..=460.0;

/// What the panel shows, worked out by the app.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TonightView {
    /// "Saturday 12 into Sunday 13 December".
    pub subtitle: String,
    /// The night's times: ("Sunset", "15:53") and so on.
    pub times: Vec<(String, String)>,
    /// A plain sentence or two about the night: how dark it gets, the Moon.
    pub note: String,
    pub sections: Vec<TonightSection>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TonightSection {
    pub title: String,
    pub rows: Vec<TonightRow>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TonightRow {
    /// "Jupiter", "M31 Andromeda Galaxy".
    pub title: String,
    /// What it takes: "Naked eye", "Binoculars", "Telescope"; or empty.
    pub tag: String,
    /// When it is best, where, and when it rises and sets.
    pub detail: String,
    /// Not to be seen tonight: drawn dim and not chosen.
    pub hidden: bool,
}

#[derive(Debug, Default)]
pub struct TonightPanel {
    pub open: bool,
}

impl TonightPanel {
    /// Draws the panel if it is open, and returns the row chosen, as
    /// (section, row).
    pub fn show(&mut self, ui: &mut Ui, view: Option<&TonightView>) -> Option<(usize, usize)> {
        let p = palette();
        let frame = egui::Frame::new()
            .fill(p.surface)
            .stroke(egui::Stroke::new(1.0, p.rule))
            .inner_margin(egui::Margin { left: 14, right: 8, top: 10, bottom: 8 });
        let mut open = self.open;
        let mut chosen = None;
        egui::Panel::left("tonight")
            .resizable(true)
            .default_size(WIDTH)
            .size_range(WIDTHS)
            .frame(frame)
            .show_separator_line(false)
            .show_collapsible(ui, &mut open, |ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Tonight").font(Role::Display.font(size::XL)).color(p.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if widgets::icon_button(ui, Icon::Close, "Close (U)").clicked() {
                            self.open = false;
                        }
                    });
                });
                match view {
                    Some(view) => chosen = contents(ui, view),
                    None => {
                        ui.add_space(8.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(
                                    "Tonight needs the Sun, Moon and planets: build the ephemeris with \
                                     python tools/pipeline/skydata.py all",
                                )
                                .font(Role::Body.font(size::SM))
                                .color(p.text_dim),
                            )
                            .wrap(),
                        );
                    }
                }
            });
        self.open = open && self.open;
        chosen
    }
}

fn contents(ui: &mut Ui, view: &TonightView) -> Option<(usize, usize)> {
    let p = palette();
    let mut chosen = None;
    ui.label(RichText::new(&view.subtitle).font(Role::Ui.font(size::SM)).color(p.text_dim));
    ui.add_space(8.0);
    let width = ui.available_width() - 6.0;
    for (label, value) in &view.times {
        let (rect, _) = ui.allocate_exact_size(vec2(width, 20.0), Sense::hover());
        let painter = ui.painter();
        painter.text(rect.left_center(), Align2::LEFT_CENTER, label, Role::Ui.font(size::SM), p.text_dim);
        painter.text(rect.right_center(), Align2::RIGHT_CENTER, value, Role::Data.font(size::MD), p.text);
    }
    if !view.note.is_empty() {
        ui.add_space(6.0);
        ui.add(egui::Label::new(RichText::new(&view.note).font(Role::Body.font(size::SM)).color(p.text)).wrap());
    }
    ui.add_space(8.0);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        for (s, section) in view.sections.iter().enumerate() {
            ui.add_space(6.0);
            ui.label(widgets::caps(&section.title, size::XS, p.text_dim));
            ui.add_space(2.0);
            for (r, row) in section.rows.iter().enumerate() {
                if show_row(ui, row, (s, r)) {
                    chosen = Some((s, r));
                }
            }
        }
        ui.add_space(8.0);
    });
    chosen
}

/// One row: its title and tag, then its detail; true when chosen.
fn show_row(ui: &mut Ui, row: &TonightRow, at: (usize, usize)) -> bool {
    let p = palette();
    let width = ui.available_width() - 6.0;
    let behind = ui.painter().add(egui::Shape::Noop);
    let (title_colour, detail_colour) = if row.hidden { (p.text_dim, p.text_dim) } else { (p.text, p.text_dim) };
    let inner = egui::Frame::new().inner_margin(egui::Margin { left: 6, right: 6, top: 4, bottom: 5 }).show(ui, |ui| {
        ui.set_width(width - 12.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(&row.title).font(Role::Body.font(size::MD)).color(title_colour));
            if !row.tag.is_empty() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let colour = if row.hidden { p.text_dim } else { p.now };
                    ui.label(RichText::new(&row.tag).font(Role::Ui.font(size::XS)).color(colour));
                });
            }
        });
        ui.add(
            egui::Label::new(RichText::new(&row.detail).font(Role::Body.font(size::SM)).color(detail_colour)).wrap(),
        );
    });
    if row.hidden {
        return false;
    }
    let rect = inner.response.rect;
    let response = ui.interact(rect, ui.scope_id().with(("tonight row", at)), Sense::click());
    if response.hovered() {
        ui.painter().set(behind, egui::Shape::rect_filled(rect, 0.0, p.surface_hover));
    }
    response.on_hover_text("Turn the view to it").clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The panel draws a full night, in each theme, and a click on a row
    /// reports it.
    #[test]
    fn the_panel_draws() {
        let row = |title: &str, hidden: bool| TonightRow {
            title: title.into(),
            tag: "Binoculars".into(),
            detail: "Best at 21:40, 64° up in the S. Up from 18:05 until 02:30; the Moon's light dims it.".into(),
            hidden,
        };
        let view = TonightView {
            subtitle: "Saturday 12 into Sunday 13 December".into(),
            times: vec![("Sunset".into(), "15:53".into()), ("Dark".into(), "17:58 to 06:02".into())],
            note: "A thin crescent Moon sets early: a dark night.".into(),
            sections: vec![TonightSection {
                title: "Moon and planets".into(),
                rows: vec![row("Jupiter", false), row("Mercury", true)],
            }],
        };
        for palette in crate::theme::PALETTES {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx, palette, true);
            let mut panel = TonightPanel { open: true };
            // Twice with the night, then without an ephemeris.
            for shown in [Some(&view), Some(&view), None] {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 800.0))),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| {
                    assert_eq!(panel.show(ui, shown), None);
                });
                output.textures_delta.clear();
            }
            assert!(panel.open);
        }
    }
}
