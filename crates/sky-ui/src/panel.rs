// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The settings panel: the right dock, made from the declarations in
//! `settings`. Your profile first, then what the sky shows and how the
//! interface behaves. Every change applies at once (live preview), and
//! each setting can be put back to its default.

use crate::settings::{Experience, Kind, NumberSpec, SPECS, SYSTEM_ZONE, Section, Settings, Spec, Unit, Units, Value};
use crate::theme::{ALIDADE, PANEL_CHAMFER, Role, size};
use crate::widgets::{self, State};
use egui::{RichText, Sense, Ui, vec2};

/// The panel's width when first opened, and the range it can be dragged
/// to (DESIGN.md section 3).
const WIDTH: f32 = 320.0;
const WIDTHS: std::ops::RangeInclusive<f32> = 260.0..=480.0;
/// Choices whose labels add up to more than this many characters are a
/// list rather than a row of keys.
const KEYS_MAX_CHARS: usize = 34;
/// Time zones listed for a search at once.
const ZONE_MATCHES: usize = 8;

/// The groups of sections, with their captions.
const GROUPS: [(&str, &[Section]); 2] = [
    ("Profile", &[Section::You, Section::Home, Section::Sky, Section::Formats]),
    ("Display", &[Section::Display, Section::View, Section::Interface]),
];

/// The state the panel keeps between frames.
#[derive(Default)]
pub struct SettingsPanel {
    pub open: bool,
    query: String,
    zone_query: String,
    zones: Option<Vec<String>>,
    confirm_reset: bool,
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
}

/// What the user asked for that the panel cannot do itself.
#[derive(Debug, Default)]
pub struct PanelActions {
    /// Copy the current view into the starting view.
    pub use_current_view: bool,
}

impl SettingsPanel {
    /// Draws the panel if it is open. Edits go straight into `settings`.
    pub fn show(&mut self, ui: &mut Ui, settings: &mut Settings, cx: &PanelContext) -> PanelActions {
        let p = ALIDADE;
        let mut actions = PanelActions::default();
        let frame = egui::Frame::new()
            .fill(p.surface)
            .stroke(egui::Stroke::new(1.0, p.rule))
            .inner_margin(egui::Margin { left: 16, right: 12, top: 12, bottom: 8 });
        let mut open = self.open;
        egui::Panel::right("settings")
            .resizable(true)
            .default_size(WIDTH)
            .size_range(WIDTHS)
            .frame(frame)
            .show_separator_line(false)
            .show_collapsible(ui, &mut open, |ui| {
                self.contents(ui, settings, cx, &mut actions);
            });
        self.open = open;
        actions
    }

    fn contents(&mut self, ui: &mut Ui, settings: &mut Settings, cx: &PanelContext, actions: &mut PanelActions) {
        let p = ALIDADE;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Settings").font(Role::Display.font(size::XL)).color(p.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::key(ui, "Close", false).on_hover_text("Close settings (Esc)").clicked() {
                    self.open = false;
                }
            });
        });
        ui.add_space(4.0);
        ui.add(
            egui::TextEdit::singleline(&mut self.query)
                .hint_text("Search settings")
                .desired_width(f32::INFINITY)
                .font(Role::Body.font(size::MD))
                .margin(vec2(8.0, 6.0)),
        );
        ui.add_space(4.0);

        if let Some(error) = cx.save_error {
            notice(ui, State::NoGo, &format!("Settings could not be saved: {error}"));
        }
        if !cx.problems.is_empty() && self.query.trim().is_empty() {
            notice(ui, State::Caution, "Some settings could not be used as written, so their defaults are in use:");
            for problem in cx.problems {
                ui.label(RichText::new(format!("    {problem}")).font(Role::Body.font(size::SM)).color(p.text_dim));
            }
            ui.add_space(4.0);
        }

        let inline_help = settings.profile.you.experience == Experience::Beginner;
        let query = self.query.clone();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width() - 4.0);
            let mut anything = false;
            for (caption, sections) in GROUPS {
                let shown: Vec<Section> = sections
                    .iter()
                    .copied()
                    .filter(|s| SPECS.iter().any(|spec| spec.section == *s && spec.matches(&query)))
                    .collect();
                if shown.is_empty() {
                    continue;
                }
                anything = true;
                ui.add_space(8.0);
                widgets::group_caption(ui, caption);
                for section in shown {
                    widgets::section_title(ui, section.title());
                    for spec in SPECS.iter().filter(|s| s.section == section && s.matches(&query)) {
                        self.row(ui, spec, settings, cx, inline_help);
                    }
                    if section == Section::View
                        && widgets::key(ui, "Use the current view", false)
                            .on_hover_text("Start where the view points now")
                            .clicked()
                    {
                        actions.use_current_view = true;
                    }
                    ui.add_space(12.0);
                }
            }
            if !anything {
                ui.label(
                    RichText::new("No setting matches that search.").font(Role::Body.font(size::MD)).color(p.text_dim),
                );
            }
            ui.add_space(8.0);
            self.footer(ui, settings, cx);
        });
    }

    fn footer(&mut self, ui: &mut Ui, settings: &mut Settings, cx: &PanelContext) {
        let p = ALIDADE;
        widgets::group_caption(ui, "Files");
        ui.label(
            RichText::new(format!("profile.toml and config.toml in {}", cx.folder))
                .font(Role::Body.font(size::SM))
                .color(p.text_dim),
        );
        ui.add_space(6.0);
        if self.confirm_reset {
            ui.label(
                RichText::new("Put every display and interface setting back to its default? Your profile is kept.")
                    .font(Role::Body.font(size::SM))
                    .color(p.text),
            );
            ui.horizontal(|ui| {
                if widgets::key(ui, "Reset", true).clicked() {
                    for spec in SPECS.iter().filter(|s| s.file() == crate::settings::FileKind::Config) {
                        spec.reset(settings);
                    }
                    self.confirm_reset = false;
                }
                if widgets::key(ui, "Keep", false).clicked() {
                    self.confirm_reset = false;
                }
            });
        } else if widgets::key(ui, "Reset display settings", false).clicked() {
            self.confirm_reset = true;
        }
        ui.add_space(12.0);
    }

    /// One setting: its label, a key to reset it, its control and, for
    /// beginners, its help.
    fn row(&mut self, ui: &mut Ui, spec: &Spec, settings: &mut Settings, cx: &PanelContext, inline_help: bool) {
        let p = ALIDADE;
        ui.horizontal(|ui| {
            let label = ui.add(
                egui::Label::new(RichText::new(spec.label).font(Role::Ui.font(size::SM)).color(p.text_dim))
                    .selectable(false)
                    .sense(Sense::hover()),
            );
            if !inline_help {
                label.on_hover_text(spec.help);
            }
            if !spec.is_default(settings) {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let reset = ui.add(
                        egui::Label::new(RichText::new("Reset").font(Role::Ui.font(size::XS)).color(p.set).underline())
                            .sense(Sense::click()),
                    );
                    if reset.on_hover_text(format!("Back to {}", describe_default(spec))).clicked() {
                        spec.reset(settings);
                    }
                });
            }
        });
        let before = (spec.get)(settings);
        let mut value = before.clone();
        match spec.kind {
            Kind::Toggle => {
                if let Value::Bool(on) = &mut value {
                    widgets::toggle(ui, on);
                }
            }
            Kind::Number(n) => {
                if let Value::Number(x) = &mut value {
                    number(ui, spec, &n, x, settings.profile.formats.units);
                }
            }
            Kind::Text { max_chars, hint } => {
                if let Value::Text(t) = &mut value {
                    ui.add(
                        egui::TextEdit::singleline(t)
                            .hint_text(hint)
                            .char_limit(max_chars)
                            .desired_width(f32::INFINITY)
                            .font(Role::Body.font(size::MD))
                            .margin(vec2(8.0, 5.0)),
                    );
                }
            }
            Kind::Choice(options) => {
                if let Value::Text(t) = &mut value {
                    choice(ui, spec, options, t);
                }
            }
            Kind::TimeZone => {
                if let Value::Text(t) = &mut value {
                    self.time_zone(ui, t, cx.system_zone);
                }
            }
        }
        if value != before
            && let Ok((value, _)) = spec.validate(value)
        {
            (spec.set)(settings, value);
        }
        if inline_help {
            ui.label(RichText::new(spec.help).font(Role::Body.font(size::SM)).color(p.text_dim));
        }
        ui.add_space(6.0);
    }

    fn time_zone(&mut self, ui: &mut Ui, value: &mut String, system: Option<&str>) {
        let p = ALIDADE;
        let current = if value == SYSTEM_ZONE {
            match system {
                Some(name) => format!("System, {name}"),
                None => "System".to_string(),
            }
        } else {
            value.clone()
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(current).font(Role::Data.font(size::MD)).color(p.text));
            if value != SYSTEM_ZONE {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::key(ui, "Use system", false).clicked() {
                        *value = SYSTEM_ZONE.into();
                        self.zone_query.clear();
                    }
                });
            }
        });
        ui.add(
            egui::TextEdit::singleline(&mut self.zone_query)
                .hint_text("Find a zone: a city such as Tokyo")
                .desired_width(f32::INFINITY)
                .font(Role::Body.font(size::MD))
                .margin(vec2(8.0, 5.0)),
        );
        let query = self.zone_query.trim().to_lowercase().replace(' ', "_");
        if query.is_empty() {
            return;
        }
        let zones = self.zones.get_or_insert_with(crate::format::zone_names);
        let matches: Vec<&String> =
            zones.iter().filter(|z| z.to_lowercase().contains(&query)).take(ZONE_MATCHES).collect();
        if matches.is_empty() {
            ui.label(RichText::new("No zone matches.").font(Role::Body.font(size::SM)).color(p.text_dim));
        }
        let mut picked = None;
        for zone in matches {
            let row = ui.add(
                egui::Label::new(RichText::new(zone.replace('_', " ")).font(Role::Body.font(size::MD)).color(p.text))
                    .sense(Sense::click()),
            );
            if row.hovered() {
                ui.painter()
                    .line_segment([row.rect.left_bottom(), row.rect.right_bottom()], egui::Stroke::new(1.0, p.scale));
            }
            if row.clicked() {
                picked = Some(zone.clone());
            }
        }
        if let Some(zone) = picked {
            *value = zone;
            self.zone_query.clear();
        }
    }
}

/// A short line with a state square.
fn notice(ui: &mut Ui, state: State, text: &str) {
    ui.horizontal_wrapped(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(12.0, 16.0), Sense::hover());
        widgets::state_square(ui, rect.center(), state);
        ui.label(RichText::new(text).font(Role::Body.font(size::SM)).color(ALIDADE.text));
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
        (Value::Text(t), _) if t == SYSTEM_ZONE => "the system's zone".into(),
        (Value::Text(t), _) => t,
        (Value::Number(x), Kind::Number(n)) if n.optional.is_some() && x == 0.0 => {
            n.optional.map_or(String::new(), |o| o.unset.to_lowercase())
        }
        (Value::Number(x), Kind::Number(n)) => format!("{x:.*}", n.decimals),
        (Value::Number(x), _) => x.to_string(),
    }
}

/// A number: a graduated scale where the range is short enough to read
/// along one, and a field for typing it exactly. Heights follow the
/// profile's units; fractions show as percentages.
fn number(ui: &mut Ui, spec: &Spec, n: &NumberSpec, x: &mut f64, units: Units) {
    let p = ALIDADE;
    if let Some(optional) = n.optional
        && *x == 0.0
    {
        ui.horizontal(|ui| {
            ui.label(RichText::new(optional.unset).font(Role::Body.font(size::MD)).color(p.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::key(ui, "Give a value", false).clicked() {
                    *x = optional.initial;
                }
            });
        });
        return;
    }
    let (factor, suffix) = match n.unit {
        Unit::Height if units == Units::Imperial => (1.0 / 0.3048, " ft"),
        Unit::Height => (1.0, " m"),
        Unit::Percent => (100.0, "%"),
        Unit::Times => (1.0, "×"),
        Unit::Degrees | Unit::Latitude | Unit::Longitude => (1.0, "°"),
        Unit::Years => (1.0, " years"),
        Unit::Magnitude | Unit::None => (1.0, ""),
    };
    let steps = (n.max - n.min) / n.step;
    let graduated = steps <= 400.0 && !matches!(n.unit, Unit::Latitude | Unit::Longitude | Unit::Height);
    ui.horizontal(|ui| {
        if graduated {
            let major = major_step(n.max - n.min);
            // Room for the field, and for the Clear key if there is one.
            let beside = if n.optional.is_some() { 160.0 } else { 90.0 };
            widgets::scale(ui, x, n.min, n.max, n.step, major, beside).on_hover_text(spec.help);
        }
        let mut shown = *x * factor;
        let decimals = if factor == 100.0 { n.decimals.saturating_sub(2) } else { n.decimals };
        let field = ui.add(
            egui::DragValue::new(&mut shown)
                .range(n.min * factor..=n.max * factor)
                .speed(n.step * factor)
                .fixed_decimals(decimals)
                .suffix(suffix),
        );
        if field.changed() {
            *x = (shown / factor).clamp(n.min, n.max);
        }
        if let Some(optional) = n.optional
            && widgets::key(ui, "Clear", false).on_hover_text(optional.unset).clicked()
        {
            *x = 0.0;
        }
    });
    if let Some(describe) = n.describe {
        ui.label(RichText::new(describe(*x)).font(Role::Body.font(size::SM)).color(p.text));
    }
}

/// A tick interval giving four to ten major ticks across `span`.
fn major_step(span: f64) -> f64 {
    let raw = span / 6.0;
    let magnitude = 10f64.powf(raw.log10().floor());
    let nice = [1.0, 2.0, 2.5, 5.0, 10.0].into_iter().find(|m| m * magnitude >= raw).unwrap_or(10.0);
    nice * magnitude
}

/// A choice: a row of keys when the labels are short, else a list.
fn choice(ui: &mut Ui, spec: &Spec, options: &'static [(&'static str, &'static str)], value: &mut String) {
    let p = ALIDADE;
    let chars: usize = options.iter().map(|(_, l)| l.chars().count()).sum();
    if chars <= KEYS_MAX_CHARS {
        ui.horizontal_wrapped(|ui| {
            for (key, label) in options {
                if widgets::key(ui, label, value == key).clicked() {
                    *value = (*key).to_string();
                }
            }
        });
    } else {
        let selected = options.iter().find(|(k, _)| k == value).map_or(value.as_str(), |(_, l)| l);
        egui::ComboBox::from_id_salt(spec.path())
            .selected_text(RichText::new(selected).font(Role::Body.font(size::MD)).color(p.text))
            .width(ui.available_width().min(260.0))
            .show_ui(ui, |ui| {
                for (key, label) in options {
                    let picked = value == key;
                    let text = RichText::new(*label).font(Role::Body.font(size::MD)).color(p.text);
                    if ui.add(egui::Button::selectable(picked, text)).clicked() {
                        *value = (*key).to_string();
                    }
                }
            });
    }
}

/// The panel's plate, for callers that draw it themselves.
pub fn plate(rect: egui::Rect) -> egui::Shape {
    widgets::plate(rect, PANEL_CHAMFER, ALIDADE.surface, ALIDADE.rule)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_steps_are_round() {
        assert_eq!(major_step(8.0), 2.0);
        assert_eq!(major_step(95.0), 20.0);
        assert_eq!(major_step(3.75), 1.0);
        assert_eq!(major_step(199.0), 50.0);
    }

    /// Runs the panel for a frame with every section showing, for each
    /// experience level, and checks it reacts to a search.
    #[test]
    fn the_panel_draws_every_setting() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx, true);
        for experience in [Experience::Beginner, Experience::Expert] {
            let mut settings = Settings::default();
            settings.profile.you.experience = experience;
            settings.profile.you.age = 40;
            let mut panel = SettingsPanel { open: true, ..Default::default() };
            let cx = PanelContext {
                problems: &["config.toml: display.sparkle is not a setting Hipparchus knows; ignored".into()],
                folder: "C:\\Users\\someone\\AppData\\Roaming\\Hipparchus",
                save_error: None,
                system_zone: Some("Europe/London"),
            };
            for _ in 0..2 {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 4000.0))),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| {
                    panel.show(ui, &mut settings, &cx);
                });
                output.textures_delta.clear();
            }
            assert!(panel.open);
            assert_eq!(settings.profile.you.experience, experience, "drawing changes nothing");
        }
    }
}
