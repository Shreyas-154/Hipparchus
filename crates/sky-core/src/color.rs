// Copyright (C) 2026 Shreyas 
// SPDX-License-Identifier: GPL-3.0-or-later

//! Star colours from the B−V index.

/// Effective temperature in kelvin from B−V (Ballesteros 2012).
pub fn bv_to_temperature(bv: f32) -> f32 {
    let bv = bv.clamp(-0.4, 2.0);
    4600.0 * (1.0 / (0.92 * bv + 1.7) + 1.0 / (0.92 * bv + 0.62))
}

/// Chromaticity of a black body (Kim et al. 2002 fit to the Planckian
/// locus, valid 1667–25000 K; clamped to that range).
fn planck_xy(t: f32) -> (f32, f32) {
    let t = t.clamp(1667.0, 25_000.0) as f64;
    let (t1, t2, t3) = (1e3 / t, 1e6 / (t * t), 1e9 / (t * t * t));
    let x = if t <= 4000.0 {
        -0.266_123_9 * t3 - 0.234_358_9 * t2 + 0.877_695_6 * t1 + 0.179_910
    } else {
        -3.025_846_9 * t3 + 2.107_037_9 * t2 + 0.222_634_7 * t1 + 0.240_390
    };
    let y = if t <= 2222.0 {
        -1.106_381_4 * x * x * x - 1.348_110_20 * x * x + 2.185_558_32 * x - 0.202_196_83
    } else if t <= 4000.0 {
        -0.954_947_6 * x * x * x - 1.374_185_93 * x * x + 2.091_370_15 * x - 0.167_488_67
    } else {
        3.081_758_0 * x * x * x - 5.873_386_70 * x * x + 3.751_129_97 * x - 0.370_014_83
    };
    (x as f32, y as f32)
}

/// Linear-light sRGB colour of a black body, scaled so the largest
/// channel is 1. White (D65) is near 6500 K.
pub fn temperature_to_rgb(t: f32) -> [f32; 3] {
    let (x, y) = planck_xy(t);
    let (cx, cy, cz) = (x / y, 1.0, (1.0 - x - y) / y);
    let rgb = [
        3.240_454_2 * cx - 1.537_138_5 * cy - 0.498_531_4 * cz,
        -0.969_266 * cx + 1.876_010_8 * cy + 0.041_556_0 * cz,
        0.055_643_4 * cx - 0.204_025_9 * cy + 1.057_225_2 * cz,
    ]
    .map(|c: f32| c.max(0.0));
    let max = rgb.iter().copied().fold(f32::MIN_POSITIVE, f32::max);
    rgb.map(|c| c / max)
}

pub fn bv_to_rgb(bv: f32) -> [f32; 3] {
    temperature_to_rgb(bv_to_temperature(bv))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sun_temperature() {
        assert!((bv_to_temperature(0.65) - 5778.0).abs() < 10.0);
    }

    #[test]
    fn hues_follow_temperature() {
        let [r, g, b] = bv_to_rgb(1.85); // Betelgeuse: orange-red
        assert!(r == 1.0 && g < 0.75 && b < g);
        let [r, _, b] = bv_to_rgb(-0.03); // Rigel: blue-white
        assert!(b == 1.0 && r < 0.9);
        // D65 lies slightly off the black-body curve, so a 6504 K body is
        // near white with a faint magenta cast rather than exactly white.
        let [r, g, b] = temperature_to_rgb(6504.0);
        assert!(r > 0.9 && g > 0.9 && b > 0.9, "{r} {g} {b}");
    }
}
