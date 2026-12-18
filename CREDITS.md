<!--
Copyright (C) 2026 Shreyas
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Credits and licences

Hipparchus is built on the work of many people and institutions: the
catalogues, measurements, maps, photographs, methods, software and fonts
below. This list credits every one, with the licence it is used under.

Hipparchus is licensed under GPL-3.0-or-later. The software and fonts
below are used under licences compatible with that. Some star data are
not: ESA distributes the Hipparcos, Tycho and Gaia catalogues under
CC BY-NC 3.0 IGO, which allows non-commercial use only (see
[ESA's star catalogues](#esas-star-catalogues)). They are separate data
files that the program reads, and they keep ESA's licence; the GPL does
not cover them. `cargo deny check licenses` enforces
the list of allowed licences for Rust crates (see `deny.toml`) on every
change.

## Rust crates

Direct dependencies:

| Crate | Version | Licence | Why |
|---|---|---|---|
| wgpu | 31.0.1 | MIT OR Apache-2.0 | GPU access on Vulkan, Direct3D 12 and Metal |
| winit | 0.30.13 | Apache-2.0 | windows, input and the event loop |
| pollster | 1.0.3 | MIT OR Apache-2.0 | waits on wgpu's async setup calls |
| bytemuck | 1.25.2 | Zlib OR Apache-2.0 OR MIT | safe casts of GPU structs to bytes |
| fontdue | 0.9.5 | MIT OR Apache-2.0 OR Zlib | rasterises label glyphs |
| png | 0.18.1 | MIT OR Apache-2.0 | writes screenshots, reads the logo |
| egui | 0.38.0 | MIT OR Apache-2.0 | the interface's widgets and layout (no bundled fonts) |
| egui-winit | 0.38.0 | MIT OR Apache-2.0 | keyboard, mouse, clipboard and text input into egui |
| jiff | 1.1.1 | Unlicense OR MIT | time zones and their daylight-saving rules |
| windows | 0.62.2 | MIT OR Apache-2.0 | Windows' location service, for Find my location, and its HTTP client, for the update check (Windows builds only) |
| rodio | 0.23.0 | MIT OR Apache-2.0 | plays the background music, with the lewton Ogg Vorbis decoder (Windows builds only for now) |
| toml_edit | 0.25.21 | MIT OR Apache-2.0 | reads and writes the settings files, keeping comments |
| thiserror | 2.0.21 | MIT OR Apache-2.0 | error types in library crates |
| anyhow | 1.0.105 | MIT OR Apache-2.0 | error reporting in the app |

With their own dependencies, the Windows build uses 150 third-party
crates. Every one is under MIT, Apache-2.0, Zlib, BSD-2-Clause,
BSD-3-Clause, ISC, 0BSD, Unicode-3.0 or BSL-1.0 (clipboard-win and
error-code, for copy and paste on Windows), or a choice that includes one
of these. egui's own wgpu painter is not used: the app draws egui's output
itself, so its wgpu version is never held back. The full list with
licence texts is generated for each release with `cargo about` and shipped
in the installer.

Fuzzing only (not shipped): libfuzzer-sys (MIT OR Apache-2.0 OR NCSA).

## Installer

The Windows installer is built with [Inno Setup](https://jrsoftware.org/isinfo.php), by
Jordan Russell and Martijn Laan, under the Inno Setup License (free to use and
redistribute, keeping its copyright notice); its setup and uninstall code is part of
every installer. The Microsoft Store package is built with the Windows SDK's
MakeAppx and MakePri.

## Python (data pipeline, not shipped)

The pipeline uses the Python standard library (PSF licence). The
reference values for the accuracy tests are generated with pyerfa
(BSD-3-Clause, the Python interface to ERFA) and NumPy (BSD-3-Clause),
and fetched from JPL Horizons (NASA JPL, public) for the Sun, Moon and
planets. `tests/golden/de440_excerpt.bsp` holds a few records of DE440 so
the tests run offline. The figure charts
(`tools/pipeline/figure_chart.py`, for checking constellation figures by
eye) use Pillow (MIT-CMU). `tools/pipeline/fonts.py`, which makes the
bundled font files, uses fontTools (MIT). The surface maps
(`tools/pipeline/maps.py`) use Pillow and NumPy; the moons
(`tools/pipeline/moons.py`) use NumPy; the Milky Way
(`tools/pipeline/milkyway.py`) uses NumPy, Pillow and OpenEXR (BSD-3-Clause). The catalogues are fetched through
the VizieR service of the CDS, Strasbourg.
DuckDB (MIT), Polars (MIT) and PyArrow (Apache-2.0) are added with the
Gaia tiling step.

## Fonts

In `assets/fonts/`, each with its licence file (`OFL-*.txt`), made from
the Google Fonts repository by `tools/pipeline/fonts.py`, which checks
each source file against a pinned SHA-256:

| Font | Designer | Licence | Used by | File |
|---|---|---|---|---|
| Marcellus SC | Astigmatic | SIL Open Font License 1.1, Reserved Font Name "Marcellus" | Alidade: nameplates, titles | unmodified |
| Archivo | Omnibus-Type | SIL Open Font License 1.1 | Alidade: keys, labels, numbers, text, names on the sky | fixed cuts of the variable font at 80% and 100% width, regular weight; the 80% cut has tabular figures by default |
| Noto Sans | the Noto Project Authors | SIL Open Font License 1.1 | Greek letters and superscript digits in designations | an 80% width cut holding only those |

The modified cuts are renamed ("Archivo80 Hipparchus" and so on) and stay
under the OFL. Marcellus reserves its name, so it is never modified.

For the later themes: Alegreya, Alegreya Sans and Alegreya Sans SC
(Huerta Tipográfica) for Plate, and B612 and B612 Mono (Airbus, Intactile
DESIGN) for Console, all under the SIL Open Font License 1.1.

## Data

Downloaded and converted by the pipeline; not stored in this repository,
except `tests/golden/boundaries.tsv`, the pipeline's boundary file kept
for the tests. Built data packs carry these credits in their
`manifest.json`.

| Data | Source | Licence or terms | Status |
|---|---|---|---|
| Hipparcos main catalogue | ESA 1997, ESA SP-1200, via CDS VizieR (I/239) | CC BY-NC 3.0 IGO, credit ESA; see [ESA's star catalogues](#esas-star-catalogues) | in use |
| IAU Catalog of Star Names | IAU Working Group on Star Names | CC BY 4.0 | in use |
| Tycho-2 | Høg and others 2000, via CDS VizieR (I/259) | no licence of its own; CDS asks for credit; may fall under ESA's CC BY-NC 3.0 IGO; see [ESA's star catalogues](#esas-star-catalogues) | planned |
| Gaia DR3 | ESA/Gaia/DPAC; Gaia Collaboration, Vallenari and others 2023, A&A 674, A1; via ESA's Gaia archive (gea.esac.esa.int), or CDS VizieR (I/355) | CC BY-NC 3.0 IGO, credit ESA/Gaia/DPAC; see [ESA's star catalogues](#esas-star-catalogues) | in use by the pipeline only, to check where each photograph lies (the brightest stars over each, kept in `raw/`, never shipped); planned as star packs |
| IAU constellation boundaries (Delporte 1930) | Roman 1987, via CDS VizieR (VI/42); checked against Davenhall and Leggett 1989 (VI/49) | free use with credit | in use |
| Bayer and Flamsteed designations | Kostjuk 2002, HD-DM-GC-HR-HIP-Bayer-Flamsteed Cross Index, via CDS VizieR (IV/27A) | free use with credit | in use |
| OpenNGC (release v20260501) | Mattia Verga and contributors, github.com/mattiaverga/OpenNGC | CC BY-SA 4.0; the derived `deepsky.tsv` is under the same licence and carries the credit | in use |
| Six small galaxies round the Milky Way that OpenNGC leaves out (the Sagittarius, Canis Major, Draco, Ursa Minor and Carina dwarf galaxies, and Leo II) | A. W. McConnachie, *The observed properties of dwarf galaxies in and around the Local Group*, AJ 144, 4 (2012), via CDS VizieR (J/AJ/144/4); their catalogue names checked in SIMBAD (CDS) | free use with credit; the values, as published, are in `data/local_group.tsv`, and `deepsky.tsv` carries the credit | in use |
| DE440 (`de440s.bsp`, 1849 to 2150) | NASA Jet Propulsion Laboratory; Park, Folkner, Williams and Boggs 2021 | US government work, public | in use |
| DE441 (13,200 BC to AD 17,191) | NASA Jet Propulsion Laboratory | US government work, public | planned |
| IERS leap seconds and Earth orientation (Bulletin A) | IERS | free use | in use |
| IAU 2000A nutation series, IERS Conventions (2010) tables 5.3a and 5.3b | IERS | free use; compiled into `sky-core` as a generated table | in use |
| Keplerian elements for approximate positions of the major planets, table 1 (the Earth-Moon barycentre) | E. M. Standish, NASA JPL Solar System Dynamics | published constants, cited in `sky-core` | in use, when no ephemeris covers the date |
| GeoNames towns and cities (`places.tsv`, from `cities500`, `alternateNamesV2`, `admin1CodesASCII` and `countryInfo`, as of the day fetched; the date and checksums are in `manifest.json`) | GeoNames, geonames.org; changed by the pipeline: places marked historical, abandoned or destroyed left out, other names kept in English and the country's own languages in Latin script, coordinates rounded to 0.0001° | CC BY 4.0; `places.tsv` carries the credit | in use |
| IANA time zone database | IANA, through jiff (bundled as jiff-tzdb on Windows; the system's copy elsewhere) | public domain | in use |
| Copernicus DEM | European Union, ESA | free with attribution | planned |
| SRTM | NASA | public | planned |
| VIIRS night lights | Earth Observation Group, Colorado School of Mines | CC BY 4.0 | planned |
| Milky Way glow (`milkyway.png`, from `milkyway_2020_4k.exr`) | NASA/Goddard Space Flight Center Scientific Visualization Studio, Deep Star Maps 2020 (Ernie Wright), made from Gaia DR2 (ESA/Gaia/DPAC), Tycho-2 and Hipparcos-2; changed by the pipeline: smoothed by one pixel and scaled to a surface brightness | NASA work, public domain; the Gaia DR2 data it is made from are under CC BY-NC 3.0 IGO (credit ESA/Gaia/DPAC); whether that licence reaches the map is asked of ESA | in use |
| Moon map (`maps/moon.png`, from `lroc_color_poles_4k.tif`) | NASA's Scientific Visualization Studio, CGI Moon Kit; LRO LROC WAC colour | public domain (NASA); credit NASA's Scientific Visualization Studio | in use |
| Mars map (`maps/mars.png`) | NASA/JPL/USGS Astrogeology Science Center: Viking MDIM 2.1 colorized global mosaic, sampled by the pipeline | public domain | in use |
| Mercury map (`maps/mercury.png`) | NASA/Johns Hopkins University Applied Physics Laboratory/Carnegie Institution of Washington (MESSENGER MDIS); USGS Astrogeology Science Center, Mercury global basemap at low incidence angles (LOI, 166 m a pixel), sampled by the pipeline and tinted with Mercury's overall colour | public domain | in use |
| Pluto map (`maps/pluto.png`) | NASA/Johns Hopkins University Applied Physics Laboratory/Southwest Research Institute (New Horizons LORRI and MVIC); USGS Astrogeology Science Center, Pluto global mosaic of July 2017 (300 m a pixel), sampled by the pipeline and tinted with Pluto's overall colour | public domain | in use |
| Jupiter map (`maps/jupiter.png`) | NASA/JPL/Space Science Institute: Cassini, PIA07782 (December 2000) | public domain (NASA) | in use |
| Saturn map (`maps/saturn.png`) | Solar System Scope (INOVE), based on NASA imagery, solarsystemscope.com/textures | CC BY 4.0 | in use |
| Saturn's rings (radii, gaps, optical depths, albedos) | NASA's Saturnian Rings Fact Sheet (NSSDCA) | published facts, compiled into `sky-ephem` | in use |
| Rotation of the Sun, Moon and planets (IAU 2015) | IAU WGCCRE, Archinal and others 2018, as NASA NAIF gives them in `pck00011.tpc` | published constants, compiled into `sky-ephem` | in use |
| Moons of Jupiter, Saturn, Uranus and Neptune (`moons.bin`) | NASA JPL satellite ephemerides JUP365, SAT441, URA184, NEP098 (Jacobson and others), via NASA NAIF; refitted to within 5 km by the pipeline | US government work, public | in use |
| Moon sizes and brightness | IAU WGCCRE mean radii (Archinal and others 2018); absolute magnitudes V(1,0) and the Galilean moons' phase laws as JPL Horizons gives them | published facts, compiled into `sky-core` | in use |
| Great Red Spot longitude and drift | Sky & Telescope's transit model from JUPOS measurements | a published fact, compiled into `sky-ephem` | in use |
| Photographs of 31 galaxies, clusters and nebulae (`photos/*.png`, `photos.tsv`) | the image archives of ESO, NSF NOIRLab and ESA/Hubble; each one's credit in the table below | CC BY 4.0; changed by the pipeline as listed below | in use |
| Minor Planet Center orbits | IAU Minor Planet Center | free use with credit | planned |
| JPL Small-Body Database | NASA JPL | public | planned |

### ESA's star catalogues

ESA distributes the Hipparcos and Tycho catalogues, and the Gaia data,
under the Creative Commons Attribution-NonCommercial 3.0 IGO licence
(https://creativecommons.org/licenses/by-nc/3.0/igo/), as its pages say:
[Hipparcos and Tycho](https://www.cosmos.esa.int/web/hipparcos/catalogues)
and [Gaia](https://www.cosmos.esa.int/web/gaia-users/license). Anyone may
use and share them, with credit, for non-commercial purposes; other use
needs ESA's permission, from data.licences@esa.int.

- **Hipparcos** (in use): credit ESA. Hipparchus is free and is not sold,
  so it uses the catalogue within these terms.
- **Tycho-2** (planned): ESA's page does not name Tycho-2 itself. Its lead
  author, Erik Høg, told Debian in 2015 that no licence is required
  ([Debian, 2015](https://lists.debian.org/debian-wnpp/2015/09/msg00982.html)),
  and Debian and KStars ship it on that basis. CDS asks for credit.
- **Gaia** (planned as star packs): credit ESA/Gaia/DPAC.

Permission to redistribute processed subsets of all three, as optional
star packs, has been asked of ESA. No pack built from them is published
before ESA answers, and each pack will carry ESA's licence and credit in
its `manifest.json`.

Fetched by the app only when the user asks, and not redistributed:

| Data | Source | Terms |
|---|---|---|
| Weather forecasts | Open-Meteo | data CC BY 4.0; free API for non-commercial use |
| Satellite orbits (TLE) | CelesTrak | free public data |

### Photographs

Each photograph is under the Creative Commons Attribution 4.0 International
licence (https://creativecommons.org/licenses/by/4.0/), with the credit its
archive gives, read by the pipeline from the image file itself. The pipeline
refuses any image whose file does not say CC BY 4.0, or whose credit names
the Digitized Sky Survey. Changes made to each: resized to at most 1024
pixels, brought to linear light, its sky background taken off, brightened to
a common scale, written as PNG; the app unstretches it and scales it to its
object's surface brightness. `photos.tsv` carries each credit, licence and
archive page, and the app shows the credit in the object's nameplate.

Not yet used, and on record for the photo pack: the Pan-STARRS1 survey's
images are distributed under CC BY 4.0. The Pan-STARRS team in Hawai'i
confirmed this through the MAST archive help desk at STScI on
17 December 2026 (ticket INC0229193). Pan-STARRS1 and STScI will be
credited here, in the README and in each photo's nameplate when its images
are added.

| Object | Image | Credit |
|---|---|---|
| M42, the Orion Nebula | [heic0601a](https://esahubble.org/images/heic0601a/) (ESA/Hubble) | NASA, ESA, M. Robberto (Space Telescope Science Institute/ESA) and the Hubble Space Telescope Orion Treasury Project Team |
| M8, the Lagoon Nebula | [eso1403a](https://www.eso.org/public/images/eso1403a/) (ESO) | ESO/VPHAS+ team |
| M16, the Eagle Nebula | [eso0926a](https://www.eso.org/public/images/eso0926a/) (ESO) | ESO |
| M17, the Omega Nebula | [noao-02182](https://noirlab.edu/public/images/noao-02182/) (NOIRLab) | NOIRLab/NSF/AURA |
| M20, the Trifid Nebula | [noao-m20](https://noirlab.edu/public/images/noao-m20/) (NOIRLab) | Todd Boroson/NOIRLab/NSF/AURA |
| NGC 3372, the Carina Nebula | [noao0136a](https://noirlab.edu/public/images/noao0136a/) (NOIRLab) | CTIO/NOIRLab/NSF/AURA/N. Smith (University of Minnesota) |
| M31, the Andromeda Galaxy | [noao0001a](https://noirlab.edu/public/images/noao0001a/) (NOIRLab) | Bill Schoening, Vanessa Harvey/REU program/NOIRLab/NSF/AURA |
| M33, the Triangulum Galaxy | [eso1424a](https://www.eso.org/public/images/eso1424a/) (ESO) | ESO |
| M51, the Whirlpool Galaxy | [noao0124a](https://noirlab.edu/public/images/noao0124a/) (NOIRLab) | T.A.Rector and Monica Ramirez/NOIRLab/NSF/AURA |
| M83, the Southern Pinwheel | [opo0929c](https://esahubble.org/images/opo0929c/) (ESA/Hubble) | ESO |
| M104, the Sombrero Galaxy | [heic2506a](https://esahubble.org/images/heic2506a/) (ESA/Hubble) | ESA/Hubble & NASA, K. Noll |
| NGC 253, the Sculptor Galaxy | [noao-ngc253](https://noirlab.edu/public/images/noao-ngc253/) (NOIRLab) | T.A. Rector/University of Alaska Anchorage, T. Abbott and NOIRLab/NSF/AURA |
| Omega Centauri | [eso0844a](https://www.eso.org/public/images/eso0844a/) (ESO) | ESO |
| 47 Tucanae | [noao-02212](https://noirlab.edu/public/images/noao-02212/) (NOIRLab) | NOIRLab/NSF/AURA |
| M27, the Dumbbell Nebula | [noao-m27](https://noirlab.edu/public/images/noao-m27/) (NOIRLab) | REU program/NOIRLab/NSF/AURA |
| M57, the Ring Nebula | [noao-02678](https://noirlab.edu/public/images/noao-02678/) (NOIRLab) | Bill Schoening/NOIRLab/NSF/AURA |
| NGC 7293, the Helix Nebula | [eso0907a](https://www.eso.org/public/images/eso0907a/) (ESO) | ESO |
| The Rosette Nebula (NGC 2237) | [noirlab2424a](https://noirlab.edu/public/images/noirlab2424a/) (NOIRLab) | CTIO/NOIRLab/DOE/NSF/AURA. Image Processing: T.A. Rector (University of Alaska Anchorage/NSF NOIRLab), D. de Martin & M. Zamani (NSF NOIRLab) |
| The Tarantula Nebula (NGC 2070) | [tarantula](https://www.eso.org/public/images/tarantula/) (ESO) | ESO/IDA/Danish 1.5 m/R. Gendler, C. C. Thöne, C. Féron, and J.-E. Ovaldsen |
| M45, the Pleiades | [noao-m45](https://noirlab.edu/public/images/noao-m45/) (NOIRLab) | NOIRLab/NSF/AURA/T.A. Rector (University of Alaska Anchorage), R. Cool (University of Arizona) and WIYN |
| NGC 7000, the North America Nebula | [noao-n7000mosblock](https://noirlab.edu/public/images/noao-n7000mosblock/) (NOIRLab) | KPNO/NOIRLab/NSF/AURA/Adam Block |
| M1, the Crab Nebula | [noao-crab1](https://noirlab.edu/public/images/noao-crab1/) (NOIRLab) | Jay Gallagher (U. Wisconsin)/WIYN/NOIRLab/NSF |
| Centaurus A (NGC 5128) | [eso0315a](https://www.eso.org/public/images/eso0315a/) (ESO) | ESO |
| M81, Bode's Galaxy | [noao-m81](https://noirlab.edu/public/images/noao-m81/) (NOIRLab) | N.A.Sharp/NOIRLab/NSF/AURA |
| M82, the Cigar Galaxy | [noao-m82final](https://noirlab.edu/public/images/noao-m82final/) (NOIRLab) | KPNO/NOIRLab/NSF/AURA/Steve Peterson/ Katy Garmany |
| M101, the Pinwheel Galaxy | [heic0602a](https://esahubble.org/images/heic0602a/) (ESA/Hubble) | Image: European Space Agency & NASA. Acknowledgements: Project Investigators for the original Hubble data: K.D. Kuntz (GSFC), F. Bresolin (University of Hawaii), J. Trauger (JPL), J. Mould (NOAO), and Y.-H. Chu (University of Illinois, Urbana). Image processing: Davide De Martin (ESA/Hubble). CFHT image: Canada-France-Hawaii Telescope/J.-C. Cuillandre/Coelum. NOAO image: George Jacoby, Bruce Bohannan, Mark Hanna/NOAO/AURA/NSF |
| NGC 1300 | [noao-ngc1300](https://noirlab.edu/public/images/noao-ngc1300/) (NOIRLab) | Hillary Mathis/NOIRLab/NSF/AURA |
| NGC 4565, the Needle Galaxy | [noao-02286](https://noirlab.edu/public/images/noao-02286/) (NOIRLab) | NOIRLab/NSF/AURA |
| NGC 891 | [iotw2023a](https://noirlab.edu/public/images/iotw2023a/) (NOIRLab) | KPNO/NOIRLab/NSF/AURA. Acknowledgments: PI: M.T. Patterson (New Mexico State University). Image processing: Travis Rector (University of Alaska Anchorage), Mahdi Zamani & Davide de Martin |
| NGC 6302, the Butterfly Nebula | [heic0910h](https://esahubble.org/images/heic0910h/) (ESA/Hubble) | NASA, ESA and the Hubble SM4 ERO Team |
| NGC 1499, the California Nebula | [noao-n1499block](https://noirlab.edu/public/images/noao-n1499block/) (NOIRLab) | KPNO/NOIRLab/NSF/AURA/Adam Block |

## Published methods

Formulas and models the code follows, each cited where it is used:

| Method | Source | Used in |
|---|---|---|
| Earth orientation (IAU 2006/2000A), astrometry | IERS Conventions (2010); *Explanatory Supplement to the Astronomical Almanac* | `sky-core` (`earth`, `astrometry`), checked against ERFA |
| ΔT outside the IERS data | Espenak and Meeus 2006, after Morrison and Stephenson 2004 | `sky-core::time` |
| Refraction | Edlén's formula in the form of Birch and Downs 1994; R. M. Green, *Spherical Astronomy*; G. G. Bennett, Journal of Navigation 1982 | `sky-core::refraction` |
| Sky light | E. Bruneton, *Precomputed Atmospheric Scattering* (2008, revised 2017); S. Hillaire, *A Scalable and Production Ready Sky and Atmosphere Rendering Technique* (2020) | `sky-core::scattering`, `air.wgsl` |
| The eye's limit against the sky | B. E. Schaefer 1990 | `sky-core::scattering` |
| Airmass near the horizon | Rozenberg | `stars.wgsl` |
| Dark skies | J. E. Bortle's dark-sky scale (Sky & Telescope, 2001) | `sky-core::sky_quality` |
| The Milky Way's surface brightness | C. Leinert and others, *The 1997 reference of diffuse night sky brightness*, A&AS 127, 1 (1998) | `tools/pipeline/milkyway.py` |
| Star colours | Ballesteros 2012 (B−V to temperature); Kim and others 2002 (black-body colours) | `sky-core::color` |
| Planet magnitudes | A. Mallama and J. L. Hilton 2018 | `sky-ephem::physical` |
| The Moon's phase law | *Allen's Astrophysical Quantities* | `sky-ephem::physical` |
| Where a photograph lies on the sky | the Astronomy Visualization Metadata standard, version 1.2 (IVOA Note, 2011); E. W. Greisen and M. R. Calabretta 2002, A&A 395, 1061, and M. R. Calabretta and E. W. Greisen 2002, A&A 395, 1077 (FITS world coordinates: the CROTA2 convention and the gnomonic projection) | `tools/pipeline/photos.py`, `sky-catalog::photos`, `photos.wgsl` |
| Moonlight on the sky | K. Krisciunas and B. E. Schaefer, *A model of the brightness of moonlight*, PASP 103, 1033 (1991) | `sky-plan` (`seeing.rs`) |
| Rise, set and twilight | the almanac convention (34′ of refraction at the horizon, the Sun's 16′ semidiameter; twilights at 6°, 12° and 18°), as in the *Explanatory Supplement to the Astronomical Almanac*; checked against NASA JPL's Horizons | `sky-plan` |
| Worked examples for tests | J. Meeus, *Astronomical Algorithms* | tests |

## Constellation figures

Hipparchus ships its own constellation figures, made for this project and
licensed like the code: `data/constellations.tsv`, drawn by the rules in
[docs/constellations.md](docs/constellations.md). The constellation names,
genitives and abbreviations are the IAU's. No figures, textures or
sky-culture data from Stellarium or any other project are used.

## Engraving of Hipparchus

`assets/images/hipparchus-engraving.png`, shown in the About panel: a
19th-century wood engraving of Hipparchus at an observatory, by an unknown
artist, public domain by age. Changed for Hipparchus: converted to greys.
The app draws it in the theme's text colour, its light parts opaque.

## Logo

The Hipparchus logo and wordmark in `assets/brand/` are by Shreyas, as is
the program's icon made from the logo (`hipparchus.ico` and the window's
`hipparchus-icon-*.png`, drawn by `tools/pipeline/icon.py`).
The name Hipparchus as the name of this program, the logo, the wordmark
and the icon are not under the GPL: all rights are reserved. You may show
them unchanged to refer to Hipparchus itself, as in an article, a review or
a link to the project. A changed version of the program must not be
published under the Hipparchus name or with this logo or icon: give it a
name and an icon of its own. Everything else stays under its own licence,
the code under the GPL; `tools/pipeline/icon.py` is code like the rest,
but the design it draws is reserved.

## Music

The background music, `assets/audio/hipparchus-ambient-loop.ogg` (a
64-second loop, Ogg Vorbis), was made by Shreyas for Hipparchus and is
built into the program. Terms for reusing it outside the project are to
be set by the author.
