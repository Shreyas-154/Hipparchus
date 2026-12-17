// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Times, dates, angles, coordinates and units, written as the profile
//! asks (DESIGN.md section 9), and the time zone that local times use.

use crate::settings::{AngleStyle, ClockStyle, CoordinateStyle, DateStyle, Formats, SYSTEM_ZONE, Units};
use sky_core::time::DateTime;

/// True if the time zone database knows `name` ("Europe/London").
pub fn zone_exists(name: &str) -> bool {
    !name.is_empty() && jiff::tz::TimeZone::get(name).is_ok()
}

/// Every time zone name the database knows, sorted.
pub fn zone_names() -> Vec<String> {
    let mut names: Vec<String> = jiff::tz::db().available().map(|n| n.as_str().to_string()).collect();
    names.sort();
    names
}

/// Julian date of the Unix epoch, 1970-01-01 00:00 UTC.
const UNIX_EPOCH_JD: f64 = 2_440_587.5;

/// The time zone local times are shown in.
#[derive(Clone, Debug)]
pub struct Zone {
    tz: jiff::tz::TimeZone,
    /// What the user chose: "system" or a zone name.
    pub setting: String,
}

impl Zone {
    /// The zone a setting names. "system", an unknown name or a computer
    /// with no zone set all fall back sensibly: the system zone, then UTC.
    pub fn from_setting(setting: &str) -> Self {
        let tz = if setting == SYSTEM_ZONE {
            jiff::tz::TimeZone::try_system().unwrap_or(jiff::tz::TimeZone::UTC)
        } else {
            jiff::tz::TimeZone::get(setting)
                .or_else(|_| jiff::tz::TimeZone::try_system())
                .unwrap_or(jiff::tz::TimeZone::UTC)
        };
        Self { tz, setting: setting.to_string() }
    }

    pub fn utc() -> Self {
        Self { tz: jiff::tz::TimeZone::UTC, setting: "UTC".into() }
    }

    /// The zone's name ("Asia/Tokyo"), if it has one.
    pub fn name(&self) -> Option<&str> {
        self.tz.iana_name()
    }

    /// Offset from UTC in seconds, and the abbreviation ("BST"), at a
    /// Julian date in UTC. Outside the years the database can handle, the
    /// nearest year's rules are used.
    pub fn at(&self, jd_utc: f64) -> (i32, String) {
        let seconds = ((jd_utc - UNIX_EPOCH_JD) * 86_400.0).round();
        let (lo, hi) = (jiff::Timestamp::MIN.as_second(), jiff::Timestamp::MAX.as_second());
        let seconds = if seconds.is_finite() { (seconds as i64).clamp(lo, hi) } else { 0 };
        let ts = jiff::Timestamp::from_second(seconds).unwrap_or(jiff::Timestamp::UNIX_EPOCH);
        let info = self.tz.to_offset_info(ts);
        (info.offset().seconds(), info.abbreviation().to_string())
    }

    /// The local date and time at a Julian date in UTC. Dates before
    /// 1582-10-15 are in the Julian calendar, as everywhere in Hipparchus.
    pub fn local(&self, jd_utc: f64) -> LocalTime {
        let (offset, abbreviation) = self.at(jd_utc);
        LocalTime { time: DateTime::from_jd(jd_utc + f64::from(offset) / 86_400.0), offset, abbreviation }
    }

    /// The Julian date in UTC of a local date and time, the inverse of
    /// `local`. A time the clocks skip when they go forward is read with
    /// the offset from before the change; a time they pass twice when they
    /// go back, as its first passing.
    pub fn utc_of(&self, local: &DateTime) -> f64 {
        let wall = local.to_jd();
        let before = wall - f64::from(self.at(wall - 1.0).0) / 86_400.0;
        let after = wall - f64::from(self.at(wall + 1.0).0) / 86_400.0;
        // Each guess is right if the offset at it gives back the wall time.
        let fits = |utc: f64| (utc + f64::from(self.at(utc).0) / 86_400.0 - wall).abs() < 0.5 / 86_400.0;
        match (fits(before), fits(after)) {
            (true, true) => before.min(after),
            (true, false) => before,
            (false, true) => after,
            (false, false) => before,
        }
    }
}

/// A moment on the local clock.
#[derive(Clone, Debug)]
pub struct LocalTime {
    pub time: DateTime,
    /// Seconds ahead of UTC.
    pub offset: i32,
    pub abbreviation: String,
}

impl LocalTime {
    /// "UTC+5:30", for zones whose abbreviation is only a number.
    pub fn offset_text(&self) -> String {
        let sign = if self.offset < 0 { "−" } else { "+" };
        let m = self.offset.unsigned_abs() / 60;
        if m.is_multiple_of(60) { format!("UTC{sign}{}", m / 60) } else { format!("UTC{sign}{}:{:02}", m / 60, m % 60) }
    }

    /// The zone's abbreviation where it has a real one ("GMT", "EST"),
    /// else the offset ("UTC+5:30").
    pub fn zone_text(&self) -> String {
        let a = &self.abbreviation;
        if a.is_empty() || a.starts_with(['+', '-']) { self.offset_text() } else { a.clone() }
    }
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

fn month(m: u32) -> &'static str {
    MONTHS.get((m.max(1) - 1) as usize).copied().unwrap_or("?")
}

/// Years as people write them: 1 BC for astronomical year 0.
fn year(y: i64) -> String {
    if y > 0 { y.to_string() } else { format!("{} BC", 1 - y) }
}

/// 384400 → "384,400".
pub fn thousands(n: u64) -> String {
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

/// Splits a non-negative angle into whole units, minutes and seconds
/// (with `tenths` decimal places on the seconds), carrying so that 60
/// never appears.
fn sexagesimal(value: f64, tenths: u32) -> (u64, u64, f64) {
    let scale = 10f64.powi(tenths as i32);
    let total = (value.abs() * 3600.0 * scale).round();
    let per_unit = 3600.0 * scale;
    let units = (total / per_unit).floor();
    let rest = total - units * per_unit;
    let minutes = (rest / (60.0 * scale)).floor();
    let seconds = (rest - minutes * 60.0 * scale) / scale;
    (units as u64, minutes as u64, seconds)
}

impl Formats {
    /// "22:30" or "10:30 pm", with seconds if asked.
    pub fn time(&self, t: &DateTime, seconds: bool) -> String {
        let s = t.second.floor() as u32;
        match self.clock {
            ClockStyle::H24 if seconds => format!("{:02}:{:02}:{:02}", t.hour, t.minute, s),
            ClockStyle::H24 => format!("{:02}:{:02}", t.hour, t.minute),
            ClockStyle::H12 => {
                let h = match t.hour % 12 {
                    0 => 12,
                    h => h,
                };
                let half = if t.hour < 12 { "am" } else { "pm" };
                if seconds {
                    format!("{h}:{:02}:{s:02} {half}", t.minute)
                } else {
                    format!("{h}:{:02} {half}", t.minute)
                }
            }
        }
    }

    /// "8 Dec 2026", "Dec 8, 2026" or "2026-12-08".
    pub fn date(&self, t: &DateTime) -> String {
        match self.date {
            DateStyle::DayMonth => format!("{} {} {}", t.day, month(t.month), year(t.year)),
            DateStyle::MonthDay => format!("{} {}, {}", month(t.month), t.day, year(t.year)),
            DateStyle::Iso if (0..=9999).contains(&t.year) => format!("{:04}-{:02}-{:02}", t.year, t.month, t.day),
            DateStyle::Iso => format!("{:+05}-{:02}-{:02}", t.year, t.month, t.day),
        }
    }

    /// An angle in degrees: "46.6°", or "46° 36′" (with seconds when
    /// `decimals` is 2 or more).
    pub fn angle(&self, degrees: f64, decimals: usize) -> String {
        let sign = if degrees < 0.0 && degrees.abs() >= 0.5 * 10f64.powi(-(decimals as i32)) { "−" } else { "" };
        format!("{sign}{}", self.unsigned_angle(degrees.abs(), decimals))
    }

    fn unsigned_angle(&self, degrees: f64, decimals: usize) -> String {
        match self.angles {
            AngleStyle::Decimal => format!("{:.*}°", decimals, degrees),
            AngleStyle::Dms if decimals < 2 => {
                let minutes = (degrees * 60.0).round() as u64;
                format!("{}° {:02}′", minutes / 60, minutes % 60)
            }
            AngleStyle::Dms => {
                let (d, m, s) = sexagesimal(degrees, 0);
                format!("{d}° {m:02}′ {:02}″", s as u64)
            }
        }
    }

    /// A position to about a kilometre, for telling places apart:
    /// "19.07° N, 72.88° E" or "19° 04′ N, 72° 53′ E".
    pub fn rough_position(&self, latitude: f64, longitude: f64) -> String {
        let digits = match self.angles {
            AngleStyle::Decimal => 2,
            AngleStyle::Dms => 1,
        };
        let ns = if latitude < 0.0 { "S" } else { "N" };
        let ew = if longitude < 0.0 { "W" } else { "E" };
        format!(
            "{} {ns}, {} {ew}",
            self.unsigned_angle(latitude.abs(), digits),
            self.unsigned_angle(longitude.abs(), digits)
        )
    }

    /// "51.4769° N" or "51° 28′ 37″ N".
    pub fn latitude(&self, degrees: f64) -> String {
        let hemisphere = if degrees < 0.0 { "S" } else { "N" };
        format!("{} {hemisphere}", self.unsigned_angle(degrees.abs(), 4))
    }

    /// "0.0005° W" or "0° 00′ 02″ W".
    pub fn longitude(&self, degrees: f64) -> String {
        let hemisphere = if degrees < 0.0 { "W" } else { "E" };
        format!("{} {hemisphere}", self.unsigned_angle(degrees.abs(), 4))
    }

    /// Right ascension, from radians: "05h 55m 10.3s" or "88.793°".
    pub fn ra(&self, ra: f64) -> String {
        let degrees = ra.to_degrees().rem_euclid(360.0);
        match self.coordinates {
            CoordinateStyle::Sexagesimal => {
                // Whole tenths of a second, so rounding never shows 60.
                let tenths = (degrees / 15.0 * 36_000.0).round().rem_euclid(864_000.0) as u32;
                format!("{:02}h {:02}m {:02}.{}s", tenths / 36_000, tenths / 600 % 60, tenths / 10 % 60, tenths % 10)
            }
            CoordinateStyle::Decimal => format!("{:.3}°", (degrees * 1000.0).round().rem_euclid(360_000.0) / 1000.0),
        }
    }

    /// Declination, from radians: "+07° 24′ 25″" or "+7.407°".
    pub fn dec(&self, dec: f64) -> String {
        let degrees = dec.to_degrees();
        match self.coordinates {
            CoordinateStyle::Sexagesimal => {
                let arcsec = (degrees.abs() * 3600.0).round() as u64;
                let sign = if degrees < 0.0 && arcsec > 0 { "−" } else { "+" };
                format!("{sign}{:02}° {:02}′ {:02}″", arcsec / 3600, arcsec / 60 % 60, arcsec % 60)
            }
            CoordinateStyle::Decimal => {
                let thousandths = (degrees.abs() * 1000.0).round();
                let sign = if degrees < 0.0 && thousandths > 0.0 { "−" } else { "+" };
                format!("{sign}{:.3}°", thousandths / 1000.0)
            }
        }
    }

    /// A height from metres: "46 m" or "151 ft".
    pub fn height(&self, metres: f64) -> String {
        match self.units {
            Units::Metric => format!("{} m", signed_thousands(metres.round())),
            Units::Imperial => format!("{} ft", signed_thousands((metres / 0.3048).round())),
        }
    }

    /// A distance from kilometres: "384,400 km" or "238,855 mi".
    pub fn distance_km(&self, km: f64) -> String {
        match self.units {
            Units::Metric => format!("{} km", signed_thousands(km.round())),
            Units::Imperial => format!("{} mi", signed_thousands((km / 1.609_344).round())),
        }
    }
}

fn signed_thousands(x: f64) -> String {
    let sign = if x < 0.0 { "−" } else { "" };
    format!("{sign}{}", thousands(x.abs() as u64))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(year: i64, month: u32, day: u32, hour: u32, minute: u32, second: f64) -> DateTime {
        DateTime { year, month, day, hour, minute, second }
    }

    #[test]
    fn times_and_dates() {
        let mut f = Formats::default();
        let t = at(2026, 12, 8, 22, 30, 15.7);
        assert_eq!(f.time(&t, false), "22:30");
        assert_eq!(f.time(&t, true), "22:30:15");
        assert_eq!(f.date(&t), "8 Dec 2026");
        f.clock = ClockStyle::H12;
        assert_eq!(f.time(&t, false), "10:30 pm");
        assert_eq!(f.time(&at(2026, 1, 1, 0, 5, 0.0), false), "12:05 am");
        assert_eq!(f.time(&at(2026, 1, 1, 12, 0, 0.0), true), "12:00:00 pm");
        f.date = DateStyle::MonthDay;
        assert_eq!(f.date(&t), "Dec 8, 2026");
        f.date = DateStyle::Iso;
        assert_eq!(f.date(&t), "2026-12-08");
        assert_eq!(f.date(&at(-43, 3, 15, 0, 0, 0.0)), "-0043-03-15");
        f.date = DateStyle::DayMonth;
        assert_eq!(f.date(&at(-43, 3, 15, 0, 0, 0.0)), "15 Mar 44 BC");
    }

    #[test]
    fn angles() {
        let mut f = Formats::default();
        assert_eq!(f.angle(46.6, 1), "46.6°");
        assert_eq!(f.angle(-0.04, 1), "0.0°", "no minus on a value that rounds to zero");
        assert_eq!(f.latitude(51.4769), "51.4769° N");
        assert_eq!(f.longitude(-0.0005), "0.0005° W");
        f.angles = AngleStyle::Dms;
        assert_eq!(f.angle(46.6, 1), "46° 36′");
        assert_eq!(f.angle(-12.9999, 1), "−13° 00′");
        assert_eq!(f.angle(46.6, 2), "46° 36′ 00″");
        assert_eq!(f.latitude(-33.8568), "33° 51′ 24″ S");
        assert_eq!(f.angle(59.999_999, 2), "60° 00′ 00″", "seconds carry");
    }

    #[test]
    fn coordinates() {
        let mut f = Formats::default();
        let hms = |h: f64, m: f64, s: f64| (h + m / 60.0 + s / 3600.0) * 15f64.to_radians();
        assert_eq!(f.ra(hms(6.0, 45.0, 8.917)), "06h 45m 08.9s");
        assert_eq!(f.ra(hms(23.0, 59.0, 59.99)), "00h 00m 00.0s");
        assert_eq!(f.dec((-16.716_116f64).to_radians()), "−16° 42′ 58″");
        assert_eq!(f.dec(-1e-9), "+00° 00′ 00″");
        f.coordinates = CoordinateStyle::Decimal;
        assert_eq!(f.ra(88.792_939f64.to_radians()), "88.793°");
        assert_eq!(f.ra(359.9999f64.to_radians()), "0.000°");
        assert_eq!(f.dec(7.407_064f64.to_radians()), "+7.407°");
        assert_eq!(f.dec((-16.7161f64).to_radians()), "−16.716°");
    }

    #[test]
    fn units() {
        let mut f = Formats::default();
        assert_eq!(f.height(46.0), "46 m");
        assert_eq!(f.height(-28.0), "−28 m");
        assert_eq!(f.distance_km(384_400.0), "384,400 km");
        f.units = Units::Imperial;
        assert_eq!(f.height(46.0), "151 ft");
        assert_eq!(f.distance_km(384_400.0), "238,855 mi");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_000), "1,000");
        assert_eq!(thousands(0), "0");
    }

    #[test]
    fn time_zones_follow_their_rules() {
        // 2026-07-01 12:00 UTC: London is on summer time, Kolkata never is.
        let jd = 2_461_223.0;
        let london = Zone::from_setting("Europe/London").local(jd);
        assert_eq!((london.time.hour, london.offset, london.zone_text().as_str()), (13, 3600, "BST"));
        let winter = Zone::from_setting("Europe/London").local(jd - 182.0);
        assert_eq!((winter.time.hour, winter.zone_text().as_str()), (12, "GMT"));
        let kolkata = Zone::from_setting("Asia/Kolkata").local(jd);
        assert_eq!((kolkata.time.hour, kolkata.time.minute, kolkata.offset), (17, 30, 19_800));
        assert_eq!(kolkata.zone_text(), "IST");
        let utc = Zone::utc().local(jd);
        assert_eq!((utc.time.hour, utc.offset_text().as_str()), (12, "UTC+0"));
        // Far outside the database's years, the nearest rules hold.
        assert_eq!(Zone::from_setting("Asia/Kolkata").at(0.0).0, Zone::from_setting("Asia/Kolkata").at(1_000_000.0).0);
        assert!(zone_names().iter().any(|n| n == "America/New_York"));
        assert!(zone_exists("Pacific/Auckland") && !zone_exists("Nowhere/Special") && !zone_exists(""));
    }

    #[test]
    fn local_times_go_back_to_utc() {
        let london = Zone::from_setting("Europe/London");
        let seconds = |a: f64, b: f64| ((a - b) * 86_400.0).abs();
        // Summer and winter, and a zone half an hour off the hour.
        for (zone, jd) in
            [(&london, 2_461_223.0), (&london, 2_461_041.25), (&Zone::from_setting("Asia/Kolkata"), 2_461_223.3)]
        {
            let back = zone.utc_of(&zone.local(jd).time);
            assert!(seconds(back, jd) < 0.01, "{jd}: {back}");
        }
        // 2026-03-29 01:30 does not happen in London (01:00 GMT is 02:00
        // BST): it is read as GMT, and shows as 02:30.
        let skipped = london.utc_of(&at(2026, 3, 29, 1, 30, 0.0));
        assert!(seconds(skipped, at(2026, 3, 29, 1, 30, 0.0).to_jd()) < 0.01);
        assert_eq!(london.local(skipped).time.hour, 2);
        // 2026-10-25 01:30 happens twice: the first, in BST, is chosen.
        let twice = london.utc_of(&at(2026, 10, 25, 1, 30, 0.0));
        assert!(seconds(twice, at(2026, 10, 25, 0, 30, 0.0).to_jd()) < 0.01);
    }

    #[test]
    fn offsets_read_plainly() {
        let t = LocalTime { time: at(2026, 1, 1, 0, 0, 0.0), offset: 19_800, abbreviation: "+0530".into() };
        assert_eq!(t.zone_text(), "UTC+5:30");
        let t = LocalTime { offset: -12_600, abbreviation: String::new(), ..t };
        assert_eq!(t.zone_text(), "UTC−3:30");
    }
}
