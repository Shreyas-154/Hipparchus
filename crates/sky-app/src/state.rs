// Copyright (C) 2026 Shreyas 
// SPDX-License-Identifier: GPL-3.0-or-later

//! The app's state: where the observer is, when it is, what the camera
//! shows, and what is selected. Each frame it is turned into a
//! `sky_render::Scene`.

use crate::settings::Settings;
use anyhow::{Result, bail};
use sky_catalog::{SkyData, Star};
use sky_core::frames::altaz_from_enu;
use sky_core::time::{DateTime, SECONDS_PER_DAY, now_jd};
use sky_core::{Observer, SkyFrame, Vec3};
use sky_render::{Camera, Scene, Toggles};
use std::time::Instant;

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
    /// Index into the catalogue.
    pub selected: Option<usize>,
}

impl ViewState {
    pub fn from_settings(s: &Settings) -> Self {
        Self {
            observer: Observer::from_degrees(s.observer.latitude, s.observer.longitude),
            observer_name: s.observer.name.clone(),
            camera: Camera::from_degrees(s.view.azimuth, s.view.altitude, s.view.fov),
            clock: Clock::real_time(),
            toggles: Toggles {
                ground: s.display.ground,
                altaz_grid: s.display.altaz_grid,
                equatorial_grid: s.display.equatorial_grid,
                figures: s.display.constellations,
            },
            star_brightness: s.display.star_brightness,
            star_saturation: s.display.star_saturation.clamp(0.0, 1.0),
            selected: None,
        }
    }

    pub fn sky_frame(&self) -> SkyFrame {
        SkyFrame::new(self.clock.jd(), &self.observer)
    }

    /// Everything the renderer needs for one frame.
    pub fn scene<'a>(&'a self, data: &'a SkyData, frame: &'a SkyFrame) -> Scene<'a> {
        Scene {
            data,
            frame,
            camera: &self.camera,
            toggles: self.toggles,
            star_brightness: self.star_brightness,
            star_saturation: self.star_saturation,
            selected: self.selected,
        }
    }
}

/// Points the camera at a star (IAU name or HIP number, which also selects
/// it) or a constellation (name or abbreviation). Returns the target's
/// altitude in degrees.
pub fn look_at(view: &mut ViewState, data: &SkyData, query: &str) -> Result<f64> {
    let q = query.trim();
    let frame = view.sky_frame();
    let years = frame.years_since_j2000 + (2000.0 - data.catalog.epoch);
    let stars = &data.catalog.stars;

    let digits = q.strip_prefix("HIP").or_else(|| q.strip_prefix("hip")).unwrap_or(q).trim();
    let star = match digits.parse::<u32>() {
        Ok(hip) => stars.iter().position(|s| s.hip == hip),
        Err(_) => data
            .names
            .iter()
            .find(|(_, n)| n.eq_ignore_ascii_case(q))
            .and_then(|(hip, _)| stars.iter().position(|s| s.hip == *hip)),
    };

    let target = match star.and_then(|i| stars.get(i).map(|s| (i, s))) {
        Some((i, s)) => {
            view.selected = Some(i);
            s.direction_at(years)
        }
        None => {
            let index = data.hip_index();
            let members: std::collections::BTreeSet<u32> = data
                .figures
                .iter()
                .filter(|f| f.name.eq_ignore_ascii_case(q) || f.abbr.eq_ignore_ascii_case(q))
                .flat_map(|f| f.hips.iter().copied())
                .collect();
            if members.is_empty() {
                bail!("no star or constellation called '{q}'");
            }
            members
                .iter()
                .filter_map(|h| index.get(h).and_then(|&i| stars.get(i)))
                .fold(Vec3::default(), |a, s| a + s.direction_at(years))
                .normalize()
        }
    };
    let (alt, az) = altaz_from_enu(frame.icrs_to_enu * target);
    view.camera.set(az, alt, view.camera.fov);
    Ok(alt.to_degrees())
}

/// One-line status for the title bar.
pub fn status_line(view: &ViewState, data: &SkyData, frame: &SkyFrame) -> String {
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
    if let Some(star) = view.selected.and_then(|i| data.catalog.stars.get(i)) {
        s += &format!("  ·  {}", describe_star(star, data, frame));
    }
    s
}

pub fn describe_star(star: &Star, data: &SkyData, frame: &SkyFrame) -> String {
    let icrs = star.direction_at(frame.years_since_j2000 + (2000.0 - data.catalog.epoch));
    let (ra, dec) = (frame.precession * icrs).to_spherical();
    let (alt, az) = altaz_from_enu(frame.icrs_to_enu * icrs);
    let ra_h = ra.to_degrees() / 15.0;
    let name = data.names.get(&star.hip).map(|n| format!("{n}, ")).unwrap_or_default();
    let mut s = format!(
        "{name}HIP {}, V {:.2}, RA {:02}h {:04.1}m, Dec {:+.2}° (of date), alt {:.1}°, az {:.1}°",
        star.hip,
        star.vmag,
        ra_h.floor() as u32,
        ra_h.fract() * 60.0,
        dec.to_degrees(),
        alt.to_degrees(),
        az.to_degrees(),
    );
    if star.parallax_mas > 1.0 {
        s += &format!(", about {:.0} ly", 3261.56 / star.parallax_mas);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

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
