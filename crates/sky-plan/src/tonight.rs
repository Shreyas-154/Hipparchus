// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! What is worth seeing tonight: the Moon and planets, the galaxies,
//! clusters and nebulae that are high while it is dark, and the
//! constellations overhead in the evening, each with when it rises, when
//! it is best seen and what it takes to see it from the user's sky.

use crate::curve::Curve;
use crate::night::{HORIZON_REFRACTION, Night, NightKind, STEP, Timeline, Track, Twilight, altitude};
use crate::seeing::{EXTINCTION, Instrument, airmass, limit_at, moonlight};
use sky_catalog::DeepSky;
use sky_core::sky_quality::SkyQuality;
use sky_core::time::EarthOrientation;
use sky_core::{Body, Ephemeris, Observer, Vec3};

/// A deep-sky object worth listing stands at least this high (radians,
/// 20°) at its best during the dark hours.
const DEEP_SKY_ALTITUDE: f64 = 20.0 * std::f64::consts::PI / 180.0;
/// A planet or the Moon, 5° (they are bright enough to show low down).
const BODY_ALTITUDE: f64 = 5.0 * std::f64::consts::PI / 180.0;
/// A planet closer than this to the Sun (radians, 15°) is lost in its glare.
const SUN_GLARE: f64 = 15.0 * std::f64::consts::PI / 180.0;
/// Deep-sky objects listed, best first.
const DEEP_SKY_LISTED: usize = 30;
/// Constellations listed.
const CONSTELLATIONS_LISTED: usize = 6;
/// Moonlight that takes this much (magnitudes) off what can be seen is
/// worth saying.
const MOON_MATTERS: f64 = 0.5;

/// What tonight's plan is made from.
pub struct Inputs<'a> {
    pub observer: Observer,
    pub eop: &'a EarthOrientation,
    pub ephemeris: &'a dyn Ephemeris,
    pub deep_sky: &'a [DeepSky],
    /// Deep-sky objects always considered (those with photographs), by
    /// index, besides every Messier object and everything brighter than
    /// magnitude 7.5.
    pub featured: &'a [usize],
    /// Each constellation's figure: its middle (ICRS) and size, or None.
    pub figures: &'a [Option<(Vec3, f64)>],
    pub sky: SkyQuality,
    /// The moment the plan is for: the night under way, or the next one.
    pub now: f64,
}

/// Something in tonight's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Body(Body),
    /// Index into the deep-sky objects.
    DeepSky(usize),
    /// Index into the constellations.
    Constellation(usize),
}

/// Why a planet cannot be seen tonight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hidden {
    /// Too close to the Sun.
    InTheGlare,
    /// Not above the horizon while the sky is dark enough.
    Down,
}

/// One target through the night.
#[derive(Clone, Debug)]
pub struct Entry {
    pub target: Target,
    /// When it rises and sets within the night, if it does.
    pub rise: Option<f64>,
    pub set: Option<f64>,
    /// Above the horizon from the start of the night to its end.
    pub up_all_night: bool,
    /// When it is best seen while the sky is dark enough for it, and its
    /// altitude and azimuth then (radians).
    pub best: f64,
    pub altitude: f64,
    pub azimuth: f64,
    /// When it is high enough to list, within that time.
    pub up: Option<(f64, f64)>,
    /// Its magnitude at its best, before the air dims it.
    pub magnitude: Option<f64>,
    /// What it takes to see it then.
    pub instrument: Option<Instrument>,
    /// Magnitudes the Moon's light takes off what can be seen near it then.
    pub moonlight: f64,
    /// Why it cannot be seen, for a planet that cannot.
    pub hidden: Option<Hidden>,
}

/// The Moon tonight.
#[derive(Clone, Debug)]
pub struct MoonTonight {
    pub rise: Option<f64>,
    pub set: Option<f64>,
    /// Fraction of its disc lit at the night's midnight.
    pub illuminated: f64,
    /// Growing toward full.
    pub waxing: bool,
    /// When it is up during the darkest part of the night.
    pub up_in_the_dark: Vec<(f64, f64)>,
}

/// Tonight: the night itself and what is worth seeing in it.
#[derive(Clone, Debug)]
pub struct Tonight {
    pub night: Night,
    /// The darkest the night gets, and when.
    pub darkness: Option<(Twilight, (f64, f64))>,
    pub moon: Option<MoonTonight>,
    /// The Moon and the planets, Mercury to Neptune, in that order.
    pub bodies: Vec<Entry>,
    /// Best first.
    pub deep_sky: Vec<Entry>,
    /// Highest first at the evening's start.
    pub constellations: Vec<Entry>,
}

impl Entry {
    /// True when the Moon's light takes enough off what can be seen near
    /// it, at its best, to be worth saying.
    pub fn moon_matters(&self) -> bool {
        self.moonlight >= MOON_MATTERS
    }
}

/// Plans tonight. None if the ephemeris does not cover the dates.
pub fn plan(inputs: &Inputs) -> Option<Tonight> {
    // A day and a half on either side of now holds the night under way or
    // the next one, with room for the Sun's lowest point near the poles.
    let timeline =
        Timeline::new(&inputs.observer, inputs.eop, Some(inputs.ephemeris), inputs.now - 1.5, inputs.now + 1.5, STEP);
    let sun = timeline.body(inputs.ephemeris, Body::Sun)?;
    let night = Night::find(&sun.curve, inputs.now);
    let darkness = night.darkness();
    let moon = timeline.body(inputs.ephemeris, Body::Moon)?;
    let span = (night.start, night.end);
    // Planets show in twilight; faint things want the darkest sky there is.
    let civil = night.twilight(Twilight::Civil).unwrap_or(span);
    let dark = darkness.map_or(span, |(_, d)| d);
    let cx = Context { inputs, timeline: &timeline, night: &night, sun: &sun, moon: &moon };

    let mut bodies = Vec::new();
    if night.kind != NightKind::SunUp {
        bodies.push(cx.body_entry(Body::Moon, &moon, span));
        for body in [Body::Mercury, Body::Venus, Body::Mars, Body::Jupiter, Body::Saturn, Body::Uranus, Body::Neptune] {
            if let Some(track) = timeline.body(inputs.ephemeris, body) {
                bodies.push(cx.body_entry(body, &track, civil));
            }
        }
    }

    let mut deep_sky = Vec::new();
    if darkness.is_some() {
        for (i, d) in inputs.deep_sky.iter().enumerate() {
            let wanted = d.messier.is_some() || d.visual() < 7.5 || inputs.featured.contains(&i);
            if wanted && let Some(entry) = cx.deep_sky_entry(i, d, dark) {
                deep_sky.push(entry);
            }
        }
        // Easiest first: how far inside what the sky allows it is.
        let ease = |e: &Entry| e.instrument.map_or(9, |i| i as u8);
        deep_sky.sort_by(|a, b| {
            ease(a).cmp(&ease(b)).then(score(b).total_cmp(&score(a))).then(b.altitude.total_cmp(&a.altitude))
        });
        deep_sky.truncate(DEEP_SKY_LISTED);
    }

    let mut constellations = Vec::new();
    if night.kind != NightKind::SunUp {
        // The evening: an hour into the dark, or the middle of a short night.
        let evening = (dark.0 + 1.0 / 24.0).min(0.5 * (dark.0 + dark.1));
        for (i, figure) in inputs.figures.iter().enumerate() {
            let Some((centre, _)) = figure else { continue };
            let curve = timeline.fixed(*centre);
            let alt = curve.at(evening);
            if alt < 30f64.to_radians() {
                continue;
            }
            let mut entry = cx.fixed_entry(Target::Constellation(i), &curve, *centre, dark);
            entry.best = evening;
            entry.altitude = alt;
            entry.azimuth = azimuth_of(&timeline, *centre, evening);
            constellations.push(entry);
        }
        constellations.sort_by(|a, b| b.altitude.total_cmp(&a.altitude));
        constellations.truncate(CONSTELLATIONS_LISTED);
    }

    let moon_tonight = (night.kind != NightKind::SunUp).then(|| {
        let view = moon.view_at(night.midnight);
        let later = moon.view_at(night.midnight + 1.0);
        let level = -(HORIZON_REFRACTION + view.angular_radius);
        let (rise, set) = rise_and_set(&moon.curve, level, span);
        MoonTonight {
            rise,
            set,
            illuminated: view.sighting.illuminated(),
            waxing: later.sighting.illuminated() > view.sighting.illuminated(),
            up_in_the_dark: moon.curve.above(level, dark.0, dark.1),
        }
    });

    Some(Tonight { night, darkness, moon: moon_tonight, bodies, deep_sky, constellations })
}

/// How far inside the sky's limit an entry is, magnitudes.
fn score(e: &Entry) -> f64 {
    e.magnitude.map_or(f64::NEG_INFINITY, |m| -m) - e.moonlight
}

struct Context<'a> {
    inputs: &'a Inputs<'a>,
    timeline: &'a Timeline,
    night: &'a Night,
    sun: &'a Track,
    moon: &'a Track,
}

impl Context<'_> {
    /// The Moon or a planet, best seen in `window`.
    fn body_entry(&self, body: Body, track: &Track, window: (f64, f64)) -> Entry {
        let span = (self.night.start, self.night.end);
        let radius = track.view_at(self.night.midnight).angular_radius;
        let level = -(HORIZON_REFRACTION + if body == Body::Moon { radius } else { 0.0 });
        let (rise, set) = rise_and_set(&track.curve, level, span);
        let (best, alt) = track.curve.highest(window.0, window.1);
        let view = track.view_at(best);
        let sun = self.sun.view_at(best);
        let elongation = view.sighting.apparent.angle_to(sun.sighting.apparent);
        let mut entry = Entry {
            target: Target::Body(body),
            rise,
            set,
            up_all_night: rise.is_none() && set.is_none() && track.curve.at(span.0) > level,
            best,
            altitude: alt,
            azimuth: sky_core::frames::altaz_from_enu(view.topocentric).1,
            up: track.curve.above(BODY_ALTITUDE, window.0, window.1).into_iter().next(),
            magnitude: view.magnitude_known.then_some(view.magnitude),
            instrument: None,
            moonlight: 0.0,
            hidden: None,
        };
        if alt < BODY_ALTITUDE {
            entry.hidden = Some(if elongation < SUN_GLARE { Hidden::InTheGlare } else { Hidden::Down });
            return entry;
        }
        if body != Body::Moon {
            let moon_light = self.moonlight_at(best, view.sighting.apparent, alt);
            let limit = limit_at(&self.inputs.sky, alt, moon_light);
            let seen = view.magnitude + EXTINCTION * (airmass(alt) - 1.0);
            entry.instrument = Some(Instrument::needed(seen, false, limit));
            entry.moonlight = limit_at(&self.inputs.sky, alt, 0.0) - limit;
        } else {
            entry.instrument = Some(Instrument::NakedEye);
        }
        entry
    }

    /// A galaxy, cluster or nebula, if it is high enough while it is dark.
    fn deep_sky_entry(&self, i: usize, d: &DeepSky, dark: (f64, f64)) -> Option<Entry> {
        let dir = Vec3::from_f32(d.dir);
        let curve = self.timeline.fixed(dir);
        let (best, alt) = curve.highest(dark.0, dark.1);
        if alt < DEEP_SKY_ALTITUDE {
            return None;
        }
        let mut entry = self.fixed_entry(Target::DeepSky(i), &curve, dir, dark);
        let moon_light = self.moonlight_at(best, dir, alt);
        let limit = limit_at(&self.inputs.sky, alt, moon_light);
        let m = f64::from(d.visual());
        let seen = m + EXTINCTION * (airmass(alt) - 1.0);
        let instrument = Instrument::needed(seen, true, limit);
        if instrument == Instrument::LargeTelescope {
            return None;
        }
        entry.magnitude = d.magnitude().map(|_| m);
        entry.instrument = Some(instrument);
        entry.moonlight = limit_at(&self.inputs.sky, alt, 0.0) - limit;
        Some(entry)
    }

    /// Anything fixed among the stars, best seen in `window`.
    fn fixed_entry(&self, target: Target, curve: &Curve, dir: Vec3, window: (f64, f64)) -> Entry {
        let span = (self.night.start, self.night.end);
        let (rise, set) = rise_and_set(curve, -HORIZON_REFRACTION, span);
        let (best, alt) = curve.highest(window.0, window.1);
        Entry {
            target,
            rise,
            set,
            up_all_night: rise.is_none() && set.is_none() && curve.at(span.0) > -HORIZON_REFRACTION,
            best,
            altitude: alt,
            azimuth: azimuth_of(self.timeline, dir, best),
            up: curve.above(DEEP_SKY_ALTITUDE, window.0, window.1).into_iter().next(),
            magnitude: None,
            instrument: None,
            moonlight: 0.0,
            hidden: None,
        }
    }

    /// Moonlight toward an ICRS direction at `alt`, at `jd`, cd/m².
    fn moonlight_at(&self, jd: f64, dir: Vec3, alt: f64) -> f64 {
        let moon = self.moon.view_at(jd);
        let moon_alt = altitude(moon.topocentric);
        let k = moon.sighting.illuminated().clamp(0.0, 1.0);
        let phase = (2.0 * k - 1.0).clamp(-1.0, 1.0).acos();
        moonlight(phase, moon.sighting.apparent.angle_to(dir.normalize()), alt, moon_alt)
    }
}

/// The first rising and first setting through `level` within `span`.
fn rise_and_set(curve: &Curve, level: f64, span: (f64, f64)) -> (Option<f64>, Option<f64>) {
    let within = curve.crossings(level).into_iter().filter(|(t, _)| *t > span.0 && *t < span.1);
    let (mut rise, mut set) = (None, None);
    for (t, rising) in within {
        if rising && rise.is_none() {
            rise = Some(t);
        }
        if !rising && set.is_none() {
            set = Some(t);
        }
    }
    (rise, set)
}

/// The azimuth of a fixed direction at `jd`, from the nearest frame.
fn azimuth_of(timeline: &Timeline, dir: Vec3, jd: f64) -> f64 {
    let i = ((jd - timeline.start) / timeline.step).round().clamp(0.0, (timeline.frames.len() - 1) as f64);
    let f = &timeline.frames[i as usize];
    sky_core::frames::altaz_from_enu(f.icrs_to_enu * f.apparent(dir)).1
}
