// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The time bar (DESIGN.md section 4.3), at the foot of the sky: a day
//! back, run backwards, pause, run forwards, a day forward; the speed, as
//! 1, 2, 4 or 8 seconds, minutes, hours, days or years each second; the
//! displayed date and time, which opens a calendar to go to any date and
//! time; and a key back to now.

use crate::theme::{CONTROL_HEIGHT, KEY_CHAMFER, PANEL_CHAMFER, Role, palette, size};
use crate::widgets::{self, Icon, tint};
use egui::{Align2, Rect, Sense, Stroke, Ui, pos2, vec2};
use sky_core::time::DateTime;

/// The bar's height, logical pixels.
pub const TIME_BAR_HEIGHT: f32 = 40.0;
/// Gap between the bar and the window's foot.
pub const TIME_BAR_INSET: f32 = 12.0;
/// Below this width of sky the date and time give way to a calendar icon.
const COMPACT_BELOW: f32 = 960.0;
/// The years the calendar reaches: those the app can show.
const YEARS: (i64, i64) = (-4712, 9999);
const CELL: egui::Vec2 = vec2(32.0, 24.0);

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// The unit of the speed: so many of these pass each second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    Second,
    Minute,
    Hour,
    Day,
    Year,
}

impl Pace {
    pub const ALL: [Pace; 5] = [Pace::Second, Pace::Minute, Pace::Hour, Pace::Day, Pace::Year];

    /// Its length in seconds; a year is the Julian year of 365.25 days.
    pub fn seconds(self) -> f64 {
        match self {
            Pace::Second => 1.0,
            Pace::Minute => 60.0,
            Pace::Hour => 3_600.0,
            Pace::Day => 86_400.0,
            Pace::Year => 31_557_600.0,
        }
    }

    /// Its name on the bar.
    pub fn label(self) -> &'static str {
        match self {
            Pace::Second => "sec",
            Pace::Minute => "min",
            Pace::Hour => "hour",
            Pace::Day => "day",
            Pace::Year => "year",
        }
    }

    /// Its abbreviation in a rate: "8 h/s".
    pub fn short(self) -> &'static str {
        match self {
            Pace::Second => "s",
            Pace::Minute => "min",
            Pace::Hour => "h",
            Pace::Day => "d",
            Pace::Year => "yr",
        }
    }

    fn words(self, n: u32) -> String {
        let name = match self {
            Pace::Second => "second",
            Pace::Minute => "minute",
            Pace::Hour => "hour",
            Pace::Day => "day",
            Pace::Year => "year",
        };
        if n == 1 { format!("1 {name}") } else { format!("{n} {name}s") }
    }
}

/// The speeds of each pace.
pub const MULTIPLIERS: [u32; 4] = [1, 2, 4, 8];

/// What a speed means, in words: "4 hours each second".
pub fn speed_words(multiplier: u32, pace: Pace) -> String {
    match (multiplier, pace) {
        (1, Pace::Second) => "Real time".into(),
        (n, Pace::Second) => format!("{n} times real time"),
        (n, pace) => format!("{} each second", pace.words(n)),
    }
}

/// Which way time runs, if it runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Running {
    Backward,
    Paused,
    Forward,
}

/// What the bar shows, worked out by the app.
#[derive(Clone, Debug)]
pub struct TimeBarView {
    pub running: Running,
    pub multiplier: u32,
    pub pace: Pace,
    /// The displayed moment on the local clock.
    pub local: DateTime,
    /// It as the profile writes it: "17 Dec 2026", "22:00:15", "GMT".
    pub date: String,
    pub time: String,
    pub zone: String,
    /// The profile's clock has am and pm.
    pub twelve_hour: bool,
    /// Weeks start on Monday, else Sunday.
    pub monday_first: bool,
    /// Today's date on the local clock, marked in the calendar.
    pub today: (i64, u32, u32),
}

/// What the user asked of the clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TimeAction {
    StepBack,
    StepForward,
    Run(Running),
    Multiplier(u32),
    Pace(Pace),
    Now,
    /// Go to this moment on the local clock.
    GoTo(DateTime),
}

/// The time bar and its calendar.
#[derive(Debug, Default)]
pub struct TimeBar {
    /// The calendar is open.
    pub open: bool,
    /// The calendar was open last frame.
    was_open: bool,
    /// The month the calendar shows.
    month: (i64, u32),
    year_text: String,
    time_text: String,
}

impl TimeBar {
    pub fn id() -> egui::Id {
        egui::Id::unique("time bar")
    }

    /// Draws the bar centred at the foot of the sky, and the calendar over
    /// it while open. Returns what was asked of the clock.
    pub fn show(&mut self, ui: &mut Ui, view: &TimeBarView) -> Option<TimeAction> {
        let p = palette();
        let sky = ui.available_rect_before_wrap();
        let compact = sky.width() < COMPACT_BELOW;
        if self.open && !self.was_open {
            self.month = (view.local.year, view.local.month);
            self.year_text = year_text(view.local.year);
            self.time_text = clock_text(&view.local, view.twelve_hour);
        }
        let mut action = None;
        let shown = egui::Area::new(Self::id())
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(pos2(sky.center().x, sky.bottom() - TIME_BAR_INSET))
            .order(egui::Order::Middle)
            .fade_in(false)
            .show(ui.ctx(), |ui| {
                let behind = ui.painter().add(egui::Shape::Noop);
                let inner = egui::Frame::new().inner_margin(egui::Margin::symmetric(7, 7)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(3.0, 0.0);
                    ui.horizontal(|ui| {
                        let run = view.running;
                        let keys = [
                            (Icon::StepBack, false, "Back a day (-)", TimeAction::StepBack),
                            (
                                Icon::Backward,
                                run == Running::Backward,
                                "Run time backwards",
                                TimeAction::Run(Running::Backward),
                            ),
                            (Icon::Pause, run == Running::Paused, "Pause (Space)", TimeAction::Run(Running::Paused)),
                            (
                                Icon::Forward,
                                run == Running::Forward,
                                "Run time forwards",
                                TimeAction::Run(Running::Forward),
                            ),
                            (Icon::StepForward, false, "Forward a day (=)", TimeAction::StepForward),
                        ];
                        for (icon, active, tip, asked) in keys {
                            if widgets::icon_key(ui, icon, active, tip).clicked() {
                                action = Some(asked);
                            }
                        }
                        ui.add_space(8.0);
                        let labels = ["1×", "2×", "4×", "8×"];
                        let chosen = MULTIPLIERS.iter().position(|&m| m == view.multiplier);
                        let hover = |i: usize| Some(speed_words(MULTIPLIERS[i], view.pace));
                        if let Some(i) = widgets::segmented_at(ui, chosen, &labels, &hover) {
                            action = Some(TimeAction::Multiplier(MULTIPLIERS[i]));
                        }
                        ui.add_space(4.0);
                        let labels = Pace::ALL.map(Pace::label);
                        let chosen = Pace::ALL.iter().position(|&pace| pace == view.pace);
                        let hover = |i: usize| Some(speed_words(view.multiplier, Pace::ALL[i]));
                        if let Some(i) = widgets::segmented_at(ui, chosen, &labels, &hover) {
                            action = Some(TimeAction::Pace(Pace::ALL[i]));
                        }
                        ui.add_space(8.0);
                        let key = if compact {
                            widgets::icon_key(ui, Icon::Calendar, self.open, "Go to a date and time")
                        } else {
                            date_key(ui, view, self.open)
                        };
                        if key.clicked() {
                            self.open = !self.open;
                        }
                        ui.add_space(2.0);
                        let now = widgets::key(ui, "Now", false).on_hover_text("Back to the present, in real time (N)");
                        if now.clicked() {
                            action = Some(TimeAction::Now);
                            self.open = false;
                        }
                    });
                });
                ui.painter().set(behind, widgets::plate(inner.response.rect, PANEL_CHAMFER, p.surface, p.rule));
                inner.response.rect
            });
        let bar = shown.inner;
        if self.open {
            let (asked, inside) = self.calendar(ui, view, bar);
            action = asked.or(action);
            // A press anywhere else closes it, as a menu would.
            let pressed_outside = ui.input(|i| {
                i.pointer.any_pressed()
                    && i.pointer.interact_pos().is_some_and(|at| !inside.contains(at) && !bar.contains(at))
            });
            if pressed_outside {
                self.open = false;
            }
        }
        self.was_open = self.open;
        action
    }

    /// The calendar over the bar: a month's days, its year, and the time
    /// of day. Returns what was asked, and where it lies.
    fn calendar(&mut self, ui: &Ui, view: &TimeBarView, bar: Rect) -> (Option<TimeAction>, Rect) {
        let p = palette();
        let mut action = None;
        let (year, month) = self.month;
        let shown = egui::Area::new(Self::id().with("calendar"))
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(pos2(bar.center().x, bar.top() - 6.0))
            .order(egui::Order::Foreground)
            .fade_in(false)
            .show(ui.ctx(), |ui| {
                let behind = ui.painter().add(egui::Shape::Noop);
                let inner = egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 10)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                    let width = CELL.x * 7.0;
                    ui.set_width(width);
                    // The month and year, with keys to the months either side.
                    ui.horizontal(|ui| {
                        if widgets::icon_key(ui, Icon::Previous, false, "The month before").clicked() {
                            self.month = step_month(self.month, -1);
                            self.year_text = year_text(self.month.0);
                        }
                        let name = MONTHS[(month.clamp(1, 12) - 1) as usize];
                        let (rect, _) = ui.allocate_exact_size(
                            vec2(width - 2.0 * 28.0 - 76.0 - 16.0, CONTROL_HEIGHT),
                            Sense::hover(),
                        );
                        ui.painter().text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            name,
                            Role::Display.font(size::LG),
                            p.text,
                        );
                        let field = ui.add(
                            egui::TextEdit::singleline(&mut self.year_text)
                                .font(Role::Data.font(size::MD))
                                .desired_width(64.0)
                                .align(Align2::CENTER_CENTER),
                        );
                        let field = field.on_hover_text("A year, such as 1054 or 500 BC; Enter goes there");
                        if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            match parse_year(&self.year_text) {
                                Some(y) => {
                                    self.month.0 = y;
                                    let day = nearest_day(y, view.local.month, view.local.day);
                                    action = Some(TimeAction::GoTo(DateTime { year: y, day, ..view.local }));
                                }
                                None => self.year_text = year_text(self.month.0),
                            }
                        }
                        if widgets::icon_key(ui, Icon::Next, false, "The month after").clicked() {
                            self.month = step_month(self.month, 1);
                            self.year_text = year_text(self.month.0);
                        }
                    });
                    ui.add_space(2.0);
                    // The days of the week, then the month's days under them.
                    let names = if view.monday_first {
                        ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]
                    } else {
                        ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"]
                    };
                    let (head, _) = ui.allocate_exact_size(vec2(width, 18.0), Sense::hover());
                    for (i, name) in names.iter().enumerate() {
                        let at = pos2(head.left() + (i as f32 + 0.5) * CELL.x, head.center().y);
                        ui.painter().text(at, Align2::CENTER_CENTER, *name, Role::Ui.font(size::XS), p.text_dim);
                    }
                    let days = month_days(year, month);
                    let column = |weekday: u32| if view.monday_first { weekday } else { (weekday + 1) % 7 };
                    let rows = days.windows(2).filter(|w| column(w[1].1) <= column(w[0].1)).count() + 1;
                    let (grid, _) = ui.allocate_exact_size(vec2(width, CELL.y * rows as f32), Sense::hover());
                    let mut row = 0;
                    let mut last = None;
                    for &(day, weekday) in &days {
                        let col = column(weekday);
                        if last.is_some_and(|l| col <= l) {
                            row += 1;
                        }
                        last = Some(col);
                        let cell = Rect::from_min_size(
                            pos2(grid.left() + col as f32 * CELL.x, grid.top() + row as f32 * CELL.y),
                            CELL,
                        )
                        .shrink(1.0);
                        let response = ui.interact(cell, Self::id().with(("day", year, month, day)), Sense::click());
                        let chosen = (view.local.year, view.local.month, view.local.day) == (year, month, day);
                        let today = view.today == (year, month, day);
                        let (fill, words) = if chosen {
                            (tint(p.surface, p.now, 0.16), p.now)
                        } else if response.hovered() {
                            (p.surface_hover, p.text)
                        } else {
                            (p.surface, p.text)
                        };
                        ui.painter().rect_filled(cell, 0.0, fill);
                        if chosen {
                            let bar = Rect::from_min_max(pos2(cell.left(), cell.bottom() - 2.0), cell.right_bottom());
                            ui.painter().rect_filled(bar, 0.0, p.now);
                        }
                        if today {
                            ui.painter().rect_stroke(cell, 0.0, Stroke::new(1.0, p.scale), egui::StrokeKind::Inside);
                        }
                        let font = Role::Data.font(size::MD);
                        ui.painter().text(cell.center(), Align2::CENTER_CENTER, day.to_string(), font, words);
                        if response.clicked() {
                            action = Some(TimeAction::GoTo(DateTime { year, month, day, ..view.local }));
                        }
                    }
                    if (year, month) < (1582, 11) {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new("Before 15 October 1582, dates are in the Julian calendar.")
                                    .font(Role::Body.font(size::XS))
                                    .color(p.text_dim),
                            )
                            .wrap(),
                        );
                    }
                    ui.add_space(4.0);
                    // The time of day.
                    ui.horizontal(|ui| {
                        let label = format!("Time ({})", view.zone);
                        ui.label(egui::RichText::new(label).font(Role::Ui.font(size::SM)).color(p.text_dim));
                        let field = ui.add(
                            egui::TextEdit::singleline(&mut self.time_text)
                                .font(Role::Data.font(size::MD))
                                .desired_width(84.0),
                        );
                        let field = field.on_hover_text("Such as 21:30, 21:30:15 or 9:30 pm; Enter goes there");
                        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let go = widgets::key(ui, "Go", false).on_hover_text("Go to this time on the chosen day");
                        if entered || go.clicked() {
                            match parse_clock(&self.time_text) {
                                Some((hour, minute, second)) => {
                                    action = Some(TimeAction::GoTo(DateTime { hour, minute, second, ..view.local }));
                                }
                                None => self.time_text = clock_text(&view.local, view.twelve_hour),
                            }
                        }
                    });
                });
                ui.painter().set(behind, widgets::plate(inner.response.rect, PANEL_CHAMFER, p.surface, p.rule));
                inner.response.rect
            });
        if let Some(TimeAction::GoTo(t)) = action {
            self.time_text = clock_text(&t, view.twelve_hour);
        }
        (action, shown.inner)
    }
}

/// The key showing the date and time, lit while the calendar is open.
fn date_key(ui: &mut Ui, view: &TimeBarView, open: bool) -> egui::Response {
    let p = palette();
    let words = format!("{}  {}", view.date, view.time);
    let font = Role::Data.font(size::MD);
    let zone_font = Role::Ui.font(size::SM);
    let galley = ui.painter().layout_no_wrap(words.clone(), font.clone(), p.text);
    let zone = ui.painter().layout_no_wrap(view.zone.clone(), zone_font.clone(), p.text_dim);
    let want = vec2(galley.size().x + zone.size().x + 6.0 + 24.0 + 18.0, CONTROL_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(want, Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let (fill, edge, colour) = match (open, hovered) {
            (true, _) => (tint(p.surface, p.now, 0.12), p.now, p.now),
            (false, true) => (p.surface_hover, p.scale, p.text),
            (false, false) => (p.surface, p.rule, p.text),
        };
        ui.painter().add(widgets::plate(rect.shrink(0.5), KEY_CHAMFER, fill, edge));
        let left = pos2(rect.left() + 12.0, rect.center().y);
        let text = ui.painter().text(left, Align2::LEFT_CENTER, words, font, colour);
        let at = pos2(text.right() + 6.0, rect.center().y);
        ui.painter().text(at, Align2::LEFT_CENTER, &view.zone, zone_font, p.text_dim);
        widgets::paint_icon(ui, pos2(rect.right() - 14.0, rect.center().y), Icon::Chevron, p.text_dim);
    }
    response.on_hover_text("Go to a date and time")
}

/// The days of a month that exist, each with its day of the week (0 for
/// Monday). October 1582 lacks the 5th to the 14th, which the change to
/// the Gregorian calendar left out.
pub fn month_days(year: i64, month: u32) -> Vec<(u32, u32)> {
    (1..=31)
        .filter_map(|day| {
            let t = DateTime { year, month, day, hour: 0, minute: 0, second: 0.0 };
            let jd = t.to_jd();
            let back = DateTime::from_jd(jd);
            ((back.year, back.month, back.day) == (year, month, day))
                .then(|| (day, ((jd + 0.5).floor() as i64).rem_euclid(7) as u32))
        })
        .collect()
}

/// The day nearest `day` that `month` of `year` has.
fn nearest_day(year: i64, month: u32, day: u32) -> u32 {
    let days = month_days(year, month);
    days.iter().map(|&(d, _)| d).min_by_key(|&d| d.abs_diff(day)).unwrap_or(1)
}

fn step_month((year, month): (i64, u32), by: i32) -> (i64, u32) {
    let index = year * 12 + i64::from(month) - 1 + i64::from(by);
    let year = index.div_euclid(12).clamp(YEARS.0, YEARS.1);
    let month = if index.div_euclid(12) == year { index.rem_euclid(12) as u32 + 1 } else { month };
    (year, month)
}

/// A year as people write it: "2026", "500 BC" (astronomical year −499).
pub fn year_text(year: i64) -> String {
    if year > 0 { year.to_string() } else { format!("{} BC", 1 - year) }
}

/// Reads a year: "1054", "AD 33", "500 BC", "500 BCE", or an astronomical
/// year such as "-499". None outside the years the app can show.
pub fn parse_year(text: &str) -> Option<i64> {
    let t = text.trim().to_ascii_uppercase();
    let (t, bc) = match t.strip_suffix("BCE").or_else(|| t.strip_suffix("BC")) {
        Some(rest) => (rest.trim().to_string(), true),
        None => (t.trim_start_matches("AD").trim_end_matches("CE").trim_end_matches("AD").trim().to_string(), false),
    };
    let n: i64 = t.parse().ok()?;
    let year = if bc {
        if n < 1 {
            return None;
        }
        1 - n
    } else {
        n
    };
    (YEARS.0..=YEARS.1).contains(&year).then_some(year)
}

/// The time of day for the calendar's field: "21:30" or "9:30 pm", with
/// seconds when there are any.
pub fn clock_text(t: &DateTime, twelve_hour: bool) -> String {
    let s = t.second.floor() as u32;
    let seconds = if s > 0 { format!(":{s:02}") } else { String::new() };
    if twelve_hour {
        let h = match t.hour % 12 {
            0 => 12,
            h => h,
        };
        format!("{h}:{:02}{seconds} {}", t.minute, if t.hour < 12 { "am" } else { "pm" })
    } else {
        format!("{:02}:{:02}{seconds}", t.hour, t.minute)
    }
}

/// Reads a time of day: "21:30", "21:30:15", "9", "9:30 pm", "12 am".
pub fn parse_clock(text: &str) -> Option<(u32, u32, f64)> {
    let t = text.trim().to_ascii_lowercase().replace('.', ":");
    let (t, half) = if let Some(rest) = t.strip_suffix("am").or_else(|| t.strip_suffix("a")) {
        (rest.trim().to_string(), Some(false))
    } else if let Some(rest) = t.strip_suffix("pm").or_else(|| t.strip_suffix("p")) {
        (rest.trim().to_string(), Some(true))
    } else {
        (t, None)
    };
    let mut parts = t.split(':');
    let hour: u32 = parts.next()?.trim().parse().ok()?;
    let minute: u32 = parts.next().map_or(Some(0), |m| m.trim().parse().ok())?;
    let second: u32 = parts.next().map_or(Some(0), |s| s.trim().parse().ok())?;
    if parts.next().is_some() || minute > 59 || second > 59 {
        return None;
    }
    let hour = match half {
        Some(pm) if (1..=12).contains(&hour) => hour % 12 + if pm { 12 } else { 0 },
        Some(_) => return None,
        None if hour <= 23 => hour,
        None => return None,
    };
    Some((hour, minute, f64::from(second)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_have_their_days() {
        let december = month_days(2026, 12);
        assert_eq!(december.len(), 31);
        // 1 December 2026 is a Tuesday; 1 January 2000 a Saturday.
        assert_eq!(december[0], (1, 1));
        assert_eq!(month_days(2000, 1)[0], (1, 5));
        assert_eq!(month_days(2024, 2).len(), 29);
        assert_eq!(month_days(2026, 2).len(), 28);
        // 1900 is no leap year in the Gregorian calendar; 1500 is in the Julian.
        assert_eq!(month_days(1900, 2).len(), 28);
        assert_eq!(month_days(1500, 2).len(), 29);
        // October 1582 goes from Thursday the 4th to Friday the 15th.
        let october = month_days(1582, 10);
        assert_eq!(october.len(), 21);
        let four = october.iter().position(|&(d, _)| d == 4).expect("the 4th");
        assert_eq!((october[four], october[four + 1]), ((4, 3), (15, 4)));
        assert_eq!(nearest_day(2026, 2, 31), 28);
        assert_eq!(nearest_day(1582, 10, 9), 4);
    }

    #[test]
    fn months_step_across_years_and_stop_at_the_ends() {
        assert_eq!(step_month((2026, 12), 1), (2027, 1));
        assert_eq!(step_month((2026, 1), -1), (2025, 12));
        assert_eq!(step_month((0, 1), -1), (-1, 12));
        assert_eq!(step_month((9999, 12), 1), (9999, 12));
        assert_eq!(step_month((-4712, 1), -1), (-4712, 1));
    }

    #[test]
    fn years_read_as_written() {
        assert_eq!(parse_year("2026"), Some(2026));
        assert_eq!(parse_year(" 1054 "), Some(1054));
        assert_eq!(parse_year("500 BC"), Some(-499));
        assert_eq!(parse_year("129 bce"), Some(-128));
        assert_eq!(parse_year("AD 33"), Some(33));
        assert_eq!(parse_year("-499"), Some(-499));
        assert_eq!(parse_year("0 BC"), None);
        assert_eq!(parse_year("10000"), None);
        assert_eq!(parse_year("soon"), None);
        assert_eq!(year_text(-128), "129 BC");
        assert_eq!(year_text(2026), "2026");
        for y in [-4712, -128, 0, 1, 2026, 9999] {
            assert_eq!(parse_year(&year_text(y)), Some(y));
        }
    }

    #[test]
    fn times_of_day_read_as_written() {
        assert_eq!(parse_clock("21:30"), Some((21, 30, 0.0)));
        assert_eq!(parse_clock("21:30:15"), Some((21, 30, 15.0)));
        assert_eq!(parse_clock("9"), Some((9, 0, 0.0)));
        assert_eq!(parse_clock("21.30"), Some((21, 30, 0.0)));
        assert_eq!(parse_clock("9:30 pm"), Some((21, 30, 0.0)));
        assert_eq!(parse_clock("12 am"), Some((0, 0, 0.0)));
        assert_eq!(parse_clock("12:05pm"), Some((12, 5, 0.0)));
        assert_eq!(parse_clock("24:00"), None);
        assert_eq!(parse_clock("13 pm"), None);
        assert_eq!(parse_clock("10:60"), None);
        assert_eq!(parse_clock("tea time"), None);
        let t = DateTime { year: 2026, month: 12, day: 17, hour: 21, minute: 5, second: 0.0 };
        assert_eq!(clock_text(&t, false), "21:05");
        assert_eq!(clock_text(&t, true), "9:05 pm");
        let t = DateTime { second: 7.0, ..t };
        assert_eq!(parse_clock(&clock_text(&t, true)), Some((21, 5, 7.0)));
    }

    #[test]
    fn speeds_read_plainly() {
        assert_eq!(speed_words(1, Pace::Second), "Real time");
        assert_eq!(speed_words(4, Pace::Second), "4 times real time");
        assert_eq!(speed_words(1, Pace::Hour), "1 hour each second");
        assert_eq!(speed_words(8, Pace::Year), "8 years each second");
    }

    fn view() -> TimeBarView {
        TimeBarView {
            running: Running::Forward,
            multiplier: 4,
            pace: Pace::Hour,
            local: DateTime { year: 2026, month: 12, day: 17, hour: 22, minute: 0, second: 15.0 },
            date: "17 Dec 2026".into(),
            time: "22:00:15".into(),
            zone: "GMT".into(),
            twelve_hour: false,
            monday_first: true,
            today: (2026, 12, 17),
        }
    }

    /// The bar sits centred at the foot of the sky, and the calendar opens
    /// over it, in each theme and at a narrow window.
    #[test]
    fn the_time_bar_and_calendar_draw() {
        for (palette, width) in crate::theme::PALETTES.into_iter().zip([1600.0, 1280.0, 1024.0, 800.0, 1600.0]) {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx, palette, true);
            let mut bar = TimeBar { open: true, ..TimeBar::default() };
            for _ in 0..2 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 800.0))),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| assert_eq!(bar.show(ui, &view()), None));
                output.textures_delta.clear();
            }
            let rect = ctx.memory(|m| m.area_rect(TimeBar::id())).expect("drawn");
            assert!((rect.center().x - width / 2.0).abs() < 1.0, "{rect:?}");
            assert!((rect.bottom() - (800.0 - TIME_BAR_INSET)).abs() < 1.0, "{rect:?}");
            assert!((rect.height() - TIME_BAR_HEIGHT).abs() < 1.0, "{rect:?}");
            assert!(rect.left() >= 0.0 && rect.right() <= width, "{width}: {rect:?}");
            let calendar = ctx.memory(|m| m.area_rect(TimeBar::id().with("calendar"))).expect("open");
            assert!(calendar.bottom() <= rect.top(), "{calendar:?}");
            assert_eq!(bar.month, (2026, 12));
            assert_eq!(bar.time_text, "22:00:15");
        }
    }
}
