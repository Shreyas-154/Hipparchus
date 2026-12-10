// Copyright (C) 2026 Shreyas 
// SPDX-License-Identifier: GPL-3.0-or-later

//! Julian dates, calendars and time scales.
//!
//! The app's clock runs in UTC. [`TimeScales`] turns it into TT (for
//! precession and orbits), TDB and UT1 (for the Earth's rotation), using
//! the IERS leap seconds and daily UT1 − UTC where they exist and a model
//! of ΔT = TT − UT1 elsewhere. For dates centuries away ΔT is uncertain by
//! minutes to hours, which turns the sky by that much.
//!
//! Calendar dates are Gregorian from 1582-10-15 and Julian before, as in
//! Meeus, *Astronomical Algorithms*, ch. 7. Years use astronomical
//! numbering (year 0 is 1 BC). Conversions are valid for JD ≥ 0
//! (−4712-01-01).

use std::time::{SystemTime, UNIX_EPOCH};

/// Julian date of J2000.0 (2000-01-01 12:00 TT).
pub const J2000: f64 = 2_451_545.0;
/// Julian date of the Unix epoch, 1970-01-01 00:00 UTC.
pub const UNIX_EPOCH_JD: f64 = 2_440_587.5;
pub const DAYS_PER_JULIAN_YEAR: f64 = 365.25;
pub const DAYS_PER_JULIAN_CENTURY: f64 = 36_525.0;
pub const SECONDS_PER_DAY: f64 = 86_400.0;
/// First Julian date of the Gregorian calendar (1582-10-15 00:00).
const GREGORIAN_START_JD: f64 = 2_299_160.5;

/// The current UTC time as a Julian date.
pub fn now_jd() -> f64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    jd_from_unix_seconds(since.as_secs_f64())
}

pub fn jd_from_unix_seconds(s: f64) -> f64 {
    UNIX_EPOCH_JD + s / SECONDS_PER_DAY
}

/// Julian centuries since J2000.0.
pub fn centuries_since_j2000(jd: f64) -> f64 {
    (jd - J2000) / DAYS_PER_JULIAN_CENTURY
}

/// Julian years since J2000.0.
pub fn years_since_j2000(jd: f64) -> f64 {
    (jd - J2000) / DAYS_PER_JULIAN_YEAR
}

/// A calendar date and time of day.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DateTime {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: f64,
}

impl DateTime {
    pub fn to_jd(&self) -> f64 {
        let day = self.day as f64 + (self.hour as f64 + (self.minute as f64 + self.second / 60.0) / 60.0) / 24.0;
        jd_from_calendar(self.year, self.month, day)
    }

    /// Calendar date of a Julian date, rounded to the whole second.
    pub fn from_jd(jd: f64) -> Self {
        // Round to the second first so 23:59:59.9 never prints as :60.
        let shifted = jd + 0.5;
        let mut z = shifted.floor();
        let mut secs = ((shifted - z) * SECONDS_PER_DAY).round() as i64;
        if secs >= SECONDS_PER_DAY as i64 {
            z += 1.0;
            secs -= SECONDS_PER_DAY as i64;
        }
        let a = if z < GREGORIAN_START_JD + 0.5 {
            z
        } else {
            let alpha = ((z - 1_867_216.25) / 36_524.25).floor();
            z + 1.0 + alpha - (alpha / 4.0).floor()
        };
        let b = a + 1524.0;
        let c = ((b - 122.1) / 365.25).floor();
        let d = (365.25 * c).floor();
        let e = ((b - d) / 30.6001).floor();
        let day = (b - d - (30.6001 * e).floor()) as u32;
        let month = if e < 14.0 { e - 1.0 } else { e - 13.0 } as u32;
        let year = if month > 2 { c - 4716.0 } else { c - 4715.0 } as i64;
        Self {
            year,
            month,
            day,
            hour: (secs / 3600) as u32,
            minute: (secs / 60 % 60) as u32,
            second: (secs % 60) as f64,
        }
    }

    /// Parses `YYYY-MM-DD`, optionally followed by `T` or a space and
    /// `HH:MM`, `HH:MM:SS` or `HH:MM:SS.fff`, optionally ending in `Z`.
    /// The time is always read as UTC. A leading `-` gives a negative year.
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim().trim_end_matches(['Z', 'z']);
        let (neg, s) = match s.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, s.strip_prefix('+').unwrap_or(s)),
        };
        let (date, time) = match s.find(['T', 't', ' ']) {
            Some(i) => (&s[..i], Some(s[i + 1..].trim())),
            None => (s, None),
        };
        let mut d = date.split('-');
        let year: i64 = d.next()?.parse().ok()?;
        let month: u32 = d.next()?.parse().ok()?;
        let day: u32 = d.next()?.parse().ok()?;
        if d.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return None;
        }
        let (mut hour, mut minute, mut second) = (0, 0, 0.0);
        if let Some(t) = time.filter(|t| !t.is_empty()) {
            let mut p = t.split(':');
            hour = p.next()?.parse().ok()?;
            minute = p.next()?.parse().ok()?;
            if let Some(sec) = p.next() {
                second = sec.parse().ok()?;
            }
            if p.next().is_some() || hour > 23 || minute > 59 || !(0.0..60.0).contains(&second) {
                return None;
            }
        }
        Some(Self { year: if neg { -year } else { year }, month, day, hour, minute, second })
    }
}

impl std::fmt::Display for DateTime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if (0..=9999).contains(&self.year) {
            write!(f, "{:04}", self.year)?;
        } else {
            write!(f, "{:+05}", self.year)?;
        }
        write!(f, "-{:02}-{:02} {:02}:{:02}:{:02}", self.month, self.day, self.hour, self.minute, self.second as u32)
    }
}

/// MJD = JD − 2400000.5.
pub const MJD_ZERO: f64 = 2_400_000.5;
/// TT − TAI, exact by definition.
pub const TT_MINUS_TAI: f64 = 32.184;

/// One day of IERS Earth orientation data, at 0h UTC.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EopDay {
    pub mjd: f64,
    /// Polar motion, arcseconds.
    pub xp: f64,
    pub yp: f64,
    /// UT1 − UTC, seconds.
    pub dut1: f64,
    /// True for IERS predictions rather than measurements.
    pub predicted: bool,
}

/// Leap seconds and daily Earth orientation from the IERS. Empty when the
/// data file is missing; times then come from the Delta T model.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EarthOrientation {
    /// (MJD from which it applies, TAI − UTC in seconds), ascending.
    pub leap_seconds: Vec<(f64, f64)>,
    /// Consecutive days, ascending.
    pub days: Vec<EopDay>,
}

/// Earth orientation interpolated to one instant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EopValues {
    pub xp: f64,
    pub yp: f64,
    pub dut1: f64,
    pub predicted: bool,
}

impl EarthOrientation {
    /// TAI − UTC in seconds, or None before 1972 (or with no table).
    pub fn tai_minus_utc(&self, jd_utc: f64) -> Option<f64> {
        let mjd = jd_utc - MJD_ZERO;
        self.leap_seconds.iter().rev().find(|&&(from, _)| mjd >= from).map(|&(_, s)| s)
    }

    /// Daily values interpolated linearly, or None outside the table.
    pub fn at(&self, jd_utc: f64) -> Option<EopValues> {
        let mjd = jd_utc - MJD_ZERO;
        let (first, last) = (self.days.first()?, self.days.last()?);
        if !(first.mjd..=last.mjd).contains(&mjd) {
            return None;
        }
        let i = ((mjd - first.mjd).floor() as usize).min(self.days.len() - 1);
        let a = self.days.get(i)?;
        let Some(b) = self.days.get(i + 1) else {
            return Some(EopValues { xp: a.xp, yp: a.yp, dut1: a.dut1, predicted: a.predicted });
        };
        let f = mjd - a.mjd;
        // UT1 − UTC jumps by a whole second at a leap second. The jump
        // happens at 0h UTC of day b, so the whole interval is on a's side.
        let mut b_dut1 = b.dut1;
        if b_dut1 - a.dut1 > 0.5 {
            b_dut1 -= 1.0;
        } else if a.dut1 - b_dut1 > 0.5 {
            b_dut1 += 1.0;
        }
        Some(EopValues {
            xp: a.xp + f * (b.xp - a.xp),
            yp: a.yp + f * (b.yp - a.yp),
            dut1: a.dut1 + f * (b_dut1 - a.dut1),
            predicted: a.predicted || b.predicted,
        })
    }

    /// TT − UT1 in seconds at the first and last day, where the measured
    /// series meets the Delta T model.
    fn delta_t_edges(&self) -> Option<((f64, f64), (f64, f64))> {
        let edge = |d: &EopDay| {
            let jd = d.mjd + MJD_ZERO;
            self.tai_minus_utc(jd).map(|l| (julian_year(jd), l + TT_MINUS_TAI - d.dut1))
        };
        Some((edge(self.days.first()?)?, edge(self.days.last()?)?))
    }
}

/// Where Earth's rotation angle came from for a given instant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RotationSource {
    /// IERS measurements: positions good to the arcsecond.
    Measured,
    /// IERS predictions (up to about a year ahead): good to a few arcseconds.
    Predicted,
    /// The Delta T model: uncertain by seconds to hours of rotation,
    /// depending on how far the date is from today.
    Model,
}

/// One instant on the time scales Hipparchus uses, all as Julian dates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeScales {
    pub utc: f64,
    pub tt: f64,
    pub ut1: f64,
    pub tdb: f64,
    /// TT − UT1, seconds.
    pub delta_t: f64,
    /// Polar motion, radians (zero outside the IERS table).
    pub xp: f64,
    pub yp: f64,
    pub source: RotationSource,
}

impl TimeScales {
    /// From a UTC Julian date. Before 1972, when UTC did not exist in its
    /// present form, the given time is taken as UT1 (civil time then
    /// followed the Earth's rotation).
    pub fn from_utc(jd_utc: f64, eop: &EarthOrientation) -> Self {
        let leap = eop.tai_minus_utc(jd_utc);
        let (tt, ut1, xp, yp, source) = match (leap, eop.at(jd_utc)) {
            (Some(l), Some(v)) => {
                let source = if v.predicted { RotationSource::Predicted } else { RotationSource::Measured };
                let arcsec = std::f64::consts::PI / 648_000.0;
                (
                    jd_utc + (l + TT_MINUS_TAI) / SECONDS_PER_DAY,
                    jd_utc + v.dut1 / SECONDS_PER_DAY,
                    v.xp * arcsec,
                    v.yp * arcsec,
                    source,
                )
            }
            (Some(l), None) => {
                // After 1972 but beyond the daily table: no further leap
                // seconds are assumed, and UT1 follows the model.
                let tt = jd_utc + (l + TT_MINUS_TAI) / SECONDS_PER_DAY;
                (tt, tt - delta_t_blended(julian_year(tt), eop) / SECONDS_PER_DAY, 0.0, 0.0, RotationSource::Model)
            }
            (None, _) => {
                let ut1 = jd_utc;
                (ut1 + delta_t_blended(julian_year(ut1), eop) / SECONDS_PER_DAY, ut1, 0.0, 0.0, RotationSource::Model)
            }
        };
        Self {
            utc: jd_utc,
            tt,
            ut1,
            tdb: tt + tdb_minus_tt(tt) / SECONDS_PER_DAY,
            delta_t: (tt - ut1) * SECONDS_PER_DAY,
            xp,
            yp,
            source,
        }
    }
}

/// Julian year (2000.0 at J2000) of a Julian date.
pub fn julian_year(jd: f64) -> f64 {
    2000.0 + years_since_j2000(jd)
}

/// TDB − TT in seconds: the main periodic terms, good to about 30 µs.
pub fn tdb_minus_tt(jd_tt: f64) -> f64 {
    let g = (357.53 + 0.985_600_28 * (jd_tt - J2000)).to_radians();
    0.001_657 * g.sin() + 0.000_014 * (2.0 * g).sin()
}

/// Delta T (TT − UT1) in seconds from the polynomials of Espenak and Meeus
/// (2006), which follow Morrison and Stephenson (2004). Uncertain by
/// minutes in the Middle Ages and hours in antiquity; used only outside
/// the IERS data.
pub fn delta_t_model(year: f64) -> f64 {
    let y = year;
    let parabola = |y: f64| {
        let u = (y - 1820.0) / 100.0;
        -20.0 + 32.0 * u * u
    };
    let poly = |t: f64, c: &[f64]| c.iter().rev().fold(0.0, |acc, &k| acc * t + k);
    let early =
        |y: f64| poly(y / 100.0, &[10583.6, -1014.41, 33.78311, -5.952053, -0.1798452, 0.022174192, 0.0090316521]);
    let medieval = |y: f64| {
        poly((y - 1000.0) / 100.0, &[1574.2, -556.01, 71.23472, 0.319781, -0.8503463, -0.005050998, 0.0083572073])
    };
    match y {
        y if y < -500.0 => parabola(y),
        y if y < 500.0 => early(y),
        // The two published pieces disagree by about four minutes at 500,
        // well inside the uncertainty of that era; blend instead of jumping.
        y if y < 600.0 => {
            let w = (y - 500.0) / 100.0;
            early(y) * (1.0 - w) + medieval(y) * w
        }
        y if y < 1600.0 => medieval(y),
        y if y < 1700.0 => {
            let t = y - 1600.0;
            120.0 - 0.9808 * t - 0.01532 * t * t + t * t * t / 7129.0
        }
        y if y < 1800.0 => {
            let t = y - 1700.0;
            8.83 + 0.1603 * t - 0.0059285 * t * t + 0.00013336 * t * t * t - t.powi(4) / 1_174_000.0
        }
        y if y < 1860.0 => poly(
            y - 1800.0,
            &[13.72, -0.332447, 0.0068612, 0.0041116, -0.00037436, 0.0000121272, -0.0000001699, 0.000000000875],
        ),
        y if y < 1900.0 => {
            let t = y - 1860.0;
            poly(t, &[7.62, 0.5737, -0.251754, 0.01680668, -0.0004473624]) + t.powi(5) / 233_174.0
        }
        y if y < 1920.0 => poly(y - 1900.0, &[-2.79, 1.494119, -0.0598939, 0.0061966, -0.000197]),
        y if y < 1941.0 => poly(y - 1920.0, &[21.20, 0.84493, -0.076100, 0.0020936]),
        y if y < 1961.0 => {
            let t = y - 1950.0;
            29.07 + 0.407 * t - t * t / 233.0 + t * t * t / 2547.0
        }
        y if y < 1986.0 => {
            let t = y - 1975.0;
            45.45 + 1.067 * t - t * t / 260.0 - t * t * t / 718.0
        }
        y if y < 2005.0 => poly(y - 2000.0, &[63.86, 0.3345, -0.060374, 0.0017275, 0.000651814, 0.00002373599]),
        y if y < 2050.0 => poly(y - 2000.0, &[62.92, 0.32217, 0.005589]),
        y if y < 2150.0 => parabola(y) - 0.5628 * (2150.0 - y),
        y => parabola(y),
    }
}

/// The model, shifted to meet the IERS series at whichever end is nearer;
/// the shift fades out over a century so far dates follow the model.
fn delta_t_blended(year: f64, eop: &EarthOrientation) -> f64 {
    let model = delta_t_model(year);
    let Some(((y0, dt0), (y1, dt1))) = eop.delta_t_edges() else { return model };
    let (edge_year, edge_dt) = if year < y0 { (y0, dt0) } else { (y1, dt1) };
    let w = (1.0 - (year - edge_year).abs() / 100.0).clamp(0.0, 1.0);
    model + (edge_dt - delta_t_model(edge_year)) * w
}

/// Julian date of a calendar date; `day` may carry a fraction of a day.
pub fn jd_from_calendar(year: i64, month: u32, day: f64) -> f64 {
    let (mut y, mut m) = (year as f64, month as f64);
    if m <= 2.0 {
        y -= 1.0;
        m += 12.0;
    }
    let gregorian = (year, month, day) >= (1582, 10, 15.0);
    let b = if gregorian {
        let a = (y / 100.0).floor();
        2.0 - a + (a / 4.0).floor()
    } else {
        0.0
    };
    (365.25 * (y + 4716.0)).floor() + (30.6001 * (m + 1.0)).floor() + day + b - 1524.5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meeus_examples() {
        // Meeus, Astronomical Algorithms, examples 7.a and 7.b and table 7.a.
        let cases = [
            ((1957, 10, 4.81), 2_436_116.31),
            ((333, 1, 27.5), 1_842_713.0),
            ((2000, 1, 1.5), J2000),
            ((1600, 12, 31.0), 2_305_812.5),
            ((-1000, 2, 29.0), 1_355_866.5),
            ((-4712, 1, 1.5), 0.0),
        ];
        for ((y, m, d), want) in cases {
            let got = jd_from_calendar(y, m, d);
            assert!((got - want).abs() < 1e-6, "{y}-{m}-{d}: {got} != {want}");
        }
        // The Gregorian reform: Thursday 4 October 1582 was followed by Friday 15 October.
        assert_eq!(jd_from_calendar(1582, 10, 15.0) - jd_from_calendar(1582, 10, 4.0), 1.0);
    }

    #[test]
    fn calendar_round_trip() {
        for jd in [0.0, 1_355_866.5, 2_299_159.5, 2_299_160.5, 2_436_116.31, J2000, 2_461_383.2] {
            let back = DateTime::from_jd(jd).to_jd();
            assert!((back - jd).abs() < 1.0 / SECONDS_PER_DAY, "{jd} -> {back}");
        }
        let d = DateTime::from_jd(2_436_116.31);
        assert_eq!((d.year, d.month, d.day, d.hour, d.minute), (1957, 10, 4, 19, 26));
    }

    #[test]
    fn rounding_never_gives_sixty_seconds() {
        let d = DateTime::from_jd(jd_from_calendar(2026, 12, 31.0) + 0.999_999_9);
        assert_eq!(d.to_string(), "2027-01-01 00:00:00");
    }

    #[test]
    fn unix_epoch() {
        assert_eq!(DateTime::from_jd(jd_from_unix_seconds(0.0)).to_string(), "1970-01-01 00:00:00");
    }

    #[test]
    fn parsing() {
        let d = DateTime::parse("2026-12-08T07:30:15Z").unwrap();
        assert_eq!(d.to_string(), "2026-12-08 07:30:15");
        assert_eq!(DateTime::parse("1987-04-10 19:21").unwrap().minute, 21);
        assert_eq!(DateTime::parse("-0500-03-01").unwrap().to_string(), "-0500-03-01 00:00:00");
        assert!(DateTime::parse("2026-13-01").is_none());
        assert!(DateTime::parse("2026-12-08T24:00").is_none());
        assert!(DateTime::parse("yesterday").is_none());
    }

    #[test]
    fn delta_t_matches_published_values() {
        // Espenak and Meeus' table, from Morrison and Stephenson (2004).
        for (year, want, tol) in [
            (-500.0, 17190.0, 20.0),
            (0.0, 10580.0, 10.0),
            (1000.0, 1570.0, 10.0),
            (1500.0, 200.0, 5.0),
            (1700.0, 9.0, 1.0),
            (1800.0, 13.7, 0.5),
            (1900.0, -2.8, 0.5),
            (1950.0, 29.1, 0.5),
            (2000.0, 63.8, 0.5),
        ] {
            let got = delta_t_model(year);
            assert!((got - want).abs() <= tol, "{year}: {got} vs {want}");
        }
    }

    #[test]
    fn delta_t_has_no_jumps() {
        // Each piece of the model meets the next within a second.
        for boundary in [
            -500.0, 500.0, 600.0, 1600.0, 1700.0, 1800.0, 1860.0, 1900.0, 1920.0, 1941.0, 1961.0, 1986.0, 2005.0,
            2050.0, 2150.0,
        ] {
            let (before, after) = (delta_t_model(boundary - 1e-9), delta_t_model(boundary));
            assert!((after - before).abs() < 1.0, "step at {boundary}: {before} -> {after}");
        }
        // And year to year it changes no faster than the Earth really did:
        // up to about 17 s a year in antiquity, under 2 s a year since 1600.
        let mut prev = delta_t_model(-500.0);
        for y in -499..=2150 {
            let next = delta_t_model(f64::from(y));
            let limit = if y < 1600 { 20.0 } else { 3.0 };
            assert!((next - prev).abs() < limit, "{y}: {prev} -> {next}");
            prev = next;
        }
    }

    fn sample_eop() -> EarthOrientation {
        EarthOrientation {
            leap_seconds: vec![(41317.0, 10.0), (57754.0, 37.0)],
            days: vec![
                EopDay { mjd: 57752.0, xp: 0.10, yp: 0.30, dut1: -0.40, predicted: false },
                EopDay { mjd: 57753.0, xp: 0.11, yp: 0.31, dut1: -0.41, predicted: false },
                // The leap second at the end of 2016-12-31 (MJD 57753).
                EopDay { mjd: 57754.0, xp: 0.12, yp: 0.32, dut1: 0.59, predicted: true },
            ],
        }
    }

    #[test]
    fn eop_interpolates_across_a_leap_second() {
        let eop = sample_eop();
        let v = eop.at(57753.5 + MJD_ZERO).unwrap();
        // UT1 − UTC stays continuous across the leap: −0.41 s on both sides.
        assert!((v.xp - 0.115).abs() < 1e-12 && (v.dut1 + 0.41).abs() < 1e-12, "{v:?}");
        assert!(v.predicted);
        assert_eq!(eop.tai_minus_utc(57753.9 + MJD_ZERO), Some(10.0));
        assert_eq!(eop.tai_minus_utc(57754.0 + MJD_ZERO), Some(37.0));
        assert!(eop.at(57751.0 + MJD_ZERO).is_none());
    }

    #[test]
    fn time_scales() {
        let eop = sample_eop();
        let t = TimeScales::from_utc(57752.0 + MJD_ZERO, &eop);
        assert!(((t.tt - t.utc) * SECONDS_PER_DAY - (10.0 + TT_MINUS_TAI)).abs() < 1e-4);
        assert!(((t.ut1 - t.utc) * SECONDS_PER_DAY + 0.40).abs() < 1e-4);
        assert_eq!(t.source, RotationSource::Measured);
        // Beyond the table: still after 1972, so TT follows the last leap
        // second, and UT1 the model, joined to the table's last value.
        let later = TimeScales::from_utc(57754.0 + 30.0 + MJD_ZERO, &eop);
        assert_eq!(later.source, RotationSource::Model);
        assert!((later.delta_t - (37.0 + TT_MINUS_TAI - 0.59)).abs() < 0.5, "{}", later.delta_t);
        // Before 1972 the given time is UT1.
        let old = TimeScales::from_utc(jd_from_calendar(1900, 1, 1.0), &EarthOrientation::default());
        assert_eq!(old.ut1, old.utc);
        assert!((old.delta_t - delta_t_model(1900.0)).abs() < 0.01);
        assert!((old.tdb - old.tt).abs() * SECONDS_PER_DAY < 0.002);
    }
}
