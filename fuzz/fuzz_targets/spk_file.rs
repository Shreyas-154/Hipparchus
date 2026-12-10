// Copyright (C) 2026 Shreyas 
// SPDX-License-Identifier: GPL-3.0-or-later

//! Any bytes given to the ephemeris (SPK) reader must give an ephemeris or
//! an error, never a panic or an out-of-bounds read, and whatever parses
//! must answer queries at any date without panicking.

#![no_main]

use libfuzzer_sys::fuzz_target;
use sky_core::{Body, Ephemeris};

fuzz_target!(|data: &[u8]| {
    if let Ok(spk) = sky_ephem::Spk::parse(data) {
        let (start, end) = spk.coverage();
        for jd in [start, end, (start + end) / 2.0, 2_451_545.0, f64::NAN, f64::INFINITY, -1e300] {
            for body in [Body::Earth].into_iter().chain(Body::IN_THE_SKY) {
                let _ = spk.barycentric(body, jd);
            }
        }
    }
});
