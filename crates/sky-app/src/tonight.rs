// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tonight, for the panel: the plan from sky-plan for the profile's place
//! and sky, kept until the clock leaves its night or the profile changes,
//! and written out in plain words and local times.

use crate::state::{Sky, ViewState, compass, deep_sky_kind, deep_sky_title, phase_name};
use sky_catalog::Found;
use sky_core::Body;
use sky_plan::{Entry, Hidden, Inputs, Instrument, NightKind, Target, Tonight, Twilight};
use sky_ui::settings::{Formats, Profile};
use sky_ui::tonight::{TonightRow, TonightSection, TonightView};

/// The plan and what the panel shows of it.
#[derive(Default)]
pub struct TonightCache {
    /// What it was made for: the profile, and the moment.
    made_for: Option<(Profile, f64)>,
    plan: Option<Tonight>,
    view: Option<TonightView>,
    /// What each row stands for, by section.
    targets: Vec<Vec<Option<Found>>>,
}

impl TonightCache {
    /// Plans again if the profile has changed or the clock has left the
    /// night the plan is for.
    pub fn update(&mut self, view: &ViewState, sky: &Sky) {
        let jd = view.clock.jd();
        let profile = &view.settings.profile;
        let current = match (&self.made_for, &self.plan) {
            (Some((p, made)), Some(plan)) => p == profile && jd >= *made && jd <= plan.night.end,
            (Some((p, made)), None) => p == profile && (jd - made).abs() < 0.5,
            _ => false,
        };
        if current {
            return;
        }
        self.plan = make_plan(view, sky, jd);
        (self.view, self.targets) = match &self.plan {
            Some(plan) => {
                let (v, t) = describe(plan, view, sky);
                (Some(v), t)
            }
            None => (None, Vec::new()),
        };
        self.made_for = Some((profile.clone(), jd));
    }

    pub fn view(&self) -> Option<&TonightView> {
        self.view.as_ref()
    }

    /// What a row stands for, and when it is best seen.
    pub fn target(&self, (section, row): (usize, usize)) -> Option<(Found, f64)> {
        let found = (*self.targets.get(section)?.get(row)?)?;
        let plan = self.plan.as_ref()?;
        let entries = [&plan.bodies, &plan.deep_sky, &plan.constellations];
        let best = entries
            .iter()
            .flat_map(|list| list.iter())
            .find(|e| found_of(e.target) == found)
            .map_or(plan.night.midnight, |e| e.best);
        Some((found, best))
    }
}

fn make_plan(view: &ViewState, sky: &Sky, now: f64) -> Option<Tonight> {
    let ephemeris = sky.ephemeris()?;
    let featured: Vec<usize> =
        sky.photos.iter().filter_map(|p| sky.data.deep_sky.iter().position(|d| d.id == p.object)).collect();
    sky_plan::plan(&Inputs {
        observer: view.observer(),
        eop: &sky.data.earth,
        ephemeris,
        deep_sky: &sky.data.deep_sky,
        featured: &featured,
        figures: &sky.figures,
        sky: view.settings.sky_quality(),
        now,
    })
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
