// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! How dark the observer's sky is, and how faint a star their eyes reach.
//!
//! The observer describes their sky by its Bortle class, or by the
//! faintest star they can see overhead (the naked-eye limiting magnitude).
//! Either sets the brightness of the night sky at the zenith. The renderer
//! adds the artificial part to the natural night sky, so a polluted sky
//! glows and hides faint stars by the same rule that hides them in
//! twilight (`scattering::naked_eye_limit`).

use crate::scattering::{NIGHT_SKY_ZENITH, naked_eye_limit};

/// Surface brightness in magnitudes per square arcsecond of a luminance in
/// cd/m², the unit sky-quality meters read.
pub fn surface_brightness(luminance: f64) -> f64 {
    12.58 - 2.5 * luminance.max(1e-12).log10()
}

/// Luminance in cd/m² of a surface brightness in magnitudes per square
/// arcsecond.
pub fn luminance_of_surface_brightness(b: f64) -> f64 {
    10f64.powf((12.58 - b) / 2.5)
}

/// A typical zenith brightness for each Bortle class, 1 to 9, in
/// magnitudes per square arcsecond: the middle of the sky-quality-meter
/// range usually given for each class. Class 1 is the natural sky.
pub const BORTLE_ZENITH: [f64; 9] = [22.0, 21.9, 21.7, 21.1, 20.0, 19.2, 18.7, 18.1, 17.5];

/// A short description of each Bortle class, 1 to 9.
pub const BORTLE_NAMES: [&str; 9] = [
    "Excellent dark site",
    "Truly dark site",
    "Rural sky",
    "Rural to suburban sky",
    "Suburban sky",
    "Bright suburban sky",
    "Suburban to city sky",
    "City sky",
    "Inner city sky",
];

/// The age the Bortle classes are taken to describe: an observer of this
/// age needs no correction.
pub const REFERENCE_AGE: f64 = 30.0;

/// Diameter of a fully dark-adapted pupil at `age` years, in mm, as in
/// B. E. Schaefer, "Telescopic limiting magnitudes", PASP 102, 212 (1990):
/// 7 mm in youth, about 5.5 mm at 70.
pub fn pupil_mm(age: f64) -> f64 {
    7.0 * (-0.5 * (age.max(0.0) / 100.0).powi(2)).exp()
}

/// The observer's night sky and eyes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyQuality {
    /// Luminance of the moonless night sky at the zenith, cd/m²: the
    /// natural sky plus light pollution.
    pub zenith: f64,
    /// Magnitudes added to the standard observer's limit: negative for
    /// older eyes, positive for someone who sees fainter than the
    /// standard observer under the darkest sky.
    pub eye: f64,
}

impl SkyQuality {
    /// A sky with no light pollution, seen by the standard observer.
    pub const NATURAL: Self = Self { zenith: NIGHT_SKY_ZENITH, eye: 0.0 };

    /// The sky of a Bortle class (1 to 9), for an observer of `age` years
    /// if given. A larger pupil gathers more light: the limit moves by
    /// five times the logarithm of the pupil's diameter.
    pub fn from_bortle(class: u8, age: Option<f64>) -> Self {
        let b = BORTLE_ZENITH[usize::from(class.clamp(1, 9) - 1)];
        let eye = age.map_or(0.0, |a| 5.0 * (pupil_mm(a) / pupil_mm(REFERENCE_AGE)).log10());
        Self { zenith: luminance_of_surface_brightness(b).max(NIGHT_SKY_ZENITH), eye }
    }

    /// The sky in which the faintest star seen overhead is of magnitude
    /// `limit`. The observer measured it with their own eyes, so age plays
    /// no part. A limit fainter than the darkest natural sky allows is
    /// taken as keener eyes under a natural sky.
    pub fn from_limit(limit: f64) -> Self {
        let dark = naked_eye_limit(NIGHT_SKY_ZENITH);
        if limit >= dark {
            return Self { zenith: NIGHT_SKY_ZENITH, eye: limit - dark };
        }
        // naked_eye_limit, inverted: limit = 7.93 − 5 log10(10^(4.316 − b/5) + 1).
        let x = 10f64.powf((7.93 - limit) / 5.0) - 1.0;
        let b = 5.0 * (4.316 - x.log10());
        Self { zenith: luminance_of_surface_brightness(b).max(NIGHT_SKY_ZENITH), eye: 0.0 }
    }

    /// The light pollution alone, cd/m² at the zenith.
    pub fn artificial(&self) -> f64 {
        (self.zenith - NIGHT_SKY_ZENITH).max(0.0)
    }

    /// The faintest star this observer sees overhead on a moonless night.
    pub fn limit(&self) -> f64 {
        naked_eye_limit(self.zenith) + self.eye
    }
}

impl Default for SkyQuality {
    fn default() -> Self {
        Self::NATURAL
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surface_brightness_round_trips() {
        assert!((surface_brightness(NIGHT_SKY_ZENITH) - 22.0).abs() < 0.01);
        for b in [17.0, 19.5, 21.0, 22.0] {
            assert!((surface_brightness(luminance_of_surface_brightness(b)) - b).abs() < 1e-9);
        }
    }

    #[test]
    fn bortle_classes_dim_the_stars_in_order() {
        let limits: Vec<f64> = (1..=9).map(|c| SkyQuality::from_bortle(c, None).limit()).collect();
        assert!(limits.windows(2).all(|w| w[0] > w[1]), "{limits:?}");
        // Class 1 is the natural sky; a suburb sees to about 5.5; the inner
        // city to 3.5. (Bortle's own figures are half a magnitude to a
        // magnitude fainter: his observers were experienced and keen.)
        assert!((limits[0] - naked_eye_limit(NIGHT_SKY_ZENITH)).abs() < 0.01);
        assert!((5.3..5.7).contains(&limits[4]), "{}", limits[4]);
        assert!((3.3..3.8).contains(&limits[8]), "{}", limits[8]);
        assert!(SkyQuality::from_bortle(1, None).artificial() < 0.01 * NIGHT_SKY_ZENITH);
        assert_eq!(SkyQuality::from_bortle(0, None), SkyQuality::from_bortle(1, None));
        assert_eq!(SkyQuality::from_bortle(12, None), SkyQuality::from_bortle(9, None));
    }

    #[test]
    fn older_eyes_see_less() {
        assert!((pupil_mm(30.0) - 6.69).abs() < 0.01);
        assert!((pupil_mm(70.0) - 5.48).abs() < 0.01);
        let at = |age| SkyQuality::from_bortle(4, Some(age)).eye;
        assert_eq!(at(REFERENCE_AGE), 0.0);
        assert!((at(70.0) + 0.43).abs() < 0.01, "{}", at(70.0));
        assert!(at(15.0) > 0.0 && at(15.0) < 0.2);
    }

    #[test]
    fn a_measured_limit_sets_the_sky() {
        for m in [3.0, 4.2, 5.5, 6.0, 6.5] {
            let q = SkyQuality::from_limit(m);
            assert!((q.limit() - m).abs() < 1e-6, "{m}: {q:?}");
            assert_eq!(q.eye, 0.0);
        }
        let keen = SkyQuality::from_limit(7.2);
        assert_eq!(keen.zenith, NIGHT_SKY_ZENITH);
        assert!((keen.limit() - 7.2).abs() < 1e-9);
    }
}
