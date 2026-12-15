// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rise, set and twilight times against JPL Horizons (tests/golden/
//! rise_set.tsv): five nights from Greenwich, Paranal and Longyearbyen,
//! with the polar night, the midnight Sun and a summer night that never
//! gets astronomically dark among them.

use sky_core::time::EarthOrientation;
use sky_core::{Body, Observer};
use sky_ephem::Spk;
use sky_plan::{HORIZON_REFRACTION, Night, NightKind, STEP, SUNRISE_ALTITUDE, Timeline, Twilight};

const GOLDEN: &str = include_str!("../../../tests/golden/rise_set.tsv");
const EXCERPT: &[u8] = include_bytes!("../../../tests/golden/de440_excerpt.bsp");

/// Horizons stamps a rise or set with the end of the minute it falls in:
/// ours must fall in that minute, give or take 3 seconds for the
/// refraction and semidiameter each side assumes.
const MINUTE_BEFORE: (f64, f64) = (-63.0 / 86_400.0, 3.0 / 86_400.0);
/// Twilight times come from the same airless elevation on both sides.
const TWILIGHT_TOLERANCE_DAYS: f64 = 5.0 / 86_400.0;

struct Row {
    site: String,
    latitude: f64,
    longitude: f64,
    now: f64,
    body: String,
    event: String,
    jd: f64,
}

/// The golden rows; None if one cannot be read.
fn rows() -> Option<Vec<Row>> {
    GOLDEN
        .lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with("site\t") && !l.is_empty())
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            Some(Row {
                site: f.first()?.to_string(),
                latitude: f.get(1)?.parse().ok()?,
                longitude: f.get(2)?.parse().ok()?,
                now: f.get(3)?.parse().ok()?,
                body: f.get(4)?.to_string(),
                event: f.get(5)?.to_string(),
                jd: f.get(6)?.parse().ok()?,
            })
        })
        .collect()
}

fn body(name: &str) -> Option<Body> {
    Body::IN_THE_SKY.into_iter().find(|b| b.name() == name)
}

#[test]
fn rise_set_and_twilight_match_horizons() {
    let spk = Spk::parse(EXCERPT).unwrap();
    let eop = EarthOrientation::default();
    let rows = rows().unwrap();
    let mut nights: Vec<(String, f64, f64, f64)> =
        rows.iter().map(|r| (r.site.clone(), r.latitude, r.longitude, r.now)).collect();
    nights.dedup_by(|a, b| a.0 == b.0 && a.3 == b.3);
    assert_eq!(nights.len(), 5);
    let mut checked = 0;
    for (site, lat, lon, now) in nights {
        let observer = Observer::from_degrees(lat, lon);
        let timeline = Timeline::new(&observer, &eop, Some(&spk), now - 1.0, now + 1.6, STEP);
        let these: Vec<&Row> = rows.iter().filter(|r| r.site == site && r.now == now).collect();

        // Every rise and set Horizons finds, and no others, away from the
        // span's ends.
        for name in ["Sun", "Moon", "Venus", "Jupiter"] {
            let track = timeline.body(&spk, body(name).unwrap()).unwrap();
            let level = match name {
                "Sun" => SUNRISE_ALTITUDE,
                "Moon" => -(HORIZON_REFRACTION + track.views[track.views.len() / 2].angular_radius),
                _ => -HORIZON_REFRACTION,
            };
            let inside = |t: f64| t > timeline.start + 0.05 && t < timeline.end() - 0.05;
            let ours: Vec<(f64, bool)> = track.curve.crossings(level).into_iter().filter(|(t, _)| inside(*t)).collect();
            let theirs: Vec<(f64, bool)> = these
                .iter()
                .filter(|r| r.body == name && (r.event == "rise" || r.event == "set") && inside(r.jd))
                .map(|r| (r.jd, r.event == "rise"))
                .collect();
            assert_eq!(ours.len(), theirs.len(), "{site} {now} {name}: {ours:?} against {theirs:?}");
            for ((t, rising), (e, r)) in ours.iter().zip(&theirs) {
                assert_eq!(rising, r, "{site} {name}");
                let off = t - e;
                assert!(
                    (MINUTE_BEFORE.0..=MINUTE_BEFORE.1).contains(&off),
                    "{site} {now} {name} {}: {:.1} s from Horizons",
                    if *rising { "rise" } else { "set" },
                    off * 86_400.0
                );
                checked += 1;
            }
        }

        // The night and its twilights.
        let sun = timeline.body(&spk, Body::Sun).unwrap();
        let night = Night::find(&sun.curve, now);
        let expected_kind = match (site.as_str(), now < 2_461_300.0) {
            ("Longyearbyen", true) => NightKind::SunUp,
            ("Longyearbyen", false) => NightKind::SunDown,
            _ => NightKind::Night,
        };
        assert_eq!(night.kind, expected_kind, "{site} {now}");
        for t in Twilight::ALL {
            let name = format!("{t:?}").to_lowercase();
            let dusk = these.iter().find(|r| r.event == format!("{name}-dusk") && r.jd > night.start - 0.01);
            let dawn = these.iter().find(|r| r.event == format!("{name}-dawn") && r.jd > night.start - 0.01);
            match (night.twilight(t), dusk, dawn) {
                (Some((from, to)), Some(dusk), Some(dawn)) if night.kind == NightKind::Night => {
                    assert!((from - dusk.jd).abs() < TWILIGHT_TOLERANCE_DAYS, "{site} {name} dusk");
                    assert!((to - dawn.jd).abs() < TWILIGHT_TOLERANCE_DAYS, "{site} {name} dawn");
                    checked += 2;
                }
                (None, None, _) if night.kind == NightKind::Night => {}
                (_, _, _) if night.kind != NightKind::Night => {}
                other => panic!("{site} {now} {name}: {:?}", other.0),
            }
        }
        if site == "Greenwich" && now < 2_461_300.0 {
            // Midsummer at Greenwich: never darker than nautical twilight.
            assert_eq!(night.darkness().unwrap().0, Twilight::Nautical);
        }
    }
    assert!(checked > 70, "{checked} times checked");
}
