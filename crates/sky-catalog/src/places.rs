// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Towns and cities, for finding a place by name with no network
//! (places.tsv, docs/skydata-format.md). From GeoNames, CC BY 4.0.
//!
//! A search folds the query as the sky search does (case, accents and
//! punctuation do not matter) and matches the start of a place's name, or
//! of a word in it, or any of its other names. Words after a comma, or
//! after the name, narrow it to a region or country: "Paris, Texas",
//! "Springfield Illinois", "Florence IT". Larger places come first, a
//! place whose whole name was typed counting as a larger one.

use crate::search::fold;
use crate::{DataError, read_capped};
use std::collections::HashMap;
use std::path::Path;

pub const PLACES_FILE: &str = "places.tsv";

const FORMAT: u32 = 1;
const HEADER: &str = "# Hipparchus places, format ";
/// About 12 MB when built; a file far larger is refused unread.
const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_PLACES: usize = 2_000_000;
const MAX_NAME_CHARS: usize = 60;
const MAX_OTHER_NAMES: usize = 16;
/// Words in a query that may be split between a name and a region.
const MAX_QUERY_WORDS: usize = 8;
/// Coordinates are kept in units of 0.0001 degree, as the file has them.
const E4: f64 = 1e4;
const EARTH_RADIUS_KM: f64 = 6371.0;

struct Country {
    code: String,
    code3: String,
    name: String,
    folded: (String, Vec<u16>),
}

struct Region {
    country: u16,
    name: String,
    folded: (String, Vec<u16>),
}

/// One place, compactly: a quarter of a million of these are held.
struct Entry {
    /// Its own name: the first of its keys.
    key: u32,
    region: u32,
    zone: u16,
    /// Metres above sea level.
    height: i16,
    /// Degrees × 10⁴.
    latitude: i32,
    longitude: i32,
    population: u32,
}

/// A name a place is found by.
struct Key {
    place: u32,
    /// The name as written, in `Places::text`.
    text: (u32, u16),
    /// The name folded, in `Places::folded`.
    folded: (u32, u16),
    /// Bit i set if a word starts at byte i of the folded name (i < 64).
    words: u64,
}

/// The place list.
pub struct Places {
    countries: Vec<Country>,
    regions: Vec<Region>,
    zones: Vec<String>,
    entries: Vec<Entry>,
    keys: Vec<Key>,
    text: String,
    folded: String,
}

impl std::fmt::Debug for Places {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Places({} places, {} countries)", self.entries.len(), self.countries.len())
    }
}

/// A place, as the app shows and uses it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place<'a> {
    pub name: &'a str,
    /// The state, province or similar; may be empty.
    pub region: &'a str,
    pub country: &'a str,
    /// ISO 3166 code, "IN".
    pub country_code: &'a str,
    /// Degrees, north positive, to four decimals.
    pub latitude: f64,
    /// Degrees, east positive, to four decimals.
    pub longitude: f64,
    /// Metres above sea level: measured, else from an elevation model.
    pub height: f64,
    /// IANA time zone, "Asia/Kolkata".
    pub zone: &'a str,
    pub population: u32,
}

impl Place<'_> {
    /// "Flagstaff, Arizona, United States": the region left out where it
    /// is empty or repeats the name, and dropped first if the whole would
    /// be longer than `max_chars`.
    pub fn title(&self, max_chars: usize) -> String {
        let same = |a: &str, b: &str| fold(a).0 == fold(b).0;
        let mut parts = vec![self.name];
        let with_region = !self.region.is_empty() && !same(self.region, self.name);
        if with_region {
            parts.push(self.region);
        }
        if !same(self.country, self.name) {
            parts.push(self.country);
        }
        let mut title = parts.join(", ");
        if title.chars().count() > max_chars && with_region {
            parts.remove(1);
            title = parts.join(", ");
        }
        if title.chars().count() > max_chars {
            title = self.name.chars().take(max_chars).collect();
        }
        title
    }

    /// "Maharashtra, India": where it is, without its own name.
    pub fn whereabouts(&self) -> String {
        if self.region.is_empty() || fold(self.region).0 == fold(self.name).0 {
            self.country.to_string()
        } else {
            format!("{}, {}", self.region, self.country)
        }
    }
}

/// A place a search found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaceHit<'a> {
    /// Its index, for `Places::get`.
    pub index: usize,
    /// The other name it was found by ("Bombay" for Mumbai), if not its own.
    pub called: Option<&'a str>,
}

/// How well a name matched, best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Fit {
    Exact,
    Start,
    Word,
}

impl Places {
    /// Reads places.tsv from the sky-data folder.
    pub fn load(dir: &Path) -> Result<Self, DataError> {
        let path = dir.join(PLACES_FILE);
        let bytes = read_capped(&path, MAX_FILE_BYTES)?;
        let text =
            String::from_utf8(bytes).map_err(|e| DataError::Format { path: path.clone(), message: e.to_string() })?;
        Self::parse(&text).map_err(|message| DataError::Format { path, message })
    }

    /// Reads the text of places.tsv, refusing anything out of place.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut lines = text.lines().enumerate();
        let header = lines.next().map(|(_, l)| l).unwrap_or_default();
        let version = header
            .strip_prefix(HEADER)
            .and_then(|rest| rest.split(|c: char| !c.is_ascii_digit()).next())
            .and_then(|n| n.parse::<u32>().ok())
            .ok_or("not a Hipparchus place list")?;
        if version != FORMAT {
            return Err(format!("format {version}; this build reads {FORMAT}. Rebuild the data"));
        }
        let mut places = Places {
            countries: Vec::new(),
            regions: Vec::new(),
            zones: Vec::new(),
            entries: Vec::new(),
            keys: Vec::new(),
            text: String::new(),
            folded: String::new(),
        };
        let mut codes: HashMap<String, u16> = HashMap::new();
        for (i, line) in lines {
            let fail = |what: &str| format!("line {}: {what}", i + 1);
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            match fields.as_slice() {
                ["C", code, code3, name] => {
                    let valid = |c: &str, n: usize| c.len() == n && c.bytes().all(|b| b.is_ascii_uppercase());
                    if !valid(code, 2) || !valid(code3, 3) || !name_ok(name) {
                        return Err(fail("a country needs a two-letter code, a three-letter code and a name"));
                    }
                    let index = u16::try_from(places.countries.len()).map_err(|_| fail("too many countries"))?;
                    if codes.insert((*code).to_string(), index).is_some() {
                        return Err(fail("a country listed twice"));
                    }
                    places.countries.push(Country {
                        code: (*code).into(),
                        code3: (*code3).into(),
                        name: (*name).into(),
                        folded: fold(name),
                    });
                }
                ["R", code, name] => {
                    let country = *codes.get(*code).ok_or_else(|| fail("a region of a country not listed"))?;
                    if !name.is_empty() && !name_ok(name) {
                        return Err(fail("a region name must be one line of at most 60 characters"));
                    }
                    places.regions.push(Region { country, name: (*name).into(), folded: fold(name) });
                }
                ["Z", zone] => {
                    let fine = !zone.is_empty()
                        && zone.len() <= 64
                        && zone.bytes().all(|b| b.is_ascii_alphanumeric() || b"/_-+".contains(&b));
                    if !fine {
                        return Err(fail("not a time zone name"));
                    }
                    if places.zones.len() >= usize::from(u16::MAX) {
                        return Err(fail("too many time zones"));
                    }
                    places.zones.push((*zone).into());
                }
                ["P", name, region, lat, lon, height, zone, population, others] => {
                    if places.entries.len() >= MAX_PLACES {
                        return Err(fail("too many places"));
                    }
                    let region: u32 = region.parse().map_err(|_| fail("region is not a number"))?;
                    if region as usize >= places.regions.len() {
                        return Err(fail("a region not listed before it"));
                    }
                    let zone: u16 = zone.parse().map_err(|_| fail("time zone is not a number"))?;
                    if usize::from(zone) >= places.zones.len() {
                        return Err(fail("a time zone not listed before it"));
                    }
                    let latitude = degrees_e4(lat, 90.0).ok_or_else(|| fail("latitude must be -90 to 90"))?;
                    let longitude = degrees_e4(lon, 180.0).ok_or_else(|| fail("longitude must be -180 to 180"))?;
                    let height: i16 = height
                        .parse()
                        .ok()
                        .filter(|h| (-500..=9000).contains(h))
                        .ok_or_else(|| fail("height must be -500 to 9000 metres"))?;
                    let population: u32 = population.parse().map_err(|_| fail("population is not a number"))?;
                    let others: Vec<&str> = others.split(';').filter(|o| !o.is_empty()).collect();
                    if others.len() > MAX_OTHER_NAMES {
                        return Err(fail("more than 16 other names"));
                    }
                    if !name_ok(name) || !others.iter().all(|o| name_ok(o)) {
                        return Err(fail("a name must be one line of at most 60 characters"));
                    }
                    let place = places.entries.len() as u32;
                    let key = places.keys.len() as u32;
                    for called in std::iter::once(*name).chain(others) {
                        places.add_key(place, called).ok_or_else(|| fail("the list is too large"))?;
                    }
                    places.entries.push(Entry { key, region, zone, height, latitude, longitude, population });
                }
                _ => return Err(fail("not a line of a place list")),
            }
        }
        Ok(places)
    }

    fn add_key(&mut self, place: u32, called: &str) -> Option<()> {
        let (folded, starts) = fold(called);
        let text = (u32::try_from(self.text.len()).ok()?, u16::try_from(called.len()).ok()?);
        let at = (u32::try_from(self.folded.len()).ok()?, u16::try_from(folded.len()).ok()?);
        let words = starts.iter().filter(|&&s| s < 64).fold(1u64, |m, &s| m | 1 << s);
        self.text.push_str(called);
        self.folded.push_str(&folded);
        self.keys.push(Key { place, text, folded: at, words });
        Some(())
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn key_text(&self, key: &Key) -> &str {
        let (at, len) = (key.text.0 as usize, usize::from(key.text.1));
        self.text.get(at..at + len).unwrap_or_default()
    }

    fn key_folded(&self, key: &Key) -> &str {
        let (at, len) = (key.folded.0 as usize, usize::from(key.folded.1));
        self.folded.get(at..at + len).unwrap_or_default()
    }

    pub fn get(&self, index: usize) -> Option<Place<'_>> {
        let e = self.entries.get(index)?;
        let region = self.regions.get(e.region as usize)?;
        let country = self.countries.get(usize::from(region.country))?;
        Some(Place {
            name: self.keys.get(e.key as usize).map(|k| self.key_text(k)).unwrap_or_default(),
            region: &region.name,
            country: &country.name,
            country_code: &country.code,
            latitude: f64::from(e.latitude) / E4,
            longitude: f64::from(e.longitude) / E4,
            height: f64::from(e.height),
            zone: self.zones.get(usize::from(e.zone)).map(String::as_str).unwrap_or_default(),
            population: e.population,
        })
    }

    /// Up to `limit` places matching `query`, best first.
    pub fn search(&self, query: &str, limit: usize) -> Vec<PlaceHit<'_>> {
        // Words after a comma only narrow; without one, the last words may.
        let (name_part, after_comma) = query.split_once(',').unwrap_or((query, ""));
        let words: Vec<&str> = name_part.split_whitespace().take(MAX_QUERY_WORDS).collect();
        let narrowing: Vec<String> =
            after_comma.split([',', ' ']).map(|w| fold(w).0).filter(|w| !w.is_empty()).collect();
        if words.is_empty() {
            return Vec::new();
        }
        let splits = if after_comma.trim().is_empty() { 1..=words.len() } else { words.len()..=words.len() };
        // Per place: (words left over for the region, fit, which key).
        let mut best: HashMap<u32, (usize, Fit, u32)> = HashMap::new();
        for named in splits.rev() {
            let wanted = fold(&words[..named].join(" ")).0;
            if wanted.is_empty() {
                continue;
            }
            let mut within: Vec<String> = words[named..].iter().map(|w| fold(w).0).collect();
            within.extend(narrowing.iter().cloned());
            within.retain(|w| !w.is_empty());
            let left = words.len() - named;
            for (k, key) in self.keys.iter().enumerate() {
                let Some(fit) = fit(self.key_folded(key), key.words, &wanted) else { continue };
                if best.get(&key.place).is_some_and(|&(l, f, _)| (l, f) <= (left, fit)) {
                    continue;
                }
                if !within.iter().all(|w| self.lies_in(key.place, w)) {
                    continue;
                }
                best.insert(key.place, (left, fit, k as u32));
            }
        }
        // Fewest words left for the region first; then names that match
        // from their start before those matching a later word; then the
        // larger place, a whole-name match counting as ten times its size
        // (so "Spring" brings Springfield before a hamlet called Spring,
        // but "London" puts London, Ontario before Londonderry).
        let rank = |&(place, (left, fit, _)): &(u32, (usize, Fit, u32))| {
            let population = u64::from(self.entries.get(place as usize).map_or(0, |e| e.population));
            let size = if fit == Fit::Exact { population * 10 } else { population };
            (left, fit == Fit::Word, std::cmp::Reverse(size), place)
        };
        let mut hits: Vec<(u32, (usize, Fit, u32))> = best.into_iter().collect();
        hits.sort_by_key(rank);
        hits.into_iter()
            .take(limit)
            .map(|(place, (_, _, key))| {
                let own = self.entries.get(place as usize).map(|e| e.key);
                let called =
                    (own != Some(key)).then(|| self.keys.get(key as usize).map(|k| self.key_text(k))).flatten();
                PlaceHit { index: place as usize, called }
            })
            .collect()
    }

    /// True if a place's region or country is called `word` (folded), or
    /// has a word starting so, or has it as its code.
    fn lies_in(&self, place: u32, word: &str) -> bool {
        let Some(region) = self.entries.get(place as usize).and_then(|e| self.regions.get(e.region as usize)) else {
            return false;
        };
        let Some(country) = self.countries.get(usize::from(region.country)) else { return false };
        let starts = |(text, words): &(String, Vec<u16>)| {
            text.starts_with(word)
                || words.iter().any(|&at| text.get(usize::from(at)..).is_some_and(|t| t.starts_with(word)))
        };
        // The United Kingdom's code is GB, but it is called the UK.
        let code = |c: &str| c.eq_ignore_ascii_case(word) || (c == "GB" && word == "uk");
        starts(&region.folded) || starts(&country.folded) || code(&country.code) || code(&country.code3)
    }

    /// The place nearest a point, and how far it is, km.
    pub fn nearest(&self, latitude: f64, longitude: f64) -> Option<(usize, f64)> {
        if !(latitude.is_finite() && longitude.is_finite()) {
            return None;
        }
        let (lat, lon) = (latitude.to_radians(), longitude.to_radians());
        let (sin_lat, cos_lat) = lat.sin_cos();
        // The cosine of the angle between them: largest is nearest.
        let closeness = |e: &Entry| {
            let (plat, plon) = ((f64::from(e.latitude) / E4).to_radians(), (f64::from(e.longitude) / E4).to_radians());
            sin_lat * plat.sin() + cos_lat * plat.cos() * (plon - lon).cos()
        };
        let (index, _) =
            self.entries.iter().enumerate().map(|(i, e)| (i, closeness(e))).max_by(|a, b| a.1.total_cmp(&b.1))?;
        let place = self.get(index)?;
        Some((index, distance_km(latitude, longitude, place.latitude, place.longitude)))
    }
}

/// Distance between two places on a sphere the Earth's mean size, km
/// (the haversine formula, which keeps short distances exact).
pub fn distance_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let a = ((p2 - p1) / 2.0).sin().powi(2) + p1.cos() * p2.cos() * ((lon2 - lon1).to_radians() / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_KM * a.sqrt().clamp(0.0, 1.0).asin()
}

/// How `wanted` matches a folded name with these word starts.
fn fit(name: &str, words: u64, wanted: &str) -> Option<Fit> {
    if !name.starts_with(wanted) {
        let later = (1..name.len().min(64))
            .filter(|&i| words & (1 << i) != 0)
            .any(|i| name.get(i..).is_some_and(|rest| rest.starts_with(wanted)));
        return later.then_some(Fit::Word);
    }
    Some(if name.len() == wanted.len() { Fit::Exact } else { Fit::Start })
}

/// A name for the list: not empty, one line, at most 60 characters.
fn name_ok(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= MAX_NAME_CHARS && !name.chars().any(char::is_control)
}

/// "18.5196" to 185196, if within ±`limit` degrees.
fn degrees_e4(text: &str, limit: f64) -> Option<i32> {
    let x: f64 = text.parse().ok()?;
    (x.is_finite() && x.abs() <= limit).then(|| (x * E4).round() as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A few places, some sharing names, as the pipeline writes them.
    const LIST: &str = "# Hipparchus places, format 1: towns and cities from GeoNames, CC BY 4.0.
C\tFR\tFRA\tFrance
C\tUS\tUSA\tUnited States
C\tCL\tCHL\tChile
C\tDE\tDEU\tGermany
C\tGB\tGBR\tUnited Kingdom
C\tSG\tSGP\tSingapore
R\tFR\tÎle-de-France
R\tUS\tTexas
R\tUS\tIllinois
R\tUS\tMissouri
R\tCL\tAntofagasta
R\tDE\tBavaria
R\tGB\tEngland
R\tSG\t
Z\tEurope/Paris
Z\tAmerica/Chicago
Z\tAmerica/Santiago
Z\tEurope/Berlin
Z\tEurope/London
Z\tAsia/Singapore
P\tParis\t0\t48.8534\t2.3488\t42\t0\t2138551\t
P\tMunich\t5\t48.1374\t11.5755\t524\t3\t1505005\tMünchen;Muenchen
P\tSingapore\t7\t1.2897\t103.8501\t15\t5\t5638700\t
P\tSpringfield\t2\t39.8017\t-89.6437\t180\t1\t114394\t
P\tSpringfield\t3\t37.2153\t-93.2982\t396\t1\t169176\t
P\tParis\t1\t33.6609\t-95.5555\t182\t1\t24782\t
P\tSan Pedro de Atacama\t4\t-22.9111\t-68.2011\t2444\t2\t10960\t
P\tGreenwich\t6\t51.4779\t-0.0119\t20\t4\t58000\t
P\tParisot\t0\t44.2667\t1.8500\t200\t0\t500\t
P\tSpring\t1\t30.0799\t-95.4172\t37\t1\t600\t
";

    fn names(places: &Places, query: &str) -> Vec<String> {
        places
            .search(query, 8)
            .iter()
            .filter_map(|h| places.get(h.index))
            .map(|p| format!("{} {}", p.name, p.whereabouts()))
            .collect()
    }

    #[test]
    fn the_list_reads() {
        let places = Places::parse(LIST).unwrap();
        assert_eq!(places.len(), 10);
        let munich = places.get(1).unwrap();
        assert_eq!(munich.name, "Munich");
        assert_eq!((munich.latitude, munich.longitude, munich.height), (48.1374, 11.5755, 524.0));
        assert_eq!((munich.region, munich.country, munich.country_code), ("Bavaria", "Germany", "DE"));
        assert_eq!(munich.zone, "Europe/Berlin");
        assert_eq!(munich.title(60), "Munich, Bavaria, Germany");
        let singapore = places.get(2).unwrap();
        assert_eq!(singapore.title(60), "Singapore", "nothing repeated");
        assert_eq!(singapore.whereabouts(), "Singapore");
        assert_eq!(places.get(6).unwrap().title(30), "San Pedro de Atacama, Chile", "the region goes first");
        assert_eq!(places.get(6).unwrap().title(12), "San Pedro de");
        assert!(places.get(10).is_none());
    }

    #[test]
    fn names_are_found_however_typed() {
        let places = Places::parse(LIST).unwrap();
        assert_eq!(
            names(&places, "paris"),
            ["Paris Île-de-France, France", "Paris Texas, United States", "Parisot Île-de-France, France"]
        );
        assert_eq!(names(&places, "PAR")[0], "Paris Île-de-France, France", "the larger first");
        assert_eq!(
            names(&places, "spring"),
            [
                "Springfield Missouri, United States",
                "Springfield Illinois, United States",
                "Spring Texas, United States"
            ],
            "a hamlet with the whole name typed does not come before towns"
        );
        assert_eq!(names(&places, "atacama"), ["San Pedro de Atacama Antofagasta, Chile"], "a word inside");
        assert_eq!(names(&places, "san pedro de atacama"), names(&places, "SanPedro de-Atacama"));
        assert!(names(&places, "xyz").is_empty());
        assert!(names(&places, "  ").is_empty());
        assert!(names(&places, ",").is_empty());
    }

    #[test]
    fn other_names_find_the_place() {
        let places = Places::parse(LIST).unwrap();
        let hits = places.search("munchen", 8);
        assert_eq!(hits.len(), 1);
        assert_eq!(places.get(hits[0].index).unwrap().name, "Munich");
        assert_eq!(hits[0].called, Some("München"));
        assert_eq!(places.search("munich", 8)[0].called, None);
    }

    #[test]
    fn a_region_or_country_narrows() {
        let places = Places::parse(LIST).unwrap();
        assert_eq!(names(&places, "Paris, Texas"), ["Paris Texas, United States"]);
        assert_eq!(names(&places, "paris tex"), ["Paris Texas, United States"]);
        assert_eq!(names(&places, "paris us"), ["Paris Texas, United States"], "by country code");
        assert_eq!(names(&places, "paris usa"), ["Paris Texas, United States"]);
        assert_eq!(names(&places, "springfield illinois"), ["Springfield Illinois, United States"]);
        assert_eq!(names(&places, "springfield, missouri, united states"), ["Springfield Missouri, United States"]);
        assert_eq!(names(&places, "greenwich uk"), ["Greenwich England, United Kingdom"]);
        assert_eq!(
            names(&places, "springfield"),
            ["Springfield Missouri, United States", "Springfield Illinois, United States"]
        );
        assert!(names(&places, "paris, chile").is_empty());
        // A whole-name match comes before one narrowed by its last words.
        assert_eq!(names(&places, "san pedro")[0], "San Pedro de Atacama Antofagasta, Chile");
    }

    #[test]
    fn the_nearest_place() {
        let places = Places::parse(LIST).unwrap();
        let (i, km) = places.nearest(51.4769, -0.0005).unwrap();
        assert_eq!(places.get(i).unwrap().name, "Greenwich");
        assert!((km - 0.797).abs() < 0.001, "{km}");
        assert!(places.nearest(f64::NAN, 0.0).is_none());
        assert!(Places::parse("# Hipparchus places, format 1\n").unwrap().nearest(0.0, 0.0).is_none());
    }

    /// The list the pipeline builds, from HIPPARCHUS_DATA_DIR (default
    /// skydata/): the places everyone knows come first, and searches are
    /// quick. Run with `cargo test --release -- --ignored`.
    #[test]
    #[ignore = "needs the place list from the pipeline"]
    fn the_built_list() {
        let dir = std::env::var_os("HIPPARCHUS_DATA_DIR")
            .map_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skydata"), Into::into);
        let started = std::time::Instant::now();
        let places = Places::load(&dir).unwrap();
        eprintln!("{places:?} read in {:?}", started.elapsed());
        for (query, first) in [
            ("london", "London, England, United Kingdom"),
            ("Bombay", "Mumbai, Maharashtra, India"),
            ("munchen", "Munich, Bavaria, Germany"),
            ("new york", "New York City, New York, United States"),
            ("paris texas", "Paris, Texas, United States"),
            ("flagstaff", "Flagstaff, Arizona, United States"),
            ("san pedro de atacama", "San Pedro de Atacama, Antofagasta, Chile"),
            ("tokyo", "Tokyo, Japan"),
        ] {
            let started = std::time::Instant::now();
            let hits = places.search(query, 8);
            let elapsed = started.elapsed();
            let title = hits.first().and_then(|h| places.get(h.index)).map(|p| p.title(60)).unwrap_or_default();
            eprintln!("{query}: {title} in {elapsed:?}");
            assert_eq!(title, first, "{query}");
        }
        let started = std::time::Instant::now();
        let near = places.nearest(51.4769, -0.0005).and_then(|(i, _)| places.get(i)).map(|p| p.title(60));
        eprintln!("nearest {near:?} in {:?}", started.elapsed());
    }

    #[test]
    fn bad_lists_are_refused() {
        let with = |line: &str| format!("{LIST}{line}\n");
        assert!(Places::parse("").is_err());
        assert!(Places::parse("# Hipparchus places, format 2\n").unwrap_err().contains("format 2"));
        for line in [
            "P\tX\t99\t0\t0\t0\t0\t0\t",
            "P\tX\t0\t91\t0\t0\t0\t0\t",
            "P\tX\t0\t0\t-180.5\t0\t0\t0\t",
            "P\tX\t0\t0\t0\t9001\t0\t0\t",
            "P\tX\t0\t0\t0\t0\t9\t0\t",
            "P\tX\t0\t0\t0\t0\t0\t-1\t",
            "P\t\t0\t0\t0\t0\t0\t0\t",
            "P\tX\t0\tNaN\t0\t0\t0\t0\t",
            "P\tX\t0\t0\t0\t0\t0\t0",
            "R\tZZ\tNowhere",
            "C\tFR\tFRA\tFrance",
            "C\tfr\tFRA\tFrance",
            "Z\tEurope/Paris; rm",
            "Q\tsomething",
        ] {
            assert!(Places::parse(&with(line)).is_err(), "{line}");
        }
        let long = format!("P\t{}\t0\t0\t0\t0\t0\t0\t", "x".repeat(61));
        assert!(Places::parse(&with(&long)).is_err());
    }
}
