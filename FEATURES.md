<!--
Copyright (C) 2026 Shreyas
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Features

Everything Hipparchus does today, in full. The [README](README.md) has the
highlights; [docs/settings.md](docs/settings.md) lists every setting, and
[CHANGELOG.md](CHANGELOG.md) what changed when.

## An accurate sky

- Star places within 0.02″ of the IAU's reference software: proper motion,
  parallax, the bending of starlight by the Sun, aberration and Earth
  orientation, all applied on the graphics card. Refraction for the air at
  your height, which you can turn off to see the airless sky.
- The Sun, Moon, planets and the dwarf planet Pluto from NASA JPL's DE440 ephemeris, checked against
  JPL Horizons: true sizes, phases lit from the right side, magnitudes, and
  discs flattened by refraction near the horizon.
- Pluto up close: with Pluto selected, zoom in until its disc, a tenth of an
  arcsecond across, fills the view and shows New Horizons' map of it, the
  bright heart of Sputnik Planitia turning into sight every 6.4 days.
- Zoom to a telescope's view, down to ten arcseconds across: the Moon's seas and
  craters turned with its libration, Mars's markings, Jupiter's belts with
  the Great Red Spot where it is today, and Saturn with its rings, the
  Cassini Division and the shadows of globe and rings, all turned as the
  IAU's rotation models say (checked against JPL Horizons to 0.02°).
  Jupiter and Saturn are drawn flattened, as they are.
- The major moons of Jupiter, Saturn, Uranus and Neptune from JPL's
  ephemerides: Jupiter's four moons dance around it, slip behind it, fade in
  its shadow and throw their own shadows on its clouds.
- Any date from 4713 BC to AD 9999, at any speed, forwards or backwards.

## Stars, constellations and the deep sky

- 118,217 stars from ESA's Hipparcos mission, with their real colours and
  the IAU's star names.
- All 88 constellations, with figures drawn for Hipparchus, the official IAU
  boundaries, and the Bayer and Flamsteed designations of their stars
  ("α Ori", "61 Cyg").
- 12,168 galaxies, star clusters and nebulae, drawn as chart symbols at their
  true size and tilt: OpenNGC's, including all 110 Messier objects, and six
  small galaxies round the Milky Way that it leaves out, among them the
  Canis Major and Sagittarius dwarf galaxies, the nearest to ours. Those too
  faint and spread out for any eye say that only photographs show them.
- **Search** at the top of the window, or press `/`: start typing any name,
  designation or catalogue number ("Betel", "alpha Orionis", "61 Cyg",
  "M31", "NGC 7000", "Orion Nebula", "Jupiter") and choose from a list that
  says what each one is and whether it is up now. The view glides there.
- Click or search anything for its nameplate: where it is, how bright, how
  far and how big, and a plain note on whether you can see it with your
  eyes, binoculars or a telescope from your sky. **Centre** turns the view
  to it, opening the view to show all of it. **Track** keeps it in the
  middle as the sky turns. **Visit** (`V`) goes close: a planet's disc
  across much of the view, a galaxy or nebula filling it, a star among its
  neighbours, and keeps it there. A visited planet, or the Moon, turns under
  a drag, lit from the front, to see its far side and poles, and **Spin**
  (`S`) turns it about its own axis, once in twenty seconds; **Real view**
  shows it again as the sky does. A stray click while following something
  keeps it followed.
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
- **The time bar** at the foot of the sky: run time forwards or backwards
  at 1, 2, 4 or 8 seconds, minutes, hours, days or years each second,
  pause it, step a day, or go to any date and time on its calendar. The
  stars go from 4713 BC to AD 9999; the Sun, Moon and planets from 1850
  to 2150 for now. Now brings back the present; K shows or hides the bar.

## A sky that looks like yours

- The Milky Way, from NASA's maps of 1.7 billion stars measured by Gaia: its
  star clouds and dark lanes of dust, as bright as they really are, so
  twilight, moonlight and town lights hide it as they do outdoors.
- Photographs of thirty-one of the finest nebulae, galaxies and clusters, from
  ESO, NOIRLab and ESA/Hubble, laid on the sky at their true place, size and
  angle, each fitted to Gaia's stars, and as bright as the object itself:
  they fade in as you zoom toward them, and the sky's own light hides them
  as it does at the eyepiece.
- Every other galaxy, globular cluster and nebula glows as it would in a
  telescope, drawn from the catalogue's size, shape and brightness: a
  galaxy bright in its middle, a globular cluster a tight ball, a nebula
  an even haze, a planetary nebula a small disc.
- Daylight, twilight and moonlight from a physical model of the atmosphere,
  so the sky hides the stars exactly as the real one does.
- Your light pollution, as a Bortle class or the faintest star you can see,
  dims the sky the way a town does.
- **A first-run setup**: the first time it starts, a short card over the
  sky asks your name, where you watch from (found by Windows or by town),
  how well you know the sky, and how many stars you would like, with
  the star pack that suits you and your computer recommended, and
  whether to be told when updates are out. Skip it at any step; every
  answer can be changed in Settings, and "Run the setup again" (Settings,
  Profile) goes through it once more.
- **Told when updates are out**, only if you allow it: once a day it asks
  github.com which version is newest and which star packs are ready, and
  says so once, with a link to what is new. It sends only the version you
  have, and downloads nothing by itself.
- **Find my location**: Windows' own location service places you, usually
  within tens of metres, and the sky is shown from there. Only when you ask.
- **Find a place by name**, with no network: type a town or city in
  Settings, Profile (or click the place's name at the top left), and choose
  from 237,000 places from GeoNames ("Flagstaff", "Paris, Texas", "Bombay").
  Its coordinates, height and time zone are filled in, and the sky, the
  clock and Tonight move there.
- Local times in your time zone, with its daylight saving rules.

## On any computer

- **Graphics** (Settings, App): Automatic takes the fastest graphics the
  computer has, and draws in software when no graphics driver works, so
  Hipparchus always starts. A laptop can be told to use its built-in
  graphics instead, to run cooler and save the battery. `--gpu list` shows
  what there is.
- **Quality**: High draws the sky at the window's full resolution; Medium
  at 80% and Low at 60%, stretched to fit. Labels, panels and text stay
  sharp at any quality. Automatic chooses High for a graphics card, Medium
  for built-in graphics, Low for software drawing.
- Only the stars the view can show are drawn: in a wide view about 5,000
  of the 118,000, with the picture exactly the same.
- **Frame times** (F3): how many frames a second, on what graphics, at what
  quality.
- `--bench` draws the sky many times without a window and reports the time
  a frame takes, to measure any computer.

## An instrument you can make your own

- **About** (the key next to Settings): who Hipparchus was, with a
  19th-century engraving of him at his observatory; what this app shows
  and what it keeps private; its licence, the GNU GPL version 3 or later,
  with the full text to read; and the main sources of its data with
  their own licences.

- **Red night mode** (press `R`, or the Red key at the top): the whole
  screen, sky, panels and photographs alike, in dim red by its brightness,
  to keep your eyes dark-adapted at the telescope. Its brightness is a
  setting; the title bar turns dark and the mouse pointer red with it.
  Screenshots stay in colour.
- **Every shortcut in one card**: the Keys key at the top, or F1 or `?`.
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

## In pictures

<table>
  <tr>
    <td width="50%"><img src="docs/images/search.png" alt="The search list for 'orion': the constellation, the Orion Nebula and Orion's brightest stars, each with its height above the horizon"></td>
    <td width="50%"><img src="docs/images/nameplate.png" alt="The Orion Nebula selected, with its nameplate at the bottom right and its height through the night on the timeline"></td>
  </tr>
  <tr>
    <td><b>Find anything.</b> Type part of a name and choose: constellations, stars by name or designation, galaxies, clusters and nebulae by number or name, the Moon and planets, each with where it is now.</td>
    <td><b>What it is, and can you see it.</b> The nameplate gives the place, brightness and size, and says plainly whether your eyes, binoculars or a telescope will show it from your sky.</td>
  </tr>
  <tr>
    <td><img src="docs/images/settings.png" alt="The settings panel open beside the sky"></td>
    <td><img src="docs/images/deep-sky.png" alt="The Andromeda Galaxy and its neighbours drawn as chart symbols"></td>
  </tr>
  <tr>
    <td><b>Settings, beside the sky.</b> Every option has a live preview and a reset. Your profile holds your location, which Windows can find for you or you can find by name, and how dark your sky is.</td>
    <td><b>The deep sky.</b> The Andromeda Galaxy at its true size and tilt, with its companions; open clusters, nebulae and more galaxies around it. 12,000 objects, with more appearing as you zoom in.</td>
  </tr>
  <tr>
    <td><img src="docs/images/carina-nebula.png" alt="The Carina Nebula from Paranal Observatory: a photograph laid on the sky among the catalogue's stars"></td>
    <td><img src="docs/images/twilight.png" alt="Dusk to the south-west, with the first stars appearing"></td>
  </tr>
  <tr>
    <td><b>Among the finest.</b> The Carina Nebula from Paranal, one of thirty-one galaxies, clusters and nebulae photographed by ESO, NOIRLab and ESA/Hubble. Each fades in as you zoom toward it. Photo: CTIO/NOIRLab/NSF/AURA/N. Smith (University of Minnesota) (CC BY 4.0).</td>
    <td><b>A sky made of light.</b> The colours of day and twilight come from sunlight scattered by air, haze and ozone. Stars appear as the sky darkens behind each one, the brightest first.</td>
  </tr>
  <tr>
    <td><img src="docs/images/light-pollution.png" alt="The same moment from a dark site and from a city"></td>
    <td><img src="docs/images/red-night.png" alt="The whole window in dim red: the sky around Orion, the Tonight panel, the night timeline, the time bar and the Orion Nebula's nameplate"></td>
  </tr>
  <tr>
    <td><b>Your own sky.</b> Tell Hipparchus how dark your sky is, and it adds that light pollution: the faint stars fade and the bright ones remain, as they do outside.</td>
    <td><b>Red night mode.</b> Press R at the telescope and everything on screen turns dim red by its brightness, so your eyes stay adapted to the dark.</td>
  </tr>
</table>
