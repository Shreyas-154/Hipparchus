// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The app's state: where the observer is, when it is, what the camera
//! shows, and what is selected. Each frame it is turned into a
//! `sky_render::Scene`.

use anyhow::{Result, anyhow, bail};
use sky_catalog::{DeepSky, SkyData, Star};
use sky_core::astrometry::AU_KM;
use sky_core::earth::ARCSEC;
use sky_core::frames::altaz_from_enu;
use sky_core::time::{DateTime, RotationSource, SECONDS_PER_DAY, now_jd};
use sky_core::{Atmosphere, Body, Ephemeris, Observer, SkyFrame, Vec3};
use sky_ephem::{BodyView, EPHEMERIS_FILE, Spk, solar_system};
use sky_render::{Camera, Scene, Selection, Toggles};
use sky_ui::chrome::Site;
use sky_ui::format::Zone;
use sky_ui::settings::{Experience, Formats, Settings};
use std::path::Path;
use std::time::Instant;

/// Everything loaded from the sky-data folder.
pub struct Sky {
    pub data: SkyData,
    /// JPL DE440 for the Sun, Moon and planets; None if the file is missing
    /// or unreadable (a warning says why).
    pub ephemeris: Option<Spk>,
}

impl Sky {
    pub fn load(dir: &Path) -> Result<Self> {
        let mut data = SkyData::load(dir)?;
        let ephemeris = match Spk::load(&dir.join(EPHEMERIS_FILE)) {
            Ok(spk) => Some(spk),
            Err(e) => {
                data.warnings.push(format!(
                    "no Sun, Moon or planets ({e}); build {EPHEMERIS_FILE} with: python tools/pipeline/skydata.py all"
                ));
                None
            }
        };
        Ok(Self { data, ephemeris })
    }

    pub fn ephemeris(&self) -> Option<&dyn Ephemeris> {
        self.ephemeris.as_ref().map(|e| e as &dyn Ephemeris)
    }
}

/// Julian dates outside this range are refused: the calendar code needs
/// JD ≥ 0, and precession is meaningless far beyond a few millennia.
const JD_RANGE: (f64, f64) = (0.0, 5_373_484.5); // −4712 .. 9999

/// Time rates offered by the faster/slower keys, in simulated seconds per
/// real second.
const RATES: [f64; 13] = [
    -31_557_600.0,
    -2_592_000.0,
    -86_400.0,
    -3_600.0,
    -60.0,
    -1.0,
    0.0,
    1.0,
    60.0,
    3_600.0,
    86_400.0,
    2_592_000.0,
    31_557_600.0,
];

/// Simulated time. Real time by default; can run faster, backwards or stop.
pub struct Clock {
    base_jd: f64,
    base: Instant,
    rate: f64,
    paused: bool,
}

impl Clock {
    pub fn real_time() -> Self {
        Self::starting_at(now_jd())
    }

    pub fn starting_at(jd: f64) -> Self {
        Self { base_jd: jd, base: Instant::now(), rate: 1.0, paused: false }
    }

    pub fn jd(&self) -> f64 {
        if self.paused {
            return self.base_jd;
        }
        let jd = self.base_jd + self.base.elapsed().as_secs_f64() * self.rate / SECONDS_PER_DAY;
        jd.clamp(JD_RANGE.0, JD_RANGE.1)
    }

    fn rebase(&mut self) {
        self.base_jd = self.jd();
        self.base = Instant::now();
    }

    pub fn toggle_pause(&mut self) {
        self.rebase();
        self.paused = !self.paused;
    }

    pub fn reset_to_now(&mut self) {
        *self = Self::real_time();
    }

    pub fn faster(&mut self) {
        self.rebase();
        self.rate = RATES.iter().copied().find(|&r| r > self.rate).unwrap_or(self.rate);
    }

    pub fn slower(&mut self) {
        self.rebase();
        self.rate = RATES.iter().rev().copied().find(|&r| r < self.rate).unwrap_or(self.rate);
    }

    pub fn step_days(&mut self, days: f64) {
        self.rebase();
        self.base_jd = (self.base_jd + days).clamp(JD_RANGE.0, JD_RANGE.1);
    }

    /// True when the sky moves fast enough to need continuous redraws.
    pub fn is_fast(&self) -> bool {
        !self.paused && self.rate.abs() >= 60.0
    }

    pub fn describe_rate(&self) -> String {
        if self.paused || self.rate == 0.0 {
            return "paused".into();
        }
        let sign = if self.rate < 0.0 { "−" } else { "" };
        let r = self.rate.abs();
        let text = match r {
            r if r >= 31_557_600.0 => format!("{} yr/s", r / 31_557_600.0),
            r if r >= 86_400.0 => format!("{} d/s", r / 86_400.0),
            r if r >= 3_600.0 => format!("{} h/s", r / 3_600.0),
            r if r >= 60.0 => format!("{} min/s", r / 60.0),
            r => format!("{r}×"),
        };
        format!("{sign}{text}")
    }
}

pub struct ViewState {
    /// Everything the settings hold, as in effect now: the files' values,
    /// changed by the command line and by the user since.
    pub settings: Settings,
    pub camera: Camera,
    pub clock: Clock,
    pub selected: Option<Selection>,
    /// The time zone named in the profile.
    pub zone: Zone,
}

impl ViewState {
    pub fn new(settings: Settings) -> Self {
        let zone = Zone::from_setting(&settings.profile.home.time_zone);
        let mut view = Self {
            camera: Camera::from_degrees(0.0, 0.0, 60.0),
            settings,
            clock: Clock::real_time(),
            selected: None,
            zone,
        };
        view.camera = view.start_camera();
        view
    }

    /// Where the view starts, and where Home returns to.
    pub fn start_camera(&self) -> Camera {
        let v = &self.settings.view;
        Camera::from_degrees(v.azimuth, v.altitude, v.fov)
    }

    pub fn observer(&self) -> Observer {
        let home = &self.settings.profile.home;
        Observer::from_degrees(home.latitude, home.longitude).at_height(home.elevation)
    }

    pub fn formats(&self) -> &Formats {
        &self.settings.profile.formats
    }

    pub fn experience(&self) -> Experience {
        self.settings.profile.you.experience
    }

    pub fn toggles(&self) -> Toggles {
        let d = &self.settings.display;
        Toggles {
            stars: d.stars,
            deep_sky: d.deep_sky,
            deep_sky_names: d.deep_sky_names,
            planets: d.planets,
            sun_and_moon: d.sun_and_moon,
            star_names: d.star_names,
            constellation_names: d.constellation_names,
            planet_names: d.planet_names,
            compass: d.compass,
            ground: d.ground,
            altaz_grid: d.altaz_grid,
            equatorial_grid: d.equatorial_grid,
            figures: d.constellations,
            boundaries: d.boundaries,
            atmosphere: d.atmosphere,
        }
    }

    /// Reloads the time zone if the profile names a different one.
    pub fn sync_zone(&mut self) {
        if self.zone.setting != self.settings.profile.home.time_zone {
            self.zone = Zone::from_setting(&self.settings.profile.home.time_zone);
        }
    }

    pub fn sky_frame(&self, sky: &Sky) -> SkyFrame {
        let observer = self.observer();
        let air = self.settings.display.refraction.then(|| Atmosphere::standard(observer.height));
        SkyFrame::new(self.clock.jd(), &observer, &sky.data.earth, air.as_ref(), sky.ephemeris())
    }

    /// The Sun, Moon and planets for this frame; empty without an
    /// ephemeris for the date.
    pub fn bodies(&self, sky: &Sky, frame: &SkyFrame) -> Vec<BodyView> {
        sky.ephemeris().map(|e| solar_system(frame, e)).unwrap_or_default()
    }

    /// Everything the renderer needs for one frame.
    pub fn scene<'a>(&'a self, sky: &'a Sky, frame: &'a SkyFrame, bodies: &'a [BodyView]) -> Scene<'a> {
        let d = &self.settings.display;
        Scene {
            data: &sky.data,
            frame,
            bodies,
            camera: &self.camera,
            toggles: self.toggles(),
            star_brightness: d.star_brightness,
            star_saturation: d.star_saturation.clamp(0.0, 1.0),
            selected: self.selected,
            sky_quality: self.settings.sky_quality(),
            name_depth: self.experience().name_depth(),
        }
    }
}

/// Points the camera at the Sun, Moon or a planet, or a star (IAU name,
/// Bayer or Flamsteed designation, or HIP number), which also selects it,
/// or at a constellation (name, genitive or abbreviation). Returns the
/// target's altitude in degrees.
pub fn look_at(view: &mut ViewState, sky: &Sky, query: &str) -> Result<f64> {
    let q = query.trim();
    let data = &sky.data;
    let frame = view.sky_frame(sky);
    if let Some(body) = Body::from_name(q).filter(|&b| b != Body::Earth) {
        let ephemeris = sky.ephemeris().ok_or_else(|| anyhow!("{} needs {EPHEMERIS_FILE}", body.name()))?;
        let seen = sky_ephem::view(&frame, ephemeris, body)
            .ok_or_else(|| anyhow!("the ephemeris does not cover this date, so {} cannot be placed", body.name()))?;
        view.selected = Some(Selection::Body(body));
        let (alt, az) = altaz_from_enu(seen.observed);
        view.camera.set(az, alt, view.camera.fov);
        return Ok(alt.to_degrees());
    }
    let years = frame.years_since_j2000 + (2000.0 - data.catalog.epoch);
    let stars = &data.catalog.stars;
    let astrometry = &frame.astrometry;

    let digits = q.strip_prefix("HIP").or_else(|| q.strip_prefix("hip")).unwrap_or(q).trim();
    let star = match digits.parse::<u32>() {
        Ok(hip) => stars.iter().position(|s| s.hip == hip),
        Err(_) => data
            .names
            .iter()
            .find(|(_, n)| n.eq_ignore_ascii_case(q))
            .and_then(|(hip, _)| stars.iter().position(|s| s.hip == *hip))
            .or_else(|| data.find_designated(q)),
    };

    let star = star.and_then(|i| stars.get(i).map(|s| (i, s)));
    let deep =
        if star.is_none() { data.find_deep_sky(q).and_then(|i| data.deep_sky.get(i).map(|d| (i, d))) } else { None };
    let target = match (star, deep) {
        (Some((i, s)), _) => {
            view.selected = Some(Selection::Star(i));
            s.astrometric(years, astrometry)
        }
        (None, Some((i, d))) => {
            view.selected = Some(Selection::DeepSky(i));
            Vec3::from_f32(d.dir)
        }
        (None, None) => {
            let index = data.hip_index();
            let members: std::collections::BTreeSet<u32> =
                data.constellation(q).map(|c| c.lines.iter().flatten().copied().collect()).unwrap_or_default();
            if members.is_empty() {
                bail!("no star, deep-sky object or constellation called '{q}'");
            }
            members
                .iter()
                .filter_map(|h| index.get(h).and_then(|&i| stars.get(i)))
                .fold(Vec3::default(), |a, s| a + s.astrometric(years, astrometry))
                .normalize()
        }
    };
    let (alt, az) = altaz_from_enu(frame.observed(target));
    view.camera.set(az, alt, view.camera.fov);
    Ok(alt.to_degrees())
}

/// What the site nameplate shows: the place, its coordinates, the local
/// date and time, and anything that makes the sky less than accurate.
pub fn site(view: &ViewState, sky: &Sky, frame: &SkyFrame, bodies: &[BodyView]) -> Site {
    let f = view.formats();
    let home = &view.settings.profile.home;
    let local = view.zone.local(frame.jd_utc);
    let utc = DateTime::from_jd(frame.jd_utc);
    let lst = frame.lst.to_degrees().rem_euclid(360.0) / 15.0;
    let lst = format!("{:02}h {:02}m", lst.floor() as u32, ((lst.fract() * 60.0).floor() as u32).min(59));
    let mut notes = Vec::new();
    if !view.settings.display.refraction {
        notes.push("Refraction off".to_string());
    }
    if !view.settings.display.atmosphere {
        notes.push("Daylight off".to_string());
    }
    if frame.times.source == RotationSource::Model {
        notes.push("Earth rotation from a model".to_string());
    }
    if let (Some(spk), true) = (&sky.ephemeris, bodies.is_empty()) {
        let (first, last) = spk.coverage();
        notes.push(format!(
            "No Sun, Moon or planets: the ephemeris covers {} to {}",
            DateTime::from_jd(first).year + 1,
            DateTime::from_jd(last).year
        ));
    }
    let rate = view.clock.describe_rate();
    Site {
        place: if home.name.trim().is_empty() { "Unnamed site".to_string() } else { home.name.clone() },
        coordinates: format!("{}  {}", f.latitude(home.latitude), f.longitude(home.longitude)),
        height: f.height(home.elevation),
        date: f.date(&local.time),
        time: f.time(&local.time, true),
        zone: local.zone_text(),
        detail: format!("UTC {} {}\nLocal sidereal time {lst}", f.date(&utc), f.time(&utc, true)),
        rate: (rate != "1×").then_some(rate),
        notes,
    }
}

/// The window title: the app's name and, when something is selected, what
/// it is and where.
pub fn title(view: &ViewState, sky: &Sky, frame: &SkyFrame, bodies: &[BodyView]) -> String {
    let data = &sky.data;
    let readout = match view.selected {
        Some(Selection::Star(i)) => {
            data.catalog.stars.get(i).map(|star| describe_star(star, data, frame, view.formats(), view.experience()))
        }
        Some(Selection::Body(b)) => bodies.iter().find(|v| v.body() == b).map(|v| {
            let place = data.constellation_at(v.sighting.geometric.normalize()).map(|c| c.name.as_str());
            describe_body(v, frame, place, view.formats(), view.experience())
        }),
        Some(Selection::DeepSky(i)) => {
            data.deep_sky.get(i).map(|d| describe_deep_sky(d, data, frame, view.formats(), view.experience()))
        }
        None => None,
    };
    match readout {
        Some(r) => format!("Hipparchus  ·  {r}"),
        None => "Hipparchus".to_string(),
    }
}

/// The nearest of sixteen compass points to an azimuth in radians.
fn compass(azimuth: f64) -> &'static str {
    const POINTS: [&str; 16] =
        ["N", "NNE", "NE", "ENE", "E", "ESE", "SE", "SSE", "S", "SSW", "SW", "WSW", "W", "WNW", "NW", "NNW"];
    let i = (azimuth.to_degrees().rem_euclid(360.0) / 22.5).round() as usize % 16;
    POINTS[i]
}

/// Where something is, for a beginner: "34° up in the SSE", or below the
/// horizon.
fn plain_place(alt: f64, az: f64, f: &Formats) -> String {
    if alt < 0.0 {
        format!("{} below the horizon, {}", f.angle(-alt.to_degrees(), 0), compass(az))
    } else {
        format!("{} up in the {}", f.angle(alt.to_degrees(), 0), compass(az))
    }
}

/// Name, the constellation it is in, brightness, place, distance, phase
/// and size of the Sun, Moon or a planet. A beginner gets the plain part.
pub fn describe_body(
    v: &BodyView,
    frame: &SkyFrame,
    constellation: Option<&str>,
    f: &Formats,
    experience: Experience,
) -> String {
    let body = v.body();
    let (ra, dec) = (frame.npb * v.sighting.apparent).to_spherical();
    let (alt, az) = altaz_from_enu(v.observed);
    let distance = match body {
        Body::Moon => f.distance_km(v.sighting.distance() * AU_KM),
        _ => format!("{:.3} AU", v.sighting.distance()),
    };
    let place = constellation.map(|c| format!(", in {c}")).unwrap_or_default();
    let lit = if body == Body::Sun { String::new() } else { format!(", {:.0}% lit", v.sighting.illuminated() * 100.0) };
    if experience == Experience::Beginner {
        return format!(
            "{}{place}, magnitude {:.1}, {}{lit}, {distance} away",
            body.name(),
            v.magnitude,
            plain_place(alt, az, f)
        );
    }
    let mut s = format!(
        "{}{place}, V {:.1}, RA {}, Dec {} (apparent), alt {}, az {}, {distance}{lit}",
        body.name(),
        v.magnitude,
        f.ra(ra),
        f.dec(dec),
        f.angle(alt.to_degrees(), 2),
        f.angle(az.to_degrees(), 2),
    );
    let diameter = 2.0 * v.angular_radius / ARCSEC;
    s += &if diameter >= 60.0 {
        format!(", {:.1}′ across", diameter / 60.0)
    } else {
        format!(", {diameter:.1}″ across")
    };
    s
}

/// An angle in arcminutes as people write sizes: "3.0°", "8.5′", "45′",
/// "40″".
fn arcmin_text(x: f32) -> String {
    match x {
        x if x >= 60.0 => format!("{:.1}°", x / 60.0),
        x if x >= 10.0 => format!("{x:.0}′"),
        x if x >= 1.0 => format!("{x:.1}′"),
        x => format!("{:.0}″", x * 60.0),
    }
}

/// What a galaxy, cluster or nebula is, where, how bright and how big. A
/// beginner gets the plain part; an expert also gets the J2000 place and
/// the surface brightness.
pub fn describe_deep_sky(d: &DeepSky, data: &SkyData, frame: &SkyFrame, f: &Formats, experience: Experience) -> String {
    let dir = Vec3::from_f32(d.dir);
    let (ra, dec) = (frame.npb * frame.apparent(dir)).to_spherical();
    let (alt, az) = altaz_from_enu(frame.observed(dir));
    let constellation = data.constellation(&d.constellation).map_or(d.constellation.as_str(), |c| c.name.as_str());
    let kind =
        if d.hubble.is_empty() { d.kind.words().to_string() } else { format!("{} ({})", d.kind.words(), d.hubble) };
    let size = match (d.major, d.minor) {
        (a, _) if a <= 0.0 => None,
        (a, b) if (a - b).abs() < 0.01 * a => Some(format!("{} across", arcmin_text(a))),
        (a, b) => Some(format!("{} × {}", arcmin_text(a), arcmin_text(b))),
    };
    let name = d.names.first();
    if experience == Experience::Beginner {
        let called = match (name, d.messier) {
            (Some(n), Some(m)) => format!("{n} (M{m})"),
            (Some(n), None) => n.clone(),
            (None, _) => d.short(),
        };
        let mut s = format!("{called}, a {} in {constellation}", d.kind.words());
        if let Some(m) = d.magnitude() {
            s += &format!(", magnitude {m:.1}");
        }
        s += &format!(", {}", plain_place(alt, az, f));
        if let Some(size) = size {
            s += &format!(", {size}");
        }
        return s;
    }
    let mut s = d.short();
    if let Some(n) = name {
        s += &format!(", {n}");
    }
    if d.messier.is_some() {
        s += &format!(", {}", d.id);
    }
    s += &format!(", {kind} in {constellation}");
    match (d.vmag, d.bmag) {
        (Some(v), _) => s += &format!(", V {v:.1}"),
        (None, Some(b)) => s += &format!(", B {b:.1}"),
        (None, None) => {}
    }
    if let Some(size) = size {
        s += &format!(", {size}");
    }
    s += &format!(
        ", RA {}, Dec {} (apparent), alt {}, az {}",
        f.ra(ra),
        f.dec(dec),
        f.angle(alt.to_degrees(), 2),
        f.angle(az.to_degrees(), 2)
    );
    if experience == Experience::Expert {
        let (ra0, dec0) = dir.to_spherical();
        s += &format!(", J2000 RA {}, Dec {}", f.ra(ra0), f.dec(dec0));
        if let Some(sb) = d.surface {
            s += &format!(", surface brightness {sb:.1}");
        }
    }
    s
}

/// Name, designation, constellation, brightness and place of a star:
/// apparent right ascension and declination of date, and the altitude and
/// azimuth it is seen at. A beginner gets the plain part; an expert also
/// gets the J2000 place.
pub fn describe_star(star: &Star, data: &SkyData, frame: &SkyFrame, f: &Formats, experience: Experience) -> String {
    let astrometric = star.astrometric(frame.years_since_j2000 + (2000.0 - data.catalog.epoch), &frame.astrometry);
    let (ra, dec) = (frame.npb * frame.apparent(astrometric)).to_spherical();
    let (alt, az) = altaz_from_enu(frame.observed(astrometric));
    let name = data.names.get(&star.hip);
    let designation = data.designations.get(&star.hip).and_then(|d| d.short());
    let place = data.constellation_at(astrometric).map(|c| format!(", in {}", c.name)).unwrap_or_default();
    let distance = (star.parallax_mas > 1.0).then(|| format!(", about {:.0} ly", 3261.56 / star.parallax_mas));
    if experience == Experience::Beginner {
        let called = name.cloned().or(designation).unwrap_or_else(|| format!("HIP {}", star.hip));
        return format!(
            "{called}{place}, magnitude {:.1}, {}{}",
            star.vmag,
            plain_place(alt, az, f),
            distance.unwrap_or_default()
        );
    }
    let mut s = format!(
        "{}{}HIP {}{place}, V {:.2}, RA {}, Dec {} (apparent), alt {}, az {}",
        name.map(|n| format!("{n}, ")).unwrap_or_default(),
        designation.map(|d| format!("{d}, ")).unwrap_or_default(),
        star.hip,
        star.vmag,
        f.ra(ra),
        f.dec(dec),
        f.angle(alt.to_degrees(), 2),
        f.angle(az.to_degrees(), 2),
    );
    if experience == Experience::Expert {
        let (ra0, dec0) = astrometric.to_spherical();
        s += &format!(", J2000 RA {}, Dec {}", f.ra(ra0), f.dec(dec0));
    }
    if let Some(d) = distance {
        s += &d;
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn star_readout() {
        use sky_catalog::{Designation, StarCatalog};
        let dir = Vec3::from_spherical(101.287_155f64.to_radians(), (-16.716_116f64).to_radians()).to_f32();
        let star = Star { dir, vmag: -1.46, vel: [0.0; 3], bv: 0.0, hip: 32349, parallax_mas: 379.21 };
        let data = SkyData {
            catalog: StarCatalog { epoch: 2000.0, source: String::new(), stars: vec![star] },
            names: [(32349, "Sirius".to_string())].into(),
            constellations: Vec::new(),
            boundaries: None,
            designations: [(32349, Designation { bayer: "alf".into(), flamsteed: 9, constellation: "CMa".into() })]
                .into(),
            deep_sky: Vec::new(),
            earth: sky_core::time::EarthOrientation::default(),
            warnings: Vec::new(),
        };
        let frame = SkyFrame::new(2_451_545.0, &Observer::from_degrees(51.4769, 0.0), &data.earth, None, None);
        let f = Formats::default();
        let text = describe_star(&star, &data, &frame, &f, Experience::Observer);
        // Within aberration and nutation (tens of arcseconds) of the J2000 place.
        assert!(text.starts_with("Sirius, α CMa, HIP 32349, V -1.46, RA 06h 45m "), "{text}");
        assert!(text.contains(", Dec −16° 4"), "{text}");
        assert!(text.contains("(apparent), alt ") && text.ends_with(", about 9 ly"), "{text}");
        assert!(!text.contains("J2000"), "{text}");
        let expert = describe_star(&star, &data, &frame, &f, Experience::Expert);
        assert!(expert.contains(", J2000 RA 06h 45m 08.9s, Dec −16° 42′ 58″, about 9 ly"), "{expert}");
        let plain = describe_star(&star, &data, &frame, &f, Experience::Beginner);
        assert!(plain.starts_with("Sirius, magnitude -1.5, ") && plain.ends_with(", about 9 ly"), "{plain}");
        assert!(plain.contains("below the horizon") || plain.contains(" up in the "), "{plain}");
    }

    #[test]
    fn body_readout() {
        // The Moon from Greenwich on 2026-12-09 21:00 UTC, from the DE440
        // excerpt the ephemeris tests use: a thin crescent 370,000 km away.
        let spk = Spk::parse(include_bytes!("../../../tests/golden/de440_excerpt.bsp")).unwrap();
        let eop = sky_core::time::EarthOrientation::default();
        let frame = SkyFrame::new(2_461_383.875, &Observer::from_degrees(51.4769, 0.0), &eop, None, Some(&spk));
        let moon = sky_ephem::view(&frame, &spk, Body::Moon).unwrap();
        let mut f = Formats::default();
        let o = Experience::Observer;
        let text = describe_body(&moon, &frame, None, &f, o);
        assert!(text.starts_with("Moon, V -"), "{text}");
        assert!(describe_body(&moon, &frame, Some("Aquarius"), &f, o).starts_with("Moon, in Aquarius, V -"));
        assert!(text.contains(" km, ") && text.contains("% lit, ") && text.ends_with("′ across"), "{text}");
        let jupiter = describe_body(&sky_ephem::view(&frame, &spk, Body::Jupiter).unwrap(), &frame, None, &f, o);
        assert!(jupiter.contains(" AU, ") && jupiter.ends_with("″ across"), "{jupiter}");
        let sun = describe_body(&sky_ephem::view(&frame, &spk, Body::Sun).unwrap(), &frame, None, &f, o);
        assert!(!sun.contains("lit"), "{sun}");
        f.units = sky_ui::settings::Units::Imperial;
        let plain = describe_body(&moon, &frame, None, &f, Experience::Beginner);
        assert!(plain.starts_with("Moon, magnitude -") && plain.ends_with(" mi away"), "{plain}");
    }

    #[test]
    fn deep_sky_readout() {
        use sky_catalog::{DeepSkyKind, StarCatalog};
        let (ra, dec) = (10.684_79f64.to_radians(), 41.269_06f64.to_radians());
        let m31 = DeepSky {
            id: "NGC 224".into(),
            kind: DeepSkyKind::Galaxy,
            dir: Vec3::from_spherical(ra, dec).to_f32(),
            major: 177.83,
            minor: 69.66,
            pa: Some(35.0),
            vmag: Some(3.44),
            bmag: Some(4.29),
            surface: Some(23.63),
            hubble: "Sb".into(),
            constellation: "And".into(),
            messier: Some(31),
            names: vec!["Andromeda Galaxy".into()],
            aliases: Vec::new(),
        };
        let data = SkyData {
            catalog: StarCatalog { epoch: 2000.0, source: String::new(), stars: Vec::new() },
            names: Default::default(),
            constellations: Vec::new(),
            boundaries: None,
            designations: Default::default(),
            deep_sky: vec![m31.clone()],
            earth: sky_core::time::EarthOrientation::default(),
            warnings: Vec::new(),
        };
        let frame = SkyFrame::new(2_451_545.0, &Observer::from_degrees(51.4769, 0.0), &data.earth, None, None);
        let f = Formats::default();
        let text = describe_deep_sky(&m31, &data, &frame, &f, Experience::Observer);
        assert!(
            text.starts_with("M31, Andromeda Galaxy, NGC 224, galaxy (Sb) in And, V 3.4, 3.0° × 1.2°, RA 00h 4"),
            "{text}"
        );
        assert!(!text.contains("J2000"), "{text}");
        let expert = describe_deep_sky(&m31, &data, &frame, &f, Experience::Expert);
        assert!(expert.ends_with(", J2000 RA 00h 42m 44.3s, Dec +41° 16′ 09″, surface brightness 23.6"), "{expert}");
        let plain = describe_deep_sky(&m31, &data, &frame, &f, Experience::Beginner);
        assert!(plain.starts_with("Andromeda Galaxy (M31), a galaxy in And, magnitude 3.4, "), "{plain}");
        assert_eq!(arcmin_text(8.46), "8.5′");
        assert_eq!(arcmin_text(0.5), "30″");
    }

    #[test]
    fn compass_points() {
        assert_eq!(compass(0.0), "N");
        assert_eq!(compass(157.5f64.to_radians()), "SSE");
        assert_eq!(compass(359.0f64.to_radians()), "N");
        assert_eq!(compass(-90.0f64.to_radians()), "W");
    }

    #[test]
    fn rates_step_through_zero() {
        let mut c = Clock::starting_at(2_460_000.0);
        c.slower();
        assert_eq!(c.describe_rate(), "paused");
        c.slower();
        assert_eq!(c.describe_rate(), "−1×");
        c.faster();
        c.faster();
        c.faster();
        assert_eq!(c.describe_rate(), "1 min/s");
    }

    #[test]
    fn rate_names() {
        // 1× → 1 min/s → 1 h/s → 1 d/s → 30 d/s
        let mut c = Clock::starting_at(2_460_000.0);
        for _ in 0..4 {
            c.faster();
        }
        assert_eq!(c.describe_rate(), "30 d/s");
        c.faster();
        assert_eq!(c.describe_rate(), "1 yr/s");
    }
}
