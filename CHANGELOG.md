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

### Removed
- Constellation figures taken from Stellarium; Hipparchus will ship its
  own figures.
