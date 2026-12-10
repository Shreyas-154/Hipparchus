// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The app's state: where the observer is, when it is, what the camera
//! shows, and what is selected. Each frame it is turned into a
//! `sky_render::Scene`.

use crate::settings::Settings;
use anyhow::{Result, anyhow, bail};
use sky_catalog::{SkyData, Star};
use sky_core::astrometry::AU_KM;
use sky_core::earth::ARCSEC;
use sky_core::frames::altaz_from_enu;
use sky_core::time::{DateTime, RotationSource, SECONDS_PER_DAY, now_jd};
use sky_core::{Atmosphere, Body, Ephemeris, Observer, SkyFrame, Vec3};
use sky_ephem::{BodyView, EPHEMERIS_FILE, Spk, solar_system};
use sky_render::{Camera, Scene, Selection, Toggles};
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
    pub observer: Observer,
    pub observer_name: String,
    pub camera: Camera,
    pub clock: Clock,
    pub toggles: Toggles,
    pub star_brightness: f32,
    pub star_saturation: f32,
    /// Refract starlight through a standard atmosphere for the observer's
    /// height; off shows the geometric sky.
    pub refraction: bool,
    pub selected: Option<Selection>,
}

impl ViewState {
    pub fn from_settings(s: &Settings) -> Self {
        Self {
            observer: Observer::from_degrees(s.observer.latitude, s.observer.longitude).at_height(s.observer.elevation),
            observer_name: s.observer.name.clone(),
            camera: Camera::from_degrees(s.view.azimuth, s.view.altitude, s.view.fov),
            clock: Clock::real_time(),
            toggles: Toggles {
                ground: s.display.ground,
                altaz_grid: s.display.altaz_grid,
                equatorial_grid: s.display.equatorial_grid,
                figures: s.display.constellations,
                boundaries: s.display.boundaries,
                atmosphere: s.display.atmosphere,
            },
            star_brightness: s.display.star_brightness,
            star_saturation: s.display.star_saturation.clamp(0.0, 1.0),
            refraction: s.display.refraction,
            selected: None,
        }
    }

    pub fn sky_frame(&self, sky: &Sky) -> SkyFrame {
        let air = self.refraction.then(|| Atmosphere::standard(self.observer.height));
        SkyFrame::new(self.clock.jd(), &self.observer, &sky.data.earth, air.as_ref(), sky.ephemeris())
    }

    /// The Sun, Moon and planets for this frame; empty without an
    /// ephemeris for the date.
    pub fn bodies(&self, sky: &Sky, frame: &SkyFrame) -> Vec<BodyView> {
        sky.ephemeris().map(|e| solar_system(frame, e)).unwrap_or_default()
    }

    /// Everything the renderer needs for one frame.
    pub fn scene<'a>(&'a self, sky: &'a Sky, frame: &'a SkyFrame, bodies: &'a [BodyView]) -> Scene<'a> {
        Scene {
            data: &sky.data,
            frame,
            bodies,
            camera: &self.camera,
            toggles: self.toggles,
            star_brightness: self.star_brightness,
            star_saturation: self.star_saturation,
            selected: self.selected,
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

    let target = match star.and_then(|i| stars.get(i).map(|s| (i, s))) {
        Some((i, s)) => {
            view.selected = Some(Selection::Star(i));
            s.astrometric(years, astrometry)
        }
        None => {
            let index = data.hip_index();
            let members: std::collections::BTreeSet<u32> =
                data.constellation(q).map(|c| c.lines.iter().flatten().copied().collect()).unwrap_or_default();
            if members.is_empty() {
                bail!("no star or constellation called '{q}'");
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

/// One-line status for the title bar.
pub fn status_line(view: &ViewState, sky: &Sky, frame: &SkyFrame, bodies: &[BodyView]) -> String {
    let data = &sky.data;
    let lat = view.observer.latitude.to_degrees();
    let lon = view.observer.longitude.to_degrees();
    let mut s = format!(
        "Hipparchus  ·  {} UTC ({})  ·  {} {:.2}°{} {:.2}°{}  ·  looking {:.0}° az, {:.0}° alt, field {:.1}°",
        DateTime::from_jd(frame.jd_utc),
        view.clock.describe_rate(),
        view.observer_name,
        lat.abs(),
        if lat >= 0.0 { "N" } else { "S" },
        lon.abs(),
        if lon >= 0.0 { "E" } else { "W" },
        view.camera.azimuth.to_degrees(),
        view.camera.altitude.to_degrees(),
        view.camera.fov.to_degrees(),
    );
    if frame.times.source == RotationSource::Model {
        s += "  ·  Earth rotation from a model";
    }
    if !view.refraction {
        s += "  ·  refraction off";
    }
    if !view.toggles.atmosphere {
        s += "  ·  atmosphere off";
    }
    if let (Some(spk), true) = (&sky.ephemeris, bodies.is_empty()) {
        let (first, last) = spk.coverage();
        s += &format!(
            "  ·  no Sun, Moon or planets for this date (the ephemeris covers {} to {})",
            DateTime::from_jd(first).year + 1,
            DateTime::from_jd(last).year
        );
    }
    match view.selected {
        Some(Selection::Star(i)) => {
            if let Some(star) = data.catalog.stars.get(i) {
                s += &format!("  ·  {}", describe_star(star, data, frame));
            }
        }
        Some(Selection::Body(b)) => {
            if let Some(v) = bodies.iter().find(|v| v.body() == b) {
                let place = data.constellation_at(v.sighting.geometric.normalize()).map(|c| c.name.as_str());
                s += &format!("  ·  {}", describe_body(v, frame, place));
            }
        }
        None => {}
    }
    s
}

/// Name, the constellation it is in, brightness, place, distance, phase
/// and size of the Sun, Moon or a planet.
pub fn describe_body(v: &BodyView, frame: &SkyFrame, constellation: Option<&str>) -> String {
    let body = v.body();
    let (ra, dec) = (frame.npb * v.sighting.apparent).to_spherical();
    let (alt, az) = altaz_from_enu(v.observed);
    let distance = match body {
        Body::Moon => format!("{} km", thousands((v.sighting.distance() * AU_KM).round() as u64)),
        _ => format!("{:.3} AU", v.sighting.distance()),
    };
    let place = constellation.map(|c| format!(", in {c}")).unwrap_or_default();
    let mut s = format!(
        "{}{place}, V {:.1}, RA {}, Dec {} (apparent), alt {:.2}°, az {:.2}°, {distance}",
        body.name(),
        v.magnitude,
        format_ra(ra),
        format_dec(dec),
        alt.to_degrees(),
        az.to_degrees(),
    );
    if body != Body::Sun {
        s += &format!(", {:.0}% lit", v.sighting.illuminated() * 100.0);
    }
    let diameter = 2.0 * v.angular_radius / ARCSEC;
    s += &if diameter >= 60.0 {
        format!(", {:.1}′ across", diameter / 60.0)
    } else {
        format!(", {diameter:.1}″ across")
    };
    s
}

/// 384400 → "384,400".
fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Name, designation, constellation, brightness and place of a star:
/// apparent right ascension and declination of date, and the altitude and
/// azimuth it is seen at.
pub fn describe_star(star: &Star, data: &SkyData, frame: &SkyFrame) -> String {
    let astrometric = star.astrometric(frame.years_since_j2000 + (2000.0 - data.catalog.epoch), &frame.astrometry);
    let (ra, dec) = (frame.npb * frame.apparent(astrometric)).to_spherical();
    let (alt, az) = altaz_from_enu(frame.observed(astrometric));
    let name = data.names.get(&star.hip).map(|n| format!("{n}, ")).unwrap_or_default();
    let designation = data.designations.get(&star.hip).and_then(|d| d.short()).map(|d| format!("{d}, "));
    let place = data.constellation_at(astrometric).map(|c| format!(", in {}", c.name)).unwrap_or_default();
    let mut s = format!(
        "{name}{}HIP {}{place}, V {:.2}, RA {}, Dec {} (apparent), alt {:.2}°, az {:.2}°",
        designation.unwrap_or_default(),
        star.hip,
        star.vmag,
        format_ra(ra),
        format_dec(dec),
        alt.to_degrees(),
        az.to_degrees(),
    );
    if star.parallax_mas > 1.0 {
        s += &format!(", about {:.0} ly", 3261.56 / star.parallax_mas);
    }
    s
}

/// Right ascension in hours, minutes and seconds of time, to a tenth of a
/// second. Whole-number arithmetic, so rounding never shows 60 seconds.
fn format_ra(ra: f64) -> String {
    let tenths = (ra.to_degrees() / 15.0 * 36_000.0).round().rem_euclid(864_000.0) as u32;
    format!("{:02}h {:02}m {:02}.{}s", tenths / 36_000, tenths / 600 % 60, tenths / 10 % 60, tenths % 10)
}

/// Declination in degrees, minutes and seconds of arc.
fn format_dec(dec: f64) -> String {
    let arcsec = (dec.to_degrees().abs() * 3600.0).round() as u32;
    let sign = if dec < 0.0 && arcsec > 0 { "−" } else { "+" };
    format!("{sign}{:02}° {:02}′ {:02}″", arcsec / 3600, arcsec / 60 % 60, arcsec % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinates_read_like_a_catalogue() {
        let hms = |h: f64, m: f64, s: f64| (h + m / 60.0 + s / 3600.0) * 15f64.to_radians();
        assert_eq!(format_ra(hms(6.0, 45.0, 8.917)), "06h 45m 08.9s");
        assert_eq!(format_ra(hms(1.0, 59.0, 59.96)), "02h 00m 00.0s");
        assert_eq!(format_ra(hms(23.0, 59.0, 59.99)), "00h 00m 00.0s");
        assert_eq!(format_dec((-16.716_116f64).to_radians()), "−16° 42′ 58″");
        assert_eq!(format_dec(89.999_99f64.to_radians()), "+90° 00′ 00″");
        assert_eq!(format_dec(-1e-9), "+00° 00′ 00″");
    }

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
            earth: sky_core::time::EarthOrientation::default(),
            warnings: Vec::new(),
        };
        let frame = SkyFrame::new(2_451_545.0, &Observer::from_degrees(51.4769, 0.0), &data.earth, None, None);
        let text = describe_star(&star, &data, &frame);
        // Within aberration and nutation (tens of arcseconds) of the J2000 place.
        assert!(text.starts_with("Sirius, α CMa, HIP 32349, V -1.46, RA 06h 45m "), "{text}");
        assert!(text.contains(", Dec −16° 4"), "{text}");
        assert!(text.contains("(apparent), alt "), "{text}");
    }

    #[test]
    fn body_readout() {
        // The Moon from Greenwich on 2026-12-09 21:00 UTC, from the DE440
        // excerpt the ephemeris tests use: a thin crescent 370,000 km away.
        let spk = Spk::parse(include_bytes!("../../../tests/golden/de440_excerpt.bsp")).unwrap();
        let eop = sky_core::time::EarthOrientation::default();
        let frame = SkyFrame::new(2_461_383.875, &Observer::from_degrees(51.4769, 0.0), &eop, None, Some(&spk));
        let moon = sky_ephem::view(&frame, &spk, Body::Moon).unwrap();
        let text = describe_body(&moon, &frame, None);
        assert!(text.starts_with("Moon, V -"), "{text}");
        assert!(describe_body(&moon, &frame, Some("Aquarius")).starts_with("Moon, in Aquarius, V -"));
        assert!(text.contains(" km, ") && text.contains("% lit, ") && text.ends_with("′ across"), "{text}");
        let jupiter = describe_body(&sky_ephem::view(&frame, &spk, Body::Jupiter).unwrap(), &frame, None);
        assert!(jupiter.contains(" AU, ") && jupiter.ends_with("″ across"), "{jupiter}");
        let sun = describe_body(&sky_ephem::view(&frame, &spk, Body::Sun).unwrap(), &frame, None);
        assert!(!sun.contains("lit"), "{sun}");
    }

    #[test]
    fn distances_read_easily() {
        assert_eq!(thousands(384_400), "384,400");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_000), "1,000");
        assert_eq!(thousands(0), "0");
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
