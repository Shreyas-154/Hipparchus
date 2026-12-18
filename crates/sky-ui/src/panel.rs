// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The settings panel: the right dock, made from the declarations in
//! `settings`. Two tabs, your profile and the display; a search across
//! both. Each setting is one row: its name on the left, its control on
//! the right (or beneath, for sliders and long lists). Every change
//! applies at once, and a dot beside a changed setting puts it back.

use crate::settings::{
    Experience, FileKind, Kind, NumberSpec, SPECS, SYSTEM_ZONE, Section, Settings, Spec, Unit, Units, Value,
};
use crate::theme::{CONTROL_HEIGHT, Role, palette, size};
use crate::widgets::{self, Icon, State};
use egui::{Align2, Key, RichText, Sense, Stroke, Ui, pos2, vec2};

/// The panel's width when first opened, and the range it can be dragged
/// to (DESIGN.md section 3).
const WIDTH: f32 = 340.0;
const WIDTHS: std::ops::RangeInclusive<f32> = 280.0..=480.0;
/// Room left of each label for the mark of a changed setting.
const GUTTER: f32 = 12.0;
/// Width of text fields in the control column.
const FIELD: f32 = 160.0;
/// Width of number fields beside a slider.
const NUMBER: f32 = 84.0;
/// Time zones listed for a search at once.
const ZONE_MATCHES: usize = 8;
/// Height of a town or city in the place search's list.
const PLACE_ROW: f32 = 40.0;

/// The three tabs, in the order of how often each is needed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    /// What the sky shows.
    #[default]
    Sky,
    /// Where you are, your sky, you, and formats.
    Profile,
    /// Sound and the interface.
    App,
}

impl Tab {
    const ALL: [(Tab, &'static str); 3] = [(Tab::Sky, "Sky"), (Tab::Profile, "Profile"), (Tab::App, "App")];

    fn sections(self) -> &'static [Section] {
        match self {
            Tab::Sky => {
                &[Section::Objects, Section::Names, Section::Lines, Section::Horizon, Section::Light, Section::View]
            }
            Tab::Profile => &[Section::Location, Section::YourSky, Section::You, Section::Formats],
            Tab::App => &[Section::Sound, Section::Interface],
        }
    }
}

/// Where finding the computer's location has got to.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum LocationStatus {
    #[default]
    Idle,
    Finding,
    /// Found and applied; `rough` when Windows could only guess from the
    /// internet address.
    Found {
        text: String,
        rough: bool,
    },
    /// Not found; `settings` when Windows' location settings would fix it.
    Failed {
        text: String,
        settings: bool,
    },
    /// This computer's system offers no location service Hipparchus uses.
    Unsupported,
}

/// What finding your location does, for its key's tooltip.
pub const FIND_HELP: &str = "Asks Windows where this computer is: by GPS if it has one, else by \
     nearby Wi-Fi networks, else by its internet address. Windows may ask Microsoft's location \
     service; Hipparchus sends nothing itself.";

/// Words that bring the location finder up in a search.
/// Words that find the key to run the first-run setup again.
const SETUP_WORDS: &str = "run the setup again first-run welcome onboarding start over";
const FIND_WORDS: &str = "find my location detect gps wi-fi wifi where am i";
/// Words that bring the place search up in a search.
const PLACE_WORDS: &str = "place search town city village country move";

/// A town or city the place search found, as its list shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlaceRow {
    /// "Mumbai", or "Mumbai (Bombay)" when found by another name.
    pub title: String,
    /// "Maharashtra, India · 19.0728° N, 72.8826° E · 8 m"
    pub detail: String,
}

/// What the place search has for a query.
#[derive(Clone, Debug, PartialEq)]
pub enum PlaceAnswer {
    Rows(Vec<PlaceRow>),
    /// The list is still being read; ask again shortly.
    Reading,
    /// There is no list to search, and why.
    Unavailable(String),
}

/// The state the panel keeps between frames.
#[derive(Default)]
pub struct SettingsPanel {
    pub open: bool,
    pub tab: Tab,
    query: String,
    zone_open: bool,
    zone_query: String,
    zones: Option<Vec<String>>,
    confirm_reset: bool,
    places: PlaceSearch,
}

/// The search for a town or city to observe from, shared by the settings
/// panel and the first-run setup.
#[derive(Default)]
pub struct PlaceSearch {
    pub query: String,
    /// The query the answer is for, and the answer.
    answer: Option<(String, PlaceAnswer)>,
    /// Put the cursor in the field next frame.
    pub focus: bool,
}

impl PlaceSearch {
    /// The field and, under it, what it finds, each line `gutter` in from
    /// the left. Returns the place chosen: its position in what
    /// `find_place` returned.
    pub fn show(&mut self, ui: &mut Ui, gutter: f32, find_place: &mut dyn FnMut(&str) -> PlaceAnswer) -> Option<usize> {
        let p = palette();
        let id = ui.scope_id().with("place search");
        let mut enter = false;
        ui.horizontal(|ui| {
            ui.add_space(gutter);
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .id(id)
                    .hint_text("Search towns and cities")
                    .char_limit(80)
                    .desired_width(f32::INFINITY)
                    .font(Role::Body.font(size::MD))
                    .margin(egui::Margin { left: 26, right: 8, top: 5, bottom: 5 }),
            );
            widgets::paint_icon(ui, pos2(field.rect.left() + 14.0, field.rect.center().y), Icon::Search, p.text_dim);
            if std::mem::take(&mut self.focus) {
                field.request_focus();
                field.scroll_to_me(Some(egui::Align::TOP));
            }
            enter = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if field.has_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
                self.query.clear();
            }
        });
        let query = self.query.trim().to_string();
        if query.is_empty() {
            self.answer = None;
            ui.add_space(6.0);
            return None;
        }
        let stale = self.answer.as_ref().is_none_or(|(q, a)| *q != query || *a == PlaceAnswer::Reading);
        if stale {
            self.answer = Some((query.clone(), find_place(&query)));
        }
        let answer = self.answer.as_ref().map(|(_, a)| a.clone());
        let line = |ui: &mut Ui, text: &str| {
            ui.horizontal_top(|ui| {
                ui.add_space(gutter);
                ui.add(egui::Label::new(RichText::new(text).font(Role::Body.font(size::SM)).color(p.text_dim)).wrap());
            });
        };
        let mut picked = None;
        match answer {
            Some(PlaceAnswer::Reading) | None => {
                line(ui, "Reading the list of towns and cities\u{2026}");
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
            }
            Some(PlaceAnswer::Unavailable(why)) => line(ui, &why),
            Some(PlaceAnswer::Rows(rows)) if rows.is_empty() => {
                line(ui, "No town or city of that name. Check the spelling, or type the coordinates in Settings.");
            }
            Some(PlaceAnswer::Rows(rows)) => {
                for (i, row) in rows.iter().enumerate() {
                    if place_row(ui, row, gutter) || (enter && i == 0) {
                        picked = Some(i);
                    }
                }
            }
        }
        if picked.is_some() {
            self.query.clear();
            self.answer = None;
        }
        ui.add_space(6.0);
        picked
    }
}

/// What the panel needs to know from the app.
pub struct PanelContext<'a> {
    /// Values from the files that could not be used as written.
    pub problems: &'a [String],
    /// The settings folder, shown at the foot of the panel.
    pub folder: &'a str,
    /// Why the last save failed, if it did.
    pub save_error: Option<&'a str>,
    /// The time zone "system" stands for, to show beside it.
    pub system_zone: Option<&'a str>,
    /// Where finding the computer's location has got to.
    pub location: &'a LocationStatus,
    /// Settings this build does not offer, by path ("interface.updates"):
    /// left out of the panel and its search.
    pub hidden: &'a [&'a str],
}

/// What the user asked for that the panel cannot do itself.
#[derive(Debug, Default)]
pub struct PanelActions {
    /// Copy the current view into the starting view.
    pub use_current_view: bool,
    /// Ask Windows where the computer is.
    pub find_location: bool,
    /// Open Windows' location settings.
    pub open_location_settings: bool,
    /// Move to this town or city: its place in the place search's answer.
    pub place: Option<usize>,
    /// The place search is showing, so its list will be wanted.
    pub wants_places: bool,
    /// Open the first-run setup again.
    pub run_setup: bool,
}

impl SettingsPanel {
    /// Opens the panel at the place search, with the cursor in it.
    pub fn search_places(&mut self) {
        self.open = true;
        self.tab = Tab::Profile;
        self.query.clear();
        self.places.focus = true;
    }

    /// Starts the place search with `text` typed into it.
    pub fn prefill_place(&mut self, text: &str) {
        self.places.query = text.to_string();
    }

    /// Draws the panel if it is open. Edits go straight into `settings`;
    /// `find_place` answers the place search as the user types.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        settings: &mut Settings,
        cx: &PanelContext,
        find_place: &mut dyn FnMut(&str) -> PlaceAnswer,
    ) -> PanelActions {
        let p = palette();
        let mut actions = PanelActions::default();
        let frame = egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0, p.rule)).inner_margin(egui::Margin {
            left: 8,
            right: 14,
            top: 10,
            bottom: 8,
        });
        let mut open = self.open;
        egui::Panel::right("settings")
            .resizable(true)
            .default_size(WIDTH)
            .size_range(WIDTHS)
            .frame(frame)
            .show_separator_line(false)
            .show_collapsible(ui, &mut open, |ui| {
                self.contents(ui, settings, cx, &mut actions, find_place);
            });
        self.open = open && self.open;
        actions
    }

    fn contents(
        &mut self,
        ui: &mut Ui,
        settings: &mut Settings,
        cx: &PanelContext,
        actions: &mut PanelActions,
        find_place: &mut dyn FnMut(&str) -> PlaceAnswer,
    ) {
        let p = palette();
        ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
        ui.horizontal(|ui| {
            ui.add_space(GUTTER);
            ui.label(RichText::new("Settings").font(Role::Display.font(size::XL)).color(p.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::icon_button(ui, Icon::Close, "Close settings (Esc)").clicked() {
                    self.open = false;
                }
            });
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(GUTTER);
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text("Search all settings")
                    .desired_width(f32::INFINITY)
                    .font(Role::Body.font(size::MD))
                    .margin(egui::Margin { left: 26, right: 8, top: 5, bottom: 5 }),
            );
            widgets::paint_icon(ui, pos2(field.rect.left() + 14.0, field.rect.center().y), Icon::Search, p.text_dim);
        });
        let searching = !self.query.trim().is_empty();
        ui.add_space(8.0);
        if !searching {
            self.tabs(ui);
        }

        if let Some(error) = cx.save_error {
            notice(ui, State::NoGo, &format!("Settings could not be saved: {error}"));
        }
        if !cx.problems.is_empty() && !searching {
            notice(
                ui,
                State::Caution,
                "Some values in the settings files could not be used; their defaults are in use:",
            );
            for problem in cx.problems {
                ui.horizontal_top(|ui| {
                    ui.add_space(GUTTER + 26.0);
                    ui.add(
                        egui::Label::new(RichText::new(problem).font(Role::Body.font(size::SM)).color(p.text_dim))
                            .wrap(),
                    );
                });
            }
        }

        let inline_help = settings.profile.you.experience == Experience::Beginner;
        let query = self.query.clone();
        let sections: Vec<Section> = if searching { Section::ALL.to_vec() } else { self.tab.sections().to_vec() };
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            // Room for the scroll bar; nothing in a row may be wider, or
            // the panel would grow to fit it.
            ui.set_max_width(ui.available_width() - 8.0);
            let mut first = true;
            for section in sections {
                let specs: Vec<&Spec> = SPECS
                    .iter()
                    .filter(|s| s.section == section && s.matches(&query) && !cx.hidden.contains(&s.path().as_str()))
                    .collect();
                let asked = |words: &str| {
                    section == Section::Location
                        && !query.trim().is_empty()
                        && words.contains(query.trim().to_lowercase().as_str())
                };
                let (finder_matches, places_match) = (asked(FIND_WORDS), asked(PLACE_WORDS));
                let setup_matches = section == Section::You
                    && !query.trim().is_empty()
                    && SETUP_WORDS.contains(query.trim().to_lowercase().as_str());
                if specs.is_empty() && !finder_matches && !places_match && !setup_matches {
                    continue;
                }
                ui.add_space(if first { 8.0 } else { 18.0 });
                first = false;
                ui.horizontal(|ui| {
                    ui.add_space(GUTTER);
                    widgets::caption(ui, section.title());
                });
                ui.add_space(2.0);
                if section == Section::Location && (query.trim().is_empty() || finder_matches) {
                    let asked = location_finder(ui, cx.location, GUTTER);
                    actions.find_location |= asked.find;
                    actions.open_location_settings |= asked.open_settings;
                }
                if section == Section::Location && (query.trim().is_empty() || places_match) {
                    self.place_finder(ui, actions, find_place);
                }
                for spec in specs {
                    self.row(ui, spec, settings, cx, inline_help);
                }
                if section == Section::You && (query.trim().is_empty() || setup_matches) {
                    ui.horizontal(|ui| {
                        ui.add_space(GUTTER);
                        if widgets::text_button(ui, "Run the setup again")
                            .on_hover_text(
                                "Your name, your place, how well you know the sky and the stars you want, step by step",
                            )
                            .clicked()
                        {
                            actions.run_setup = true;
                        }
                    });
                }
                if section == Section::View {
                    ui.horizontal(|ui| {
                        ui.add_space(GUTTER);
                        if widgets::text_button(ui, "Use the current view")
                            .on_hover_text("Start where the view points now")
                            .clicked()
                        {
                            actions.use_current_view = true;
                        }
                    });
                }
            }
            if first {
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.add_space(GUTTER);
                    ui.label(
                        RichText::new("No setting matches that search.")
                            .font(Role::Body.font(size::MD))
                            .color(p.text_dim),
                    );
                });
            }
            self.footer(ui, settings, cx);
        });
    }

    fn tabs(&mut self, ui: &mut Ui) {
        let p = palette();
        let font = Role::Body.font(size::MD);
        let row = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(GUTTER + 8.0);
            for (tab, name) in Tab::ALL {
                let galley = ui.painter().layout_no_wrap(name.to_string(), font.clone(), p.text);
                let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 24.0, 30.0), Sense::click());
                let chosen = self.tab == tab;
                let colour = if chosen || response.hovered() { p.text } else { p.text_dim };
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, name, font.clone(), colour);
                if chosen {
                    let bar = egui::Rect::from_min_max(
                        pos2(rect.left() + 6.0, rect.bottom() - 2.0),
                        pos2(rect.right() - 6.0, rect.bottom()),
                    );
                    ui.painter().rect_filled(bar, 0.0, p.now);
                }
                if response.clicked() {
                    self.tab = tab;
                }
            }
        });
        let y = row.response.rect.bottom();
        let full = ui.max_rect();
        ui.painter().line_segment([pos2(full.left(), y), pos2(full.right(), y)], Stroke::new(1.0, p.rule));
    }

    fn footer(&mut self, ui: &mut Ui, settings: &mut Settings, cx: &PanelContext) {
        let p = palette();
        ui.add_space(22.0);
        let full = ui.max_rect();
        let y = ui.cursor().top();
        ui.painter().line_segment([pos2(full.left(), y), pos2(full.right(), y)], Stroke::new(1.0, p.rule));
        ui.add_space(8.0);
        ui.horizontal_top(|ui| {
            ui.add_space(GUTTER);
            ui.add(
                egui::Label::new(
                    RichText::new(format!("Saved as profile.toml and config.toml in {}", cx.folder))
                        .font(Role::Body.font(size::SM))
                        .color(p.text_dim),
                )
                .wrap(),
            );
        });
        if self.confirm_reset {
            ui.horizontal_top(|ui| {
                ui.add_space(GUTTER);
                ui.add(
                    egui::Label::new(
                        RichText::new("Put every display setting back to its default? Your profile is kept.")
                            .font(Role::Body.font(size::SM))
                            .color(p.text),
                    )
                    .wrap(),
                );
            });
            ui.horizontal(|ui| {
                ui.add_space(GUTTER);
                if widgets::key(ui, "Reset", true).clicked() {
                    for spec in SPECS.iter().filter(|s| s.file() == FileKind::Config) {
                        spec.reset(settings);
                    }
                    self.confirm_reset = false;
                }
                if widgets::key(ui, "Keep them", false).clicked() {
                    self.confirm_reset = false;
                }
            });
        } else {
            ui.horizontal(|ui| {
                ui.add_space(GUTTER);
                if widgets::text_button(ui, "Reset display settings").clicked() {
                    self.confirm_reset = true;
                }
            });
        }
        ui.add_space(12.0);
    }

    /// One setting: the mark if changed, its name, its control and, for a
    /// beginner, its help.
    fn row(&mut self, ui: &mut Ui, spec: &Spec, settings: &mut Settings, cx: &PanelContext, inline_help: bool) {
        let p = palette();
        let before = (spec.get)(settings);
        let mut value = before.clone();
        let units = settings.profile.formats.units;
        let changed = !spec.is_default(settings);
        let label_font = Role::Body.font(size::MD);
        let label_width = ui.painter().layout_no_wrap(spec.label.to_string(), label_font.clone(), p.text).size().x;
        let room = ui.available_width() - GUTTER - label_width - 16.0;
        // A choice whose options do not fit beside the name goes beneath it.
        let choice_inline = match spec.kind {
            Kind::Choice(options) => segmented_width(ui, options) <= room,
            _ => true,
        };

        let mut reset = false;
        ui.horizontal(|ui| {
            ui.set_min_height(CONTROL_HEIGHT + 4.0);
            ui.spacing_mut().item_spacing.x = 8.0;
            let (mark, response) = ui.allocate_exact_size(
                vec2(GUTTER - 8.0, CONTROL_HEIGHT),
                if changed { Sense::click() } else { Sense::hover() },
            );
            if changed {
                let radius = if response.hovered() { 3.5 } else { 2.5 };
                ui.painter().circle_filled(mark.center(), radius, p.now);
                reset = response
                    .on_hover_text(format!("Changed. Click to put back to {}.", describe_default(spec)))
                    .clicked();
            }
            let label = ui.add(
                egui::Label::new(RichText::new(spec.label).font(label_font.clone()).color(p.text))
                    .selectable(false)
                    .sense(Sense::hover()),
            );
            if !inline_help {
                label.on_hover_text(spec.help);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.beside(ui, spec, &mut value, units, cx, choice_inline);
            });
        });
        self.beneath(ui, spec, &mut value, choice_inline);
        if inline_help {
            ui.horizontal_top(|ui| {
                ui.add_space(GUTTER);
                ui.add(
                    egui::Label::new(RichText::new(spec.help).font(Role::Body.font(size::SM)).color(p.text_dim)).wrap(),
                );
            });
            ui.add_space(4.0);
        }
        if reset {
            spec.reset(settings);
        } else if value != before
            && let Ok((value, _)) = spec.validate(value)
        {
            (spec.set)(settings, value);
        }
    }

    /// The control at the right of a setting's name. Laid out right to
    /// left, so the rightmost part comes first.
    fn beside(
        &mut self,
        ui: &mut Ui,
        spec: &Spec,
        value: &mut Value,
        units: Units,
        cx: &PanelContext,
        choice_inline: bool,
    ) {
        let p = palette();
        match (&spec.kind, value) {
            (Kind::Toggle, Value::Bool(on)) => {
                widgets::switch(ui, on);
            }
            (Kind::Choice(options), Value::Text(t)) if choice_inline => {
                widgets::segmented(ui, t, options);
            }
            (Kind::Text { max_chars, hint }, Value::Text(t)) => {
                ui.add_sized(
                    [FIELD, CONTROL_HEIGHT],
                    egui::TextEdit::singleline(t)
                        .hint_text(*hint)
                        .char_limit(*max_chars)
                        .font(Role::Body.font(size::MD))
                        .margin(vec2(8.0, 4.0)),
                );
            }
            (Kind::Number(n), Value::Number(x)) => {
                if let Some(optional) = n.optional
                    && *x == 0.0
                {
                    if widgets::text_button(ui, "Set").clicked() {
                        *x = optional.initial;
                    }
                    ui.label(RichText::new(optional.unset).font(Role::Body.font(size::MD)).color(p.text_dim));
                } else {
                    if let Some(optional) = n.optional
                        && widgets::icon_button(ui, Icon::Close, &format!("Clear: {}", optional.unset.to_lowercase()))
                            .clicked()
                    {
                        *x = 0.0;
                        return;
                    }
                    let width = if graduated(n) { NUMBER } else { 120.0 };
                    number_field(ui, n, x, units, width);
                }
            }
            (Kind::TimeZone, Value::Text(t)) => {
                let action = if self.zone_open { "Done" } else { "Change" };
                if widgets::text_button(ui, action).clicked() {
                    self.zone_open = !self.zone_open;
                    self.zone_query.clear();
                }
                let (shown, full) = if t == SYSTEM_ZONE {
                    let city = cx.system_zone.map(city).unwrap_or_default();
                    (
                        if city.is_empty() { "System".to_string() } else { format!("System ({city})") },
                        cx.system_zone.unwrap_or("System").to_string(),
                    )
                } else {
                    (city(t), t.clone())
                };
                ui.label(RichText::new(shown).font(Role::Body.font(size::MD)).color(p.text)).on_hover_text(full);
            }
            _ => {}
        }
    }

    /// What goes beneath a setting's name: a slider, a long list, or the
    /// time zone finder.
    fn beneath(&mut self, ui: &mut Ui, spec: &Spec, value: &mut Value, choice_inline: bool) {
        let p = palette();
        match (&spec.kind, value) {
            (Kind::Choice(options), Value::Text(t)) if !choice_inline => {
                ui.horizontal(|ui| {
                    ui.add_space(GUTTER);
                    let selected = options.iter().find(|(k, _)| k == t).map_or(t.as_str(), |(_, l)| l).to_string();
                    egui::ComboBox::from_id_salt(spec.path())
                        .selected_text(RichText::new(selected).font(Role::Body.font(size::MD)).color(p.text))
                        .width(ui.available_width() - 4.0)
                        .height(CONTROL_HEIGHT)
                        .show_ui(ui, |ui| {
                            for (key, label) in *options {
                                let text = RichText::new(*label).font(Role::Body.font(size::MD)).color(p.text);
                                if ui.add(egui::Button::selectable(t == key, text)).clicked() {
                                    *t = (*key).to_string();
                                }
                            }
                        });
                });
                ui.add_space(2.0);
            }
            (Kind::Number(n), Value::Number(x)) if graduated(n) && !(n.optional.is_some() && *x == 0.0) => {
                ui.horizontal(|ui| {
                    // The slider's own margin lines its track up with the names.
                    ui.add_space(GUTTER - 6.0);
                    let width = ui.available_width();
                    widgets::slider(ui, x, n.min, n.max, n.step, width).on_hover_text(spec.help);
                });
                if let Some(describe) = n.describe {
                    ui.horizontal(|ui| {
                        ui.add_space(GUTTER);
                        ui.label(RichText::new(describe(*x)).font(Role::Body.font(size::SM)).color(p.text_dim));
                    });
                }
                ui.add_space(2.0);
            }
            (Kind::TimeZone, Value::Text(t)) if self.zone_open => {
                self.zone_finder(ui, t);
            }
            _ => {}
        }
    }

    /// The place search: type a town or city, choose it, and the profile
    /// moves there. The list is on this computer; nothing is sent.
    fn place_finder(
        &mut self,
        ui: &mut Ui,
        actions: &mut PanelActions,
        find_place: &mut dyn FnMut(&str) -> PlaceAnswer,
    ) {
        actions.wants_places = true;
        if let Some(i) = self.places.show(ui, GUTTER, find_place) {
            actions.place = Some(i);
        }
    }

    fn zone_finder(&mut self, ui: &mut Ui, value: &mut String) {
        let p = palette();
        ui.horizontal(|ui| {
            ui.add_space(GUTTER);
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.zone_query)
                    .hint_text("Type a city, such as Tokyo")
                    .desired_width(f32::INFINITY)
                    .font(Role::Body.font(size::MD))
                    .margin(egui::Margin { left: 26, right: 8, top: 5, bottom: 5 }),
            );
            widgets::paint_icon(ui, pos2(field.rect.left() + 14.0, field.rect.center().y), Icon::Search, p.text_dim);
        });
        let query = self.zone_query.trim().to_lowercase().replace(' ', "_");
        let mut options: Vec<(String, String)> = Vec::new();
        if value != SYSTEM_ZONE {
            options.push((SYSTEM_ZONE.to_string(), "This computer's time zone".to_string()));
        }
        if !query.is_empty() {
            let zones = self.zones.get_or_insert_with(crate::format::zone_names);
            options.extend(
                zones
                    .iter()
                    .filter(|z| z.to_lowercase().contains(&query))
                    .take(ZONE_MATCHES)
                    .map(|z| (z.clone(), z.replace('_', " "))),
            );
            if options.len() <= usize::from(value != SYSTEM_ZONE) {
                ui.horizontal(|ui| {
                    ui.add_space(GUTTER);
                    ui.label(RichText::new("No zone matches.").font(Role::Body.font(size::SM)).color(p.text_dim));
                });
            }
        }
        let mut picked = None;
        for (zone, label) in options {
            ui.horizontal(|ui| {
                ui.add_space(GUTTER);
                let width = ui.available_width();
                let (rect, response) = ui.allocate_exact_size(vec2(width, CONTROL_HEIGHT), Sense::click());
                if response.hovered() {
                    ui.painter().rect_filled(rect, 0.0, p.surface_hover);
                }
                ui.painter().text(
                    pos2(rect.left() + 8.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    label,
                    Role::Body.font(size::MD),
                    if response.hovered() { p.text } else { p.text_dim },
                );
                if response.clicked() {
                    picked = Some(zone.clone());
                }
            });
        }
        if let Some(zone) = picked {
            *value = zone;
            self.zone_open = false;
            self.zone_query.clear();
        }
        ui.add_space(4.0);
    }
}

/// What the location key asks for.
#[derive(Debug, Default)]
pub struct FinderResponse {
    /// Ask Windows where the computer is.
    pub find: bool,
    /// Open Windows' location settings.
    pub open_settings: bool,
}

/// The key that finds the computer's location, and what came of it, each
/// line `gutter` in from the left. Shared by the settings panel and the
/// first-run setup.
pub fn location_finder(ui: &mut Ui, status: &LocationStatus, gutter: f32) -> FinderResponse {
    let mut out = FinderResponse::default();
    let p = palette();
    let finding = *status == LocationStatus::Finding;
    let unsupported = *status == LocationStatus::Unsupported;
    ui.horizontal(|ui| {
        ui.add_space(gutter);
        let label = if finding { "Finding\u{2026}" } else { "Find my location" };
        let key = ui.add_enabled_ui(!finding && !unsupported, |ui| widgets::key(ui, label, false)).inner;
        if key.on_hover_text(FIND_HELP).clicked() {
            out.find = true;
        }
    });
    let line = |ui: &mut Ui, state: Option<State>, text: &str, colour| {
        ui.horizontal_top(|ui| {
            ui.add_space(gutter);
            if let Some(state) = state {
                let (rect, _) = ui.allocate_exact_size(vec2(12.0, 16.0), Sense::hover());
                widgets::state_square(ui, rect.center(), state);
            }
            ui.add(egui::Label::new(RichText::new(text).font(Role::Body.font(size::SM)).color(colour)).wrap());
        });
    };
    match status {
        LocationStatus::Idle => {
            line(ui, None, "Windows finds it by GPS or nearby Wi-Fi; Hipparchus sends nothing.", p.text_dim);
        }
        LocationStatus::Finding => line(ui, None, "Asking Windows where this computer is.", p.text_dim),
        LocationStatus::Found { text, rough } => {
            line(ui, Some(if *rough { State::Caution } else { State::Go }), text, p.text);
        }
        LocationStatus::Failed { text, settings } => {
            line(ui, Some(State::NoGo), text, p.text);
            if *settings {
                ui.horizontal(|ui| {
                    ui.add_space(gutter);
                    if widgets::text_button(ui, "Open Windows location settings").clicked() {
                        out.open_settings = true;
                    }
                });
            }
        }
        LocationStatus::Unsupported => {
            line(
                ui,
                None,
                "Finding your location works on Windows only for now. Search for your town below, or type \
                 your coordinates.",
                p.text_dim,
            );
        }
    }
    ui.add_space(6.0);
    out
}

/// One town or city in the place search's list; true when clicked.
fn place_row(ui: &mut Ui, row: &PlaceRow, gutter: f32) -> bool {
    let p = palette();
    ui.horizontal(|ui| {
        ui.add_space(gutter);
        let width = ui.available_width();
        let (rect, response) = ui.allocate_exact_size(vec2(width, PLACE_ROW), Sense::click());
        let hovered = response.hovered();
        if hovered {
            ui.painter().rect_filled(rect, 0.0, p.surface_hover);
        }
        let width = rect.width() - 16.0;
        let title = crate::search::one_line(ui, &row.title, Role::Body.font(size::MD), p.text, width);
        let colour = if hovered { p.text } else { p.text_dim };
        let detail = crate::search::one_line(ui, &row.detail, Role::Body.font(size::SM), colour, width);
        ui.painter().galley(pos2(rect.left() + 8.0, rect.top() + 4.0), title, p.text);
        ui.painter().galley(pos2(rect.left() + 8.0, rect.bottom() - 4.0 - detail.size().y), detail, colour);
        response.on_hover_text(format!("Show the sky from {}", row.title)).clicked()
    })
    .inner
}

/// The last part of a zone's name, as a place: "Asia/Kolkata" → "Kolkata".
fn city(zone: &str) -> String {
    zone.rsplit('/').next().unwrap_or(zone).replace('_', " ")
}

/// True for numbers shown with a slider: short ranges, not coordinates.
fn graduated(n: &NumberSpec) -> bool {
    (n.max - n.min) / n.step <= 400.0 && !matches!(n.unit, Unit::Latitude | Unit::Longitude | Unit::Height)
}

/// The width a segmented control of these options would take.
fn segmented_width(ui: &Ui, options: &[(&str, &str)]) -> f32 {
    let font = Role::Body.font(size::MD);
    options
        .iter()
        .map(|(_, label)| {
            ui.painter().layout_no_wrap((*label).to_string(), font.clone(), palette().text).size().x + 20.0
        })
        .sum()
}

/// A number field. Heights follow the profile's units; fractions show as
/// percentages.
fn number_field(ui: &mut Ui, n: &NumberSpec, x: &mut f64, units: Units, width: f32) {
    let (factor, suffix) = match n.unit {
        Unit::Height if units == Units::Imperial => (1.0 / 0.3048, " ft"),
        Unit::Height => (1.0, " m"),
        Unit::Percent => (100.0, "%"),
        Unit::Times => (1.0, "×"),
        Unit::Degrees | Unit::Latitude | Unit::Longitude => (1.0, "°"),
        Unit::Years => (1.0, " years"),
        Unit::Magnitude | Unit::None => (1.0, ""),
    };
    let mut shown = *x * factor;
    let decimals = if factor == 100.0 { n.decimals.saturating_sub(2) } else { n.decimals };
    let field = ui.add_sized(
        [width, CONTROL_HEIGHT],
        egui::DragValue::new(&mut shown)
            .range(n.min * factor..=n.max * factor)
            .speed(n.step * factor)
            .fixed_decimals(decimals)
            .suffix(suffix),
    );
    if field.changed() {
        *x = (shown / factor).clamp(n.min, n.max);
    }
}

/// A short line with a state square.
fn notice(ui: &mut Ui, state: State, text: &str) {
    ui.horizontal_top(|ui| {
        ui.add_space(GUTTER);
        let (rect, _) = ui.allocate_exact_size(vec2(14.0, 18.0), Sense::hover());
        widgets::state_square(ui, rect.center(), state);
        ui.add(egui::Label::new(RichText::new(text).font(Role::Body.font(size::SM)).color(palette().text)).wrap());
    });
}

fn describe_default(spec: &Spec) -> String {
    match (spec.default_value(), &spec.kind) {
        (Value::Bool(true), _) => "on".into(),
        (Value::Bool(false), _) => "off".into(),
        (Value::Text(t), Kind::Choice(options)) => {
            options.iter().find(|(k, _)| *k == t).map_or(t.clone(), |(_, label)| (*label).to_string())
        }
        (Value::Text(t), _) if t.is_empty() => "empty".into(),
        (Value::Text(t), _) if t == SYSTEM_ZONE => "this computer's time zone".into(),
        (Value::Text(t), _) => t,
        (Value::Number(x), Kind::Number(n)) if n.optional.is_some() && x == 0.0 => {
            n.optional.map_or(String::new(), |o| o.unset.to_lowercase())
        }
        (Value::Number(x), Kind::Number(n)) => format!("{x:.*}", n.decimals),
        (Value::Number(x), _) => x.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zone_names_read_as_places() {
        assert_eq!(city("Asia/Kolkata"), "Kolkata");
        assert_eq!(city("America/Argentina/Buenos_Aires"), "Buenos Aires");
        assert_eq!(city("UTC"), "UTC");
    }

    /// Runs the panel for a few frames on each tab, at each experience
    /// level and while searching, and checks drawing changes nothing.
    #[test]
    fn the_panel_draws_every_setting() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx, crate::theme::NIGHT, true);
        for experience in [Experience::Beginner, Experience::Expert] {
            let statuses = [
                LocationStatus::Finding,
                LocationStatus::Found { text: "Found within 35 m, by Wi-Fi.".into(), rough: false },
                LocationStatus::Failed { text: "Location is off.".into(), settings: true },
                LocationStatus::Unsupported,
            ];
            for (i, (tab, query)) in [
                (Tab::Sky, ""),
                (Tab::Profile, ""),
                (Tab::App, ""),
                (Tab::Profile, "zone"),
                (Tab::Sky, "gps"),
                (Tab::Profile, ""),
                (Tab::Profile, ""),
                (Tab::Sky, "town"),
            ]
            .into_iter()
            .enumerate()
            {
                let mut settings = Settings::default();
                settings.profile.you.experience = experience;
                settings.profile.sky.limit = 5.5;
                let mut panel = SettingsPanel {
                    open: true,
                    tab,
                    query: query.into(),
                    zone_open: true,
                    places: PlaceSearch { query: "spring".into(), ..Default::default() },
                    ..Default::default()
                };
                // Each kind of answer the place search can have.
                let answers = [
                    PlaceAnswer::Rows(vec![
                        PlaceRow {
                            title: "Springfield".into(),
                            detail: "Illinois, United States \u{b7} 39.8017\u{b0} N, 89.6437\u{b0} W \u{b7} 180 m"
                                .into(),
                        },
                        PlaceRow { title: "A very long name ".repeat(8), detail: "Somewhere ".repeat(12) },
                    ]),
                    PlaceAnswer::Rows(Vec::new()),
                    PlaceAnswer::Reading,
                    PlaceAnswer::Unavailable("The list of towns and cities is not installed.".into()),
                ];
                let mut find_place = |_: &str| answers[i % answers.len()].clone();
                let cx = PanelContext {
                    problems: &["config.toml: display.sparkle is not a setting Hipparchus knows; ignored".into()],
                    folder: "C:\\Users\\someone\\AppData\\Roaming\\Hipparchus",
                    save_error: Some("disk full"),
                    system_zone: Some("Europe/London"),
                    location: &statuses[i % statuses.len()],
                    hidden: &["interface.updates"],
                };
                let before = settings.clone();
                for _ in 0..2 {
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 4000.0))),
                        ..Default::default()
                    };
                    let mut output = ctx.run_ui(input, |ui| {
                        let actions = panel.show(ui, &mut settings, &cx, &mut find_place);
                        assert!(actions.place.is_none(), "nothing is chosen without a click");
                    });
                    output.textures_delta.clear();
                }
                assert!(panel.open);
                assert_eq!(settings, before, "drawing changes nothing");
            }
        }
    }
}
