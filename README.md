<!--
Copyright (C) 2026 Shreyas
SPDX-License-Identifier: GPL-3.0-or-later
-->

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/transparent/hipparchus-wordmark-dark.png">
    <img src="assets/brand/transparent/hipparchus-wordmark-light.png" alt="Hipparchus" width="420">
  </picture>
</p>

A planetarium and sky-planning app for Windows. It shows the sky as it is
from any place on Earth at any time, and it is built to plan real
observing nights: what is up tonight, above your actual horizon, with the
Moon and the weather taken into account. It works fully offline and sends
nothing about you anywhere.

Author: Shreyas. Licence: GPL-3.0-or-later.

> **Status: in development, no release yet.** The star renderer, the core
> astronomy and the data pipeline work today. The first release, v0.1, is
> listed under [Features and roadmap](#features-and-roadmap).

## Contents

- [Why another planetarium](#why-another-planetarium)
- [Screenshots](#screenshots)
- [Features and roadmap](#features-and-roadmap)
- [Install](#install)
- [First run and data packs](#first-run-and-data-packs)
- [Build from source](#build-from-source)
- [Data pipeline](#data-pipeline)
- [Architecture](#architecture)
- [Accuracy and validation](#accuracy-and-validation)
- [Privacy](#privacy)
- [Data sources and credits](#data-sources-and-credits)
- [Contributing, security, licence](#contributing-security-licence)

## Why another planetarium

Stellarium, SkySafari, Starry Night, KStars and Celestia are good at
showing the sky. Hipparchus is built around a different job: planning
and enjoying a real night out. In practice that means:

- **Fully local.** No account, no telemetry, no analytics, no crash
  reports sent anywhere. The only network requests are ones you start:
  downloading a data pack, refreshing satellite orbits, fetching a
  weather forecast. Each names the server it contacts.
- **Your real horizon.** The horizon is computed from terrain data for
  your site, so rise and set times and visibility are for where you
  actually stand (v0.2).
- **Tonight, ranked.** A list of what is worth observing tonight, with
  visibility windows, Moon interference, light pollution and a go or
  no-go call from the weather forecast (v0.2).
- **Accuracy as a requirement.** Star and planet positions are tested
  against JPL Horizons and the IAU's reference software, with a limit of
  1 arcsecond (v0.1).
- **Deep, fast star data.** About 300 million Gaia stars, streamed by sky
  area and brightness so the view stays smooth.
- **An instrument, not a dashboard.** A designed interface (see
  [DESIGN.md](DESIGN.md)) with three themes and deep customisation.
- **Original data.** Constellation figures are made for Hipparchus; every
  dataset is used under a licence that allows it.

The name honours Hipparchus of Nicaea, who made the first known star
catalogue, introduced the magnitude scale the app uses to draw every
star, and discovered precession.

## Screenshots

<!-- Screenshots are added with the first release. -->
_Screenshot: the evening sky with Orion rising (placeholder)._

_Screenshot: the Tonight planner (placeholder, v0.2)._

_Animation: time-lapse of a night, sunset to sunrise (placeholder)._

## Features and roadmap

**Working today**
- 118,217 Hipparcos stars with real colours, sizes by brightness, and
  atmospheric dimming near the horizon.
- A physical sky: sunlight and moonlight scattered by air, haze and
  ozone, so the day is blue, sunsets red, twilight fades through every
  stage and a moonlit night turns faintly blue. Stars appear as the sky
  darkens behind each one, the brightest first; by day only the Sun,
  Moon and sky remain (D turns the daylight off).
- The Sun, Moon and planets from JPL's DE440 ephemeris: true sizes,
  phases lit from the right side, magnitudes, and discs flattened by
  refraction near the horizon. Click one for its distance, phase and size.
- Where stars really appear: annual parallax, the bending of starlight by
  the Sun, aberration from the Earth's orbit and spin, and refraction by
  the air for the observer's height (R turns it off). Within 0.02″ of
  ERFA.
- Correct sky for any date, time and place: proper motion, precession
  (IAU 2006), sidereal time. Dates from 4713 BC to AD 9999.
- Alt-azimuth and equatorial grids, ground and horizon, compass points.
- The 88 constellations: figures made for Hipparchus (C), the IAU
  boundaries (B), and names. A star's readout gives its Bayer or
  Flamsteed designation and the constellation it is in, and so does a
  planet's; search takes designations (`--look "alf Ori"`, `"61 Cyg"`).
- IAU star names with automatic label placement.
- Click to identify a star; real-time, faster, reverse or paused time.
- 12,000 galaxies, star clusters and nebulae from OpenNGC, drawn as
  chart symbols at their true size and tilt (galaxies as ellipses,
  clusters as circles, nebulae as rectangles), more appearing as you
  zoom in. All 110 Messier objects; click one for what it is, its size
  and brightness; search for "M31", "NGC 7000" or "Orion Nebula".
- Find my location: Windows' own location service places the computer
  (GPS, or nearby Wi-Fi, usually within tens of metres) and the sky is
  shown from there. Only when you ask; offered once on the first start.
- Settings in the app (Ctrl+, or the Settings key), in three tabs:
  **Sky**, with a switch for everything drawn (stars, planets, the Sun
  and Moon, names, figures, boundaries, grids, ground, daylight,
  refraction); **Profile**, with your location and time zone, your sky's
  Bortle class or the faintest star you can see (which adds your light
  pollution and hides what you would not see), your experience level
  (Beginner names fewer stars and explains each setting, Expert adds
  catalogue numbers and J2000 places) and formats; and **App**, with
  music, volume and colours. Search, live preview and a reset for each.
  All kept in two plain files, described in
  [docs/settings.md](docs/settings.md).
- The interface's own typefaces (Marcellus SC, Archivo), five colour
  themes (Midnight by default, Night, Aurora, Graphite, Alidade), a top
  strip and a site nameplate with the local date and time.
- Rendering to PNG from the command line, with or without the interface.

**v0.1, core sky** (in progress)
- Gaia DR3 stars to magnitude 18, streamed in sky tiles.
- The Milky Way.
- The rest of the interface: search, object panel, night timeline, the
  Plate and Console themes, red night mode.
- Location detection and offline place search.
- Windows installer and portable zip.

**v0.2, real horizon and planning**: terrain horizon for any site;
Tonight list with visibility windows, Moon interference, Bortle
estimate and weather go or no-go; equipment profiles with field-of-view
frames; observing log.

**v0.3, 3D and motion**: fly through the solar system; the 3D stellar
neighbourhood from Gaia distances; proper-motion time-lapse over
thousands of years; satellite passes, ISS and Starlink trains.

**v0.4, tools**: telescope control (ASCOM Alpaca, INDI); mosaic planning
and export for NINA; comets and asteroids from fresh orbital elements.

## Install

There is no release yet. When v0.1 is out, it will be on the
[Releases page](https://github.com/Shreyas-154/Hipparchus/releases) in
two forms:

- **Installer** (`Hipparchus-<version>-windows-x64-setup.exe`). Installs
  for your user only and needs no administrator rights.
- **Portable zip.** Unzip anywhere and run `hipparchus.exe`.

Windows may show a SmartScreen notice for a new program. Releases are to
be code-signed through the SignPath Foundation, which removes the
warning once the project is accepted.

**System requirements**: Windows 10 or 11, 64-bit; a graphics card with
Vulkan or Direct3D 12 support (any recent NVIDIA, AMD or Intel,
integrated graphics included, with the lower quality preset); 4 GB of
memory for the base data; disk space for any extra data packs.

## First run and data packs

On first start Hipparchus opens on the sky above you, using Windows'
location service if you allow it, or a place you type in. On the first
start Hipparchus offers to find where you are; you can also press Find
my location under Settings, Profile, or type your coordinates there.

Star and sky data come in packs:

| Pack | Contents | Approx. size | How you get it |
|---|---|---|---|
| Base | Hipparcos, Tycho-2, Gaia to magnitude 12, names, figures, planets 1550 to 2650 | 60 MB | inside the installer |
| Extended | Gaia to magnitude 15, about 30 million stars | 600 MB | optional download |
| Deep | Gaia to magnitude 18, about 300 million stars | 6 GB | optional download |
| Long time span | DE441 ephemeris, about 13,000 BC to AD 17,000 | 3 GB | optional download |

Packs are stored in `%LOCALAPPDATA%\Hipparchus\skydata` by default; you
can choose another folder or drive. Every pack is checked against its
SHA-256 checksum and signature before it is installed. Settings are in
`%APPDATA%\Hipparchus`: your profile in `profile.toml`, everything else in
`config.toml` (see [docs/settings.md](docs/settings.md)).

## Build from source

You need Rust (the version is pinned in `rust-toolchain.toml`; `rustup`
installs it automatically) and Python 3.12 or newer for the data.

**Windows**

```
git clone https://github.com/Shreyas-154/Hipparchus.git
cd Hipparchus
python tools\pipeline\skydata.py all
cargo run --release
```

You also need the Microsoft C++ build tools: install Visual Studio Build
Tools with the "Desktop development with C++" workload.

**Linux**

```
git clone https://github.com/Shreyas-154/Hipparchus.git
cd Hipparchus
python3 tools/pipeline/skydata.py all
cargo run --release
```

A Vulkan driver is needed (Mesa or your GPU vendor's).

**macOS**

The same commands work; wgpu uses Metal. macOS is not tested yet.

**Checks**

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
cargo audit
cargo +nightly fuzz run star_file      # needs cargo-fuzz and a nightly toolchain
```

**Useful command-line options**

```
hipparchus --lat -24.6272 --lon -70.4042 --time 2026-12-09T03:00Z --look Betelgeuse --fov 70
hipparchus --look Alcyone --fov 3 --screenshot pleiades.png --size 1920x1080
hipparchus --help
```

## Data pipeline

The pipeline in `tools/pipeline/` turns public catalogues into the files
the app reads. It runs on the developer's machine and is never shipped.

```
python tools/pipeline/skydata.py fetch   # download sources into raw/
python tools/pipeline/skydata.py build   # raw/ to skydata/
python tools/pipeline/skydata.py all     # both
python tools/pipeline/skydata.py nutation   # regenerate sky-core's nutation series
python tools/pipeline/golden.py             # reference values for the tests (needs pyerfa)
python tools/pipeline/figure_chart.py Ori   # chart a constellation's figure (needs Pillow)
```

Folders come from `HIPPARCHUS_RAW_DIR` and `HIPPARCHUS_DATA_DIR`, or
default to `raw/` and `skydata/` at the top of the repository. Every
download is saved with a note of its source, date and SHA-256 checksum.
The file formats are described in
[docs/skydata-format.md](docs/skydata-format.md).

**Regenerating the Gaia tiles** (being built for v0.1): the pipeline
will query the ESA Gaia Archive in ADQL, in chunks by sky area, for
`source_id, ra, dec, pmra, pmdec, parallax, parallax_error,
phot_g_mean_mag, bp_rp, ruwe, radial_velocity` down to G = 18, then
split the stars into HEALPix cells and magnitude slices with DuckDB and
Polars, and write versioned, checksummed tiles. Large queries need a
free ESA Cosmos account; the app itself never needs an account.

## Architecture

```mermaid
flowchart TB
  app[sky-app: the program]
  ui[sky-ui: interface, themes]
  render[sky-render: GPU drawing]
  plan[sky-plan: tonight, weather, horizon]
  net[sky-net: opt-in downloads]
  ephem[sky-ephem: Sun, Moon, planets]
  catalog[sky-catalog: data formats, validation]
  core[sky-core: astronomy maths, time, frames]
  app --> ui & render & plan & net
  render --> catalog
  plan --> ephem & catalog
  ui --> core
  ephem --> core
  catalog --> core
```

Lower parts never use higher ones: the maths never depends on drawing,
and drawing never depends on the interface. Only `sky-net` may use the
network. More in [docs/architecture.md](docs/architecture.md).

## Accuracy and validation

- Planet and Moon positions are compared with JPL Horizons, and star
  positions with ERFA (the open version of the IAU's SOFA software), for
  many dates and places. The reference values live in `tests/golden/`,
  and the tests fail well before any position is off by 1 arcsecond.
- Refraction is compared with ERFA from 15° altitude up. Nearer the
  horizon Hipparchus uses Bennett's formula, good to about 0.1′ for
  standard air; real refraction there changes with the weather by more.
- The 1″ promise covers dates with measured Earth rotation data; far in
  the past or future, uncertainty in Delta T limits accuracy, and the app
  says so.
- Today star positions (proper motion, parallax, light bending,
  aberration and Earth orientation together) agree with ERFA within
  0.02″ in 200 cases: eight stars, five observatories from the Arctic to
  the South Pole, five dates from 1985 to 2041. With refraction, within
  0.15″ from 15° up. Earth orientation alone agrees within
  0.03 milliarcseconds.
- The Sun, Moon and planets agree with JPL Horizons in 180 cases (nine
  bodies, four observatories, five dates from 1987 to 2026): declination
  within 0.02″, right ascension within 0.06″ once Horizons' stated 53 mas
  equinox offset is removed, distances to the millimetre (to a few
  hundred km for the giant planets, whose moons Horizons includes),
  phases within 0.01%, magnitudes within 0.02 (0.05 for Mars).
- The sky's brightness follows a physical model (Bruneton's atmosphere,
  Hillaire's multiple scattering): within 10 to 20% of the standard
  daylight illuminance with the Sun high, and brighter than the tables in
  deep twilight (2.5 times at −6°, nearly 4 at −12°), so the faintest
  stars come out perhaps half a magnitude late at dusk.
- Constellation boundaries are the IAU's (Delporte 1930), from Roman's
  table at the equinox of 1875. Positions are precessed there with the
  same IAU 2006 model as everything else, so a star and the boundary
  beside it never disagree. Roman's eight worked examples and all 1,562
  corners of Davenhall and Leggett's independent boundary file check the
  table.
- Azimuth and altitude follow the IAU convention (ERFA): measured from
  the ground's own north. Horizons measures azimuth from the Earth's
  instantaneous pole instead; the two differ by up to the polar motion
  divided by the cosine of the latitude, 2″ at 78° north.

## Privacy

Hipparchus makes no network connection unless you ask for one. It has no
account, telemetry, analytics, crash reporting or background update
check. The network requests it can make, each started by you:

| Action | Contacts | Without it |
|---|---|---|
| Download a data pack | github.com | the base pack works on its own |
| Refresh satellite orbits | celestrak.org | the last orbits, with their age shown |
| Fetch a weather forecast | api.open-meteo.com | planning without weather |
| Refresh comet and asteroid orbits | minorplanetcenter.net, ssd.jpl.nasa.gov | the last elements |
| Download terrain for a site | the Copernicus DEM host | a flat horizon |

Your location stays on your computer. A weather request carries the
site's coordinates because a forecast needs them, and the button says so.

## Data sources and credits

- **Stars**: ESA Hipparcos (ESA 1997, SP-1200), Tycho-2, ESA Gaia DR3
  (ESA/Gaia/DPAC); star names from the IAU Working Group on Star Names
  (CC BY 4.0).
- **Constellations**: the IAU boundaries from Roman 1987 (CDS VI/42),
  checked against Davenhall and Leggett 1989 (CDS VI/49); Bayer and
  Flamsteed designations from Kostjuk 2002 (CDS IV/27A); figures made for
  Hipparchus.
- **Deep sky**: OpenNGC by Mattia Verga and contributors (CC BY-SA 4.0;
  the derived `deepsky.tsv` is under the same licence).
- **Solar system**: JPL DE440 and DE441; Minor Planet Center and JPL
  Small-Body Database; NASA and USGS maps.
- **Earth**: IERS Earth orientation data; GeoNames (CC BY 4.0);
  Copernicus DEM and SRTM terrain; VIIRS night lights (CC BY 4.0).
- **Live**: Open-Meteo forecasts (CC BY 4.0); CelesTrak satellite orbits.
- **Fonts**: Marcellus SC, Archivo and Noto Sans (bundled), Alegreya and
  B612 (later themes); all under the SIL Open Font License.

Every dependency and dataset, with its licence, is listed in
[THIRD_PARTY.md](THIRD_PARTY.md). Built data packs carry the credits and
terms of their sources.

## Contributing, security, licence

- Contributions are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md) and
  the [Code of Conduct](CODE_OF_CONDUCT.md).
- Report security problems privately as described in
  [SECURITY.md](SECURITY.md).
- Changes are listed in [CHANGELOG.md](CHANGELOG.md).
- Hipparchus is free software under the GNU General Public License,
  version 3 or later. See [LICENSE](LICENSE).

Hipparchus is made by Shreyas.
