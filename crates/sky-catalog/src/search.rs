// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding things in the sky by name, as the user types: the Sun, Moon
//! and planets; stars by proper name, Bayer or Flamsteed designation in
//! any spelling, or HIP number; galaxies, clusters and nebulae by Messier
//! number, catalogue designation or common name; and the constellations.
//!
//! Matching ignores case, accents, spaces and punctuation, and leading
//! zeros in numbers, so "m 31", "M31" and "Messier 031" are the same, and
//! "bootes" finds Boötes. The whole index is a few tens of thousands of
//! short names, so each search simply looks at all of them.

use crate::SkyData;
use sky_core::{Body, Moon};
use std::collections::HashMap;

/// Something a search can find.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Found {
    Body(Body),
    /// A major moon of a planet.
    Moon(Moon),
    /// Index into the star catalogue.
    Star(usize),
    /// Index into the deep-sky objects.
    DeepSky(usize),
    /// Index into the constellations.
    Constellation(usize),
}

/// How a name matched the query, best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Match {
    /// The whole name: "m42" for M42.
    Exact,
    /// The start of the name: "betel" for Betelgeuse.
    Start,
    /// The start of a later word: "nebula" for the Orion Nebula.
    Word,
    /// Anywhere inside it, for queries of three letters or more.
    Inside,
}

/// One result.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub found: Found,
    pub how: Match,
    /// The name that matched, as it is usually written: "α Ori" for any
    /// spelling of that designation, "M31", "UGC 454".
    pub name: String,
}

/// One name of one thing.
struct Key {
    /// The name folded for matching.
    folded: Box<str>,
    /// Where each word after the first starts in `folded`, in bytes.
    words: Box<[u16]>,
    /// The name as it is shown.
    shown: Box<str>,
    found: Found,
    /// Lower comes first among equal matches: the magnitude for stars and
    /// deep-sky objects, so the brighter of two similar names wins.
    weight: f32,
}

/// Every name the sky data holds, ready to search.
pub struct SearchIndex {
    keys: Vec<Key>,
    /// HIP number to index in the star catalogue, sorted by HIP number.
    hips: Vec<(u32, u32)>,
}

/// Weight of a constellation: after the stars brighter than first
/// magnitude, before the rest.
const CONSTELLATION_WEIGHT: f32 = 1.0;
/// Weight of the Sun; the Moon and planets follow in order. They come
/// before everything else.
const BODY_WEIGHT: f32 = -30.0;
/// Weight of the planets' moons: after the planets, before the stars.
const MOON_WEIGHT: f32 = -15.0;

impl SearchIndex {
    pub fn new(data: &SkyData) -> Self {
        let mut keys = Vec::new();
        let mut add = |name: &str, shown: &str, found: Found, weight: f32| {
            let (folded, words) = fold(name);
            if !folded.is_empty() {
                keys.push(Key { folded: folded.into(), words: words.into(), shown: shown.into(), found, weight });
            }
        };
        for (i, body) in Body::IN_THE_SKY.into_iter().enumerate() {
            add(body.name(), body.name(), Found::Body(body), BODY_WEIGHT + i as f32);
        }
        for (i, moon) in Moon::ALL.into_iter().enumerate() {
            add(moon.name(), moon.name(), Found::Moon(moon), MOON_WEIGHT + i as f32 * 0.1);
        }

        let stars = &data.catalog.stars;
        let mut hips: Vec<(u32, u32)> = stars.iter().enumerate().map(|(i, s)| (s.hip, i as u32)).collect();
        hips.sort_unstable();
        let star_at = |hip: u32| -> Option<usize> {
            hips.binary_search_by_key(&hip, |&(h, _)| h).ok().map(|k| hips[k].1 as usize)
        };
        for (&hip, name) in &data.names {
            if let Some(i) = star_at(hip) {
                add(name, name, Found::Star(i), stars[i].vmag);
            }
        }
        let genitives: HashMap<&str, &str> =
            data.constellations.iter().map(|c| (c.abbr.as_str(), c.genitive.as_str())).collect();
        for (&hip, designation) in &data.designations {
            let (Some(i), Some(shown)) = (star_at(hip), designation.short()) else { continue };
            let genitive = genitives.get(designation.constellation.as_str()).copied();
            for spelling in designation.spellings(genitive) {
                add(&spelling, &shown, Found::Star(i), stars[i].vmag);
            }
        }

        for (i, d) in data.deep_sky.iter().enumerate() {
            let found = Found::DeepSky(i);
            let weight = d.visual();
            add(&d.id, &d.id, found, weight);
            if let Some(m) = d.messier {
                let shown = format!("M{m}");
                add(&shown, &shown, found, weight);
                add(&format!("Messier {m}"), &shown, found, weight);
            }
            for name in d.names.iter().chain(&d.aliases) {
                add(name, name, found, weight);
            }
        }

        for (i, c) in data.constellations.iter().enumerate() {
            let found = Found::Constellation(i);
            for name in [&c.name, &c.genitive, &c.abbr] {
                add(name, &c.name, found, CONSTELLATION_WEIGHT);
            }
        }
        Self { keys, hips }
    }

    /// The best `limit` things the query could mean, best first: whole
    /// names before beginnings of names, before beginnings of later words,
    /// before names that hold the query somewhere inside; among equals,
    /// the Sun, Moon and planets first, then the brightest. Each thing
    /// comes once, under the name that matched best.
    pub fn search(&self, query: &str, limit: usize) -> Vec<Hit> {
        let (q, _) = fold(query);
        if q.is_empty() || limit == 0 {
            return Vec::new();
        }
        let letters = q.chars().count();
        let mut best: HashMap<Found, (Match, usize)> = HashMap::new();
        for (k, key) in self.keys.iter().enumerate() {
            let how = if *key.folded == *q {
                Match::Exact
            } else if key.folded.starts_with(&q) {
                Match::Start
            } else if letters >= 2 && key.words.iter().any(|&w| key.folded[usize::from(w)..].starts_with(&q)) {
                Match::Word
            } else if letters >= 3 && key.folded.contains(&q) {
                Match::Inside
            } else {
                continue;
            };
            let better = |&(was_how, was): &(Match, usize)| {
                (how, key.shown.len(), &*key.shown) < (was_how, self.keys[was].shown.len(), &*self.keys[was].shown)
            };
            match best.get(&key.found) {
                Some(old) if !better(old) => {}
                _ => {
                    best.insert(key.found, (how, k));
                }
            }
        }

        let mut hits: Vec<(Match, f32, &Key)> =
            best.into_values().map(|(how, k)| (how, self.keys[k].weight, &self.keys[k])).collect();
        hits.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then(a.1.total_cmp(&b.1))
                .then(a.2.shown.len().cmp(&b.2.shown.len()))
                .then(a.2.shown.cmp(&b.2.shown))
        });
        let mut out: Vec<Hit> = Vec::with_capacity(limit);
        // A HIP number names one star exactly: "HIP 27989" or "27989".
        if let Some(i) = self.star_by_hip(&q) {
            out.push(Hit { found: Found::Star(i), how: Match::Exact, name: format!("HIP {}", hip_digits(&q)) });
        }
        for (how, _, key) in hits {
            if out.len() >= limit {
                break;
            }
            if !out.iter().any(|h| h.found == key.found) {
                out.push(Hit { found: key.found, how, name: key.shown.to_string() });
            }
        }
        out.truncate(limit);
        out
    }

    /// The one thing a name means, if a whole name matches it: what
    /// `--look` and links use. The Sun, Moon and planets, then the
    /// brightest, win a tie.
    pub fn find(&self, query: &str) -> Option<Found> {
        self.search(query, 1).into_iter().find(|h| h.how == Match::Exact).map(|h| h.found)
    }

    fn star_by_hip(&self, folded: &str) -> Option<usize> {
        let digits = hip_digits(folded);
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let hip: u32 = digits.parse().ok()?;
        let k = self.hips.binary_search_by_key(&hip, |&(h, _)| h).ok()?;
        Some(self.hips[k].1 as usize)
    }
}

/// The digits of a folded "hip27989" or "27989".
fn hip_digits(folded: &str) -> &str {
    folded.strip_prefix("hip").unwrap_or(folded)
}

/// A letter as it is matched: lower case (it arrives so), without its
/// accent, and superscript digits as plain ones ("α²" is "α2"). The
/// accented letters are the Latin-1, Latin Extended and Vietnamese ones,
/// from their Unicode decompositions. A few letters stand for two: ß, æ,
/// œ, þ, ĳ.
fn plain(c: char) -> (char, Option<char>) {
    let one = match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' | 'ǎ' | 'ǟ' | 'ǡ' | 'ǻ' | 'ȁ' | 'ȃ' | 'ȧ' | 'ḁ' | 'ạ'
        | 'ả' | 'ấ' | 'ầ' | 'ẩ' | 'ẫ' | 'ậ' | 'ắ' | 'ằ' | 'ẳ' | 'ẵ' | 'ặ' => 'a',
        'ƀ' | 'ḃ' | 'ḅ' | 'ḇ' => 'b',
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' | 'ȼ' | 'ḉ' => 'c',
        'ð' | 'ď' | 'đ' | 'ḋ' | 'ḍ' | 'ḏ' | 'ḑ' | 'ḓ' => 'd',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' | 'ȅ' | 'ȇ' | 'ȩ' | 'ɇ' | 'ḕ' | 'ḗ' | 'ḙ' | 'ḛ' | 'ḝ'
        | 'ẹ' | 'ẻ' | 'ẽ' | 'ế' | 'ề' | 'ể' | 'ễ' | 'ệ' => 'e',
        'ƒ' | 'ḟ' => 'f',
        'ĝ' | 'ğ' | 'ġ' | 'ģ' | 'ǥ' | 'ǧ' | 'ǵ' | 'ḡ' => 'g',
        'ĥ' | 'ħ' | 'ȟ' | 'ḣ' | 'ḥ' | 'ḧ' | 'ḩ' | 'ḫ' | 'ẖ' => 'h',
        'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' | 'ǐ' | 'ȉ' | 'ȋ' | 'ḭ' | 'ḯ' | 'ỉ' | 'ị' => {
            'i'
        }
        'ĵ' | 'ǰ' | 'ɉ' => 'j',
        'ķ' | 'ǩ' | 'ḱ' | 'ḳ' | 'ḵ' => 'k',
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' | 'ƚ' | 'ḷ' | 'ḹ' | 'ḻ' | 'ḽ' => 'l',
        'ḿ' | 'ṁ' | 'ṃ' => 'm',
        'ñ' | 'ń' | 'ņ' | 'ň' | 'ǹ' | 'ṅ' | 'ṇ' | 'ṉ' | 'ṋ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ŏ' | 'ő' | 'ơ' | 'ǒ' | 'ǫ' | 'ǭ' | 'ȍ' | 'ȏ' | 'ȫ' | 'ȭ' | 'ȯ'
        | 'ȱ' | 'ṍ' | 'ṏ' | 'ṑ' | 'ṓ' | 'ọ' | 'ỏ' | 'ố' | 'ồ' | 'ổ' | 'ỗ' | 'ộ' | 'ớ' | 'ờ' | 'ở' | 'ỡ' | 'ợ' => {
            'o'
        }
        'ṕ' | 'ṗ' => 'p',
        'ŕ' | 'ŗ' | 'ř' | 'ȑ' | 'ȓ' | 'ɍ' | 'ṙ' | 'ṛ' | 'ṝ' | 'ṟ' => 'r',
        'ś' | 'ŝ' | 'ş' | 'š' | 'ſ' | 'ș' | 'ṡ' | 'ṣ' | 'ṥ' | 'ṧ' | 'ṩ' | 'ẛ' => 's',
        'ţ' | 'ť' | 'ŧ' | 'ț' | 'ṫ' | 'ṭ' | 'ṯ' | 'ṱ' | 'ẗ' => 't',
        'ù' | 'ú' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' | 'ư' | 'ǔ' | 'ǖ' | 'ǘ' | 'ǚ' | 'ǜ' | 'ȕ' | 'ȗ'
        | 'ṳ' | 'ṵ' | 'ṷ' | 'ṹ' | 'ṻ' | 'ụ' | 'ủ' | 'ứ' | 'ừ' | 'ử' | 'ữ' | 'ự' => 'u',
        'ṽ' | 'ṿ' => 'v',
        'ŵ' | 'ẁ' | 'ẃ' | 'ẅ' | 'ẇ' | 'ẉ' | 'ẘ' => 'w',
        'ẋ' | 'ẍ' => 'x',
        'ý' | 'ÿ' | 'ŷ' | 'ȳ' | 'ɏ' | 'ẏ' | 'ẙ' | 'ỳ' | 'ỵ' | 'ỷ' | 'ỹ' => 'y',
        'ź' | 'ż' | 'ž' | 'ƶ' | 'ẑ' | 'ẓ' | 'ẕ' => 'z',
        '⁰' => '0',
        '¹' => '1',
        '²' => '2',
        '³' => '3',
        '⁴' => '4',
        '⁵' => '5',
        '⁶' => '6',
        '⁷' => '7',
        '⁸' => '8',
        '⁹' => '9',
        'ß' => return ('s', Some('s')),
        'æ' => return ('a', Some('e')),
        'œ' => return ('o', Some('e')),
        'þ' => return ('t', Some('h')),
        'ĳ' => return ('i', Some('j')),
        other => other,
    };
    (one, None)
}

/// A name folded for matching: its words lower-cased, without accents or
/// punctuation, leading zeros dropped from each number, and run together;
/// with the byte offset where each word after the first starts.
pub(crate) fn fold(text: &str) -> (String, Vec<u16>) {
    let mut out = String::with_capacity(text.len());
    let mut words = Vec::new();
    for word in text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
        if !out.is_empty() {
            match u16::try_from(out.len()) {
                Ok(at) => words.push(at),
                Err(_) => break,
            }
        }
        let chars: Vec<char> = word
            .chars()
            .flat_map(char::to_lowercase)
            .flat_map(|c| {
                let (a, b) = plain(c);
                std::iter::once(a).chain(b)
            })
            .collect();
        let mut i = 0;
        while i < chars.len() {
            if chars[i].is_ascii_digit() {
                let start = i;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                let run: String = chars[start..i].iter().collect();
                let trimmed = run.trim_start_matches('0');
                out.push_str(if trimmed.is_empty() { "0" } else { trimmed });
            } else {
                out.push(chars[i]);
                i += 1;
            }
        }
    }
    (out, words)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Constellation, DeepSky, DeepSkyKind, Designation, Star, StarCatalog};

    fn star(hip: u32, vmag: f32) -> Star {
        Star { dir: [1.0, 0.0, 0.0], vmag, vel: [0.0; 3], bv: 0.0, hip, parallax_mas: 0.0 }
    }

    fn deep(id: &str, messier: Option<u16>, names: &[&str], vmag: f32) -> DeepSky {
        DeepSky {
            id: id.into(),
            kind: DeepSkyKind::Galaxy,
            dir: [1.0, 0.0, 0.0],
            major: 0.0,
            minor: 0.0,
            pa: None,
            vmag: Some(vmag),
            bmag: None,
            surface: None,
            hubble: String::new(),
            constellation: "Ori".into(),
            messier,
            names: names.iter().map(|n| n.to_string()).collect(),
            aliases: Vec::new(),
        }
    }

    fn constellation(abbr: &str, name: &str, genitive: &str) -> Constellation {
        Constellation {
            abbr: abbr.into(),
            name: name.into(),
            genitive: genitive.into(),
            meaning: String::new(),
            lines: Vec::new(),
        }
    }

    /// A small sky: Rigel and Betelgeuse, α¹ and α² CVn, the Orion Nebula
    /// and Andromeda Galaxy, and Orion, Boötes and Canes Venatici.
    fn sky() -> SkyData {
        let designation = |bayer: &str, flamsteed: u16, constellation: &str| Designation {
            bayer: bayer.into(),
            flamsteed,
            constellation: constellation.into(),
        };
        SkyData {
            catalog: StarCatalog {
                epoch: 2000.0,
                source: String::new(),
                stars: vec![star(24436, 0.13), star(27989, 0.42), star(63125, 2.9), star(63121, 5.6)],
            },
            names: [(24436, "Rigel".to_string()), (27989, "Betelgeuse".to_string())].into(),
            constellations: vec![
                constellation("Ori", "Orion", "Orionis"),
                constellation("Boo", "Boötes", "Boötis"),
                constellation("CVn", "Canes Venatici", "Canum Venaticorum"),
            ],
            boundaries: None,
            designations: [
                (24436, designation("bet", 19, "Ori")),
                (27989, designation("alf", 58, "Ori")),
                (63125, designation("alf02", 12, "CVn")),
                (63121, designation("alf01", 0, "CVn")),
            ]
            .into(),
            deep_sky: vec![
                deep("NGC 224", Some(31), &["Andromeda Galaxy"], 3.4),
                DeepSky {
                    aliases: vec!["UGC 454".into()],
                    ..deep("NGC 1976", Some(42), &["Orion Nebula", "Great Orion Nebula"], 4.0)
                },
            ],
            earth: Default::default(),
            warnings: Vec::new(),
        }
    }

    fn first(index: &SearchIndex, query: &str) -> Option<(Found, Match, String)> {
        index.search(query, 8).into_iter().next().map(|h| (h.found, h.how, h.name))
    }

    #[test]
    fn folding() {
        assert_eq!(fold("Messier 031").0, "messier31");
        assert_eq!(fold("  M-31 ").0, "m31");
        assert_eq!(fold("Boötes").0, "bootes");
        assert_eq!(fold("α² CVn").0, "α2cvn");
        assert_eq!(fold("Barnard's Star"), ("barnardsstar".to_string(), vec![7, 8]));
        assert_eq!(fold("NGC 0"), ("ngc0".to_string(), vec![3]));
        assert_eq!(fold(" - ").0, "");
        assert_eq!(fold("Łódź").0, "lodz");
        assert_eq!(fold("Straße").0, "strasse");
        assert_eq!(fold("Hà Nội").0, "hanoi");
        assert_eq!(fold("Şanlıurfa").0, "sanliurfa");
        assert_eq!(fold("Ærøskøbing").0, "aeroskobing");
    }

    #[test]
    fn every_kind_of_name_is_found() {
        let index = SearchIndex::new(&sky());
        for (query, found, name) in [
            ("Betelgeuse", Found::Star(1), "Betelgeuse"),
            ("alf Ori", Found::Star(1), "α Ori"),
            ("alpha orionis", Found::Star(1), "α Ori"),
            ("α Ori", Found::Star(1), "α Ori"),
            ("58 Ori", Found::Star(1), "α Ori"),
            ("hip 27989", Found::Star(1), "HIP 27989"),
            ("27989", Found::Star(1), "HIP 27989"),
            ("α² CVn", Found::Star(2), "α² CVn"),
            ("alpha1 cvn", Found::Star(3), "α¹ CVn"),
            ("m 31", Found::DeepSky(0), "M31"),
            ("Messier 042", Found::DeepSky(1), "M42"),
            ("ngc1976", Found::DeepSky(1), "NGC 1976"),
            ("ugc 454", Found::DeepSky(1), "UGC 454"),
            ("orion nebula", Found::DeepSky(1), "Orion Nebula"),
            ("bootes", Found::Constellation(1), "Boötes"),
            ("cvn", Found::Constellation(2), "Canes Venatici"),
            ("Orionis", Found::Constellation(0), "Orion"),
            ("jupiter", Found::Body(Body::Jupiter), "Jupiter"),
            ("io", Found::Moon(Moon::Io), "Io"),
            ("Titan", Found::Moon(Moon::Titan), "Titan"),
        ] {
            assert_eq!(first(&index, query), Some((found, Match::Exact, name.to_string())), "{query}");
            assert_eq!(index.find(query), Some(found), "{query}");
        }
        assert_eq!(index.find("Betel"), None, "find wants a whole name");
        assert_eq!(index.find("HIP 1"), None);
        assert!(index.search("", 8).is_empty() && index.search(" ' ", 8).is_empty());
    }

    #[test]
    fn a_letter_without_its_number_finds_each_component_brightest_first() {
        let index = SearchIndex::new(&sky());
        let hits: Vec<Found> = index.search("alf CVn", 8).into_iter().map(|h| h.found).collect();
        assert_eq!(hits, [Found::Star(2), Found::Star(3)]);
    }

    #[test]
    fn results_are_ranked() {
        let index = SearchIndex::new(&sky());
        let names = |q: &str| index.search(q, 8).into_iter().map(|h| (h.name, h.how)).collect::<Vec<_>>();
        // A whole name first, then names starting with it, then later words.
        // "orion" also starts a word of "beta Orionis": Orion's stars follow.
        let orion = names("orion");
        assert_eq!(
            orion,
            [
                ("Orion".to_string(), Match::Exact),
                ("Orion Nebula".to_string(), Match::Start),
                ("β Ori".to_string(), Match::Word),
                ("α Ori".to_string(), Match::Word),
            ]
        );
        assert_eq!(names("nebula"), [("Orion Nebula".to_string(), Match::Word)]);
        assert_eq!(names("elgeu"), [("Betelgeuse".to_string(), Match::Inside)]);
        // One letter: only names starting with it. The Moon and planets
        // first, then by brightness.
        let m: Vec<String> = names("m").into_iter().map(|(n, _)| n).collect();
        assert_eq!(m, ["Moon", "Mercury", "Mars", "Mimas", "Miranda", "M31", "M42"]);
        assert_eq!(names("ebula"), [("Orion Nebula".to_string(), Match::Inside)]);
        assert!(names("eb").is_empty(), "two letters do not match inside names");
        assert_eq!(index.search("m", 2).len(), 2);
    }
}
