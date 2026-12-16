// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The About panel: who Hipparchus was, and what this app is. It shares
//! the right dock with the settings panel; opening one closes the other.

use crate::theme::{Role, palette, size};
use crate::widgets::{self, Icon};
use egui::{RichText, Stroke, Ui, vec2};

const WIDTH: f32 = 360.0;
const WIDTHS: std::ops::RangeInclusive<f32> = 300.0..=520.0;

/// The engraving's caption.
const CAPTION: &str = "Hipparchus at his observatory, as a 19th-century engraver imagined him. \
     The telescope is the artist's invention: telescopes came some 1,700 years later.";

/// Who he was, a paragraph each.
const LIFE: [&str; 4] = [
    "A Greek astronomer, born in Nicaea and working mostly on Rhodes, who was among the first to \
     measure the sky with numbers. Around 129 BC he mapped about 850 stars by eye, each with its \
     place and its brightness in six classes. He is credited with that scale of magnitudes, which \
     astronomers still use and by which this app draws every star.",
    "Comparing his stars with those measured some 150 years before him, he found that the whole \
     sky slowly shifts against the equinoxes: the precession of the equinoxes, which this app \
     works out for every date.",
    "He also made the first known table of chords, the beginning of trigonometry; measured the \
     length of the year to within minutes; and estimated the distance to the Moon at 60 to 70 \
     times the Earth's radius. It is about 60.",
    "Almost all he wrote is lost. His work comes down to us mainly through Ptolemy's Almagest, \
     written nearly three centuries later.",
];

/// What the app is.
const APP: [&str; 3] = [
    "A planetarium and sky planner: the sky as it really is, from wherever you stand. It runs \
     entirely on this computer and sends nothing about you anywhere.",
    "Free software under the GNU General Public License, version 3 or later. Made by Shreyas.",
    "Its stars, catalogues, maps and photographs come from many people and institutions; \
     THIRD_PARTY.md in the source names every one, with its licence.",
];

const SOURCE: &str = "github.com/Shreyas-154/Hipparchus";

/// The panel's state between frames.
#[derive(Default)]
pub struct AboutPanel {
    pub open: bool,
}

impl AboutPanel {
    /// Draws the panel if it is open, with `engraving` (a white image whose
    /// alpha holds its light, tinted here in the theme's text colour) if it
    /// could be read.
    pub fn show(&mut self, ui: &mut Ui, engraving: Option<&egui::TextureHandle>) {
        let p = palette();
        let frame = egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0, p.rule)).inner_margin(egui::Margin {
            left: 20,
            right: 18,
            top: 10,
            bottom: 12,
        });
        let mut open = self.open;
        egui::Panel::right("about")
            .resizable(true)
            .default_size(WIDTH)
            .size_range(WIDTHS)
            .frame(frame)
            .show_separator_line(false)
            .show_collapsible(ui, &mut open, |ui| self.contents(ui, engraving));
        self.open = open && self.open;
    }

    fn contents(&mut self, ui: &mut Ui, engraving: Option<&egui::TextureHandle>) {
        let p = palette();
        ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("About").font(Role::Display.font(size::XL)).color(p.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::icon_button(ui, Icon::Close, "Close (Esc)").clicked() {
                    self.open = false;
                }
            });
        });
        let paragraph = |ui: &mut Ui, text: &str, small: bool| {
            let (font, colour) = if small { (size::SM, p.text_dim) } else { (size::MD, p.text) };
            ui.add(egui::Label::new(RichText::new(text).font(Role::Body.font(font)).color(colour)).wrap());
        };
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 8.0);
            ui.add_space(6.0);
            if let Some(texture) = engraving {
                let [w, h] = texture.resolution();
                let width = ui.available_width();
                let height = width * h as f32 / w.max(1) as f32;
                ui.add(egui::Image::new((texture.id(), vec2(width, height))).tint(p.text));
                paragraph(ui, CAPTION, true);
            }
            ui.add_space(8.0);
            ui.label(RichText::new("Hipparchus of Nicaea").font(Role::Display.font(size::LG)).color(p.text));
            paragraph(ui, "About 190 to 120 BC", true);
            for text in LIFE {
                paragraph(ui, text, false);
            }
            ui.add_space(14.0);
            widgets::caption(ui, "This app");
            // The title face draws figures as small capitals, so the version
            // is set in the data face.
            ui.horizontal(|ui| {
                ui.label(RichText::new("Hipparchus").font(Role::Display.font(size::LG)).color(p.text));
                ui.label(
                    RichText::new(format!("version {}", env!("CARGO_PKG_VERSION")))
                        .font(Role::Data.font(size::SM))
                        .color(p.text_dim),
                );
            });
            for text in APP {
                paragraph(ui, text, false);
            }
            ui.add(
                egui::Label::new(RichText::new(SOURCE).font(Role::Data.font(size::SM)).color(p.now)).selectable(true),
            )
            .on_hover_text("The source code, to read, build and change");
            ui.add_space(8.0);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The panel draws in every theme, with and without the engraving,
    /// and closes from its own key only.
    #[test]
    fn the_panel_draws() {
        for theme in [crate::theme::NIGHT, crate::theme::MIDNIGHT] {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx, theme, true);
            let texture = ctx.load_texture(
                "engraving",
                egui::ColorImage::new([4, 3], vec![egui::Color32::WHITE; 12]),
                egui::TextureOptions::LINEAR,
            );
            for engraving in [Some(&texture), None] {
                let mut panel = AboutPanel { open: true };
                for _ in 0..2 {
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 800.0))),
                        ..Default::default()
                    };
                    let mut output = ctx.run_ui(input, |ui| panel.show(ui, engraving));
                    output.textures_delta.clear();
                }
                assert!(panel.open);
            }
        }
    }
}
