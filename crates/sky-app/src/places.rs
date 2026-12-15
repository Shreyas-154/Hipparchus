// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding a town or city by name, with no network: the place list
//! (places.tsv, from GeoNames) is read on its own thread the first time
//! it is wanted, so the window never waits for it. Choosing a place moves
//! the profile's home site there: its name, coordinates, height and time
//! zone.

use sky_catalog::{PLACES_FILE, Place, Places};
use sky_ui::format::zone_exists;
use sky_ui::panel::{PlaceAnswer, PlaceRow};
use sky_ui::settings::{Formats, Home, SYSTEM_ZONE, round_to};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

/// How many towns and cities the list shows.
pub const PLACE_ROWS: usize = 8;
/// The longest home-site name (the profile's limit).
const NAME_CHARS: usize = 60;
/// A located computer this close to a town is said to be in it, and
/// within `NEAR_KM` near it.
const IN_KM: f64 = 3.0;
const NEAR_KM: f64 = 25.0;

/// The place list: not read until wanted, then read once.
#[derive(Default)]
pub struct PlaceList {
    dir: Option<PathBuf>,
    started: AtomicBool,
    list: Arc<OnceLock<Result<Places, String>>>,
}

/// Where the place list has got to.
pub enum Lookup<'a> {
    Ready(&'a Places),
    Reading,
    Unavailable(&'a str),
}

impl PlaceList {
    /// The list in the sky-data folder `dir`, unread.
    pub fn new(dir: PathBuf) -> Self {
        Self { dir: Some(dir), ..Self::default() }
    }

    /// Starts reading the list on its own thread, unless already started.
    pub fn start(&self) {
        if self.started.swap(true, Ordering::Relaxed) {
            return;
        }
        let Some(dir) = self.dir.clone() else {
            let _ = self.list.set(Err(missing()));
            return;
        };
        let list = Arc::clone(&self.list);
        let spawned = std::thread::Builder::new().name("places".into()).spawn(move || {
            let read = if dir.join(PLACES_FILE).exists() {
                Places::load(&dir).map_err(|e| format!("The list of towns and cities could not be read: {e}"))
            } else {
                Err(missing())
            };
            let _ = list.set(read);
        });
        if let Err(e) = spawned {
            let _ = self.list.set(Err(format!("The list of towns and cities could not be read: {e}")));
        }
    }

    /// The list, if it has been read; starts reading it if not.
    pub fn get(&self) -> Lookup<'_> {
        self.start();
        match self.list.get() {
            Some(Ok(places)) => Lookup::Ready(places),
            Some(Err(why)) => Lookup::Unavailable(why),
            None => Lookup::Reading,
        }
    }

    /// The list, waiting for it to be read: for the command line and
    /// screenshots, which have nothing else to do meanwhile.
    pub fn wait(&self) -> Result<&Places, &str> {
        self.start();
        match self.list.wait() {
            Ok(places) => Ok(places),
            Err(why) => Err(why),
        }
    }
}

fn missing() -> String {
    format!(
        "The list of towns and cities is not installed. Build it with: python tools/pipeline/skydata.py places \
         (it goes into {PLACES_FILE} in the sky-data folder)."
    )
}

/// The place search's answer to `query`, and which place each row is.
pub fn search(list: &PlaceList, query: &str, formats: &Formats) -> (PlaceAnswer, Vec<usize>) {
    let places = match list.get() {
        Lookup::Ready(places) => places,
        Lookup::Reading => return (PlaceAnswer::Reading, Vec::new()),
        Lookup::Unavailable(why) => return (PlaceAnswer::Unavailable(why.to_string()), Vec::new()),
    };
    let hits = places.search(query, PLACE_ROWS);
    let rows = hits
        .iter()
        .filter_map(|hit| {
            let place = places.get(hit.index)?;
            let title = match hit.called {
                Some(other) => format!("{} ({other})", place.name),
                None => place.name.to_string(),
            };
            Some(PlaceRow { title, detail: detail(&place, formats) })
        })
        .collect();
    (PlaceAnswer::Rows(rows), hits.iter().map(|h| h.index).collect())
}

/// "Maharashtra, India · 19.07° N, 72.88° E · 8 m"
fn detail(place: &Place, formats: &Formats) -> String {
    format!(
        "{} \u{b7} {} \u{b7} {}",
        place.whereabouts(),
        formats.rough_position(place.latitude, place.longitude),
        formats.height(place.height)
    )
}

/// Moves the home site to `place`. Its time zone becomes the place's,
/// unless the setting follows the computer and the computer is already
/// in that zone (`system_zone`), or the zone database does not know it.
pub fn move_to(home: &mut Home, place: &Place, system_zone: Option<&str>) {
    home.name = place.title(NAME_CHARS);
    home.latitude = round_to(place.latitude.clamp(-90.0, 90.0), 4);
    home.longitude = round_to(place.longitude, 4);
    home.elevation = place.height.clamp(-450.0, 8850.0);
    let already = home.time_zone == SYSTEM_ZONE && system_zone == Some(place.zone);
    if !already && zone_exists(place.zone) {
        home.time_zone = place.zone.to_string();
    }
}

/// What to call a spot `km` from `place`: the town itself when close,
/// "Near" it within 25 km; None farther away.
pub fn name_near(place: &Place, km: f64) -> Option<String> {
    if km <= IN_KM {
        Some(place.title(NAME_CHARS))
    } else if km <= NEAR_KM {
        Some(format!("Near {}", place.title(NAME_CHARS - 5)))
    } else {
        None
    }
}

/// The town or city nearest a point, as a name for it, if the list has
/// been read and one is close enough.
pub fn nearby_name(list: &PlaceList, latitude: f64, longitude: f64) -> Option<String> {
    let Lookup::Ready(places) = list.get() else { return None };
    let (index, km) = places.nearest(latitude, longitude)?;
    name_near(&places.get(index)?, km)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(zone: &str) -> Place<'_> {
        Place {
            name: "San Pedro de Atacama",
            region: "Antofagasta",
            country: "Chile",
            country_code: "CL",
            latitude: -22.9111,
            longitude: -68.2011,
            height: 2444.0,
            zone,
            population: 10960,
        }
    }

    #[test]
    fn choosing_a_place_moves_the_home_site() {
        let mut home = Home::default();
        move_to(&mut home, &place("America/Santiago"), Some("Europe/London"));
        assert_eq!(home.name, "San Pedro de Atacama, Antofagasta, Chile");
        assert_eq!((home.latitude, home.longitude, home.elevation), (-22.9111, -68.2011, 2444.0));
        assert_eq!(home.time_zone, "America/Santiago");

        let mut home = Home::default();
        move_to(&mut home, &place("Europe/London"), Some("Europe/London"));
        assert_eq!(home.time_zone, SYSTEM_ZONE, "already the computer's zone");

        let mut home = Home::default();
        move_to(&mut home, &place("Nowhere/Atlantis"), None);
        assert_eq!(home.time_zone, SYSTEM_ZONE, "an unknown zone is not set");
    }

    #[test]
    fn a_located_spot_is_named_by_the_nearest_town() {
        let p = place("America/Santiago");
        assert_eq!(name_near(&p, 1.2).as_deref(), Some("San Pedro de Atacama, Antofagasta, Chile"));
        assert_eq!(name_near(&p, 12.0).as_deref(), Some("Near San Pedro de Atacama, Antofagasta, Chile"));
        assert_eq!(name_near(&p, 40.0), None);
    }

    #[test]
    fn rows_say_where_each_place_is() {
        let text = "# Hipparchus places, format 1\nC\tCL\tCHL\tChile\nR\tCL\tAntofagasta\nZ\tAmerica/Santiago\n\
                    P\tSan Pedro de Atacama\t0\t-22.9111\t-68.2011\t2444\t0\t10960\tAtacama Town\n";
        let list = PlaceList::default();
        let _ = list.list.set(Places::parse(text));
        list.started.store(true, Ordering::Relaxed);
        let (answer, found) = search(&list, "atacama town", &Formats::default());
        assert_eq!(found, [0]);
        assert_eq!(
            answer,
            PlaceAnswer::Rows(vec![PlaceRow {
                title: "San Pedro de Atacama (Atacama Town)".into(),
                detail: "Antofagasta, Chile \u{b7} 22.91\u{b0} S, 68.20\u{b0} W \u{b7} 2,444 m".into(),
            }])
        );
        assert_eq!(nearby_name(&list, -22.92, -68.2).as_deref(), Some("San Pedro de Atacama, Antofagasta, Chile"));

        let none = PlaceList::default();
        assert!(matches!(search(&none, "x", &Formats::default()).0, PlaceAnswer::Unavailable(_)));
        assert!(none.wait().is_err());
    }
}
