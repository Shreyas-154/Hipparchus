// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Constellations (docs/skydata-format.md): names and figures
//! (`constellations.tsv`), the IAU boundaries (`boundaries.tsv`) and the
//! Bayer and Flamsteed designations of stars (`designations.tsv`).

use sky_core::constellations::{Arc, Boundaries, Zone};
use std::collections::HashMap;

pub const CONSTELLATIONS_FILE: &str = "constellations.tsv";
pub const BOUNDARIES_FILE: &str = "boundaries.tsv";
pub const DESIGNATIONS_FILE: &str = "designations.tsv";

/// One of the 88 constellations, with the figure drawn for Hipparchus.
#[derive(Clone, Debug, PartialEq)]
pub struct Constellation {
    /// IAU abbreviation: "Ori".
    pub abbr: String,
    /// Latin name: "Orion".
    pub name: String,
    /// Genitive, used in star designations: "Orionis".
    pub genitive: String,
    /// What it shows: "the hunter".
    pub meaning: String,
    /// Connected runs of the figure, as HIP numbers.
    pub lines: Vec<Vec<u32>>,
}

impl Constellation {
    /// True if `query` is this constellation's abbreviation, name or
    /// genitive, ignoring case and accents ("bootes" finds Boötes).
    pub fn is_called(&self, query: &str) -> bool {
        let q = fold(query);
        [&self.abbr, &self.name, &self.genitive].iter().any(|n| fold(n) == q)
    }
}

/// Lower case, without the accents the IAU names use, single spaces.
fn fold(s: &str) -> String {
    let plain: String = s
        .chars()
        .map(|c| match c {
            'ö' | 'Ö' => 'o',
            'ë' | 'Ë' => 'e',
            other => other,
        })
        .flat_map(char::to_lowercase)
        .collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_abbreviation(s: &str) -> bool {
    (2..=4).contains(&s.len()) && s.chars().all(|c| c.is_ascii_alphabetic())
}

/// Names and figures. Refuses the whole file on any malformed line, so a
/// damaged file shows no figures rather than wrong ones.
pub fn parse_constellations(text: &str) -> Result<Vec<Constellation>, String> {
    let mut out: Vec<Constellation> = Vec::new();
    for (n, line) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty() && !l.starts_with('#')) {
        let bad = |what: &str| format!("line {}: {what}", n + 1);
        let cols: Vec<&str> = line.split('\t').map(str::trim).collect();
        match cols.as_slice() {
            ["name", abbr, name, genitive, meaning] => {
                if !is_abbreviation(abbr) || name.is_empty() || genitive.is_empty() {
                    return Err(bad("a constellation needs an abbreviation, a name and a genitive"));
                }
                if out.iter().any(|c| c.abbr == *abbr) {
                    return Err(bad("named twice"));
                }
                out.push(Constellation {
                    abbr: abbr.to_string(),
                    name: name.to_string(),
                    genitive: genitive.to_string(),
                    meaning: meaning.to_string(),
                    lines: Vec::new(),
                });
            }
            ["line", abbr, hips] => {
                let c = out.iter_mut().find(|c| c.abbr == *abbr).ok_or_else(|| bad("a line before its name"))?;
                let hips: Vec<u32> = hips
                    .split_whitespace()
                    .map(|h| h.parse().ok().filter(|&h| h > 0))
                    .collect::<Option<_>>()
                    .ok_or_else(|| bad("not a list of HIP numbers"))?;
                if hips.len() < 2 {
                    return Err(bad("a line needs two stars"));
                }
                c.lines.push(hips);
            }
            _ => return Err(bad("expected a 'name' or a 'line' row")),
        }
    }
    Ok(out)
}

/// The IAU boundaries: Roman's zones and the arcs between constellations.
pub fn parse_boundaries(text: &str) -> Result<Boundaries, String> {
    let mut names: Vec<String> = Vec::new();
    let mut index = |abbr: &str| -> Option<usize> {
        if !is_abbreviation(abbr) {
            return None;
        }
        Some(names.iter().position(|n| n == abbr).unwrap_or_else(|| {
            names.push(abbr.to_string());
            names.len() - 1
        }))
    };
    let (mut zones, mut arcs) = (Vec::new(), Vec::new());
    for (n, line) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty() && !l.starts_with('#')) {
        let bad = || format!("line {}: not a zone or an arc", n + 1);
        let cols: Vec<&str> = line.split('\t').map(str::trim).collect();
        let num = |i: usize| cols.get(i).and_then(|c| c.parse::<f64>().ok()).filter(|v| v.is_finite()).ok_or_else(bad);
        match cols.first() {
            Some(&"zone") if cols.len() == 5 => {
                let constellation = index(cols[4]).ok_or_else(bad)?;
                zones.push(Zone { ra_low: num(1)?, ra_up: num(2)?, dec_low: num(3)?, constellation });
            }
            Some(&"edge") if cols.len() == 7 => {
                let (left, right) = (index(cols[5]).ok_or_else(bad)?, index(cols[6]).ok_or_else(bad)?);
                arcs.push(Arc { from: (num(1)?, num(2)?), to: (num(3)?, num(4)?), left, right });
            }
            _ => return Err(bad()),
        }
    }
    Boundaries::new(names, zones, arcs)
}

/// A star's Bayer letter and Flamsteed number.
#[derive(Clone, Debug, PartialEq)]
pub struct Designation {
    /// "alf", "alf02", "b", "RR"; empty if the star has none.
    pub bayer: String,
    /// 0 if the star has none.
    pub flamsteed: u16,
    /// IAU abbreviation of the constellation it is named in.
    pub constellation: String,
}

/// The Greek letters, as the catalogues abbreviate them and in full.
const GREEK: [(&str, &str, char); 24] = [
    ("alf", "alpha", 'α'),
    ("bet", "beta", 'β'),
    ("gam", "gamma", 'γ'),
    ("del", "delta", 'δ'),
    ("eps", "epsilon", 'ε'),
    ("zet", "zeta", 'ζ'),
    ("eta", "eta", 'η'),
    ("the", "theta", 'θ'),
    ("iot", "iota", 'ι'),
    ("kap", "kappa", 'κ'),
    ("lam", "lambda", 'λ'),
    ("mu", "mu", 'μ'),
    ("nu", "nu", 'ν'),
    ("xi", "xi", 'ξ'),
    ("omi", "omicron", 'ο'),
    ("pi", "pi", 'π'),
    ("rho", "rho", 'ρ'),
    ("sig", "sigma", 'σ'),
    ("tau", "tau", 'τ'),
    ("ups", "upsilon", 'υ'),
    ("phi", "phi", 'φ'),
    ("chi", "chi", 'χ'),
    ("psi", "psi", 'ψ'),
    ("ome", "omega", 'ω'),
];
const SUPERSCRIPTS: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];

/// A Bayer letter split into its letter and its component number (0 for
/// none): "alf02" and "α²" both give ("alf", 2). Greek letters come back
/// as the catalogue abbreviation; others ("b", "RR") as written.
fn bayer_parts(s: &str) -> Option<(String, u32)> {
    let digits: String = s
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit() || SUPERSCRIPTS.contains(c))
        .map(|c| SUPERSCRIPTS.iter().position(|&d| d == c).and_then(|d| char::from_digit(d as u32, 10)).unwrap_or(c))
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    let letters: String = s.chars().take(s.chars().count() - digits.chars().count()).collect();
    if letters.is_empty() || !letters.chars().all(char::is_alphabetic) {
        return None;
    }
    let lower = letters.to_lowercase();
    let greek = GREEK.iter().find(|(abbr, full, symbol)| {
        lower == *abbr || lower == *full || (letters.chars().count() == 1 && letters.starts_with(*symbol))
    });
    let number = if digits.is_empty() { 0 } else { digits.parse().ok()? };
    Some((greek.map_or(letters, |g| g.0.to_string()), number))
}

impl Designation {
    /// How the star is usually written: its Bayer letter if it has one
    /// ("α Ori", "α² CVn", "b Vel", "RR Lyr"), else its Flamsteed number
    /// ("61 Cyg").
    pub fn short(&self) -> Option<String> {
        if let Some((letters, number)) = bayer_parts(&self.bayer) {
            let symbol = GREEK.iter().find(|g| g.0 == letters).map_or(letters, |g| g.2.to_string());
            let sup: String = number
                .to_string()
                .chars()
                .filter(|_| number > 0)
                .filter_map(|d| d.to_digit(10).map(|d| SUPERSCRIPTS[d as usize]))
                .collect();
            return Some(format!("{symbol}{sup} {}", self.constellation));
        }
        (self.flamsteed > 0).then(|| format!("{} {}", self.flamsteed, self.constellation))
    }

    /// Every way the designation is written, for search: the Bayer letter
    /// as a symbol, as the catalogues abbreviate it and in full ("α Ori",
    /// "alf Ori", "alpha Ori"), the Flamsteed number ("58 Ori"), and each
    /// again with the genitive if given ("alpha Orionis"). A letter with a
    /// component number is also given without it, as people often write
    /// it ("α CVn" for α² CVn).
    pub fn spellings(&self, genitive: Option<&str>) -> Vec<String> {
        let constellations: Vec<&str> = std::iter::once(self.constellation.as_str()).chain(genitive).collect();
        let mut words = Vec::new();
        if let Some((letters, number)) = bayer_parts(&self.bayer) {
            let forms = match GREEK.iter().find(|g| g.0 == letters) {
                Some(&(abbr, full, symbol)) => vec![symbol.to_string(), abbr.to_string(), full.to_string()],
                None => vec![letters],
            };
            for form in forms {
                if number > 0 {
                    words.push(format!("{form}{number}"));
                }
                words.push(form);
            }
        }
        if self.flamsteed > 0 {
            words.push(self.flamsteed.to_string());
        }
        words.iter().flat_map(|w| constellations.iter().map(move |c| format!("{w} {c}"))).collect()
    }

    /// True if `word` names this star within its constellation: a Bayer
    /// letter in any of its spellings ("alf", "α", "alpha", with or without
    /// the component number) or the Flamsteed number. Without a number, a
    /// letter matches every component.
    pub fn is_called(&self, word: &str) -> bool {
        if let Ok(n) = word.parse::<u16>() {
            return n > 0 && n == self.flamsteed;
        }
        match (bayer_parts(word), bayer_parts(&self.bayer)) {
            (Some((a, n)), Some((b, m))) => a == b && (n == 0 || n == m),
            _ => false,
        }
    }
}

/// Designations by HIP number. Lines that cannot be read are skipped: a
/// star then simply shows no designation.
pub fn parse_designations(text: &str) -> HashMap<u32, Designation> {
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let cols: Vec<&str> = l.split('\t').map(str::trim).collect();
            let [hip, bayer, flamsteed, constellation] = cols.as_slice() else { return None };
            let flamsteed = if flamsteed.is_empty() { 0 } else { flamsteed.parse().ok()? };
            let readable = (bayer.is_empty() || bayer_parts(bayer).is_some()) && is_abbreviation(constellation);
            if !readable || (bayer.is_empty() && flamsteed == 0) {
                return None;
            }
            let d = Designation { bayer: bayer.to_string(), flamsteed, constellation: constellation.to_string() };
            Some((hip.parse().ok()?, d))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_figures() {
        let text = "# c\nname\tOri\tOrion\tOrionis\tthe hunter\nline\tOri\t1 2 3\nline\tOri\t3 4\n\
                    name\tBoo\tBoötes\tBoötis\tthe herdsman\n";
        let cons = parse_constellations(text).unwrap();
        assert_eq!(cons.len(), 2);
        assert_eq!(cons[0].lines, vec![vec![1, 2, 3], vec![3, 4]]);
        assert!(cons[1].is_called("bootes") && cons[1].is_called("BOÖTIS") && cons[1].is_called("boo"));
        assert!(cons[0].is_called(" ori ") && !cons[0].is_called("Or"), "whole names only, spaces trimmed");
        for broken in [
            "line\tOri\t1 2\n",
            "name\tOri\tOrion\tOrionis\tx\nline\tOri\t1\n",
            "name\tOri\tOrion\tOrionis\tx\nline\tOri\t1 x\n",
            "name\tOri\tOrion\tOrionis\tx\nname\tOri\tOrion\tOrionis\tx\n",
            "name\tO r\tOrion\tOrionis\tx\n",
            "star\tOri\n",
        ] {
            assert!(parse_constellations(broken).is_err(), "{broken:?}");
        }
    }

    #[test]
    fn boundaries_file() {
        let text = "zone\t0\t360\t40\tAAA\nzone\t0\t360\t-90\tBBB\nedge\t0\t40\t360\t40\tBBB\tAAA\n";
        let b = parse_boundaries(text).unwrap();
        assert_eq!(b.abbreviations(), ["AAA", "BBB"]);
        assert_eq!(b.at_b1875(10.0, 50.0), "AAA");
        assert!(parse_boundaries("zone\t0\t360\t40\tAAA\n").is_err(), "no zone at the south pole");
        assert!(parse_boundaries("zone\t0\tx\t-90\tAAA\n").is_err());
        assert!(parse_boundaries("zone\t0\t360\t-90\tA A\n").is_err());
    }

    /// The committed copy of the pipeline's boundaries: Roman's own worked
    /// examples (equinox B1950) land where he says, and every arc has the
    /// two constellations it names on either side.
    #[test]
    fn golden_boundaries() {
        use sky_core::Vec3;
        use sky_core::earth::{frame_bias, precession_matrix};
        let b = parse_boundaries(include_str!("../../../tests/golden/boundaries.tsv")).unwrap();
        assert_eq!(b.abbreviations().len(), 88);

        const B1950: f64 = 2_433_282.423_459_05;
        let to_icrs = frame_bias().transpose() * precession_matrix(B1950).transpose();
        for (ra_h, dec, want) in [
            (9.0, 65.0, "UMa"),
            (23.5, -20.0, "Aqr"),
            (5.12, 9.12, "Ori"),
            (9.4555, -19.9, "Hya"),
            (12.8888, 22.0, "Com"),
            (15.6687, -12.1234, "Lib"),
            (19.0, -40.0, "CrA"),
            (6.2222, -81.1234, "Men"),
        ] {
            let v = to_icrs * Vec3::from_spherical((ra_h * 15.0f64).to_radians(), f64::to_radians(dec));
            assert_eq!(b.constellation_at(v), want, "RA {ra_h}h, Dec {dec}°");
        }

        let step = 0.01;
        for (i, arc) in b.arcs().iter().enumerate() {
            let (ra, dec) = ((arc.from.0 + arc.to.0) / 2.0, (arc.from.1 + arc.to.1) / 2.0);
            let (left, right) = if arc.is_parallel() {
                (b.at_b1875(ra, dec - step), b.at_b1875(ra, dec + step))
            } else {
                let d = step / dec.to_radians().cos();
                (b.at_b1875(ra - d, dec), b.at_b1875(ra + d, dec))
            };
            let names = b.abbreviations();
            assert_eq!((left, right), (names[arc.left].as_str(), names[arc.right].as_str()), "arc {i}");
        }
    }

    #[test]
    fn designations_read_and_write_like_a_catalogue() {
        let d = parse_designations(
            "# x\n27989\talf\t58\tOri\n63125\talf02\t12\tCVn\n104214\t\t61\tCyg\n1\tA\t\tCar\n\
                                    2\t\t\tOri\n3\tbad!\t\tOri\n",
        );
        assert_eq!(d.len(), 4, "lines without a designation or with a bad one are skipped");
        assert_eq!(d[&27989].short().as_deref(), Some("α Ori"));
        assert_eq!(d[&63125].short().as_deref(), Some("α² CVn"));
        assert_eq!(d[&104214].short().as_deref(), Some("61 Cyg"));
        assert_eq!(d[&1].short().as_deref(), Some("A Car"));
        for word in ["alf", "α", "Alpha", "58"] {
            assert!(d[&27989].is_called(word), "{word}");
        }
        for word in ["alf2", "α2", "α²", "alf02", "alpha", "12"] {
            assert!(d[&63125].is_called(word), "{word}");
        }
        for word in ["alf1", "bet", "59", "0", "a", ""] {
            assert!(!d[&63125].is_called(word), "{word}");
        }
        assert!(!d[&1].is_called("a"), "Bayer's Latin letters keep their case");
    }
}
