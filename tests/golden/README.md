<!--
Copyright (C) 2026 Shreyas
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Golden reference values

Reference positions used by the accuracy tests. They are generated once by
the pipeline, committed here, and read by the tests offline.

- **Planets, Moon, Sun**: JPL Horizons, apparent topocentric right
  ascension and declination, azimuth and elevation without refraction,
  distance, phase, magnitude and angular size for a fixed set of dates
  and sites, with an excerpt of DE440 holding just the records those
  dates need.
- **Stars**: ERFA through pyerfa, observed and apparent places of stars
  chosen to cover the sky, high proper motion, large parallax and a close
  pass by the Sun, from observatories at every latitude.

Each file records its source, the date it was generated and the
tolerance the tests apply.

| File | From | Checked by |
|---|---|---|
| `earth_orientation.tsv` | ERFA: precession-nutation, sidereal time, polar motion for ten dates, 1900 to 2100 | `sky-core` (`earth::tests::matches_erfa`), within 1 mas |
| `leap_seconds.tsv` | ERFA: TAI − UTC on thirteen dates | `sky-catalog`, against the IERS table in the built data |
| `observed_places.tsv` | ERFA (`atco13`; `apco13` with `atciq`): where eight stars are seen from five observatories on five dates, without air and through it, and their apparent places of date | `sky-core` (`tests/apparent_places.rs`), within 0.05″, and 0.25″ refracted from 15° up |
| `earth_orbit.tsv` | ERFA (`epv00`): the Earth's position and velocity, 1600 to 2400 | `sky-core` (`tests/apparent_places.rs`), within 2 × 10⁻⁴ AU and 35 m/s |
| `sun_moon_planets.tsv` | JPL Horizons: nine bodies from four observatories on five dates, 1987 to 2026 | `sky-ephem` (`tests/horizons.rs`): positions within 0.1″ after the 53 mas equinox offset, distances, phases, sizes and magnitudes |
| `orientation.tsv` | JPL Horizons: the sub-observer and sub-solar points and north-pole position angle of the Moon and seven planets, from two observatories on five dates (IAU 2015 rotation models) | `sky-ephem` (`tests/horizons.rs`): within 0.02° (Mercury's 0.01° libration is left out), pole angles within 0.005° |
| `moons.tsv` | JPL Horizons: the 18 major moons of Jupiter, Saturn, Uranus and Neptune, and those planets' centres, from two observatories on five dates: apparent place, magnitude, separation from the planet and visibility (eclipsed, in front, behind) | `sky-ephem` (`tests/horizons.rs`): places within 0.1″ as for the planets, separations from the planet within 0.002″, magnitudes within 0.005, and every eclipse, transit and occultation |
| `moons_excerpt.bin` | `tools/pipeline/moons.py`: the moons' refitted records for a few days around each test date, in the app's `moons.bin` format | the `sky-ephem` tests |
| `boundaries.tsv` | `tools/pipeline/skydata.py build`: the IAU boundaries from Roman 1987 (CDS VI/42), as zones and the arcs between constellations, equinox B1875 | `sky-catalog` (`constellations::tests::golden_boundaries`): Roman's eight worked examples, and every arc separates the two constellations it names |
| `rise_set.tsv` | JPL Horizons: rise and set of the Sun, Moon, Venus and Jupiter on the refracted sea-level horizon (the minute each falls in), and the ends of the three twilights from the Sun's airless elevation, for five nights at Greenwich, Paranal and Longyearbyen (the polar night and the midnight Sun among them) | `sky-plan` (`tests/horizons.rs`): every rise and set within the minute Horizons gives, twilights within 5 s, and the kind of night |
| `de440_excerpt.bsp` | DE440: the 122 Chebyshev records around the test dates, as a valid SPK file | the `sky-ephem` tests, and the seed for fuzzing the SPK reader |

Regenerate with:

```
pip install pyerfa
python tools/pipeline/golden.py
```

`boundaries.tsv` is the pipeline's own output: after
`python tools/pipeline/skydata.py all`, copy `skydata/boundaries.tsv` here.
