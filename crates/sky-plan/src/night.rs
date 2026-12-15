// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The night ahead: sunset, the three twilights, the dark hours and
//! sunrise, found from the Sun's altitude through a day and a half.

use crate::curve::Curve;
use sky_core::time::EarthOrientation;
use sky_core::{Body, Ephemeris, Observer, SkyFrame, Vec3};
use sky_ephem::BodyView;

/// Sample spacing, days: ten minutes. Rise and set times come from a
/// parabola through three samples, within a second of the true curve.
pub const STEP: f64 = 10.0 / 1440.0;

/// Refraction at the horizon in the standard almanac convention, 34′: a
/// body rises when its upper limb, lifted by this, clears the horizon.
pub const HORIZON_REFRACTION: f64 = 34.0 / 60.0 * std::f64::consts::PI / 180.0;

/// The Sun's centre at sunrise and sunset: refraction and its mean
/// semidiameter (16′) below the horizon, −0.8333°.
pub const SUNRISE_ALTITUDE: f64 = -50.0 / 60.0 * std::f64::consts::PI / 180.0;

/// The three twilights, by how far the Sun's centre is below the horizon
/// at their ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Twilight {
    Civil,
    Nautical,
    Astronomical,
}

impl Twilight {
    pub const ALL: [Twilight; 3] = [Twilight::Civil, Twilight::Nautical, Twilight::Astronomical];

    /// The Sun's altitude at its end, radians: −6°, −12°, −18°.
    pub fn altitude(self) -> f64 {
        -(match self {
            Twilight::Civil => 6.0f64,
            Twilight::Nautical => 12.0,
            Twilight::Astronomical => 18.0,
        })
        .to_radians()
    }
}

/// Frames of the sky at even steps, shared by every target.
pub struct Timeline {
    pub start: f64,
    pub step: f64,
    /// Without refraction: rise and set levels allow for it.
    pub frames: Vec<SkyFrame>,
}

impl Timeline {
    /// Frames from `start` to at least `end`, every `step` days.
    pub fn new(
        observer: &Observer,
        eop: &EarthOrientation,
        ephemeris: Option<&dyn Ephemeris>,
        start: f64,
        end: f64,
        step: f64,
    ) -> Self {
        let n = ((end - start) / step).ceil().max(2.0) as usize + 1;
        let frames = (0..n).map(|i| SkyFrame::new(start + step * i as f64, observer, eop, None, ephemeris)).collect();
        Self { start, step, frames }
    }

    pub fn end(&self) -> f64 {
        self.start + self.step * (self.frames.len().saturating_sub(1)) as f64
    }

    /// The altitude of a fixed direction (ICRS: a star, galaxy or nebula),
    /// with aberration, without refraction.
    pub fn fixed(&self, icrs: Vec3) -> Curve {
        self.curve(|f| altitude(f.icrs_to_enu * f.apparent(icrs)))
    }

    /// Any altitude, from each frame.
    pub fn curve(&self, alt: impl Fn(&SkyFrame) -> f64) -> Curve {
        Curve::new(self.start, self.step, self.frames.iter().map(alt).collect())
    }

    /// A body seen from each frame, or None if the ephemeris does not
    /// cover them all.
    pub fn body(&self, ephemeris: &dyn Ephemeris, body: Body) -> Option<Track> {
        let views: Option<Vec<BodyView>> = self.frames.iter().map(|f| sky_ephem::view(f, ephemeris, body)).collect();
        let views = views?;
        let curve = Curve::new(self.start, self.step, views.iter().map(|v| altitude(v.topocentric)).collect());
        Some(Track { curve, views })
    }
}

/// A body through the night: its altitude, and how it is seen at each
/// step.
pub struct Track {
    pub curve: Curve,
    pub views: Vec<BodyView>,
}

impl Track {
    /// The view nearest `jd`.
    pub fn view_at(&self, jd: f64) -> &BodyView {
        let i = ((jd - self.curve.start) / self.curve.step).round().clamp(0.0, (self.views.len() - 1) as f64);
        &self.views[i as usize]
    }
}

/// Altitude of a local direction (ENU).
pub fn altitude(enu: Vec3) -> f64 {
    enu.z.clamp(-1.0, 1.0).asin()
}

/// What kind of night it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NightKind {
    /// The Sun sets and rises.
    Night,
    /// The Sun does not set (summer near the poles).
    SunUp,
    /// The Sun does not rise (winter near the poles).
    SunDown,
}

/// The night ahead, or the one under way.
#[derive(Clone, Debug)]
pub struct Night {
    pub kind: NightKind,
    pub sunset: Option<f64>,
    pub sunrise: Option<f64>,
    /// The night's span: sunset to sunrise, or the 24 hours around the
    /// Sun's lowest point when it does not set or rise.
    pub start: f64,
    pub end: f64,
    /// When the Sun is lowest in the span, and its altitude then.
    pub midnight: f64,
    pub lowest_sun: f64,
    /// The Sun's altitude through the span.
    pub sun: Curve,
}

impl Night {
    /// The night that `now` falls in, or the next one if it is day.
    /// `sun` must cover at least a day before and after `now`.
    pub fn find(sun: &Curve, now: f64) -> Self {
        let events = sun.crossings(SUNRISE_ALTITUDE);
        let up_now = sun.at(now) >= SUNRISE_ALTITUDE;
        let set_before = events.iter().rev().find(|(t, rising)| !rising && *t <= now).map(|e| e.0);
        let set_after = events.iter().find(|(t, rising)| !rising && *t > now).map(|e| e.0);
        let sunset = if up_now { set_after } else { set_before };
        let from = sunset.unwrap_or(now);
        let sunrise = events.iter().find(|(t, rising)| *rising && *t > from).map(|e| e.0);
        let (kind, start, end) = match (sunset, sunrise) {
            (Some(s), Some(r)) => (NightKind::Night, s, r),
            _ => {
                let kind = if up_now { NightKind::SunUp } else { NightKind::SunDown };
                let (m, _) = sun.lowest(now.max(sun.start + 0.5), (now + 1.0).min(sun.end() - 0.5));
                (kind, sunset.unwrap_or(m - 0.5), sunrise.unwrap_or(m + 0.5))
            }
        };
        let (midnight, lowest_sun) = sun.lowest(start, end);
        Self { kind, sunset, sunrise, start, end, midnight, lowest_sun, sun: sun.clone() }
    }

    /// The span in which the Sun is lower than `level` around the night's
    /// midnight, if it gets that low.
    pub fn below(&self, level: f64) -> Option<(f64, f64)> {
        if self.lowest_sun >= level {
            return None;
        }
        let (start, end) = (self.start, self.end);
        let mut from = start;
        let mut to = end;
        for (t, rising) in self.sun.crossings(level) {
            if t <= start || t >= end {
                continue;
            }
            if !rising && t <= self.midnight {
                from = t;
            }
            if rising && t >= self.midnight {
                to = to.min(t);
            }
        }
        Some((from, to))
    }

    /// When the twilight ends in the evening (its dusk) and begins in the
    /// morning (its dawn), if the Sun gets that low.
    pub fn twilight(&self, t: Twilight) -> Option<(f64, f64)> {
        self.below(t.altitude())
    }

    /// The darkest span the night has, and which twilight it is darker
    /// than: astronomical darkness if it comes, else nautical, else civil.
    pub fn darkness(&self) -> Option<(Twilight, (f64, f64))> {
        Twilight::ALL.iter().rev().find_map(|&t| self.twilight(t).map(|span| (t, span)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_altitudes() {
        assert!((SUNRISE_ALTITUDE.to_degrees() + 0.8333).abs() < 1e-4);
        assert!((HORIZON_REFRACTION.to_degrees() - 0.5667).abs() < 1e-4);
        assert_eq!(Twilight::Astronomical.altitude().to_degrees().round(), -18.0);
    }

    /// A made-up Sun: a sine with its lowest point at midnight.
    fn sun(low: f64, high: f64) -> Curve {
        let (mid, amp) = ((high + low) / 2.0, (high - low) / 2.0);
        let step = STEP;
        let alt = (0..=(3.0 / step) as usize)
            .map(|i| {
                let t = i as f64 * step;
                (mid - amp * (std::f64::consts::TAU * t).cos()).to_radians()
            })
            .collect();
        Curve::new(0.0, step, alt)
    }

    #[test]
    fn the_night_ahead_or_under_way() {
        let curve = sun(-40.0, 40.0);
        // At noon (t = 1.5) the night ahead; at 23:00 the night under way.
        for now in [1.5, 1.96] {
            let night = Night::find(&curve, now);
            assert_eq!(night.kind, NightKind::Night);
            assert!((night.midnight - 2.0).abs() < 1e-3, "{}", night.midnight);
            let (set, rise) = (night.sunset.unwrap(), night.sunrise.unwrap());
            assert!(set < 2.0 && rise > 2.0 && (rise - 2.0 - (2.0 - set)).abs() < 1e-4);
            let (dusk, dawn) = night.twilight(Twilight::Astronomical).unwrap();
            assert!(set < dusk && dusk < 2.0 && dawn > 2.0 && dawn < rise);
            assert_eq!(night.darkness().unwrap().0, Twilight::Astronomical);
        }
    }

    #[test]
    fn white_nights_and_the_poles() {
        // Never darker than −10°: nautical twilight is the darkest.
        let night = Night::find(&sun(-10.0, 50.0), 1.5);
        assert_eq!(night.kind, NightKind::Night);
        assert!(night.twilight(Twilight::Nautical).is_none());
        assert_eq!(night.darkness().unwrap().0, Twilight::Civil);
        // The midnight Sun.
        let night = Night::find(&sun(2.0, 40.0), 1.5);
        assert_eq!(night.kind, NightKind::SunUp);
        assert!(night.darkness().is_none() && night.sunset.is_none());
        assert!((night.end - night.start - 1.0).abs() < 1e-9);
        // The polar night: dark all day.
        let night = Night::find(&sun(-30.0, -8.0), 1.5);
        assert_eq!(night.kind, NightKind::SunDown);
        let (t, (from, to)) = night.darkness().unwrap();
        assert_eq!(t, Twilight::Astronomical);
        assert!(from < 2.0 && to > 2.0);
    }
}
