<!--
Copyright (C) 2026 Shreyas
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Changelog

Notable changes to Hipparchus. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions
follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.1.1] - 2026-12-24

### Fixed

- On some laptops the window stayed white and Windows called it not
  responding while the app started. The graphics now start on a thread of
  their own, so the window always answers, and it opens when the sky is
  ready to draw (or after a few seconds, titled "getting the sky ready").
- If a start never gets as far as drawing the sky (a graphics driver that
  hangs, or the window closed first), the next start uses safer graphics:
  the built-in graphics through Direct3D 12, then software drawing. It says
  so, and keeps the choice in Settings, Interface, Graphics.
- If the graphics chosen in Settings will not open, the app draws in
  software instead of closing.
- Starting is quicker: the maps' and photos' smaller sizes are worked out
  on all the processor's cores.

## [0.1.0] - 2026-12-24

The first release.

### Added
- Turn a planet by hand: while a planet or the Moon is followed (Visit or
  Track) and at least a fifth of the view across, a drag turns its globe
  instead of moving the sky, a drag across its radius turning it a radian.
  Turned, it is lit from the front, a little from above left, and its
  moons' shadows are left off; the nameplate says so, and its **Real
  view** key (in place of Centre) shows it again as the sky does. The turn
  ends when following does. `--turn x,y` turns it in a screenshot.
  **Spin** (`S`, or the nameplate's key) turns it about its own axis, the
  way it truly turns, once in twenty seconds, wherever a drag has tipped
  it.
- Mercury's surface, from MESSENGER's low-incidence global basemap (166 m a pixel;
  NASA/JHUAPL/Carnegie Institution of Washington and the USGS, public
  domain), tinted with Mercury's colour and read in part (about 190 MB of
  4.2 GB). The pipeline's reader of grey mosaics now takes BigTIFF too.
- Pluto up close: its surface from New Horizons (the USGS global mosaic of
  2017, public domain), tinted with Pluto's colour, turned as the IAU's
  rotation model says. With a planet selected that is smaller than ten
  arcseconds, zooming in goes on until its disc fills 80% of the view:
  for Pluto, a field of about 0.12″. Visit frames Pluto across 40% of the
  view, as it frames the other planets. Small discs (under 20″) are now
  drawn from each pixel's offset from their centre, which the CPU places
  in double precision with the projection and refraction: single
  precision, good to about 0.01″, smeared a disc this small. The pipeline
  reads the 310 MB mosaic in part (about 50 MB), as it does Mars's, and
  checks that Sputnik Planitia lies near 175° E.
- Six small galaxies round the Milky Way that OpenNGC leaves out: the
  Canis Major and Sagittarius dwarf galaxies, the nearest to ours, and the
  Draco, Ursa Minor and Carina dwarfs and Leo II. Their places, sizes and
  brightness are from McConnachie (2012, AJ 144, 4), kept as published in
  `data/local_group.tsv`; search finds them by their names and catalogue
  numbers. Canis Major's nameplate calls it disputed: whether it is a
  galaxy at all is still argued.
- Glows too faint for any eye: a galaxy whose surface is fainter than
  25 visual magnitudes a square arcsecond, three below the darkest night
  sky, now says "Too faint and spread out to see, even in a telescope; it
  shows only in long-exposure photographs", and stays out of Tonight. The
  Sagittarius dwarf galaxy's light all told is that of a star of 3.6, but
  it is spread over 11°. Of OpenNGC's objects only the Sextans dwarf and a
  few faint galaxies already beyond a large telescope are affected.
- A deeper zoom: the narrowest field is ten arcseconds instead of one
  arcminute, so Mars fills the screen even when it is small and far, and
  Visit frames it as it frames the other planets. A selected body is
  always drawn inside its ring, a little brighter than the faintest the
  field shows, so Pluto can be found once it is chosen.
- Pluto, the dwarf planet: in search ("dwarf planet in Sagittarius"),
  the nameplate, Visit, labels and Tonight, which says it takes a large
  telescope. Its place is DE440's barycentre of Pluto and Charon, already
  in the shipped `de440s.bsp` (within 0.1″ of Pluto's centre); its
  magnitude follows the Astronomical Almanac (V(1,0) = -1.01, 0.041 a
  degree of phase); its radius and pole are the IAU's. About magnitude
  14.4, it shows at the narrowest fields, where the drawn stars reach
  14.8. Checked against JPL Horizons at the planets' 20 dates and places.
- The Keys key in the top strip (and F1 or `?`): every shortcut in a card
  over the sky, in five groups, with the keys drawn as keycaps. Esc or a
  click outside closes it. `--open keys` opens it. The search box now
  narrows, and moves into the gap, when the strip's keys leave less room,
  instead of covering the Tonight key on narrow windows.
- "Run the setup again", under You in Settings, Profile: the first-run
  setup from its first step, for anyone who skipped it or wants to answer
  again. Searching the settings for "setup" finds it.
- PRIVACY.md, the privacy policy the Microsoft Store asks for: what the
  app keeps (its settings, in plain text on the computer), when it asks
  Windows for the location, and what the update check sends (the version,
  once a day, only when turned on; never in the Store copy). The release
  zip, installer and Store package carry it, and the README links it.
- `packaging/msix/listing.md`: the Store page's text, field by field.
- A red mouse pointer in red night mode. The red filter covers what the
  app draws, but the pointer was the system's, white. In red mode the
  app now gives egui its own: the arrow, or the text beam over text, in
  red mode's brightest red with a thin black edge, sized to the
  display's scaling (`sky-app/src/cursor.rs`).
- The Microsoft Store package: `packaging/msix/` holds its manifest and
  `build.ps1`, which builds `Hipparchus-<version>-x64.msix` from the same
  folder as the portable zip, with logos and tiles drawn by
  `tools/pipeline/icon.py` into `assets/brand/msix/`. It asks only to run
  as a desktop program and to use the location. The release workflow
  builds it when the Store identity is set as repository variables. A
  copy installed from the Store knows it and leaves out the update check
  (the setup's question, the setting and the card): the Store keeps it up
  to date, and About says so.
- Every credit in About: "Read every credit" shows CREDITS.md in full
  inside the program, as the licence's full text is shown, since a copy
  from the Store keeps its files where people cannot easily open them.
  `--open credits` opens About with it showing.
- An update check, off until the user allows it, in the first-run
  setup's last step ("Tell me when updates are out") or in Settings,
  Interface. At most once a day, at start, `sky-net` asks github.com for
  `latest.toml` of the newest published release (the version, and the
  star packs ready), through Windows' own HTTP client: https only, 15
  seconds and 16 KB at most, no cookies, nothing cached, and only the
  version in the request. Each new version, and the star pack chosen once
  it is ready, is said once on a card under the top strip with a link to
  its release page; nothing is downloaded or installed. `updates.toml` in
  the settings folder remembers when it last asked and what it has told.
  About says what the last check found and links every release; its
  privacy line says the app connects only for this. The release workflow
  attaches `latest.toml` to each release. `--open news` shows a sample
  card. Windows builds only, like the releases.
- A first-run setup (DESIGN.md section 4.2c), in place of the offer to
  find the location: a card over the dimmed sky, in four steps, asking
  the user's name, where they watch from (Find my location, or a town or
  city by name), their experience, and the star pack they would like,
  with the one that suits their experience and graphics recommended
  (Base for beginners or software drawing, Extended for observers or
  built-in graphics, Deep for experts with a graphics card). The new
  setting "Star pack" keeps the choice, to be offered once the packs can
  be downloaded. Skip at any step; finishing or skipping writes the
  profile so it is not shown again. `--open setup` (or `setup:1` to
  `setup:4`) opens it. The place search and the location key are now
  shared by the settings panel and the setup.
- The program's icon: the mark simplified to stay clear from 16 to 256
  pixels (a thicker ring with its ticks, the H and the Sun), drawn by
  `tools/pipeline/icon.py`. It is built into `hipparchus.exe` with the
  program's version details, which Explorer shows, by a build script
  using the Windows SDK's resource compiler; the window and the taskbar
  show it, and it is the installer's icon. The release build fails
  rather than ship without it.
- About says more of the app: what it shows, how its positions are
  checked, and what it keeps private (it connects to nothing). A Licence
  part gives the notice the GNU GPL asks an interactive program to show,
  the licence in plain words, and its full text on request; a Data and
  credits part names the main sources with their own licences. Links in
  the interface (the source, gnu.org) open in the browser; only https
  addresses are opened.
- Every galaxy, globular cluster and nebula without a photograph now
  glows as it would in a telescope, instead of being only an outline:
  its catalogue magnitude spread over its ellipse at its size and tilt,
  so its mean is its surface brightness, with the falloff of its kind
  (a galaxy three magnitudes brighter in its middle than at its edge, a
  globular cluster a tight ball, a nebula an even haze, a planetary
  nebula a small disc) and a colour for it (old stars warm, hydrogen
  pink, dust lit by blue stars blue, oxygen green). Its light is added
  to the sky's before the exposure, as a photo's is, so twilight,
  moonlight and town lights hide it in proportion; it fades in as the
  object grows on screen, and a photo, where there is one, takes its
  place. Open clusters, whose stars show, and dark nebulae have none.
  The setting "Photos of nebulae and galaxies" (P) covers both.
- A photograph of the California Nebula (NGC 1499), by Adam Block at
  Kitt Peak (KPNO/NOIRLab/NSF/AURA, CC BY 4.0): thirty-one photographs
  now. Without one it was only an outline, being fainter than the night
  sky to the eye.
- Visit, a key on the object nameplate beside Track (and the V key):
  the view glides close to the selected object and tracks it there, as
  so near the sky turns it away in seconds. A disc (Saturn with its
  rings) comes to fill 40% of the view's height, a galaxy, nebula or
  constellation 1.4 times its size, a star a 1° field; a planet's moon
  the closest field the view has. It zooms out as well as in.
- The time bar, at the foot of the sky (DESIGN.md section 4.2b): a day
  back, run backwards, pause, run forwards, a day forward; the speed as
  1×, 2×, 4× or 8× of seconds, minutes, hours, days or years each second;
  the date and time, which open a calendar (any year from 4713 BC to AD
  9999, typed as 1054 or 500 BC; Julian dates before 15 October 1582)
  with a field for the time of day in the site's zone; and Now. The
  setting "Time bar" and the K key show or hide it; `--open calendar`
  starts with the calendar open. The night timeline, the object
  nameplate and notices now stand on the bar.
- Running well on modest computers. The setting "Graphics" (Automatic,
  Graphics card, Built-in, Software; from the next start) and `--gpu`
  choose what draws; Automatic falls back to Windows' software renderer
  when no graphics driver works, and `--gpu list` shows what there is.
  The setting "Quality" draws the sky at 100%, 80% or 60% of the window's
  resolution and stretches it, with labels, panels and text drawn sharp
  over it; Automatic chooses by the kind of graphics. F3, or the setting
  "Frame times", shows frames a second, the graphics and the quality.
  `--bench <frames>` draws without a window and reports the time per frame,
  and `--quality` sets the quality for a run. Built-in graphics now draw
  1080p at well over 60 frames a second at the automatic quality.
- A test that compiles and validates every shader as the renderer puts
  it together, so a shader mistake fails the tests instead of the app.
- About, a key next to Settings in the top strip, sharing the right dock
  with the settings panel: a 19th-century engraving of Hipparchus at his
  observatory (public domain), drawn in the theme's colour; who he was,
  from his star catalogue of about 129 BC to the precession of the
  equinoxes; and the app's version, licence and source. `--open about`
  starts with it open. The top strip's keys are now passed as one
  `StripKeys`.
- The README opens with "Around 129 BC, Hipparchus mapped the sky by eye.
  Today, the map holds 300 million." in place of the Ptolemy quotation.
- Red night mode (DESIGN.md section 6): the R key, the Red key in the top
  strip, or the setting "Red night mode". The finished frame, sky,
  interface, photographs and logo alike, is drawn into a texture of its
  own and mapped to red by its luminance on the way to the screen
  (`Y^(1/2.2) · M`, Y in linear light), so no colour can slip through
  whatever the theme. M is the setting "Red brightness", 0.1 to 1,
  default 0.6. The title bar is asked to be dark while it is on. F12
  screenshots stay in colour; `--red` and `--no-red` set it for a run.

- Finding a place by name, with no network. In Settings, Profile, under
  "Find my location", type a town or city and choose from up to eight
  matches, each with its region, country, position and height; Enter takes
  the first. The profile's place name, latitude, longitude, height and time
  zone are set from it. 237,741 places from GeoNames (CC BY 4.0), built by
  the pipeline (`skydata.py places`) into `places.tsv` and read on its own
  thread when first wanted. Case, accents and punctuation do not matter;
  other names find a place too (Bombay, München, Kiev); words after the
  name narrow it to a region or country ("Paris, Texas", "Springfield
  Illinois", "Greenwich UK"). Clicking the place's name on the site
  nameplate opens the search, and the first-run offer has "Search for a
  town". A location found by Windows is named after the town it is in, or
  near, instead of "My location". New options `--place` and
  `--find-place`. Accented letters in both searches now include Latin
  Extended and Vietnamese ones (Łódź, Hà Nội).
- The night timeline (DESIGN.md 4.1), at the foot of the sky: tonight
  from sunset to sunrise in steps of twilight (civil, nautical,
  astronomical, night), the Moon's hours above the horizon, local hours,
  and the selected object's altitude over a dashed horizon with its rise,
  highest point and set marked. An index shows the displayed time, and by
  day the time to sunset. Clicking or dragging along it moves the clock,
  snapping to rise, highest and set within 6 pixels. The setting "Night
  timeline" and the L key turn it off. The object nameplate gains when the
  object rises, is highest (and how high) and sets tonight. The Tonight
  list, the timeline and the nameplate share one night from sky-plan,
  worked out again only when the clock leaves it or the profile changes.
- Tonight (the U key, or the Tonight key in the top strip): the night
  ahead from the profile's place, or the one under way. Sunset, the ends of
  civil, nautical and astronomical twilight, the dark hours and sunrise;
  the Moon's phase, rise and set and what its light does to the night;
  then the Moon and planets, the brightest and best galaxies, clusters and
  nebulae (every Messier object, everything brighter than magnitude 7.5,
  and every object with a photograph), and the constellations high in the
  evening. Each says when it rises and sets, when it is best seen and how
  high, and whether the eye, binoculars or a telescope shows it from the
  user's sky, with the Moon's light by the model of Krisciunas and
  Schaefer (1991); a planet that cannot be seen says why. Choosing a row
  turns the view to it, moving the clock to its best hour if it is down or
  the sky too bright. New in the `sky-plan` crate, checked against JPL
  Horizons: every rise and set falls within the minute Horizons gives, and
  twilight times agree within 5 seconds, including the polar night, the
  midnight Sun and a summer night that never gets fully dark.
  `--open tonight` starts with the panel open.
- Photographs of thirty of the finest galaxies, clusters and nebulae, from
  the image archives of ESO, NSF NOIRLab and ESA/Hubble (CC BY 4.0): M42,
  M8, M16, M17, M20, the Carina Nebula, M31, M33, M51, M83, M104, NGC 253,
  Omega Centauri, 47 Tucanae, M27, M57, the Helix, the Rosette, the
  Tarantula, the Pleiades, the North America Nebula, M1, Centaurus A, M81,
  M82, M101, NGC 1300, NGC 4565, NGC 891 and the Butterfly Nebula. Each is
  laid on the sky through the same path as the stars, placed by its own
  sky-position metadata and then fitted to Gaia DR3's stars, so the
  photo's stars sit under the catalogue's to a fraction of a pixel. Its
  light is the object's own: unstretched, scaled to the object's surface
  brightness from OpenNGC, dimmed by the air, and added to the sky's light
  before the exposure, so twilight, moonlight and light pollution hide it
  as at the eyepiece; where two overlap the brighter shows. A photo fades
  in as its object grows on screen, and the object's chart symbol steps
  back. The nameplate credits the photo. The setting "Photos of nebulae
  and galaxies", the P key and `--show photos` turn them off;
  `skydata.py photos` builds them alone. The pipeline reads each image's
  credit and licence from the file and refuses anything not CC BY 4.0 or
  built on the Digitized Sky Survey.
- The Milky Way, from NASA's *Deep Star Maps 2020* (made from Gaia DR2,
  Tycho-2 and Hipparcos-2) without the stars Hipparchus draws itself: its
  star clouds, the Great Rift and the other dark lanes, and the Magellanic
  Clouds, at their true surface brightness (20.3 magnitudes per square
  arcsecond in Sagittarius, after Leinert and others 1998), dimmed by the
  air like the stars. The sky's own light hides it, so twilight, moonlight
  and light pollution take it away as outdoors. A screen shows a dark sky
  nearly black where the dark-adapted eye does not, so its light is drawn
  three times brighter, a perceptual choice like the one for bright stars
  in a polluted sky. The Milky Way setting and the W key turn it off;
  `skydata.py milkyway` builds it alone.
- The major moons of Jupiter, Saturn, Uranus and Neptune: Io, Europa,
  Ganymede and Callisto; Mimas, Enceladus, Tethys, Dione, Rhea, Titan,
  Hyperion and Iapetus; Miranda, Ariel, Umbriel, Titania and Oberon; and
  Triton, from 1950 to 2100. From JPL's satellite ephemerides (the
  solutions JPL Horizons uses), read in part by the pipeline and refitted to
  within 5 km (`moons.bin`), with the light time and aberration of each moon
  apart from its planet's; checked against Horizons, every moon is within
  0.002″ of its true place beside its planet and 0.005 of its magnitude. Each is a
  point at its true brightness, a lit disc when the zoom makes it one,
  named once it stands clear of its planet, and hidden behind its planet
  or seen crossing in front of it. Moons in their planet's shadow fade
  out; moons' shadows fall on Jupiter, Saturn and the others with a true
  umbra and penumbra. Search finds them, and a moon's nameplate gives its
  distance and direction from its planet and says when it is crossing,
  hidden, eclipsed or casting its shadow on the planet.
- Jupiter, Saturn, Uranus and Neptune are now drawn at their centres
  rather than their systems' barycentres (up to 0.07″ for Jupiter).
- The faintest magnitude drawn deepens to 15 at the narrowest field (it
  stopped at 12.5), as a telescope at high power shows: the moons of Uranus
  and Neptune appear when you zoom in on them.
- The surfaces of the Moon and planets, seen as they are turned at that
  moment. The Moon from NASA's LRO colour map (4096 × 2048), with its
  libration; Mars from the Viking MDIM 2.1 mosaic of NASA/JPL/USGS, read in
  part from the 12.7 GB source by the pipeline; Jupiter from Cassini's map
  (NASA/JPL/Space Science Institute), turned with System II so the Great
  Red Spot is at its published longitude of the day (91° on 2026 June 1,
  drifting 1.75° a month); Saturn's globe from Solar System Scope
  (CC BY 4.0). Each map is shaded by the sunlight on it without changing the
  body's brightness, which still comes from its magnitude.
- Saturn's rings, built from NASA's ring fact sheet: the C, B and A rings,
  the Cassini Division and the Encke gap at their true radii, each ring's
  optical depth deciding how much it hides and how brightly it scatters,
  lit from the side the Sun is on, shadowed by the globe, and casting their
  own shadow on it.
- Jupiter, Saturn, Uranus and Neptune are drawn as the flattened globes
  they are, their outline the true ellipse at that tilt.
- `sky-ephem` gains the IAU 2015 rotation models (Archinal and others 2018,
  numbers from NASA NAIF's pck00011): pole and prime meridian of the Sun,
  Moon and planets, with the Moon's physical libration and the periodic
  terms of Mars, Jupiter and Neptune. Checked against JPL Horizons
  (`tests/golden/orientation.tsv`): sub-observer and sub-solar points within
  0.02°, pole position angles within 0.005°.
- `skydata.py maps` fetches and builds the maps alone; the maps are
  optional, and need Pillow and numpy.
- Zoom to a field one arcminute high, a high-power telescope's view (it
  stopped at half a degree): Jupiter now fills the screen. The grids gain
  steps of arcminutes and arcseconds, and of seconds of time.
- Search, in the middle of the top strip: `/` or Ctrl+F puts the cursor
  in it. Each letter typed lists up to eight matches, best first (whole
  names, then names that start with what was typed, then later words,
  then names that hold it), with the Moon and planets and then the
  brightest first among equals. Each row says what the thing is and how
  high it is now. It finds the Sun, Moon and planets; stars by IAU name,
  Bayer letter in any spelling ("α Ori", "alf Ori", "alpha Orionis"),
  Flamsteed number or HIP number; deep-sky objects by Messier number,
  catalogue designation, common name or alias; and constellations by
  name, genitive or abbreviation, ignoring case, accents, spaces and
  leading zeros. `--look` uses the same index and suggests names when
  nothing matches in full; `--search` starts with text in the box.
- The object nameplate, bottom right, for whatever is selected: its name
  and other designations, altitude and azimuth, apparent right ascension
  and declination (J2000 on hover), magnitude, distance (with the light
  time for the Sun, Moon and planets), phase, size and surface brightness
  as they apply, and a plain note on where it is and whether the naked
  eye, binoculars or a telescope will show it from the sky in your
  profile. Beginners get the plain readouts, and the Sun's note warns
  against looking at it.
- The view glides to what is chosen, along the great circle, in 0.4 to
  2 seconds, opening the field on long moves and fitting a constellation's
  figure (DESIGN.md section 5); with reduced motion it turns at once.
  Track (the key on the nameplate, or T) keeps the object in the middle
  as the sky turns; dragging or the arrow keys hand the view back.
- Background music: a quiet loop made for Hipparchus, built into the
  program. It plays from start-up at the Volume setting, fading in over
  four seconds; the Music setting and the M key pause and resume it, and
  it pauses while the window is minimised. The sound device is opened
  only when music is wanted, and without one the app carries on silently.
  Windows only for now.
- Galaxies, star clusters and nebulae: 12,162 objects from OpenNGC
  (Mattia Verga and contributors, CC BY-SA 4.0), pinned to a release and
  checked against checksums, including all 110 Messier objects. Drawn as
  chart symbols at their true size and tilt: galaxies as ellipses, open
  clusters as dashed circles, globular clusters as crossed circles,
  nebulae as rectangles, planetary nebulae as ticked circles. More appear
  as the field narrows; the sky hides them as it hides faint stars, so
  daylight hides them all. Messier numbers and common names label them;
  clicking one gives its kind, constellation, magnitude, size and place;
  search takes "M31", "M 31", "NGC 224" or "Andromeda Galaxy". Switches
  in Settings, Sky, and `--show no-deepsky`.
- Settings in the app: a panel on the right (Ctrl+, or the Settings key)
  with every option, a search, live preview and a reset for each. Every
  setting is declared once, and the panel, its search, the files and
  `docs/settings.md` are made from that declaration.
- A user profile, kept apart in `profile.toml` so `config.toml` can be
  shared without it: location and time zone, sky quality, experience
  level, name (written into screenshots as their author), and formats.
- Find my location: asks Windows' location service where the computer
  is (GPS if it has one, else nearby Wi-Fi, else the internet address)
  and shows the sky from there, with how close the fix is and how it was
  made; a rough fix from the internet address is said to be rough. Only
  on request: the key in Settings, a one-time offer on the first start,
  or the "find my location at start" setting (off by default).
  Hipparchus sends nothing itself; the help says Windows may consult
  Microsoft's location service.
- Switches for what the sky shows: stars, planets, the Sun and Moon,
  star, constellation and planet names, compass points, as well as the
  figures, boundaries, grids, ground, daylight and refraction. A hidden
  Sun or Moon still lights the sky.
- Sound settings, ready for the background music: on by default, a
  volume, and the M key to turn it off and on. The music itself is added
  with its file.
- Your sky and eyes: a Bortle class or the faintest star you can see
  overhead sets the brightness of the night sky, so light pollution glows
  (a warm tint) and hides faint stars by Schaefer's relation, as twilight
  does; bright stars keep half the brightness it would take from them.
- Experience levels: Beginner names a magnitude fewer stars, gives plain
  readouts ("34° up in the SSE") and shows help under every setting;
  Expert names a magnitude more and adds J2000 places to readouts.
- Formats: 24 or 12-hour clock, three date styles, decimal or
  degree-minute angles, sexagesimal or decimal coordinates, metric or
  imperial units. Local times follow the time zone database, with
  daylight saving, for any zone or the computer's own.
- The interface layer: egui, drawn over the sky by the app's own wgpu
  painter. The settings panel has three tabs in the order of how often
  each is needed (Sky, Profile, App), a search across all of them, one
  row per setting (name left, control right, sliders beneath their
  values), switches, segmented choices, and a dot beside each changed
  setting that puts it back when clicked. Also
  a top strip and a site nameplate (place,
  coordinates, local date and time, and notes while an option that changes
  accuracy is on).
- Bundled fonts: Marcellus SC, Archivo (fixed 80% and 100% width cuts,
  tabular figures) and Noto Sans for Greek, made by
  `tools/pipeline/fonts.py` from pinned, checksummed sources.
- Settings files are untrusted input: every value is checked, a bad one is
  reported and replaced by its default, the file is copied to `.toml.bak`
  before it is next written, and writing keeps the user's comments and
  layout. A fuzz target checks that writing then reading always gives back
  what was written.
- Five colour themes for the interface (Settings, App, Colours):
  Midnight (deep blue that continues the sky, the default), Night (the
  logo's navy, white and gold), Aurora (blue-black and teal), Graphite
  (grey and brass) and Alidade (the first brass design). Each passes the
  contrast rules for every surface it is drawn on.
- `--ui` includes the interface in a screenshot; `--open sky`, `profile`
  or `app` starts with settings open at that tab.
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
- A click anywhere while following a planet up close let it go, and the
  sky carried it out of the view at once (in a hundredth of a second for
  Pluto). A click on what is followed, or on empty sky, now keeps it; one
  on another object still selects that, and Esc or the nameplate's close
  key let go.
- The release would have shipped without the surface maps, the Milky
  Way, the planets' moons and the photographs: its workflow installed no
  numpy, Pillow or OpenEXR, and the pipeline skips what needs them. It
  now installs the pinned versions (`tools/pipeline/requirements-release.txt`,
  on Python 3.14) and sets `HIPPARCHUS_REQUIRE_ALL`, with which any part
  of the data that would be left out stops the build instead.
- A release tag whose version is not the one in `Cargo.toml` stops the
  release workflow: the program shows its version, and the update check
  compares it with the newest release, so a v0.1.0 tag building a
  "0.1.0-dev" program would tell every user that 0.1.0 is out.
  `packaging/windows/README.md` lists the steps of a release.
- NASA moved its Scientific Visualization Studio's files: the Moon map's
  old address now answers with a small JPEG preview (its pinned checksum
  caught it). The Moon map and the Milky Way are fetched from
  assets.science.nasa.gov directly.
- The Gaia stars each photograph is checked against now come from ESA's
  Gaia archive first, which answers in seconds. VizieR's mirrors stop a
  sorted request after a minute, which crowded fields such as Omega
  Centauri and 47 Tucanae need, so a build from scratch refused their
  photos; VizieR is now asked unsorted, as the fallback. M33's frame,
  0.74° across from its centre, is checked against Gaia, as when the
  data were built.
- Centre, from a field narrower than the Sun, the Moon or a planet,
  left the view inside its disc; it now opens the field to show all of
  it (Saturn with its rings), as it already did for galaxies, nebulae
  and constellations.
- A nearer body is drawn over a farther one: the Moon could be drawn
  under a planet it was passing in front of.
- Screenshots freeze the clock, so the camera is aimed and the sky drawn
  for the same instant however long the GPU takes to start.
- Clicking no longer selects a star hidden below the ground.
- THIRD_PARTY.md gave the Hipparcos and Tycho-2 catalogues as "free use
  with credit". ESA distributes the Hipparcos and Tycho catalogues, like
  the Gaia data, under CC BY-NC 3.0 IGO (non-commercial use, with
  credit). It now says so, in a new section on ESA's star catalogues; the
  README's credit for the stars names the licence; and the pipeline
  writes the licence and credit into the star file's manifest entry.

### Changed
- The installer's publisher link (shown in Windows' list of apps) is
  https://hipparchus.app. CREDITS.md credits Inno Setup, whose setup and
  uninstall code is part of every installer, and the Windows SDK tools
  that build the Store package.
- THIRD_PARTY.md is now CREDITS.md, "Credits and licences": the same
  list, under a name that says what it is, the people and institutions
  whose work Hipparchus is built on. It records that the Pan-STARRS1
  images are CC BY 4.0, as the Pan-STARRS team confirmed through STScI,
  for the photo pack. The release zip and installer carry it under the
  new name.
- On Windows the release program is a windowed one: starting it from
  the Start menu or a shortcut no longer opens a console window behind
  it. Started from a terminal it attaches to that terminal, so `--help`,
  screenshots, `--bench` and errors still print there (the program's
  only unsafe code, one call to Windows' AttachConsole). Debug builds
  keep their console.
- The speeds are now 1, 2, 4 and 8 of each pace (seconds, minutes, hours,
  days, years) each second, for the time bar and the `[` `]` keys, in
  place of steps from real time straight to a minute a second; the
  fastest is 8 years a second, in place of 1. Pausing keeps the speed,
  and `[` from real time runs backwards instead of pausing (Space
  pauses).
- Only the stars a view can show are drawn: those brighter than its
  magnitude limit, a prefix of the brightest-first star buffer. The
  picture is unchanged pixel for pixel; a wide view draws about 5,000 of
  the 118,000 stars, which cut 20% from a frame on built-in graphics.
- Refraction moves to Shift+R; R is red night mode, as DESIGN.md has it.
- A deep-sky object whose catalogue V magnitude is fainter than its B
  magnitude (NGC 253: 11.1 against 7.9) is taken at its B magnitude made
  visual, as no galaxy or nebula is fainter in V than in B.
- The eye adapts to what it looks at: as the Moon, a planet or the Sun
  grows to fill a twentieth of the view, the exposure moves smoothly to
  show its lit surface bright but not glaring, whatever its phase. A
  crescent's night side is dark rather than grey, and a close-up Moon is
  no longer a white glare.
- The settings file is now two: `profile.toml` and `config.toml`, each
  with a `format` version. An older `config.toml` is read as before, and
  its `[observer]` table moves to the profile's `[home]`.
- The display keys (G, C, B, A, E, R, D) change the settings, so the sky
  opens as it was left. Options given on the command line last for that
  run only and are never saved.
- `--reset-ui` resets `config.toml` and leaves the profile alone.
- Labels on the sky use the bundled Archivo instead of a system font.
- The window title shows only what is selected; the place, time, rate
  and accuracy notes moved to the site nameplate, and notices appear on
  screen.
- The window cannot be made smaller than 1024 × 640.

### Removed
- Constellation figures taken from Stellarium; Hipparchus will ship its
  own figures.
