// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The soft light of a galaxy, cluster or nebula that has no photograph,
//! drawn from the catalogue: its size, shape, tilt and magnitude. Each is
//! spread over its ellipse with the falloff of its kind (a galaxy bright
//! in its middle, a globular cluster in a tight ball, a nebula an even
//! haze, a planetary nebula a small disc) so that its mean over the
//! ellipse is its catalogue surface brightness, and is added to the sky's
//! light before the exposure, as a photo is. deepsky.wgsl (`vs_glow`,
//! `fs_glow`) draws it; open clusters, whose stars show, and dark nebulae
//! have none.

use crate::scene::surface_luminance;
use sky_catalog::{DeepSky, DeepSkyKind, Symbol};

/// A galaxy's light falls as e^(−k·ρ), ρ across the ellipse from 0 at its
/// middle to 1 at its catalogue edge: k = 3 makes its middle about three
/// magnitudes brighter than its edge. Mirrors GLOW_GALAXY_FALL.
pub(crate) const GALAXY_FALL: f64 = 3.0;
/// A globular cluster's core, as a share of its radius: its light falls as
/// 1 / (1 + (ρ / core)²). Mirrors GLOW_GLOBULAR_CORE.
pub(crate) const GLOBULAR_CORE: f64 = 0.2;
/// The glow reaches this far past the catalogue edge, in semi-axes.
/// Mirrors GLOW_REACH.
pub(crate) const REACH: f64 = 1.25;

fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The share of its middle's light an object of `symbol` gives at `rho`
/// semi-axes out. Mirrors `glow_profile` in deepsky.wgsl.
pub(crate) fn profile(symbol: Symbol, rho: f64) -> f64 {
    let fade = |from: f64, to: f64| 1.0 - smoothstep(from, to, rho);
    match symbol {
        Symbol::Galaxy => (-GALAXY_FALL * rho).exp() * fade(0.85, REACH),
        Symbol::GlobularCluster => fade(0.8, 1.1) / (1.0 + (rho / GLOBULAR_CORE).powi(2)),
        Symbol::Nebula => fade(0.55, 1.1),
        Symbol::PlanetaryNebula => fade(0.85, 1.05),
        Symbol::OpenCluster | Symbol::Other => 0.0,
    }
}

/// The profile's mean over the catalogue ellipse (ρ up to 1).
pub(crate) fn mean(symbol: Symbol) -> f64 {
    const STEPS: usize = 2000;
    let h = 1.0 / STEPS as f64;
    // The mean over a disc: 2 ∫ p(ρ) ρ dρ, by the midpoint rule.
    (0..STEPS).map(|i| (i as f64 + 0.5) * h).map(|rho| 2.0 * profile(symbol, rho) * rho * h).sum()
}

/// Its mean surface brightness over its ellipse, magnitudes per square
/// arcsecond, from its visual magnitude and size; None without either.
pub(crate) fn surface_brightness(d: &DeepSky) -> Option<f64> {
    if (d.vmag.is_none() && d.bmag.is_none()) || d.major <= 0.0 {
        return None;
    }
    let major = f64::from(d.major);
    let minor = if d.minor > 0.0 { f64::from(d.minor) } else { major };
    // The ellipse's area, square arcseconds, from axes in arcminutes.
    let area = std::f64::consts::PI / 4.0 * major * minor * 3600.0;
    Some(f64::from(d.visual()) + 2.5 * area.log10())
}

/// Its colour, linear RGB with the brightest channel 1: galaxies and
/// globular clusters the warm white of old stars, glowing gas the pink of
/// hydrogen, dust lit by blue stars blue, planetary nebulae the green of
/// oxygen.
fn tint(kind: DeepSkyKind) -> [f64; 3] {
    match kind {
        DeepSkyKind::ReflectionNebula => [0.62, 0.76, 1.0],
        DeepSkyKind::PlanetaryNebula => [0.62, 1.0, 0.86],
        DeepSkyKind::ClusterNebula
        | DeepSkyKind::Nebula
        | DeepSkyKind::HiiRegion
        | DeepSkyKind::EmissionNebula
        | DeepSkyKind::SupernovaRemnant => [1.0, 0.56, 0.64],
        DeepSkyKind::GlobularCluster => [1.0, 0.93, 0.80],
        _ => [1.0, 0.90, 0.78],
    }
}

/// The light to draw it with: a colour (linear RGB, brightest channel 1)
/// and the luminance, cd/m², for a profile of 1 in that colour, so its
/// mean over the ellipse is its surface brightness. None for an object
/// that has no glow.
pub(crate) fn glow(d: &DeepSky) -> Option<([f64; 3], f64)> {
    let symbol = d.kind.symbol();
    if d.kind == DeepSkyKind::DarkNebula || matches!(symbol, Symbol::OpenCluster | Symbol::Other) {
        return None;
    }
    let colour = tint(d.kind);
    let luma = 0.2126 * colour[0] + 0.7152 * colour[1] + 0.0722 * colour[2];
    let luminance = surface_luminance(surface_brightness(d)?) / mean(symbol) / luma;
    Some((colour, luminance))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(kind: DeepSkyKind, vmag: Option<f32>, major: f32, minor: f32) -> DeepSky {
        DeepSky {
            id: "NGC 1".into(),
            kind,
            dir: [1.0, 0.0, 0.0],
            major,
            minor,
            pa: None,
            vmag,
            bmag: None,
            surface: None,
            hubble: String::new(),
            constellation: String::new(),
            messier: None,
            names: Vec::new(),
            aliases: Vec::new(),
        }
    }

    #[test]
    fn the_shader_knows_the_profiles() {
        let wgsl = include_str!("shaders/deepsky.wgsl");
        assert!(wgsl.contains(&format!("const GLOW_GALAXY_FALL: f32 = {GALAXY_FALL:.1};")));
        assert!(wgsl.contains(&format!("const GLOW_GLOBULAR_CORE: f32 = {GLOBULAR_CORE:.1};")));
        assert!(wgsl.contains(&format!("const GLOW_REACH: f32 = {REACH:.2};")));
    }

    #[test]
    fn profiles_are_brightest_in_the_middle_and_end_past_the_edge() {
        for symbol in [Symbol::Galaxy, Symbol::GlobularCluster, Symbol::Nebula, Symbol::PlanetaryNebula] {
            assert!((profile(symbol, 0.0) - 1.0).abs() < 1e-12, "{symbol:?}");
            let samples: Vec<f64> = (0..=50).map(|i| profile(symbol, f64::from(i) * REACH / 50.0)).collect();
            assert!(samples.windows(2).all(|w| w[1] <= w[0] + 1e-12), "{symbol:?} never brightens outward");
            assert_eq!(profile(symbol, REACH), 0.0, "{symbol:?}");
            assert!(mean(symbol) > 0.05 && mean(symbol) <= 1.0, "{symbol:?}: {}", mean(symbol));
        }
        // A galaxy's middle is some three magnitudes brighter than its edge.
        let drop = -2.5 * (profile(Symbol::Galaxy, 0.99) / profile(Symbol::Galaxy, 0.0)).log10();
        assert!(drop > 2.8 && drop < 3.6, "{drop}");
        assert_eq!(profile(Symbol::OpenCluster, 0.0), 0.0);
    }

    #[test]
    fn the_mean_over_the_ellipse_is_the_catalogue_brightness() {
        // M13: magnitude 5.8 over 20′: about 20.9 mag/arcsec².
        let m13 = object(DeepSkyKind::GlobularCluster, Some(5.8), 20.0, 20.0);
        let sb = surface_brightness(&m13).unwrap();
        assert!((sb - 20.93).abs() < 0.01, "{sb}");
        // Drawn with its profile, its mean over the ellipse comes back.
        let (colour, luminance) = glow(&m13).unwrap();
        let luma = 0.2126 * colour[0] + 0.7152 * colour[1] + 0.0722 * colour[2];
        let drawn = luminance * luma * mean(Symbol::GlobularCluster);
        assert!((drawn / surface_luminance(sb) - 1.0).abs() < 1e-9);
        // Twice the area, three quarters of a magnitude fainter per arcsec².
        let wide = object(DeepSkyKind::Galaxy, Some(5.8), 20.0, 40.0);
        assert!((surface_brightness(&wide).unwrap() - sb - 2.5 * 2f64.log10()).abs() < 1e-9);
        // One axis given: round.
        let round = object(DeepSkyKind::Galaxy, Some(5.8), 20.0, 0.0);
        assert!((surface_brightness(&round).unwrap() - sb).abs() < 1e-9);
    }

    #[test]
    fn some_objects_have_no_glow() {
        assert!(glow(&object(DeepSkyKind::OpenCluster, Some(4.0), 30.0, 30.0)).is_none(), "its stars show");
        assert!(glow(&object(DeepSkyKind::DarkNebula, Some(4.0), 30.0, 30.0)).is_none());
        assert!(glow(&object(DeepSkyKind::DoubleStar, Some(4.0), 0.1, 0.1)).is_none());
        assert!(glow(&object(DeepSkyKind::Galaxy, None, 3.0, 2.0)).is_none(), "no magnitude");
        assert!(glow(&object(DeepSkyKind::Galaxy, Some(12.0), 0.0, 0.0)).is_none(), "no size");
        let (pink, _) = glow(&object(DeepSkyKind::EmissionNebula, Some(5.0), 160.0, 40.0)).unwrap();
        let (blue, _) = glow(&object(DeepSkyKind::ReflectionNebula, Some(5.0), 30.0, 30.0)).unwrap();
        assert!(pink[0] > pink[2] && blue[2] > blue[0]);
    }
}
