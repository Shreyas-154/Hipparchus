// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The major moons of Jupiter, Saturn, Uranus and Neptune.
//!
//! Positions come from `moons.bin` (docs/skydata-format.md), which the
//! pipeline fits from JPL's satellite ephemerides (JUP365, SAT441, URA184,
//! NEP098, the solutions JPL Horizons uses) to within 5 km: each moon relative to its planet's centre, and
//! each planet's centre relative to its system's barycentre, which is all
//! DE440 gives. [`centre_planets`] moves the planets from their barycentres
//! to their centres (up to 230 km for Jupiter, 0.07″), and [`moon_views`]
//! places each moon in the sky: where it is seen, how big and bright, and
//! whether it stands in its planet's shadow.
//!
//! Sizes are the IAU's mean radii (Archinal and others 2018); brightness
//! is each moon's absolute magnitude V(1,0) with a linear phase law.

use crate::view::BodyView;
use sky_core::astrometry::{AU_KM, C_AU_PER_DAY};
use sky_core::{Body, Ephemeris, Moon, SkyFrame, Vec3};
use std::path::{Path, PathBuf};

pub const MOONS_FILE: &str = "moons.bin";
/// moons.bin is a few tens of megabytes; anything far larger is refused
/// before it is read.
pub const MAX_MOONS_BYTES: u64 = 256 * 1024 * 1024;
const MAGIC: &[u8; 8] = b"HIPMOONS";
const VERSION: u32 = 1;
const HEADER: usize = 64;
const ENTRY: usize = 40;
const MAX_ENTRIES: usize = 4096;
const MAX_DEGREE: usize = 32;

/// The NAIF code of a planet's centre.
fn planet_naif(body: Body) -> Option<u32> {
    match body {
        Body::Jupiter => Some(599),
        Body::Saturn => Some(699),
        Body::Uranus => Some(799),
        Body::Neptune => Some(899),
        _ => None,
    }
}

#[derive(Debug, thiserror::Error)]
pub enum MoonFileError {
    #[error("{path}: {source}")]
    Io { path: PathBuf, source: std::io::Error },
    #[error("{path}: {len} bytes is larger than the limit of {cap}")]
    TooLarge { path: PathBuf, len: u64, cap: u64 },
    #[error("not a moons file (bad magic or version)")]
    NotMoons,
    #[error("the file is shorter than its tables say")]
    Short,
    #[error("entry {index}: {what}")]
    Entry { index: usize, what: &'static str },
}

/// One stretch of Chebyshev records for one body.
#[derive(Clone, Debug)]
struct Span {
    naif: u32,
    start_jd: f64,
    interval: f64,
    records: usize,
    degree: usize,
    /// records × 3 × degree, km.
    coeffs: Vec<f32>,
}

/// The positions in moons.bin.
#[derive(Clone, Debug)]
pub struct MoonEphemeris {
    spans: Vec<Span>,
    first_jd: f64,
    last_jd: f64,
}

impl MoonEphemeris {
    pub fn load(path: &Path) -> Result<Self, MoonFileError> {
        let io = |source| MoonFileError::Io { path: path.to_path_buf(), source };
        let len = std::fs::metadata(path).map_err(io)?.len();
        if len > MAX_MOONS_BYTES {
            return Err(MoonFileError::TooLarge { path: path.to_path_buf(), len, cap: MAX_MOONS_BYTES });
        }
        Self::parse(&std::fs::read(path).map_err(io)?)
    }

    /// Reads moons.bin, refusing it whole if any table or number is wrong.
    pub fn parse(b: &[u8]) -> Result<Self, MoonFileError> {
        let u32_at = |o: usize| b.get(o..o + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]));
        let f64_at = |o: usize| b.get(o..o + 8).and_then(|s| s.try_into().ok()).map(f64::from_le_bytes);
        let u64_at = |o: usize| b.get(o..o + 8).and_then(|s| s.try_into().ok()).map(u64::from_le_bytes);
        if b.len() < HEADER || &b[..8] != MAGIC || u32_at(8) != Some(VERSION) {
            return Err(MoonFileError::NotMoons);
        }
        let count = u32_at(12).ok_or(MoonFileError::Short)? as usize;
        let (first_jd, last_jd) = (f64_at(16).ok_or(MoonFileError::Short)?, f64_at(24).ok_or(MoonFileError::Short)?);
        if count == 0 || count > MAX_ENTRIES || !first_jd.is_finite() || !last_jd.is_finite() || last_jd <= first_jd {
            return Err(MoonFileError::NotMoons);
        }
        let mut spans = Vec::with_capacity(count);
        for index in 0..count {
            let o = HEADER + index * ENTRY;
            let fail = |what| MoonFileError::Entry { index, what };
            let naif = u32_at(o).ok_or(MoonFileError::Short)?;
            let start_jd = f64_at(o + 8).ok_or(MoonFileError::Short)?;
            let interval = f64_at(o + 16).ok_or(MoonFileError::Short)?;
            let records = u32_at(o + 24).ok_or(MoonFileError::Short)? as usize;
            let degree = u32_at(o + 28).ok_or(MoonFileError::Short)? as usize;
            let offset = u64_at(o + 32).ok_or(MoonFileError::Short)?;
            if !start_jd.is_finite() || !interval.is_finite() || interval <= 0.0 || interval >= 1000.0 {
                return Err(fail("its time span is invalid"));
            }
            if records == 0 || !(1..=MAX_DEGREE).contains(&degree) {
                return Err(fail("its record count or degree is invalid"));
            }
            let n = records.checked_mul(3 * degree).ok_or(fail("it is too large"))?;
            let start = usize::try_from(offset).map_err(|_| fail("its data is outside the file"))?;
            let end = n.checked_mul(4).and_then(|bytes| start.checked_add(bytes)).ok_or(fail("it is too large"))?;
            if start < HEADER + count * ENTRY {
                return Err(fail("its data overlaps the tables"));
            }
            let data = b.get(start..end).ok_or(MoonFileError::Short)?;
            let coeffs: Vec<f32> = data.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect();
            if coeffs.iter().any(|c| !c.is_finite()) {
                return Err(fail("it holds a number that is not finite"));
            }
            spans.push(Span { naif, start_jd, interval, records, degree, coeffs });
        }
        Ok(Self { spans, first_jd, last_jd })
    }

    /// The Julian dates (TDB) the file covers.
    pub fn coverage(&self) -> (f64, f64) {
        (self.first_jd, self.last_jd)
    }

    /// Where `naif` is at `jd_tdb` relative to what it was fitted from
    /// (a moon from its planet's centre, a planet's centre from its
    /// barycentre), km, ICRF. None outside the stretches the file holds.
    fn position(&self, naif: u32, jd_tdb: f64) -> Option<Vec3> {
        let span = self
            .spans
            .iter()
            .find(|s| s.naif == naif && jd_tdb >= s.start_jd && jd_tdb <= s.start_jd + s.interval * s.records as f64)?;
        let k = (((jd_tdb - span.start_jd) / span.interval) as usize).min(span.records - 1);
        let x = 2.0 * ((jd_tdb - span.start_jd) / span.interval - k as f64) - 1.0;
        let d = span.degree;
        let record = &span.coeffs[k * 3 * d..(k + 1) * 3 * d];
        let component = |c: usize| {
            let (mut t0, mut t1) = (1.0, x);
            let mut sum = f64::from(record[c * d]);
            for (j, &a) in record[c * d + 1..(c + 1) * d].iter().enumerate() {
                if j > 0 {
                    let t2 = 2.0 * x * t1 - t0;
                    t0 = t1;
                    t1 = t2;
                }
                sum += f64::from(a) * t1;
            }
            sum
        };
        Some(Vec3::new(component(0), component(1), component(2)))
    }

    /// A moon's position from its planet's centre, km, ICRF.
    pub fn offset(&self, moon: Moon, jd_tdb: f64) -> Option<Vec3> {
        self.position(moon.naif(), jd_tdb)
    }

    /// A planet's centre from its system's barycentre, km, ICRF.
    pub fn centre(&self, planet: Body, jd_tdb: f64) -> Option<Vec3> {
        self.position(planet_naif(planet)?, jd_tdb)
    }
}

/// A view moved by `offset_au` (ICRF): where its light comes from, seen
/// with the same light time, and the change in aberration and light
/// bending between the two directions, which stretches a planet's system on
/// the sky by up to one part in ten thousand.
fn moved(frame: &SkyFrame, view: &BodyView, offset_au: Vec3) -> (Vec3, Vec3, Vec3, Vec3) {
    let s = &view.sighting;
    let geometric = s.geometric + offset_au;
    let shift = frame.apparent(geometric.normalize()) - frame.apparent(s.geometric.normalize());
    let apparent = (s.apparent + shift).normalize();
    let topocentric = frame.icrs_to_enu * apparent;
    (geometric, apparent, topocentric, frame.refraction.refract(topocentric))
}

/// Moves Jupiter, Saturn, Uranus and Neptune from their system
/// barycentres, where DE440 puts them, to their centres.
pub fn centre_planets(frame: &SkyFrame, moons: &MoonEphemeris, bodies: &mut [BodyView]) {
    for view in bodies.iter_mut() {
        let light = view.sighting.distance() / C_AU_PER_DAY;
        let Some(offset) = moons.centre(view.body(), frame.times.tdb - light) else { continue };
        let offset_au = offset * (1.0 / AU_KM);
        let (geometric, apparent, topocentric, observed) = moved(frame, view, offset_au);
        view.sighting.geometric = geometric;
        view.sighting.from_sun = view.sighting.from_sun + offset_au;
        view.sighting.apparent = apparent;
        view.topocentric = topocentric;
        view.observed = observed;
    }
}

/// One moon as seen.
#[derive(Clone, Copy, Debug)]
pub struct MoonView {
    pub moon: Moon,
    /// From its planet's centre, km, ICRF, when its light left it.
    pub offset_km: Vec3,
    /// From the observer, AU, ICRF, when its light left it.
    pub geometric: Vec3,
    /// The direction its light arrives from, ICRF.
    pub apparent: Vec3,
    /// Where it is seen in the local sky (east-north-up) before refraction.
    pub topocentric: Vec3,
    /// The same, refraction included.
    pub observed: Vec3,
    /// From the moon toward the Sun, in the local frame.
    pub toward_sun: Vec3,
    pub angular_radius: f64,
    /// Visual magnitude in full sunlight.
    pub magnitude: f64,
    /// How much sunlight reaches it: 1, or less in its planet's shadow.
    pub sunlit: f64,
    /// Nearer than its planet's centre.
    pub in_front: bool,
}

impl MoonView {
    /// Its magnitude as seen, dimmed in its planet's shadow.
    pub fn seen_magnitude(&self) -> f64 {
        self.magnitude - 2.5 * self.sunlit.max(1e-6).log10()
    }
}

/// The Sun's radius, km, for the width of a planet's penumbra.
const SUN_RADIUS_KM: f64 = 695_700.0;

/// Every moon of the planets in `bodies` that the file covers at this
/// time, from the planets as seen (after [`centre_planets`]). A moon's
/// light leaves it up to six seconds before or after its planet's; the
/// planet's motion in that time (from `ephemeris`) is allowed for.
pub fn moon_views(
    frame: &SkyFrame,
    moons: &MoonEphemeris,
    ephemeris: &dyn Ephemeris,
    bodies: &[BodyView],
) -> Vec<MoonView> {
    let mut out = Vec::new();
    for moon in Moon::ALL {
        let Some(planet) = bodies.iter().find(|v| v.body() == moon.planet()) else { continue };
        let s = &planet.sighting;
        let light = s.distance() / C_AU_PER_DAY;
        let Some(first) = moons.offset(moon, frame.times.tdb - light) else { continue };
        // Its own light time differs by the offset along the line of sight.
        let along = first.dot(s.geometric.normalize()) / AU_KM / C_AU_PER_DAY;
        let Some(offset) = moons.offset(moon, frame.times.tdb - light - along) else { continue };
        // Where the planet was when the moon's light left, not its own.
        let drift = ephemeris
            .barycentric(moon.planet(), frame.times.tdb - light)
            .map_or(Vec3::default(), |(_, velocity)| velocity * (-along * 86_400.0));
        let offset_au = (offset + drift) * (1.0 / AU_KM);
        let (geometric, apparent, topocentric, observed) = moved(frame, planet, offset_au);
        let from_sun = s.from_sun + offset_au;
        let distance = geometric.length();
        let phase = (-from_sun.normalize()).angle_to(-geometric.normalize()).to_degrees();
        let magnitude =
            moon.absolute_magnitude() + 5.0 * (from_sun.length() * distance).log10() + moon.phase_law(phase);
        out.push(MoonView {
            moon,
            offset_km: offset,
            geometric,
            apparent,
            topocentric,
            observed,
            toward_sun: frame.icrs_to_enu * (-from_sun).normalize(),
            angular_radius: (moon.radius_km() / (distance * AU_KM)).clamp(-1.0, 1.0).asin(),
            magnitude,
            sunlit: sunlit(planet, offset, s.from_sun.length() * AU_KM, frame.times.tdb - light),
            in_front: distance < s.distance(),
        });
    }
    out
}

/// How much sunlight reaches a point `offset` km from a planet's centre:
/// 0 in its shadow, 1 outside it, between in the penumbra. The shadow is
/// that of the flattened globe, seen along the Sun's direction.
fn sunlit(planet: &BodyView, offset: Vec3, sun_km: f64, jd_tdb: f64) -> f64 {
    let body = planet.body();
    let toward_sun = (-planet.sighting.from_sun).normalize();
    let behind = -offset.dot(toward_sun);
    if behind <= 0.0 {
        return 1.0;
    }
    let radius = crate::physical::equatorial_radius_km(body);
    // Across the shadow's axis, with the polar axis stretched so the
    // flattened globe's outline is a circle.
    let across = offset + toward_sun * behind;
    let across = match crate::rotation::orientation(body, jd_tdb) {
        Some(o) => {
            let b = o.to_body(across);
            Vec3::new(b.x, b.y, b.z / crate::rotation::polar_ratio(body))
        }
        None => across,
    };
    // The penumbra widens with distance behind the planet.
    let half = behind * SUN_RADIUS_KM / sun_km;
    ((across.length() - radius + half) / (2.0 * half).max(1.0)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file with one entry: `naif` moving on a line, x = 1000 + 500 t
    /// km over a 2-day record, where t runs from −1 to 1.
    fn sample(naif: u32) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(MAGIC);
        b.extend_from_slice(&VERSION.to_le_bytes());
        b.extend_from_slice(&1u32.to_le_bytes());
        b.extend_from_slice(&2_460_000.0f64.to_le_bytes());
        b.extend_from_slice(&2_460_002.0f64.to_le_bytes());
        b.resize(HEADER, 0);
        b.extend_from_slice(&naif.to_le_bytes());
        b.extend_from_slice(&599u32.to_le_bytes());
        b.extend_from_slice(&2_460_000.0f64.to_le_bytes());
        b.extend_from_slice(&2.0f64.to_le_bytes());
        b.extend_from_slice(&1u32.to_le_bytes());
        b.extend_from_slice(&2u32.to_le_bytes());
        b.extend_from_slice(&((HEADER + ENTRY) as u64).to_le_bytes());
        for c in [1000.0f32, 500.0, 0.0, 0.0, -7.0, 0.0] {
            b.extend_from_slice(&c.to_le_bytes());
        }
        b
    }

    #[test]
    fn reads_and_evaluates_a_file() {
        let m = MoonEphemeris::parse(&sample(501)).unwrap();
        let at = |jd| m.offset(Moon::Io, jd).unwrap();
        assert!((at(2_460_000.0) - Vec3::new(500.0, 0.0, -7.0)).length() < 1e-9);
        assert!((at(2_460_001.0) - Vec3::new(1000.0, 0.0, -7.0)).length() < 1e-9);
        assert!((at(2_460_002.0) - Vec3::new(1500.0, 0.0, -7.0)).length() < 1e-9);
        assert!(m.offset(Moon::Io, 2_460_003.0).is_none(), "outside the file");
        assert!(m.offset(Moon::Europa, 2_460_001.0).is_none(), "not in the file");
        assert_eq!(m.coverage(), (2_460_000.0, 2_460_002.0));
    }

    #[test]
    fn refuses_damaged_files() {
        let good = sample(501);
        assert!(matches!(MoonEphemeris::parse(&good[..good.len() - 1]), Err(MoonFileError::Short)));
        let mut magic = good.clone();
        magic[0] = b'X';
        assert!(matches!(MoonEphemeris::parse(&magic), Err(MoonFileError::NotMoons)));
        let mut degree = good.clone();
        degree[HEADER + 28..HEADER + 32].copy_from_slice(&99u32.to_le_bytes());
        assert!(matches!(MoonEphemeris::parse(&degree), Err(MoonFileError::Entry { .. })));
        let mut overlap = good.clone();
        overlap[HEADER + 32..HEADER + 40].copy_from_slice(&8u64.to_le_bytes());
        assert!(matches!(MoonEphemeris::parse(&overlap), Err(MoonFileError::Entry { .. })));
        let mut nan = good;
        let n = nan.len();
        nan[n - 4..].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(matches!(MoonEphemeris::parse(&nan), Err(MoonFileError::Entry { .. })));
        assert!(matches!(MoonEphemeris::parse(b"short"), Err(MoonFileError::NotMoons)));
    }

    #[test]
    fn every_moon_has_its_facts() {
        for m in Moon::ALL {
            assert_eq!(Moon::from_name(m.name()), Some(m));
            assert!(m.radius_km() > 100.0 && m.naif() / 100 == planet_naif(m.planet()).unwrap() / 100);
        }
        assert_eq!(Moon::from_name(" titan "), Some(Moon::Titan));
    }
}
