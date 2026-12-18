<!--
Copyright (C) 2026 Shreyas
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Settings reference

Every setting Hipparchus has, as kept in its two files in the settings
folder (`%APPDATA%\Hipparchus` on Windows, `~/.config/hipparchus` on
Linux, `~/Library/Application Support/Hipparchus` on macOS, or
`HIPPARCHUS_CONFIG_DIR`). Each can also be changed in the app, under
Settings. This page is generated from the declarations in
`crates/sky-ui/src/settings.rs`; a test fails if it falls out of date.

- `profile.toml` is your profile: who you are, where you observe from,
  your sky and eyes, and how numbers are written. It stays on your
  computer, and is kept apart so that `config.toml` can be shared
  without your name, place or age.
- `config.toml` is what the sky shows and how the interface behaves.

A file can leave out any setting; the default is used. A value that
cannot be used is reported when Hipparchus starts and replaced by its
default, and the file is copied to `.toml.bak` before it is next
written. `hipparchus --reset-ui` puts `config.toml` back to its
defaults and leaves the profile alone.

## profile.toml

### [home] Location

| Setting | Default | Values | What it does |
|---|---|---|---|
| `name` Place | `"Royal Observatory, Greenwich"` | text, up to 60 characters | What to call this place on the site nameplate. |
| `latitude` Latitude | `51.4769` | -90 to 90 degrees | Degrees, north positive. Four decimals place you to about 10 m. |
| `longitude` Longitude | `-0.0005` | -180 to 180 degrees | Degrees, east positive. |
| `elevation` Height above sea level | `46` | -450 to 8850 metres | Sets the air pressure used for refraction and the depth of air above you. Metres in the file. |
| `time_zone` Time zone | `"system"` | `"system"`, or a time zone such as `"Europe/London"` | Local times are shown in this zone, with its daylight-saving rules. System follows this computer's own setting. |
| `find_at_start` Find my location at start | `false` | `true` or `false` | Each time Hipparchus starts, ask Windows where this computer is and show the sky from there. Windows uses GPS if the computer has it, else nearby Wi-Fi networks, and may ask Microsoft's location service to do so; Hipparchus sends nothing itself. |

### [sky] Your sky

| Setting | Default | Values | What it does |
|---|---|---|---|
| `bortle` Bortle class | `4` | 1 to 9 | How dark your sky is on a clear, moonless night, from 1 (a remote desert) to 9 (a city centre). The sky view adds that much light pollution, which hides faint stars as it does outdoors. Applies while daylight is drawn (key D). |
| `limit` Faintest star you see | `0.0` | 2 to 8, or 0 for not given | Optional. The faintest star you can see overhead on a moonless night, if you have measured it, for example by counting the stars inside a known triangle. When given, it replaces the Bortle class. The file writes 0 for not given. |

### [you] You

| Setting | Default | Values | What it does |
|---|---|---|---|
| `experience` Experience | `"observer"` | `"beginner"` (Beginner), `"observer"` (Observer), `"expert"` (Expert) | Beginner names fewer stars, keeps readouts plain and shows help under each setting. Expert names more stars and adds catalogue numbers and J2000 coordinates to readouts. |
| `name` Name | empty | text, up to 80 characters | Optional. Written into your screenshots as their author, and later onto observing logs. Leave it empty to keep screenshots anonymous. |

### [formats] Formats

| Setting | Default | Values | What it does |
|---|---|---|---|
| `clock` Clock | `"24h"` | `"24h"` (24-hour, 22:30), `"12h"` (12-hour, 10:30 pm) | How times of day are written. |
| `date` Dates | `"day-month"` | `"day-month"` (8 Dec 2026), `"month-day"` (Dec 8, 2026), `"iso"` (2026-12-08) | How dates are written. |
| `angles` Angles | `"decimal"` | `"decimal"` (Decimal, 46.6°), `"dms"` (Degrees and minutes, 46° 36′) | Altitude, azimuth, latitude and longitude. |
| `coordinates` Right ascension and declination | `"sexagesimal"` | `"sexagesimal"` (Hours and degrees, 05h 55m 10s), `"decimal"` (Decimal degrees, 88.79°) | Hours, minutes and seconds with degrees, minutes and seconds, as catalogues print them; or both in decimal degrees. |
| `units` Units | `"metric"` | `"metric"` (Metric, m and km), `"imperial"` (Imperial, ft and mi) | Heights and distances. |

## config.toml

### [display] Objects

| Setting | Default | Values | What it does |
|---|---|---|---|
| `stars` Stars | `true` | `true` or `false` | Every star brighter than the sky and field allow. |
| `planets` Planets | `true` | `true` or `false` | Mercury, Venus, Mars, Jupiter, Saturn, Uranus and Neptune, and the dwarf planet Pluto, which takes a large telescope: zoom right in, or search for it and Visit. |
| `sun_and_moon` Sun and Moon | `true` | `true` or `false` | Their discs. Off hides them, but the daylight and moonlight they give stay. |
| `deep_sky` Galaxies, clusters and nebulae | `true` | `true` or `false` | Deep-sky objects from OpenNGC, as chart symbols at their true size and tilt: galaxies as ellipses, open clusters as dashed circles, globular clusters as crossed circles, nebulae as squares. More appear as you zoom in. |
| `milky_way` Milky Way | `true` | `true` or `false` | The glow of the billions of faint stars of our galaxy, with its dark lanes of dust, from NASA's Deep Star Maps (Gaia DR2). Twilight, moonlight and light pollution hide it as they do outdoors. Key W. |
| `deep_sky_photos` Photos of nebulae and galaxies | `true` | `true` or `false` | Photographs of thirty-one of the finest galaxies, clusters and nebulae, from ESO, NOIRLab and ESA/Hubble, at their true place, size and brightness; every other galaxy, globular cluster and nebula glows as a telescope shows it, from the catalogue's size and brightness. Each fades in as you zoom toward it; the sky's own light hides it as it would outdoors. Key P. |

### [display] Names

| Setting | Default | Values | What it does |
|---|---|---|---|
| `star_names` Star names | `true` | `true` or `false` | Names of the brighter named stars; more appear as you zoom in. |
| `constellation_names` Constellation names | `true` | `true` or `false` | The name of each constellation, at the middle of its figure. |
| `planet_names` Planet names | `true` | `true` or `false` | Names of the Sun, Moon and planets. A selected one is always named. |
| `deep_sky_names` Deep-sky names | `true` | `true` or `false` | Messier numbers and common names, such as M31 or Orion Nebula; more as you zoom in. |

### [display] Lines and grids

| Setting | Default | Values | What it does |
|---|---|---|---|
| `constellations` Constellation figures | `true` | `true` or `false` | Lines joining the stars of each constellation, drawn for Hipparchus. Key C. |
| `boundaries` Constellation boundaries | `false` | `true` or `false` | The IAU borders between the constellations, dashed. Key B. |
| `altaz_grid` Altitude-azimuth grid | `false` | `true` or `false` | Lines of equal altitude and azimuth. Key A. |
| `equatorial_grid` Equatorial grid | `false` | `true` or `false` | Lines of right ascension and declination of date. Key E. |

### [display] Horizon

| Setting | Default | Values | What it does |
|---|---|---|---|
| `ground` Ground | `true` | `true` or `false` | Draw the ground below the horizon. Off shows the sky beneath it too. Key G. |
| `compass` Compass points | `true` | `true` or `false` | N, NE, E and the rest along the horizon. |

### [display] Light and colour

| Setting | Default | Values | What it does |
|---|---|---|---|
| `atmosphere` Daylight and twilight | `true` | `true` or `false` | Draw the lit sky of day and twilight, and your light pollution, which hide the stars as the real sky does. Off shows the stars at any hour. Key D. |
| `refraction` Refraction | `true` | `true` or `false` | Bend starlight through the air as it really is, which lifts stars near the horizon by up to half a degree. Off shows the airless, geometric sky. Shift+R. |
| `star_brightness` Star brightness | `1.0` | 0.25 to 4 | Multiplies the brightness of every star. |
| `star_saturation` Star colour | `0.6` | 0 to 1 | 0 draws every star white; 100% gives each the full colour of its temperature. A fraction from 0 to 1 in the file. |

### [view] Starting view

| Setting | Default | Values | What it does |
|---|---|---|---|
| `azimuth` Azimuth | `180.0` | 0 to 360 degrees | Where the view points when Hipparchus starts, from north through east. The Home key returns here. |
| `altitude` Altitude | `25.0` | -90 to 90 degrees | How high the starting view points. |
| `fov` Field of view | `100.0` | 1 to 200 degrees | How much sky the starting view shows, top to bottom. |

### [sound] Sound

| Setting | Default | Values | What it does |
|---|---|---|---|
| `music` Music | `true` | `true` or `false` | A quiet loop made for Hipparchus, played while you look at the sky. It pauses while the window is minimised. Key M turns it off and on. |
| `volume` Volume | `0.5` | 0 to 1 | How loud the music plays. A fraction from 0 to 1 in the file. |

### [interface] Interface

| Setting | Default | Values | What it does |
|---|---|---|---|
| `colours` Colours | `"midnight"` | `"night"` (Night), `"midnight"` (Midnight), `"aurora"` (Aurora), `"graphite"` (Graphite), `"alidade"` (Alidade) | The colours of panels and keys. Midnight is deep blue that continues the night sky; Night takes the logo's navy, white and gold; Aurora is blue-black with teal; Graphite is neutral grey with brass; Alidade is the first brass design. |
| `red` Red night mode | `false` | `true` or `false` | Shows the whole screen, sky included, in dim red, which keeps your eyes adapted to the dark at the telescope. Overrides the colours. Key R, or the Red key at the top. |
| `red_brightness` Red brightness | `0.6` | 0.1 to 1 | How bright the brightest red is in red night mode. Lower it until the screen is just readable. A fraction from 0.1 to 1 in the file. |
| `scale` Interface size | `"system"` | `"system"` (System), `"75"` (75%), `"90"` (90%), `"100"` (100%), `"110"` (110%), `"125"` (125%), `"150"` (150%), `"175"` (175%), `"200"` (200%) | Size of text and controls. System follows this computer's display scaling. |
| `reduced_motion` Reduced motion | `false` | `true` or `false` | Interface changes happen at once instead of easing in. |
| `star_pack` Star pack | `"base"` | `"base"` (Base), `"extended"` (Extended), `"deep"` (Deep) | How many stars you would like. Base, 118,000 stars, comes with Hipparchus. Extended (about 30 million stars, about 600 MB) and Deep (about 300 million, about 6 GB) are downloads that arrive in a later update; Hipparchus will offer the one chosen here when they do. |
| `updates` Tell me when updates are out | `false` | `true` or `false` | Once a day, when Hipparchus starts, ask github.com whether a newer version is out, or the star pack chosen above, and say so with a link to what is new. The request carries only the version you have; nothing is downloaded or installed unless you do it. Off until you turn it on. Windows only for now. |
| `graphics` Graphics | `"auto"` | `"auto"` (Automatic), `"discrete"` (Graphics card), `"integrated"` (Built-in), `"software"` (Software) | What draws the sky. Automatic takes the fastest graphics this computer has, and draws in software if no graphics driver works. Built-in graphics run cooler and save a laptop's battery; Software is slow but works anywhere. Takes effect when Hipparchus next starts. |
| `quality` Quality | `"auto"` | `"auto"` (Automatic), `"high"` (High), `"medium"` (Medium), `"low"` (Low) | How sharply the sky is drawn. High draws it at the window's full resolution; Medium at 80% and Low at 60%, then stretched to fit, which makes each frame much cheaper for modest graphics. Panels and text stay sharp at any quality. Automatic chooses High for a graphics card, Medium for built-in graphics and Low for software drawing. |
| `frame_times` Frame times | `false` | `true` or `false` | Shows, top right, how many frames are drawn each second and what is drawing them. Key F3. |
| `timeline` Night timeline | `true` | `true` or `false` | The night from sunset to sunrise at the foot of the sky, in its twilight tones, with the Moon's hours and the selected object's height. Drag along it to move through the night. Key L. |
| `time_bar` Time bar | `true` | `true` or `false` | At the foot of the sky: run time forwards or backwards at 1, 2, 4 or 8 seconds, minutes, hours, days or years each second, pause it, step a day, or go to any date and time on its calendar. Keys: Space pauses, [ and ] go slower and faster, - and = step a day, N comes back to now. Key K shows or hides the bar. |
