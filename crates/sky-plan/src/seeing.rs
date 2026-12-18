// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! How hard something is to see: the light the Moon adds to the sky
//! (Krisciunas and Schaefer 1991), the dimming of the air, and what it
//! takes to see an object of a given magnitude.

use sky_core::scattering::{naked_eye_limit, night_glow};
use sky_core::sky_quality::SkyQuality;

/// Light lost through the air, magnitudes per airmass above the zenith's:
/// as for the stars on screen.
pub const EXTINCTION: f64 = 0.25;

/// One nanolambert in cd/m²: 10⁻⁹ × 10⁴/π.
const NANOLAMBERT: f64 = 1e-5 / std::f64::consts::PI;

/// Airmass at altitude `alt` (radians), after Rozenberg: finite at the
/// horizon.
pub fn airmass(alt: f64) -> f64 {
    let s = alt.sin().max(0.0);
    1.0 / (s + 0.025 * (-11.0 * s).exp())
}

/// The light the Moon scatters into the sky, cd/m², after K. Krisciunas
/// and B. E. Schaefer, *A model of the brightness of moonlight* (PASP 103,
/// 1033, 1991): toward a point `rho` from the Moon (radians, taken as at
/// least 10°) and `alt` above the horizon, with the Moon `moon_alt` up and
/// its phase angle `phase` (radians, 0 at full Moon). Nothing while the
/// Moon is down.
pub fn moonlight(phase: f64, rho: f64, alt: f64, moon_alt: f64) -> f64 {
    if moon_alt <= 0.0 {
        return 0.0;
    }
    let a = phase.to_degrees().abs();
    // The Moon's brightness for its phase (their equation 20).
    let moon = 10f64.powf(-0.4 * (3.84 + 0.026 * a + 4e-9 * a.powi(4)));
    // Scattering by aerosols and molecules (equation 21).
    let rho = rho.max(10f64.to_radians());
    let scatter = 10f64.powf(5.36) * (1.06 + rho.cos().powi(2)) + 10f64.powf(6.15 - rho.to_degrees() / 40.0);
    // Airmass by their equation 3, from zenith distance.
    let x = |alt: f64| (1.0 - 0.96 * alt.cos().powi(2)).max(1e-6).powf(-0.5);
    let k = EXTINCTION;
    let nl = scatter * moon * 10f64.powf(-0.4 * k * x(moon_alt)) * (1.0 - 10f64.powf(-0.4 * k * x(alt.max(0.0))));
    nl * NANOLAMBERT
}

/// The faintest star seen at altitude `alt` through `sky`, with `moon`
/// cd/m² of moonlight there: the night sky brightens toward the horizon,
/// and the Moon's light adds to it.
pub fn limit_at(sky: &SkyQuality, alt: f64, moon: f64) -> f64 {
    naked_eye_limit(sky.zenith * night_glow(alt.max(0.0)) + moon) + sky.eye
}

/// The faintest glow anyone sees, in visual magnitudes per square
/// arcsecond: some three magnitudes fainter than the darkest night sky
/// (about 22). A telescope makes a glow larger but never brighter, so one
/// fainter is lost in the sky however it is looked at. Set so that the
/// faint galaxies observers find in large telescopes (Leo I and Leo II,
/// about 24.5) stay within reach, and the Sextans and Sagittarius dwarf
/// galaxies, which only photographs show, do not. The same from any sky:
/// a catalogue gives a glow's average, and a bright core can still show
/// from a town, where the magnitude rule already asks more.
pub const FAINTEST_GLOW: f64 = 25.0;

/// What it takes to see something.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Instrument {
    NakedEye,
    Binoculars,
    SmallTelescope,
    LargeTelescope,
    /// No eye sees it, in any telescope: only long-exposure photographs.
    Photographs,
}

impl Instrument {
    /// For an object of magnitude `m` against a sky whose faintest star is
    /// `limit`: an extended object (a galaxy, cluster or nebula) spreads
    /// its light and needs about a magnitude more. Binoculars reach about
    /// four magnitudes past the eye, a small telescope about eight.
    pub fn needed(m: f64, extended: bool, limit: f64) -> Self {
        match if extended { m + 1.0 } else { m } {
            m if m <= limit - 0.3 => Instrument::NakedEye,
            m if m <= limit + 4.0 => Instrument::Binoculars,
            m if m <= limit + 8.0 => Instrument::SmallTelescope,
            _ => Instrument::LargeTelescope,
        }
    }

    /// For a galaxy, cluster or nebula of magnitude `m` whose glow is
    /// `surface` (visual magnitudes per square arcsecond), if known: as
    /// `needed`, unless the glow is too faint for any eye, from any sky.
    pub fn needed_for_glow(m: f64, surface: Option<f64>, limit: f64) -> Self {
        match surface {
            Some(s) if s > FAINTEST_GLOW => Instrument::Photographs,
            _ => Self::needed(m, true, limit),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sky_core::sky_quality::{luminance_of_surface_brightness, surface_brightness};

    #[test]
    fn moonlight_brightens_the_sky_as_measured() {
        // A full Moon 60° up turns a dark sky (21.6 magnitudes per square
        // arcsecond) 60° from it into one of about 18, as sky-quality
        // meters read on such nights: three to four magnitudes brighter.
        let dark = luminance_of_surface_brightness(21.6);
        let lit = moonlight(0.0, 60f64.to_radians(), 60f64.to_radians(), 60f64.to_radians());
        let b = surface_brightness(dark + lit);
        assert!((17.5..19.0).contains(&b), "{b}");
        // A crescent does far less, and a Moon below the horizon nothing.
        let crescent = moonlight(120f64.to_radians(), 60f64.to_radians(), 60f64.to_radians(), 60f64.to_radians());
        assert!(crescent < lit / 15.0);
        assert_eq!(moonlight(0.0, 1.0, 1.0, -0.01), 0.0);
        // Nearer the Moon, brighter.
        assert!(moonlight(0.0, 0.3, 1.0, 1.0) > moonlight(0.0, 1.5, 1.0, 1.0));
    }

    #[test]
    fn limits_and_instruments() {
        let sky = SkyQuality::NATURAL;
        let zenith = limit_at(&sky, std::f64::consts::FRAC_PI_2, 0.0);
        assert!((zenith - sky.limit()).abs() < 0.05, "{zenith}");
        assert!(limit_at(&sky, 0.2, 0.0) < zenith);
        assert!(limit_at(&sky, 1.0, 1e-3) < zenith - 1.0);
        assert_eq!(Instrument::needed(3.4, true, 6.5), Instrument::NakedEye);
        assert_eq!(Instrument::needed(8.3, true, 6.5), Instrument::Binoculars);
        assert_eq!(Instrument::needed(13.0, true, 6.5), Instrument::SmallTelescope);
        assert_eq!(Instrument::needed(15.0, false, 6.5), Instrument::LargeTelescope);
        assert!((airmass(std::f64::consts::FRAC_PI_2) - 1.0).abs() < 1e-3);
        assert!(airmass(0.0) > 30.0 && airmass(30f64.to_radians()) < 2.01);
    }

    #[test]
    fn some_glows_only_photographs_show() {
        // Leo II (24.2 in visual light at its centre) is for a telescope;
        // the Sagittarius dwarf galaxy (25.2), only for photographs, though
        // its light all told is that of a star of 3.6.
        assert_eq!(Instrument::needed_for_glow(12.0, Some(24.2), 6.5), Instrument::SmallTelescope);
        assert_eq!(Instrument::needed_for_glow(3.6, Some(25.2), 6.5), Instrument::Photographs);
        assert_eq!(Instrument::needed_for_glow(3.6, None, 6.5), Instrument::NakedEye);
        // The Andromeda Galaxy's average glow is 22.8; its core shows from
        // a town.
        assert_eq!(Instrument::needed_for_glow(3.44, Some(22.8), 4.0), Instrument::Binoculars);
        assert!(Instrument::Photographs > Instrument::LargeTelescope);
    }
}
