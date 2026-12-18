// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The About panel: who Hipparchus was; what this app is, shows and keeps
//! private; its licence, with the notice the GNU GPL asks for and its full
//! text on request; and the main sources of its data with their licences.
//! It shares the right dock with the settings panel; opening one closes the
//! other.

use crate::credits::{self, Block};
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

/// What the app is, and what it shows.
const APP: &str = "A planetarium and sky planner: the sky as it really is, from wherever you \
     stand, for any date from 4713 BC to AD 9999.";

/// What it shows, a line each.
const SHOWS: [&str; 6] = [
    "118,000 stars from ESA's Hipparcos catalogue, in their own colours, and the 88 \
     constellations with figures drawn for Hipparchus and the IAU's boundaries.",
    "The Sun, the Moon and the planets from NASA JPL's DE440 ephemeris (from 1850 to 2150 for \
     now), the moons of the planets, and the surfaces of the Moon, Mars, Jupiter and Saturn.",
    "12,000 galaxies, clusters and nebulae from OpenNGC: 31 with photographs, the rest drawn \
     at their true size, shape and brightness.",
    "Daylight, twilight, moonlight, the Milky Way and light pollution, from a physical model \
     of the air.",
    "What is up tonight, the night timeline, the time bar, 237,000 towns and cities to \
     observe from, and red night mode for the telescope.",
    "Positions are checked against the IAU's reference software (SOFA, through ERFA) and \
     NASA JPL's Horizons, by tests that are part of the source.",
];

/// Privacy, and who made it.
const PRIVATE: &str = "It runs entirely on this computer: no account, no adverts, no tracking. \
     It connects to the internet only if you let it check for updates: once a day it asks \
     github.com which version is newest, sending only the version you have. Finding your \
     location asks Windows' location service, and only when you ask.";
const MADE_BY: &str = "Made by Shreyas.";

/// The notice the GNU GPL asks an interactive program to show.
const NOTICE: [&str; 3] = [
    "Copyright (C) 2026 Shreyas",
    "This program is free software: you can redistribute it and/or modify it under the terms of \
     the GNU General Public License as published by the Free Software Foundation, either version \
     3 of the License, or (at your option) any later version.",
    "This program is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; \
     without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. \
     See the GNU General Public License for more details.",
];

/// The licence in plain words.
const IN_SHORT: &str = "In short: you may use Hipparchus for any purpose, share it, study how \
     it works and change it. If you pass it on, changed or not, pass on its source with it, \
     under the same licence.";

/// The licence itself, shown on request.
const LICENCE_TEXT: &str = include_str!("../../../LICENSE");

/// The data it shows keep their own licences: the main ones, as (what,
/// whose and under what).
const DATA: [(&str, &str); 8] = [
    ("Stars", "ESA, the Hipparcos catalogue (CC BY-NC 3.0 IGO)"),
    ("Star names", "IAU Working Group on Star Names (CC BY 4.0)"),
    ("Galaxies, clusters, nebulae", "OpenNGC, Mattia Verga and contributors (CC BY-SA 4.0)"),
    ("Photographs", "ESO, NSF NOIRLab and ESA/Hubble (CC BY 4.0), each credited with it"),
    ("Places", "GeoNames (CC BY 4.0)"),
    ("Sun, Moon, planets, maps", "NASA (public domain); Saturn's map, Solar System Scope (CC BY 4.0)"),
    ("Milky Way", "NASA/Goddard, Deep Star Maps 2020, from ESA's Gaia data"),
    ("Fonts", "Marcellus SC, Archivo and Noto Sans (SIL Open Font License 1.1)"),
];
const EVERY_SOURCE: &str = "Every source, each with its licence, is under Read every credit. \
     The same list is in CREDITS.md, and the licence's full text in LICENSE, in the program's \
     folder.";

/// Where the source is.
const SOURCE: &str = "github.com/Shreyas-154/Hipparchus";
const SOURCE_URL: &str = "https://github.com/Shreyas-154/Hipparchus";
const RELEASES: &str = "github.com/Shreyas-154/Hipparchus/releases";
const RELEASES_URL: &str = "https://github.com/Shreyas-154/Hipparchus/releases";
const GPL_URL: &str = "https://www.gnu.org/licenses/gpl-3.0.html";

/// A web address that opens in the browser when clicked.
fn link(ui: &mut Ui, text: &str, url: &str, hover: &str) {
    let response = ui
        .add(
            egui::Label::new(RichText::new(text).font(Role::Data.font(size::SM)).color(palette().now).underline())
                .sense(egui::Sense::click()),
        )
        .on_hover_text(format!("{hover}: {url}"))
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if response.clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
    }
}

/// The panel's state between frames.
#[derive(Default)]
pub struct AboutPanel {
    pub open: bool,
    /// The licence's full text is shown.
    pub full_licence: bool,
    /// Every credit is shown, from CREDITS.md.
    pub full_credits: bool,
    /// What the update check last found, or why it is not checking.
    pub updates: String,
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
            paragraph(ui, APP, false);
            for text in SHOWS {
                ui.horizontal_top(|ui| {
                    ui.label(RichText::new("·").font(Role::Body.font(size::MD)).color(p.text_dim));
                    paragraph(ui, text, false);
                });
            }
            paragraph(ui, PRIVATE, false);
            paragraph(ui, MADE_BY, false);
            link(ui, SOURCE, SOURCE_URL, "The source code, to read, build and change");
            if !self.updates.is_empty() {
                paragraph(ui, &self.updates, true);
            }
            link(ui, RELEASES, RELEASES_URL, "Every version, with what changed and its downloads");

            ui.add_space(14.0);
            widgets::caption(ui, "Licence");
            ui.label(
                RichText::new("GNU General Public License, version 3 or later")
                    .font(Role::Body.font(size::MD))
                    .color(p.text),
            );
            for text in NOTICE {
                paragraph(ui, text, true);
            }
            paragraph(ui, IN_SHORT, false);
            ui.horizontal(|ui| {
                let label = if self.full_licence { "Hide the full licence" } else { "Read the full licence" };
                if widgets::text_button(ui, label).clicked() {
                    self.full_licence = !self.full_licence;
                }
                link(ui, "gnu.org", GPL_URL, "The licence, with answers to common questions");
            });
            if self.full_licence {
                egui::Frame::new().fill(p.surface_inset).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                    ui.add(
                        egui::Label::new(RichText::new(LICENCE_TEXT).font(Role::Data.font(size::XS)).color(p.text_dim))
                            .wrap()
                            .selectable(true),
                    );
                });
            }

            ui.add_space(14.0);
            widgets::caption(ui, "Data and credits");
            paragraph(
                ui,
                "The licence covers the program. The data it shows come from many people and \
                 institutions and keep their own licences; the main ones:",
                false,
            );
            for (what, whose) in DATA {
                ui.label(RichText::new(what).font(Role::Ui.font(size::SM)).color(p.text_dim));
                paragraph(ui, whose, false);
            }
            paragraph(ui, EVERY_SOURCE, true);
            let label = if self.full_credits { "Hide every credit" } else { "Read every credit" };
            if widgets::text_button(ui, label).clicked() {
                self.full_credits = !self.full_credits;
            }
            if self.full_credits {
                egui::Frame::new().fill(p.surface_inset).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                    every_credit(ui);
                });
            }
            ui.add_space(8.0);
        });
    }
}

/// CREDITS.md in full: its sections as captions, its tables a row at a
/// time (what is credited, then the rest in a line).
fn every_credit(ui: &mut Ui) {
    let p = palette();
    let text = |ui: &mut Ui, text: &str, font: f32, colour| {
        ui.add(egui::Label::new(RichText::new(text).font(Role::Body.font(font)).color(colour)).wrap().selectable(true));
    };
    for block in credits::blocks() {
        match block {
            Block::Heading(2, title) => {
                ui.add_space(10.0);
                widgets::caption(ui, title);
            }
            Block::Heading(_, title) => {
                ui.add_space(6.0);
                text(ui, title, size::MD, p.text);
            }
            Block::Paragraph(words) => text(ui, words, size::SM, p.text_dim),
            Block::Item(words) => {
                ui.horizontal_top(|ui| {
                    ui.label(RichText::new("·").font(Role::Body.font(size::SM)).color(p.text_dim));
                    text(ui, words, size::SM, p.text_dim);
                });
            }
            Block::Row(cells) => {
                ui.add_space(2.0);
                if let Some((what, rest)) = cells.split_first() {
                    text(ui, what, size::SM, p.text);
                    let rest: Vec<&str> = rest.iter().map(String::as_str).filter(|c| !c.is_empty()).collect();
                    if !rest.is_empty() {
                        text(ui, &rest.join(" \u{b7} "), size::XS, p.text_dim);
                    }
                }
            }
        }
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
                let updates = "Checked for updates today: this is the newest version.".to_string();
                let full = engraving.is_some();
                let mut panel = AboutPanel { open: true, full_licence: full, full_credits: full, updates };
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
        // The full licence is the GNU GPL, version 3.
        assert!(
            LICENCE_TEXT.contains("GNU GENERAL PUBLIC LICENSE") && LICENCE_TEXT.contains("Version 3, 29 June 2007")
        );
        assert!(NOTICE[1].contains("either version 3 of the License, or (at your option) any later version"));
        for url in [SOURCE_URL, RELEASES_URL, GPL_URL] {
            assert!(url.starts_with("https://"), "{url}");
        }
    }
}
