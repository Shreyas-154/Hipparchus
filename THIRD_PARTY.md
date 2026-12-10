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
| png | 0.18.1 | MIT OR Apache-2.0 | writes screenshots |
| serde | 1.0.229 | MIT OR Apache-2.0 | settings files |
| toml | 1.2.3 | MIT OR Apache-2.0 | settings files |
| thiserror | 2.0.21 | MIT OR Apache-2.0 | error types in library crates |
| anyhow | 1.0.105 | MIT OR Apache-2.0 | error reporting in the app |

With their own dependencies, the Windows build uses 123 third-party crates.
Every one is under MIT, Apache-2.0, Zlib, BSD-2-Clause, ISC, 0BSD,
Unicode-3.0 or a choice that includes one of these. The full list with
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
eye) use Pillow (MIT-CMU).
DuckDB (MIT), Polars (MIT) and PyArrow (Apache-2.0) are added with the
Gaia tiling step.

## Fonts

Bundled from v0.1 in `assets/fonts/`, each with its licence file:

| Font | Designer | Licence | Used by |
|---|---|---|---|
| Marcellus SC | Astigmatic | SIL Open Font License 1.1 | Alidade theme |
| Archivo | Omnibus-Type | SIL Open Font License 1.1 | Alidade theme |
| Alegreya, Alegreya Sans, Alegreya Sans SC | Huerta Tipográfica | SIL Open Font License 1.1 | Plate theme |
| B612, B612 Mono | Airbus, Intactile DESIGN | SIL Open Font License 1.1 | Console theme |

The current development build reads Segoe UI from Windows for labels; it
is not redistributed.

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
| OpenNGC | Mattia Verga | CC BY-SA 4.0 | planned |
| DE440 (`de440s.bsp`, 1849 to 2150) | NASA Jet Propulsion Laboratory; Park, Folkner, Williams and Boggs 2021 | US government work, public | in use |
| DE441 (13,200 BC to AD 17,191) | NASA Jet Propulsion Laboratory | US government work, public | planned |
| IERS leap seconds and Earth orientation (Bulletin A) | IERS | free use | in use |
| IAU 2000A nutation series, IERS Conventions (2010) tables 5.3a and 5.3b | IERS | free use; compiled into `sky-core` as a generated table | in use |
| Keplerian elements for approximate positions of the major planets, table 1 (the Earth-Moon barycentre) | E. M. Standish, NASA JPL Solar System Dynamics | published constants, cited in `sky-core` | in use, when no ephemeris covers the date |
| GeoNames | geonames.org | CC BY 4.0 | planned |
| IANA time zone database | IANA | public domain | planned |
| Copernicus DEM | European Union, ESA | free with attribution | planned |
| SRTM | NASA | public | planned |
| VIIRS night lights | Earth Observation Group, Colorado School of Mines | CC BY 4.0 | planned |
| Milky Way panorama | NASA Scientific Visualization Studio | NASA media terms, checked per image | planned |
| Planet and Moon maps | NASA, USGS | public domain, checked per map | planned |
| Minor Planet Center orbits | IAU Minor Planet Center | free use with credit | planned |
| JPL Small-Body Database | NASA JPL | public | planned |

Fetched by the app only when the user asks, and not redistributed:

| Data | Source | Terms |
|---|---|---|
| Weather forecasts | Open-Meteo | data CC BY 4.0; free API for non-commercial use |
| Satellite orbits (TLE) | CelesTrak | free public data |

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
