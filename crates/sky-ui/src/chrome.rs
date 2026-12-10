// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The frame around the sky: the top strip and the site nameplate
//! (DESIGN.md section 3).

use crate::panel::{FIND_HELP, LocationStatus};
use crate::theme::{PANEL_CHAMFER, Role, palette, size};
use crate::widgets::{self, State};
use egui::{Align2, Rect, Sense, Stroke, Ui, pos2, vec2};

/// Height of the top strip, logical pixels.
pub const STRIP_HEIGHT: f32 = 36.0;
/// Gap between the nameplate and the window's edges.
const INSET: f32 = 12.0;

/// What the top strip reports back.
#[derive(Debug, Default)]
pub struct StripResponse {
    /// The settings key was pressed.
    pub toggle_settings: bool,
}

/// The top strip: the mark and name at the left, the settings key at the
/// right. Mode keys and search join it as they are built.
pub fn top_strip(ui: &mut Ui, mark: Option<&egui::TextureHandle>, settings_open: bool) -> StripResponse {
    let p = palette();
    let mut out = StripResponse::default();
    let frame = egui::Frame::new().fill(p.surface).inner_margin(egui::Margin::symmetric(12, 4));
    egui::Panel::top("top strip").exact_size(STRIP_HEIGHT).frame(frame).show_separator_line(false).show(ui, |ui| {
        let strip = ui.max_rect();
        ui.painter().line_segment(
            [pos2(strip.left() - 12.0, strip.bottom() + 4.0), pos2(strip.right() + 12.0, strip.bottom() + 4.0)],
            Stroke::new(1.0, p.rule),
        );
        ui.horizontal_centered(|ui| {
            if let Some(mark) = mark {
                ui.add(egui::Image::new((mark.id(), vec2(20.0, 20.0)))).on_hover_text("Hipparchus");
            }
            ui.add_space(2.0);
            ui.label(egui::RichText::new("Hipparchus").font(Role::Display.font(size::LG)).color(p.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let key = widgets::key(ui, "Settings", settings_open).on_hover_text("Settings and profile (Ctrl+,)");
                out.toggle_settings = key.clicked();
            });
        });
    });
    out
}

/// What the site nameplate shows.
#[derive(Clone, Debug, Default)]
pub struct Site {
    pub place: String,
    /// "51.4769° N  0.0005° W"
    pub coordinates: String,
    pub height: String,
    /// "8 Dec 2026"
    pub date: String,
    /// "22:30:15"
    pub time: String,
    /// "GMT"
    pub zone: String,
    /// Shown on hover: UTC and sidereal time.
    pub detail: String,
    /// The time rate when it is not real time ("paused", "1 h/s").
    pub rate: Option<String>,
    /// Options that change accuracy and are active, labelled while they
    /// are (section 11): "Refraction off".
    pub notes: Vec<String>,
}

/// The site nameplate, top left: place, coordinates, local date and time.
pub fn site_nameplate(ui: &mut Ui, top: f32, site: &Site) {
    let p = palette();
    let origin = pos2(ui.max_rect().left() + INSET, top + INSET);
    egui::Area::new(egui::Id::unique("site nameplate"))
        .fixed_pos(origin)
        .order(egui::Order::Middle)
        .fade_in(false)
        .show(ui.ctx(), |ui| {
            // A place for the plate, filled once the contents' size is known.
            let behind = ui.painter().add(egui::Shape::Noop);
            let inner = egui::Frame::new()
                .inner_margin(egui::Margin { left: 14, right: 16, top: 10, bottom: 11 })
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 1.0);
                    ui.set_min_width(200.0);
                    ui.label(egui::RichText::new(&site.place).font(Role::Display.font(size::LG)).color(p.text));
                    ui.label(
                        egui::RichText::new(format!("{}   {}", site.coordinates, site.height))
                            .font(Role::Data.font(size::XS))
                            .color(p.text_dim),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&site.time).font(Role::Data.font(22.0)).color(p.text));
                        ui.label(egui::RichText::new(&site.zone).font(Role::Ui.font(size::SM)).color(p.text_dim));
                    });
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&site.date).font(Role::Data.font(size::MD)).color(p.text_dim));
                        if let Some(rate) = &site.rate {
                            ui.label(egui::RichText::new(rate).font(Role::Data.font(size::SM)).color(p.now));
                        }
                    });
                    for note in &site.notes {
                        ui.horizontal(|ui| {
                            let (rect, _) = ui.allocate_exact_size(vec2(12.0, 16.0), Sense::hover());
                            widgets::state_square(ui, rect.center(), State::Caution);
                            ui.label(egui::RichText::new(note).font(Role::Body.font(size::SM)).color(p.text));
                        });
                    }
                });
            let rect = inner.response.rect;
            ui.painter().set(behind, widgets::plate(rect, PANEL_CHAMFER, p.surface, p.rule));
            inner.response.on_hover_text(&site.detail);
        });
}

/// A one-line message near the bottom of the sky, for notices such as
/// "Saved the screenshot".
pub fn notice(ui: &mut Ui, text: &str) {
    let p = palette();
    let rect: Rect = ui.max_rect();
    let at = pos2(rect.center().x, rect.bottom() - 28.0);
    let galley = ui.painter().layout_no_wrap(text.to_string(), Role::Body.font(size::MD), p.text);
    let plate = Rect::from_center_size(at, galley.size() + vec2(28.0, 14.0));
    ui.painter().add(widgets::plate(plate, 4.0, p.surface, p.rule));
    ui.painter().text(at, Align2::CENTER_CENTER, text, Role::Body.font(size::MD), p.text);
}

/// What the first-run offer reports back.
#[derive(Debug, Default)]
pub struct OfferResponse {
    /// Find the computer's location.
    pub find: bool,
    /// Not now: do not offer again.
    pub dismiss: bool,
    /// Open Windows' location settings.
    pub open_settings: bool,
}

/// On the first start, an offer at the top of the sky to show it from
/// where the computer is.
pub fn location_offer(ui: &mut Ui, status: &LocationStatus) -> OfferResponse {
    let p = palette();
    let mut out = OfferResponse::default();
    egui::Area::new(egui::Id::unique("location offer"))
        .anchor(egui::Align2::CENTER_TOP, vec2(0.0, STRIP_HEIGHT + 16.0))
        .order(egui::Order::Middle)
        .fade_in(false)
        .show(ui.ctx(), |ui| {
            let behind = ui.painter().add(egui::Shape::Noop);
            let inner = egui::Frame::new().inner_margin(egui::Margin::symmetric(18, 14)).show(ui, |ui| {
                ui.set_width(380.0);
                ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                ui.label(
                    egui::RichText::new("See the sky from where you are")
                        .font(Role::Display.font(size::LG))
                        .color(p.text),
                );
                ui.add(
                    egui::Label::new(egui::RichText::new(FIND_HELP).font(Role::Body.font(size::SM)).color(p.text_dim))
                        .wrap(),
                );
                match status {
                    LocationStatus::Failed { text, .. } => {
                        ui.horizontal_top(|ui| {
                            let (rect, _) = ui.allocate_exact_size(vec2(12.0, 16.0), Sense::hover());
                            widgets::state_square(ui, rect.center(), State::NoGo);
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(text).font(Role::Body.font(size::SM)).color(p.text),
                                )
                                .wrap(),
                            );
                        });
                    }
                    LocationStatus::Unsupported => {
                        ui.label(
                            egui::RichText::new("This works on Windows only for now; set your place in Settings.")
                                .font(Role::Body.font(size::SM))
                                .color(p.text),
                        );
                    }
                    _ => {}
                }
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    let finding = *status == LocationStatus::Finding;
                    let label = if finding { "Finding\u{2026}" } else { "Find my location" };
                    let usable = !finding && *status != LocationStatus::Unsupported;
                    if ui.add_enabled_ui(usable, |ui| widgets::key(ui, label, true)).inner.clicked() {
                        out.find = true;
                    }
                    if matches!(status, LocationStatus::Failed { settings: true, .. })
                        && widgets::text_button(ui, "Location settings").clicked()
                    {
                        out.open_settings = true;
                    }
                    if widgets::text_button(ui, "Not now").clicked() {
                        out.dismiss = true;
                    }
                });
            });
            ui.painter().set(behind, widgets::plate(inner.response.rect, PANEL_CHAMFER, p.surface, p.rule));
        });
    out
}
