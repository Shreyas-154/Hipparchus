// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The star-name, constellation, boundary, designation, deep-sky and
//! Earth-orientation parsers must accept any text without panicking, and
//! whatever boundaries parse must answer any position.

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
    if let Ok(objects) = sky_catalog::parse_deepsky(text) {
        for o in &objects {
            let _ = (o.short(), o.magnitude(), o.kind.words(), o.is_called(text));
        }
    }
});
