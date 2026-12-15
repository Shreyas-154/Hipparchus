// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding where the computer is, through Windows' location service.
//!
//! Only when the user asks: the key in Settings, the first-run offer, or
//! the "find my location at start" setting. Windows decides how: GPS if
//! the computer has one, else nearby Wi-Fi networks, else the internet
//! address, and it may consult Microsoft's location service to do so.
//! Hipparchus itself sends nothing. The request runs on its own thread,
//! so the window never waits for it.

// Elsewhere than Windows the request always fails, so the fix and most
// failures are never made there.
#![cfg_attr(not(windows), allow(dead_code))]

use sky_ui::panel::LocationStatus;
use sky_ui::settings::{Formats, Home, round_to};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// How Windows placed the computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Gps,
    WiFi,
    Mobile,
    InternetAddress,
    Other,
}

impl Source {
    fn words(self) -> &'static str {
        match self {
            Source::Gps => "GPS",
            Source::WiFi => "Wi-Fi",
            Source::Mobile => "the mobile network",
            Source::InternetAddress => "the internet address",
            Source::Other => "Windows",
        }
    }
}

/// Where Windows placed the computer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fix {
    pub latitude: f64,
    pub longitude: f64,
    /// Radius within which the computer is, metres.
    pub accuracy: f64,
    /// Height above sea level, metres, when the source measured one well.
    pub height: Option<f64>,
    pub source: Source,
}

/// Why the computer could not be placed.
#[derive(Clone, Debug, PartialEq)]
pub enum Failure {
    /// Location is off, for the computer or for desktop apps.
    Off,
    /// Nothing to place it by: no GPS, Wi-Fi or network.
    NoSource,
    TimedOut,
    /// Not Windows: made only where there is no location service.
    #[cfg_attr(windows, allow(dead_code))]
    Unsupported,
    Other(String),
}

/// Fixes worse than this are only a rough guess (from the internet
/// address, typically several kilometres out).
const ROUGH_METRES: f64 = 1000.0;
/// A new fix this far from the old place gets a new name.
const SAME_PLACE_KM: f64 = 2.0;

/// The request in flight, if any.
#[derive(Default)]
pub struct Locator {
    pending: Option<Receiver<Result<Fix, Failure>>>,
}

impl Locator {
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    /// Starts a request, unless one is already running.
    pub fn start(&mut self) {
        if self.pending.is_some() {
            return;
        }
        let (tx, rx) = channel();
        let spawned = std::thread::Builder::new().name("location".into()).spawn(move || {
            // The window may have closed by the time an answer comes.
            let _ = tx.send(detect());
        });
        match spawned {
            Ok(_) => self.pending = Some(rx),
            Err(e) => {
                let (tx, rx) = channel();
                let _ = tx.send(Err(Failure::Other(e.to_string())));
                self.pending = Some(rx);
            }
        }
    }

    /// The answer, once, when it has come.
    pub fn poll(&mut self) -> Option<Result<Fix, Failure>> {
        let rx = self.pending.as_ref()?;
        let answer = match rx.try_recv() {
            Ok(answer) => answer,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err(Failure::Other("the request stopped".into())),
        };
        self.pending = None;
        Some(answer)
    }
}

/// Distance between two places on a sphere the Earth's mean size, km.
fn distance_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let dp = p2 - p1;
    let dl = (lon2 - lon1).to_radians();
    let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * 6371.0 * a.sqrt().clamp(0.0, 1.0).asin()
}

/// Moves the home site to a fix: latitude and longitude to four decimals
/// (about 10 m), the height if the fix measured it. A place well away from
/// the old one takes the name of the town it is in or near (`nearby`),
/// else is called "My location" until the user names it.
pub fn apply(home: &mut Home, fix: &Fix, nearby: Option<String>) {
    let moved = distance_km(home.latitude, home.longitude, fix.latitude, fix.longitude);
    home.latitude = round_to(fix.latitude.clamp(-90.0, 90.0), 4);
    home.longitude = round_to(fix.longitude, 4);
    if let Some(height) = fix.height {
        home.elevation = height.round().clamp(-450.0, 8850.0);
    }
    if moved > SAME_PLACE_KM {
        home.name = nearby.unwrap_or_else(|| "My location".into());
    }
}

/// What the panel shows after an answer.
pub fn status(answer: &Result<Fix, Failure>, formats: &Formats) -> LocationStatus {
    match answer {
        Ok(fix) => {
            let within = if fix.accuracy < ROUGH_METRES {
                formats.height(fix.accuracy)
            } else {
                formats.distance_km(fix.accuracy / 1000.0)
            };
            let source = fix.source.words();
            if fix.accuracy >= ROUGH_METRES {
                LocationStatus::Found {
                    text: format!(
                        "Only roughly placed: within {within}, from {source}. Turn on Wi-Fi and try again, \
                         or search for your town."
                    ),
                    rough: true,
                }
            } else {
                let height = if fix.height.is_some() { "" } else { " Height above sea level left as it was." };
                LocationStatus::Found { text: format!("Found within {within}, by {source}.{height}"), rough: false }
            }
        }
        Err(Failure::Off) => LocationStatus::Failed {
            text: "Location is off for apps on this computer. Turn on Location, and \"Let desktop apps \
                   access your location\", in Windows Settings."
                .into(),
            settings: true,
        },
        Err(Failure::NoSource) => LocationStatus::Failed {
            text: "Windows has nothing to place this computer by just now (no GPS, Wi-Fi or network). \
                   Search for your town instead."
                .into(),
            settings: false,
        },
        Err(Failure::TimedOut) => LocationStatus::Failed {
            text: "Windows took too long to find this computer. Try again with Wi-Fi on.".into(),
            settings: false,
        },
        Err(Failure::Unsupported) => LocationStatus::Unsupported,
        Err(Failure::Other(why)) => {
            LocationStatus::Failed { text: format!("Windows could not find this computer ({why})."), settings: false }
        }
    }
}

/// A one-line notice for the bottom of the sky.
pub fn notice(answer: &Result<Fix, Failure>, formats: &Formats) -> String {
    match answer {
        Ok(fix) => format!(
            "Showing the sky from {}, {}",
            formats.latitude(round_to(fix.latitude, 4)),
            formats.longitude(round_to(fix.longitude, 4))
        ),
        Err(_) => "Your location was not found; see Settings, Profile".into(),
    }
}

/// True where this build can ask for the location at all.
pub const SUPPORTED: bool = cfg!(windows);

#[cfg(windows)]
fn detect() -> Result<Fix, Failure> {
    use windows::Devices::Geolocation::{
        AltitudeReferenceSystem, Geolocator, PositionAccuracy, PositionSource, PositionStatus,
    };
    use windows::Foundation::TimeSpan;

    // Errors Windows gives when location is switched off, or slow.
    const ACCESS_DENIED: u32 = 0x8007_0005;
    const TIMED_OUT: u32 = 0x8007_05B4;
    let classify = |e: windows::core::Error| match e.code().0 as u32 {
        ACCESS_DENIED => Failure::Off,
        TIMED_OUT => Failure::TimedOut,
        _ => Failure::Other(e.message().trim().trim_end_matches('.').to_string()),
    };
    let seconds = |s: i64| TimeSpan { Duration: s * 10_000_000 };

    let locator = Geolocator::new().map_err(classify)?;
    locator.SetDesiredAccuracy(PositionAccuracy::High).map_err(classify)?;
    match locator.LocationStatus().map_err(classify)? {
        PositionStatus::Disabled => return Err(Failure::Off),
        PositionStatus::NotAvailable => return Err(Failure::NoSource),
        _ => {}
    }
    // A fix up to a minute old will do; give Windows 20 seconds.
    let position = locator
        .GetGeopositionAsyncWithAgeAndTimeout(seconds(60), seconds(20))
        .and_then(|op| op.join())
        .map_err(classify)?;
    let coordinate = position.Coordinate().map_err(classify)?;
    let point = coordinate.Point().map_err(classify)?;
    let place = point.Position().map_err(classify)?;
    let accuracy = coordinate.Accuracy().map_err(classify)?;
    let source = match coordinate.PositionSource().map_err(classify)? {
        PositionSource::Satellite => Source::Gps,
        PositionSource::WiFi => Source::WiFi,
        PositionSource::Cellular => Source::Mobile,
        PositionSource::IPAddress => Source::InternetAddress,
        _ => Source::Other,
    };
    // A height only from a source that measured it against sea level.
    let height_accuracy = coordinate.AltitudeAccuracy().ok().and_then(|r| r.Value().ok());
    let above_sea = point.AltitudeReferenceSystem().ok() == Some(AltitudeReferenceSystem::Geoid);
    let height = (above_sea && height_accuracy.is_some_and(|a| a > 0.0 && a <= 30.0)).then_some(place.Altitude);
    if !(place.Latitude.is_finite() && place.Longitude.is_finite() && accuracy.is_finite()) {
        return Err(Failure::Other("it gave no usable position".into()));
    }
    Ok(Fix { latitude: place.Latitude, longitude: place.Longitude, accuracy: accuracy.max(1.0), height, source })
}

#[cfg(not(windows))]
fn detect() -> Result<Fix, Failure> {
    Err(Failure::Unsupported)
}

/// Opens Windows' location privacy settings.
pub fn open_settings() {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer.exe").arg("ms-settings:privacy-location").spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fix(lat: f64, lon: f64, accuracy: f64, source: Source) -> Fix {
        Fix { latitude: lat, longitude: lon, accuracy, height: None, source }
    }

    #[test]
    fn a_fix_moves_the_home_site() {
        let mut home = Home::default();
        apply(&mut home, &fix(-33.856_789_4, 151.215_312, 40.0, Source::WiFi), None);
        assert_eq!((home.latitude, home.longitude), (-33.8568, 151.2153));
        assert_eq!(home.name, "My location", "far from Greenwich, so renamed");
        let mut home = Home::default();
        apply(
            &mut home,
            &fix(-33.856_789_4, 151.215_312, 40.0, Source::WiFi),
            Some("Sydney, New South Wales, Australia".into()),
        );
        assert_eq!(home.name, "Sydney, New South Wales, Australia", "named by the town it is in");
        assert_eq!(home.elevation, Home::default().elevation, "no height measured");

        let mut named = Home { name: "Back garden".into(), ..Home::default() };
        apply(
            &mut named,
            &Fix { height: Some(52.4), ..fix(51.4772, -0.0012, 12.0, Source::Gps) },
            Some("Greenwich".into()),
        );
        assert_eq!(named.name, "Back garden", "a few metres away keeps its name");
        assert_eq!(named.elevation, 52.0);
    }

    #[test]
    fn answers_read_plainly() {
        let f = Formats::default();
        let found = status(&Ok(fix(-24.6272, -70.4042, 35.0, Source::WiFi)), &f);
        assert_eq!(
            found,
            LocationStatus::Found {
                text: "Found within 35 m, by Wi-Fi. Height above sea level left as it was.".into(),
                rough: false
            }
        );
        let LocationStatus::Found { text, rough } =
            status(&Ok(fix(-24.6272, -70.4042, 4200.0, Source::InternetAddress)), &f)
        else {
            panic!("a rough fix is still a fix")
        };
        assert!(rough && text.contains("within 4 km, from the internet address"), "{text}");
        assert!(matches!(status(&Err(Failure::Off), &f), LocationStatus::Failed { settings: true, .. }));
        assert_eq!(status(&Err(Failure::Unsupported), &f), LocationStatus::Unsupported);
        assert_eq!(
            notice(&Ok(fix(-24.6272, -70.4042, 35.0, Source::WiFi)), &f),
            "Showing the sky from 24.6272° S, 70.4042° W"
        );
    }

    #[test]
    fn distances_on_the_globe() {
        assert!((distance_km(0.0, 0.0, 0.0, 1.0) - 111.19).abs() < 0.01);
        assert!(distance_km(51.4769, -0.0005, 51.4769, -0.0005) < 1e-9);
        assert!((distance_km(90.0, 0.0, -90.0, 0.0) - 20_015.1).abs() < 0.2);
    }
}
