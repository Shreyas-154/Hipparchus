// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! A reader for NAIF SPK files, the format JPL publishes DE440 in, written
//! from NAIF's "DAF Required Reading" and "SPK Required Reading".
//!
//! Only what the planetary ephemerides use: little-endian DAF files with
//! segments of type 2 (Chebyshev polynomials for position) and type 3
//! (for position and velocity) in the J2000 frame, which for DE440 is the
//! ICRF. Other segments are skipped. Every count and address in the file
//! is checked before use, so a damaged or hostile file is an error, never
//! a panic or an out-of-bounds read.

use sky_core::time::{J2000, SECONDS_PER_DAY};
use sky_core::{Body, Ephemeris, Vec3};
use std::path::{Path, PathBuf};

/// Bytes in a DAF record, and in a word (one double).
const RECORD: usize = 1024;
const WORD: usize = 8;
/// Summaries hold 2 doubles and 6 integers for SPK files.
const ND: i32 = 2;
const NI: i32 = 6;
/// Words in one summary: ND + (NI + 1) / 2.
const SUMMARY_WORDS: usize = 5;
/// Polynomial terms per coordinate; DE440 uses at most 14.
const MAX_COEFFICIENTS: usize = 64;
/// The J2000 frame code. DE440's J2000 is aligned with the ICRF.
const J2000_FRAME: i32 = 1;
/// Largest file loaded into memory (de440.bsp, 1550 to 2650, is 114 MB).
pub const MAX_SPK_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum SpkError {
    #[error("{path}: {source}")]
    Io { path: PathBuf, source: std::io::Error },
    #[error("{path}: {len} bytes is larger than the limit of {cap}")]
    TooLarge { path: PathBuf, len: u64, cap: u64 },
    #[error("not a DAF/SPK file")]
    NotSpk,
    #[error("byte order {0:?} is not supported (only LTL-IEEE)")]
    ByteOrder(String),
    #[error("summaries have {nd} doubles and {ni} integers, expected 2 and 6")]
    Layout { nd: i32, ni: i32 },
    #[error("summary record {0} is outside the file or malformed")]
    SummaryRecord(i64),
    #[error("summary records form a loop")]
    SummaryLoop,
    #[error("segment {index} ({target} relative to {center}): {what}")]
    Segment { index: usize, target: i32, center: i32, what: &'static str },
    #[error("no segments of a supported type")]
    Empty,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// Type 2: position only; velocity is the polynomials' derivative.
    Position,
    /// Type 3: position and velocity, each with its own polynomials.
    PositionVelocity,
}

impl Kind {
    fn components(self) -> usize {
        match self {
            Kind::Position => 3,
            Kind::PositionVelocity => 6,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Segment {
    target: i32,
    center: i32,
    /// Seconds of TDB past J2000.
    start: f64,
    end: f64,
    kind: Kind,
    /// Start of the first record's interval, and each record's length (s).
    init: f64,
    interval: f64,
    /// Words per record, number of records, and the first record's first
    /// word (0-based index into `Spk::words`).
    record_words: usize,
    records: usize,
    first_word: usize,
    coefficients: usize,
}

/// An SPK file held in memory.
pub struct Spk {
    words: Vec<f64>,
    segments: Vec<Segment>,
}

fn i32_at(b: &[u8], at: usize) -> i32 {
    i32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn f64_at(b: &[u8], at: usize) -> f64 {
    let mut w = [0u8; 8];
    w.copy_from_slice(&b[at..at + 8]);
    f64::from_le_bytes(w)
}

/// A double that must hold a whole number in `range`.
fn whole(x: f64, range: std::ops::RangeInclusive<usize>) -> Option<usize> {
    (x.is_finite() && x.fract() == 0.0 && x >= *range.start() as f64 && x <= *range.end() as f64).then_some(x as usize)
}

impl Spk {
    pub fn load(path: &Path) -> Result<Self, SpkError> {
        let io = |source| SpkError::Io { path: path.to_path_buf(), source };
        let len = std::fs::metadata(path).map_err(io)?.len();
        if len > MAX_SPK_BYTES {
            return Err(SpkError::TooLarge { path: path.to_path_buf(), len, cap: MAX_SPK_BYTES });
        }
        Self::parse(&std::fs::read(path).map_err(io)?)
    }

    pub fn parse(b: &[u8]) -> Result<Self, SpkError> {
        if b.len() < RECORD || &b[..7] != b"DAF/SPK" {
            return Err(SpkError::NotSpk);
        }
        if &b[88..96] != b"LTL-IEEE" {
            return Err(SpkError::ByteOrder(String::from_utf8_lossy(&b[88..96]).into_owned()));
        }
        let (nd, ni) = (i32_at(b, 8), i32_at(b, 12));
        if (nd, ni) != (ND, NI) {
            return Err(SpkError::Layout { nd, ni });
        }
        let total_words = b.len() / WORD;
        let total_records = b.len() / RECORD;

        let mut segments = Vec::new();
        let mut record = i64::from(i32_at(b, 76));
        let mut visited = 0;
        let mut index = 0;
        while record != 0 {
            visited += 1;
            if visited > total_records {
                return Err(SpkError::SummaryLoop);
            }
            let bad = SpkError::SummaryRecord(record);
            let rec = usize::try_from(record).ok().filter(|&r| r >= 1 && r <= total_records).ok_or(bad)?;
            let base = (rec - 1) * RECORD;
            let (next, count) = (f64_at(b, base), f64_at(b, base + 2 * WORD));
            let count = whole(count, 0..=(RECORD / WORD - 3) / SUMMARY_WORDS).ok_or(SpkError::SummaryRecord(record))?;
            record = whole(next, 0..=total_records).ok_or(SpkError::SummaryRecord(record))? as i64;

            for k in 0..count {
                let at = base + 3 * WORD + k * SUMMARY_WORDS * WORD;
                let (start, end) = (f64_at(b, at), f64_at(b, at + WORD));
                let int = |i: usize| i32_at(b, at + 2 * WORD + 4 * i);
                let (target, center, frame, data_type, first, last) = (int(0), int(1), int(2), int(3), int(4), int(5));
                let this = index;
                index += 1;
                let fail = move |what| SpkError::Segment { index: this, target, center, what };
                let kind = match data_type {
                    2 => Kind::Position,
                    3 => Kind::PositionVelocity,
                    _ => continue,
                };
                if frame != J2000_FRAME {
                    continue;
                }
                if !(start.is_finite() && end.is_finite() && start < end) {
                    return Err(fail("its time span is invalid"));
                }
                // Addresses are 1-based word numbers, inclusive.
                let (first, last) = match (usize::try_from(first), usize::try_from(last)) {
                    (Ok(f), Ok(l)) if f >= 1 && l >= f + 4 && l <= total_words => (f, l),
                    _ => return Err(fail("its data lies outside the file")),
                };
                let tail = last - 4; // 0-based index of the 4-word directory
                let w = |i: usize| f64_at(b, (tail + i) * WORD);
                let (init, interval) = (w(0), w(1));
                let comps = kind.components();
                let record_words =
                    whole(w(2), 2 + comps..=2 + comps * MAX_COEFFICIENTS).ok_or(fail("its record size is invalid"))?;
                let records = whole(w(3), 1..=total_words).ok_or(fail("its record count is invalid"))?;
                if !(init.is_finite() && interval.is_finite() && interval > 0.0) {
                    return Err(fail("its record interval is invalid"));
                }
                if (record_words - 2) % comps != 0 {
                    return Err(fail("its record size does not fit the segment type"));
                }
                if records.checked_mul(record_words).and_then(|n| n.checked_add(4)) != Some(last - first + 1) {
                    return Err(fail("its length does not match its records"));
                }
                segments.push(Segment {
                    target,
                    center,
                    start,
                    end,
                    kind,
                    init,
                    interval,
                    record_words,
                    records,
                    first_word: first - 1,
                    coefficients: (record_words - 2) / comps,
                });
            }
        }
        if segments.is_empty() {
            return Err(SpkError::Empty);
        }
        let words = b.as_chunks::<WORD>().0.iter().map(|&w| f64::from_le_bytes(w)).collect();
        Ok(Self { words, segments })
    }

    /// Position (km) and velocity (km/s) of `target` relative to `center`,
    /// ICRS axes, at `et` seconds of TDB past J2000. Later segments win
    /// where they overlap, as in NAIF's own software.
    pub fn state(&self, target: i32, center: i32, et: f64) -> Option<(Vec3, Vec3)> {
        let seg = self
            .segments
            .iter()
            .rev()
            .find(|s| s.target == target && s.center == center && (s.start..=s.end).contains(&et))?;
        let index = ((et - seg.init) / seg.interval).floor().clamp(0.0, (seg.records - 1) as f64) as usize;
        let base = seg.first_word + index * seg.record_words;
        let record = self.words.get(base..base + seg.record_words)?;
        let (mid, radius) = (record[0], record[1]);
        if radius.is_nan() || radius <= 0.0 {
            return None;
        }
        let tau = (et - mid) / radius;
        let n = seg.coefficients;
        let coefficients = |c: usize| &record[2 + c * n..2 + (c + 1) * n];
        let eval = |c: usize| chebyshev(coefficients(c), tau);
        let (x, y, z) = (eval(0), eval(1), eval(2));
        let position = Vec3::new(x.0, y.0, z.0);
        let velocity = match seg.kind {
            Kind::Position => Vec3::new(x.1, y.1, z.1) * (1.0 / radius),
            Kind::PositionVelocity => Vec3::new(eval(3).0, eval(4).0, eval(5).0),
        };
        Some((position, velocity))
    }

    /// True if the file has a segment for `target` relative to `center`.
    pub fn has(&self, target: i32, center: i32) -> bool {
        self.segments.iter().any(|s| s.target == target && s.center == center)
    }

    /// The Julian dates (TDB) every segment covers.
    pub fn coverage(&self) -> (f64, f64) {
        let start = self.segments.iter().map(|s| s.start).fold(f64::NEG_INFINITY, f64::max);
        let end = self.segments.iter().map(|s| s.end).fold(f64::INFINITY, f64::min);
        (J2000 + start / SECONDS_PER_DAY, J2000 + end / SECONDS_PER_DAY)
    }

    /// The chain of segments that leads from the barycentre to `body`.
    fn chain(&self, body: Body) -> Vec<(i32, i32)> {
        let (bary, center) = match body {
            Body::Sun => return vec![(10, 0)],
            Body::Moon => return vec![(3, 0), (301, 3)],
            Body::Earth => return vec![(3, 0), (399, 3)],
            Body::Mercury => (1, 199),
            Body::Venus => (2, 299),
            Body::Mars => (4, 499),
            Body::Jupiter => (5, 599),
            Body::Saturn => (6, 699),
            Body::Uranus => (7, 799),
            Body::Neptune => (8, 899),
            Body::Pluto => (9, 999),
        };
        // DE440 gives the planets' system barycentres; the centre offset is
        // in the file for Mercury and Venus (where it is zero) and in the
        // satellite files for the others. Without it the barycentre stands
        // in: within 300 km of the centre for Jupiter and Saturn, and within
        // 1000 km of JPL's newer orbits for Uranus and Neptune, which is
        // under 0.06″ on the sky (checked against Horizons). Pluto's centre
        // is about 2100 km from the barycentre it shares with Charon, under
        // 0.1″ at its distance.
        if self.has(center, bary) { vec![(bary, 0), (center, bary)] } else { vec![(bary, 0)] }
    }
}

impl Ephemeris for Spk {
    fn barycentric(&self, body: Body, jd_tdb: f64) -> Option<(Vec3, Vec3)> {
        let et = (jd_tdb - J2000) * SECONDS_PER_DAY;
        self.chain(body).into_iter().try_fold((Vec3::default(), Vec3::default()), |(p, v), (target, center)| {
            let (dp, dv) = self.state(target, center, et)?;
            Some((p + dp, v + dv))
        })
    }
}

/// The value and the derivative (with respect to `tau`) of a Chebyshev
/// series at `tau` in [-1, 1].
fn chebyshev(c: &[f64], tau: f64) -> (f64, f64) {
    // T0 = 1, T1 = τ, Tn+1 = 2τ Tn − Tn−1; T'n+1 = 2 Tn + 2τ T'n − T'n−1.
    let (mut t0, mut t1) = (1.0, tau);
    let (mut d0, mut d1) = (0.0, 1.0);
    let mut value = c.first().copied().unwrap_or(0.0);
    let mut slope = 0.0;
    for (k, &ck) in c.iter().enumerate().skip(1) {
        if k > 1 {
            let t2 = 2.0 * tau * t1 - t0;
            let d2 = 2.0 * t1 + 2.0 * tau * d1 - d0;
            (t0, t1, d0, d1) = (t1, t2, d1, d2);
        }
        value += ck * t1;
        slope += ck * d1;
    }
    (value, slope)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chebyshev_matches_the_polynomials() {
        // 1·T0 + 2·T1 + 3·T2 + 4·T3 = 1 + 2τ + 3(2τ² − 1) + 4(4τ³ − 3τ)
        let c = [1.0, 2.0, 3.0, 4.0];
        for tau in [-1.0, -0.3, 0.0, 0.55, 1.0] {
            let (v, d) = chebyshev(&c, tau);
            let poly: f64 = 1.0 + 2.0 * tau + 3.0 * (2.0 * tau * tau - 1.0) + 4.0 * (4.0 * tau.powi(3) - 3.0 * tau);
            let slope: f64 = 2.0 + 12.0 * tau + 4.0 * (12.0 * tau * tau - 3.0);
            assert!((v - poly).abs() < 1e-12 && (d - slope).abs() < 1e-12, "{tau}: {v} {d}");
        }
        assert_eq!(chebyshev(&[], 0.5), (0.0, 0.0));
        assert_eq!(chebyshev(&[7.0], 0.5), (7.0, 0.0));
    }

    /// A one-segment SPK file: `target` relative to `center`, one record
    /// covering [0, 200] s with the given coefficients per coordinate.
    fn tiny(target: i32, center: i32, coefficients: [[f64; 3]; 3]) -> Vec<u8> {
        let mut b = vec![0u8; 3 * RECORD];
        b[..8].copy_from_slice(b"DAF/SPK ");
        b[8..12].copy_from_slice(&ND.to_le_bytes());
        b[12..16].copy_from_slice(&NI.to_le_bytes());
        b[76..80].copy_from_slice(&2i32.to_le_bytes());
        b[88..96].copy_from_slice(b"LTL-IEEE");
        let mut data = vec![100.0, 100.0];
        for c in coefficients {
            data.extend(c);
        }
        data.extend([0.0, 200.0, 11.0, 1.0]);
        let first = 2 * RECORD / WORD + 1;
        let last = first + data.len() - 1;
        let summary = 1024;
        for (i, x) in [0.0, 0.0, 1.0, 0.0, 200.0].iter().enumerate() {
            b[summary + i * 8..summary + i * 8 + 8].copy_from_slice(&f64::to_le_bytes(*x));
        }
        for (i, x) in [target, center, J2000_FRAME, 2, first as i32, last as i32].iter().enumerate() {
            let at = summary + 40 + i * 4;
            b[at..at + 4].copy_from_slice(&x.to_le_bytes());
        }
        for (i, x) in data.iter().enumerate() {
            let at = (first - 1 + i) * WORD;
            b[at..at + 8].copy_from_slice(&x.to_le_bytes());
        }
        b
    }

    #[test]
    fn reads_a_minimal_file() {
        // x = 5 + 2τ, so dx/dt = 2 / 100 km/s.
        let spk = Spk::parse(&tiny(10, 0, [[5.0, 2.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 3.0]])).unwrap();
        let (p, v) = spk.state(10, 0, 150.0).unwrap();
        // τ = 0.5: x = 6, y = 1, z = 3(2·0.25 − 1) = −1.5
        assert!((p - Vec3::new(6.0, 1.0, -1.5)).length() < 1e-12, "{p:?}");
        assert!((v - Vec3::new(0.02, 0.0, 0.06)).length() < 1e-12, "{v:?}");
        assert!(spk.state(10, 0, 250.0).is_none(), "outside the segment");
        assert!(spk.state(11, 0, 150.0).is_none(), "no such body");
    }

    #[test]
    fn refuses_bad_files() {
        let good = tiny(10, 0, [[1.0; 3]; 3]);
        assert!(matches!(Spk::parse(&good[..100]), Err(SpkError::NotSpk)));
        let mut big_endian = good.clone();
        big_endian[88..96].copy_from_slice(b"BIG-IEEE");
        assert!(matches!(Spk::parse(&big_endian), Err(SpkError::ByteOrder(_))));
        let mut looping = good.clone();
        looping[1024..1032].copy_from_slice(&2.0f64.to_le_bytes()); // NEXT points back to itself
        assert!(matches!(Spk::parse(&looping), Err(SpkError::SummaryLoop)));
        let mut wrong_count = good.clone();
        let tail = (2 * RECORD / WORD + 11 + 3) * WORD;
        wrong_count[tail..tail + 8].copy_from_slice(&2.0f64.to_le_bytes()); // 2 records claimed
        assert!(matches!(Spk::parse(&wrong_count), Err(SpkError::Segment { .. })));
        let mut outside = good.clone();
        outside[1024 + 40 + 20..1024 + 40 + 24].copy_from_slice(&i32::MAX.to_le_bytes());
        assert!(matches!(Spk::parse(&outside), Err(SpkError::Segment { .. })));
    }
}
