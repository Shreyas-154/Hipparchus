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

### [you] You

| Setting | Default | Values | What it does |
|---|---|---|---|
| `name` Name | empty | text, up to 80 characters | Optional. Written into your screenshots as their author, and later onto observing logs. Leave it empty to keep screenshots anonymous. |
| `experience` Experience | `"observer"` | `"beginner"` (Beginner), `"observer"` (Observer), `"expert"` (Expert) | Beginner names fewer stars, keeps readouts plain and shows help under each setting. Expert names more stars and adds catalogue numbers and J2000 coordinates to readouts. |
| `age` Age | `0` | 5 to 100 years, or 0 for not given | Optional. Eyes gather less light with age, so this sets how faint a star you can see with your Bortle class. Not given means the eyes of a typical 30-year-old. The file writes 0 for not given. |

### [home] Home site

| Setting | Default | Values | What it does |
|---|---|---|---|
| `name` Place | `"Royal Observatory, Greenwich"` | text, up to 60 characters | What to call your home site on the site nameplate. |
| `latitude` Latitude | `51.4769` | -90 to 90 degrees | Degrees, north positive. Four decimals place you to about 10 m. |
| `longitude` Longitude | `-0.0005` | -180 to 180 degrees | Degrees, east positive. |
| `elevation` Height above sea level | `46` | -450 to 8850 metres | Sets the air pressure used for refraction and the depth of air above you. Metres in the file. |
| `time_zone` Time zone | `"system"` | `"system"`, or a time zone such as `"Europe/London"` | Local times are shown in this zone, with its daylight-saving rules. System follows this computer's own setting. |

### [sky] Sky and eyes

| Setting | Default | Values | What it does |
|---|---|---|---|
| `bortle` Bortle class | `4` | 1 to 9 | How dark your sky is on a clear, moonless night, from 1 (a remote desert) to 9 (a city centre). The sky view adds that much light pollution, which hides faint stars as it does outdoors. Applies while daylight is drawn (key D). |
| `limit` Faintest star you see | `0.0` | 2 to 8, or 0 for not given | Optional. The faintest star you can see overhead on a moonless night, if you have measured it, for example by counting the stars inside a known triangle. When given, it replaces the Bortle class and your age. The file writes 0 for not given. |

### [formats] Formats

| Setting | Default | Values | What it does |
|---|---|---|---|
| `clock` Clock | `"24h"` | `"24h"` (24-hour, 22:30), `"12h"` (12-hour, 10:30 pm) | How times of day are written. |
| `date` Dates | `"day-month"` | `"day-month"` (8 Dec 2026), `"month-day"` (Dec 8, 2026), `"iso"` (2026-12-08) | How dates are written. |
| `angles` Angles | `"decimal"` | `"decimal"` (Decimal, 46.6°), `"dms"` (Degrees and minutes, 46° 36′) | Altitude, azimuth, latitude and longitude. |
| `coordinates` Right ascension and declination | `"sexagesimal"` | `"sexagesimal"` (Hours and degrees, 05h 55m 10s), `"decimal"` (Decimal degrees, 88.79°) | Hours, minutes and seconds with degrees, minutes and seconds, as catalogues print them; or both in decimal degrees. |
| `units` Units | `"metric"` | `"metric"` (Metric, m and km), `"imperial"` (Imperial, ft and mi) | Heights and distances. |

## config.toml

### [display] On the sky

| Setting | Default | Values | What it does |
|---|---|---|---|
| `ground` Ground | `true` | `true` or `false` | Draw the ground below the horizon. Off shows the sky beneath it too. Key G. |
| `constellations` Constellation figures | `true` | `true` or `false` | Lines joining the stars of each constellation, drawn for Hipparchus. Key C. |
| `boundaries` Constellation boundaries | `false` | `true` or `false` | The IAU borders between the constellations, dashed. Key B. |
| `altaz_grid` Altitude-azimuth grid | `false` | `true` or `false` | Lines of equal altitude and azimuth. Key A. |
| `equatorial_grid` Equatorial grid | `false` | `true` or `false` | Lines of right ascension and declination of date. Key E. |
| `star_brightness` Star brightness | `1.0` | 0.25 to 4 | Multiplies the brightness of every star. |
| `star_saturation` Star colour | `0.6` | 0 to 1 | 0 draws every star white; 100% gives each the full colour of its temperature. A fraction from 0 to 1 in the file. |
| `refraction` Refraction | `true` | `true` or `false` | Bend starlight through the air as it really is, which lifts stars near the horizon by up to half a degree. Off shows the airless, geometric sky. Key R. |
| `atmosphere` Daylight and twilight | `true` | `true` or `false` | Draw the lit sky of day and twilight, and your light pollution, which hide the stars as the real sky does. Off shows the stars at any hour. Key D. |

### [view] Starting view

| Setting | Default | Values | What it does |
|---|---|---|---|
| `azimuth` Azimuth | `180.0` | 0 to 360 degrees | Where the view points when Hipparchus starts, from north through east. The Home key returns here. |
| `altitude` Altitude | `25.0` | -90 to 90 degrees | How high the starting view points. |
| `fov` Field of view | `100.0` | 1 to 200 degrees | How much sky the starting view shows, top to bottom. |

### [interface] Interface

| Setting | Default | Values | What it does |
|---|---|---|---|
| `colours` Colours | `"night"` | `"night"` (Night), `"midnight"` (Midnight), `"aurora"` (Aurora), `"graphite"` (Graphite), `"alidade"` (Alidade) | The colours of panels and keys. Night takes the logo's navy, white and gold; Midnight is a deeper blue that continues the night sky; Aurora is blue-black with teal; Graphite is neutral grey with brass; Alidade is the first brass design. |
| `scale` Interface size | `"system"` | `"system"` (System), `"75"` (75%), `"90"` (90%), `"100"` (100%), `"110"` (110%), `"125"` (125%), `"150"` (150%), `"175"` (175%), `"200"` (200%) | Size of text and controls. System follows this computer's display scaling. |
| `reduced_motion` Reduced motion | `false` | `true` or `false` | Interface changes happen at once instead of easing in. |
