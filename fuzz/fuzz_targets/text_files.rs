// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The star-name, constellation, boundary, designation, deep-sky,
//! Earth-orientation and place parsers must accept any text without
//! panicking, whatever boundaries parse must answer any position, and
//! whatever places parse must answer any search.

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    let _ = sky_catalog::parse_names(text);
    let _ = sky_catalog::parse_constellations(text);
    let _ = sky_catalog::parse_designations(text).values().map(|d| d.short()).count();
    if let Ok(b) = sky_catalog::parse_boundaries(text) {
        for (ra, dec) in [(0.0, -90.0), (359.9, 90.0), (f64::NAN, 0.0), (1e300, -1e300)] {
            let _ = b.at_b1875(ra, dec);
        }
        for arc in b.arcs() {
            let _ = b.arc_points(arc, 1e-5);
        }
    }
    let _ = sky_catalog::parse_earth_orientation(text);
    if let Ok(places) = sky_catalog::Places::parse(text) {
        for query in [text, "a", "a, b", "x y z"] {
            for hit in places.search(query, 8) {
                let _ = places.get(hit.index).map(|p| (p.title(60), p.title(3), p.whereabouts()));
            }
        }
        let _ = places.nearest(0.0, 0.0);
        let _ = places.nearest(-90.0, 180.0);
    }
    if let Ok(objects) = sky_catalog::parse_deepsky(text) {
        for o in &objects {
            let _ = (o.short(), o.magnitude(), o.kind.words(), o.is_called(text));
        }
    }
});
