// Copyright (C) 2026 Shreyas 
// SPDX-License-Identifier: GPL-3.0-or-later

//! Julian dates and calendar conversion.
//!
//! Hipparchus keeps one time scale: UTC as a Julian date. UT1 (for Earth
//! rotation) and TT (for precession) are taken equal to it. The resulting
//! errors are under a second of sidereal time and a few milliarcseconds of
//! precession for present-day dates; for dates centuries away, ΔT reaches
//! minutes to hours and shifts the sky's rotation by that much.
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
}
