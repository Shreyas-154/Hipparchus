// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The frame around the sky: the top strip with the search box, the site
//! nameplate and the object nameplate (DESIGN.md sections 3 and 4.2).

use crate::search::{SEARCH_WIDTH, SearchBox, SearchRow};
use crate::theme::{CONTROL_HEIGHT, PANEL_CHAMFER, Role, palette, size};
use crate::widgets::{self, Icon, State};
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
    /// The Tonight key was pressed.
    pub toggle_tonight: bool,
    /// The red night mode key was pressed.
    pub toggle_red: bool,
    /// The About key was pressed.
    pub toggle_about: bool,
    /// The Keys key was pressed.
    pub toggle_keys: bool,
    /// A search result was chosen: its place in what `find` returned.
    pub picked: Option<usize>,
}

/// Which of the top strip's keys are on.
#[derive(Clone, Copy, Debug, Default)]
pub struct StripKeys {
    pub tonight: bool,
    pub red: bool,
    pub about: bool,
    pub keys: bool,
    pub settings: bool,
}

/// The top strip: the mark and name at the left, the search box in the
/// middle, the Tonight, red night mode, Keys, About and settings keys at
/// the right. Mode keys join it as they are built.
pub fn top_strip(
    ui: &mut Ui,
    mark: Option<&egui::TextureHandle>,
    keys: StripKeys,
    search: &mut SearchBox,
    find: &mut dyn FnMut(&str) -> Vec<SearchRow>,
) -> StripResponse {
    let p = palette();
    let mut out = StripResponse::default();
    let frame = egui::Frame::new().fill(p.surface).inner_margin(egui::Margin::symmetric(12, 4));
    egui::Panel::top("top strip").exact_size(STRIP_HEIGHT).frame(frame).show_separator_line(false).show(ui, |ui| {
        let strip = ui.max_rect();
        ui.painter().line_segment(
            [pos2(strip.left() - 12.0, strip.bottom() + 4.0), pos2(strip.right() + 12.0, strip.bottom() + 4.0)],
            Stroke::new(1.0, p.rule),
        );
        // Where the name ends and the keys begin: the search box fits
        // between them.
        let (mut name_right, mut keys_left) = (strip.left(), strip.right());
        ui.horizontal_centered(|ui| {
            if let Some(mark) = mark {
                ui.add(egui::Image::new((mark.id(), vec2(20.0, 20.0)))).on_hover_text("Hipparchus");
            }
            ui.add_space(2.0);
            ui.label(egui::RichText::new("Hipparchus").font(Role::Display.font(size::LG)).color(p.text));
            name_right = ui.min_rect().right();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let key = widgets::key(ui, "Settings", keys.settings).on_hover_text("Settings and profile (Ctrl+,)");
                out.toggle_settings = key.clicked();
                let key =
                    widgets::key(ui, "About", keys.about).on_hover_text("About Hipparchus, the astronomer and the app");
                out.toggle_about = key.clicked();
                let key = widgets::key(ui, "Keys", keys.keys).on_hover_text("Every keyboard shortcut (F1)");
                out.toggle_keys = key.clicked();
                let key = widgets::key(ui, "Red", keys.red)
                    .on_hover_text("Red night mode, to keep your eyes dark-adapted (R)");
                out.toggle_red = key.clicked();
                let key = widgets::key(ui, "Tonight", keys.tonight)
                    .on_hover_text("What is worth seeing tonight, and when (U)");
                out.toggle_tonight = key.clicked();
                keys_left = ui.min_rect().left();
            });
        });
        // Centred in the window if there is room, else in the gap, and no
        // wider than the gap allows.
        let (gap_left, gap_right) = (name_right + 16.0, keys_left - 16.0);
        let width = SEARCH_WIDTH.min(gap_right - gap_left).max(120.0);
        let centre =
            strip.center().x.clamp(gap_left + width / 2.0, (gap_right - width / 2.0).max(gap_left + width / 2.0));
        let field = Rect::from_center_size(pos2(centre, strip.center().y), vec2(width, CONTROL_HEIGHT));
        out.picked = search.show(ui, field, find);
    });
    out
}

/// The frame-time readout (key F3): a few lines at the top right of the
/// sky, beside any panel docked there.
pub fn frame_times(ui: &mut Ui, top: f32, lines: &[String]) {
    let p = palette();
    let right = ui.available_rect_before_wrap().right() - INSET;
    egui::Area::new(egui::Id::unique("frame times"))
        .pivot(egui::Align2::RIGHT_TOP)
        .fixed_pos(pos2(right, top + INSET))
        .order(egui::Order::Middle)
        .fade_in(false)
        .show(ui.ctx(), |ui| {
            let behind = ui.painter().add(egui::Shape::Noop);
            let inner = egui::Frame::new().inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 1.0);
                for line in lines {
                    ui.label(egui::RichText::new(line).font(Role::Data.font(size::XS)).color(p.text_dim));
                }
            });
            ui.painter().set(behind, widgets::plate(inner.response.rect, PANEL_CHAMFER, p.surface, p.rule));
        });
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

/// The site nameplate, top left of the sky (right of the Tonight panel
/// when it is open): place, coordinates, local date and time. True when
/// the place's name is clicked, to choose another.
pub fn site_nameplate(ui: &mut Ui, top: f32, site: &Site) -> bool {
    let p = palette();
    let mut choose = false;
    let origin = pos2(ui.available_rect_before_wrap().left() + INSET, top + INSET);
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
                    let name = ui.add(
                        egui::Label::new(
                            egui::RichText::new(&site.place).font(Role::Display.font(size::LG)).color(p.text),
                        )
                        .selectable(false)
                        .sense(Sense::click()),
                    );
                    choose = name
                        .on_hover_text("Choose another place")
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked();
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
    choose
}

/// One line of the object nameplate: what it is, and its value.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Readout {
    /// "Altitude"
    pub label: String,
    /// "34.2°"
    pub value: String,
    /// More on hover: the J2000 place, the light time.
    pub hover: Option<String>,
}

impl Readout {
    pub fn new(label: &str, value: impl Into<String>) -> Self {
        Self { label: label.to_string(), value: value.into(), hover: None }
    }

    pub fn with_hover(mut self, hover: impl Into<String>) -> Self {
        self.hover = Some(hover.into());
        self
    }
}

/// What the object nameplate shows (DESIGN.md section 4.2).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Nameplate {
    /// "Betelgeuse"
    pub title: String,
    /// "α Ori · HIP 27989 · star in Orion"
    pub subtitle: String,
    pub readouts: Vec<Readout>,
    /// One plain sentence or two: where it is, and how it can be seen.
    pub note: String,
    /// Whose photo of it the sky shows, and under what licence; empty
    /// without one.
    pub credit: String,
    /// The view keeps it in the middle as the sky turns.
    pub tracking: bool,
    /// It has been turned by hand to look round it.
    pub turned: bool,
    /// Whether it can be set spinning (Some), and whether it spins.
    pub spin: Option<bool>,
}

/// What the object nameplate reports back.
#[derive(Debug, Default)]
pub struct NameplateResponse {
    /// Turn the view to it.
    pub centre: bool,
    /// Start or stop tracking it.
    pub track: bool,
    /// Go close to it.
    pub visit: bool,
    /// Undo a turn by hand: show it as the sky does now.
    pub real_view: bool,
    /// Start or stop it spinning.
    pub spin: bool,
    /// Let it go.
    pub close: bool,
}

/// Width of the object nameplate, logical pixels.
pub const NAMEPLATE_WIDTH: f32 = 280.0;
/// Height of one readout line in it.
const READOUT_HEIGHT: f32 = 20.0;

/// The object nameplate, bottom right of the sky: name, designations,
/// readouts, a plain note, and keys to centre, track and visit it. `lift` is kept
/// clear below it (for the time bar).
pub fn object_nameplate(ui: &mut Ui, plate: &Nameplate, lift: f32) -> NameplateResponse {
    let p = palette();
    let mut out = NameplateResponse::default();
    let sky = ui.available_rect_before_wrap();
    let id = egui::Id::unique("object nameplate");
    let before = ui.ctx().memory(|m| m.area_rect(id));
    egui::Area::new(id)
        .pivot(Align2::RIGHT_BOTTOM)
        .fixed_pos(sky.right_bottom() - vec2(INSET, INSET + lift))
        .order(egui::Order::Middle)
        .fade_in(false)
        .show(ui.ctx(), |ui| {
            let behind = ui.painter().add(egui::Shape::Noop);
            let inner = egui::Frame::new().inner_margin(egui::Margin { left: 14, right: 8, top: 8, bottom: 12 }).show(
                ui,
                |ui| {
                    let width = NAMEPLATE_WIDTH - 22.0;
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing = vec2(6.0, 2.0);
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(width - 34.0);
                            ui.add_space(4.0);
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&plate.title).font(Role::Display.font(size::XL)).color(p.text),
                                )
                                .wrap(),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                            out.close = widgets::icon_button(ui, Icon::Close, "Let it go (Esc)").clicked();
                        });
                    });
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&plate.subtitle).font(Role::Ui.font(size::SM)).color(p.text_dim),
                        )
                        .wrap(),
                    );
                    ui.add_space(8.0);
                    for readout in &plate.readouts {
                        let (rect, row) = ui.allocate_exact_size(vec2(width - 6.0, READOUT_HEIGHT), Sense::hover());
                        let painter = ui.painter();
                        let font = Role::Ui.font(size::SM);
                        painter.text(rect.left_center(), Align2::LEFT_CENTER, &readout.label, font, p.text_dim);
                        let font = Role::Data.font(size::MD);
                        painter.text(rect.right_center(), Align2::RIGHT_CENTER, &readout.value, font, p.text);
                        if let Some(hover) = &readout.hover {
                            row.on_hover_text(hover);
                        }
                    }
                    if !plate.note.is_empty() {
                        ui.add_space(8.0);
                        ui.horizontal_top(|ui| {
                            ui.set_width(width - 6.0);
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&plate.note).font(Role::Body.font(size::SM)).color(p.text),
                                )
                                .wrap(),
                            );
                        });
                    }
                    if !plate.credit.is_empty() {
                        ui.add_space(6.0);
                        ui.horizontal_top(|ui| {
                            ui.set_width(width - 6.0);
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&plate.credit).font(Role::Ui.font(size::XS)).color(p.text_dim),
                                )
                                .wrap(),
                            );
                        });
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if plate.turned {
                            out.real_view = widgets::key(ui, "Real view", false)
                                .on_hover_text("Show it as the sky does now, lit by the Sun")
                                .clicked();
                        } else {
                            out.centre =
                                widgets::key(ui, "Centre", false).on_hover_text("Turn the view to it").clicked();
                        }
                        out.track = widgets::key(ui, "Track", plate.tracking)
                            .on_hover_text("Keep it in the middle as the sky turns (T)")
                            .clicked();
                        out.visit = widgets::key(ui, "Visit", false)
                            .on_hover_text("Go close: zoom in until it fills the view, and keep it there (V)")
                            .clicked();
                        if let Some(spinning) = plate.spin {
                            out.spin = widgets::key(ui, "Spin", spinning)
                                .on_hover_text("Turn it about its own axis, lit from the front (S)")
                                .clicked();
                        }
                    });
                },
            );
            let rect = inner.response.rect;
            ui.painter().set(behind, widgets::plate(rect, PANEL_CHAMFER, p.surface, p.rule));
            // The plate hangs from the bottom corner by last frame's size: if
            // it grew or shrank, lay the frame out again so it never pokes
            // out of the window.
            if before.is_none_or(|b| (b.size() - rect.size()).length() > 0.5) {
                ui.ctx().request_discard("the object nameplate changed size");
            }
        });
    out
}

/// News from the update check: what is out, and the key that opens its
/// release page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct News {
    pub title: String,
    pub detail: String,
    /// The key's words ("What's new").
    pub key: String,
}

/// What the user did with the news card.
#[derive(Debug, Default)]
pub struct NewsResponse {
    /// Open the release page.
    pub open: bool,
    /// Close the card.
    pub close: bool,
}

/// Width of the news card, logical pixels.
const NEWS_WIDTH: f32 = 420.0;

/// The news card, top middle of the sky under the strip, until it is
/// closed: what is out, a line more, and a key to its release page. The
/// title is set in the body face: the title face draws figures as small
/// capitals, and version numbers would read as letters.
pub fn news_card(ui: &mut Ui, news: &News, top: f32) -> NewsResponse {
    let p = palette();
    let mut out = NewsResponse::default();
    let sky = ui.available_rect_before_wrap();
    let width = NEWS_WIDTH.min(sky.width() - 2.0 * INSET);
    egui::Area::new(egui::Id::unique("news card"))
        .pivot(Align2::CENTER_TOP)
        .fixed_pos(pos2(sky.center().x, sky.top() + top + INSET))
        .order(egui::Order::Middle)
        .fade_in(false)
        .show(ui.ctx(), |ui| {
            let behind = ui.painter().add(egui::Shape::Noop);
            let inner = egui::Frame::new().inner_margin(egui::Margin { left: 14, right: 8, top: 8, bottom: 12 }).show(
                ui,
                |ui| {
                    let width = width - 22.0;
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(width - 34.0);
                            ui.add_space(4.0);
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&news.title).font(Role::Body.font(size::LG)).color(p.text),
                                )
                                .wrap(),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                            out.close = widgets::icon_button(ui, Icon::Close, "Close; it is not said again").clicked();
                        });
                    });
                    ui.horizontal_top(|ui| {
                        ui.set_width(width - 6.0);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&news.detail).font(Role::Body.font(size::SM)).color(p.text_dim),
                            )
                            .wrap(),
                        );
                    });
                    ui.add_space(6.0);
                    out.open =
                        widgets::key(ui, &news.key, true).on_hover_text("Opens github.com in your browser").clicked();
                },
            );
            ui.painter().set(behind, widgets::plate(inner.response.rect, PANEL_CHAMFER, p.surface, p.rule));
        });
    out
}

/// A one-line message near the bottom of the sky, for notices such as
/// "Saved the screenshot".
/// `lift` raises it above what is at the foot of the sky (the time bar
/// and the timeline).
pub fn notice(ui: &mut Ui, text: &str, lift: f32) {
    let p = palette();
    let rect: Rect = ui.max_rect();
    let at = pos2(rect.center().x, rect.bottom() - 28.0 - lift);
    let galley = ui.painter().layout_no_wrap(text.to_string(), Role::Body.font(size::MD), p.text);
    let plate = Rect::from_center_size(at, galley.size() + vec2(28.0, 14.0));
    ui.painter().add(widgets::plate(plate, 4.0, p.surface, p.rule));
    ui.painter().text(at, Align2::CENTER_CENTER, text, Role::Body.font(size::MD), p.text);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The nameplate draws a long name, every readout and a long note
    /// without growing past its width, in each theme.
    #[test]
    fn the_object_nameplate_draws() {
        let plate = Nameplate {
            title: "Great Globular Cluster in Hercules, with a long name".into(),
            subtitle: "M13 · NGC 6205 · globular cluster in Hercules".into(),
            readouts: vec![
                Readout::new("Altitude", "34.2°"),
                Readout::new("Right ascension", "16h 42m 33.6s").with_hover("J2000: 16h 41m 41.6s"),
                Readout::new("Magnitude", "5.8"),
            ],
            note: "34° up in the WNW. Visible in binoculars from your sky; a telescope shows its stars.".into(),
            credit: "Photo: NASA, ESA and the Hubble Heritage Team, with a credit long enough to wrap twice \
                     over (CC BY 4.0)"
                .into(),
            tracking: true,
            turned: false,
            spin: Some(true),
        };
        for palette in crate::theme::PALETTES {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx, palette, true);
            for _ in 0..2 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 800.0))),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| {
                    let response = object_nameplate(ui, &plate, 0.0);
                    assert!(!response.centre && !response.track && !response.visit && !response.close);
                });
                output.textures_delta.clear();
            }
            let rect = ctx.memory(|m| m.area_rect(egui::Id::unique("object nameplate"))).expect("drawn");
            assert!((rect.width() - NAMEPLATE_WIDTH).abs() < 1.0, "{}", rect.width());
            assert!((rect.right() - (1280.0 - INSET)).abs() < 1.0 && (rect.bottom() - (800.0 - INSET)).abs() < 1.0);
        }
    }

    /// The frame-time readout sits at the top right, under the strip.
    #[test]
    fn the_frame_times_draw() {
        let lines = [
            "74 frames a second, 3.2 ms each to prepare".to_string(),
            "Example Graphics, Vulkan".to_string(),
            "Quality Automatic: Medium, 80%".to_string(),
        ];
        let ctx = egui::Context::default();
        crate::theme::install(&ctx, crate::theme::MIDNIGHT, true);
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 800.0))),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| frame_times(ui, STRIP_HEIGHT, &lines));
            output.textures_delta.clear();
        }
        let rect = ctx.memory(|m| m.area_rect(egui::Id::unique("frame times"))).expect("drawn");
        assert!((rect.right() - (1280.0 - INSET)).abs() < 1.0, "{rect:?}");
        assert!(rect.top() >= STRIP_HEIGHT, "{rect:?}");
    }

    /// The news card draws under the strip, centred, inside a narrow
    /// window too, in each theme.
    #[test]
    fn the_news_card_draws() {
        let news = News {
            title: "Hipparchus 0.2.0 is out, with the Extended star pack".into(),
            detail: "You have 0.1.0. Its release page says what is new, and has the downloads.".into(),
            key: "What's new".into(),
        };
        for palette in crate::theme::PALETTES {
            for width in [1280.0, 400.0] {
                let ctx = egui::Context::default();
                crate::theme::install(&ctx, palette, true);
                for _ in 0..2 {
                    let input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 800.0))),
                        ..Default::default()
                    };
                    let mut output = ctx.run_ui(input, |ui| {
                        let out = news_card(ui, &news, STRIP_HEIGHT);
                        assert!(!out.open && !out.close);
                    });
                    output.textures_delta.clear();
                }
                let rect = ctx.memory(|m| m.area_rect(egui::Id::unique("news card"))).expect("drawn");
                assert!(rect.top() >= STRIP_HEIGHT && rect.left() >= 0.0 && rect.right() <= width, "{rect:?}");
                assert!((rect.center().x - width / 2.0).abs() < 1.0, "{rect:?}");
            }
        }
    }
}
