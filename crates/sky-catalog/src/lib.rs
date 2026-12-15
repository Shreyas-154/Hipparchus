// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Star and deep-sky data formats (docs/skydata-format.md), loaded with
//! strict validation.
//!
//! Every file is untrusted input: sizes are checked before anything is
//! allocated, every read is in bounds, impossible values are refused, and
//! nothing here panics on a bad file.

mod constellations;
mod deepsky;
mod maps;
mod photos;
mod places;
mod search;

pub use constellations::{
    BOUNDARIES_FILE, CONSTELLATIONS_FILE, Constellation, DESIGNATIONS_FILE, Designation, parse_boundaries,
    parse_constellations, parse_designations,
};
pub use deepsky::{DEEPSKY_FILE, DeepSky, DeepSkyKind, Symbol, parse_deepsky};
pub use maps::{MAPPED, MAPS_DIR, MILKY_WAY_FILE, SurfaceMap, SurfaceMaps, load_maps, load_milky_way, parse_map};
pub use photos::{PHOTOS_DIR, PHOTOS_FILE, Photo, load_photos, parse_photos};
pub use places::{PLACES_FILE, Place, PlaceHit, Places, distance_km};
pub use search::{Found, Hit, Match, SearchIndex};
use sky_core::constellations::Boundaries;
use sky_core::earth::ARCSEC;
use sky_core::time::{EarthOrientation, EopDay};
use sky_core::{Astrometry, Vec3};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const STARS_FILE: &str = "stars.bin";
pub const NAMES_FILE: &str = "star_names.tsv";
pub const EARTH_FILE: &str = "earth_orientation.tsv";

const STAR_MAGIC: &[u8; 8] = b"HIPSTARS";
const STAR_VERSION: u32 = 1;
const HEADER_SIZE: usize = 64;
const RECORD_SIZE: usize = 40;
/// Version 1 files hold at most a few million stars; anything larger is
/// refused before it is read into memory.
const MAX_STAR_FILE_BYTES: u64 = 512 * 1024 * 1024;
/// Text files (names, constellations) are small; cap them the same way.
const MAX_TEXT_FILE_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum DataError {
    #[error("{}: {source}", path.display())]
    Io { path: PathBuf, source: std::io::Error },
    #[error("{}: {message}", path.display())]
    Format { path: PathBuf, message: String },
}

/// Why a star file's bytes were refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StarFileError {
    #[error("not a Hipparchus star file")]
    NotAStarFile,
    #[error("format version {0}; this build reads {STAR_VERSION}. Rebuild the data")]
    Version(u32),
    #[error("record size {0}, expected {RECORD_SIZE}")]
    RecordSize(usize),
    #[error("{len} bytes for {count} stars; the file is truncated or corrupt")]
    Length { len: usize, count: usize },
    #[error("star {index} has an impossible value ({what})")]
    BadRecord { index: usize, what: &'static str },
}

fn read_capped(path: &Path, cap: u64) -> Result<Vec<u8>, DataError> {
    let io = |source| DataError::Io { path: path.into(), source };
    let len = std::fs::metadata(path).map_err(io)?.len();
    if len > cap {
        return Err(DataError::Format {
            path: path.into(),
            message: format!("{len} bytes is larger than the limit of {cap}"),
        });
    }
    std::fs::read(path).map_err(io)
}

/// Little-endian reads from a slice whose length the caller has checked.
fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

fn f32_at(b: &[u8], o: usize) -> f32 {
    f32::from_bits(u32_at(b, o))
}

fn f64_at(b: &[u8], o: usize) -> f64 {
    f64::from_bits(u64::from(u32_at(b, o)) | (u64::from(u32_at(b, o + 4)) << 32))
}

/// One star, as stored in `stars.bin`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Star {
    /// ICRS unit vector at the catalogue epoch.
    pub dir: [f32; 3],
    /// Johnson V magnitude.
    pub vmag: f32,
    /// Proper motion as a tangent vector, radians per Julian year.
    pub vel: [f32; 3],
    /// B−V colour index (estimated from spectral type where missing).
    pub bv: f32,
    pub hip: u32,
    /// Parallax in milliarcseconds; NaN if unknown.
    pub parallax_mas: f32,
}

impl Star {
    /// ICRS direction `years` Julian years after the catalogue epoch.
    pub fn direction_at(&self, years: f64) -> Vec3 {
        (Vec3::from_f32(self.dir) + Vec3::from_f32(self.vel) * years).normalize()
    }

    /// Parallax in radians; zero when unknown or not positive (a negative
    /// measured parallax is noise around a small true one).
    pub fn parallax_rad(&self) -> f64 {
        let mas = f64::from(self.parallax_mas);
        if mas > 0.0 { mas * ARCSEC / 1000.0 } else { 0.0 }
    }

    /// Direction from the observer, `years` after the catalogue epoch:
    /// proper motion, then annual parallax.
    pub fn astrometric(&self, years: f64, astrometry: &Astrometry) -> Vec3 {
        astrometry.parallax(self.direction_at(years), self.parallax_rad())
    }
}

pub struct StarCatalog {
    /// Julian year of the stored positions.
    pub epoch: f64,
    pub source: String,
    /// Sorted brightest first.
    pub stars: Vec<Star>,
}

impl StarCatalog {
    pub fn load(path: &Path) -> Result<Self, DataError> {
        let bytes = read_capped(path, MAX_STAR_FILE_BYTES)?;
        Self::parse(&bytes).map_err(|e| DataError::Format { path: path.into(), message: e.to_string() })
    }

    pub fn parse(b: &[u8]) -> Result<Self, StarFileError> {
        if b.len() < HEADER_SIZE || &b[..8] != STAR_MAGIC {
            return Err(StarFileError::NotAStarFile);
        }
        let (version, record_size, count) = (u32_at(b, 8), u32_at(b, 12) as usize, u32_at(b, 16) as usize);
        if version != STAR_VERSION {
            return Err(StarFileError::Version(version));
        }
        if record_size != RECORD_SIZE {
            return Err(StarFileError::RecordSize(record_size));
        }
        // checked_mul: a crafted count must not wrap around into a match.
        let expected = count.checked_mul(RECORD_SIZE).and_then(|n| n.checked_add(HEADER_SIZE));
        if expected != Some(b.len()) {
            return Err(StarFileError::Length { len: b.len(), count });
        }
        let epoch = f64_at(b, 24);
        let source = String::from_utf8_lossy(&b[32..64]).trim_end_matches('\0').to_string();
        let mut stars = Vec::with_capacity(count);
        for index in 0..count {
            let o = HEADER_SIZE + index * RECORD_SIZE;
            let star = Star {
                dir: [f32_at(b, o), f32_at(b, o + 4), f32_at(b, o + 8)],
                vmag: f32_at(b, o + 12),
                vel: [f32_at(b, o + 16), f32_at(b, o + 20), f32_at(b, o + 24)],
                bv: f32_at(b, o + 28),
                hip: u32_at(b, o + 32),
                parallax_mas: f32_at(b, o + 36),
            };
            if let Some(what) = star.problem() {
                return Err(StarFileError::BadRecord { index, what });
            }
            stars.push(star);
        }
        Ok(Self { epoch, source, stars })
    }
}

impl Star {
    /// The first impossible value in this record, if any. Parallax may be
    /// NaN (unknown) or negative (a real catalogue value for noisy stars).
    fn problem(&self) -> Option<&'static str> {
        let len2: f32 = self.dir.iter().map(|c| c * c).sum();
        if !self.dir.iter().all(|c| c.is_finite()) || !(0.99..=1.01).contains(&len2) {
            return Some("direction");
        }
        if !self.vmag.is_finite() || !(-30.0..=30.0).contains(&self.vmag) {
            return Some("magnitude");
        }
        if !self.vel.iter().all(|c| c.is_finite() && c.abs() < 1e-3) {
            return Some("proper motion");
        }
        if !self.bv.is_finite() || !(-2.0..=6.0).contains(&self.bv) {
            return Some("colour");
        }
        None
    }
}

/// All sky data the app uses. Only the stars are required.
pub struct SkyData {
    pub catalog: StarCatalog,
    pub names: HashMap<u32, String>,
    /// The 88 constellations and their figures; empty if the file is missing.
    pub constellations: Vec<Constellation>,
    /// The IAU boundaries, if the file is present.
    pub boundaries: Option<Boundaries>,
    /// Bayer and Flamsteed designations by HIP number.
    pub designations: HashMap<u32, Designation>,
    /// Galaxies, clusters and nebulae, brightest first; empty if the file
    /// is missing.
    pub deep_sky: Vec<DeepSky>,
    /// IERS leap seconds and Earth orientation; empty if the file is missing.
    pub earth: EarthOrientation,
    /// Problems with the optional files, worth telling the user about.
    pub warnings: Vec<String>,
}

impl SkyData {
    pub fn load(dir: &Path) -> Result<Self, DataError> {
        let catalog = StarCatalog::load(&dir.join(STARS_FILE))?;
        let mut warnings = Vec::new();
        let names = match read_optional(&dir.join(NAMES_FILE)) {
            Ok(Some(text)) => parse_names(&text),
            Ok(None) => HashMap::new(),
            Err(e) => {
                warnings.push(e.to_string());
                HashMap::new()
            }
        };
        let mut optional = |file: &str| match read_optional(&dir.join(file)) {
            Ok(text) => text,
            Err(e) => {
                warnings.push(e.to_string());
                None
            }
        };
        let constellations_text = optional(CONSTELLATIONS_FILE);
        let boundaries_text = optional(BOUNDARIES_FILE);
        let designations = optional(DESIGNATIONS_FILE).map(|t| parse_designations(&t)).unwrap_or_default();
        let deep_sky = optional(DEEPSKY_FILE).map_or(Ok(Vec::new()), |t| parse_deepsky(&t)).unwrap_or_else(|e| {
            warnings.push(format!("{}: {e}", dir.join(DEEPSKY_FILE).display()));
            Vec::new()
        });
        let constellations = constellations_text.map_or(Ok(Vec::new()), |t| parse_constellations(&t));
        let constellations = constellations.unwrap_or_else(|e| {
            warnings.push(format!("{}: {e}", dir.join(CONSTELLATIONS_FILE).display()));
            Vec::new()
        });
        let boundaries = boundaries_text.and_then(|t| {
            parse_boundaries(&t)
                .map_err(|e| warnings.push(format!("{}: {e}", dir.join(BOUNDARIES_FILE).display())))
                .ok()
        });
        let earth = match read_optional(&dir.join(EARTH_FILE)) {
            Ok(Some(text)) => parse_earth_orientation(&text).unwrap_or_else(|e| {
                warnings.push(format!("{}: {e}", dir.join(EARTH_FILE).display()));
                EarthOrientation::default()
            }),
            Ok(None) => {
                warnings.push(format!(
                    "{} not found: Earth's rotation comes from a model, so positions may be off by up to 15″",
                    dir.join(EARTH_FILE).display()
                ));
                EarthOrientation::default()
            }
            Err(e) => {
                warnings.push(e.to_string());
                EarthOrientation::default()
            }
        };
        Ok(Self { catalog, names, constellations, boundaries, designations, deep_sky, earth, warnings })
    }

    /// Map from HIP number to index in `catalog.stars`.
    pub fn hip_index(&self) -> HashMap<u32, usize> {
        self.catalog.stars.iter().enumerate().map(|(i, s)| (s.hip, i)).collect()
    }

    /// The constellation called `query`: its abbreviation, name or genitive.
    pub fn constellation(&self, query: &str) -> Option<&Constellation> {
        self.constellations.iter().find(|c| c.is_called(query))
    }

    /// The constellation holding a direction (ICRS; a star's catalogue
    /// place at the date), if the boundaries are loaded.
    pub fn constellation_at(&self, icrs: Vec3) -> Option<&Constellation> {
        let abbr = self.boundaries.as_ref()?.constellation_at(icrs);
        self.constellations.iter().find(|c| c.abbr == abbr)
    }

    /// The deep-sky object `query` names ("M31", "NGC 224", "Orion
    /// Nebula"), as an index into `deep_sky`.
    pub fn find_deep_sky(&self, query: &str) -> Option<usize> {
        self.deep_sky.iter().position(|d| d.is_called(query))
    }

    /// The star a Bayer or Flamsteed designation names, as an index into
    /// `catalog.stars`: "α Ori", "alf Ori", "alpha Orionis", "58 Ori",
    /// "α² CVn". Without a component number, the brightest component.
    pub fn find_designated(&self, query: &str) -> Option<usize> {
        let (word, rest) = query.trim().split_once(char::is_whitespace)?;
        let abbr = &self.constellation(rest)?.abbr;
        let hips: std::collections::HashSet<u32> = self
            .designations
            .iter()
            .filter(|(_, d)| &d.constellation == abbr && d.is_called(word))
            .map(|(&hip, _)| hip)
            .collect();
        // Stars are stored brightest first.
        self.catalog.stars.iter().position(|s| hips.contains(&s.hip))
    }
}

fn read_optional(path: &Path) -> Result<Option<String>, DataError> {
    if !path.exists() {
        return Ok(None);
    }
    let bytes = read_capped(path, MAX_TEXT_FILE_BYTES)?;
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| DataError::Format { path: path.into(), message: "not valid UTF-8 text".into() })
}

fn data_lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
}

pub fn parse_names(text: &str) -> HashMap<u32, String> {
    data_lines(text)
        .filter_map(|l| {
            let (hip, name) = l.split_once('\t')?;
            Some((hip.trim().parse().ok()?, name.trim().to_string()))
        })
        .collect()
}

/// Leap seconds and daily Earth orientation (docs/skydata-format.md).
/// Rejects the whole file on any implausible value, so a damaged file can
/// never shift the sky; the app then falls back to the model.
pub fn parse_earth_orientation(text: &str) -> Result<EarthOrientation, String> {
    let mut eop = EarthOrientation::default();
    for (n, line) in data_lines(text).enumerate() {
        let cols: Vec<&str> = line.split('\t').map(str::trim).collect();
        let num = |i: usize| -> Result<f64, String> {
            cols.get(i)
                .and_then(|c| c.parse::<f64>().ok())
                .filter(|v| v.is_finite())
                .ok_or_else(|| format!("line {}: bad number", n + 1))
        };
        if cols.first() == Some(&"leap") {
            let (mjd, seconds) = (num(1)?, num(2)?);
            if eop.leap_seconds.last().is_some_and(|&(m, s)| mjd <= m || seconds <= s)
                || !(0.0..100.0).contains(&seconds)
            {
                return Err(format!("line {}: leap seconds out of order or implausible", n + 1));
            }
            eop.leap_seconds.push((mjd, seconds));
            continue;
        }
        let day =
            EopDay { mjd: num(0)?, xp: num(1)?, yp: num(2)?, dut1: num(3)?, predicted: cols.get(4) == Some(&"P") };
        if day.xp.abs() > 1.0 || day.yp.abs() > 1.0 || day.dut1.abs() > 1.0 {
            return Err(format!("line {}: implausible Earth orientation values", n + 1));
        }
        if eop.days.last().is_some_and(|d| day.mjd != d.mjd + 1.0) {
            return Err(format!("line {}: days are not consecutive", n + 1));
        }
        eop.days.push(day);
    }
    Ok(eop)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_file(records: &[Star]) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(STAR_MAGIC);
        for v in [STAR_VERSION, RECORD_SIZE as u32, records.len() as u32, 0] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&2000.0f64.to_le_bytes());
        b.extend_from_slice(b"Test");
        b.extend_from_slice(&[0; 28]);
        for s in records {
            for f in s.dir.iter().chain([s.vmag].iter()).chain(s.vel.iter()).chain([s.bv].iter()) {
                b.extend_from_slice(&f.to_le_bytes());
            }
            b.extend_from_slice(&s.hip.to_le_bytes());
            b.extend_from_slice(&s.parallax_mas.to_le_bytes());
        }
        b
    }

    #[test]
    fn parses_what_the_pipeline_writes() {
        let star = Star { dir: [0.0, 0.0, 1.0], vmag: 1.5, vel: [1e-6, 0.0, 0.0], bv: 0.6, hip: 42, parallax_mas: 3.0 };
        let cat = StarCatalog::parse(&sample_file(&[star])).unwrap();
        assert_eq!(cat.epoch, 2000.0);
        assert_eq!(cat.source, "Test");
        assert_eq!(cat.stars, vec![star]);
    }

    #[test]
    fn rejects_truncated_files() {
        let star = Star { dir: [1.0, 0.0, 0.0], vmag: 0.0, vel: [0.0; 3], bv: 0.0, hip: 1, parallax_mas: 0.0 };
        let mut b = sample_file(&[star]);
        b.pop();
        assert!(matches!(StarCatalog::parse(&b), Err(StarFileError::Length { .. })));
        assert!(matches!(StarCatalog::parse(b"nonsense"), Err(StarFileError::NotAStarFile)));
    }

    #[test]
    fn rejects_impossible_values() {
        let good = Star { dir: [1.0, 0.0, 0.0], vmag: 0.0, vel: [0.0; 3], bv: 0.0, hip: 1, parallax_mas: f32::NAN };
        assert!(StarCatalog::parse(&sample_file(&[good])).is_ok(), "unknown parallax is allowed");
        assert_eq!(good.parallax_rad(), 0.0);
        assert_eq!(Star { parallax_mas: -2.0, ..good }.parallax_rad(), 0.0);
        let one_arcsec = Star { parallax_mas: 1000.0, ..good }.parallax_rad();
        assert!((one_arcsec - ARCSEC).abs() < 1e-18);
        for (bad, what) in [
            (Star { dir: [f32::NAN, 0.0, 0.0], ..good }, "direction"),
            (Star { dir: [3.0, 0.0, 0.0], ..good }, "direction"),
            (Star { vmag: f32::INFINITY, ..good }, "magnitude"),
            (Star { vel: [1.0, 0.0, 0.0], ..good }, "proper motion"),
            (Star { bv: 99.0, ..good }, "colour"),
        ] {
            assert_eq!(
                StarCatalog::parse(&sample_file(&[bad])).err(),
                Some(StarFileError::BadRecord { index: 0, what })
            );
        }
    }

    #[test]
    fn a_huge_count_cannot_wrap_the_length_check() {
        let mut b = sample_file(&[]);
        b[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(matches!(StarCatalog::parse(&b), Err(StarFileError::Length { .. })));
    }

    #[test]
    fn proper_motion_moves_the_star() {
        let star = Star { dir: [1.0, 0.0, 0.0], vmag: 0.0, vel: [0.0, 1e-3, 0.0], bv: 0.0, hip: 1, parallax_mas: 0.0 };
        let later = star.direction_at(100.0);
        assert!((later.y - 0.1f64.sin()).abs() < 0.01 && (later.length() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn text_files() {
        let names = parse_names("# hip\tname\n32349\tSirius\n\n71683\tRigil Kentaurus\n");
        assert_eq!(names[&71683], "Rigil Kentaurus");
    }

    /// Checks the real data when the pipeline has been run.
    #[test]
    fn real_data_if_present() {
        let dir = std::env::var_os("HIPPARCHUS_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skydata"));
        let Ok(data) = SkyData::load(&dir) else { return };
        let stars = &data.catalog.stars;
        assert!(stars.len() > 100_000);
        assert_eq!(stars[0].hip, 32349, "Sirius should be first");
        assert!(stars.windows(2).all(|w| w[0].vmag <= w[1].vmag));
        assert_eq!(data.names.get(&32349).map(String::as_str), Some("Sirius"));
        if !data.constellations.is_empty() {
            check_constellations(&data);
        }
        if !data.earth.days.is_empty() {
            check_leap_seconds_against_erfa(&data.earth);
        }
        if !data.deep_sky.is_empty() {
            check_deep_sky(&data);
        }
        if !data.deep_sky.is_empty() && !data.constellations.is_empty() {
            check_search(&data);
        }
        if dir.join(PHOTOS_FILE).exists() {
            check_photos(&data, &dir);
        }
    }

    /// Every photo loads, shows an object in the catalogue, and has that
    /// object in its frame; each names its credit and licence.
    fn check_photos(data: &SkyData, dir: &Path) {
        let started = std::time::Instant::now();
        let (photos, warnings) = load_photos(dir);
        eprintln!("photos: {} loaded in {:?}", photos.len(), started.elapsed());
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(photos.len() >= 25, "{} photos", photos.len());
        for p in &photos {
            let object = data.deep_sky.iter().find(|d| d.id == p.object);
            let object = object.unwrap_or_else(|| panic!("{}: {} is not in the catalogue", p.image, p.object));
            let [x, y] = p.pixel_of(Vec3::from_f32(object.dir)).unwrap();
            let (w, h) = (f64::from(p.map.width), f64::from(p.map.height));
            assert!((0.0..w).contains(&x) && (0.0..h).contains(&y), "{}: {} is not in its frame", p.image, p.object);
            assert_eq!(p.map.rgba.len(), (p.map.width * p.map.height * 4) as usize);
            assert_eq!(p.licence, "CC BY 4.0", "{}", p.image);
            assert!(!p.credit.is_empty() && p.page.starts_with("https://"), "{}", p.image);
            assert!(p.radius() < 3f64.to_radians(), "{}: frame too wide", p.image);
        }
    }

    /// The search finds famous things by the names people type for them.
    fn check_search(data: &SkyData) {
        let started = std::time::Instant::now();
        let index = SearchIndex::new(data);
        let built = started.elapsed();
        let star = |hip: u32| data.catalog.stars.iter().position(|s| s.hip == hip).map(Found::Star);
        for (query, hip) in [
            ("sirius", 32349),
            ("alpha cen", 71683),
            ("Rigil Kentaurus", 71683),
            ("polaris", 11767),
            ("alf UMi", 11767),
            ("61 Cyg", 104214),
            ("beta orionis", 24436),
        ] {
            assert_eq!(index.find(query), star(hip), "{query}");
        }
        let deep = |id: &str| data.deep_sky.iter().position(|d| d.id == id).map(Found::DeepSky);
        for (query, id) in [("m42", "NGC 1976"), ("pleiades", "Mel 22"), ("Messier 1", "NGC 1952")] {
            assert_eq!(index.find(query), deep(id), "{query}");
        }
        let andromeda = index.search("andromeda", 5);
        assert!(matches!(andromeda[0].found, Found::Constellation(_)), "{andromeda:?}");
        assert_eq!(andromeda[1].found, deep("NGC 224").unwrap(), "{andromeda:?}");
        let started = std::time::Instant::now();
        for query in ["a", "ng", "orion", "zzz"] {
            index.search(query, 10);
        }
        eprintln!("search index: built in {built:?}, four searches in {:?}", started.elapsed());
    }

    /// OpenNGC: all 110 Messier objects can be found, famous ones by name,
    /// each in the constellation the boundaries put it in.
    fn check_deep_sky(data: &SkyData) {
        let d = &data.deep_sky;
        assert!(d.len() > 10_000, "{}", d.len());
        let bright = |o: &DeepSky| o.magnitude().unwrap_or(99.0);
        assert!(d.windows(2).all(|w| bright(&w[0]) <= bright(&w[1])), "brightest first");
        for m in 1..=110 {
            assert!(data.find_deep_sky(&format!("M{m}")).is_some(), "M{m} is missing");
        }
        for (query, id) in [
            ("Andromeda Galaxy", "NGC 224"),
            ("Orion Nebula", "NGC 1976"),
            ("Pleiades", "Mel 22"),
            ("Ring Nebula", "NGC 6720"),
            ("M 13", "NGC 6205"),
            ("ngc 7000", "NGC 7000"),
        ] {
            let found = data.find_deep_sky(query).map(|i| d[i].id.as_str());
            assert_eq!(found, Some(id), "{query}");
        }
        let m31 = &d[data.find_deep_sky("M31").unwrap()];
        assert_eq!(m31.kind, DeepSkyKind::Galaxy);
        assert!(m31.major > 150.0 && m31.pa == Some(35.0));
        if data.boundaries.is_some() {
            for m in [1, 13, 31, 42, 45, 57, 104] {
                let o = &d[data.find_deep_sky(&format!("M{m}")).unwrap()];
                let inside = data.constellation_at(Vec3::from_f32(o.dir)).map(|c| c.abbr.clone());
                assert_eq!(inside.as_deref(), Some(o.constellation.as_str()), "M{m}");
            }
        }
    }

    /// The 88 constellations: every figure star exists and lies inside its
    /// constellation (but for the two traditionally shared stars), and
    /// designations find the stars they name.
    fn check_constellations(data: &SkyData) {
        assert_eq!(data.constellations.len(), 88);
        let index = data.hip_index();
        let star = |hip: u32| &data.catalog.stars[index[&hip]];
        for c in &data.constellations {
            assert!(!c.lines.is_empty(), "{} has no figure", c.abbr);
            assert!(c.lines.iter().flatten().all(|h| index.contains_key(h)), "{}: a star is missing", c.abbr);
        }
        if let Some(b) = &data.boundaries {
            assert_eq!(b.abbreviations().len(), 88);
            // Alpheratz closes the Square of Pegasus; Elnath, Auriga's pentagon.
            let shared = [("Peg", 677), ("Aur", 25428)];
            for c in &data.constellations {
                for &hip in c.lines.iter().flatten() {
                    let inside = b.constellation_at(Vec3::from_f32(star(hip).dir));
                    assert!(
                        inside == c.abbr || shared.contains(&(c.abbr.as_str(), hip)),
                        "{} HIP {hip} in {inside}",
                        c.abbr
                    );
                }
            }
            assert_eq!(data.constellation_at(Vec3::from_f32(star(27989).dir)).map(|c| c.name.as_str()), Some("Orion"));
        }
        let hip = |q: &str| data.find_designated(q).map(|i| data.catalog.stars[i].hip);
        assert_eq!(hip("alf Ori"), Some(27989));
        assert_eq!(hip("Alpha Orionis"), Some(27989));
        assert_eq!(hip("58 Ori"), Some(27989));
        assert_eq!(hip("α CVn"), Some(63125), "the brighter component of a double");
        assert_eq!(hip("61 cyg"), Some(104214));
        assert_eq!(hip("zet Xyz"), None);
        assert_eq!(data.designations[&27989].short().as_deref(), Some("α Ori"));
        assert!(data.constellation("bootes").is_some());
    }

    /// The IERS leap-second table in the data agrees with ERFA.
    fn check_leap_seconds_against_erfa(earth: &EarthOrientation) {
        let golden = include_str!("../../../tests/golden/leap_seconds.tsv");
        for line in golden.lines().filter(|l| !l.starts_with('#') && !l.starts_with("year")) {
            let c: Vec<f64> = line.split('\t').map(|v| v.parse().unwrap()).collect();
            let jd = sky_core::time::jd_from_calendar(c[0] as i64, c[1] as u32, c[2] + 0.5);
            assert_eq!(earth.tai_minus_utc(jd), Some(c[3]), "{line}");
        }
    }

    #[test]
    fn earth_orientation_file() {
        let text = "# c\nleap\t41317\t10\nleap\t41499\t11\n# days\n41684\t0.1\t0.2\t0.8\tI\n41685\t0.1\t0.2\t0.79\tP\n";
        let eop = parse_earth_orientation(text).unwrap();
        assert_eq!(eop.leap_seconds, vec![(41317.0, 10.0), (41499.0, 11.0)]);
        assert_eq!(eop.days.len(), 2);
        assert!(eop.days[1].predicted);
        assert!(parse_earth_orientation("41684\t0.1\t0.2\t0.8\tI\n41690\t0.1\t0.2\t0.8\tI\n").is_err(), "gap");
        assert!(parse_earth_orientation("41684\t5\t0.2\t0.8\tI\n").is_err(), "implausible");
        assert!(parse_earth_orientation("leap\t41499\t11\nleap\t41317\t10\n").is_err(), "order");
        assert!(parse_earth_orientation("41684\tNaN\t0.2\t0.8\tI\n").is_err(), "NaN");
    }
}
