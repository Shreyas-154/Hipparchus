<!--
Copyright (C) 2026 Shreyas
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Changelog

Notable changes to Hipparchus. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions
follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added
- The 88 constellations with figures made for Hipparchus
  (`data/constellations.tsv`): written as Bayer and Flamsteed designations,
  turned into HIP numbers by the pipeline, which refuses any star outside
  its constellation (but for Alpheratz in Pegasus and Elnath in Auriga)
  and any two lines that cross (but for the Southern Cross). A chart tool
  draws each one for checking by eye.
- The IAU constellation boundaries, as dim dashed lines (the B key, the
  `boundaries` setting, `--show boundaries`), from Roman's table at the
  equinox of 1875 and drawn within 2″ of the true arcs. The same table
  names the constellation of any position: a star's or planet's readout
  says which it is in. Checked with Roman's worked examples and against
  every corner of Davenhall and Leggett's boundary file.
- Bayer and Flamsteed designations (Kostjuk's cross-index): readouts show
  "α Ori" or "61 Cyg", and search takes "alf Ori", "α Ori", "alpha
  Orionis" or "58 Ori". Constellations are found by name, genitive or
  abbreviation, with or without accents.
- The day and twilight sky: single and multiple scattering by air
  molecules, aerosols and ozone (Bruneton's atmosphere, Hillaire's
  multiple-scattering approximation), lit by the Sun and the Moon,
  computed as tables on the CPU and as a sky-view table on the GPU each
  frame. The eye's adaptation sets the exposure; the ground is lit by sun
  and sky; the Sun and Moon are reddened near the horizon and the day
  Moon is pale.
- Stars and planets fade as the sky brightens behind each one (Schaefer's
  relation between sky brightness and naked-eye limiting magnitude), and
  their labels with them. The D key, the `atmosphere` setting and
  `--show no-atmosphere` turn the lit sky off.
- Checked against the standard illuminance curve: 103,000 lux with the
  Sun at 60° (table 95,000), 36,000 at 20° (30,000); deep twilight comes
  out bright (7.8 lux at −6° against 3; 0.031 at −12° against 0.008).
- The Sun, Moon and planets from JPL's DE440 ephemeris, read directly from
  JPL's SPK file by a new reader written from NAIF's specification and
  fuzzed. Light time, light bending, aberration and refraction applied;
  discs at true size with phases lit from the Sun's direction, flattened
  by refraction near the horizon; magnitudes from Mallama and Hilton
  (2018); labels, clicking, `--look Moon` and a readout of distance,
  phase, magnitude and size.
- Checked against JPL Horizons for nine bodies from four observatories on
  five dates: positions within 0.06″, phases within 0.01%, magnitudes
  within 0.02 (Mars 0.05).
- The Earth's position and velocity now come from DE440 where it covers
  the date (stars then agree with ERFA within 0.0003″), and from mean
  elements elsewhere.
- Apparent places: annual parallax, the bending of starlight by the Sun,
  and relativistic aberration from the Earth's orbit and rotation, on the
  GPU and the CPU alike. Agrees with ERFA (`atco13`) within 0.02″ for
  eight stars from five observatories on five dates, 1985 to 2041.
- Atmospheric refraction for the observer's height: the A tan z + B tan³ z
  series with Edlén refractivity above 15°, Bennett's formula near the
  horizon, blended between. Within 0.15″ of ERFA from 15° up. Settings
  `refraction` and `elevation`, the R key, `--elev` and
  `--show no-refraction`.
- The star readout gives the apparent right ascension and declination of
  date to the arcsecond, and the altitude and azimuth as seen.
- Exact Earth orientation: IERS leap seconds, UT1 and polar motion from
  Bulletin A, the full IAU 2000A nutation series (IERS Conventions 2010),
  frame bias and apparent sidereal time. Agrees with ERFA within
  0.03 milliarcseconds from 1900 to 2100.
- Time scales UTC, TAI, TT, UT1 and TDB, with a Delta T model (Espenak and
  Meeus) for dates outside the IERS record, joined smoothly to it.
- The title bar notes when Earth's rotation comes from the model.
- Star renderer on the GPU (wgpu): 118,217 Hipparcos stars with colours
  from B−V, sizes by brightness, atmospheric extinction near the horizon.
- Core astronomy: Julian dates and calendars, IAU 2006 sidereal time and
  precession, proper motion, observer frames; tested against Meeus.
- Alt-azimuth and equatorial grids, ground, horizon, compass points.
- IAU star names with collision-free label placement.
- Star selection, time controls, and PNG rendering from the command line
  (`--screenshot`, `--look`, `--time`, `--lat`, `--lon`).
- `--reset-ui` to put the settings file back to its defaults.
- Data pipeline for Hipparcos and the IAU star names, with checksums and
  source notes for every download.
- DESIGN.md: the design system, three themes, customisation rules.
- Workspace split into sky-core, sky-ephem, sky-catalog, sky-render,
  sky-ui, sky-plan, sky-net and sky-app.
- CI (formatting, clippy, tests, cargo deny, cargo audit, fuzzing),
  release workflow, Dependabot, installer script.
- Hardened star file parser: size limits before reading, overflow-safe
  length checks, rejection of impossible values; fuzz targets.

### Fixed
- Screenshots freeze the clock, so the camera is aimed and the sky drawn
  for the same instant however long the GPU takes to start.
- Clicking no longer selects a star hidden below the ground.

### Removed
- Constellation figures taken from Stellarium; Hipparchus will ship its
  own figures.
