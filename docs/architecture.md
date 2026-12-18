<!--
Copyright (C) 2026 Shreyas
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Architecture

How Hipparchus is put together, and the rules that keep it that way.

## Parts

| Crate | Job | May use | Status |
|---|---|---|---|
| `sky-core` | time scales and calendars, Earth orientation, apparent places, refraction, scattering of light by the air, constellation boundaries, coordinate frames, vector maths, star colours | nothing | part built |
| `sky-ephem` | Sun, Moon and planets from JPL DE440 (SPK reader, sizes, magnitudes, phases), their rotation (IAU 2015) and shapes, Saturn's rings; small bodies later | sky-core | part built |
| `sky-catalog` | star, constellation, deep-sky and place file formats, tiles, validation; the search index over every name, and the place search | sky-core | part built |
| `sky-render` | GPU drawing: the lit sky, stars, the Sun, Moon and planets with their surface maps and Saturn's rings, constellation figures and boundaries, grids, ground, labels, deep-sky photographs and the glows of objects without one; red night mode, which maps the finished frame to red; later 3D | sky-core, sky-catalog, sky-ephem | part built |
| `sky-ui` | interface: the settings and profile (declared once; files, panel and docs made from them), formats and time zones, the Alidade theme, widgets, top strip with the search box, site and object nameplates, the Tonight and About panels, the night timeline, the time bar and its calendar, the red night mode key (sky-render draws the red) | sky-core | part built |
| `sky-plan` | the night ahead (sunset, twilights, dark hours, sunrise), rise, set and best times, what is worth seeing tonight with the Moon's light; later horizon, weather scoring, equipment, log | sky-core, sky-ephem, sky-catalog | part built |
| `sky-net` | the opt-in update check (Windows' own HTTP client), and later downloads with verification | nothing in the workspace | update check built |
| `sky-app` | the `hipparchus` program: window, input, the egui painter, saving settings, finding the location through Windows or by a place's name, command line | everything | part built |

Rules:

1. Lower parts never use higher ones. The maths never depends on drawing;
   drawing never depends on the interface; the app composes them.
2. Only `sky-net` may open a network connection, and only when the user
   asks or has allowed it (the update check). Nothing else links an HTTP
   client, and `sky-net` links none of its own: it uses Windows'. Finding the location asks
   Windows' location service, which may consult Microsoft's; Hipparchus
   opens no connection for it, and asks only when the user does.
3. `sky-render` receives a `Scene` each frame (data, observer frame,
   camera, toggles, selection). It never reads app state directly.
4. Library crates return typed errors (`thiserror`); only `sky-app` uses
   `anyhow`. No `unwrap` or `expect` outside tests (clippy enforces it).
5. Every file the app reads is untrusted input and is validated in
   `sky-catalog` (or the crate that owns its format).

## Data flow

```
public catalogues --(tools/pipeline, developer machine)--> data packs
data packs --(installer, or sky-net on request, checksum and signature)--> data folder
data folder --(sky-catalog, validated)--> sky-render, sky-plan
```

The pipeline downloads raw catalogues into `raw/`, checks row counts and
values, converts positions to J2000.0 unit vectors with proper motion,
and writes versioned binary files (format in `skydata-format.md`):
the stars, the constellations and boundaries, designations, deep-sky
objects from OpenNGC (and six dwarf galaxies it lacks), Earth orientation and the ephemeris. From
v0.1 it also tiles stars by HEALPix cell and magnitude slice so the
renderer can load only what is on screen.

## Data pipeline

`tools/pipeline/` runs on the developer's machine and is never shipped.
Every download is pinned or checked, and saved with a note of its source,
date and checksum. GeoNames updates its files daily, so they are recorded
rather than pinned: the date and checksum of what was fetched go into the
manifest.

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
python tools/pipeline/icon.py               # draw the program's icon (needs Pillow)
```

A full build downloads about 580 MB into `raw/` and writes about 190 MB
into `skydata/`. The app finds the data through `--data-dir`,
`HIPPARCHUS_DATA_DIR`, a `skydata` folder beside the program, or
`%LOCALAPPDATA%\Hipparchus\skydata`.

## One frame

1. The clock gives a Julian date: real time, or 1, 2, 4 or 8 seconds,
   minutes, hours, days or years each second, forwards or backwards, or
   paused, as the time bar and its keys set it.
2. `sky-core` builds a `SkyFrame`: the time scales, the Earth's
   orientation (precession, nutation, sidereal time, polar motion) as one
   rotation from the ICRS to the observer's horizon, the observer's
   position and velocity for parallax and aberration (the Earth's orbit
   from DE440), and the refraction for the air at the observer's height.
   `sky-ephem` then places the Sun, Moon and planets: light time, light
   bending, aberration, size, phase and magnitude. The renderer works out
   the light of the sky on the CPU: the eye's adaptation and the light on
   the ground, from the scattering model (recomputed only when the Sun or
   Moon moves).
3. The interface runs (egui), so what the user changes in it shows in
   this frame. The app builds a `Scene` from the settings in effect,
   including the observer's light pollution and eyes from the profile;
   `sky-render` turns it into uniforms.
4. Passes: the sky-view table (the sky's luminance in every direction,
   from the precomputed transmittance and multiple-scattering tables),
   then sky background, constellation figures, stars (one instanced
   draw; proper motion, parallax, light bending, aberration, refraction,
   horizon cut, extinction, the limit set by the sky behind each star,
   and brightness on the GPU), the discs of the
   Sun, Moon and planets (each pixel unrefracted and shaded by the Sun's
   direction, so phases and the flattening near the horizon are exact),
   overlay (grids,
   ground, horizon, selection, per pixel), labels (placed on the CPU with
   collision culling), then the interface: egui's triangles, drawn by the
   app's own painter into a view of the frame without the sRGB curve, so
   it blends as egui expects. The CPU's `Projector` runs the same steps as the
   shaders, so labels, the selection ring and clicks land on the stars.
   Stars are drawn only as far as the view's magnitude limit: the buffer
   is sorted brightest first, so that is a prefix of it, and the star
   shader would show none of the rest anyway.
   Below High quality the sky is drawn into a smaller texture and
   stretched to the window (`Rescale`); the labels are then drawn over it
   at full resolution, then the interface. In red night mode all of this
   goes into a texture of its own, mapped to red on its way to the screen.
5. Present. At real-time speed with no input, the app redraws twice a
   second.

## Files at run time

| What | Where (Windows) |
|---|---|
| program | `%LOCALAPPDATA%\Programs\Hipparchus` (installer) or the unzipped folder |
| settings (`config.toml`), profile (`profile.toml`), later themes and log | `%APPDATA%\Hipparchus` |
| data packs | `%LOCALAPPDATA%\Hipparchus\skydata`, or `skydata` beside the program, or a folder the user picks |

Environment variables `HIPPARCHUS_DATA_DIR`, `HIPPARCHUS_CONFIG_DIR` and
`HIPPARCHUS_RAW_DIR` override these, which is handy during development.

## Repository layout

```
crates/            the Rust workspace (above)
tools/pipeline/    Python data pipeline, never shipped
assets/brand/      logo and wordmark
assets/fonts/      the interface's fonts and their licences
docs/              this file, data formats
tests/golden/      reference values for accuracy tests
fuzz/              cargo-fuzz targets for every parser
packaging/windows/ installer script and notes
.github/           CI, release and Dependabot configuration
```

Shaders live inside `crates/sky-render/src/shaders/` rather than a
top-level folder, so the renderer crate is self-contained and its
`include_str!` paths stay local.
