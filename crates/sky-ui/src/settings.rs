// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every setting, declared once (DESIGN.md section 11).
//!
//! Each declaration gives a setting's file, section, key, label, help,
//! kind and range, and how to read and write it in [`Settings`]. The
//! settings panel, its search, the two files and docs/settings.md are all
//! made from these declarations, so they cannot disagree.
//!
//! The settings live in two files in the settings folder. `profile.toml`
//! is the user's profile: who they are, where they observe from, their sky
//! and eyes, and how they like numbers written. `config.toml` holds what
//! the sky shows and how the interface behaves. Keeping them apart means
//! the second can be shared without the first's name, place and age.

use sky_core::sky_quality::SkyQuality;

/// Declares a choice: an enum, the keys written in the files, the labels
/// shown in the panel, and the default.
macro_rules! choice {
    ($(#[$doc:meta])* $name:ident { $($variant:ident = $key:literal : $label:literal),+ $(,)? } default $default:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name { $($variant),+ }

        impl $name {
            /// (file key, label) for each option, in the order shown.
            pub const OPTIONS: &'static [(&'static str, &'static str)] = &[$(($key, $label)),+];

            pub fn key(self) -> &'static str {
                match self { $(Self::$variant => $key),+ }
            }

            pub fn from_key(key: &str) -> Option<Self> {
                match key { $($key => Some(Self::$variant),)+ _ => None }
            }
        }

        impl Default for $name {
            fn default() -> Self { Self::$default }
        }
    };
}

choice!(
    /// How much help and detail the interface gives.
    Experience {
        Beginner = "beginner": "Beginner",
        Observer = "observer": "Observer",
        Expert = "expert": "Expert",
    } default Observer
);

choice!(
    ClockStyle {
        H24 = "24h": "24-hour, 22:30",
        H12 = "12h": "12-hour, 10:30 pm",
    } default H24
);

choice!(
    DateStyle {
        DayMonth = "day-month": "8 Dec 2026",
        MonthDay = "month-day": "Dec 8, 2026",
        Iso = "iso": "2026-12-08",
    } default DayMonth
);

choice!(
    AngleStyle {
        Decimal = "decimal": "Decimal, 46.6°",
        Dms = "dms": "Degrees and minutes, 46° 36′",
    } default Decimal
);

choice!(
    CoordinateStyle {
        Sexagesimal = "sexagesimal": "Hours and degrees, 05h 55m 10s",
        Decimal = "decimal": "Decimal degrees, 88.79°",
    } default Sexagesimal
);

choice!(
    Units {
        Metric = "metric": "Metric, m and km",
        Imperial = "imperial": "Imperial, ft and mi",
    } default Metric
);

choice!(
    /// Size of text and controls.
    InterfaceScale {
        System = "system": "System",
        P75 = "75": "75%",
        P90 = "90": "90%",
        P100 = "100": "100%",
        P110 = "110": "110%",
        P125 = "125": "125%",
        P150 = "150": "150%",
        P175 = "175": "175%",
        P200 = "200": "200%",
    } default System
);

choice!(
    /// The interface's colours; the names match `theme::PALETTES`.
    Colours {
        Night = "night": "Night",
        Midnight = "midnight": "Midnight",
        Aurora = "aurora": "Aurora",
        Graphite = "graphite": "Graphite",
        Alidade = "alidade": "Alidade",
    } default Midnight
);

choice!(
    /// The star pack wanted: Base comes with Hipparchus; the others are
    /// downloads, offered once they exist.
    StarPack {
        Base = "base": "Base",
        Extended = "extended": "Extended",
        Deep = "deep": "Deep",
    } default Base
);

choice!(
    /// Which graphics to draw with, from the next start.
    Graphics {
        Auto = "auto": "Automatic",
        Discrete = "discrete": "Graphics card",
        Integrated = "integrated": "Built-in",
        Software = "software": "Software",
    } default Auto
);

choice!(
    /// How much detail the sky is drawn with, for the graphics in use.
    Quality {
        Auto = "auto": "Automatic",
        High = "high": "High",
        Medium = "medium": "Medium",
        Low = "low": "Low",
    } default Auto
);

impl Quality {
    /// The fraction of the window's width and height the sky is drawn at;
    /// None for Automatic, which the app decides from the graphics.
    pub fn render_scale(self) -> Option<f32> {
        match self {
            Quality::Auto => None,
            Quality::High => Some(1.0),
            Quality::Medium => Some(0.8),
            Quality::Low => Some(0.6),
        }
    }
}

impl InterfaceScale {
    /// The zoom on top of the system's scale; None to follow the system.
    pub fn factor(self) -> Option<f32> {
        self.key().parse::<f32>().ok().map(|p| p / 100.0)
    }
}

impl Experience {
    /// Magnitudes added to the faintest star given a name on the sky.
    pub fn name_depth(self) -> f64 {
        match self {
            Experience::Beginner => -1.0,
            Experience::Observer => 0.0,
            Experience::Expert => 1.0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings {
    pub profile: Profile,
    pub display: Display,
    pub view: StartView,
    pub sound: Sound,
    pub interface: Interface,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Profile {
    pub you: You,
    pub home: Home,
    pub sky: SkyAndEyes,
    pub formats: Formats,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct You {
    pub name: String,
    pub experience: Experience,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Home {
    pub name: String,
    /// Degrees, north positive.
    pub latitude: f64,
    /// Degrees, east positive.
    pub longitude: f64,
    /// Metres above sea level.
    pub elevation: f64,
    /// "system", or a name from the time zone database.
    pub time_zone: String,
    /// Ask Windows where the computer is each time Hipparchus starts.
    pub find_at_start: bool,
}

impl Default for Home {
    fn default() -> Self {
        Self {
            name: "Royal Observatory, Greenwich".into(),
            latitude: 51.4769,
            longitude: -0.0005,
            elevation: 46.0,
            time_zone: SYSTEM_ZONE.into(),
            find_at_start: false,
        }
    }
}

/// The time zone setting that follows the computer's own.
pub const SYSTEM_ZONE: &str = "system";

#[derive(Clone, Debug, PartialEq)]
pub struct SkyAndEyes {
    /// Bortle class, 1 to 9.
    pub bortle: u8,
    /// Faintest star seen overhead, if measured; 0 when not given.
    pub limit: f64,
}

impl Default for SkyAndEyes {
    fn default() -> Self {
        Self { bortle: 4, limit: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Formats {
    pub clock: ClockStyle,
    pub date: DateStyle,
    pub angles: AngleStyle,
    pub coordinates: CoordinateStyle,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    pub stars: bool,
    pub planets: bool,
    pub sun_and_moon: bool,
    /// Galaxies, clusters and nebulae.
    pub deep_sky: bool,
    /// The glow of the Milky Way.
    pub milky_way: bool,
    /// Photographs of the brightest galaxies, clusters and nebulae.
    pub deep_sky_photos: bool,
    pub star_names: bool,
    pub constellation_names: bool,
    pub planet_names: bool,
    pub deep_sky_names: bool,
    /// Constellation figures.
    pub constellations: bool,
    pub boundaries: bool,
    pub altaz_grid: bool,
    pub equatorial_grid: bool,
    pub ground: bool,
    pub compass: bool,
    pub atmosphere: bool,
    pub refraction: bool,
    pub star_brightness: f32,
    pub star_saturation: f32,
}

impl Default for Display {
    fn default() -> Self {
        Self {
            stars: true,
            planets: true,
            sun_and_moon: true,
            deep_sky: true,
            milky_way: true,
            deep_sky_photos: true,
            star_names: true,
            constellation_names: true,
            planet_names: true,
            deep_sky_names: true,
            constellations: true,
            boundaries: false,
            altaz_grid: false,
            equatorial_grid: false,
            ground: true,
            compass: true,
            atmosphere: true,
            refraction: true,
            star_brightness: 1.0,
            star_saturation: 0.6,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct StartView {
    pub azimuth: f64,
    pub altitude: f64,
    pub fov: f64,
}

impl Default for StartView {
    fn default() -> Self {
        Self { azimuth: 180.0, altitude: 25.0, fov: 100.0 }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    /// Background music.
    pub music: bool,
    /// 0 to 1.
    pub volume: f32,
}

impl Default for Sound {
    fn default() -> Self {
        Self { music: true, volume: 0.5 }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Interface {
    pub colours: Colours,
    pub scale: InterfaceScale,
    pub reduced_motion: bool,
    /// The night timeline at the foot of the sky.
    pub timeline: bool,
    /// The time bar at the foot of the sky.
    pub time_bar: bool,
    /// Red night mode: the whole screen in red.
    pub red: bool,
    /// How bright red night mode's brightest red is, 0.1 to 1.
    pub red_brightness: f32,
    /// Which graphics to draw with, from the next start.
    pub graphics: Graphics,
    /// The star pack wanted.
    pub star_pack: StarPack,
    /// Once a day, ask github.com whether a newer version or the star pack
    /// wanted is out. Off until the user turns it on.
    pub updates: bool,
    /// How much detail the sky is drawn with.
    pub quality: Quality,
    /// The frame-time readout, top right.
    pub frame_times: bool,
}

impl Default for Interface {
    fn default() -> Self {
        Self {
            colours: Colours::default(),
            scale: InterfaceScale::default(),
            reduced_motion: false,
            timeline: true,
            time_bar: true,
            red: false,
            red_brightness: 0.6,
            graphics: Graphics::default(),
            star_pack: StarPack::default(),
            updates: false,
            quality: Quality::default(),
            frame_times: false,
        }
    }
}

impl Settings {
    /// The observer's night sky and eyes, from the profile: the measured
    /// limit if given, else the Bortle class.
    pub fn sky_quality(&self) -> SkyQuality {
        let sky = &self.profile.sky;
        if sky.limit > 0.0 { SkyQuality::from_limit(sky.limit) } else { SkyQuality::from_bortle(sky.bortle) }
    }
}

/// Which file a setting is kept in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    Profile,
    Config,
}

impl FileKind {
    pub const ALL: [FileKind; 2] = [FileKind::Profile, FileKind::Config];

    pub fn file_name(self) -> &'static str {
        match self {
            FileKind::Profile => "profile.toml",
            FileKind::Config => "config.toml",
        }
    }

    /// The comment at the top of a new file.
    pub fn header(self) -> &'static str {
        match self {
            FileKind::Profile => {
                "# Your Hipparchus profile: where you observe from, your sky, who you\n\
                 # are, and how you like numbers written. It stays on this computer.\n\
                 # Edit it here (with Hipparchus closed) or in Settings. Delete it to\n\
                 # start again. Every setting is described in docs/settings.md.\n"
            }
            FileKind::Config => {
                "# Hipparchus settings: what the sky shows, sound, and how the\n\
                 # interface looks. Edit them here (with Hipparchus closed) or in\n\
                 # Settings. Delete this file to get the defaults back. Every setting\n\
                 # is described in docs/settings.md.\n"
            }
        }
    }
}

/// The sections of the settings panel, in the order shown. Several
/// sections can share one table in a file: Objects, Names, Lines, Horizon
/// and Light are all `[display]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Objects,
    Names,
    Lines,
    Horizon,
    Light,
    View,
    Location,
    YourSky,
    You,
    Formats,
    Sound,
    Interface,
}

impl Section {
    /// In the order the panel shows them.
    pub const ALL: [Section; 12] = [
        Section::Objects,
        Section::Names,
        Section::Lines,
        Section::Horizon,
        Section::Light,
        Section::View,
        Section::Location,
        Section::YourSky,
        Section::You,
        Section::Formats,
        Section::Sound,
        Section::Interface,
    ];

    /// The table that holds this section's settings in its file.
    pub fn key(self) -> &'static str {
        match self {
            Section::Objects | Section::Names | Section::Lines | Section::Horizon | Section::Light => "display",
            Section::View => "view",
            Section::Location => "home",
            Section::YourSky => "sky",
            Section::You => "you",
            Section::Formats => "formats",
            Section::Sound => "sound",
            Section::Interface => "interface",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Section::Objects => "Objects",
            Section::Names => "Names",
            Section::Lines => "Lines and grids",
            Section::Horizon => "Horizon",
            Section::Light => "Light and colour",
            Section::View => "Starting view",
            Section::Location => "Location",
            Section::YourSky => "Your sky",
            Section::You => "You",
            Section::Formats => "Formats",
            Section::Sound => "Sound",
            Section::Interface => "Interface",
        }
    }

    /// The comment over the section's table in a new file.
    pub fn table_title(self) -> &'static str {
        match self.key() {
            "display" => "What the sky shows",
            _ => self.title(),
        }
    }

    pub fn file(self) -> FileKind {
        match self {
            Section::Location | Section::YourSky | Section::You | Section::Formats => FileKind::Profile,
            _ => FileKind::Config,
        }
    }

    /// The first section kept in table `key`.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.key() == key)
    }
}

/// A setting's value, as read from a file or a widget.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Bool(bool),
    Number(f64),
    Text(String),
}

/// How a number is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    None,
    /// An angle in degrees.
    Degrees,
    Latitude,
    Longitude,
    /// A height in metres, shown in feet with imperial units.
    Height,
    /// A multiple, written 1.25×.
    Times,
    /// A fraction 0 to 1, shown as a percentage.
    Percent,
    Years,
    Magnitude,
}

/// A number that may be left out. The files write 0 for "not given".
#[derive(Clone, Copy, Debug)]
pub struct Optional {
    /// Shown when the number is not given.
    pub unset: &'static str,
    /// The value to start from when the user gives one.
    pub initial: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct NumberSpec {
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub decimals: usize,
    pub unit: Unit,
    pub optional: Option<Optional>,
    /// Words for a value, shown beside it (the Bortle classes).
    pub describe: Option<fn(f64) -> &'static str>,
}

#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Toggle,
    Number(NumberSpec),
    Text {
        max_chars: usize,
        hint: &'static str,
    },
    Choice(&'static [(&'static str, &'static str)]),
    /// "system" or a time zone database name.
    TimeZone,
}

/// One setting's declaration.
pub struct Spec {
    pub section: Section,
    pub key: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub kind: Kind,
    pub get: fn(&Settings) -> Value,
    pub set: fn(&mut Settings, Value),
}

impl std::fmt::Debug for Spec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Spec({})", self.path())
    }
}

impl Spec {
    /// "section.key", as in docs/settings.md and in problem reports.
    pub fn path(&self) -> String {
        format!("{}.{}", self.section.key(), self.key)
    }

    pub fn file(&self) -> FileKind {
        self.section.file()
    }

    pub fn default_value(&self) -> Value {
        (self.get)(&Settings::default())
    }

    pub fn is_default(&self, s: &Settings) -> bool {
        (self.get)(s) == self.default_value()
    }

    pub fn reset(&self, s: &mut Settings) {
        (self.set)(s, self.default_value());
    }

    /// True if `query` (any case) appears in the label, help, section or
    /// key. An empty query matches everything.
    pub fn matches(&self, query: &str) -> bool {
        let q = query.trim().to_lowercase();
        q.is_empty()
            || [self.label, self.help, self.section.title(), self.key].iter().any(|t| t.to_lowercase().contains(&q))
            || match self.kind {
                Kind::Choice(options) => options.iter().any(|(_, label)| label.to_lowercase().contains(&q)),
                _ => false,
            }
    }

    /// Checks a value read from a file. Returns the value to use and, if
    /// it had to be changed, a note saying how; or an error if it cannot
    /// be used at all (the default is used then).
    pub fn validate(&self, value: Value) -> Result<(Value, Option<String>), String> {
        let path = self.path();
        match (&self.kind, value) {
            (Kind::Toggle, Value::Bool(b)) => Ok((Value::Bool(b), None)),
            (Kind::Toggle, other) => Err(format!("{path} should be true or false, not {}", describe(&other))),
            (Kind::Number(n), Value::Number(x)) => {
                if !x.is_finite() {
                    return Err(format!("{path} should be a number, not {x}"));
                }
                if n.optional.is_some() && x == 0.0 {
                    return Ok((Value::Number(0.0), None));
                }
                let rounded = round_to(x, n.decimals);
                let clamped = rounded.clamp(n.min, n.max);
                let note = (clamped != rounded)
                    .then(|| format!("{path} = {x} is outside {} to {}; using {clamped}", n.min, n.max));
                Ok((Value::Number(clamped), note))
            }
            (Kind::Number(_), other) => Err(format!("{path} should be a number, not {}", describe(&other))),
            (Kind::Text { max_chars, .. }, Value::Text(t)) => {
                let clean: String = t.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
                let clean = clean.trim().to_string();
                if clean.chars().count() > *max_chars {
                    let cut: String = clean.chars().take(*max_chars).collect();
                    Ok((Value::Text(cut), Some(format!("{path} is longer than {max_chars} characters; cut short"))))
                } else {
                    Ok((Value::Text(clean), None))
                }
            }
            (Kind::Text { .. }, other) => Err(format!("{path} should be text in quotes, not {}", describe(&other))),
            (Kind::Choice(options), Value::Text(t)) => match options.iter().find(|(k, _)| *k == t.trim()) {
                Some((k, _)) => Ok((Value::Text((*k).to_string()), None)),
                None => {
                    let keys: Vec<String> = options.iter().map(|(k, _)| format!("\"{k}\"")).collect();
                    Err(format!("{path} = \"{t}\" is not one of {}", keys.join(", ")))
                }
            },
            (Kind::Choice(_), other) => Err(format!("{path} should be text in quotes, not {}", describe(&other))),
            (Kind::TimeZone, Value::Text(t)) => {
                let t = t.trim();
                if t == SYSTEM_ZONE || crate::format::zone_exists(t) {
                    Ok((Value::Text(t.to_string()), None))
                } else {
                    Err(format!("{path} = \"{t}\" is not a time zone this computer knows (try \"system\")"))
                }
            }
            (Kind::TimeZone, other) => Err(format!("{path} should be text in quotes, not {}", describe(&other))),
        }
    }
}

fn describe(v: &Value) -> String {
    match v {
        Value::Bool(b) => b.to_string(),
        Value::Number(x) => x.to_string(),
        Value::Text(t) => format!("\"{t}\""),
    }
}

/// Rounds to `decimals` places, so values carried in single precision
/// (0.6000000238) are written as typed (0.6).
pub fn round_to(x: f64, decimals: usize) -> f64 {
    let scale = 10f64.powi(decimals.min(9) as i32);
    (x * scale).round() / scale
}

fn bortle_words(class: f64) -> &'static str {
    let i = (class.round().clamp(1.0, 9.0) as usize).saturating_sub(1);
    sky_core::sky_quality::BORTLE_NAMES.get(i).copied().unwrap_or("")
}

macro_rules! spec {
    ($section:ident . $key:literal, $label:literal, $help:literal, $kind:expr, bool $($f:ident).+) => {
        Spec { section: Section::$section, key: $key, label: $label, help: $help, kind: $kind,
            get: |s| Value::Bool(s.$($f).+),
            set: |s, v| if let Value::Bool(b) = v { s.$($f).+ = b; } }
    };
    ($section:ident . $key:literal, $label:literal, $help:literal, $kind:expr, f64 $($f:ident).+) => {
        Spec { section: Section::$section, key: $key, label: $label, help: $help, kind: $kind,
            get: |s| Value::Number(s.$($f).+),
            set: |s, v| if let Value::Number(x) = v { s.$($f).+ = x; } }
    };
    ($section:ident . $key:literal, $label:literal, $help:literal, $kind:expr, f32 $($f:ident).+) => {
        Spec { section: Section::$section, key: $key, label: $label, help: $help, kind: $kind,
            get: |s| Value::Number(round_to(f64::from(s.$($f).+), 6)),
            set: |s, v| if let Value::Number(x) = v { s.$($f).+ = x as f32; } }
    };
    ($section:ident . $key:literal, $label:literal, $help:literal, $kind:expr, int $($f:ident).+) => {
        Spec { section: Section::$section, key: $key, label: $label, help: $help, kind: $kind,
            get: |s| Value::Number(f64::from(s.$($f).+)),
            set: |s, v| if let Value::Number(x) = v { s.$($f).+ = x.round() as _; } }
    };
    ($section:ident . $key:literal, $label:literal, $help:literal, $kind:expr, text $($f:ident).+) => {
        Spec { section: Section::$section, key: $key, label: $label, help: $help, kind: $kind,
            get: |s| Value::Text(s.$($f).+.clone()),
            set: |s, v| if let Value::Text(t) = v { s.$($f).+ = t; } }
    };
    ($section:ident . $key:literal, $label:literal, $help:literal, choice $ty:ident, $($f:ident).+) => {
        Spec { section: Section::$section, key: $key, label: $label, help: $help, kind: Kind::Choice($ty::OPTIONS),
            get: |s| Value::Text(s.$($f).+.key().to_string()),
            set: |s, v| if let Value::Text(t) = v && let Some(c) = $ty::from_key(&t) { s.$($f).+ = c; } }
    };
}

const fn number(min: f64, max: f64, step: f64, decimals: usize, unit: Unit) -> Kind {
    Kind::Number(NumberSpec { min, max, step, decimals, unit, optional: None, describe: None })
}

/// Every setting, in the order the panel shows them: within each tab, the
/// ones reached for most come first.
pub static SPECS: &[Spec] = &[
    // config.toml: what the sky shows
    spec!(Objects."stars", "Stars",
        "Every star brighter than the sky and field allow.",
        Kind::Toggle, bool display.stars),
    spec!(Objects."planets", "Planets",
        "Mercury, Venus, Mars, Jupiter, Saturn, Uranus and Neptune, and the dwarf planet Pluto, \
         which takes a large telescope: zoom right in, or search for it and Visit.",
        Kind::Toggle, bool display.planets),
    spec!(Objects."sun_and_moon", "Sun and Moon",
        "Their discs. Off hides them, but the daylight and moonlight they give stay.",
        Kind::Toggle, bool display.sun_and_moon),
    spec!(Objects."deep_sky", "Galaxies, clusters and nebulae",
        "Deep-sky objects from OpenNGC, as chart symbols at their true size and tilt: galaxies \
         as ellipses, open clusters as dashed circles, globular clusters as crossed circles, \
         nebulae as squares. More appear as you zoom in.",
        Kind::Toggle, bool display.deep_sky),
    spec!(Objects."milky_way", "Milky Way",
        "The glow of the billions of faint stars of our galaxy, with its dark lanes of dust, \
         from NASA's Deep Star Maps (Gaia DR2). Twilight, moonlight and light pollution hide it \
         as they do outdoors. Key W.",
        Kind::Toggle, bool display.milky_way),
    spec!(Objects."deep_sky_photos", "Photos of nebulae and galaxies",
        "Photographs of thirty-one of the finest galaxies, clusters and nebulae, from ESO, NOIRLab \
         and ESA/Hubble, at their true place, size and brightness; every other galaxy, globular \
         cluster and nebula glows as a telescope shows it, from the catalogue's size and \
         brightness. Each fades in as you zoom toward it; the sky's own light hides it as it \
         would outdoors. Key P.",
        Kind::Toggle, bool display.deep_sky_photos),
    spec!(Names."star_names", "Star names",
        "Names of the brighter named stars; more appear as you zoom in.",
        Kind::Toggle, bool display.star_names),
    spec!(Names."constellation_names", "Constellation names",
        "The name of each constellation, at the middle of its figure.",
        Kind::Toggle, bool display.constellation_names),
    spec!(Names."planet_names", "Planet names",
        "Names of the Sun, Moon and planets. A selected one is always named.",
        Kind::Toggle, bool display.planet_names),
    spec!(Names."deep_sky_names", "Deep-sky names",
        "Messier numbers and common names, such as M31 or Orion Nebula; more as you zoom in.",
        Kind::Toggle, bool display.deep_sky_names),
    spec!(Lines."constellations", "Constellation figures",
        "Lines joining the stars of each constellation, drawn for Hipparchus. Key C.",
        Kind::Toggle, bool display.constellations),
    spec!(Lines."boundaries", "Constellation boundaries",
        "The IAU borders between the constellations, dashed. Key B.",
        Kind::Toggle, bool display.boundaries),
    spec!(Lines."altaz_grid", "Altitude-azimuth grid",
        "Lines of equal altitude and azimuth. Key A.",
        Kind::Toggle, bool display.altaz_grid),
    spec!(Lines."equatorial_grid", "Equatorial grid",
        "Lines of right ascension and declination of date. Key E.",
        Kind::Toggle, bool display.equatorial_grid),
    spec!(Horizon."ground", "Ground",
        "Draw the ground below the horizon. Off shows the sky beneath it too. Key G.",
        Kind::Toggle, bool display.ground),
    spec!(Horizon."compass", "Compass points",
        "N, NE, E and the rest along the horizon.",
        Kind::Toggle, bool display.compass),
    spec!(Light."atmosphere", "Daylight and twilight",
        "Draw the lit sky of day and twilight, and your light pollution, which hide the stars \
         as the real sky does. Off shows the stars at any hour. Key D.",
        Kind::Toggle, bool display.atmosphere),
    spec!(Light."refraction", "Refraction",
        "Bend starlight through the air as it really is, which lifts stars near the horizon \
         by up to half a degree. Off shows the airless, geometric sky. Shift+R.",
        Kind::Toggle, bool display.refraction),
    spec!(Light."star_brightness", "Star brightness",
        "Multiplies the brightness of every star.",
        number(0.25, 4.0, 0.05, 2, Unit::Times), f32 display.star_brightness),
    spec!(Light."star_saturation", "Star colour",
        "0 draws every star white; 100% gives each the full colour of its temperature. \
         A fraction from 0 to 1 in the file.",
        number(0.0, 1.0, 0.05, 2, Unit::Percent), f32 display.star_saturation),
    spec!(View."azimuth", "Azimuth",
        "Where the view points when Hipparchus starts, from north through east. \
         The Home key returns here.",
        number(0.0, 360.0, 1.0, 1, Unit::Degrees), f64 view.azimuth),
    spec!(View."altitude", "Altitude",
        "How high the starting view points.",
        number(-90.0, 90.0, 1.0, 1, Unit::Degrees), f64 view.altitude),
    spec!(View."fov", "Field of view",
        "How much sky the starting view shows, top to bottom.",
        number(1.0, 200.0, 1.0, 1, Unit::Degrees), f64 view.fov),
    // profile.toml
    spec!(Location."name", "Place",
        "What to call this place on the site nameplate.",
        Kind::Text { max_chars: 60, hint: "Place name" }, text profile.home.name),
    spec!(Location."latitude", "Latitude",
        "Degrees, north positive. Four decimals place you to about 10 m.",
        number(-90.0, 90.0, 0.0001, 4, Unit::Latitude), f64 profile.home.latitude),
    spec!(Location."longitude", "Longitude",
        "Degrees, east positive.",
        number(-180.0, 180.0, 0.0001, 4, Unit::Longitude), f64 profile.home.longitude),
    spec!(Location."elevation", "Height above sea level",
        "Sets the air pressure used for refraction and the depth of air above you. \
         Metres in the file.",
        number(-450.0, 8850.0, 1.0, 0, Unit::Height), f64 profile.home.elevation),
    spec!(Location."time_zone", "Time zone",
        "Local times are shown in this zone, with its daylight-saving rules. System follows \
         this computer's own setting.",
        Kind::TimeZone, text profile.home.time_zone),
    spec!(Location."find_at_start", "Find my location at start",
        "Each time Hipparchus starts, ask Windows where this computer is and show the sky \
         from there. Windows uses GPS if the computer has it, else nearby Wi-Fi networks, \
         and may ask Microsoft's location service to do so; Hipparchus sends nothing itself.",
        Kind::Toggle, bool profile.home.find_at_start),
    spec!(YourSky."bortle", "Bortle class",
        "How dark your sky is on a clear, moonless night, from 1 (a remote desert) to 9 \
         (a city centre). The sky view adds that much light pollution, which hides faint \
         stars as it does outdoors. Applies while daylight is drawn (key D).",
        Kind::Number(NumberSpec { min: 1.0, max: 9.0, step: 1.0, decimals: 0, unit: Unit::None,
            optional: None, describe: Some(bortle_words) }),
        int profile.sky.bortle),
    spec!(YourSky."limit", "Faintest star you see",
        "Optional. The faintest star you can see overhead on a moonless night, if you have \
         measured it, for example by counting the stars inside a known triangle. When given, \
         it replaces the Bortle class. The file writes 0 for not given.",
        Kind::Number(NumberSpec { min: 2.0, max: 8.0, step: 0.1, decimals: 1, unit: Unit::Magnitude,
            optional: Some(Optional { unset: "Not measured", initial: 6.0 }), describe: None }),
        f64 profile.sky.limit),
    spec!(You."experience", "Experience",
        "Beginner names fewer stars, keeps readouts plain and shows help under each setting. \
         Expert names more stars and adds catalogue numbers and J2000 coordinates to readouts.",
        choice Experience, profile.you.experience),
    spec!(You."name", "Name",
        "Optional. Written into your screenshots as their author, and later onto observing logs. \
         Leave it empty to keep screenshots anonymous.",
        Kind::Text { max_chars: 80, hint: "Optional" }, text profile.you.name),
    spec!(Formats."clock", "Clock",
        "How times of day are written.",
        choice ClockStyle, profile.formats.clock),
    spec!(Formats."date", "Dates",
        "How dates are written.",
        choice DateStyle, profile.formats.date),
    spec!(Formats."angles", "Angles",
        "Altitude, azimuth, latitude and longitude.",
        choice AngleStyle, profile.formats.angles),
    spec!(Formats."coordinates", "Right ascension and declination",
        "Hours, minutes and seconds with degrees, minutes and seconds, as catalogues print \
         them; or both in decimal degrees.",
        choice CoordinateStyle, profile.formats.coordinates),
    spec!(Formats."units", "Units",
        "Heights and distances.",
        choice Units, profile.formats.units),
    // config.toml: sound and the interface
    spec!(Sound."music", "Music",
        "A quiet loop made for Hipparchus, played while you look at the sky. It pauses while \
         the window is minimised. Key M turns it off and on.",
        Kind::Toggle, bool sound.music),
    spec!(Sound."volume", "Volume",
        "How loud the music plays. A fraction from 0 to 1 in the file.",
        number(0.0, 1.0, 0.05, 2, Unit::Percent), f32 sound.volume),
    spec!(Interface."colours", "Colours",
        "The colours of panels and keys. Midnight is deep blue that continues the night sky; \
         Night takes the logo's navy, white and gold; Aurora is blue-black with teal; Graphite \
         is neutral grey with brass; Alidade is the first brass design.",
        choice Colours, interface.colours),
    spec!(Interface."red", "Red night mode",
        "Shows the whole screen, sky included, in dim red, which keeps your eyes adapted to the \
         dark at the telescope. Overrides the colours. Key R, or the Red key at the top.",
        Kind::Toggle, bool interface.red),
    spec!(Interface."red_brightness", "Red brightness",
        "How bright the brightest red is in red night mode. Lower it until the screen is just \
         readable. A fraction from 0.1 to 1 in the file.",
        number(0.1, 1.0, 0.05, 2, Unit::Percent), f32 interface.red_brightness),
    spec!(Interface."scale", "Interface size",
        "Size of text and controls. System follows this computer's display scaling.",
        choice InterfaceScale, interface.scale),
    spec!(Interface."reduced_motion", "Reduced motion",
        "Interface changes happen at once instead of easing in.",
        Kind::Toggle, bool interface.reduced_motion),
    spec!(Interface."star_pack", "Star pack",
        "How many stars you would like. Base, 118,000 stars, comes with Hipparchus. Extended \
         (about 30 million stars, about 600 MB) and Deep (about 300 million, about 6 GB) are \
         downloads that arrive in a later update; Hipparchus will offer the one chosen here when \
         they do.",
        choice StarPack, interface.star_pack),
    spec!(Interface."updates", "Tell me when updates are out",
        "Once a day, when Hipparchus starts, ask github.com whether a newer version is out, or \
         the star pack chosen above, and say so with a link to what is new. The request carries \
         only the version you have; nothing is downloaded or installed unless you do it. Off \
         until you turn it on. Windows only for now.",
        Kind::Toggle, bool interface.updates),
    spec!(Interface."graphics", "Graphics",
        "What draws the sky. Automatic takes the fastest graphics this computer has, and draws \
         in software if no graphics driver works. Built-in graphics run cooler and save a \
         laptop's battery; Software is slow but works anywhere. Takes effect when Hipparchus \
         next starts.",
        choice Graphics, interface.graphics),
    spec!(Interface."quality", "Quality",
        "How sharply the sky is drawn. High draws it at the window's full resolution; Medium at \
         80% and Low at 60%, then stretched to fit, which makes each frame much cheaper for \
         modest graphics. Panels and text stay sharp at any quality. Automatic chooses High \
         for a graphics card, Medium for built-in graphics and Low for software drawing.",
        choice Quality, interface.quality),
    spec!(Interface."frame_times", "Frame times",
        "Shows, top right, how many frames are drawn each second and what is drawing them. \
         Key F3.",
        Kind::Toggle, bool interface.frame_times),
    spec!(Interface."timeline", "Night timeline",
        "The night from sunset to sunrise at the foot of the sky, in its twilight tones, with the \
         Moon's hours and the selected object's height. Drag along it to move through the night. \
         Key L.",
        Kind::Toggle, bool interface.timeline),
    spec!(Interface."time_bar", "Time bar",
        "At the foot of the sky: run time forwards or backwards at 1, 2, 4 or 8 seconds, minutes, \
         hours, days or years each second, pause it, step a day, or go to any date and time on \
         its calendar. Keys: Space pauses, [ and ] go slower and faster, - and = step a day, N \
         comes back to now. Key K shows or hides the bar.",
        Kind::Toggle, bool interface.time_bar),
];

/// Copies into `saved` each setting that differs between `before` and
/// `after`. The app keeps the settings in effect (which may hold changes
/// given on the command line) apart from what the files should hold; only
/// what the user changes is carried across. Returns true if anything was.
pub fn carry_changes(saved: &mut Settings, before: &Settings, after: &Settings) -> bool {
    if before == after {
        return false;
    }
    for spec in SPECS {
        let now = (spec.get)(after);
        if now != (spec.get)(before) {
            (spec.set)(saved, now);
        }
    }
    true
}

/// The declaration of the setting at "section.key".
pub fn spec(path: &str) -> Option<&'static Spec> {
    SPECS.iter().find(|s| s.path() == path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_reads_back_what_was_written() {
        let mut s = Settings::default();
        for spec in SPECS {
            let v = (spec.get)(&s);
            (spec.set)(&mut s, v.clone());
            assert_eq!((spec.get)(&s), v, "{}", spec.path());
            assert!(spec.validate(v).is_ok(), "default of {} fails its own check", spec.path());
        }
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn paths_are_unique_and_sections_ordered() {
        let mut seen = std::collections::HashSet::new();
        let mut last = 0;
        for spec in SPECS {
            assert!(seen.insert(spec.path()), "{} declared twice", spec.path());
            let index = Section::ALL.iter().position(|s| *s == spec.section).unwrap();
            assert!(index >= last, "{} is out of section order", spec.path());
            last = index;
            assert!(!spec.help.contains('\u{2014}'), "no em dashes: {}", spec.path());
            assert!(!spec.label.ends_with('.'), "{}", spec.path());
        }
    }

    #[test]
    fn values_are_checked() {
        let lat = spec("home.latitude").unwrap();
        assert_eq!(lat.validate(Value::Number(12.345_678)).unwrap().0, Value::Number(12.3457));
        let (v, note) = lat.validate(Value::Number(95.0)).unwrap();
        assert_eq!(v, Value::Number(90.0));
        assert!(note.unwrap().contains("outside"));
        assert!(lat.validate(Value::Text("north".into())).is_err());
        assert!(lat.validate(Value::Number(f64::NAN)).is_err());

        let limit = spec("sky.limit").unwrap();
        assert_eq!(limit.validate(Value::Number(0.0)).unwrap().0, Value::Number(0.0), "0 means not given");
        assert_eq!(limit.validate(Value::Number(1.0)).unwrap().0, Value::Number(2.0));
        assert!(spec("you.age").is_none(), "age is no longer asked");

        let clock = spec("formats.clock").unwrap();
        assert!(clock.validate(Value::Text("12h".into())).is_ok());
        assert!(clock.validate(Value::Text("25h".into())).unwrap_err().contains("\"24h\""));

        let name = spec("you.name").unwrap();
        let (v, note) = name.validate(Value::Text("A\nB".into())).unwrap();
        assert_eq!(v, Value::Text("A B".into()));
        assert!(note.is_none());
        assert!(name.validate(Value::Text("x".repeat(200))).unwrap().1.is_some());

        let zone = spec("home.time_zone").unwrap();
        assert!(zone.validate(Value::Text("system".into())).is_ok());
        assert!(zone.validate(Value::Text("Europe/London".into())).is_ok());
        assert!(zone.validate(Value::Text("Mars/Olympus".into())).is_err());
    }

    #[test]
    fn search_finds_settings_by_any_word() {
        let hits = |q: &str| SPECS.iter().filter(|s| s.matches(q)).map(Spec::path).collect::<Vec<_>>();
        assert_eq!(hits("").len(), SPECS.len());
        assert!(hits("bortle").contains(&"sky.bortle".to_string()));
        assert!(hits("LIGHT POLLUTION").contains(&"sky.bortle".to_string()));
        assert!(hits("12-hour").contains(&"formats.clock".to_string()));
        assert!(hits("music").contains(&"sound.music".to_string()));
        assert!(hits("planets").contains(&"display.planets".to_string()));
        assert!(hits("gps").contains(&"home.find_at_start".to_string()));
        assert!(hits("zzzz").is_empty());
    }

    #[test]
    fn sections_share_tables_in_one_file() {
        for spec in SPECS {
            assert_eq!(
                spec.file(),
                Section::from_key(spec.section.key()).map_or(spec.file(), Section::file),
                "{}",
                spec.path()
            );
        }
        assert_eq!(Section::Objects.key(), Section::Light.key());
        assert_eq!(Section::from_key("display"), Some(Section::Objects));
        assert_eq!(Section::Location.file(), FileKind::Profile);
        assert_eq!(Section::Sound.file(), FileKind::Config);
        assert_eq!(Colours::default(), Colours::Midnight);
    }

    #[test]
    fn only_what_changed_is_carried_to_the_files() {
        // The command line moved the observer for this run only.
        let saved = Settings::default();
        let mut live = saved.clone();
        live.profile.home.latitude = -24.6;
        live.profile.home.name = "Custom location".into();
        let before = live.clone();
        live.display.ground = false;
        live.profile.you.experience = Experience::Expert;
        let mut files = saved.clone();
        assert!(carry_changes(&mut files, &before, &live));
        assert!(!files.display.ground && files.profile.you.experience == Experience::Expert);
        assert_eq!(files.profile.home, Settings::default().profile.home, "the command line is not saved");
        assert!(!carry_changes(&mut files, &live, &live));
    }

    #[test]
    fn the_profile_sets_the_sky() {
        let mut s = Settings::default();
        assert_eq!(s.sky_quality(), SkyQuality::from_bortle(4));
        s.profile.sky.limit = 5.0;
        assert!((s.sky_quality().limit() - 5.0).abs() < 1e-6, "a measured limit wins");
        assert_eq!(InterfaceScale::P125.factor(), Some(1.25));
        assert_eq!(InterfaceScale::System.factor(), None);
    }
}
