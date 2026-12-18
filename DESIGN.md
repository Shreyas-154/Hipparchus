<!--
Copyright (C) 2026 Shreyas
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Hipparchus design system

This file fixes how Hipparchus looks, moves and reads. Every screen
follows it. A change to the app's look starts as a change here.

Author: Shreyas.

## 1. Principles

1. **An instrument, not a dashboard.** Values sit on scales, controls
   are keys and nameplates, and nothing is decorative. If a mark does
   not help someone read or point at the sky, it goes.
2. **Dark adaptation comes first.** Default luminance is low, no screen
   ever flashes white, and red night mode is one key away.
3. **The night is the main axis.** Time is shown as a span from sunset
   to sunrise, not only as a clock.
4. **Strong defaults, deep customisation.** A new user gets a finished
   instrument. Anyone can change almost everything (section 11), but
   the default never needs changing.
5. **Plain words.** Copy reads like a good field guide (section 9).

## 2. Themes

A theme changes how things look: colours, typefaces, the style of
panels and keys, and how names are set on the sky. It never changes
where things are or how they behave. Three themes ship:

| Theme | Character | Default |
|---|---|---|
| **Alidade** | Observatory instrument: engraved scales, nameplates, chamfered keys | yes |
| **Plate** | Printed star atlas: hairline rules, marginalia, italic names | |
| **Console** | Mission control: square modules, fixed-width readouts | |

Each theme has a dark scheme. Alidade also has a light scheme for
daytime planning and printed lists; the sky view itself is always dark.
Light schemes for Plate and Console are added when needed, by the same
rules.

### 2.1 Colour tokens

Tokens are semantic roles. Code uses roles, never raw colours.

| Token | Role | Alidade | Plate | Console |
|---|---|---|---|---|
| `sky.ground` | sky background at the zenith | `#07090F` | `#0A0B0D` | `#090A09` |
| `sky.glow` | sky background at the horizon | `#121626` | `#14161C` | `#121513` |
| `terrain` | ground below the horizon | `#0E0F12` | `#14130F` | `#0F110F` |
| `horizon` | horizon line | `#7A6648` | `#5A554B` | `#3E5552` |
| `surface` | panels, plates, modules | `#15120E` | `#121316` | `#101210` |
| `surface.inset` | tracks, wells, input fields | `#100E0B` | `#0E0F11` | `#0C0D0C` |
| `rule` | borders, dividers | `#5A4C38` | `#3B3832` | `#2A2E29` |
| `scale` | ticks and graduations | `#8A7350` | `#5A554B` | `#3E5552` |
| `text` | primary text and values | `#C2A472` | `#CBBE9E` | `#E3A548` |
| `text.dim` | labels, units, secondary text | `#977F59` | `#8A826F` | `#9C8A66` |
| `now` | displayed-time index, current-time marks | `#E8C27A` | `#B89A5A` | `#E3A548` |
| `select` | selected object, active key edge | `#CB5E42` | `#C95C40` | `#E3A548` |
| `set` | celestial equator, values set by the user | `#5E9A88` | `#4A5866` | `#638A84` |
| `state.go` | go (always with a filled square) | `#5E9A88` | `#7E9A6E` | `#8FB07A` |
| `state.caution` | marginal (always with a half square) | `#D9A441` | `#B89A5A` | `#E3A548` |
| `state.nogo` | no-go, faults (always with a crossed square) | `#CB5E42` | `#C95C40` | `#D45A42` |
| `sky.figure` | constellation figures | `#5C5240` | `#4A5866` | `#3F5754` |
| `sky.boundary` | constellation boundaries, dashed | `#4A4232` | `#3C4652` | `#334744` |
| `sky.grid.altaz` | altitude-azimuth grid | `#6B5A40` | `#4A4740` | `#3E5552` |
| `sky.grid.eq` | equatorial grid | `#3F6B60` | `#3E4C5A` | `#3F5754` |
| `sky.label.star` | star names | `#977F59` | `#ADA187` | `#9C8A66` |
| `sky.label.con` | constellation names | `#8C7856` | `#8A99A8` | `#638A84` |

Alidade light scheme: `surface` `#F3F2EE` (the logo's light ground),
`surface.inset` `#E9E6DE`, `rule` `#CFC8B8`, `scale` `#9C8F76`,
`text` `#10131C`, `text.dim` `#5A5547`, `now` `#B7791F`,
`select` `#B5452D`, `set` `#2F6F60`, state colours as `set`,
`now` and `select`.

`now`, `select`, `set` and the state colours are for marks: indexes,
rings, edges, squares, curves. Text in one of them must still pass the
contrast rule in section 7; where it does not (the light scheme's
`now`), the text uses `text` and the colour stays on the mark.

### 2.1a Interface colours

The panels, keys and nameplates take one of five colour themes, chosen
under Settings, App, Colours. Each passes the contrast rules of section
7 on every surface it draws on (a test checks). **Midnight is the
default**, chosen on 2026-12-11 because it continues the night sky.

| Role | Midnight (default) | Night | Aurora | Graphite | Alidade |
|---|---|---|---|---|---|
| `surface` | `#0F1524` | `#0D1018` | `#0B1016` | `#131315` | `#15120E` |
| `surface.inset` | `#0A0F1B` | `#080A10` | `#070A0F` | `#0C0C0E` | `#100E0B` |
| `surface.hover` | `#172036` | `#151A25` | `#131B24` | `#1B1B1E` | `#1D1914` |
| `rule` | `#26314A` | `#232A3A` | `#1F2A36` | `#2B2B30` | `#5A4C38` |
| `scale` | `#62739A` | `#5E6880` | `#557083` | `#6A6A72` | `#8A7350` |
| `text` | `#E1E8F5` | `#DDE3F0` | `#D8E6EC` | `#E6E2D8` | `#C2A472` |
| `text.dim` | `#8E9BB5` | `#8C94A8` | `#87A0AB` | `#9B968B` | `#977F59` |
| `now` (the accent) | `#86B6FF` | `#E8C27A` | `#5FD3BE` | `#D9B46E` | `#E8C27A` |

Night takes the logo's navy, white and gold; Aurora is blue-black with
teal; Graphite is neutral grey with brass; Alidade is the first brass
design, kept as a choice. The table of section 2.1 still sets the
colours of marks on the sky (figures, grids, labels) until those follow
the colour theme too.

Star colours are not tokens. They come from each star's measured colour
(B−V now, Gaia BP−RP later) through the black-body curve, scaled by the
user's colour-strength setting.

### 2.2 Type

All fonts are under the SIL Open Font License and ship inside the app
with their licence files (`assets/fonts/`).

| Role | Alidade | Plate | Console |
|---|---|---|---|
| `display` (nameplates, titles, constellation names) | Marcellus SC | Alegreya | B612 Bold |
| `ui` (keys, labels, scale numerals) | Archivo, width 80% | Alegreya Sans SC | B612 |
| `body` (descriptions, notes, help) | Archivo, width 100% | Alegreya | B612 |
| `data` (every number) | Archivo, width 80%, tabular figures | Alegreya Sans, tabular figures | B612 Mono |

Rules:
- Every number uses the `data` role. Digits never change width while
  time runs.
- `display` is for nameplates, panel titles and constellation names
  only. Never for paragraphs or buttons.
- Capitals in `ui` get +0.08em letter spacing; `display` capitals
  +0.12em; constellation names on the sky +0.30em.
- Banned everywhere: Inter, Roboto, Poppins, Space Grotesk, Montserrat.

Type scale, in logical pixels at 100% interface scale:

| Step | Size | Line height | Use |
|---|---|---|---|
| `xs` | 11 | 14 | scale numerals, units |
| `sm` | 12 | 16 | labels, secondary values |
| `md` | 13 | 18 | body text, readouts |
| `lg` | 15 | 20 | panel titles, key values |
| `xl` | 18 | 24 | object names |
| `2xl` | 24 | 30 | not used in panels; reserved for the about screen |
| `display` | 32 | 38 | about screen and first run only |

Paragraphs use a line height of 1.5 times the size.

### 2.3 Space, lines and corners

- Spacing steps (logical px): 2, 4, 8, 12, 16, 24, 32, 48. Nothing
  else.
- Lines: hairline = 1 physical pixel; rule = 1 logical px; emphasis =
  2 logical px; index marks = 2 logical px.
- Corners: panels and nameplates are chamfered by 6 px and keys by 3 px.
  Fields, switches, segmented choices and sliders are square. Plate and
  Console use square corners throughout. Nothing is rounded except stars, dots and
  the selection ring.
- No shadows, blur, glow, gradients on panels, or translucent panels.
  Panels are opaque. Labels on the sky have no background.

## 3. Layout

One layout for every theme. Sizes are logical px at 100% scale.

```
+--------------------------------------------------------------------------+
| [mark] Sky  Tonight  Solar system  Satellites   [ search /  ]   net  red  * |  top strip, 36
+--------------------------------------------------------------------------+
| +-------------------+                                                 |  |
| | site nameplate    |                                                 |  |
| +-------------------+                                                 |a |
|                                                                       |l |
|                         sky view (full window)                       |t |
|                                                                       |  |
| +-------------------------------------------+   +--------------------+|  |
| | night timeline: sunset to sunrise         |   | object nameplate   ||  |
| +-------------------------------------------+   +--------------------+|  |
|          +--------------------------------------------------+         |  |
|          | |< < || > >|  1x 2x 4x 8x  sec min hour day year |         |  |  time bar, 40
|          |                     17 Dec 2026  22:00:15  Now   |         |  |
|          +--------------------------------------------------+         |  |
+--------------------------------------------------------------------------+
|  azimuth circle with fixed index                                         |  44
+--------------------------------------------------------------------------+
```

- **Sky view**: fills the whole window, under everything.
- **Top strip** (36): mark, mode keys, search (opens with `/`),
  network state, red mode, settings.
- **Site nameplate**: top left, 12 in from the edges. Place,
  coordinates, local date and time; UTC and sidereal time on hover.
- **Time bar**: bottom centre, 12 in from the foot, 40 high (section
  4.2b). The night timeline and the object nameplate stand on it.
- **Edge scales**: an overlay chosen in settings. Alidade's default is
  the azimuth circle (bottom, 44) and altitude scale (right, 34). Plate's
  default is the graduated frame on all four edges. Console's default
  is the centre reticle only.
- **Night timeline**: bottom left, standing on the time bar (on the edge
  scale when the bar is hidden). Minimum 480 wide.
- **Object nameplate**: bottom right, standing on the time bar, 280
  wide. Appears when something is selected.
- **Side docks**: left and right, collapsed by default, 320 wide
  (resizable 260 to 480). Panels dock there: search results, Tonight
  list, observing log, equipment, data packs, settings.
- **Minimum window**: 1024 × 640. Interface scale 75% to 200%, starting
  from the system's scale.
- **Fullscreen**: the top strip and docks hide after 3 seconds without
  input and return on mouse movement.

## 4. Components

Every component exists once and takes its look from the theme.

| Component | Alidade | Plate | Console |
|---|---|---|---|
| Panel | chamfered plate, 1 px `rule` edge | text on `surface`, hairline rules, no box | square module, 1 px `rule`, header strip |
| Key | chamfered plate, `rule` edge, `body` words in sentence case | a word in small capitals | square, `rule` edge, `ui` caps |
| Key, hover | `surface.hover`, edge turns `scale` | hairline underline | edge turns `text.dim` |
| Key, active | accent (`now`) edge and words on a faint accent fill | `select` text plus square bullet | filled status square |
| Key, disabled | `text.dim` at 50% | `text.dim` at 50% | `text.dim` at 50% |
| Focus | 1 px `text` outline, 2 px offset | `select` underline | 1 px `text` outline |
| Toggle | switch: a square track; its block moves right and takes the accent when on | square bullet on or off | filled or hollow square |
| Choice | segmented: options joined in one control; the chosen one in the accent with a bar along its foot; a list beneath the name when they do not fit | small capitals, the chosen underlined | square modules |
| Readout | label, value, and its own small scale | label, dotted leader, value | label above, value, unit |
| Field | `surface.inset`, square, `rule` edge; accent edge when typing | hairline underline only | `surface.inset`, square |
| Slider | thin track filled with the accent up to the value, square handle, under its value's field | graduated hairline | graduated track, square handle |
| List row | `rule` divider below | dotted leader | `rule` divider, fixed columns |
| Tooltip | small plate, `body` `sm` | marginal note in italic | module with header |
| Dialog | centred plate, one primary key | centred text block, one ruled key | module, one primary key |

The settings panel (Alidade layout, in every colour theme): a title and
a close icon; a search across every setting; tabs Sky, Profile and App,
in the order of how often each is needed; within a tab, small capital
captions over groups; one row per setting with its name on the left and
its control on the right; for beginners, the help under each name. A
dot left of a name marks a setting changed from its default; clicking
it puts the default back.

States are shown by shape as well as colour: on is filled, off is
hollow, go is a filled square, caution a half-filled square, no-go a
crossed square. Colour alone never carries meaning.

### 4.1 Night timeline

- Spans sunset to sunrise for the displayed night and site.
- Twilight stages are tone steps: civil, nautical, astronomical, night.
- Shows the Moon's hours above the horizon as a bar with its phase.
- Draws the selected object's altitude curve. The horizon (and the
  real terrain horizon from v0.2) is a dashed line.
- A `now` index marks the displayed time. Dragging along the timeline
  scrubs time; the index snaps to rise, transit and set when within
  6 px.
- In the Tonight screen the same component repeats, one row per target.

### 4.2 Object nameplate

Name (`display` `xl`), designation line (`ui` `sm`), then readouts:
altitude and azimuth with their scales; right ascension and declination
(of date, with J2000 on hover); magnitude; distance; rise, transit, set.
One plain-language note. Keys: Centre, Track, Visit, Log. Centre turns
the view to it, opening the field to show all of it. Visit glides to a
close-up and tracks it: a disc (Saturn with its rings) across 40% of the
view's height, a galaxy, nebula or constellation at 1.4 times its size,
a star in a 1° field, a planet's moon at the closest field.

As built in v0.1: a plate 280 wide, its foot 12 from the corner, a close
icon by the name. Readouts are one line each, label (`ui` `sm`,
`text.dim`) left and value (`data` `md`) right; beginners do without the
right ascension, declination and other catalogue values. The note says
where it is ("27° up in the SE", "Low in the W", "Below the horizon
now") and whether the naked eye, binoculars or a telescope shows it from
the sky in the profile; for the Sun, a warning against looking at it.
Rise, transit and set come with the Tonight work, Log with the observing
log.

### 4.2a Search

A field in the middle of the top strip, 320 wide (narrower when the
strip's keys leave less room, and moved into the gap between the name
and the keys rather than covering either), with the search icon
and, while empty, the `/` key that opens it. Below it, while a query is
typed, a list 400 wide of up to eight rows: the name (`body` `md`) with
where it is now on the right ("37° up", or "below the horizon" in
`text.dim`), and under it what it is, in `ui` `sm` `text.dim`: the name
that matched, other designations, kind and constellation, magnitude. The
chosen row is lifted (`surface.hover`) with an accent bar on its left.
Arrow keys move, Enter goes, Esc clears; a footnote says so. Choosing
selects the object and glides the view to it (section 5).

### 4.2b Time bar

- One plate, centred at the foot of the sky: keys for a day back, run
  backwards, pause, run forwards and a day forward, drawn as icons, the
  one in effect lit; the speed as two segmented choices read together,
  `1× 2× 4× 8×` and `sec min hour day year` ("4×" and "hour" is four
  hours each second, which the tooltip says in words); the displayed
  date, time and zone as a key that opens the calendar; and Now.
- Below 960 of sky width the date and time give way to a calendar icon.
- Pausing keeps the speed: time runs on at it when started again.
- The calendar opens over the bar: the month, with keys to the months
  either side; the year as a field (1054, 500 BC; Enter goes there); the
  days in weeks, Monday first, or Sunday first when dates are written
  month first; the displayed day lit as a choice, today outlined. Before
  15 October 1582 the dates are Julian, and a line says so. Under it,
  the time of day in the site's zone, and Go. Clicking a day goes there
  at the same time of day. A press outside it, or Esc, closes it.

### 4.2d Keys

- A Keys key in the top strip, between Red and About, and F1 or `?`,
  open a card over the sky dimmed to half: every shortcut in five groups
  (look around, find and follow, time, show and hide, panels and
  windows), three columns on a wide window, two or one on narrower ones.
  Each row: the keys as small keycaps (data face, `surface.inset`, a rule
  and a darker line under, like a key's edge), "or" between
  alternatives, then what it does in the words the settings use.
- Esc, the close cross, or a click outside the card closes it.

### 4.2c First-run setup

- The first time Hipparchus starts (no profile yet, and no place given
  on the command line), a card 500 wide over the sky dimmed to 60%, its
  top about 270 above the middle. Four steps, named in a row at its top,
  the one showing lit with a bar under it, those done in full text,
  those to come dim: You, Place, Experience, Stars.
- You: a welcome, and the name (optional; kept on this computer).
  Place: Find my location, and the town search, as in the settings;
  under them the place the sky is shown from. Experience: three choices
  in plain words, each saying what it changes. Stars: the three packs
  with what each holds and its size, the one that suits the experience
  and the graphics marked "recommended for you" and chosen until the
  user picks; a line says the downloads come in a later update. Under
  them, "Tell me when updates are out", unticked: what it asks of
  github.com, how often, and that it sends only the version.
- The update check, if ticked (or turned on later in Settings,
  Interface): at most once a day, at start, never while the setup is
  open. Anything new (a newer version, or the star pack chosen once it
  is ready) is said once, on a card under the top strip, centred, 420
  wide: the news, a line more, a "What's new" key that opens its
  release page, and a close cross. Nothing is downloaded or installed
  by the app. About says what the last check found. A copy installed
  from the Microsoft Store leaves the check out (its question, its
  setting and the card): the Store keeps it up to date, and About says
  so.
- Choices are rows with a square marker, filled when chosen (shape, not
  only colour). The foot: Skip setup at the left; Back and Next (Start
  at the last step) at the right. Every answer goes into the settings
  at once and can be changed there; finishing or skipping writes the
  profile, so the setup is not shown again by itself. "Run the setup
  again", under You in Settings, Profile (and found by searching for
  "setup"), opens it from the first step and closes the panel. The
  sky's keys wait while it is open.

### 4.3 Sky marks

| Mark | Alidade | Plate | Console |
|---|---|---|---|
| Selection | `select` ring, index line down to the azimuth circle | `select` ring, hairline leader to the nameplate | `text` corner brackets |
| Star names | `ui`, `sky.label.star` | `display` italic | `ui` |
| Constellation names | `display` caps, +0.30em | `display` caps, +0.30em | `ui` caps, +0.30em |
| Deep-sky objects | outlines at true size and tilt: galaxy ellipse (rose), open cluster dashed circle and globular crossed circle (gold), nebula rectangle (teal), planetary nebula ticked circle (blue); names as Messier numbers or common names | the same shapes in hairline | the same shapes, square-cornered |
| Centre reticle | off | off | on |

Label placement: names sit up and right of the star, offset by the
star's drawn radius plus 4 px. Labels that would overlap are dropped,
in this order of priority: compass points, the selected object, planets,
stars by brightness, deep-sky objects, constellation names.

## 5. Motion

- Interface changes: 120 ms (keys, toggles, tooltips), 180 ms (panels
  opening and closing). Ease-out cubic. Nothing bounces.
- Camera moves are never instant. Direction moves along the great
  circle; field of view changes in log space. A critically damped spring
  settles the move in `t = clamp(0.4 + 0.25 · log2(1 + angle/10°),
  0.4 s, 2.0 s)`. Moves that change both direction and zoom zoom out
  first, travel, then zoom in.
- Time scrubbing and dragging follow the pointer exactly, with no
  smoothing.
- Reduced motion (setting, and the system preference): interface
  changes are instant and camera moves take at most 250 ms.
- Twinkling (scintillation) is off by default in planning views and
  can be turned off everywhere.

## 6. Red night mode

- One key (`R`) and one switch in the top strip.
- Every colour on screen, sky included, is mapped to red by its
  luminance: `Y = 0.2126 R + 0.7152 G + 0.0722 B` (linear light), then
  `out = (min(1, Y) ^ (1/2.2) · M, 0, 0)` where `M` is the red
  brightness setting (default 0.6).
- Red mode overrides custom colours and themes. Only `M` can be
  changed.
- Images (logos, planet textures) are mapped the same way.
- The mouse pointer, which is the system's and outside the frame, is
  replaced by the app's own: the arrow, or the text beam over text, in
  red `M` with a thin black edge, at the display's scale.

## 7. Accessibility

- Text contrast against its background: at least 4.5:1; large text
  (18 px and up) and essential marks at least 3:1. A test checks every
  token pair in every theme.
- Colour is never the only signal (section 4).
- Everything works from the keyboard; every shortcut can be remapped.
- Screen readers get names and values through AccessKit.
- Minimum pointer target 28 × 28 logical px.

## 8. Logo

- Files are in `assets/brand/`. Use the dark files on dark grounds, the
  light files on light grounds; `transparent/` copies wherever the page
  colour differs from the logo's own background.
- Never recolour, stretch, rotate or outline the logo, and never put it
  on the sky without the top strip or a plate behind it.
- Clear space around it: at least a quarter of the mark's height.
- Minimum size: the mark at 32 px. Below that a simplified small mark
  is needed (heavier ring and H, the Sun kept, meridians and stars
  dropped); until it exists, 16 and 24 px icons use the full mark.
- In the app: the mark at 20 px in the top strip and on the site
  nameplate; the full wordmark on the about screen and first run.

## 9. Copy

- Short, plain and specific. Say what something is and what to do.
- Real astronomy terms, with a tooltip for beginners:
  "Transit 01:21 at 77°", tooltip "Highest point tonight".
- No em dashes in interface text. No exclamation marks. No emoji.
- No marketing lines ("Unlock the universe" and the like).
- Errors say what happened and what to do next:
  "Star data not found in D:\skydata. Choose the data folder or
  download the star pack."
- Formats, by default (each can be changed in settings):
  - angles `46.6°`; right ascension `05h 56m 36s`; declination
    `+07° 24′ 25″`
  - times 24-hour `22:30`, with seconds only where they matter
  - dates `8 Dec 2026`
  - magnitudes to two decimals, `0.42`; distances `about 550 ly`
- Network actions name what they contact:
  "Fetch forecast (contacts api.open-meteo.com)".

## 10. Icons

Drawn for Hipparchus, on a 20 px grid, 1.5 px strokes, square caps, no
fills except state squares. No icon fonts, no emoji, no third-party
icon sets.

## 11. Customisation

Users can change almost everything. Four layers, each building on the
one before:

1. **Presets**: a theme and a workspace, one click each.
2. **Settings**: every option, searchable, with live preview, "reset
   this" and "reset to theme".
3. **Files**: everything in settings is stored as readable TOML that
   can be edited, copied and shared: themes, workspaces, key bindings,
   profiles, observing lists, constellation figures.
4. **Plugins**: not before v1.0, and then only sandboxed.

Order of application: theme → user overrides → scheme (dark or light)
→ red night mode.

Rules:
- Every setting is declared once with its key, type, default, range,
  label and help text. The settings screen, its search, the saved file
  and the documentation are generated from that declaration.
- The interface never uses a raw colour or size; it reads tokens.
- Settings and theme files are untrusted input: validated, versioned,
  migrated on upgrade, and never able to crash the app.
- Panels dock to the left, right or bottom zones or hide. There are no
  free-floating windows.
- Red night mode overrides custom colours.
- Poor contrast in a custom theme gives a warning, not a block.
  `hipparchus --reset-ui` restores the defaults.
- Options that change accuracy (for example, turning refraction off)
  stay labelled on screen while they are active.

Theme file format (`themes/<name>.toml`):

```toml
[theme]
format = 1
name = "Alidade"
corners = "chamfer"      # chamfer | square
panel = "plate"          # plate | ruled | module
edge_scales = "circle"   # circle | frame | reticle | none

[fonts]
display = { family = "Marcellus SC" }
ui      = { family = "Archivo", width = 80 }
body    = { family = "Archivo" }
data    = { family = "Archivo", width = 80, tabular = true }

[color]
"sky.ground" = "#07090F"
"surface"    = "#15120E"
"text"       = "#C2A472"
# ... every token in section 2.1

[color.light]
"surface" = "#F3F2EE"
# ... light scheme overrides
```
