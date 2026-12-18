// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The night ahead, kept in step with the clock and the profile: the
//! Tonight panel's list, the night timeline, and when the selected object
//! rises, is highest and sets, all from one set of frames from sky-plan,
//! written out in plain words and local times.

use crate::state::{Sky, ViewState, compass, deep_sky_kind, deep_sky_title, phase_name};
use sky_catalog::Found;
use sky_core::Body;
use sky_plan::{
    Curve, Entry, HORIZON_REFRACTION, Hidden, Inputs, Instrument, NightKind, NightSky, SUNRISE_ALTITUDE, Target,
    Tonight, Twilight, plan_in,
};
use sky_ui::chrome::Readout;
use sky_ui::settings::{Formats, Profile};
use sky_ui::timeline::{Shade, TimelineView};
use sky_ui::tonight::{TonightRow, TonightSection, TonightView};

/// Points the selected object's curve is drawn through.
const CURVE_POINTS: usize = 120;

/// Tonight's plan, what the panel shows of it, and what each row stands
/// for, by section.
type List = (Tonight, TonightView, Vec<Vec<Option<Found>>>);

/// The night and what has been worked out for it.
#[derive(Default)]
pub struct Planner {
    /// The profile it was made for.
    made_for: Option<Profile>,
    sky: Option<NightSky>,
    /// When it was last tried without success (no ephemeris for the date).
    tried: Option<f64>,
    /// The Tonight list, made when first asked for.
    list: Option<List>,
    /// The selected object through the night, and its rise and set level.
    selected: Option<(Found, Curve, f64)>,
}

impl Planner {
    /// Finds the night again if the profile has changed or the clock has
    /// left the night (and the day before it).
    pub fn update(&mut self, view: &ViewState, sky: &Sky) {
        let jd = view.clock.jd();
        let same = self.made_for.as_ref() == Some(&view.settings.profile);
        let fresh = match &self.sky {
            Some(night) => same && night.serves(jd),
            None => same && self.tried.is_some_and(|t| (jd - t).abs() < 0.25),
        };
        if fresh {
            return;
        }
        self.sky = sky.ephemeris().and_then(|e| NightSky::new(&view.observer(), &sky.data.earth, e, jd));
        self.tried = Some(jd);
        self.list = None;
        self.selected = None;
        self.made_for = Some(view.settings.profile.clone());
    }

    /// The Tonight panel's contents, made the first time they are asked for.
    pub fn tonight(&mut self, view: &ViewState, sky: &Sky) -> Option<&TonightView> {
        self.update(view, sky);
        if self.list.is_none()
            && let (Some(night), Some(ephemeris)) = (&self.sky, sky.ephemeris())
        {
            let featured: Vec<usize> =
                sky.photos.iter().filter_map(|p| sky.data.deep_sky.iter().position(|d| d.id == p.object)).collect();
            let plan = plan_in(
                night,
                &Inputs {
                    observer: view.observer(),
                    eop: &sky.data.earth,
                    ephemeris,
                    deep_sky: &sky.data.deep_sky,
                    featured: &featured,
                    figures: &sky.figures,
                    sky: view.settings.sky_quality(),
                    now: night.now,
                },
            );
            let (shown, targets) = describe(&plan, view, sky);
            self.list = Some((plan, shown, targets));
        }
        self.list.as_ref().map(|(_, shown, _)| shown)
    }

    /// What a row of the Tonight panel stands for, and when it is best.
    pub fn target(&self, (section, row): (usize, usize)) -> Option<(Found, f64)> {
        let (plan, _, targets) = self.list.as_ref()?;
        let found = (*targets.get(section)?.get(row)?)?;
        let entries = [&plan.bodies, &plan.deep_sky, &plan.constellations];
        let best = entries
            .iter()
            .flat_map(|list| list.iter())
            .find(|e| found_of(e.target) == found)
            .map_or(plan.night.midnight, |e| e.best);
        Some((found, best))
    }

    /// The selected object through the night: its curve and level.
    fn selected(&mut self, sky: &Sky, found: Found) -> Option<(&Curve, f64)> {
        let night = self.sky.as_ref()?;
        if self.selected.as_ref().is_none_or(|(f, _, _)| *f != found) {
            self.selected = curve_of(night, sky, found).map(|(curve, level)| (found, curve, level));
        }
        self.selected.as_ref().filter(|(f, _, _)| *f == found).map(|(_, curve, level)| (curve, *level))
    }

    /// When the selected object rises, is highest and sets tonight, for
    /// its nameplate. Nothing for the Sun, which is down at night.
    pub fn readouts(&mut self, view: &ViewState, sky: &Sky, found: Found) -> Vec<Readout> {
        self.update(view, sky);
        if found == Found::Body(Body::Sun) {
            return Vec::new();
        }
        let Some((curve, level)) = self.selected(sky, found).map(|(c, l)| (c.clone(), l)) else { return Vec::new() };
        let Some(night) = &self.sky else { return Vec::new() };
        let p = night.passage(&curve, level);
        let f = view.formats();
        let at = |jd: f64| f.time(&view.zone.local(jd).time, false);
        let hover = "Between sunset and sunrise tonight";
        let mut out = Vec::new();
        if p.never_up {
            out.push(Readout::new("Tonight", "Not up").with_hover(hover));
            return out;
        }
        if p.up_all_night {
            out.push(Readout::new("Tonight", "Up all night").with_hover(hover));
        }
        let mut events: Vec<(f64, Readout)> = Vec::new();
        if let Some(t) = p.rise {
            events.push((t, Readout::new("Rises", at(t)).with_hover(hover)));
        }
        let (t, alt) = p.highest;
        if alt > level {
            let value = format!("{}, {}", at(t), f.angle(alt.to_degrees(), 0));
            events.push((t, Readout::new("Highest", value).with_hover(hover)));
        }
        if let Some(t) = p.set {
            events.push((t, Readout::new("Sets", at(t)).with_hover(hover)));
        }
        events.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.extend(events.into_iter().map(|(_, r)| r));
        out
    }

    /// The night timeline: the night's tones, the Moon's hours, the
    /// selected object's height and the displayed time.
    pub fn timeline(&mut self, view: &ViewState, sky: &Sky, selected: Option<Found>) -> Option<TimelineView> {
        self.update(view, sky);
        let selected = selected.filter(|f| *f != Found::Body(Body::Sun));
        let chosen = selected.and_then(|f| self.selected(sky, f).map(|(c, l)| (c.clone(), l)));
        let night = self.sky.as_ref()?;
        let n = &night.night;
        let f = view.formats();
        let at = |jd: f64| f.time(&view.zone.local(jd).time, false);
        let (start, end) = (n.start, n.end);
        let now = view.clock.jd();

        // The sky's darkness, segment by segment between the Sun's crossings
        // of each twilight's level.
        let levels = [
            SUNRISE_ALTITUDE,
            Twilight::Civil.altitude(),
            Twilight::Nautical.altitude(),
            Twilight::Astronomical.altitude(),
        ];
        let mut cuts: Vec<f64> = levels
            .iter()
            .flat_map(|&l| night.sun.curve.crossings(l))
            .map(|(t, _)| t)
            .filter(|t| *t > start && *t < end)
            .collect();
        cuts.push(start);
        cuts.push(end);
        cuts.sort_by(f64::total_cmp);
        let shades = cuts
            .windows(2)
            .map(|w| {
                let sun = night.sun.curve.at(0.5 * (w[0] + w[1]));
                let shade = match sun {
                    s if s >= levels[0] => Shade::Day,
                    s if s >= levels[1] => Shade::Civil,
                    s if s >= levels[2] => Shade::Nautical,
                    s if s >= levels[3] => Shade::Astronomical,
                    _ => Shade::Night,
                };
                (w[0], w[1], shade)
            })
            .collect();

        let moon = night.moon.view_at(n.midnight);
        let lit = moon.sighting.illuminated();
        let waxing = night.moon.view_at(n.midnight + 1.0).sighting.illuminated() > lit;
        let moon_label = format!("Moon, {}, {:.0}% lit", phase_name(lit, waxing), lit * 100.0);

        let (mut curve, mut marks, mut curve_label) = (Vec::new(), Vec::new(), String::new());
        if let (Some((c, level)), Some(found)) = (&chosen, selected) {
            curve = (0..=CURVE_POINTS)
                .map(|i| {
                    let t = start + (end - start) * i as f64 / CURVE_POINTS as f64;
                    (t, c.at(t).to_degrees())
                })
                .collect();
            let p = night.passage(c, *level);
            if let Some(t) = p.rise {
                marks.push((t, format!("Rises {}", at(t))));
            }
            if p.highest.1 > *level {
                marks.push((p.highest.0, format!("Highest {}", at(p.highest.0))));
            }
            if let Some(t) = p.set {
                marks.push((t, format!("Sets {}", at(t))));
            }
            curve_label = crate::state::name_of(found, sky);
        }

        let mut hours = Vec::new();
        let local = view.zone.local(start).time;
        let mut t = start + (60.0 - f64::from(local.minute) - local.second / 60.0) / 1440.0;
        while t < end {
            let label = at(t).replace(":00", "");
            hours.push((t, label));
            t += 1.0 / 24.0;
        }

        let (left, right) = match n.kind {
            NightKind::Night => {
                let mut left = format!("Sunset {}", n.sunset.map_or_else(String::new, at));
                if now < start {
                    left.push_str(&format!(", in {}", duration(start - now)));
                }
                (left, format!("Sunrise {}", n.sunrise.map_or_else(String::new, at)))
            }
            NightKind::SunUp => ("The Sun does not set".to_string(), String::new()),
            NightKind::SunDown => ("The Sun does not rise".to_string(), String::new()),
        };
        Some(TimelineView {
            start,
            end,
            shades,
            moon: night.moon_up(),
            moon_label,
            curve,
            curve_label,
            marks,
            hours,
            left,
            right,
            now,
            now_label: at(now),
        })
    }
}

/// "2 h 10 min", "35 min".
fn duration(days: f64) -> String {
    let minutes = (days * 1440.0).round() as i64;
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// Something's altitude through the night and the level it rises and sets
/// through.
fn curve_of(night: &NightSky, sky: &Sky, found: Found) -> Option<(Curve, f64)> {
    let ephemeris = sky.ephemeris()?;
    let body = |b: Body| -> Option<(Curve, f64)> {
        match b {
            Body::Sun => Some((night.sun.curve.clone(), SUNRISE_ALTITUDE)),
            Body::Moon => Some((night.moon.curve.clone(), night.moon_level())),
            _ => night.timeline.body(ephemeris, b).map(|t| (t.curve, -HORIZON_REFRACTION)),
        }
    };
    match found {
        Found::Body(b) => body(b),
        Found::Moon(m) => body(m.planet()),
        Found::Star(i) => {
            let star = sky.data.catalog.stars.get(i)?;
            let years = night.timeline.frames.first()?.years_since_j2000 + (2000.0 - sky.data.catalog.epoch);
            Some((night.timeline.fixed(star.direction_at(years)), -HORIZON_REFRACTION))
        }
        Found::DeepSky(i) => {
            let d = sky.data.deep_sky.get(i)?;
            Some((night.timeline.fixed(sky_core::Vec3::from_f32(d.dir)), -HORIZON_REFRACTION))
        }
        Found::Constellation(i) => {
            let (centre, _) = (*sky.figures.get(i)?)?;
            Some((night.timeline.fixed(centre), -HORIZON_REFRACTION))
        }
    }
}

fn found_of(target: Target) -> Found {
    match target {
        Target::Body(b) => Found::Body(b),
        Target::DeepSky(i) => Found::DeepSky(i),
        Target::Constellation(i) => Found::Constellation(i),
    }
}

/// The panel's words, and what each row stands for.
fn describe(plan: &Tonight, view: &ViewState, sky: &Sky) -> (TonightView, Vec<Vec<Option<Found>>>) {
    let f = view.formats();
    let at = |jd: f64| f.time(&view.zone.local(jd).time, false);
    let date = |jd: f64| f.date(&view.zone.local(jd).time);
    let night = &plan.night;
    let place = view.settings.profile.home.name.trim();
    let subtitle = match place {
        "" => format!("The night of {}", date(night.start)),
        _ => format!("The night of {}, from {place}", date(night.start)),
    };

    let mut times = Vec::new();
    match night.kind {
        NightKind::Night => {
            times.push(("Sunset".to_string(), night.sunset.map_or_else(String::new, at)));
        }
        NightKind::SunUp => times.push(("Sun".to_string(), "up all night".to_string())),
        NightKind::SunDown => times.push(("Sun".to_string(), "below the horizon all day".to_string())),
    }
    match plan.darkness {
        Some((Twilight::Astronomical, (a, b))) => times.push(("Dark".into(), format!("{} to {}", at(a), at(b)))),
        Some((t, (a, b))) => {
            let label = if t == Twilight::Nautical { "Darkest (nautical)" } else { "Darkest (civil)" };
            times.push((label.into(), format!("{} to {}", at(a), at(b))));
        }
        None => {}
    }
    if let Some(rise) = night.sunrise {
        times.push(("Sunrise".into(), at(rise)));
    }
    if let Some(moon) = &plan.moon {
        let phase = phase_name(moon.illuminated, moon.waxing);
        times.push(("Moon".into(), format!("{}, {:.0}% lit", capital(phase), moon.illuminated * 100.0)));
        for (label, t) in [("Moonrise", moon.rise), ("Moonset", moon.set)] {
            if let Some(t) = t {
                times.push((label.into(), at(t)));
            }
        }
        times.sort_by_key(|(label, _)| order(label));
    }

    let note = night_note(plan, &at);

    let mut sections = Vec::new();
    let mut targets = Vec::new();
    let bodies: Vec<(TonightRow, Option<Found>)> = plan.bodies.iter().map(|e| body_row(e, plan, f, &at)).collect();
    if !bodies.is_empty() {
        push(&mut sections, &mut targets, "Moon and planets", bodies);
    }
    let deep: Vec<(TonightRow, Option<Found>)> =
        plan.deep_sky.iter().filter_map(|e| deep_sky_row(e, sky, f, &at)).collect();
    if !deep.is_empty() {
        push(&mut sections, &mut targets, "Galaxies, clusters and nebulae", deep);
    }
    let constellations: Vec<(TonightRow, Option<Found>)> =
        plan.constellations.iter().filter_map(|e| constellation_row(e, sky, f, &at)).collect();
    if !constellations.is_empty() {
        push(&mut sections, &mut targets, "Constellations high in the evening", constellations);
    }
    (TonightView { subtitle, times, note, sections }, targets)
}

fn push(
    sections: &mut Vec<TonightSection>,
    targets: &mut Vec<Vec<Option<Found>>>,
    title: &str,
    rows: Vec<(TonightRow, Option<Found>)>,
) {
    let (rows, found): (Vec<_>, Vec<_>) = rows.into_iter().unzip();
    sections.push(TonightSection { title: title.into(), rows });
    targets.push(found);
}

/// The night's times in the order they happen, the Moon's among them.
fn order(label: &str) -> u8 {
    match label {
        "Sun" | "Sunset" => 0,
        "Sunrise" => 9,
        "Moon" => 10,
        "Moonrise" | "Moonset" => 11,
        _ => 5,
    }
}

/// How dark the night gets and what the Moon does to it.
fn night_note(plan: &Tonight, at: &dyn Fn(f64) -> String) -> String {
    let mut words = Vec::new();
    match (plan.night.kind, plan.darkness) {
        (NightKind::SunUp, _) => {
            return "The Sun does not set tonight: only the Moon and the brightest planets can be seen.".into();
        }
        (_, Some((Twilight::Astronomical, _))) => {}
        (_, Some((Twilight::Nautical, _))) => words.push(
            "It never gets fully dark tonight: the Sun stays within 18° of the horizon, so the faintest galaxies \
             and nebulae are lost in its glow."
                .to_string(),
        ),
        _ => words.push(
            "It hardly gets dark tonight: only the Moon, the planets and the brightest stars show well.".to_string(),
        ),
    }
    if let Some(moon) = &plan.moon {
        let dark = plan.darkness.map(|(_, d)| d);
        let up = &moon.up_in_the_dark;
        let length = |s: &[(f64, f64)]| s.iter().map(|(a, b)| b - a).sum::<f64>();
        let bright = moon.illuminated > 0.4;
        let sentence = match (dark, up.as_slice()) {
            _ if moon.illuminated < 0.1 => "The Moon is new or a thin crescent and hardly lights the sky.".to_string(),
            (_, []) => {
                "The Moon is out of the sky while it is dark: a good night for faint galaxies and nebulae.".to_string()
            }
            (Some((a, b)), spans) if length(spans) > 0.9 * (b - a) && bright => {
                "A bright Moon is up all through the dark hours: faint galaxies and nebulae are hard to see; the \
                 Moon itself, the planets and the brighter clusters show well."
                    .to_string()
            }
            (Some((a, _)), [(from, to)]) if *from <= a + 1e-3 => {
                format!("The Moon sets at {}; the sky is darkest after that.", at(*to))
            }
            (Some((_, b)), [(from, to)]) if *to >= b - 1e-3 => {
                format!("The Moon rises at {}; the sky is darkest before that.", at(*from))
            }
            _ => "The Moon is up for part of the dark hours.".to_string(),
        };
        words.push(sentence);
    }
    words.join(" ")
}

/// The Moon or a planet.
fn body_row(e: &Entry, plan: &Tonight, f: &Formats, at: &dyn Fn(f64) -> String) -> (TonightRow, Option<Found>) {
    let Target::Body(body) = e.target else { return (TonightRow::default(), None) };
    let mut parts = Vec::new();
    if body == Body::Moon
        && let Some(moon) = &plan.moon
    {
        parts.push(format!(
            "{}, {:.0}% lit.",
            capital(phase_name(moon.illuminated, moon.waxing)),
            moon.illuminated * 100.0
        ));
    }
    if let Some(hidden) = e.hidden {
        parts.push(match hidden {
            Hidden::InTheGlare => "Too close to the Sun to be seen tonight.".to_string(),
            Hidden::Down => "Not up while the sky is dark.".to_string(),
        });
        let row = TonightRow { title: body.name().into(), tag: String::new(), detail: parts.join(" "), hidden: true };
        return (row, None);
    }
    parts.push(best_text(e, f, at));
    parts.push(rise_set_text(e, at));
    if body != Body::Moon
        && let Some(m) = e.magnitude
    {
        parts.push(format!("Magnitude {}.", signed(m)));
    }
    if body != Body::Moon && e.moon_matters() {
        parts.push("The Moon's light dims it.".into());
    }
    let row = TonightRow {
        title: body.name().into(),
        tag: e.instrument.map_or_else(String::new, tag),
        detail: parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" "),
        hidden: false,
    };
    (row, Some(Found::Body(body)))
}

fn deep_sky_row(e: &Entry, sky: &Sky, f: &Formats, at: &dyn Fn(f64) -> String) -> Option<(TonightRow, Option<Found>)> {
    let Target::DeepSky(i) = e.target else { return None };
    let d = sky.data.deep_sky.get(i)?;
    // "M31 Andromeda Galaxy", "Carina Nebula", "NGC 891".
    let name = deep_sky_title(d);
    let title = match d.messier {
        Some(m) if d.short() != name => format!("M{m} {name}"),
        _ => name,
    };
    let mut parts = vec![format!("{}.", capital(&deep_sky_kind(d, &sky.data, false))), best_text(e, f, at)];
    if let Some((from, to)) = e.up {
        parts.push(format!("High enough from {} until {}.", at(from), at(to)));
    }
    if e.moon_matters() {
        parts.push("The Moon's light dims it.".into());
    }
    let row =
        TonightRow { title, tag: e.instrument.map_or_else(String::new, tag), detail: parts.join(" "), hidden: false };
    Some((row, Some(Found::DeepSky(i))))
}

fn constellation_row(
    e: &Entry,
    sky: &Sky,
    f: &Formats,
    at: &dyn Fn(f64) -> String,
) -> Option<(TonightRow, Option<Found>)> {
    let Target::Constellation(i) = e.target else { return None };
    let c = sky.data.constellations.get(i)?;
    let detail = format!("{} up in the {} at {}.", f.angle(e.altitude.to_degrees(), 0), compass(e.azimuth), at(e.best));
    let row = TonightRow { title: c.name.clone(), tag: String::new(), detail, hidden: false };
    Some((row, Some(Found::Constellation(i))))
}

/// "Best at 21:40, 64° up in the S."
fn best_text(e: &Entry, f: &Formats, at: &dyn Fn(f64) -> String) -> String {
    format!("Best at {}, {} up in the {}.", at(e.best), f.angle(e.altitude.to_degrees(), 0), compass(e.azimuth))
}

/// "Rises 14:05, sets 03:10.", in the order they come; "Up all night."
fn rise_set_text(e: &Entry, at: &dyn Fn(f64) -> String) -> String {
    if e.up_all_night {
        return "Up all night.".into();
    }
    let mut events: Vec<(f64, &str)> = Vec::new();
    if let Some(t) = e.rise {
        events.push((t, "rises"));
    }
    if let Some(t) = e.set {
        events.push((t, "sets"));
    }
    events.sort_by(|a, b| a.0.total_cmp(&b.0));
    let text: Vec<String> = events.iter().map(|(t, what)| format!("{what} {}", at(*t))).collect();
    match text.as_slice() {
        [] => String::new(),
        _ => format!("{}.", capital(&text.join(", "))),
    }
}

fn tag(i: Instrument) -> String {
    match i {
        Instrument::NakedEye => "Naked eye",
        Instrument::Binoculars => "Binoculars",
        Instrument::SmallTelescope => "Telescope",
        Instrument::LargeTelescope => "Large telescope",
        Instrument::Photographs => "Photographs",
    }
    .into()
}

/// "−2.6", "+0.4": magnitudes with a true minus sign.
fn signed(m: f64) -> String {
    let text = format!("{m:.1}");
    match text.strip_prefix('-') {
        Some(rest) => format!("−{rest}"),
        None => text,
    }
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}
