<!--
Copyright (C) 2026 Shreyas
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Microsoft Store listing

The text of the Store page, field by field, as Partner Center asks for it.
Keep it in step with FEATURES.md, and in the plain words of DESIGN.md
section 9: no marketing lines, no exclamation marks.

## Product name

Hipparchus Planetarium (the name reserved in Partner Center, which the
package's manifest repeats; the app calls itself Hipparchus)

## Short description

A planetarium for Windows: the sky as it really is, from wherever you stand,
at any moment from 4713 BC to AD 9999. Free, with no account, adverts or
tracking.

## Description

Hipparchus shows the sky from any place on Earth at any moment, and helps you
plan a real night outside: what is up, how high, how bright, and what your
own sky will let you see.

The sky is worked out, not drawn from pictures. Star positions match the
International Astronomical Union's reference software to a fiftieth of an
arcsecond, and the Sun, Moon and planets come from NASA JPL's DE440
ephemeris from 1850 to 2150, and from their orbits, more roughly, beyond. Daylight, twilight, moonlight, the Milky Way and light pollution
come from a physical model of the air, so the sky hides the stars as the
real one does.

It shows 118,000 stars in their own colours, the 88 constellations with
their boundaries, and 12,000 galaxies, clusters and nebulae, thirty-one of
them with photographs from ESO, NSF NOIRLab and ESA/Hubble placed on the
sky by their own stars. Zoom in on the Moon, Mars, Jupiter and Saturn to see their surfaces,
Saturn's rings and the moons of the giant planets, each where it really is.

Tonight lists what is worth seeing from your place and when, and what it
takes to see it: the eye, binoculars or a telescope. The night timeline
shows the twilights and the Moon's hours at a glance, and the time bar runs
the sky forwards or backwards, up to eight years a second, or jumps to any
date on its calendar.

Find your place through Windows' location service, or by name from 237,000
towns and cities, with no connection needed. Red night mode turns the whole
screen, mouse pointer included, dim red to keep your eyes adapted to the
dark at the telescope.

Hipparchus runs entirely on your computer. There is no account, no
advertising and no tracking, and it makes no connection of its own. It is
free software under the GNU General Public License, version 3 or later, and
About credits every source of its data.

It is named after Hipparchus of Nicaea, who made the first known star
catalogue around 129 BC and is credited with the scale of magnitudes this
app still uses to draw every star.

## Product features

1. Star positions within 0.02″ of the IAU's reference software
2. The Sun, Moon and planets from NASA JPL's DE440 (1850 to 2150), and from their orbits for any date from 4713 BC to AD 9999
3. 118,000 stars, 88 constellations and 12,000 galaxies, clusters and nebulae
4. Photographs of 31 nebulae, galaxies and clusters, placed on the sky
5. The surfaces of the Moon, Mars, Jupiter and Saturn, Saturn's rings and the giant planets' moons
6. Daylight, twilight, moonlight, the Milky Way and light pollution from a model of the air
7. Tonight: what to see from your place, when, and with what
8. A night timeline and a time bar to run the sky forwards or back
9. Find your place by Windows' location service or by name, offline
10. Red night mode for the telescope
11. Search for any star, planet or deep-sky object by name or catalogue number
12. Runs smoothly on built-in graphics; no account, no adverts, no tracking

## Search terms

planetarium, astronomy, night sky, star map, stargazing, telescope, constellations

## What's new in this version

The first release.

## Copyright and trademark information

Copyright (C) 2026 Shreyas. Free software under the GNU General Public
License, version 3 or later. Data and images are credited, with their
licences, in the app's About panel.

## Other fields

- Category: Education.
- Price: free, with no purchases and no adverts (the star data are licensed
  for non-commercial use).
- Privacy policy: https://hipparchus.app/privacy (PRIVACY.md, as the website
  shows it).
- Website: https://hipparchus.app. Support contact: hello@hipparchus.app
  (forwarded by Cloudflare Email Routing), and the project's GitHub page.
- Screenshots: at least 1366 × 768. Those in `docs/images/` qualify (hero,
  southern-sky, orion-nebula, jupiter, saturn, tonight, red-night); more can
  be rendered with `hipparchus --screenshot <file> --ui --size 1920x1080`.
- System requirements: Windows 10, version 1809, or later; 64-bit; graphics
  with DirectX 12 or Vulkan (it falls back to drawing in software).
