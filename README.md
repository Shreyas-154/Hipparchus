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
  <img alt="Version 0.1.0" src="https://img.shields.io/badge/version-0.1.0-86b6ff">
</p>

<p align="center">
  <a href="https://apps.microsoft.com/detail/9P6TQB3NVT7Z"><img src="https://get.microsoft.com/images/en-us%20dark.svg" alt="Get it from Microsoft" width="200"></a><br>
  <sub>or download the installer from <a href="https://github.com/Shreyas-154/Hipparchus/releases/latest">Releases</a></sub>
</p>

<p align="center">
  <img src="docs/images/hero.png" alt="A winter evening from Greenwich: Orion, Taurus and Gemini under a moonlit sky, with Jupiter, Saturn, the Pleiades and the Orion Nebula; the night timeline and the time bar at the foot" width="100%">
</p>

> *Around 129 BC, Hipparchus mapped the sky by eye. Today, the map holds 300 million.*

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

> **Version 0.1.0**, the first release, for Windows 10 and 11.

## Contents

- [A look around](#a-look-around)
- [Features](#features)
- [Controls](#controls)
- [Install](#install)
- [Build from source](#build-from-source)
- [How it is built](#how-it-is-built)
- [Accuracy](#accuracy)
- [Privacy](#privacy)
- [Credits](#credits)
- [Contributing, security and licence](#contributing-security-and-licence)

## A look around

<table>
  <tr>
    <td width="50%"><img src="docs/images/southern-sky.png" alt="The southern sky from Paranal Observatory: the Milky Way from Sagittarius to Carina, the Magellanic Clouds and the constellation boundaries"></td>
    <td width="50%"><img src="docs/images/orion-nebula.png" alt="The Orion Nebula up close: Hubble's photograph laid on the sky under the catalogue's stars, with its nameplate crediting the photo and its height through the night on the timeline"></td>
  </tr>
  <tr>
    <td><b>Anywhere on Earth.</b> The southern sky from Paranal Observatory in Chile: the Milky Way from Sagittarius through the Southern Cross to Carina, and both Magellanic Clouds.</td>
    <td><b>Photographs on the sky.</b> The Orion Nebula in Hubble's mosaic, fitted to Gaia's stars and shown as bright as the nebula is. Photo: NASA, ESA, M. Robberto (STScI/ESA) and the Hubble Space Telescope Orion Treasury Project Team (CC BY 4.0).</td>
  </tr>
  <tr>
    <td><img src="docs/images/jupiter.png" alt="Jupiter up close, with Io crossing its disc and Io's shadow on its clouds"></td>
    <td><img src="docs/images/pluto.png" alt="Pluto up close, from New Horizons' map: the bright heart of Sputnik Planitia beside the dark Cthulhu region, with its nameplate"></td>
  </tr>
  <tr>
    <td><b>A telescope's view.</b> Jupiter on 3 December 2026: Io crossing its disc with its shadow beside it, all where JPL's ephemerides put them.</td>
    <td><b>Pluto up close.</b> A tenth of an arcsecond across from Earth, zoomed in until its New Horizons map shows, the heart of Sputnik Planitia turning into view every 6.4 days.</td>
  </tr>
</table>

<p align="center">
  <img src="docs/images/tonight.png" alt="The Tonight panel beside the evening sky: sunset, dark hours and sunrise, the Moon, and the planets with when each is best; the night timeline and the time bar below" width="100%"><br>
  <sub><b>What's up tonight.</b> Press U: the night ahead from your own place, what is worth seeing, when it is best and what it takes to see it.</sub>
</p>

## Features

- **An accurate sky.** Stars within 0.02″ of the IAU's reference software;
  the Sun, Moon, planets and Pluto from NASA JPL's DE440; any date from 4713 BC to
  AD 9999.
- **118,000 stars, 88 constellations, 12,000 galaxies, clusters and
  nebulae**, with photographs of thirty-one of the finest laid on the sky.
- **A telescope's view, and closer**: the Moon, Mercury, Mars, Jupiter,
  Saturn with its rings, and Pluto as New Horizons saw it. Drag a visited
  planet to turn it and see its far side, or set it spinning.
- **A sky made of light.** Daylight, twilight, moonlight, the Milky Way and
  your own light pollution hide the stars as the real sky does.
- **Search** for anything by name, and a nameplate that says whether your
  eyes, binoculars or a telescope will show it.
- **Tonight and the night timeline**: what to see tonight, when it rises,
  is best and sets.
- **Travel in time**: run the sky forwards or backwards, up to 8 years a
  second, or pick any date and time on a calendar.
- **Your place**: found by Windows, or by name from 237,000 towns and
  cities with no network.
- **Red night mode** to keep your eyes dark-adapted at the telescope.
- **Runs on modest computers**: smooth on the graphics built into the
  processor, and it still starts with no graphics driver.
- **Offline and private**: no account, no telemetry; settings in plain text
  files. The only connection is an update check, once a day, and only if
  you allow it.

Everything else, in full: [FEATURES.md](FEATURES.md).

## Controls

| Input | Does |
|---|---|
| Drag, arrow keys | look around; dragging a visited planet turns it |
| Scroll, PgUp, PgDn | zoom |
| Click | identify a star, planet, galaxy, cluster or nebula |
| `/`, Ctrl+F | search: arrow keys to choose, Enter to go |
| Click the place's name | find another place by name |
| T, V, S | track the selected object, visit it close up, spin a visited planet |
| U, L | what's up tonight, the night timeline |
| Space, `[` `]`, `-` `=`, N, K | pause, slower and faster, a day back and forward, back to now, the time bar |
| C, B, A, E, G, W, P | constellation figures, boundaries, alt-azimuth grid, equatorial grid, ground, Milky Way, photos |
| R | red night mode |
| D, Shift+R | daylight and twilight, refraction |
| M | music on or off |
| Home, Ctrl+, | starting view, settings |
| F3, F11, F12, Esc | frame times, fullscreen, screenshot, close or let go |
| F1, `?`, the Keys key | every shortcut, in one card |

## Install

Get it from the [**Microsoft Store**](https://apps.microsoft.com/detail/9P6TQB3NVT7Z), as Hipparchus Planetarium: the Store
installs it and keeps it up to date, with no warnings. Or download it from
the [Releases page](https://github.com/Shreyas-154/Hipparchus/releases), as
an installer (no administrator rights needed) or a portable zip. Those two
are not code-signed, so the first time you run one Windows SmartScreen may
say it does not recognise the app: choose **More info**, then **Run
anyway**. Each release lists its files' SHA-256 sums in `SHA256SUMS.txt`,
to check a download against (`Get-FileHash <file>` in PowerShell).

**Needs**: Windows 10 or 11, 64-bit, and graphics with Direct3D 12 or
Vulkan; the graphics built into the processor are enough. Settings live in `%APPDATA%\Hipparchus`.

**Star packs** (planned, with the Gaia stars). The stars will come in packs,
so you install only as many as you want:

| Pack | Stars | Size | How you get it |
|---|---|---|---|
| Base | Hipparcos, Tycho-2 and Gaia to magnitude 12, a few million | about 60 MB | inside the installer, always there |
| Extended | Gaia to magnitude 15, about 30 million | about 600 MB | optional download |
| Deep | Gaia to magnitude 18, about 300 million | about 6 GB | optional download |

The optional packs download from Settings, or from the Releases page for
computers offline. Each is checked before it is installed, and only the part
of the sky on screen is loaded, so even the Deep pack runs on modest
computers. Until then, Hipparchus draws the 118,000 Hipparcos stars.

## Build from source

You need [Git](https://git-scm.com/downloads), [Rust](https://rustup.rs)
(the version is pinned in `rust-toolchain.toml`), the [Visual Studio Build
Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with
"Desktop development with C++" on Windows, and
[Python](https://www.python.org/downloads/) 3.12 or newer.

```
git clone https://github.com/Shreyas-154/Hipparchus.git
cd Hipparchus
python -m venv .venv
.venv\Scripts\activate                     # Linux and macOS: source .venv/bin/activate
pip install numpy pillow OpenEXR
python tools/pipeline/skydata.py all        # the sky data: about 580 MB to download
cargo run --release -- --data-dir skydata
```

The first data build takes half an hour or more; later runs reuse what was
downloaded. Without the Python packages it still builds the stars,
catalogues and planets, but no surface maps, moons, Milky Way or photos.
On Linux the app needs a Vulkan driver. The data pipeline is described in
[docs/architecture.md](docs/architecture.md) and the checks to run before
a change in [CONTRIBUTING.md](CONTRIBUTING.md).

## How it is built

```mermaid
flowchart TB
  app["sky-app: window, input, command line"]
  ui["sky-ui: panels, settings, search, Tonight, timeline, time bar"]
  render["sky-render: the GPU sky, stars, planets, photos, labels, red night mode"]
  plan["sky-plan: the night ahead, rise and set, what to see"]
  ephem["sky-ephem: Sun, Moon, planets and moons from JPL"]
  catalog["sky-catalog: data formats, validation, search, places"]
  core["sky-core: time, Earth orientation, astrometry, refraction, light"]
  data[("sky data, built by tools/pipeline")]
  app --> ui & render & plan
  render --> catalog & ephem
  plan --> catalog & ephem
  ui & catalog & ephem --> core
  data -.-> catalog & ephem
```

Hipparchus is written in Rust and draws with wgpu. Lower parts never use
higher ones: the astronomy never depends on drawing, and drawing never
depends on the interface. Every file the app reads is treated as untrusted
input, and its parsers are fuzzed. More in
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
| Rise, set and twilight times (5 nights, 3 sites) | JPL Horizons | to the minute Horizons gives |
| Constellation boundaries | Roman 1987's worked examples; 1,562 corners of Davenhall and Leggett 1989 | all |
| Daylight with the Sun high | the standard illuminance curve | within 10 to 20% |

The 1″ goal holds for dates with measured Earth rotation; far in the past or
future, uncertainty in Delta T limits it, and the app says so. Near the
horizon, real refraction changes with the weather by more than any model's
error.

## Privacy

Hipparchus has no account, telemetry, analytics or crash reporting, and
finding a place by name works offline. Its one network connection is the
update check, which is off until you turn it on (in the first-run setup,
or Settings, Interface): once a day at start it asks github.com which
version is newest and which star packs are ready, sending only the version
you have, with no cookies and nothing cached. It downloads and installs
nothing. Find my location asks Windows, which may consult Microsoft's
location service; Hipparchus itself sends nothing. The copy from the
Microsoft Store has no update check: the Store keeps it up to date. Any
download added later will be started by you and name the server it
contacts. The full policy is in [PRIVACY.md](PRIVACY.md).

## Credits

Hipparchus stands on the work of many people and institutions. The main
sources are below; [CREDITS.md](CREDITS.md) names every one, with
its licence, including each photograph and every published method used.

- **Stars**: ESA's Hipparcos catalogue (ESA SP-1200, CC BY-NC 3.0 IGO),
  via CDS VizieR; star names from the IAU Working Group on Star Names
  (CC BY 4.0).
- **Constellations**: the IAU boundaries as digitised by Roman 1987; the
  figures are drawn for Hipparchus.
- **Galaxies, clusters and nebulae**: OpenNGC, by Mattia Verga and
  contributors (CC BY-SA 4.0).
- **Photographs**: thirty-one images from ESO, NSF NOIRLab and ESA/Hubble
  (CC BY 4.0), placed on the sky with ESA's Gaia DR3.
- **The Sun, Moon, planets and moons**: NASA JPL's DE440 and satellite
  ephemerides; rotation models of the IAU (Archinal and others 2018).
- **Surfaces**: NASA's Scientific Visualization Studio (the Moon), NASA/JPL/
  USGS (Mars), NASA/JPL/Space Science Institute (Jupiter) and Solar System
  Scope (Saturn, CC BY 4.0).
- **The Milky Way**: NASA/Goddard Scientific Visualization Studio, *Deep
  Star Maps 2020*, made from ESA's Gaia data.
- **Places**: GeoNames (CC BY 4.0).
- **The Earth and time**: the IERS; checked against ERFA (the IAU's SOFA)
  and NASA JPL's Horizons.
- **Fonts**: Marcellus SC, Archivo and Noto Sans (SIL Open Font License).
- **The engraving of Hipparchus** in the About panel: 19th century, artist
  unknown, public domain.
- The background music and the logo are by Shreyas.

## Contributing, security and licence

- Contributions are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md) and the
  [Code of Conduct](CODE_OF_CONDUCT.md).
- Please report security problems privately, as described in
  [SECURITY.md](SECURITY.md).
- Changes are listed in [CHANGELOG.md](CHANGELOG.md).
- Hipparchus is free software under the GNU General Public License, version 3
  or later ([LICENSE](LICENSE)). You may use it for anything, study and change
  it, and share it; shared changes stay under the same licence.
- The Hipparchus name, logo and icon are reserved, not under the GPL: a
  changed version needs a name and icon of its own. See
  [CREDITS.md](CREDITS.md#logo).

<br>

<p align="center">
  For everyone who has ever looked up.
</p>

<p align="center">
  <sub><i>Why did the Sun never go to university? It already had a million degrees.</i></sub>
</p>
