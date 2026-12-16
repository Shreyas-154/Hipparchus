<!--
Copyright (C) 2026 Shreyas
SPDX-License-Identifier: GPL-3.0-or-later
-->

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/transparent/hipparchus-wordmark-dark.png">
    <img src="assets/brand/transparent/hipparchus-wordmark-light.png" alt="Hipparchus" width="440">
  </picture>
</p>

<p align="center">
  <b>The sky as it really is, from wherever you stand.</b><br>
  A free planetarium and sky-planning app for Windows.
</p>

<p align="center">
  <img alt="Licence: GPL-3.0-or-later" src="https://img.shields.io/badge/licence-GPL--3.0--or--later-2f4a7a">
  <img alt="Platform: Windows" src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-2f4a7a">
  <img alt="Works offline" src="https://img.shields.io/badge/works-offline-2f4a7a">
  <img alt="Status: in development" src="https://img.shields.io/badge/status-in%20development-86b6ff">
</p>

<p align="center">
  <img src="docs/images/hero.png" alt="A winter evening from Greenwich: Orion, Taurus and Gemini under a moonlit sky, with Jupiter, Saturn, the Pleiades and the Orion Nebula" width="100%">
</p>

> *I know that I am mortal by nature and ephemeral, but when I trace at my
> pleasure the windings to and fro of the heavenly bodies, I no longer touch
> earth with my feet: I stand in the presence of Zeus himself and take my
> fill of ambrosia.*
>
> Claudius Ptolemy, 2nd century AD (Greek Anthology IX.577)

Hipparchus shows the sky from any place on Earth at any moment, matching the
IAU's own reference software to a fiftieth of an arcsecond, and it is being
built to help you plan a real
night outside: what is up, how high, how bright, and what your own sky will
let you see. It runs entirely on your computer. There is no account, and it
sends nothing about you anywhere.

It is named after Hipparchus of Nicaea (about 190 to 120 BC), who made the
first known star catalogue, discovered the precession of the equinoxes, and
is credited with the scale of magnitudes that this app still uses to draw
every star.

> **Status: in development.** Everything shown here works today; there is no
> release yet. What remains before the first release, v0.1, is listed under
> [Roadmap](#roadmap).

## Contents

- [A look around](#a-look-around)
- [Features](#features)
- [Controls](#controls)
- [Roadmap](#roadmap)
- [Install](#install)
- [Build from source](#build-from-source)
- [Data pipeline](#data-pipeline)
- [How it is built](#how-it-is-built)
- [Accuracy](#accuracy)
- [Privacy](#privacy)
- [Credits](#credits)
- [Contributing, security and licence](#contributing-security-and-licence)

## A look around

<table>
  <tr>
    <td width="50%"><img src="docs/images/settings.png" alt="The settings panel open beside the sky"></td>
    <td width="50%"><img src="docs/images/deep-sky.png" alt="The Andromeda Galaxy and its neighbours drawn as chart symbols"></td>
  </tr>
  <tr>
    <td><b>Settings, beside the sky.</b> Every option has a live preview and a reset. Your profile holds your location, which Windows can find for you or you can find by name, and how dark your sky is.</td>
    <td><b>The deep sky.</b> The Andromeda Galaxy at its true size and tilt, with its companions; open clusters, nebulae and more galaxies around it. 12,000 objects, with more appearing as you zoom in.</td>
  </tr>
  <tr>
    <td><img src="docs/images/search.png" alt="The search list for 'orion': the constellation, the Orion Nebula and Orion's brightest stars, each with its height above the horizon"></td>
    <td><img src="docs/images/nameplate.png" alt="The Orion Nebula selected, with its nameplate at the bottom right"></td>
  </tr>
  <tr>
    <td><b>Find anything.</b> Type part of a name and choose: constellations, stars by name or designation, galaxies, clusters and nebulae by number or name, the Moon and planets, each with where it is now.</td>
    <td><b>What it is, and can you see it.</b> The nameplate gives the place, brightness and size, and says plainly whether your eyes, binoculars or a telescope will show it from your sky.</td>
  </tr>
  <tr>
    <td><img src="docs/images/jupiter.png" alt="Jupiter up close, with Io crossing its disc and Io's shadow on its clouds"></td>
    <td><img src="docs/images/saturn.png" alt="Saturn up close, with its rings, the Cassini Division and the rings' shadow on the globe"></td>
  </tr>
  <tr>
    <td><b>A telescope's view.</b> Jupiter on 3 December 2026: Io crossing its disc with its shadow beside it, Ganymede above, all where JPL's ephemerides put them.</td>
    <td><b>Saturn and its rings.</b> The C, B and A rings and the Cassini Division at their true radii, lit by the Sun and laying their shadow across the globe.</td>
  </tr>
  <tr>
    <td><img src="docs/images/orion-nebula.png" alt="The Orion Nebula up close: Hubble's photograph laid on the sky under the catalogue's stars, with its nameplate crediting the photo"></td>
    <td><img src="docs/images/carina-nebula.png" alt="The Carina Nebula from Paranal Observatory: a photograph laid on the sky among the catalogue's stars"></td>
  </tr>
  <tr>
    <td><b>Photographs on the sky.</b> The Orion Nebula in Hubble's mosaic, fitted to Gaia's stars to a fraction of a pixel and shown as bright as the nebula is; the nameplate credits the photo. Photo: NASA, ESA, M. Robberto (Space Telescope Science Institute/ESA) and the Hubble Space Telescope Orion Treasury Project Team (CC BY 4.0).</td>
    <td><b>Thirty of the finest.</b> The Carina Nebula from Paranal, one of thirty galaxies, clusters and nebulae photographed by ESO, NOIRLab and ESA/Hubble. Each fades in as you zoom toward it. Photo: CTIO/NOIRLab/NSF/AURA/N. Smith (University of Minnesota) (CC BY 4.0).</td>
  </tr>
  <tr>
    <td><img src="docs/images/twilight.png" alt="Dusk to the south-west, with the first stars appearing"></td>
    <td><img src="docs/images/southern-sky.png" alt="The southern sky from Paranal Observatory: the Milky Way from Sagittarius to Carina, the Magellanic Clouds and the constellation boundaries"></td>
  </tr>
  <tr>
    <td><b>A sky made of light.</b> The colours of day and twilight come from sunlight scattered by air, haze and ozone. Stars appear as the sky darkens behind each one, the brightest first.</td>
    <td><b>Anywhere on Earth.</b> The southern sky from Paranal Observatory in Chile: the Milky Way from Sagittarius through the Southern Cross to Carina, both Magellanic Clouds, and the IAU constellation boundaries.</td>
  </tr>
</table>

<p align="center">
  <img src="docs/images/tonight.png" alt="The Tonight panel beside the evening sky: sunset, dark hours and sunrise, the Moon, and the planets with when each is best" width="100%"><br>
  <sub><b>What's up tonight.</b> Press U: the night ahead from your own place, the Moon and each planet with when it rises, when it is best and what it takes to see it, then the galaxies, clusters and nebulae worth finding. Choose one and the view turns to it, at its best hour if it is not up yet.</sub>
</p>

<p align="center">
  <img src="docs/images/light-pollution.png" alt="The same moment from a dark site and from a city" width="100%"><br>
  <sub><b>Your own sky.</b> Tell Hipparchus how dark your sky is, and it adds that light pollution: the faint stars fade and the bright ones remain, as they do outside.</sub>
</p>

<p align="center">
  <img src="docs/images/red-night.png" alt="The whole window in dim red: the sky around Orion, the Tonight panel, the night timeline and the Orion Nebula's nameplate" width="100%"><br>
  <sub><b>Red night mode.</b> Press R at the telescope and everything on screen, the sky, the panels, the photographs, turns dim red by its brightness, so your eyes stay adapted to the dark. Set how bright the red is.</sub>
</p>

## Features

**An accurate sky**

- Star places within 0.02″ of the IAU's reference software: proper motion,
  parallax, the bending of starlight by the Sun, aberration and Earth
  orientation, all applied on the graphics card. Refraction for the air at
  your height, which you can turn off to see the airless sky.
- The Sun, Moon and planets from NASA JPL's DE440 ephemeris, checked against
  JPL Horizons: true sizes, phases lit from the right side, magnitudes, and
  discs flattened by refraction near the horizon.
- Zoom to a telescope's view, one arcminute across: the Moon's seas and
  craters turned with its libration, Mars's markings, Jupiter's belts with
  the Great Red Spot where it is today, and Saturn with its rings, the
  Cassini Division and the shadows of globe and rings, all turned as the
  IAU's rotation models say (checked against JPL Horizons to 0.02°).
  Jupiter and Saturn are drawn flattened, as they are.
- The major moons of Jupiter, Saturn, Uranus and Neptune from JPL's
  ephemerides: Jupiter's four moons dance around it, slip behind it, fade in
  its shadow and throw their own shadows on its clouds.
- Any date from 4713 BC to AD 9999, at any speed, forwards or backwards.

**Stars, constellations and the deep sky**

- 118,217 stars from ESA's Hipparcos mission, with their real colours and
  the IAU's star names.
- All 88 constellations, with figures drawn for Hipparchus, the official IAU
  boundaries, and the Bayer and Flamsteed designations of their stars
  ("α Ori", "61 Cyg").
- 12,162 galaxies, star clusters and nebulae from OpenNGC, including all 110
  Messier objects, drawn as chart symbols at their true size and tilt.
- **Search** at the top of the window, or press `/`: start typing any name,
  designation or catalogue number ("Betel", "alpha Orionis", "61 Cyg",
  "M31", "NGC 7000", "Orion Nebula", "Jupiter") and choose from a list that
  says what each one is and whether it is up now. The view glides there.
- Click or search anything for its nameplate: where it is, how bright, how
  far and how big, and a plain note on whether you can see it with your
  eyes, binoculars or a telescope from your sky. **Track** keeps it in the
  middle as the sky turns.
- **Tonight** (press `U`): sunset, the twilights, the dark hours and
  sunrise for your place, and the Moon's phase, rise and set. Then the Moon
  and planets, the best galaxies, clusters and nebulae, and the
  constellations overhead, each with when it rises, when it is best, and
  whether your eyes, binoculars or a telescope will show it. The Moon's
  light is taken into account. Rise and set times match NASA JPL's Horizons
  to the minute it reports.
- **The night timeline** at the foot of the sky: tonight from sunset to
  sunrise in its twilight tones, the Moon's hours, and the selected
  object's height through the night. Drag along it to move through the
  night; it snaps to rising, highest and setting. The nameplate gives the
  same three times.

**A sky that looks like yours**

- The Milky Way, from NASA's maps of 1.7 billion stars measured by Gaia: its
  star clouds and dark lanes of dust, as bright as they really are, so
  twilight, moonlight and town lights hide it as they do outdoors.
- Photographs of thirty of the finest nebulae, galaxies and clusters, from
  ESO, NOIRLab and ESA/Hubble, laid on the sky at their true place, size and
  angle, each fitted to Gaia's stars, and as bright as the object itself:
  they fade in as you zoom toward them, and the sky's own light hides them
  as it does at the eyepiece.
- Daylight, twilight and moonlight from a physical model of the atmosphere,
  so the sky hides the stars exactly as the real one does.
- Your light pollution, as a Bortle class or the faintest star you can see,
  dims the sky the way a town does.
- **Find my location**: Windows' own location service places you, usually
  within tens of metres, and the sky is shown from there. Only when you ask.
- **Find a place by name**, with no network: type a town or city in
  Settings, Profile (or click the place's name at the top left), and choose
  from 237,000 places from GeoNames ("Flagstaff", "Paris, Texas", "Bombay").
  Its coordinates, height and time zone are filled in, and the sky, the
  clock and Tonight move there.
- Local times in your time zone, with its daylight saving rules.

**An instrument you can make your own**

- **Red night mode** (press `R`, or the Red key at the top): the whole
  screen, sky, panels and photographs alike, in dim red by its brightness,
  to keep your eyes dark-adapted at the telescope. Its brightness is a
  setting; the title bar turns dark with it. Screenshots stay in colour.
- A settings panel in three tabs (Sky, Profile, App) with search, live
  preview, and a switch for everything on the sky.
- Experience levels: Beginner explains each setting and keeps readouts
  plain; Expert adds catalogue numbers and J2000 coordinates.
- Five colour themes, from Midnight (the default) to Graphite; your choice of
  clock, date, angle and unit formats.
- Everything is kept in two plain text files that you can read, edit and
  share ([docs/settings.md](docs/settings.md)).
- Screenshots of any moment from the command line, with or without the
  interface.

## Controls

| Input | Does |
|---|---|
| Drag, arrow keys | look around |
| Scroll, PgUp, PgDn | zoom |
| Click | identify a star, planet, galaxy, cluster or nebula |
| `/`, Ctrl+F | search: arrow keys to choose, Enter to go |
| Click the place's name | find another place by name |
| T | track the selected object |
| U, L | what's up tonight, the night timeline |
| Space, `[` `]`, `-` `=`, N | pause, slower and faster, a day back and forward, back to now |
| C, B, A, E, G, W, P | constellation figures, boundaries, alt-azimuth grid, equatorial grid, ground, Milky Way, photos |
| R | red night mode |
| D, Shift+R | daylight and twilight, refraction |
| M | music on or off |
| Home, Ctrl+, | starting view, settings |
| F11, F12, Esc | fullscreen, screenshot, close or let go |

## Roadmap

**v0.1, the core sky** (in progress)

- Done: accurate stars, the Sun, Moon and planets, the physical day and
  twilight sky, all 88 constellations, 12,000 deep-sky objects, settings and
  profile, finding your location, background music, search and the object
  nameplate, the surfaces of the Moon and planets, the planets' moons, the
  Milky Way, photographs of thirty nebulae and galaxies, what's up tonight
  with rise and set times, the night timeline, finding a place by name
  offline, red night mode.
- Next: running well on modest graphics cards; Gaia stars to magnitude 18,
  streamed in sky tiles; the installer and portable zip.

**v0.2, real horizon and planning**: the terrain horizon for any site; a
Tonight list with visibility windows, Moon interference and a go or no-go
call from the weather; equipment profiles with field-of-view frames; an
observing log.

**v0.3, 3D and motion**: fly through the solar system; the stars around the
Sun in 3D from Gaia distances; proper motion over thousands of years;
satellite passes.

**v0.4, tools**: telescope control (ASCOM Alpaca, INDI); mosaic planning for
NINA; comets and asteroids from fresh orbital elements.

## Install

There is no release yet. When v0.1 is out, it will be on the
[Releases page](https://github.com/Shreyas-154/Hipparchus/releases) in two
forms:

- **Installer** (`Hipparchus-<version>-windows-x64-setup.exe`), for your user
  only, with no administrator rights needed.
- **Portable zip**: unzip anywhere and run `hipparchus.exe`.

**System requirements**: Windows 10 or 11, 64-bit; a graphics card with
Vulkan or Direct3D 12 support (any recent NVIDIA, AMD or Intel, integrated
graphics included); 4 GB of memory for the base data.

Star and sky data come in packs. The base pack is inside the installer; the
others are optional downloads, each checked against its SHA-256 checksum and
signature before it is installed.

| Pack | Contents | Size |
|---|---|---|
| Base | Hipparcos, Tycho-2, Gaia to magnitude 12, names, constellations, deep sky, planets 1550 to 2650 | about 60 MB |
| Extended | Gaia to magnitude 15, about 30 million stars | about 600 MB |
| Deep | Gaia to magnitude 18, about 300 million stars | about 6 GB |
| Long time span | DE441 ephemeris, about 13,000 BC to AD 17,000 | about 3 GB |

Data packs live in `%LOCALAPPDATA%\Hipparchus\skydata` by default, or a folder
you choose. Settings live in `%APPDATA%\Hipparchus`: your profile in
`profile.toml`, everything else in `config.toml`.

## Build from source

To run Hipparchus from its code instead of the installer: install the
tools, build the sky data, then build and run the app. The steps are for
Windows; Linux and macOS differ only where noted.

**1. Install the tools**

- [Git](https://git-scm.com/downloads).
- [Rust](https://rustup.rs) through `rustup`. The exact version is pinned
  in `rust-toolchain.toml`, and `rustup` fetches it the first time you
  build.
- On Windows, the [Visual Studio Build
  Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with
  the "Desktop development with C++" workload, which Rust needs to link.
- [Python](https://www.python.org/downloads/) 3.12 or newer, for building
  the sky data. On Windows, tick "Add python.exe to PATH" in its installer.

**2. Get the code**

```
git clone https://github.com/Shreyas-154/Hipparchus.git
cd Hipparchus
```

**3. Set up Python for the data pipeline**

```
python -m venv .venv
.venv\Scripts\activate              # Linux and macOS: source .venv/bin/activate
pip install numpy pillow OpenEXR
```

The three packages are needed for the surfaces of the Moon and planets,
the planets' moons, the Milky Way and the deep-sky photographs. Without
them the pipeline still builds the stars, constellations, deep-sky
catalogue and the Sun, Moon and planets, and skips the rest; the app then
draws plain discs and no Milky Way or photos.

**4. Build the sky data**

```
python tools/pipeline/skydata.py all
```

This downloads the source catalogues into `raw/` (about 580 MB) and
writes the app's data into `skydata/` (about 190 MB). The first run can
take half an hour or more: the Mars map is read piece by piece from a
12.7 GB file, and the moons' orbits are fitted from JPL's files. Later
runs reuse what was downloaded. If a catalogue server is down, the
pipeline tries its mirrors; run the command again later if all fail.

**5. Build and run the app**

```
cargo run --release -- --data-dir skydata
```

The first build takes a few minutes. Instead of `--data-dir` you can set
`HIPPARCHUS_DATA_DIR` to the full path of the `skydata` folder, or copy the
folder next to the program (`target\release\skydata`) and run
`target\release\hipparchus.exe` directly. Without one of these, the app
looks in `%LOCALAPPDATA%\Hipparchus\skydata` and stops with "could not
load the star data". Your settings are kept in `%APPDATA%\Hipparchus`.

On Linux the app needs a Vulkan driver at run time (Mesa, or your GPU
vendor's). macOS should work through Metal but is not tested yet. Music
plays on Windows only for now.

**Checks**, as CI runs them:

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
cargo +nightly fuzz run text_files     # needs cargo-fuzz and a nightly toolchain
```

**A few command-line examples**:

```
hipparchus --lat -24.6272 --lon -70.4042 --time 2026-04-16T03:30Z --look Crux --fov 100
hipparchus --place "San Pedro de Atacama" --look "Large Magellanic Cloud" --fov 60
hipparchus --look "Orion Nebula" --fov 5 --screenshot orion.png --size 1920x1080
hipparchus --look M31 --ui --open sky --screenshot settings.png
hipparchus --help
```

## Data pipeline

The pipeline in `tools/pipeline/` turns public catalogues into the files the
app reads. It runs on the developer's machine and is never shipped. Every
download is pinned or checked, and saved with a note of its source, date and
checksum. GeoNames updates its files daily, so they are recorded rather than
pinned: the date and checksum of what was fetched go into the manifest.

```
python tools/pipeline/skydata.py fetch      # download the sources into raw/
python tools/pipeline/skydata.py build      # turn raw/ into skydata/
python tools/pipeline/skydata.py all        # both
python tools/pipeline/skydata.py maps       # only the Moon and planet maps (needs Pillow and numpy)
python tools/pipeline/skydata.py moons      # only the moons of the planets (needs numpy)
python tools/pipeline/skydata.py milkyway   # only the Milky Way's glow (needs numpy, Pillow, OpenEXR)
python tools/pipeline/skydata.py photos     # only the deep-sky photographs (needs numpy and Pillow)
python tools/pipeline/skydata.py places     # only the towns and cities for finding a place
python tools/pipeline/golden.py             # reference values for the tests (needs pyerfa)
python tools/pipeline/figure_chart.py Ori   # draw a constellation's figure (needs Pillow)
python tools/pipeline/fonts.py              # make the bundled fonts (needs fontTools)
```

The file formats are described in [docs/skydata-format.md](docs/skydata-format.md).

## How it is built

```mermaid
flowchart TB
  app[sky-app: the program]
  ui[sky-ui: interface, settings, themes]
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

Hipparchus is written in Rust and draws with wgpu. Lower parts never use
higher ones: the astronomy never depends on drawing, and drawing never
depends on the interface. Only `sky-net` may use the network. Every file the
app reads is treated as untrusted input, and its parsers are fuzzed. More in
[docs/architecture.md](docs/architecture.md), and the design system in
[DESIGN.md](DESIGN.md).

## Accuracy

Accuracy is tested, not assumed. Reference values come from ERFA (the open
version of the IAU's own SOFA software) and NASA JPL Horizons, and live in
`tests/golden/` so the tests run offline.

| What | Checked against | Agreement |
|---|---|---|
| Star places (200 cases: 8 stars, 5 observatories, 1985 to 2041) | ERFA | within 0.02″ |
| Star places with refraction, from 15° up | ERFA | within 0.15″ |
| Earth orientation, 1900 to 2100 | ERFA | within 0.03 milliarcseconds |
| Sun, Moon and planets (180 cases: 9 bodies, 4 observatories) | JPL Horizons | within 0.06″; phases within 0.01% |
| Constellation boundaries | Roman 1987's worked examples; 1,562 corners of Davenhall and Leggett 1989 | all |
| Daylight with the Sun high | the standard illuminance curve | within 10 to 20% |

The 1″ goal holds for dates with measured Earth rotation; far in the past or
future, uncertainty in Delta T limits it, and the app says so. Near the
horizon, real refraction changes with the weather by more than any model's
error.

## Privacy

Hipparchus makes no network connection unless you ask for one. It has no
account, telemetry, analytics, crash reporting or background update check.
Each request it can make is started by you and names the server it contacts:

| Action | Contacts |
|---|---|
| Download a data pack | github.com |
| Refresh satellite orbits | celestrak.org |
| Fetch a weather forecast | api.open-meteo.com |
| Refresh comet and asteroid orbits | minorplanetcenter.net, ssd.jpl.nasa.gov |
| Download terrain for a site | the Copernicus DEM host |

Your location stays on your computer. Find my location asks Windows, which
may consult Microsoft's location service; Hipparchus itself sends nothing. A
weather request carries the site's coordinates, because a forecast needs
them, and the button says so.

## Credits

Hipparchus stands on the work of many people and institutions. Every source
it uses is listed here; [THIRD_PARTY.md](THIRD_PARTY.md) gives each one's
licence and terms.

**Stars**

- The Hipparcos main catalogue: ESA 1997, *The Hipparcos and Tycho
  Catalogues*, ESA SP-1200, via CDS VizieR (I/239).
- Star names: the IAU Working Group on Star Names (WGSN), IAU Catalog of
  Star Names (CC BY 4.0).
- Bayer and Flamsteed designations: Kostjuk 2002, HD-DM-GC-HR-HIP-Bayer-
  Flamsteed Cross Index, via CDS VizieR (IV/27A).
- Star colours: B−V to temperature after Ballesteros 2012, and the black-body
  colours of Kim and others 2002.

**Constellations**

- The IAU boundaries (Delporte 1930) as digitised by Roman 1987, via CDS
  VizieR (VI/42), checked against Davenhall and Leggett 1989 (VI/49).
- Constellation names, genitives and abbreviations: the IAU.
- The figures are drawn for Hipparchus.

**The Milky Way**

- Its glow: NASA/Goddard Space Flight Center Scientific Visualization
  Studio, *Deep Star Maps 2020* (Ernie Wright), made from ESA's Gaia DR2
  (ESA/Gaia/DPAC), Tycho-2 and Hipparcos-2; smoothed and scaled to its
  surface brightness by the pipeline, after C. Leinert and others 1998.

**Galaxies, clusters and nebulae**

- OpenNGC (release v20260501), by Mattia Verga and contributors (CC BY-SA
  4.0).

**Photographs of galaxies, clusters and nebulae**

From the image archives of ESO, NSF NOIRLab and ESA/Hubble, each under the
Creative Commons Attribution 4.0 licence with the credit its archive gives
in the image file. Each was placed on the sky by its Astronomy Visualization
Metadata (AVM 1.2) under the FITS world coordinate conventions (Greisen and
Calabretta 2002; Calabretta and Greisen 2002), fitted to the stars of ESA's
Gaia DR3, and resized, cleared of its sky background, unstretched and scaled
to its object's brightness by the pipeline.

- M42, the Orion Nebula: NASA, ESA, M. Robberto (Space Telescope Science Institute/ESA) and the Hubble Space Telescope Orion Treasury Project Team ([ESA/Hubble heic0601a](https://esahubble.org/images/heic0601a/)).
- M8, the Lagoon Nebula: ESO/VPHAS+ team ([ESO eso1403a](https://www.eso.org/public/images/eso1403a/)).
- M16, the Eagle Nebula: ESO ([ESO eso0926a](https://www.eso.org/public/images/eso0926a/)).
- M17, the Omega Nebula: NOIRLab/NSF/AURA ([NOIRLab noao-02182](https://noirlab.edu/public/images/noao-02182/)).
- M20, the Trifid Nebula: Todd Boroson/NOIRLab/NSF/AURA ([NOIRLab noao-m20](https://noirlab.edu/public/images/noao-m20/)).
- NGC 3372, the Carina Nebula: CTIO/NOIRLab/NSF/AURA/N. Smith (University of Minnesota) ([NOIRLab noao0136a](https://noirlab.edu/public/images/noao0136a/)).
- M31, the Andromeda Galaxy: Bill Schoening, Vanessa Harvey/REU program/NOIRLab/NSF/AURA ([NOIRLab noao0001a](https://noirlab.edu/public/images/noao0001a/)).
- M33, the Triangulum Galaxy: ESO ([ESO eso1424a](https://www.eso.org/public/images/eso1424a/)).
- M51, the Whirlpool Galaxy: T.A.Rector and Monica Ramirez/NOIRLab/NSF/AURA ([NOIRLab noao0124a](https://noirlab.edu/public/images/noao0124a/)).
- M83, the Southern Pinwheel: ESO ([ESA/Hubble opo0929c](https://esahubble.org/images/opo0929c/)).
- M104, the Sombrero Galaxy: ESA/Hubble & NASA, K. Noll ([ESA/Hubble heic2506a](https://esahubble.org/images/heic2506a/)).
- NGC 253, the Sculptor Galaxy: T.A. Rector/University of Alaska Anchorage, T. Abbott and NOIRLab/NSF/AURA ([NOIRLab noao-ngc253](https://noirlab.edu/public/images/noao-ngc253/)).
- Omega Centauri: ESO ([ESO eso0844a](https://www.eso.org/public/images/eso0844a/)).
- 47 Tucanae: NOIRLab/NSF/AURA ([NOIRLab noao-02212](https://noirlab.edu/public/images/noao-02212/)).
- M27, the Dumbbell Nebula: REU program/NOIRLab/NSF/AURA ([NOIRLab noao-m27](https://noirlab.edu/public/images/noao-m27/)).
- M57, the Ring Nebula: Bill Schoening/NOIRLab/NSF/AURA ([NOIRLab noao-02678](https://noirlab.edu/public/images/noao-02678/)).
- NGC 7293, the Helix Nebula: ESO ([ESO eso0907a](https://www.eso.org/public/images/eso0907a/)).
- The Rosette Nebula (NGC 2237): CTIO/NOIRLab/DOE/NSF/AURA. Image Processing: T.A. Rector (University of Alaska Anchorage/NSF NOIRLab), D. de Martin & M. Zamani (NSF NOIRLab) ([NOIRLab noirlab2424a](https://noirlab.edu/public/images/noirlab2424a/)).
- The Tarantula Nebula (NGC 2070): ESO/IDA/Danish 1.5 m/R. Gendler, C. C. Thöne, C. Féron, and J.-E. Ovaldsen ([ESO tarantula](https://www.eso.org/public/images/tarantula/)).
- M45, the Pleiades: NOIRLab/NSF/AURA/T.A. Rector (University of Alaska Anchorage), R. Cool (University of Arizona) and WIYN ([NOIRLab noao-m45](https://noirlab.edu/public/images/noao-m45/)).
- NGC 7000, the North America Nebula: KPNO/NOIRLab/NSF/AURA/Adam Block ([NOIRLab noao-n7000mosblock](https://noirlab.edu/public/images/noao-n7000mosblock/)).
- M1, the Crab Nebula: Jay Gallagher (U. Wisconsin)/WIYN/NOIRLab/NSF ([NOIRLab noao-crab1](https://noirlab.edu/public/images/noao-crab1/)).
- Centaurus A (NGC 5128): ESO ([ESO eso0315a](https://www.eso.org/public/images/eso0315a/)).
- M81, Bode's Galaxy: N.A.Sharp/NOIRLab/NSF/AURA ([NOIRLab noao-m81](https://noirlab.edu/public/images/noao-m81/)).
- M82, the Cigar Galaxy: KPNO/NOIRLab/NSF/AURA/Steve Peterson/ Katy Garmany ([NOIRLab noao-m82final](https://noirlab.edu/public/images/noao-m82final/)).
- M101, the Pinwheel Galaxy: Image: European Space Agency & NASA. Acknowledgements: Project Investigators for the original Hubble data: K.D. Kuntz (GSFC), F. Bresolin (University of Hawaii), J. Trauger (JPL), J. Mould (NOAO), and Y.-H. Chu (University of Illinois, Urbana). Image processing: Davide De Martin (ESA/Hubble). CFHT image: Canada-France-Hawaii Telescope/J.-C. Cuillandre/Coelum. NOAO image: George Jacoby, Bruce Bohannan, Mark Hanna/NOAO/AURA/NSF ([ESA/Hubble heic0602a](https://esahubble.org/images/heic0602a/)).
- NGC 1300: Hillary Mathis/NOIRLab/NSF/AURA ([NOIRLab noao-ngc1300](https://noirlab.edu/public/images/noao-ngc1300/)).
- NGC 4565, the Needle Galaxy: NOIRLab/NSF/AURA ([NOIRLab noao-02286](https://noirlab.edu/public/images/noao-02286/)).
- NGC 891: KPNO/NOIRLab/NSF/AURA. Acknowledgments: PI: M.T. Patterson (New Mexico State University). Image processing: Travis Rector (University of Alaska Anchorage), Mahdi Zamani & Davide de Martin ([NOIRLab iotw2023a](https://noirlab.edu/public/images/iotw2023a/)).
- NGC 6302, the Butterfly Nebula: NASA, ESA and the Hubble SM4 ERO Team ([ESA/Hubble heic0910h](https://esahubble.org/images/heic0910h/)).

**The Sun, Moon, planets and moons**

- Positions: NASA JPL's DE440 ephemeris (Park, Folkner, Williams and Boggs
  2021).
- The moons of Jupiter, Saturn, Uranus and Neptune: NASA JPL's satellite
  ephemerides JUP365, SAT441, URA184 and NEP098, via NASA NAIF.
- Rotation, poles and shapes: the IAU Working Group on Cartographic
  Coordinates and Rotational Elements, 2015 report (Archinal and others
  2018), with the numbers of NASA NAIF's planetary constants kernel
  (pck00011); the moons' mean radii from the same report.
- Brightness: planets after Mallama and Hilton 2018; the Moon's phase law
  from *Allen's Astrophysical Quantities*; the moons' absolute magnitudes
  and the Galilean moons' phase laws as JPL Horizons gives them.
- Saturn's rings: NASA's Saturnian Rings Fact Sheet (NSSDCA).
- The Great Red Spot's longitude and drift: Sky & Telescope's model from
  JUPOS measurements.
- Without the ephemeris: E. M. Standish's Keplerian elements for the
  planets (NASA JPL).

**Surfaces**

- The Moon: NASA's Scientific Visualization Studio, CGI Moon Kit (LRO LROC
  WAC colour).
- Mars: NASA/JPL/USGS Astrogeology Science Center, Viking MDIM 2.1
  colorized global mosaic.
- Jupiter: NASA/JPL/Space Science Institute, Cassini (PIA07782).
- Saturn: Solar System Scope (INOVE), based on NASA imagery (CC BY 4.0).

**Places**

- Towns and cities, with their coordinates, heights, time zones, regions,
  countries and other names: GeoNames (geonames.org), CC BY 4.0, from its
  `cities500`, alternate names, first-order regions and country tables.

**The Earth, time and the sky**

- Earth orientation: IAU 2006/2000A precession and nutation as in the IERS
  Conventions (2010), with the IERS nutation tables 5.3a and 5.3b; leap
  seconds and Earth orientation from IERS Bulletin A; before and after
  those, ΔT from Espenak and Meeus 2006, after Morrison and Stephenson 2004.
- Astrometry: the *Explanatory Supplement to the Astronomical Almanac* and
  the IERS Conventions.
- Refraction: Edlén's formula in the form of Birch and Downs 1994, R. M.
  Green's *Spherical Astronomy*, and G. G. Bennett 1982.
- The lit sky: E. Bruneton's *Precomputed Atmospheric Scattering* (2008,
  revised 2017) and S. Hillaire 2020; the eye's limit after B. E. Schaefer
  1990; airmass after Rozenberg; dark skies by J. E. Bortle's scale (2001).
- Moonlight on the sky, for what can be seen tonight: K. Krisciunas and
  B. E. Schaefer, *A model of the brightness of moonlight* (1991). Rise and
  set by the almanac convention: 34′ of refraction at the horizon and the
  Sun's 16′ semidiameter, as in the *Explanatory Supplement to the
  Astronomical Almanac*.
- Time zones: the IANA time zone database (public domain), through jiff.
- J. Meeus, *Astronomical Algorithms*, for worked examples in the tests.

**Checked against**

- ERFA, the open version of the IAU's SOFA software, through pyerfa; and
  NASA JPL's Horizons system.
- Rise, set and twilight times: NASA JPL's Horizons, for five nights at
  Greenwich, Paranal and Longyearbyen.
- ESA's Gaia DR3 (Gaia Collaboration, Vallenari and others 2023), via CDS
  VizieR (I/355), for where each photograph lies; and the Hipparcos
  catalogue for the widest.

**Fonts, music and logo**

- Marcellus SC (Astigmatic), Archivo (Omnibus-Type) and Noto Sans (the Noto
  Project Authors), under the SIL Open Font License, from the Google Fonts
  repository.
- The background music and the logo are by Shreyas.

**Software**

- Rust crates: wgpu, winit, egui, egui-winit, jiff, toml_edit, fontdue,
  png, rodio (with lewton), windows, bytemuck, pollster, thiserror and
  anyhow. With their own dependencies, 150 crates under MIT, Apache-2.0
  and similar licences, each listed with its licence text in every release.
- The data pipeline: Python, pyerfa, NumPy, Pillow, OpenEXR and fontTools.
- Catalogue access: the VizieR service of the CDS, Strasbourg.

Planned for later steps, and credited here as each arrives: Tycho-2 and
ESA's Gaia DR3 stars, DE441 for dates beyond DE440, the Minor Planet Center
and the JPL Small-Body Database, Copernicus DEM and SRTM terrain,
VIIRS night lights, CelesTrak orbits and Open-Meteo weather.

## Contributing, security and licence

- Contributions are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md) and the
  [Code of Conduct](CODE_OF_CONDUCT.md).
- Please report security problems privately, as described in
  [SECURITY.md](SECURITY.md).
- Changes are listed in [CHANGELOG.md](CHANGELOG.md).
- Hipparchus is free software under the GNU General Public License, version 3
  or later ([LICENSE](LICENSE)). You may use it for anything, study and change
  it, and share it; shared changes stay under the same licence.

<br>

<p align="center">
  Made by Shreyas, for everyone who has ever looked up.
</p>

<p align="center">
  <sub><i>Why did the Sun never go to university? It already had a million degrees.</i></sub>
</p>
