// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The IAU constellation boundaries (Delporte 1930): which constellation
//! holds a direction, and the boundary lines to draw. Both come from one
//! table of declination zones at the equinox of B1875 (Roman 1987);
//! directions are taken there with the IAU 2006 precession the rest of the
//! sky uses, so a star and the boundary beside it can never disagree.

use crate::earth::{frame_bias, precession_matrix};
use crate::math::{Mat3, Vec3};

/// Besselian epoch 1875.0 as a Julian date (TT): the boundaries' equinox.
pub const B1875: f64 = 2_405_889.258_550_475;

/// One zone of the table, B1875 degrees: from `ra_low` to `ra_up`, north
/// of `dec_low`. A direction belongs to the first zone that holds it.
#[derive(Clone, Debug, PartialEq)]
pub struct Zone {
    pub ra_low: f64,
    pub ra_up: f64,
    pub dec_low: f64,
    /// Index into [`Boundaries::abbreviations`].
    pub constellation: usize,
}

/// A boundary arc between two constellations, B1875 degrees (RA, Dec):
/// along a meridian or along a parallel.
#[derive(Clone, Debug, PartialEq)]
pub struct Arc {
    pub from: (f64, f64),
    pub to: (f64, f64),
    /// West of a meridian arc, south of a parallel. Indices into
    /// [`Boundaries::abbreviations`].
    pub left: usize,
    pub right: usize,
}

impl Arc {
    pub fn is_parallel(&self) -> bool {
        self.from.1 == self.to.1
    }
}

pub struct Boundaries {
    abbreviations: Vec<String>,
    zones: Vec<Zone>,
    arcs: Vec<Arc>,
    /// ICRS to the mean equator and equinox of B1875.
    to_b1875: Mat3,
}

impl Boundaries {
    /// Checks the table: zones in order of declination with the last one
    /// covering the south pole, so every direction finds a zone; every
    /// arc along a meridian or a parallel, between two constellations.
    pub fn new(abbreviations: Vec<String>, zones: Vec<Zone>, arcs: Vec<Arc>) -> Result<Self, String> {
        let n = abbreviations.len();
        for (i, z) in zones.iter().enumerate() {
            let in_range = (0.0..360.0).contains(&z.ra_low) && z.ra_low < z.ra_up && z.ra_up <= 360.0;
            if !in_range || !(-90.0..=90.0).contains(&z.dec_low) || z.constellation >= n {
                return Err(format!("zone {}: out of range", i + 1));
            }
            if zones.get(i + 1).is_some_and(|next| next.dec_low > z.dec_low) {
                return Err(format!("zone {}: zones are not in order of declination", i + 2));
            }
        }
        match zones.last() {
            Some(z) if z.dec_low == -90.0 && z.ra_low == 0.0 && z.ra_up == 360.0 => {}
            _ => return Err("the last zone must cover the south pole".into()),
        }
        for (i, a) in arcs.iter().enumerate() {
            let along = a.from.0 == a.to.0 || a.from.1 == a.to.1;
            let finite = [a.from.0, a.from.1, a.to.0, a.to.1].iter().all(|v| v.is_finite());
            let on_sky = [a.from, a.to].iter().all(|p| (0.0..=360.0).contains(&p.0) && (-90.0..=90.0).contains(&p.1));
            if !along || !finite || !on_sky || a.left >= n || a.right >= n || a.left == a.right {
                return Err(format!("arc {}: not a boundary between two constellations", i + 1));
            }
        }
        Ok(Self { abbreviations, zones, arcs, to_b1875: precession_matrix(B1875) * frame_bias() })
    }

    pub fn abbreviations(&self) -> &[String] {
        &self.abbreviations
    }

    pub fn arcs(&self) -> &[Arc] {
        &self.arcs
    }

    /// The constellation holding a direction given in ICRS axes, as its
    /// IAU abbreviation. Pass a star's catalogue place at the date (proper
    /// motion included, not aberrated or refracted), as the IAU rule asks.
    pub fn constellation_at(&self, icrs: Vec3) -> &str {
        let (ra, dec) = (self.to_b1875 * icrs).to_spherical();
        self.at_b1875(ra.to_degrees(), dec.to_degrees())
    }

    /// The constellation at a B1875 position, degrees.
    pub fn at_b1875(&self, ra: f64, dec: f64) -> &str {
        let ra = ra.rem_euclid(360.0);
        // new() guarantees the last zone holds every direction.
        let zone = self.zones.iter().find(|z| dec >= z.dec_low && (z.ra_low..z.ra_up).contains(&ra));
        let index = zone.map_or(self.zones.last().map_or(0, |z| z.constellation), |z| z.constellation);
        &self.abbreviations[index]
    }

    /// Points along an arc as ICRS unit vectors, close enough together
    /// that the great circles between them stay within `tolerance`
    /// (radians) of the arc. Meridians are great circles: two points.
    pub fn arc_points(&self, arc: &Arc, tolerance: f64) -> Vec<Vec3> {
        let to_icrs = self.to_b1875.transpose();
        let point = |ra: f64, dec: f64| to_icrs * Vec3::from_spherical(ra.to_radians(), dec.to_radians());
        if !arc.is_parallel() {
            return vec![point(arc.from.0, arc.from.1), point(arc.to.0, arc.to.1)];
        }
        // On a parallel at |dec| = d, the great circle through two points
        // Δ apart in RA bulges poleward by s where tan(d + s) cos(Δ/2) = tan d.
        let d = arc.from.1.abs().to_radians();
        let step = if d + tolerance >= std::f64::consts::FRAC_PI_2 {
            1.0
        } else {
            2.0 * (d.tan() / (d + tolerance).tan()).clamp(-1.0, 1.0).acos().to_degrees()
        };
        let span = arc.to.0 - arc.from.0;
        let pieces = (span.abs() / step.clamp(0.05, 10.0)).ceil().max(1.0) as usize;
        (0..=pieces).map(|k| point(arc.from.0 + span * k as f64 / pieces as f64, arc.from.1)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A toy sky: north of +40° is "N", a band from 0h to 6h between 0°
    /// and +40° is "E", everything else "S".
    fn toy() -> Boundaries {
        let names = vec!["N".to_string(), "E".to_string(), "S".to_string()];
        let zones = vec![
            Zone { ra_low: 0.0, ra_up: 360.0, dec_low: 40.0, constellation: 0 },
            Zone { ra_low: 0.0, ra_up: 90.0, dec_low: 0.0, constellation: 1 },
            Zone { ra_low: 0.0, ra_up: 360.0, dec_low: -90.0, constellation: 2 },
        ];
        let arcs = vec![Arc { from: (0.0, 40.0), to: (90.0, 40.0), left: 1, right: 0 }];
        Boundaries::new(names, zones, arcs).unwrap()
    }

    #[test]
    fn the_first_zone_that_holds_a_position_names_it() {
        let b = toy();
        assert_eq!(b.at_b1875(10.0, 50.0), "N");
        assert_eq!(b.at_b1875(10.0, 10.0), "E");
        assert_eq!(b.at_b1875(100.0, 10.0), "S");
        assert_eq!(b.at_b1875(370.0, 10.0), "E", "RA wraps");
        assert_eq!(b.at_b1875(-10.0, 10.0), "S", "RA wraps the other way");
        assert_eq!(b.at_b1875(0.0, -90.0), "S");
        assert_eq!(b.at_b1875(0.0, 90.0), "N");
    }

    #[test]
    fn broken_tables_are_refused() {
        let zone = |ra_low, ra_up, dec_low, constellation| Zone { ra_low, ra_up, dec_low, constellation };
        let names = || vec!["A".to_string(), "B".to_string()];
        let south = zone(0.0, 360.0, -90.0, 1);
        assert!(Boundaries::new(names(), vec![zone(0.0, 10.0, 0.0, 0)], vec![]).is_err(), "no south pole");
        assert!(
            Boundaries::new(names(), vec![zone(0.0, 10.0, -10.0, 0), zone(0.0, 10.0, 0.0, 0), south.clone()], vec![])
                .is_err()
        );
        assert!(Boundaries::new(names(), vec![zone(10.0, 5.0, 0.0, 0), south.clone()], vec![]).is_err());
        assert!(Boundaries::new(names(), vec![zone(0.0, 10.0, 0.0, 7), south.clone()], vec![]).is_err());
        let slanted = Arc { from: (0.0, 0.0), to: (10.0, 10.0), left: 0, right: 1 };
        assert!(Boundaries::new(names(), vec![south.clone()], vec![slanted]).is_err());
        let same = Arc { from: (0.0, 0.0), to: (10.0, 0.0), left: 1, right: 1 };
        assert!(Boundaries::new(names(), vec![south], vec![same]).is_err());
    }

    #[test]
    fn precession_takes_icrs_to_b1875() {
        // The B1875 pole lies θ = 2505.9″ from the J2000 pole: 125 years
        // of precession at about 20″ a year.
        let b = toy();
        let pole_1875 = b.to_b1875.transpose() * Vec3::new(0.0, 0.0, 1.0);
        let tilt = pole_1875.angle_to(Vec3::new(0.0, 0.0, 1.0)).to_degrees() * 3600.0;
        assert!((tilt - 2505.9).abs() < 0.2, "{tilt}″");
        assert_eq!(b.constellation_at(pole_1875), "N");
    }

    #[test]
    fn arcs_become_points_close_enough_to_draw() {
        let b = toy();
        let tolerance = 1e-5;
        let parallel = &b.arcs()[0];
        let points = b.arc_points(parallel, tolerance);
        assert!(points.len() > 2, "a parallel needs points along it");
        // Every chord's midpoint stays within tolerance of +40° (B1875).
        for pair in points.windows(2) {
            let mid = b.to_b1875 * (pair[0] + pair[1]).normalize();
            let dec = mid.to_spherical().1;
            assert!((dec - 40f64.to_radians()).abs() <= tolerance * 1.01, "{dec}");
        }
        let meridian = Arc { from: (30.0, 0.0), to: (30.0, 40.0), left: 1, right: 2 };
        assert_eq!(b.arc_points(&meridian, tolerance).len(), 2);
    }
}
