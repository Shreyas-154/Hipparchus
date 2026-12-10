// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The observer's local frame and the chain from catalogue to horizon.
//!
//! Local vectors are east-north-up (ENU). Azimuth is measured from north
//! through east, altitude up from the horizon. All angles are radians.

use crate::astrometry::{Astrometry, EarthState};
use crate::earth::{EARTH_ROTATION_RATE, apparent_sidereal_time, polar_motion, pole_and_equinox};
use crate::math::{Mat3, Vec3};
use crate::refraction::{Atmosphere, Refraction};
use crate::solar_system::Ephemeris;
use crate::time::{EarthOrientation, TimeScales, years_since_j2000};
use std::f64::consts::TAU;

/// WGS84 equatorial radius, km, and flattening.
const WGS84_A_KM: f64 = 6378.137;
const WGS84_F: f64 = 1.0 / 298.257_223_563;

/// A place on Earth. Longitude is positive east.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Observer {
    /// Geodetic latitude, radians.
    pub latitude: f64,
    pub longitude: f64,
    /// Height above the WGS84 ellipsoid (within a few tens of metres of
    /// height above sea level), metres.
    pub height: f64,
}

impl Observer {
    pub fn from_degrees(latitude: f64, longitude: f64) -> Self {
        Self { latitude: latitude.clamp(-90.0, 90.0).to_radians(), longitude: longitude.to_radians(), height: 0.0 }
    }

    /// The same place at `metres` above the ellipsoid, kept between the
    /// Dead Sea shore and the edge of space.
    pub fn at_height(self, metres: f64) -> Self {
        let height = if metres.is_finite() { metres.clamp(-500.0, 100_000.0) } else { 0.0 };
        Self { height, ..self }
    }

    /// Position relative to the Earth's centre in the terrestrial frame
    /// (x toward the Greenwich meridian, z toward the north pole), km.
    pub fn geocentric_km(&self) -> Vec3 {
        let e2 = WGS84_F * (2.0 - WGS84_F);
        let (sp, cp) = self.latitude.sin_cos();
        let (sl, cl) = self.longitude.sin_cos();
        let n = WGS84_A_KM / (1.0 - e2 * sp * sp).sqrt();
        let h = self.height / 1000.0;
        Vec3::new((n + h) * cp * cl, (n + h) * cp * sl, (n * (1.0 - e2) + h) * sp)
    }
}

/// Unit ENU vector for an altitude and azimuth.
pub fn enu_from_altaz(alt: f64, az: f64) -> Vec3 {
    let (sa, ca) = alt.sin_cos();
    let (sz, cz) = az.sin_cos();
    Vec3::new(ca * sz, ca * cz, sa)
}

/// Altitude in [-π/2, π/2] and azimuth in [0, 2π) of an ENU vector.
pub fn altaz_from_enu(v: Vec3) -> (f64, f64) {
    let alt = v.z.atan2(v.x.hypot(v.y));
    let az = v.x.atan2(v.y).rem_euclid(TAU);
    (alt, az)
}

/// Rotation from equatorial coordinates of date to ENU for a local
/// sidereal time and latitude.
pub fn equatorial_to_enu(lst: f64, latitude: f64) -> Mat3 {
    let (sl, cl) = lst.sin_cos();
    let (sp, cp) = latitude.sin_cos();
    Mat3::from_rows([-sl, cl, 0.0], [-sp * cl, -sp * sl, cp], [cp * cl, cp * sl, sp])
}

/// Everything that depends on time and place, computed once per frame.
///
/// A star's light goes through three steps on its way to the screen:
/// [`Astrometry::parallax`] (where it is, seen from here),
/// [`SkyFrame::apparent`] (bent by the Sun, shifted by aberration) and
/// [`SkyFrame::observed`] (turned into the local frame and refracted).
#[derive(Clone, Copy, Debug)]
pub struct SkyFrame {
    pub jd_utc: f64,
    /// Where the sky is seen from.
    pub observer: Observer,
    /// The instant on every time scale, and where Earth's rotation came from.
    pub times: TimeScales,
    /// Julian years (TT) since J2000.0, for proper motion.
    pub years_since_j2000: f64,
    /// Local apparent sidereal time, radians.
    pub lst: f64,
    /// ICRS → true equator and equinox of date (bias, precession, nutation).
    pub npb: Mat3,
    /// True equator and equinox of date → ENU (Earth rotation, polar
    /// motion, the observer's place).
    pub eq_to_enu: Mat3,
    /// ICRS → ENU (the product of the two above).
    pub icrs_to_enu: Mat3,
    /// Parallax, light bending and aberration for this instant and place.
    pub astrometry: Astrometry,
    /// Refraction by the air; [`Refraction::NONE`] for an airless sky.
    pub refraction: Refraction,
    /// True when the Earth's position came from the ephemeris, false when
    /// from mean orbital elements (no ephemeris, or a date outside it).
    pub from_ephemeris: bool,
}

impl SkyFrame {
    /// `eop` may be empty, in which case Earth's rotation comes from the
    /// Delta T model and polar motion is taken as zero. `air` is `None`
    /// for a sky without refraction. Without an `ephemeris` covering the
    /// date, the Earth's orbit comes from mean elements (0.02″ in
    /// aberration).
    pub fn new(
        jd_utc: f64,
        observer: &Observer,
        eop: &EarthOrientation,
        air: Option<&Atmosphere>,
        ephemeris: Option<&dyn Ephemeris>,
    ) -> Self {
        let times = TimeScales::from_utc(jd_utc, eop);
        let pe = pole_and_equinox(times.tt);
        let gast = apparent_sidereal_time(times.ut1, times.tt, &pe);
        let polar = polar_motion(times.xp, times.yp, times.tt);
        // The crust frame's x axis points at the Greenwich meridian, so the
        // observer's longitude takes the place of sidereal time here.
        let crust_to_enu = equatorial_to_enu(observer.longitude, observer.latitude);
        let eq_to_enu = crust_to_enu * polar * Mat3::rot_z(gast);

        // The observer's place and its velocity from the Earth's rotation
        // (up to 0.46 km/s, which gives up to 0.3″ of diurnal aberration),
        // carried from the rotating frame into ICRS axes.
        let rotating_to_icrs = (Mat3::rot_z(gast) * pe.npb).transpose();
        let r = polar.transpose() * observer.geocentric_km();
        let v = Vec3::new(-EARTH_ROTATION_RATE * r.y, EARTH_ROTATION_RATE * r.x, 0.0);
        let earth = ephemeris.and_then(|e| EarthState::from_ephemeris(e, times.tdb));
        let from_ephemeris = earth.is_some();
        let earth = earth.unwrap_or_else(|| EarthState::approximate(times.tdb));
        let astrometry = Astrometry::new(&earth, rotating_to_icrs * r, rotating_to_icrs * v);

        Self {
            jd_utc,
            observer: *observer,
            times,
            years_since_j2000: years_since_j2000(times.tt),
            lst: (gast + observer.longitude).rem_euclid(TAU),
            npb: pe.npb,
            eq_to_enu,
            icrs_to_enu: eq_to_enu * pe.npb,
            astrometry,
            refraction: air.map_or(Refraction::NONE, Refraction::new),
            from_ephemeris,
        }
    }

    /// Apparent direction, in ICRS axes, of an astrometric one: bent by the
    /// Sun and shifted by aberration. `npb` turns it into apparent right
    /// ascension and declination of date.
    pub fn apparent(&self, astrometric: Vec3) -> Vec3 {
        self.astrometry.apparent(astrometric)
    }

    /// Where an astrometric direction is seen in the local sky (ENU), after
    /// aberration, light bending and refraction.
    pub fn observed(&self, astrometric: Vec3) -> Vec3 {
        self.refraction.refract(self.icrs_to_enu * self.apparent(astrometric))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::{J2000, jd_from_calendar};
    use std::f64::consts::FRAC_PI_2;

    const EPS: f64 = 1e-12;

    fn altaz_of_radec(ra: f64, dec: f64, lst: f64, lat: f64) -> (f64, f64) {
        altaz_from_enu(equatorial_to_enu(lst, lat) * Vec3::from_spherical(ra, dec))
    }

    #[test]
    fn celestial_pole_sits_at_the_latitude_due_north() {
        for lat_deg in [-60.0f64, -5.0, 19.0, 51.5, 89.0] {
            let lat = lat_deg.to_radians();
            let (alt, az) = altaz_from_enu(equatorial_to_enu(1.234, lat) * Vec3::new(0.0, 0.0, 1.0));
            assert!((alt - lat).abs() < EPS);
            if lat_deg < 89.0 {
                assert!(az.abs() < EPS || (az - TAU).abs() < EPS, "az {az}");
            }
        }
    }

    #[test]
    fn meridian_transit() {
        // A star with RA equal to the sidereal time is on the meridian.
        let lat = 40f64.to_radians();
        let (alt, az) = altaz_of_radec(2.0, 10f64.to_radians(), 2.0, lat);
        assert!((alt - 60f64.to_radians()).abs() < EPS);
        assert!((az - TAU / 2.0).abs() < EPS, "south, got {az}");

        let (alt, az) = altaz_of_radec(2.0, 70f64.to_radians(), 2.0, lat);
        assert!((alt - 60f64.to_radians()).abs() < EPS);
        assert!(az.abs() < EPS || (az - TAU).abs() < EPS, "north, got {az}");
    }

    #[test]
    fn stars_rise_in_the_east() {
        // Six hours before transit, an equatorial star is on the east point.
        let (alt, az) = altaz_of_radec(3.0, 0.0, 3.0 - FRAC_PI_2, 0.7);
        assert!(alt.abs() < EPS);
        assert!((az - FRAC_PI_2).abs() < EPS, "az {az}");
    }

    #[test]
    fn altaz_round_trip() {
        let (alt, az) = altaz_from_enu(enu_from_altaz(0.3, 4.0));
        assert!((alt - 0.3).abs() < EPS && (az - 4.0).abs() < EPS);
    }

    #[test]
    fn sirius_from_greenwich() {
        // Sirius at 2026-01-15 22:00 UTC from Greenwich, checked against the
        // spherical-astronomy formulas for altitude and hour angle.
        let obs = Observer::from_degrees(51.4769, -0.0005);
        let jd = jd_from_calendar(2026, 1, 15.0 + 22.0 / 24.0);
        let f = SkyFrame::new(jd, &obs, &EarthOrientation::default(), None, None);
        let sirius = Vec3::from_spherical(
            (6.0 + 45.0 / 60.0 + 8.917 / 3600.0) * TAU / 24.0,
            -(16.0 + 42.0 / 60.0 + 58.02 / 3600.0f64).to_radians(),
        );
        let (alt, az) = altaz_from_enu(f.icrs_to_enu * sirius);
        let (ra, dec) = (f.npb * sirius).to_spherical();
        let h = f.lst - ra;
        let sin_alt = obs.latitude.sin() * dec.sin() + obs.latitude.cos() * dec.cos() * h.cos();
        // 1e-9: polar motion's tiny s' term is in the matrix, not the formula.
        assert!((alt - sin_alt.asin()).abs() < 1e-9);
        let az_formula = (-dec.cos() * h.sin())
            .atan2(obs.latitude.cos() * dec.sin() - obs.latitude.sin() * dec.cos() * h.cos())
            .rem_euclid(TAU);
        assert!((az - az_formula).abs() < 1e-9);
        // Sirius transits near 23:00 local time in mid January, low in the south.
        assert!(alt > 15f64.to_radians() && alt < 22f64.to_radians(), "alt {}", alt.to_degrees());
        assert!(az > 150f64.to_radians() && az < 180f64.to_radians(), "az {}", az.to_degrees());
    }

    #[test]
    fn years_and_delta_t_at_j2000() {
        // Without IERS data the given time is UT1; TT is about a minute later.
        let f = SkyFrame::new(J2000, &Observer::from_degrees(0.0, 0.0), &EarthOrientation::default(), None, None);
        assert!(f.years_since_j2000.abs() < 3e-6);
        assert!((60.0..70.0).contains(&f.times.delta_t), "{}", f.times.delta_t);
    }

    #[test]
    fn places_on_the_ellipsoid() {
        let equator = Observer::from_degrees(0.0, 0.0).geocentric_km();
        assert!((equator - Vec3::new(6378.137, 0.0, 0.0)).length() < 1e-9);
        let pole = Observer::from_degrees(90.0, 0.0).at_height(1000.0).geocentric_km();
        assert!((pole.z - 6_357.752_314).abs() < 1e-6 && pole.x.abs() < 1e-9, "{pole:?}");
        let east = Observer::from_degrees(0.0, 90.0).geocentric_km();
        assert!((east.y - 6378.137).abs() < 1e-9);
        assert_eq!(Observer::from_degrees(0.0, 0.0).at_height(f64::NAN).height, 0.0);
    }

    #[test]
    fn the_equator_moves_at_465_metres_per_second() {
        let eop = EarthOrientation::default();
        let at =
            |lat: f64| SkyFrame::new(J2000, &Observer::from_degrees(lat, 30.0), &eop, None, None).astrometry.velocity;
        let km_s = (at(0.0) - at(90.0)).length() * crate::astrometry::C_KM_S;
        assert!((km_s - 0.4651).abs() < 2e-4, "{km_s}");
    }

    #[test]
    fn refraction_lifts_what_is_near_the_horizon() {
        let eop = EarthOrientation::default();
        let obs = Observer::from_degrees(51.5, 0.0);
        let air = Atmosphere::standard(0.0);
        let dry = SkyFrame::new(J2000, &obs, &eop, None, None);
        let wet = SkyFrame::new(J2000, &obs, &eop, Some(&air), None);
        // A direction 0.2° above the true horizon is seen about 0.45° higher.
        let low = dry.icrs_to_enu.transpose() * enu_from_altaz(0.2f64.to_radians(), 1.0);
        let lift = altaz_from_enu(wet.observed(low)).0 - altaz_from_enu(dry.observed(low)).0;
        assert!((0.4..0.55).contains(&lift.to_degrees()), "{}", lift.to_degrees());
        // Without air, observed is just apparent turned into the local frame.
        let p = Vec3::from_spherical(2.0, 0.4);
        assert!((dry.observed(p) - dry.icrs_to_enu * dry.apparent(p)).length() < 1e-15);
    }
}
