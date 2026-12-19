// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The app's state: where the observer is, when it is, what the camera
//! shows, and what is selected. Each frame it is turned into a
//! `sky_render::Scene`.

use crate::aim::{self, Glide};
use anyhow::{Result, anyhow, bail};
use sky_catalog::{DeepSky, Found, SearchIndex, SkyData, Star, SurfaceMaps};
use sky_core::astrometry::AU_KM;
use sky_core::earth::ARCSEC;
use sky_core::frames::altaz_from_enu;
use sky_core::time::{DateTime, RotationSource, SECONDS_PER_DAY, now_jd};
use sky_core::{Atmosphere, Body, Ephemeris, Mat3, Observer, SkyFrame, Vec3};
use sky_ephem::{BodyView, EPHEMERIS_FILE, MOONS_FILE, Moon, MoonEphemeris, MoonView, Spk, solar_system};
use sky_plan::Instrument;
use sky_render::{Camera, Scene, Selection, Toggles};
use sky_ui::chrome::{Nameplate, Readout, Site};
use sky_ui::format::Zone;
use sky_ui::search::SearchRow;
use sky_ui::settings::{ClockStyle, DateStyle, Experience, Formats, Settings};
use sky_ui::timebar::{MULTIPLIERS, Pace, Running, TimeBarView};
use std::collections::BTreeSet;
use std::path::Path;
use std::time::Instant;

/// How many results the search list shows.
pub const SEARCH_ROWS: usize = 8;

/// Everything loaded from the sky-data folder.
pub struct Sky {
    pub data: SkyData,
    /// JPL DE440 for the Sun, Moon and planets; None if the file is missing
    /// or unreadable (a warning says why).
    pub ephemeris: Option<Spk>,
    /// The planets' major moons (JPL, refitted); None without moons.bin.
    pub moons: Option<MoonEphemeris>,
    /// Every name in the data, for the search box and `--look`.
    pub index: SearchIndex,
    /// The surfaces of the Moon and planets that have maps.
    pub maps: SurfaceMaps,
    /// The glow of the Milky Way, if the sky data holds it.
    pub milky_way: Option<sky_catalog::SurfaceMap>,
    /// Photographs of deep-sky objects, if the sky data holds them.
    pub photos: Vec<sky_catalog::Photo>,
    /// Each constellation's figure: the middle of its stars (ICRS) and
    /// how far its farthest star is from there, radians. None for a
    /// constellation without a figure.
    pub figures: Vec<Option<(Vec3, f64)>>,
    /// Towns and cities for the place search, read when first wanted.
    pub places: crate::places::PlaceList,
}

impl Sky {
    pub fn load(dir: &Path) -> Result<Self> {
        let mut data = SkyData::load(dir)?;
        let ephemeris = match Spk::load(&dir.join(EPHEMERIS_FILE)) {
            Ok(spk) => Some(spk),
            Err(e) => {
                data.warnings.push(format!(
                    "no Sun, Moon or planets ({e}); build {EPHEMERIS_FILE} with: python tools/pipeline/skydata.py all"
                ));
                None
            }
        };
        let (maps, problems) = sky_catalog::load_maps(dir);
        data.warnings.extend(problems);
        let (milky_way, problem) = sky_catalog::load_milky_way(dir);
        data.warnings.extend(problem);
        let (photos, problems) = sky_catalog::load_photos(dir);
        data.warnings.extend(problems);
        let path = dir.join(MOONS_FILE);
        let moons = match MoonEphemeris::load(&path) {
            Ok(m) => Some(m),
            Err(_) if !path.exists() => {
                data.warnings.push(format!(
                    "no moons of the planets; build {MOONS_FILE} with: python tools/pipeline/skydata.py moons"
                ));
                None
            }
            Err(e) => {
                data.warnings.push(format!("no moons of the planets: {e}"));
                None
            }
        };
        let mut sky = Self::new(data, ephemeris);
        sky.maps = maps;
        sky.milky_way = milky_way;
        sky.photos = photos;
        sky.moons = moons;
        sky.places = crate::places::PlaceList::new(dir.to_path_buf());
        Ok(sky)
    }

    pub fn new(data: SkyData, ephemeris: Option<Spk>) -> Self {
        let index = SearchIndex::new(&data);
        let figures = figures(&data);
        Self {
            data,
            ephemeris,
            moons: None,
            index,
            maps: SurfaceMaps::new(),
            milky_way: None,
            photos: Vec::new(),
            figures,
            places: crate::places::PlaceList::default(),
        }
    }

    pub fn ephemeris(&self) -> Option<&dyn Ephemeris> {
        self.ephemeris.as_ref().map(|e| e as &dyn Ephemeris)
    }
}

/// The middle of each constellation's figure and its reach.
fn figures(data: &SkyData) -> Vec<Option<(Vec3, f64)>> {
    let index = data.hip_index();
    data.constellations
        .iter()
        .map(|c| {
            let members: BTreeSet<u32> = c.lines.iter().flatten().copied().collect();
            let dirs: Vec<Vec3> = members
                .iter()
                .filter_map(|h| index.get(h).and_then(|&i| data.catalog.stars.get(i)))
                .map(|s| Vec3::from_f32(s.dir))
                .collect();
            let sum = dirs.iter().fold(Vec3::default(), |a, &d| a + d);
            if sum.length() < 1e-9 {
                return None;
            }
            let centre = sum.normalize();
            Some((centre, dirs.iter().map(|d| d.angle_to(centre)).fold(0.0, f64::max)))
        })
        .collect()
}

/// What is selected when `found` is chosen: constellations are turned to
/// but not selected.
pub fn selection_of(found: Found) -> Option<Selection> {
    match found {
        Found::Body(b) => Some(Selection::Body(b)),
        Found::Moon(m) => Some(Selection::Moon(m)),
        Found::Star(i) => Some(Selection::Star(i)),
        Found::DeepSky(i) => Some(Selection::DeepSky(i)),
        Found::Constellation(_) => None,
    }
}

pub fn found_of(selection: Selection) -> Found {
    match selection {
        Selection::Body(b) => Found::Body(b),
        Selection::Moon(m) => Found::Moon(m),
        Selection::Star(i) => Found::Star(i),
        Selection::DeepSky(i) => Found::DeepSky(i),
    }
}

/// Where `found` is seen in the local sky now (east-north-up, refracted
/// if refraction is on). None for the Sun, Moon or a planet without an
/// ephemeris for the date.
pub fn seen(found: Found, sky: &Sky, frame: &SkyFrame, bodies: &[BodyView]) -> Option<Vec3> {
    let data = &sky.data;
    match found {
        Found::Body(b) => bodies.iter().find(|v| v.body() == b).map(|v| v.observed),
        Found::Moon(m) => moon_views(sky, frame, bodies).into_iter().find(|v| v.moon == m).map(|v| v.observed),
        Found::Star(i) => {
            let star = data.catalog.stars.get(i)?;
            let years = frame.years_since_j2000 + (2000.0 - data.catalog.epoch);
            Some(frame.observed(star.astrometric(years, &frame.astrometry)))
        }
        Found::DeepSky(i) => data.deep_sky.get(i).map(|d| frame.observed(Vec3::from_f32(d.dir))),
        Found::Constellation(i) => sky.figures.get(i).copied().flatten().map(|(centre, _)| frame.observed(centre)),
    }
}

/// How wide `found` is on the sky, radians, where that is worth fitting
/// the view to: a constellation's figure, a galaxy or nebula, the disc of
/// the Sun, the Moon or a planet (with Saturn's rings).
fn extent(found: Found, sky: &Sky, bodies: &[BodyView]) -> Option<f64> {
    match found {
        Found::Constellation(i) => sky.figures.get(i).copied().flatten().map(|(_, reach)| 2.0 * reach),
        Found::DeepSky(i) => sky.data.deep_sky.get(i).map(|d| f64::from(d.major).max(0.0) / 60.0).map(f64::to_radians),
        Found::Body(b) => bodies.iter().find(|v| v.body() == b).map(|v| {
            let reach = if b == Body::Saturn {
                sky_ephem::physical::RINGS_OUTER_KM / sky_ephem::physical::equatorial_radius_km(Body::Saturn)
            } else {
                1.0
            };
            2.0 * v.angular_radius * reach
        }),
        Found::Moon(_) | Found::Star(_) => None,
    }
}

/// A disc fills this share of a close-up's height.
const CLOSE_UP_DISC: f64 = 0.4;
/// How fast a spinning planet turns: once in twenty seconds.
const SPIN_RATE: f64 = std::f64::consts::TAU / 20.0;

/// The rotation by `angle` (radians, counter-clockwise looking down the
/// axis at the origin) about the unit vector `axis`: Rodrigues' formula.
fn rotation_about(axis: Vec3, angle: f64) -> Mat3 {
    let k = axis.normalize();
    let (s, c) = angle.sin_cos();
    let t = 1.0 - c;
    Mat3::from_row_vectors(
        Vec3::new(t * k.x * k.x + c, t * k.x * k.y - s * k.z, t * k.x * k.z + s * k.y),
        Vec3::new(t * k.x * k.y + s * k.z, t * k.y * k.y + c, t * k.y * k.z - s * k.x),
        Vec3::new(t * k.x * k.z - s * k.y, t * k.y * k.z + s * k.x, t * k.z * k.z + c),
    )
}

/// A followed planet at least this share of the view's height across
/// turns under a drag, instead of the sky moving.
const TURNABLE_SHARE: f64 = 0.2;
/// Zoomed all the way in to a planet smaller than the sky's narrowest
/// field, its disc fills this share of the view's height.
const CLOSEST_DISC: f64 = 0.8;

/// The narrowest field zooming in reaches: the sky's ten arcseconds, or,
/// with a smaller planet selected, as close as its disc filling most of the
/// view: Pluto's, a tenth of an arcsecond across, then shows its New
/// Horizons map.
fn zoom_floor(selected: Option<Selection>, bodies: &[BodyView]) -> f64 {
    use sky_render::camera::{CLOSEST_FOV_DEG, MIN_FOV_DEG};
    let sky = MIN_FOV_DEG.to_radians();
    match selected {
        Some(Selection::Body(body)) => bodies
            .iter()
            .find(|v| v.body() == body)
            .map_or(sky, |v| (2.0 * v.angular_radius / CLOSEST_DISC).clamp(CLOSEST_FOV_DEG.to_radians(), sky)),
        _ => sky,
    }
}
/// A star's close-up: itself among its near neighbours.
const CLOSE_UP_STAR_DEG: f64 = 1.0;

/// The field of view, radians, that shows `found` close up: a disc (with
/// Saturn's rings) across 40% of the view, a galaxy, cluster, nebula or
/// constellation filling it, a star among its neighbours, and a planet's
/// moon at the sky's narrowest field.
fn close_up(found: Found, sky: &Sky, bodies: &[BodyView]) -> f64 {
    let star = CLOSE_UP_STAR_DEG.to_radians();
    let fov = match found {
        Found::Body(_) => extent(found, sky, bodies).map_or(star, |e| e / CLOSE_UP_DISC),
        Found::Moon(_) => 0.0,
        Found::Star(_) => star,
        Found::DeepSky(_) | Found::Constellation(_) => {
            extent(found, sky, bodies).filter(|&e| e > 0.0).map_or(star, |e| 1.4 * e)
        }
    };
    // A planet smaller than the sky's narrowest field is framed as the
    // others are: Pluto across 40% of the view.
    let closest = match found {
        Found::Body(_) => sky_render::camera::CLOSEST_FOV_DEG,
        _ => sky_render::camera::MIN_FOV_DEG,
    };
    fov.clamp(closest.to_radians(), 120f64.to_radians())
}

/// Julian dates outside this range are refused: the calendar code needs
/// JD ≥ 0, and precession is meaningless far beyond a few millennia.
const JD_RANGE: (f64, f64) = (0.0, 5_373_484.5); // −4712 .. 9999

/// The speeds, slowest first: 1, 2, 4 and 8 of each pace, in simulated
/// seconds per real second.
fn speeds() -> impl DoubleEndedIterator<Item = f64> {
    Pace::ALL.into_iter().flat_map(|pace| MULTIPLIERS.into_iter().map(move |m| f64::from(m) * pace.seconds()))
}

/// Simulated time. Real time by default; can run faster, backwards or
/// stop. Its rate is never zero: pausing is apart from it, so time runs on
/// at the same speed when it starts again.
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

    /// Pauses, or runs time the way asked at the speed it has.
    pub fn run(&mut self, running: Running) {
        self.rebase();
        match running {
            Running::Paused => self.paused = true,
            Running::Forward => (self.paused, self.rate) = (false, self.rate.abs()),
            Running::Backward => (self.paused, self.rate) = (false, -self.rate.abs()),
        }
    }

    pub fn running(&self) -> Running {
        match (self.paused, self.rate < 0.0) {
            (true, _) => Running::Paused,
            (false, true) => Running::Backward,
            (false, false) => Running::Forward,
        }
    }

    /// Sets the speed, keeping the way time runs.
    pub fn set_speed(&mut self, multiplier: u32, pace: Pace) {
        self.rebase();
        self.rate = f64::from(multiplier.max(1)).copysign(self.rate) * pace.seconds();
    }

    /// The speed: so many of a pace each second.
    pub fn speed(&self) -> (u32, Pace) {
        let r = self.rate.abs();
        let pace = Pace::ALL.into_iter().rev().find(|p| p.seconds() <= r * (1.0 + 1e-9)).unwrap_or(Pace::Second);
        ((r / pace.seconds()).round().max(1.0) as u32, pace)
    }

    /// The next speed up, through the speeds backwards to the speeds
    /// forwards: from 1 second backwards, faster is 1 second forwards.
    pub fn faster(&mut self) {
        self.rebase();
        let mut ladder = speeds().rev().map(|r| -r).chain(speeds());
        self.rate = ladder.find(|&r| r > self.rate).unwrap_or(self.rate);
    }

    pub fn slower(&mut self) {
        self.rebase();
        let ladder = speeds().rev().map(|r| -r).chain(speeds());
        self.rate = ladder.rev().find(|&r| r < self.rate).unwrap_or(self.rate);
    }

    /// Moves the clock to `jd`, running on from there as before.
    pub fn set_jd(&mut self, jd: f64) {
        self.rebase();
        self.base_jd = jd.clamp(JD_RANGE.0, JD_RANGE.1);
    }

    pub fn step_days(&mut self, days: f64) {
        self.rebase();
        self.base_jd = (self.base_jd + days).clamp(JD_RANGE.0, JD_RANGE.1);
    }

    /// Simulated seconds each real second: zero while paused.
    pub fn rate(&self) -> f64 {
        if self.paused { 0.0 } else { self.rate }
    }

    /// True when the sky moves fast enough to need continuous redraws.
    pub fn is_fast(&self) -> bool {
        self.rate().abs() >= 60.0
    }

    pub fn describe_rate(&self) -> String {
        if self.paused {
            return "paused".into();
        }
        let sign = if self.rate < 0.0 { "−" } else { "" };
        let text = match self.speed() {
            (m, Pace::Second) => format!("{m}×"),
            (m, pace) => format!("{m} {}/s", pace.short()),
        };
        format!("{sign}{text}")
    }
}

pub struct ViewState {
    /// Everything the settings hold, as in effect now: the files' values,
    /// changed by the command line and by the user since.
    pub settings: Settings,
    pub camera: Camera,
    pub clock: Clock,
    pub selected: Option<Selection>,
    /// The time zone named in the profile.
    pub zone: Zone,
    /// A move of the view under way.
    pub glide: Option<Glide>,
    /// The view keeps the selected object in the middle as the sky turns.
    pub tracking: bool,
    /// The narrowest field zooming in reaches now, radians: see
    /// `zoom_floor`.
    pub zoom_floor: f64,
    /// The followed planet, turned by hand to look round it: a rotation in
    /// view space (x right, y up, z toward the viewer). See `turn_by`.
    pub turn: Option<(Body, Mat3)>,
    /// The turned planet spins about its own axis: when it last moved.
    pub spin: Option<Instant>,
}

impl ViewState {
    pub fn new(settings: Settings) -> Self {
        let zone = Zone::from_setting(&settings.profile.home.time_zone);
        let mut view = Self {
            camera: Camera::from_degrees(0.0, 0.0, 60.0),
            settings,
            clock: Clock::real_time(),
            selected: None,
            zone,
            glide: None,
            tracking: false,
            zoom_floor: sky_render::camera::MIN_FOV_DEG.to_radians(),
            turn: None,
            spin: None,
        };
        view.camera = view.start_camera();
        view
    }

    /// Turns the view to `found`, gliding there unless motion is reduced,
    /// and opening the field if it is too narrow to show all of it.
    /// Returns false if it cannot be placed (no ephemeris for the date).
    pub fn aim(&mut self, found: Found, sky: &Sky, frame: &SkyFrame, bodies: &[BodyView], now: Instant) -> bool {
        let fit = extent(found, sky, bodies).map_or(0.0, |e| (1.4 * e).min(120f64.to_radians()));
        let fov = self.camera.fov.max(fit);
        self.glide_to(found, fov, sky, frame, bodies, now)
    }

    /// Goes close to `found`: turns the view to it and zooms in or out to
    /// its close-up (`close_up`), then tracks it, as so near the sky turns
    /// it out of view in seconds. Returns false if it cannot be placed.
    pub fn visit(&mut self, found: Found, sky: &Sky, frame: &SkyFrame, bodies: &[BodyView], now: Instant) -> bool {
        let fov = close_up(found, sky, bodies);
        self.tracking = self.glide_to(found, fov, sky, frame, bodies, now);
        self.tracking
    }

    fn glide_to(
        &mut self,
        found: Found,
        fov: f64,
        sky: &Sky,
        frame: &SkyFrame,
        bodies: &[BodyView],
        now: Instant,
    ) -> bool {
        let Some(to) = seen(found, sky, frame, bodies) else { return false };
        if self.settings.interface.reduced_motion {
            self.camera = aim::pointed(to, fov, self.camera.azimuth);
            self.glide = None;
        } else {
            self.glide = Some(Glide::new(&self.camera, found, to, fov, now));
        }
        true
    }

    /// Moves the camera for this frame: along a glide under way, or with
    /// the tracked object. Returns true while a glide is under way.
    pub fn steer(&mut self, sky: &Sky, frame: &SkyFrame, bodies: &[BodyView], now: Instant) -> bool {
        if self.tracking && self.selected.is_none() {
            self.tracking = false;
        }
        self.zoom_floor = zoom_floor(self.selected, bodies);
        // A turn belongs to the planet followed; it ends with following.
        if self.turn.is_some_and(|(b, _)| !self.tracking || self.selected != Some(Selection::Body(b))) {
            self.turn = None;
        }
        if self.turn.is_none() {
            self.spin = None;
        }
        if let (Some(last), Some((body, turn))) = (self.spin, self.turn) {
            self.spin = Some(now);
            let seconds = now.saturating_duration_since(last).as_secs_f64().min(0.25);
            // About its own axis, as it truly turns, wherever the hand has
            // tipped that axis: its north pole in view space, turned.
            if let Some(o) = sky_ephem::map_orientation(body, frame.times.tdb) {
                let pole = turn * (self.camera.enu_to_view() * (frame.icrs_to_enu * o.z));
                self.turn = Some((body, rotation_about(pole, SPIN_RATE * seconds) * turn));
            }
        }
        if let Some(glide) = self.glide {
            match seen(glide.target, sky, frame, bodies) {
                Some(to) => {
                    let (camera, done) = glide.camera_at(&self.camera, to, now);
                    self.camera = camera;
                    if done {
                        self.glide = None;
                    }
                }
                None => self.glide = None,
            }
            return self.glide.is_some();
        }
        if self.tracking
            && let Some(to) = self.selected.and_then(|s| seen(found_of(s), sky, frame, bodies))
        {
            self.camera = aim::pointed(to, self.camera.fov, self.camera.azimuth);
        }
        false
    }

    /// A click on the sky picked `picked`, or nothing. It selects what it
    /// picked, and the view lets go of what it was following. But a click
    /// on the object being followed, or on empty sky, leaves it followed:
    /// up close the sky crosses the view in under a second (Pluto's field
    /// in a hundredth), so letting go would lose the object at once. The
    /// nameplate's close button and Esc still deselect.
    pub fn clicked(&mut self, picked: Option<Selection>) {
        if self.tracking && (picked.is_none() || picked == self.selected) {
            return;
        }
        self.selected = picked;
        self.take_view();
    }

    /// The followed planet a drag turns, with its angular radius: one
    /// followed (not the Sun), and large in the view, at least a fifth of
    /// its height across. Otherwise a drag moves the sky.
    pub fn turnable(&self, bodies: &[BodyView]) -> Option<(Body, f64)> {
        let Some(Selection::Body(body)) = self.selected else { return None };
        if !self.tracking || self.glide.is_some() || body == Body::Sun {
            return None;
        }
        let v = bodies.iter().find(|v| v.body() == body)?;
        (2.0 * v.angular_radius >= TURNABLE_SHARE * self.camera.fov).then_some((body, v.angular_radius))
    }

    /// Turns `body`, of angular radius `radius`, by a drag of (dx, dy)
    /// pixels in a view `height` pixels tall: the surface under the
    /// pointer follows it, a drag across its radius turning it a radian.
    pub fn turn_by(&mut self, body: Body, radius: f64, dx: f64, dy: f64, height: f64) {
        let radius_px = radius * self.camera.proj_scale() * height / 2.0;
        let (yaw, pitch) = (dx / radius_px.max(1.0), dy / radius_px.max(1.0));
        // Rotations of the globe (not of the frame): about the view's y
        // axis, so its face moves right; about its x axis, so it moves down.
        let drag = Mat3::rot_x(-pitch) * Mat3::rot_y(-yaw);
        let before = self.turn.filter(|(b, _)| *b == body).map_or(Mat3::IDENTITY, |(_, r)| r);
        self.turn = Some((body, drag * before));
    }

    /// Starts or stops the followed planet spinning about its own axis,
    /// turned by hand (lit from the front) if it was not. Returns whether it
    /// spins now.
    pub fn toggle_spin(&mut self, bodies: &[BodyView], now: Instant) -> bool {
        if self.spin.take().is_some() {
            return false;
        }
        let Some((body, _)) = self.turnable(bodies) else { return false };
        if self.turn.is_none_or(|(b, _)| b != body) {
            self.turn = Some((body, Mat3::IDENTITY));
        }
        self.spin = Some(now);
        true
    }

    /// The user has taken the view: any glide and tracking stop.
    pub fn take_view(&mut self) {
        self.glide = None;
        self.tracking = false;
    }

    /// Zooms by `factor`, during a glide too. Zooming in stops at the
    /// floor; a field already narrower (the selection has changed since)
    /// stays until zooming out.
    pub fn zoom(&mut self, factor: f64) {
        let floor = self.zoom_floor.min(self.camera.fov);
        let factor = factor.max(floor / self.camera.fov);
        self.camera.zoom(factor);
        if let Some(glide) = &mut self.glide {
            glide.zoom(factor);
        }
    }

    /// Starts or stops tracking the selected object; starting turns the
    /// view to it first. Returns whether it is now tracked.
    pub fn toggle_tracking(&mut self, sky: &Sky, frame: &SkyFrame, bodies: &[BodyView], now: Instant) -> bool {
        match self.selected {
            Some(selected) if !self.tracking => {
                self.tracking = self.aim(found_of(selected), sky, frame, bodies, now);
            }
            _ => self.tracking = false,
        }
        self.tracking
    }

    /// Where the view starts, and where Home returns to.
    pub fn start_camera(&self) -> Camera {
        let v = &self.settings.view;
        Camera::from_degrees(v.azimuth, v.altitude, v.fov)
    }

    pub fn observer(&self) -> Observer {
        let home = &self.settings.profile.home;
        Observer::from_degrees(home.latitude, home.longitude).at_height(home.elevation)
    }

    pub fn formats(&self) -> &Formats {
        &self.settings.profile.formats
    }

    pub fn experience(&self) -> Experience {
        self.settings.profile.you.experience
    }

    pub fn toggles(&self) -> Toggles {
        let d = &self.settings.display;
        Toggles {
            stars: d.stars,
            deep_sky: d.deep_sky,
            milky_way: d.milky_way,
            photos: d.deep_sky_photos,
            deep_sky_names: d.deep_sky_names,
            planets: d.planets,
            sun_and_moon: d.sun_and_moon,
            star_names: d.star_names,
            constellation_names: d.constellation_names,
            planet_names: d.planet_names,
            compass: d.compass,
            ground: d.ground,
            altaz_grid: d.altaz_grid,
            equatorial_grid: d.equatorial_grid,
            figures: d.constellations,
            boundaries: d.boundaries,
            atmosphere: d.atmosphere,
        }
    }

    /// Reloads the time zone if the profile names a different one.
    pub fn sync_zone(&mut self) {
        if self.zone.setting != self.settings.profile.home.time_zone {
            self.zone = Zone::from_setting(&self.settings.profile.home.time_zone);
        }
    }

    pub fn sky_frame(&self, sky: &Sky) -> SkyFrame {
        let observer = self.observer();
        let air = self.settings.display.refraction.then(|| Atmosphere::standard(observer.height));
        SkyFrame::new(self.clock.jd(), &observer, &sky.data.earth, air.as_ref(), sky.ephemeris())
    }

    /// The Sun, Moon and planets for this frame; empty without an
    /// ephemeris for the date.
    /// With moons.bin, the giant planets are at their centres rather than
    /// their systems' barycentres.
    pub fn bodies(&self, sky: &Sky, frame: &SkyFrame) -> Vec<BodyView> {
        let mut bodies = sky.ephemeris().map(|e| solar_system(frame, e)).unwrap_or_default();
        if let Some(moons) = &sky.moons {
            sky_ephem::centre_planets(frame, moons, &mut bodies);
        }
        bodies
    }

    /// Everything the renderer needs for one frame.
    pub fn scene<'a>(
        &'a self,
        sky: &'a Sky,
        frame: &'a SkyFrame,
        bodies: &'a [BodyView],
        moons: &'a [MoonView],
    ) -> Scene<'a> {
        let d = &self.settings.display;
        Scene {
            data: &sky.data,
            frame,
            bodies,
            moons,
            camera: &self.camera,
            toggles: self.toggles(),
            star_brightness: d.star_brightness,
            star_saturation: d.star_saturation.clamp(0.0, 1.0),
            selected: self.selected,
            sky_quality: self.settings.sky_quality(),
            name_depth: self.experience().name_depth(),
            turn: self.turn,
        }
    }
}

/// The planets' major moons as seen, from the planets as seen; empty
/// without moons.bin or outside the years it covers.
pub fn moon_views(sky: &Sky, frame: &SkyFrame, bodies: &[BodyView]) -> Vec<MoonView> {
    match (&sky.moons, sky.ephemeris()) {
        (Some(moons), Some(ephemeris)) => sky_ephem::moon_views(frame, moons, ephemeris, bodies),
        _ => Vec::new(),
    }
}

/// Points the camera at whatever `query` names in full, as the search
/// box finds it: the Sun, Moon or a planet; a star by IAU name, Bayer or
/// Flamsteed designation or HIP number; a galaxy, cluster or nebula; or a
/// constellation. Selects it, unless it is a constellation. Returns its
/// altitude in degrees.
pub fn look_at(view: &mut ViewState, sky: &Sky, query: &str) -> Result<f64> {
    let q = query.trim();
    let Some(found) = sky.index.find(q) else {
        let near: Vec<String> = sky.index.search(q, 3).into_iter().map(|h| h.name).collect();
        if near.is_empty() {
            bail!("nothing in the sky is called '{q}'");
        }
        bail!("nothing in the sky is called '{q}'; did you mean {}?", near.join(", or "));
    };
    let frame = view.sky_frame(sky);
    let bodies = view.bodies(sky, &frame);
    let to = seen(found, sky, &frame, &bodies).ok_or_else(|| match (found, &sky.ephemeris) {
        (Found::Body(b), None) => anyhow!("{} needs {EPHEMERIS_FILE}", b.name()),
        (Found::Moon(m), _) if sky.moons.is_none() => anyhow!("{} needs {MOONS_FILE}", m.name()),
        (Found::Moon(m), _) => anyhow!("{} cannot be placed on this date", m.name()),
        (Found::Body(b), Some(_)) => {
            anyhow!("the ephemeris does not cover this date, so {} cannot be placed", b.name())
        }
        _ => anyhow!("'{q}' cannot be placed"),
    })?;
    view.selected = selection_of(found);
    view.take_view();
    let (alt, az) = altaz_from_enu(to);
    view.camera.set(az, alt, view.camera.fov);
    Ok(alt.to_degrees())
}

/// What the site nameplate shows: the place, its coordinates, the local
/// date and time, and anything that makes the sky less than accurate.
pub fn site(view: &ViewState, sky: &Sky, frame: &SkyFrame, bodies: &[BodyView]) -> Site {
    let f = view.formats();
    let home = &view.settings.profile.home;
    let local = view.zone.local(frame.jd_utc);
    let utc = DateTime::from_jd(frame.jd_utc);
    let lst = frame.lst.to_degrees().rem_euclid(360.0) / 15.0;
    let lst = format!("{:02}h {:02}m", lst.floor() as u32, ((lst.fract() * 60.0).floor() as u32).min(59));
    let mut notes = Vec::new();
    if !view.settings.display.refraction {
        notes.push("Refraction off".to_string());
    }
    if !view.settings.display.atmosphere {
        notes.push("Daylight off".to_string());
    }
    if frame.times.source == RotationSource::Model {
        notes.push("Earth rotation from a model".to_string());
    }
    if let (Some(spk), true) = (&sky.ephemeris, bodies.is_empty()) {
        let (first, last) = spk.coverage();
        notes.push(format!(
            "No Sun, Moon or planets: the ephemeris covers {} to {}",
            DateTime::from_jd(first).year + 1,
            DateTime::from_jd(last).year
        ));
    }
    let rate = view.clock.describe_rate();
    Site {
        place: if home.name.trim().is_empty() { "Unnamed site".to_string() } else { home.name.clone() },
        coordinates: format!("{}  {}", f.latitude(home.latitude), f.longitude(home.longitude)),
        height: f.height(home.elevation),
        date: f.date(&local.time),
        time: f.time(&local.time, true),
        zone: local.zone_text(),
        detail: format!("UTC {} {}\nLocal sidereal time {lst}", f.date(&utc), f.time(&utc, true)),
        rate: (rate != "1×").then_some(rate),
        notes,
    }
}

/// What the time bar shows: how time runs, and the displayed moment on
/// the local clock.
pub fn time_bar(view: &ViewState, frame: &SkyFrame) -> TimeBarView {
    let f = view.formats();
    let local = view.zone.local(frame.jd_utc);
    let today = view.zone.local(now_jd()).time;
    let (multiplier, pace) = view.clock.speed();
    TimeBarView {
        running: view.clock.running(),
        multiplier,
        pace,
        date: f.date(&local.time),
        time: f.time(&local.time, true),
        zone: local.zone_text(),
        local: local.time,
        twelve_hour: f.clock == ClockStyle::H12,
        monday_first: f.date != DateStyle::MonthDay,
        today: (today.year, today.month, today.day),
    }
}

/// What something is called, shortly: "Jupiter", "Sirius", "Andromeda
/// Galaxy", "Orion".
pub(crate) fn name_of(found: Found, sky: &Sky) -> String {
    let data = &sky.data;
    match found {
        Found::Body(b) => b.name().to_string(),
        Found::Moon(m) => m.name().to_string(),
        Found::Star(i) => data.catalog.stars.get(i).map_or_else(String::new, |s| star_title(s, data)),
        Found::DeepSky(i) => data.deep_sky.get(i).map_or_else(String::new, deep_sky_title),
        Found::Constellation(i) => data.constellations.get(i).map_or_else(String::new, |c| c.name.clone()),
    }
}

/// The window title: the app's name and, when something is selected, what
/// it is and where.
pub fn title(view: &ViewState, sky: &Sky, frame: &SkyFrame, bodies: &[BodyView]) -> String {
    let data = &sky.data;
    let readout = match view.selected {
        Some(Selection::Star(i)) => {
            data.catalog.stars.get(i).map(|star| describe_star(star, data, frame, view.formats(), view.experience()))
        }
        Some(Selection::Body(b)) => bodies.iter().find(|v| v.body() == b).map(|v| {
            let place = data.constellation_at(v.sighting.geometric.normalize()).map(|c| c.name.as_str());
            describe_body(v, frame, place, view.formats(), view.experience())
        }),
        Some(Selection::DeepSky(i)) => {
            data.deep_sky.get(i).map(|d| describe_deep_sky(d, data, frame, view.formats(), view.experience()))
        }
        Some(Selection::Moon(m)) => moon_views(sky, frame, bodies)
            .into_iter()
            .find(|v| v.moon == m)
            .map(|v| format!("{}, moon of {}, magnitude {:.1}", m.name(), m.planet().name(), v.seen_magnitude())),
        None => None,
    };
    match readout {
        Some(r) => format!("Hipparchus  ·  {r}"),
        None => "Hipparchus".to_string(),
    }
}

/// A number with a true minus sign: "−1.46".
fn number(x: f64, decimals: usize) -> String {
    let text = format!("{x:.decimals$}");
    match text.strip_prefix('-') {
        Some(rest) if rest.bytes().any(|b| (b'1'..=b'9').contains(&b)) => format!("−{rest}"),
        Some(rest) => rest.to_string(),
        None => text,
    }
}

fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// Other names, then what it is ("star in Orion"), then more, joined with
/// middle dots. What it is takes a capital when it comes first.
fn line(names: &[String], what: &str, more: &[String]) -> String {
    let mut parts = names.to_vec();
    parts.push(if names.is_empty() { capitalised(what) } else { what.to_string() });
    parts.extend(more.iter().cloned());
    parts.join(" · ")
}

/// A star's name: its IAU name, else its designation, else its HIP number.
fn star_title(star: &Star, data: &SkyData) -> String {
    data.names
        .get(&star.hip)
        .cloned()
        .or_else(|| data.designations.get(&star.hip).and_then(|d| d.short()))
        .unwrap_or_else(|| format!("HIP {}", star.hip))
}

/// "star in Orion": the constellation from the boundaries, else from the
/// star's designation.
fn star_kind(star: &Star, data: &SkyData) -> String {
    let named = || {
        let abbr = &data.designations.get(&star.hip)?.constellation;
        Some(data.constellation(abbr).map_or(abbr.clone(), |c| c.name.clone()))
    };
    match data.constellation_at(Vec3::from_f32(star.dir)).map(|c| c.name.clone()).or_else(named) {
        Some(place) => format!("star in {place}"),
        None => "star".to_string(),
    }
}

/// A galaxy, cluster or nebula's name: its common name, else "M31", else
/// its catalogue designation.
pub(crate) fn deep_sky_title(d: &DeepSky) -> String {
    d.names.first().cloned().unwrap_or_else(|| d.short())
}

/// Its Messier number and catalogue designation, those not in `title`.
fn deep_sky_names(d: &DeepSky, title: &str) -> Vec<String> {
    let mut names = Vec::new();
    if d.short() != title {
        names.push(d.short());
    }
    if d.messier.is_some() && d.id != title {
        names.push(d.id.clone());
    }
    names
}

/// "galaxy in Andromeda", or "galaxy (Sb) in Andromeda" with the type.
pub(crate) fn deep_sky_kind(d: &DeepSky, data: &SkyData, with_type: bool) -> String {
    let constellation = data.constellation(&d.constellation).map_or(d.constellation.as_str(), |c| c.name.as_str());
    match d.hubble.as_str() {
        hubble if with_type && !hubble.is_empty() => format!("{} ({hubble}) in {constellation}", d.kind.words()),
        _ => format!("{} in {constellation}", d.kind.words()),
    }
}

/// How big it looks: "3.0° × 1.2°", "8.5′ across".
fn size_text(d: &DeepSky) -> Option<String> {
    match (d.major, d.minor) {
        (a, _) if a <= 0.0 => None,
        (a, b) if b <= 0.0 || (a - b).abs() < 0.01 * a => Some(format!("{} across", arcmin_text(a))),
        (a, b) => Some(format!("{} × {}", arcmin_text(a), arcmin_text(b))),
    }
}

/// The Moon's phase by name.
fn moon_phase(moon: &BodyView, frame: &SkyFrame, bodies: &[BodyView]) -> &'static str {
    use std::f64::consts::{PI, TAU};
    let lit = moon.sighting.illuminated();
    // Waxing while it is east of the Sun.
    let waxing = bodies.iter().find(|v| v.body() == Body::Sun).is_none_or(|sun| {
        let (moon_ra, _) = (frame.npb * moon.sighting.apparent).to_spherical();
        let (sun_ra, _) = (frame.npb * sun.sighting.apparent).to_spherical();
        (moon_ra - sun_ra).rem_euclid(TAU) < PI
    });
    phase_name(lit, waxing)
}

/// The Moon's phase by name, from the fraction lit and whether it is
/// waxing.
pub(crate) fn phase_name(lit: f64, waxing: bool) -> &'static str {
    match (lit, waxing) {
        (l, _) if l < 0.03 => "new Moon",
        (l, _) if l > 0.97 => "full Moon",
        (l, true) if (0.47..=0.53).contains(&l) => "first quarter",
        (l, false) if (0.47..=0.53).contains(&l) => "last quarter",
        (l, true) if l < 0.5 => "waxing crescent",
        (l, false) if l < 0.5 => "waning crescent",
        (_, true) => "waxing gibbous",
        (_, false) => "waning gibbous",
    }
}

/// "planet in Gemini", "dwarf planet in Capricornus", "our star in
/// Sagittarius", "waxing crescent in Aquarius".
fn body_kind(v: &BodyView, frame: &SkyFrame, data: &SkyData, bodies: &[BodyView]) -> String {
    let place =
        data.constellation_at(v.sighting.geometric.normalize()).map(|c| format!(" in {}", c.name)).unwrap_or_default();
    match v.body() {
        Body::Sun => format!("our star{place}"),
        Body::Moon => format!("{}{place}", moon_phase(v, frame, bodies)),
        Body::Pluto => format!("dwarf planet{place}"),
        _ => format!("planet{place}"),
    }
}

/// How long light takes over `au`: "8.3 minutes".
fn light_time(au: f64) -> String {
    let seconds = au * AU_KM / 299_792.458;
    match seconds {
        s if s < 60.0 => format!("{s:.1} seconds"),
        s if s < 3600.0 => format!("{:.1} minutes", s / 60.0),
        s => format!("{:.1} hours", s / 3600.0),
    }
}

/// A star's distance in light-years, as precisely as a parallax allows.
fn light_years(ly: f64) -> String {
    match ly {
        ly if ly < 10.0 => format!("{ly:.1}"),
        ly if ly < 100.0 => format!("{ly:.0}"),
        ly if ly < 1000.0 => format!("{:.0}", (ly / 10.0).round() * 10.0),
        ly => sky_ui::format::thousands(((ly / 100.0).round() * 100.0) as u64),
    }
}

/// The list's rows for a search, and what each row is.
pub fn search_rows(sky: &Sky, frame: &SkyFrame, bodies: &[BodyView], query: &str) -> (Vec<Found>, Vec<SearchRow>) {
    let data = &sky.data;
    let hits = sky.index.search(query, SEARCH_ROWS);
    let moons = moon_views(sky, frame, bodies);
    let rows = hits
        .iter()
        .map(|hit| {
            let (title, detail) = match hit.found {
                Found::Body(b) => {
                    let detail = match bodies.iter().find(|v| v.body() == b) {
                        Some(v) => {
                            let mut more = Vec::new();
                            if v.magnitude_known {
                                more.push(format!("magnitude {}", number(v.magnitude, 1)));
                            }
                            if b == Body::Moon {
                                more.push(format!("{:.0}% lit", v.sighting.illuminated() * 100.0));
                            }
                            line(&[], &body_kind(v, frame, data, bodies), &more)
                        }
                        None => "Cannot be placed: no ephemeris for this date".to_string(),
                    };
                    (b.name().to_string(), detail)
                }
                Found::Star(i) => {
                    let star = &data.catalog.stars[i];
                    let title = star_title(star, data);
                    let other = if hit.name == title {
                        data.designations.get(&star.hip).and_then(|d| d.short()).filter(|d| *d != title)
                    } else {
                        Some(hit.name.clone())
                    };
                    let magnitude = format!("magnitude {}", number(f64::from(star.vmag), 1));
                    (title, line(&other.into_iter().collect::<Vec<_>>(), &star_kind(star, data), &[magnitude]))
                }
                Found::DeepSky(i) => {
                    let d = &data.deep_sky[i];
                    let title = deep_sky_title(d);
                    let mut names = deep_sky_names(d, &title);
                    if hit.name != title && !names.contains(&hit.name) {
                        names.insert(0, hit.name.clone());
                    }
                    names.truncate(2);
                    let more: Vec<String> =
                        d.magnitude().map(|m| format!("magnitude {}", number(f64::from(m), 1))).into_iter().collect();
                    let detail = line(&names, &deep_sky_kind(d, data, false), &more);
                    (title, detail)
                }
                Found::Constellation(i) => {
                    let c = &data.constellations[i];
                    let more: Vec<String> = (!c.meaning.is_empty()).then(|| c.meaning.clone()).into_iter().collect();
                    (c.name.clone(), line(&[], "constellation", &more))
                }
                Found::Moon(m) => {
                    let what = format!("moon of {}", m.planet().name());
                    let detail = match moons.iter().find(|v| v.moon == m) {
                        Some(v) => line(&[], &what, &[format!("magnitude {}", number(v.seen_magnitude(), 1))]),
                        None => line(&[], &what, &["cannot be placed on this date".to_string()]),
                    };
                    (m.name().to_string(), detail)
                }
            };
            let (place, up) = match seen(hit.found, sky, frame, bodies).map(|v| altaz_from_enu(v).0.to_degrees()) {
                Some(alt) if alt >= 0.0 => (format!("{alt:.0}° up"), true),
                Some(_) => ("below the horizon".to_string(), false),
                None => (String::new(), false),
            };
            SearchRow { title, detail, place, up }
        })
        .collect();
    (hits.iter().map(|h| h.found).collect(), rows)
}

/// Altitude and azimuth, then for all but beginners the apparent right
/// ascension and declination of date, with J2000 on hover.
fn place_readouts(observed: Vec3, of_date: (f64, f64), j2000: (f64, f64), f: &Formats, x: Experience) -> Vec<Readout> {
    let (alt, az) = altaz_from_enu(observed);
    let mut out = vec![
        Readout::new("Altitude", f.angle(alt.to_degrees(), 1)),
        Readout::new("Azimuth", format!("{}  {}", f.angle(az.to_degrees(), 1), compass(az))),
    ];
    if x != Experience::Beginner {
        let note = "Apparent, of date. J2000:";
        out.push(Readout::new("Right ascension", f.ra(of_date.0)).with_hover(format!("{note} {}", f.ra(j2000.0))));
        out.push(Readout::new("Declination", f.dec(of_date.1)).with_hover(format!("{note} {}", f.dec(j2000.1))));
    }
    out
}

/// What a point of light (a star or a planet) needs, or a `Glow` of a
/// galaxy, cluster or nebula, with its surface brightness if known.
#[derive(Clone, Copy)]
enum Shape {
    Point,
    Glow(Option<f64>),
}

/// The nameplate's plain note: where it is, and how it can be seen from
/// the user's sky. A glow needs about a magnitude more than a point, and
/// one too faint for any eye shows only in photographs.
fn visibility(observed: Vec3, magnitude: Option<f64>, shape: Shape, sun_alt: Option<f64>, limit: f64) -> String {
    let (alt, az) = altaz_from_enu(observed);
    if alt < 0.0 {
        return "Below the horizon now.".to_string();
    }
    let degrees = alt.to_degrees();
    let place = if degrees < 10.0 {
        format!("Low in the {}, {degrees:.0}° up.", compass(az))
    } else {
        format!("{degrees:.0}° up in the {}.", compass(az))
    };
    let Some(m) = magnitude else { return place };
    let daylight = sun_alt.is_some_and(|s| s > (-6f64).to_radians());
    let how = if daylight {
        match m {
            m if m <= -8.0 => "Bright enough to see in daylight.",
            m if m <= -4.0 => "Bright enough to see in daylight, if you know just where to look.",
            _ => "The sky is too bright to see it now.",
        }
    } else {
        let needed = match shape {
            Shape::Point => Instrument::needed(m, false, limit),
            Shape::Glow(surface) => Instrument::needed_for_glow(m, surface, limit),
        };
        match needed {
            Instrument::NakedEye => "Visible to the naked eye from your sky.",
            Instrument::Binoculars => "Visible in binoculars from your sky.",
            Instrument::SmallTelescope => "Needs a small telescope from your sky.",
            Instrument::LargeTelescope => "Needs a large telescope.",
            Instrument::Photographs => {
                "Too faint and spread out to see, even in a telescope; it shows only in long-exposure photographs."
            }
        }
    };
    format!("{place} {how}")
}

/// What the object nameplate shows for the selected object, if any.
pub fn nameplate(view: &ViewState, sky: &Sky, frame: &SkyFrame, bodies: &[BodyView]) -> Option<Nameplate> {
    let data = &sky.data;
    let f = view.formats();
    let x = view.experience();
    let beginner = x == Experience::Beginner;
    let sun_alt = bodies.iter().find(|v| v.body() == Body::Sun).map(|v| altaz_from_enu(v.observed).0);
    let limit = view.settings.sky_quality().limit();
    if let Some(Selection::Moon(m)) = view.selected {
        return moon_nameplate(view, sky, frame, bodies, m);
    }
    let mut credit = String::new();
    let (title, subtitle, readouts, note) = match view.selected? {
        Selection::Star(i) => {
            let star = data.catalog.stars.get(i)?;
            let years = frame.years_since_j2000 + (2000.0 - data.catalog.epoch);
            let astrometric = star.astrometric(years, &frame.astrometry);
            let observed = frame.observed(astrometric);
            let of_date = (frame.npb * frame.apparent(astrometric)).to_spherical();
            let title = star_title(star, data);
            let mut names: Vec<String> =
                data.designations.get(&star.hip).and_then(|d| d.short()).filter(|d| *d != title).into_iter().collect();
            if !title.starts_with("HIP ") {
                names.push(format!("HIP {}", star.hip));
            }
            let mut readouts = place_readouts(observed, of_date, astrometric.to_spherical(), f, x);
            readouts.push(Readout::new("Magnitude", number(f64::from(star.vmag), if beginner { 1 } else { 2 })));
            if star.parallax_mas > 1.0 {
                let distance = format!("about {} light-years", light_years(3261.56 / f64::from(star.parallax_mas)));
                let parallax = format!("Parallax {:.2} mas", star.parallax_mas);
                readouts.push(Readout::new("Distance", distance).with_hover(parallax));
            }
            if !beginner {
                readouts.push(
                    Readout::new("Colour index", number(f64::from(star.bv), 2))
                        .with_hover("B−V: blue minus visual magnitude; the higher, the redder"),
                );
            }
            let note = visibility(observed, Some(f64::from(star.vmag)), Shape::Point, sun_alt, limit);
            (title, line(&names, &star_kind(star, data), &[]), readouts, note)
        }
        Selection::Body(b) => {
            let v = bodies.iter().find(|v| v.body() == b)?;
            let of_date = (frame.npb * v.sighting.apparent).to_spherical();
            let j2000 = v.sighting.geometric.normalize().to_spherical();
            let mut readouts = place_readouts(v.observed, of_date, j2000, f, x);
            if v.magnitude_known {
                readouts.push(Readout::new("Magnitude", number(v.magnitude, 1)));
            }
            let au = v.sighting.distance();
            let distance = if b == Body::Moon { f.distance_km(au * AU_KM) } else { format!("{au:.3} AU") };
            let light = format!("Its light takes {} to reach you", light_time(au));
            readouts.push(Readout::new("Distance", distance).with_hover(light));
            if b != Body::Sun {
                readouts.push(Readout::new("Lit", format!("{:.0}%", v.sighting.illuminated() * 100.0)));
            }
            let diameter = 2.0 * v.angular_radius / ARCSEC;
            let size =
                if diameter >= 60.0 { format!("{:.1}′", diameter / 60.0) } else { format!("{diameter:.1}″") };
            readouts.push(Readout::new("Apparent size", size));
            let note = if b == Body::Sun && altaz_from_enu(v.observed).0 >= 0.0 {
                let place = visibility(v.observed, None, Shape::Point, None, limit);
                format!(
                    "{place} Never look at it directly, or through binoculars or a telescope, \
                     without a proper solar filter."
                )
            } else {
                visibility(v.observed, v.magnitude_known.then_some(v.magnitude), Shape::Point, sun_alt, limit)
            };
            (b.name().to_string(), line(&[], &body_kind(v, frame, data, bodies), &[]), readouts, note)
        }
        Selection::Moon(_) => return None,
        Selection::DeepSky(i) => {
            let d = data.deep_sky.get(i)?;
            let dir = Vec3::from_f32(d.dir);
            let observed = frame.observed(dir);
            let of_date = (frame.npb * frame.apparent(dir)).to_spherical();
            let title = deep_sky_title(d);
            let mut readouts = place_readouts(observed, of_date, dir.to_spherical(), f, x);
            match (d.vmag, d.bmag) {
                (Some(v), _) => readouts.push(Readout::new("Magnitude", number(f64::from(v), 1))),
                (None, Some(b)) => readouts.push(
                    Readout::new("Magnitude", format!("{} blue", number(f64::from(b), 1)))
                        .with_hover("Only its blue magnitude is known; galaxies look about 0.8 brighter to the eye"),
                ),
                (None, None) => {}
            }
            if let Some(size) = size_text(d) {
                readouts.push(Readout::new("Size", size));
            }
            if let (false, Some(sb)) = (beginner, d.surface) {
                readouts.push(
                    Readout::new("Surface brightness", number(f64::from(sb), 1))
                        .with_hover("Magnitudes per square arcsecond: the fainter its glow, the higher"),
                );
            }
            let magnitude = d.magnitude().map(|_| f64::from(d.visual()));
            let glow = Shape::Glow(d.surface_visual().map(f64::from));
            let note = visibility(observed, magnitude, glow, sun_alt, limit);
            if view.settings.display.deep_sky_photos
                && let Some(photo) = sky.photos.iter().find(|p| p.object == d.id)
            {
                credit = format!("Photo: {} ({})", photo.credit, photo.licence);
            }
            (title.clone(), line(&deep_sky_names(d, &title), &deep_sky_kind(d, data, !beginner), &[]), readouts, note)
        }
    };
    let turned = view.turn.is_some();
    let spin = match (view.spin.is_some(), view.turnable(bodies).is_some()) {
        (true, _) => Some(true),
        (false, true) => Some(false),
        _ => None,
    };
    let note = if turned {
        "Turned by hand to look round it, and lit from the front. Real view shows it as the sky does now.".to_string()
    } else {
        note
    };
    Some(Nameplate { title, subtitle, readouts, note, credit, tracking: view.tracking, turned, spin })
}

/// What a moon is doing with its planet, as observers say it: crossing in
/// front of it, its shadow on it, eclipsed in its shadow, or hidden behind
/// it. None when it is in the clear.
fn moon_event(v: &MoonView, planet: &BodyView) -> Option<String> {
    let name = planet.body().name();
    let separation = v.apparent.angle_to(planet.sighting.apparent);
    let over_disc = separation < planet.angular_radius;
    let mut events = Vec::new();
    if over_disc && v.in_front {
        events.push(format!("Crossing in front of {name}"));
    }
    if over_disc && !v.in_front {
        events.push(format!("Hidden behind {name}"));
    } else if v.sunlit < 0.01 {
        events.push(format!("Eclipsed in {name}'s shadow"));
    } else if v.sunlit < 0.99 {
        events.push(format!("Entering or leaving {name}'s shadow"));
    }
    // Its shadow on the planet: the line from the Sun through the moon
    // meets the globe, at a point on the side we see.
    let sunward = (-planet.sighting.from_sun).normalize();
    if v.offset_km.dot(sunward) > 0.0 {
        let radius = sky_ephem::physical::equatorial_radius_km(planet.body());
        let across = v.offset_km - sunward * v.offset_km.dot(sunward);
        if across.length() < radius {
            let hit = across + sunward * (radius * radius - across.dot(across)).max(0.0).sqrt();
            if hit.dot(-planet.sighting.geometric.normalize()) > 0.0 {
                events.push(format!("its shadow is on {name}"));
            }
        }
    }
    if events.is_empty() {
        return None;
    }
    let mut text = events.join("; ");
    text.push('.');
    Some(capitalised(&text))
}

/// The nameplate for one of the planets' moons.
pub fn moon_nameplate(
    view: &ViewState,
    sky: &Sky,
    frame: &SkyFrame,
    bodies: &[BodyView],
    moon: Moon,
) -> Option<Nameplate> {
    let f = view.formats();
    let x = view.experience();
    let v = moon_views(sky, frame, bodies).into_iter().find(|v| v.moon == moon)?;
    let planet = bodies.iter().find(|b| b.body() == moon.planet())?;
    let of_date = (frame.npb * v.apparent).to_spherical();
    let mut readouts = place_readouts(v.observed, of_date, v.geometric.normalize().to_spherical(), f, x);
    readouts.push(Readout::new("Magnitude", number(v.seen_magnitude(), 1)));
    // How far from its planet and which way, east or west on the sky.
    let separation = v.apparent.angle_to(planet.sighting.apparent);
    let east = sky_core::Vec3::new(0.0, 0.0, 1.0).cross(frame.npb * planet.sighting.apparent).normalize();
    let side = if (frame.npb * (v.apparent - planet.sighting.apparent)).dot(east) >= 0.0 { "east" } else { "west" };
    let radii = separation / planet.angular_radius;
    let gap = if separation / ARCSEC >= 60.0 {
        format!("{:.1}′ {side}", separation / ARCSEC / 60.0)
    } else {
        format!("{:.0}″ {side}", separation / ARCSEC)
    };
    readouts.push(
        Readout::new(&format!("From {}", planet.body().name()), gap)
            .with_hover(format!("{radii:.1} times {}'s radius", planet.body().name())),
    );
    readouts.push(Readout::new("Distance", format!("{:.3} AU", v.geometric.length())));
    let diameter = 2.0 * v.angular_radius / ARCSEC;
    readouts.push(Readout::new("Apparent size", format!("{diameter:.2}″")));
    let sun_alt = bodies.iter().find(|b| b.body() == Body::Sun).map(|b| altaz_from_enu(b.observed).0);
    let limit = view.settings.sky_quality().limit();
    let mut note = visibility(v.observed, Some(v.seen_magnitude()), Shape::Point, sun_alt, limit);
    if let Some(event) = moon_event(&v, planet) {
        note = format!("{event} {note}");
    }
    Some(Nameplate {
        title: moon.name().to_string(),
        subtitle: line(&[], &format!("moon of {}", planet.body().name()), &[]),
        readouts,
        note,
        credit: String::new(),
        tracking: view.tracking,
        turned: false,
        spin: None,
    })
}

/// The nearest of sixteen compass points to an azimuth in radians.
pub(crate) fn compass(azimuth: f64) -> &'static str {
    const POINTS: [&str; 16] =
        ["N", "NNE", "NE", "ENE", "E", "ESE", "SE", "SSE", "S", "SSW", "SW", "WSW", "W", "WNW", "NW", "NNW"];
    let i = (azimuth.to_degrees().rem_euclid(360.0) / 22.5).round() as usize % 16;
    POINTS[i]
}

/// Where something is, for a beginner: "34° up in the SSE", or below the
/// horizon.
fn plain_place(alt: f64, az: f64, f: &Formats) -> String {
    if alt < 0.0 {
        format!("{} below the horizon, {}", f.angle(-alt.to_degrees(), 0), compass(az))
    } else {
        format!("{} up in the {}", f.angle(alt.to_degrees(), 0), compass(az))
    }
}

/// Name, the constellation it is in, brightness, place, distance, phase
/// and size of the Sun, Moon or a planet. A beginner gets the plain part.
pub fn describe_body(
    v: &BodyView,
    frame: &SkyFrame,
    constellation: Option<&str>,
    f: &Formats,
    experience: Experience,
) -> String {
    let body = v.body();
    let (ra, dec) = (frame.npb * v.sighting.apparent).to_spherical();
    let (alt, az) = altaz_from_enu(v.observed);
    let distance = match body {
        Body::Moon => f.distance_km(v.sighting.distance() * AU_KM),
        _ => format!("{:.3} AU", v.sighting.distance()),
    };
    let place = constellation.map(|c| format!(", in {c}")).unwrap_or_default();
    let lit = if body == Body::Sun { String::new() } else { format!(", {:.0}% lit", v.sighting.illuminated() * 100.0) };
    if experience == Experience::Beginner {
        return format!(
            "{}{place}, magnitude {:.1}, {}{lit}, {distance} away",
            body.name(),
            v.magnitude,
            plain_place(alt, az, f)
        );
    }
    let mut s = format!(
        "{}{place}, V {:.1}, RA {}, Dec {} (apparent), alt {}, az {}, {distance}{lit}",
        body.name(),
        v.magnitude,
        f.ra(ra),
        f.dec(dec),
        f.angle(alt.to_degrees(), 2),
        f.angle(az.to_degrees(), 2),
    );
    let diameter = 2.0 * v.angular_radius / ARCSEC;
    s += &if diameter >= 60.0 {
        format!(", {:.1}′ across", diameter / 60.0)
    } else {
        format!(", {diameter:.1}″ across")
    };
    s
}

/// An angle in arcminutes as people write sizes: "3.0°", "8.5′", "45′",
/// "40″".
fn arcmin_text(x: f32) -> String {
    match x {
        x if x >= 60.0 => format!("{:.1}°", x / 60.0),
        x if x >= 10.0 => format!("{x:.0}′"),
        x if x >= 1.0 => format!("{x:.1}′"),
        x => format!("{:.0}″", x * 60.0),
    }
}

/// What a galaxy, cluster or nebula is, where, how bright and how big. A
/// beginner gets the plain part; an expert also gets the J2000 place and
/// the surface brightness.
pub fn describe_deep_sky(d: &DeepSky, data: &SkyData, frame: &SkyFrame, f: &Formats, experience: Experience) -> String {
    let dir = Vec3::from_f32(d.dir);
    let (ra, dec) = (frame.npb * frame.apparent(dir)).to_spherical();
    let (alt, az) = altaz_from_enu(frame.observed(dir));
    let constellation = data.constellation(&d.constellation).map_or(d.constellation.as_str(), |c| c.name.as_str());
    let kind =
        if d.hubble.is_empty() { d.kind.words().to_string() } else { format!("{} ({})", d.kind.words(), d.hubble) };
    let size = size_text(d);
    let name = d.names.first();
    if experience == Experience::Beginner {
        let called = match (name, d.messier) {
            (Some(n), Some(m)) => format!("{n} (M{m})"),
            (Some(n), None) => n.clone(),
            (None, _) => d.short(),
        };
        let mut s = format!("{called}, a {} in {constellation}", d.kind.words());
        if let Some(m) = d.magnitude() {
            s += &format!(", magnitude {m:.1}");
        }
        s += &format!(", {}", plain_place(alt, az, f));
        if let Some(size) = size {
            s += &format!(", {size}");
        }
        return s;
    }
    let mut s = d.short();
    if let Some(n) = name {
        s += &format!(", {n}");
    }
    if d.messier.is_some() {
        s += &format!(", {}", d.id);
    }
    s += &format!(", {kind} in {constellation}");
    match (d.vmag, d.bmag) {
        (Some(v), _) => s += &format!(", V {v:.1}"),
        (None, Some(b)) => s += &format!(", B {b:.1}"),
        (None, None) => {}
    }
    if let Some(size) = size {
        s += &format!(", {size}");
    }
    s += &format!(
        ", RA {}, Dec {} (apparent), alt {}, az {}",
        f.ra(ra),
        f.dec(dec),
        f.angle(alt.to_degrees(), 2),
        f.angle(az.to_degrees(), 2)
    );
    if experience == Experience::Expert {
        let (ra0, dec0) = dir.to_spherical();
        s += &format!(", J2000 RA {}, Dec {}", f.ra(ra0), f.dec(dec0));
        if let Some(sb) = d.surface {
            s += &format!(", surface brightness {sb:.1}");
        }
    }
    s
}

/// Name, designation, constellation, brightness and place of a star:
/// apparent right ascension and declination of date, and the altitude and
/// azimuth it is seen at. A beginner gets the plain part; an expert also
/// gets the J2000 place.
pub fn describe_star(star: &Star, data: &SkyData, frame: &SkyFrame, f: &Formats, experience: Experience) -> String {
    let astrometric = star.astrometric(frame.years_since_j2000 + (2000.0 - data.catalog.epoch), &frame.astrometry);
    let (ra, dec) = (frame.npb * frame.apparent(astrometric)).to_spherical();
    let (alt, az) = altaz_from_enu(frame.observed(astrometric));
    let name = data.names.get(&star.hip);
    let designation = data.designations.get(&star.hip).and_then(|d| d.short());
    let place = data.constellation_at(astrometric).map(|c| format!(", in {}", c.name)).unwrap_or_default();
    let distance = (star.parallax_mas > 1.0).then(|| format!(", about {:.0} ly", 3261.56 / star.parallax_mas));
    if experience == Experience::Beginner {
        let called = name.cloned().or(designation).unwrap_or_else(|| format!("HIP {}", star.hip));
        return format!(
            "{called}{place}, magnitude {:.1}, {}{}",
            star.vmag,
            plain_place(alt, az, f),
            distance.unwrap_or_default()
        );
    }
    let mut s = format!(
        "{}{}HIP {}{place}, V {:.2}, RA {}, Dec {} (apparent), alt {}, az {}",
        name.map(|n| format!("{n}, ")).unwrap_or_default(),
        designation.map(|d| format!("{d}, ")).unwrap_or_default(),
        star.hip,
        star.vmag,
        f.ra(ra),
        f.dec(dec),
        f.angle(alt.to_degrees(), 2),
        f.angle(az.to_degrees(), 2),
    );
    if experience == Experience::Expert {
        let (ra0, dec0) = astrometric.to_spherical();
        s += &format!(", J2000 RA {}, Dec {}", f.ra(ra0), f.dec(dec0));
    }
    if let Some(d) = distance {
        s += &d;
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn star_readout() {
        use sky_catalog::{Designation, StarCatalog};
        let dir = Vec3::from_spherical(101.287_155f64.to_radians(), (-16.716_116f64).to_radians()).to_f32();
        let star = Star { dir, vmag: -1.46, vel: [0.0; 3], bv: 0.0, hip: 32349, parallax_mas: 379.21 };
        let data = SkyData {
            catalog: StarCatalog { epoch: 2000.0, source: String::new(), stars: vec![star] },
            names: [(32349, "Sirius".to_string())].into(),
            constellations: Vec::new(),
            boundaries: None,
            designations: [(32349, Designation { bayer: "alf".into(), flamsteed: 9, constellation: "CMa".into() })]
                .into(),
            deep_sky: Vec::new(),
            earth: sky_core::time::EarthOrientation::default(),
            warnings: Vec::new(),
        };
        let frame = SkyFrame::new(2_451_545.0, &Observer::from_degrees(51.4769, 0.0), &data.earth, None, None);
        let f = Formats::default();
        let text = describe_star(&star, &data, &frame, &f, Experience::Observer);
        // Within aberration and nutation (tens of arcseconds) of the J2000 place.
        assert!(text.starts_with("Sirius, α CMa, HIP 32349, V -1.46, RA 06h 45m "), "{text}");
        assert!(text.contains(", Dec −16° 4"), "{text}");
        assert!(text.contains("(apparent), alt ") && text.ends_with(", about 9 ly"), "{text}");
        assert!(!text.contains("J2000"), "{text}");
        let expert = describe_star(&star, &data, &frame, &f, Experience::Expert);
        assert!(expert.contains(", J2000 RA 06h 45m 08.9s, Dec −16° 42′ 58″, about 9 ly"), "{expert}");
        let plain = describe_star(&star, &data, &frame, &f, Experience::Beginner);
        assert!(plain.starts_with("Sirius, magnitude -1.5, ") && plain.ends_with(", about 9 ly"), "{plain}");
        assert!(plain.contains("below the horizon") || plain.contains(" up in the "), "{plain}");
    }

    #[test]
    fn body_readout() {
        // The Moon from Greenwich on 2026-12-09 21:00 UTC, from the DE440
        // excerpt the ephemeris tests use: a thin crescent 370,000 km away.
        let spk = Spk::parse(include_bytes!("../../../tests/golden/de440_excerpt.bsp")).unwrap();
        let eop = sky_core::time::EarthOrientation::default();
        let frame = SkyFrame::new(2_461_383.875, &Observer::from_degrees(51.4769, 0.0), &eop, None, Some(&spk));
        let moon = sky_ephem::view(&frame, &spk, Body::Moon).unwrap();
        let mut f = Formats::default();
        let o = Experience::Observer;
        let text = describe_body(&moon, &frame, None, &f, o);
        assert!(text.starts_with("Moon, V -"), "{text}");
        assert!(describe_body(&moon, &frame, Some("Aquarius"), &f, o).starts_with("Moon, in Aquarius, V -"));
        assert!(text.contains(" km, ") && text.contains("% lit, ") && text.ends_with("′ across"), "{text}");
        let jupiter = describe_body(&sky_ephem::view(&frame, &spk, Body::Jupiter).unwrap(), &frame, None, &f, o);
        assert!(jupiter.contains(" AU, ") && jupiter.ends_with("″ across"), "{jupiter}");
        let sun = describe_body(&sky_ephem::view(&frame, &spk, Body::Sun).unwrap(), &frame, None, &f, o);
        assert!(!sun.contains("lit"), "{sun}");
        f.units = sky_ui::settings::Units::Imperial;
        let plain = describe_body(&moon, &frame, None, &f, Experience::Beginner);
        assert!(plain.starts_with("Moon, magnitude -") && plain.ends_with(" mi away"), "{plain}");
    }

    #[test]
    fn deep_sky_readout() {
        use sky_catalog::{DeepSkyKind, StarCatalog};
        let (ra, dec) = (10.684_79f64.to_radians(), 41.269_06f64.to_radians());
        let m31 = DeepSky {
            id: "NGC 224".into(),
            kind: DeepSkyKind::Galaxy,
            dir: Vec3::from_spherical(ra, dec).to_f32(),
            major: 177.83,
            minor: 69.66,
            pa: Some(35.0),
            vmag: Some(3.44),
            bmag: Some(4.29),
            surface: Some(23.63),
            hubble: "Sb".into(),
            constellation: "And".into(),
            messier: Some(31),
            names: vec!["Andromeda Galaxy".into()],
            aliases: Vec::new(),
        };
        let data = SkyData {
            catalog: StarCatalog { epoch: 2000.0, source: String::new(), stars: Vec::new() },
            names: Default::default(),
            constellations: Vec::new(),
            boundaries: None,
            designations: Default::default(),
            deep_sky: vec![m31.clone()],
            earth: sky_core::time::EarthOrientation::default(),
            warnings: Vec::new(),
        };
        let frame = SkyFrame::new(2_451_545.0, &Observer::from_degrees(51.4769, 0.0), &data.earth, None, None);
        let f = Formats::default();
        let text = describe_deep_sky(&m31, &data, &frame, &f, Experience::Observer);
        assert!(
            text.starts_with("M31, Andromeda Galaxy, NGC 224, galaxy (Sb) in And, V 3.4, 3.0° × 1.2°, RA 00h 4"),
            "{text}"
        );
        assert!(!text.contains("J2000"), "{text}");
        let expert = describe_deep_sky(&m31, &data, &frame, &f, Experience::Expert);
        assert!(expert.ends_with(", J2000 RA 00h 42m 44.3s, Dec +41° 16′ 09″, surface brightness 23.6"), "{expert}");
        let plain = describe_deep_sky(&m31, &data, &frame, &f, Experience::Beginner);
        assert!(plain.starts_with("Andromeda Galaxy (M31), a galaxy in And, magnitude 3.4, "), "{plain}");
        assert_eq!(arcmin_text(8.46), "8.5′");
        assert_eq!(arcmin_text(0.5), "30″");
    }

    #[test]
    fn compass_points() {
        assert_eq!(compass(0.0), "N");
        assert_eq!(compass(157.5f64.to_radians()), "SSE");
        assert_eq!(compass(359.0f64.to_radians()), "N");
        assert_eq!(compass(-90.0f64.to_radians()), "W");
    }

    /// Sirius and Adhara in Canis Major, and the Andromeda Galaxy, seen
    /// from Greenwich at midnight UTC on 1 January 2000, when Sirius is
    /// near the meridian.
    fn small_sky() -> (Sky, SkyFrame) {
        use sky_catalog::{Constellation, DeepSkyKind, Designation, StarCatalog};
        let at = |ra: f64, dec: f64| Vec3::from_spherical(ra.to_radians(), dec.to_radians()).to_f32();
        let sirius =
            Star { dir: at(101.287, -16.716), vmag: -1.46, vel: [0.0; 3], bv: 0.0, hip: 32349, parallax_mas: 379.21 };
        let adhara =
            Star { dir: at(104.656, -28.972), vmag: 1.5, vel: [0.0; 3], bv: -0.21, hip: 33579, parallax_mas: 8.05 };
        let m31 = DeepSky {
            id: "NGC 224".into(),
            kind: DeepSkyKind::Galaxy,
            dir: at(10.685, 41.269),
            major: 177.83,
            minor: 69.66,
            pa: Some(35.0),
            vmag: Some(3.44),
            bmag: Some(4.29),
            surface: Some(23.63),
            hubble: "Sb".into(),
            constellation: "And".into(),
            messier: Some(31),
            names: vec!["Andromeda Galaxy".into()],
            aliases: Vec::new(),
        };
        let designation =
            |bayer: &str, flamsteed: u16| Designation { bayer: bayer.into(), flamsteed, constellation: "CMa".into() };
        let data = SkyData {
            catalog: StarCatalog { epoch: 2000.0, source: String::new(), stars: vec![sirius, adhara] },
            names: [(32349, "Sirius".to_string()), (33579, "Adhara".to_string())].into(),
            constellations: vec![Constellation {
                abbr: "CMa".into(),
                name: "Canis Major".into(),
                genitive: "Canis Majoris".into(),
                meaning: "the greater dog".into(),
                lines: vec![vec![32349, 33579]],
            }],
            boundaries: None,
            designations: [(32349, designation("alf", 9)), (33579, designation("eps", 21))].into(),
            deep_sky: vec![m31],
            earth: sky_core::time::EarthOrientation::default(),
            warnings: Vec::new(),
        };
        let frame = SkyFrame::new(2_451_544.5, &Observer::from_degrees(51.4769, 0.0), &data.earth, None, None);
        (Sky::new(data, None), frame)
    }

    #[test]
    fn search_rows_say_what_it_is_and_where() {
        let (sky, frame) = small_sky();
        let rows = |q: &str| search_rows(&sky, &frame, &[], q);
        let (found, sirius) = rows("sirius");
        assert_eq!(found, [Found::Star(0)]);
        assert_eq!(sirius[0].title, "Sirius");
        assert_eq!(sirius[0].detail, "α CMa · star in Canis Major · magnitude −1.5");
        assert_eq!((sirius[0].place.as_str(), sirius[0].up), ("22° up", true));
        // The name typed comes first in the detail.
        assert_eq!(rows("9 CMa").1[0].detail, "α CMa · star in Canis Major · magnitude −1.5");
        let m31 = &rows("m31").1[0];
        assert_eq!(
            (m31.title.as_str(), m31.detail.as_str()),
            ("Andromeda Galaxy", "M31 · NGC 224 · galaxy in And · magnitude 3.4")
        );
        let dog = &rows("canis").1[0];
        assert_eq!((dog.title.as_str(), dog.detail.as_str()), ("Canis Major", "Constellation · the greater dog"));
        // Without an ephemeris the planets are found but cannot be placed.
        let jupiter = &rows("jupiter").1[0];
        assert!(jupiter.detail.starts_with("Cannot be placed") && jupiter.place.is_empty() && !jupiter.up);
        assert!(rows("zzz").1.is_empty());
    }

    #[test]
    fn the_nameplate_reads_out_the_selection() {
        let (sky, frame) = small_sky();
        let mut view = ViewState::new(Settings::default());
        assert_eq!(nameplate(&view, &sky, &frame, &[]), None);
        view.selected = Some(Selection::Star(0));
        let plate = nameplate(&view, &sky, &frame, &[]).unwrap();
        assert_eq!(plate.title, "Sirius");
        assert_eq!(plate.subtitle, "α CMa · HIP 32349 · star in Canis Major");
        let value =
            |plate: &Nameplate, label: &str| plate.readouts.iter().find(|r| r.label == label).map(|r| r.value.clone());
        assert_eq!(value(&plate, "Magnitude").as_deref(), Some("−1.46"));
        assert_eq!(value(&plate, "Distance").as_deref(), Some("about 8.6 light-years"));
        assert!(value(&plate, "Azimuth").is_some_and(|a| a.ends_with("  S")), "{plate:?}");
        assert!(value(&plate, "Right ascension").is_some_and(|ra| ra.starts_with("06h 4")), "{plate:?}");
        assert_eq!(plate.note, "22° up in the S. Visible to the naked eye from your sky.");
        assert!(!plate.tracking);

        view.settings.profile.you.experience = Experience::Beginner;
        let plain = nameplate(&view, &sky, &frame, &[]).unwrap();
        assert_eq!(value(&plain, "Magnitude").as_deref(), Some("−1.5"));
        assert!(value(&plain, "Right ascension").is_none() && value(&plain, "Colour index").is_none());

        view.settings.profile.you.experience = Experience::Observer;
        view.selected = Some(Selection::DeepSky(0));
        let m31 = nameplate(&view, &sky, &frame, &[]).unwrap();
        assert_eq!(m31.title, "Andromeda Galaxy");
        assert_eq!(m31.subtitle, "M31 · NGC 224 · galaxy (Sb) in And");
        assert_eq!(value(&m31, "Size").as_deref(), Some("3.0° × 1.2°"));
        assert_eq!(value(&m31, "Surface brightness").as_deref(), Some("23.6"));
        assert!(m31.note.contains(" up in the ") && m31.note.ends_with("Visible to the naked eye from your sky."));
        // A Bortle 9 sky hides it.
        view.settings.profile.sky.bortle = 9;
        let city = nameplate(&view, &sky, &frame, &[]).unwrap();
        assert!(city.note.ends_with("Visible in binoculars from your sky."), "{}", city.note);
    }

    #[test]
    fn look_at_takes_whole_names_and_suggests() {
        let (sky, _) = small_sky();
        let mut view = ViewState::new(Settings::default());
        view.clock = Clock::starting_at(2_451_544.5);
        view.clock.toggle_pause();
        let alt = look_at(&mut view, &sky, "alpha Canis Majoris").unwrap();
        assert!((alt - 21.8).abs() < 0.3, "{alt}");
        assert_eq!(view.selected, Some(Selection::Star(0)));
        assert!((view.camera.altitude.to_degrees() - alt).abs() < 1e-9);
        look_at(&mut view, &sky, "Canis Major").unwrap();
        assert_eq!(view.selected, None, "constellations are not selected");
        let error = look_at(&mut view, &sky, "siri").unwrap_err().to_string();
        assert_eq!(error, "nothing in the sky is called 'siri'; did you mean Sirius?");
        let error = look_at(&mut view, &sky, "Moon").unwrap_err().to_string();
        assert_eq!(error, format!("Moon needs {EPHEMERIS_FILE}"));
    }

    #[test]
    fn aiming_glides_there_and_tracking_follows() {
        use std::time::Duration;
        let (sky, frame) = small_sky();
        let mut view = ViewState::new(Settings::default());
        view.camera = Camera::from_degrees(0.0, 30.0, 5.0);
        let now = Instant::now();
        let later = now + Duration::from_secs(3);
        let sirius = seen(Found::Star(0), &sky, &frame, &[]).unwrap();

        assert!(view.aim(Found::Star(0), &sky, &frame, &[], now));
        assert!(view.steer(&sky, &frame, &[], now), "the glide is under way");
        assert!(!view.steer(&sky, &frame, &[], later), "and over");
        let (alt, az) = altaz_from_enu(sirius);
        assert!((view.camera.altitude - alt).abs() < 1e-9 && (view.camera.azimuth - az).abs() < 1e-9);
        assert!((view.camera.fov.to_degrees() - 5.0).abs() < 1e-9, "a star keeps the field");

        // A constellation opens the field to show its figure.
        assert!(view.aim(Found::Constellation(0), &sky, &frame, &[], now));
        view.steer(&sky, &frame, &[], later);
        let (_, reach) = sky.figures[0].unwrap();
        assert!((view.camera.fov - 2.8 * reach).abs() < 1e-9 && view.camera.fov.to_degrees() > 15.0);

        // Tracking: a glide there, then the view stays on it as time passes.
        view.selected = Some(Selection::Star(0));
        assert!(view.toggle_tracking(&sky, &frame, &[], now));
        view.steer(&sky, &frame, &[], later);
        let hour_later =
            SkyFrame::new(2_451_544.5 + 1.0 / 24.0, &Observer::from_degrees(51.4769, 0.0), &sky.data.earth, None, None);
        view.steer(&sky, &hour_later, &[], later);
        let (alt, az) = altaz_from_enu(seen(Found::Star(0), &sky, &hour_later, &[]).unwrap());
        assert!((view.camera.altitude - alt).abs() < 1e-9 && (view.camera.azimuth - az).abs() < 1e-9);
        // Taking the view, or letting the star go, stops it.
        view.take_view();
        assert!(!view.tracking);
        assert!(view.toggle_tracking(&sky, &frame, &[], now));
        view.selected = None;
        view.steer(&sky, &frame, &[], later);
        assert!(!view.tracking);

        // With reduced motion the view turns at once.
        view.settings.interface.reduced_motion = true;
        view.camera = Camera::from_degrees(0.0, 30.0, 5.0);
        assert!(view.aim(Found::Star(0), &sky, &frame, &[], now));
        assert!(view.glide.is_none() && (view.camera.altitude - altaz_from_enu(sirius).0).abs() < 1e-9);
        // The Moon cannot be placed without an ephemeris.
        assert!(!view.aim(Found::Body(Body::Moon), &sky, &frame, &[], now));
    }

    /// Visiting goes close, in or out, and stays there.
    #[test]
    fn visiting_goes_close_and_stays() {
        use std::time::Duration;
        let (mut sky, _) = small_sky();
        sky.ephemeris = Some(Spk::parse(include_bytes!("../../../tests/golden/de440_excerpt.bsp")).unwrap());
        sky.moons = Some(MoonEphemeris::parse(include_bytes!("../../../tests/golden/moons_excerpt.bin")).unwrap());
        let mut view = ViewState::new(Settings::default());
        view.clock = Clock::starting_at(2_461_383.875);
        view.clock.toggle_pause();
        let frame = view.sky_frame(&sky);
        let bodies = view.bodies(&sky, &frame);
        let (now, later) = (Instant::now(), Instant::now() + Duration::from_secs(3));
        let radius = |b: Body| bodies.iter().find(|v| v.body() == b).unwrap().angular_radius;

        // Jupiter's disc comes to fill 40% of the view, from a wide field.
        view.camera = Camera::from_degrees(0.0, 30.0, 60.0);
        assert!(view.visit(Found::Body(Body::Jupiter), &sky, &frame, &bodies, now));
        assert!(view.tracking, "a close-up is tracked");
        view.steer(&sky, &frame, &bodies, later);
        let share = 2.0 * radius(Body::Jupiter) / view.camera.fov;
        assert!((share - 0.4).abs() < 1e-6, "{share}");
        let (alt, az) = altaz_from_enu(seen(Found::Body(Body::Jupiter), &sky, &frame, &bodies).unwrap());
        assert!((view.camera.altitude - alt).abs() < 1e-9 && (view.camera.azimuth - az).abs() < 1e-9);
        // Saturn's rings fit too; the Moon is wider than the field it had.
        let saturn = close_up(Found::Body(Body::Saturn), &sky, &bodies);
        assert!((saturn / (2.0 * radius(Body::Saturn)) - 2.5 * 140_500.0 / 60_268.0).abs() < 1e-6);
        let moon = close_up(Found::Body(Body::Moon), &sky, &bodies);
        assert!(
            (moon.to_degrees() - 2.5 * 2.0 * radius(Body::Moon).to_degrees()).abs() < 1e-9 && moon > 1f64.to_radians()
        );
        // A planet's moon, too small for any field, gets the closest view.
        let min = sky_render::camera::MIN_FOV_DEG.to_radians();
        assert_eq!(close_up(Found::Moon(Moon::Io), &sky, &bodies), min);
        // From a close-up, a star or a constellation opens the field.
        assert!(view.visit(Found::Star(0), &sky, &frame, &bodies, now));
        view.steer(&sky, &frame, &bodies, later);
        assert!((view.camera.fov.to_degrees() - 1.0).abs() < 1e-9);
        assert!(view.visit(Found::Constellation(0), &sky, &frame, &bodies, now));
        view.steer(&sky, &frame, &bodies, later);
        assert!((view.camera.fov - 2.8 * sky.figures[0].unwrap().1).abs() < 1e-9);
        // Centre keeps a wide field, but opens a narrow one to show the
        // whole disc: the Moon from a close-up of Jupiter.
        view.camera = Camera::from_degrees(0.0, 30.0, 60.0);
        assert!(view.aim(Found::Body(Body::Jupiter), &sky, &frame, &bodies, now));
        view.steer(&sky, &frame, &bodies, later);
        assert!((view.camera.fov.to_degrees() - 60.0).abs() < 1e-9);
        view.camera.fov = min;
        assert!(view.aim(Found::Body(Body::Moon), &sky, &frame, &bodies, now));
        view.steer(&sky, &frame, &bodies, later);
        assert!((view.camera.fov - 1.4 * 2.0 * radius(Body::Moon)).abs() < 1e-9);
        // What cannot be placed is not visited, nor tracked.
        sky.ephemeris = None;
        let frame = view.sky_frame(&sky);
        assert!(!view.visit(Found::Body(Body::Mars), &sky, &frame, &[], now));
        assert!(!view.tracking);
    }

    /// A drag turns a followed planet large in the view, the way the drag
    /// goes; one not followed, or small, leaves the drag to the sky. The
    /// turn ends with following.
    #[test]
    fn a_drag_turns_a_planet_up_close() {
        let (mut sky, _) = small_sky();
        sky.ephemeris = Some(Spk::parse(include_bytes!("../../../tests/golden/de440_excerpt.bsp")).unwrap());
        let mut view = ViewState::new(Settings::default());
        view.clock = Clock::starting_at(2_461_383.875);
        view.clock.toggle_pause();
        let frame = view.sky_frame(&sky);
        let bodies = view.bodies(&sky, &frame);
        let now = Instant::now();
        view.selected = Some(Selection::Body(Body::Jupiter));
        assert!(view.visit(Found::Body(Body::Jupiter), &sky, &frame, &bodies, now));
        view.steer(&sky, &frame, &bodies, now + std::time::Duration::from_secs(5));
        let (body, radius) = view.turnable(&bodies).expect("a visited planet turns");
        assert_eq!(body, Body::Jupiter);
        // A drag right by the disc's radius turns it a radian: what faced
        // us goes right.
        let height = 1000.0;
        let radius_px = radius * view.camera.proj_scale() * height / 2.0;
        view.turn_by(body, radius, radius_px, 0.0, height);
        let (_, r) = view.turn.unwrap();
        let front = r * Vec3::new(0.0, 0.0, 1.0);
        assert!((front.x - 1f64.sin()).abs() < 1e-9 && (front.z - 1f64.cos()).abs() < 1e-9, "{front:?}");
        // Down by the radius: it goes down.
        view.turn = None;
        view.turn_by(body, radius, 0.0, radius_px, height);
        let front = view.turn.unwrap().1 * Vec3::new(0.0, 0.0, 1.0);
        assert!(front.y < -0.8 && front.x.abs() < 1e-9, "{front:?}");
        // Zoomed out, the sky moves instead.
        view.camera.fov *= 10.0;
        assert!(view.turnable(&bodies).is_none());
        // Letting go of it ends the turn.
        view.tracking = false;
        view.steer(&sky, &frame, &bodies, now);
        assert!(view.turn.is_none());
    }

    /// Spin turns a visited planet about its own axis: its pole stays put
    /// while the rest goes round, the way it truly turns.
    #[test]
    fn a_visited_planet_spins_about_its_axis() {
        let (mut sky, _) = small_sky();
        sky.ephemeris = Some(Spk::parse(include_bytes!("../../../tests/golden/de440_excerpt.bsp")).unwrap());
        let mut view = ViewState::new(Settings::default());
        view.clock = Clock::starting_at(2_461_383.875);
        view.clock.toggle_pause();
        let frame = view.sky_frame(&sky);
        let bodies = view.bodies(&sky, &frame);
        let now = Instant::now();
        view.selected = Some(Selection::Body(Body::Mars));
        assert!(view.visit(Found::Body(Body::Mars), &sky, &frame, &bodies, now));
        let start = now + std::time::Duration::from_secs(5);
        view.steer(&sky, &frame, &bodies, start);
        assert!(view.toggle_spin(&bodies, start));
        view.steer(&sky, &frame, &bodies, start + std::time::Duration::from_millis(200));
        let (_, r) = view.turn.unwrap();
        let o = sky_ephem::map_orientation(Body::Mars, frame.times.tdb).unwrap();
        let pole = view.camera.enu_to_view() * (frame.icrs_to_enu * o.z);
        assert!((r * pole - pole).length() < 1e-9, "the pole stays");
        let angle = (r.row(0).x + r.row(1).y + r.row(2).z - 1.0) / 2.0;
        assert!((angle.acos() - SPIN_RATE * 0.2).abs() < 1e-9, "{}", angle.acos());
        assert!(!view.toggle_spin(&bodies, start));
        assert!(view.spin.is_none() && view.turn.is_some());
    }

    /// A stray click while following a planet keeps it; another object
    /// takes over; without tracking, empty sky deselects.
    #[test]
    fn clicks_keep_what_is_followed() {
        let mut view = ViewState::new(Settings::default());
        view.selected = Some(Selection::Body(Body::Pluto));
        view.tracking = true;
        view.clicked(None);
        assert_eq!(view.selected, Some(Selection::Body(Body::Pluto)));
        assert!(view.tracking);
        view.clicked(Some(Selection::Body(Body::Pluto)));
        assert!(view.tracking);
        view.clicked(Some(Selection::Body(Body::Mars)));
        assert_eq!(view.selected, Some(Selection::Body(Body::Mars)));
        assert!(!view.tracking);
        view.clicked(None);
        assert_eq!(view.selected, None);
    }

    /// Zooming in stops at ten arcseconds, or nearer for a small planet
    /// selected: Pluto's disc then fills most of the view.
    #[test]
    fn zooming_in_goes_as_far_as_a_small_planet_needs() {
        let (mut sky, _) = small_sky();
        sky.ephemeris = Some(Spk::parse(include_bytes!("../../../tests/golden/de440_excerpt.bsp")).unwrap());
        let mut view = ViewState::new(Settings::default());
        view.clock = Clock::starting_at(2_461_383.875);
        view.clock.toggle_pause();
        let frame = view.sky_frame(&sky);
        let bodies = view.bodies(&sky, &frame);
        let sky_floor = sky_render::camera::MIN_FOV_DEG.to_radians();
        view.steer(&sky, &frame, &bodies, Instant::now());
        view.zoom(1e-6);
        assert!((view.camera.fov - sky_floor).abs() < 1e-15);
        // Jupiter is larger than the floor already: it changes nothing.
        view.selected = Some(Selection::Body(Body::Jupiter));
        view.steer(&sky, &frame, &bodies, Instant::now());
        assert_eq!(view.zoom_floor, sky_floor);
        // Pluto, a tenth of an arcsecond across.
        view.selected = Some(Selection::Body(Body::Pluto));
        view.steer(&sky, &frame, &bodies, Instant::now());
        view.zoom(1e-6);
        let pluto = bodies.iter().find(|v| v.body() == Body::Pluto).unwrap().angular_radius;
        assert!((2.0 * pluto / view.camera.fov - CLOSEST_DISC).abs() < 1e-9, "{}", view.camera.fov);
        assert!(view.camera.fov < 0.2 * ARCSEC && view.camera.fov > 0.08 * ARCSEC);
        // With nothing selected the field stays, until zooming out.
        view.selected = None;
        view.steer(&sky, &frame, &bodies, Instant::now());
        let held = view.camera.fov;
        view.zoom(0.5);
        assert_eq!(view.camera.fov, held);
        view.zoom(2.0);
        assert!((view.camera.fov - 2.0 * held).abs() < 1e-18);
        // Visit frames Pluto as the other planets, across 40% of the view.
        let visit = close_up(Found::Body(Body::Pluto), &sky, &bodies);
        assert!((2.0 * pluto / visit - CLOSE_UP_DISC).abs() < 1e-9);
    }

    /// Jupiter's moons from Greenwich on 2026-12-09 at 21:00 UTC, from the
    /// DE440 and moon excerpts the ephemeris tests use.
    #[test]
    fn moons_are_found_and_described() {
        let (mut sky, _) = small_sky();
        sky.ephemeris = Some(Spk::parse(include_bytes!("../../../tests/golden/de440_excerpt.bsp")).unwrap());
        sky.moons = Some(MoonEphemeris::parse(include_bytes!("../../../tests/golden/moons_excerpt.bin")).unwrap());
        let mut view = ViewState::new(Settings::default());
        view.clock = Clock::starting_at(2_461_383.875);
        view.clock.toggle_pause();
        let frame = view.sky_frame(&sky);
        let bodies = view.bodies(&sky, &frame);
        assert_eq!(moon_views(&sky, &frame, &bodies).len(), 18, "every moon is placed");
        let (found, rows) = search_rows(&sky, &frame, &bodies, "ganymede");
        assert_eq!(found, [Found::Moon(Moon::Ganymede)]);
        assert_eq!(rows[0].title, "Ganymede");
        assert!(rows[0].detail.starts_with("Moon of Jupiter · magnitude "), "{}", rows[0].detail);
        assert!(seen(found[0], &sky, &frame, &bodies).is_some());
        view.selected = selection_of(found[0]);
        let plate = nameplate(&view, &sky, &frame, &bodies).unwrap();
        assert_eq!((plate.title.as_str(), plate.subtitle.as_str()), ("Ganymede", "Moon of Jupiter"));
        let from = plate.readouts.iter().find(|r| r.label == "From Jupiter").unwrap();
        assert!(from.value.ends_with(" east") || from.value.ends_with(" west"), "{}", from.value);
        assert!(title(&view, &sky, &frame, &bodies).contains("Ganymede, moon of Jupiter, magnitude "));
        // Without moons.bin, the moons cannot be placed.
        sky.moons = None;
        let bodies = view.bodies(&sky, &frame);
        assert!(moon_views(&sky, &frame, &bodies).is_empty() && nameplate(&view, &sky, &frame, &bodies).is_none());
    }

    #[test]
    fn tonight_lists_the_night_and_what_to_see() {
        let (mut sky, _) = small_sky();
        sky.ephemeris = Some(Spk::parse(include_bytes!("../../../tests/golden/de440_excerpt.bsp")).unwrap());
        let mut view = ViewState::new(Settings::default());
        let home = &mut view.settings.profile.home;
        (home.name, home.latitude, home.longitude, home.elevation) = ("Greenwich".into(), 51.4769, -0.0005, 0.0);
        home.time_zone = "Europe/London".into();
        view.sync_zone();
        // Noon on 12 December 2026: the night ahead.
        view.clock = Clock::starting_at(2_461_387.0);
        view.clock.toggle_pause();
        let mut tonight = crate::tonight::Planner::default();
        let shown = tonight.tonight(&view, &sky).expect("the excerpt covers the night").clone();
        let time = |label: &str| shown.times.iter().find(|(l, _)| l == label).map(|(_, t)| t.as_str());
        // Horizons: sunset 15:50 and sunrise 07:57 GMT (tests/golden/rise_set.tsv).
        assert_eq!((time("Sunset"), time("Sunrise")), (Some("15:50"), Some("07:57")), "{:?}", shown.times);
        assert!(time("Dark").is_some_and(|t| t.contains(" to ")));
        assert!(shown.subtitle.contains("Greenwich"));
        let before = shown.times.clone();
        let titles = |s: usize| shown.sections[s].rows.iter().map(|r| r.title.as_str()).collect::<Vec<_>>();
        assert_eq!(titles(0), ["Moon", "Mercury", "Venus", "Mars", "Jupiter", "Saturn", "Uranus", "Neptune", "Pluto"]);
        // Mercury is lost in the Sun's glare; Jupiter is up late.
        let mercury = &shown.sections[0].rows[1];
        assert!(mercury.hidden && mercury.detail.contains("Sun"), "{mercury:?}");
        let jupiter = &shown.sections[0].rows[4];
        assert_eq!(jupiter.tag, "Naked eye");
        assert!(jupiter.detail.starts_with("Best at ") && jupiter.detail.contains("Magnitude −2"), "{jupiter:?}");
        // M31 is high in a December evening and seen by eye.
        assert_eq!(shown.sections[1].rows[0].title, "M31 Andromeda Galaxy");
        assert_eq!(shown.sections[1].rows[0].tag, "Naked eye");
        let (found, best) = tonight.target((1, 0)).unwrap();
        assert_eq!(found, Found::DeepSky(0));
        assert!(best > 2_461_387.1 && best < 2_461_387.9);
        assert_eq!(tonight.target((0, 1)), None, "a hidden row leads nowhere");
        // The plan stands while the clock stays in its night, and a new
        // one is made for the next.
        view.clock.set_jd(2_461_387.6);
        assert_eq!(tonight.tonight(&view, &sky).unwrap().times, before);
        // The timeline spans the night, with M31's curve and its marks, and
        // its nameplate says when it is highest.
        view.selected = Some(Selection::DeepSky(0));
        let line = tonight.timeline(&view, &sky, Some(Found::DeepSky(0))).unwrap();
        assert!((line.start - 2_461_387.161).abs() < 0.002 && (line.end - 2_461_387.832).abs() < 0.002);
        assert_eq!(line.left, "Sunset 15:50");
        assert!(line.shades.iter().any(|s| s.2 == sky_ui::timeline::Shade::Night));
        assert_eq!(line.curve.len(), 121);
        assert!(line.marks.iter().any(|(_, m)| m.starts_with("Highest ")), "{:?}", line.marks);
        let readouts = tonight.readouts(&view, &sky, Found::DeepSky(0));
        assert!(readouts.iter().any(|r| r.label == "Highest"), "{readouts:?}");
        assert!(tonight.readouts(&view, &sky, Found::Body(Body::Sun)).is_empty());
    }

    #[test]
    fn a_photo_is_credited_while_it_is_shown() {
        let (mut sky, frame) = small_sky();
        let tsv = "image\tobject\twidth\theight\tra\tdec\tcx\tcy\tm00\tm01\tm10\tm11\tsurface\tstretch\tmean\t\
                   credit\tlicence\tpage\n\
                   noao0001a\tNGC 224\t1024\t1024\t10.685\t41.269\t512\t512\t-0.003\t0\t0\t-0.003\t22.24\t2\t\
                   0.01\tNOIRLab/NSF/AURA\tCC BY 4.0\thttps://noirlab.edu/public/images/noao0001a/\n";
        let (photos, warnings) = sky_catalog::parse_photos(tsv).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        sky.photos = photos;
        let mut view = ViewState::new(Settings::default());
        view.selected = Some(Selection::DeepSky(0));
        let plate = nameplate(&view, &sky, &frame, &[]).unwrap();
        assert_eq!(plate.credit, "Photo: NOIRLab/NSF/AURA (CC BY 4.0)");
        view.settings.display.deep_sky_photos = false;
        assert!(nameplate(&view, &sky, &frame, &[]).unwrap().credit.is_empty());
    }

    #[test]
    fn speeds_step_through_backwards_to_forwards() {
        let mut c = Clock::starting_at(2_460_000.0);
        c.slower();
        assert_eq!((c.describe_rate().as_str(), c.running()), ("−1×", Running::Backward));
        c.slower();
        assert_eq!(c.describe_rate(), "−2×");
        c.faster();
        c.faster();
        assert_eq!((c.describe_rate().as_str(), c.running()), ("1×", Running::Forward));
        for _ in 0..4 {
            c.faster();
        }
        assert_eq!(c.describe_rate(), "1 min/s");
        // The fastest and slowest speeds hold.
        for _ in 0..40 {
            c.faster();
        }
        assert_eq!(c.describe_rate(), "8 yr/s");
        for _ in 0..60 {
            c.slower();
        }
        assert_eq!(c.describe_rate(), "−8 yr/s");
    }

    #[test]
    fn speeds_are_a_multiple_of_a_pace() {
        let mut c = Clock::starting_at(2_460_000.0);
        assert_eq!(c.speed(), (1, Pace::Second));
        c.set_speed(4, Pace::Hour);
        assert_eq!((c.speed(), c.describe_rate().as_str(), c.rate()), ((4, Pace::Hour), "4 h/s", 14_400.0));
        // Running backwards keeps the speed; so do pausing and starting again.
        c.run(Running::Backward);
        assert_eq!((c.speed(), c.describe_rate().as_str()), ((4, Pace::Hour), "−4 h/s"));
        c.run(Running::Paused);
        assert_eq!((c.describe_rate().as_str(), c.rate(), c.is_fast()), ("paused", 0.0, false));
        c.set_speed(8, Pace::Year);
        c.run(Running::Forward);
        assert_eq!((c.speed(), c.describe_rate().as_str()), ((8, Pace::Year), "8 yr/s"));
        c.set_speed(2, Pace::Day);
        assert_eq!(c.describe_rate(), "2 d/s");
        c.set_speed(8, Pace::Second);
        assert!(!c.is_fast());
        c.set_speed(1, Pace::Minute);
        assert!(c.is_fast());
        // Paused, the clock stands still whatever its speed.
        c.toggle_pause();
        let jd = c.jd();
        std::thread::sleep(std::time::Duration::from_millis(5));
        assert_eq!(c.jd(), jd);
    }
}
