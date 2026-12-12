<!--
Copyright (C) 2026 Shreyas
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Third-party software, data and fonts

Hipparchus is licensed under GPL-3.0-or-later. Everything below is used
under a licence compatible with that. `cargo deny check licenses` enforces
the list of allowed licences for Rust crates (see `deny.toml`) on every
change.

## Rust crates

Direct dependencies:

| Crate | Version | Licence | Why |
|---|---|---|---|
| wgpu | 31.0.1 | MIT OR Apache-2.0 | GPU access on Vulkan, Direct3D 12 and Metal |
| winit | 0.30.13 | Apache-2.0 | windows, input and the event loop |
| pollster | 1.0.3 | MIT OR Apache-2.0 | waits on wgpu's async setup calls |
| bytemuck | 1.25.2 | Zlib OR Apache-2.0 OR MIT | safe casts of GPU structs to bytes |
| fontdue | 0.9.5 | MIT OR Apache-2.0 OR Zlib | rasterises label glyphs |
| png | 0.18.1 | MIT OR Apache-2.0 | writes screenshots, reads the logo |
| egui | 0.38.0 | MIT OR Apache-2.0 | the interface's widgets and layout (no bundled fonts) |
| egui-winit | 0.38.0 | MIT OR Apache-2.0 | keyboard, mouse, clipboard and text input into egui |
| jiff | 1.1.1 | Unlicense OR MIT | time zones and their daylight-saving rules |
| windows | 0.62.2 | MIT OR Apache-2.0 | Windows' location service, for Find my location (Windows builds only) |
| rodio | 0.23.0 | MIT OR Apache-2.0 | plays the background music, with the lewton Ogg Vorbis decoder (Windows builds only for now) |
| toml_edit | 0.25.21 | MIT OR Apache-2.0 | reads and writes the settings files, keeping comments |
| thiserror | 2.0.21 | MIT OR Apache-2.0 | error types in library crates |
| anyhow | 1.0.105 | MIT OR Apache-2.0 | error reporting in the app |

With their own dependencies, the Windows build uses 150 third-party
crates. Every one is under MIT, Apache-2.0, Zlib, BSD-2-Clause,
BSD-3-Clause, ISC, 0BSD, Unicode-3.0 or BSL-1.0 (clipboard-win and
error-code, for copy and paste on Windows), or a choice that includes one
of these. egui's own wgpu painter is not used: the app draws egui's output
itself, so its wgpu version is never held back. The full list with
licence texts is generated for each release with `cargo about` and shipped
in the installer.

Fuzzing only (not shipped): libfuzzer-sys (MIT OR Apache-2.0 OR NCSA).

## Python (data pipeline, not shipped)

The pipeline uses the Python standard library (PSF licence). The
reference values for the accuracy tests are generated with pyerfa
(BSD-3-Clause, the Python interface to ERFA) and NumPy (BSD-3-Clause),
and fetched from JPL Horizons (NASA JPL, public) for the Sun, Moon and
planets. `tests/golden/de440_excerpt.bsp` holds a few records of DE440 so
the tests run offline. The figure charts
(`tools/pipeline/figure_chart.py`, for checking constellation figures by
eye) use Pillow (MIT-CMU). `tools/pipeline/fonts.py`, which makes the
bundled font files, uses fontTools (MIT). The surface maps
(`tools/pipeline/maps.py`) use Pillow and NumPy; the moons
(`tools/pipeline/moons.py`) use NumPy; the Milky Way
(`tools/pipeline/milkyway.py`) uses NumPy, Pillow and OpenEXR (BSD-3-Clause). The catalogues are fetched through
the VizieR service of the CDS, Strasbourg.
DuckDB (MIT), Polars (MIT) and PyArrow (Apache-2.0) are added with the
Gaia tiling step.

## Fonts

In `assets/fonts/`, each with its licence file (`OFL-*.txt`), made from
the Google Fonts repository by `tools/pipeline/fonts.py`, which checks
each source file against a pinned SHA-256:

| Font | Designer | Licence | Used by | File |
|---|---|---|---|---|
| Marcellus SC | Astigmatic | SIL Open Font License 1.1, Reserved Font Name "Marcellus" | Alidade: nameplates, titles | unmodified |
| Archivo | Omnibus-Type | SIL Open Font License 1.1 | Alidade: keys, labels, numbers, text, names on the sky | fixed cuts of the variable font at 80% and 100% width, regular weight; the 80% cut has tabular figures by default |
| Noto Sans | the Noto Project Authors | SIL Open Font License 1.1 | Greek letters and superscript digits in designations | an 80% width cut holding only those |

The modified cuts are renamed ("Archivo80 Hipparchus" and so on) and stay
under the OFL. Marcellus reserves its name, so it is never modified.

For the later themes: Alegreya, Alegreya Sans and Alegreya Sans SC
(Huerta Tipográfica) for Plate, and B612 and B612 Mono (Airbus, Intactile
DESIGN) for Console, all under the SIL Open Font License 1.1.

## Data

Downloaded and converted by the pipeline; not stored in this repository,
except `tests/golden/boundaries.tsv`, the pipeline's boundary file kept
for the tests. Built data packs carry these credits in their
`manifest.json`.

| Data | Source | Licence or terms | Status |
|---|---|---|---|
| Hipparcos main catalogue | ESA 1997, ESA SP-1200, via CDS VizieR (I/239) | free use with credit | in use |
| IAU Catalog of Star Names | IAU Working Group on Star Names | CC BY 4.0 | in use |
| Tycho-2 | Høg and others 2000, via CDS VizieR (I/259) | free use with credit | planned |
| Gaia DR3 | ESA/Gaia/DPAC | credit required; licence to be confirmed before packs ship | planned |
| IAU constellation boundaries (Delporte 1930) | Roman 1987, via CDS VizieR (VI/42); checked against Davenhall and Leggett 1989 (VI/49) | free use with credit | in use |
| Bayer and Flamsteed designations | Kostjuk 2002, HD-DM-GC-HR-HIP-Bayer-Flamsteed Cross Index, via CDS VizieR (IV/27A) | free use with credit | in use |
| OpenNGC (release v20260501) | Mattia Verga and contributors, github.com/mattiaverga/OpenNGC | CC BY-SA 4.0; the derived `deepsky.tsv` is under the same licence and carries the credit | in use |
| DE440 (`de440s.bsp`, 1849 to 2150) | NASA Jet Propulsion Laboratory; Park, Folkner, Williams and Boggs 2021 | US government work, public | in use |
| DE441 (13,200 BC to AD 17,191) | NASA Jet Propulsion Laboratory | US government work, public | planned |
| IERS leap seconds and Earth orientation (Bulletin A) | IERS | free use | in use |
| IAU 2000A nutation series, IERS Conventions (2010) tables 5.3a and 5.3b | IERS | free use; compiled into `sky-core` as a generated table | in use |
| Keplerian elements for approximate positions of the major planets, table 1 (the Earth-Moon barycentre) | E. M. Standish, NASA JPL Solar System Dynamics | published constants, cited in `sky-core` | in use, when no ephemeris covers the date |
| GeoNames | geonames.org | CC BY 4.0 | planned |
| IANA time zone database | IANA, through jiff (bundled as jiff-tzdb on Windows; the system's copy elsewhere) | public domain | in use |
| Copernicus DEM | European Union, ESA | free with attribution | planned |
| SRTM | NASA | public | planned |
| VIIRS night lights | Earth Observation Group, Colorado School of Mines | CC BY 4.0 | planned |
| Milky Way glow (`milkyway.png`, from `milkyway_2020_4k.exr`) | NASA/Goddard Space Flight Center Scientific Visualization Studio, Deep Star Maps 2020 (Ernie Wright), made from Gaia DR2 (ESA/Gaia/DPAC), Tycho-2 and Hipparcos-2; changed by the pipeline: smoothed by one pixel and scaled to a surface brightness | NASA work, public domain; the Gaia DR2 data it is made from are under ESA's terms (credit ESA/Gaia/DPAC; licence to be confirmed with the Gaia packs) | in use |
| Moon map (`maps/moon.png`, from `lroc_color_poles_4k.tif`) | NASA's Scientific Visualization Studio, CGI Moon Kit; LRO LROC WAC colour | public domain (NASA); credit NASA's Scientific Visualization Studio | in use |
| Mars map (`maps/mars.png`) | NASA/JPL/USGS Astrogeology Science Center: Viking MDIM 2.1 colorized global mosaic, sampled by the pipeline | public domain | in use |
| Jupiter map (`maps/jupiter.png`) | NASA/JPL/Space Science Institute: Cassini, PIA07782 (December 2000) | public domain (NASA) | in use |
| Saturn map (`maps/saturn.png`) | Solar System Scope (INOVE), based on NASA imagery, solarsystemscope.com/textures | CC BY 4.0 | in use |
| Saturn's rings (radii, gaps, optical depths, albedos) | NASA's Saturnian Rings Fact Sheet (NSSDCA) | published facts, compiled into `sky-ephem` | in use |
| Rotation of the Sun, Moon and planets (IAU 2015) | IAU WGCCRE, Archinal and others 2018, as NASA NAIF gives them in `pck00011.tpc` | published constants, compiled into `sky-ephem` | in use |
| Moons of Jupiter, Saturn, Uranus and Neptune (`moons.bin`) | NASA JPL satellite ephemerides JUP365, SAT441, URA184, NEP098 (Jacobson and others), via NASA NAIF; refitted to within 5 km by the pipeline | US government work, public | in use |
| Moon sizes and brightness | IAU WGCCRE mean radii (Archinal and others 2018); absolute magnitudes V(1,0) and the Galilean moons' phase laws as JPL Horizons gives them | published facts, compiled into `sky-core` | in use |
| Great Red Spot longitude and drift | Sky & Telescope's transit model from JUPOS measurements | a published fact, compiled into `sky-ephem` | in use |
| Minor Planet Center orbits | IAU Minor Planet Center | free use with credit | planned |
| JPL Small-Body Database | NASA JPL | public | planned |

Fetched by the app only when the user asks, and not redistributed:

| Data | Source | Terms |
|---|---|---|
| Weather forecasts | Open-Meteo | data CC BY 4.0; free API for non-commercial use |
| Satellite orbits (TLE) | CelesTrak | free public data |

## Published methods

Formulas and models the code follows, each cited where it is used:

| Method | Source | Used in |
|---|---|---|
| Earth orientation (IAU 2006/2000A), astrometry | IERS Conventions (2010); *Explanatory Supplement to the Astronomical Almanac* | `sky-core` (`earth`, `astrometry`), checked against ERFA |
| ΔT outside the IERS data | Espenak and Meeus 2006, after Morrison and Stephenson 2004 | `sky-core::time` |
| Refraction | Edlén's formula in the form of Birch and Downs 1994; R. M. Green, *Spherical Astronomy*; G. G. Bennett, Journal of Navigation 1982 | `sky-core::refraction` |
| Sky light | E. Bruneton, *Precomputed Atmospheric Scattering* (2008, revised 2017); S. Hillaire, *A Scalable and Production Ready Sky and Atmosphere Rendering Technique* (2020) | `sky-core::scattering`, `air.wgsl` |
| The eye's limit against the sky | B. E. Schaefer 1990 | `sky-core::scattering` |
| Airmass near the horizon | Rozenberg | `stars.wgsl` |
| Dark skies | J. E. Bortle's dark-sky scale (Sky & Telescope, 2001) | `sky-core::sky_quality` |
| The Milky Way's surface brightness | C. Leinert and others, *The 1997 reference of diffuse night sky brightness*, A&AS 127, 1 (1998) | `tools/pipeline/milkyway.py` |
| Star colours | Ballesteros 2012 (B−V to temperature); Kim and others 2002 (black-body colours) | `sky-core::color` |
| Planet magnitudes | A. Mallama and J. L. Hilton 2018 | `sky-ephem::physical` |
| The Moon's phase law | *Allen's Astrophysical Quantities* | `sky-ephem::physical` |
| Worked examples for tests | J. Meeus, *Astronomical Algorithms* | tests |

## Constellation figures

Hipparchus ships its own constellation figures, made for this project and
licensed like the code: `data/constellations.tsv`, drawn by the rules in
[docs/constellations.md](docs/constellations.md). The constellation names,
genitives and abbreviations are the IAU's. No figures, textures or
sky-culture data from Stellarium or any other project are used.

## Logo

The Hipparchus logo and wordmark in `assets/brand/` are by Shreyas.
Terms for reusing the logo outside the project are to be set by the
author.

## Music

The background music, `assets/audio/hipparchus-ambient-loop.ogg` (a
64-second loop, Ogg Vorbis), was made by Shreyas for Hipparchus and is
built into the program. Terms for reusing it outside the project are to
be set by the author.
