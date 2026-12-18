<!--
Copyright (C) 2026 Shreyas
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Sky data format

`tools/pipeline/skydata.py build` writes these files into the sky-data folder
(`HIPPARCHUS_DATA_DIR`, `skydata/` in a dev checkout). The app reads them
with the `sky-catalog` crate. Both sides must change together; bump the
version number when the binary layout changes.

## stars.bin

Little-endian. A 64-byte header, then one 40-byte record per star, sorted
by V magnitude, brightest first.

### Header

| Offset | Type      | Field                                         |
|-------:|-----------|-----------------------------------------------|
| 0      | 8 bytes   | magic `HIPSTARS`                              |
| 8      | u32       | format version, currently 1                   |
| 12     | u32       | record size, 40                               |
| 16     | u32       | number of records                             |
| 20     | u32       | flags, 0                                      |
| 24     | f64       | epoch of the positions, Julian year (2000.0)  |
| 32     | 32 bytes  | source, ASCII, zero padded                    |

### Record

| Offset | Type      | Field                                                     |
|-------:|-----------|-----------------------------------------------------------|
| 0      | 3 × f32   | ICRS unit vector at the epoch                             |
| 12     | f32       | Johnson V magnitude                                       |
| 16     | 3 × f32   | proper motion as a tangent vector, radians per Julian year |
| 28     | f32       | B−V colour index                                          |
| 32     | u32       | Hipparcos (HIP) number                                    |
| 36     | f32       | parallax, milliarcseconds; NaN if unknown                 |

The position at another time is `normalize(dir + vel · years)`, with
`years` counted from the epoch. That ignores radial velocity and
perspective acceleration, which matter only for a few nearby fast stars
over many centuries.

Records are laid out so the first 32 bytes can be uploaded straight into a
GPU vertex buffer, but the app currently repacks them (colour is
precomputed per star).

### How it is made

Source: the Hipparcos main catalogue (ESA 1997, CDS I/239), fetched from
VizieR. Positions are ICRS at epoch J1991.25; the pipeline moves them to
J2000.0 with the catalogue proper motions. The 263 entries without an
astrometric solution use the catalogue's approximate sexagesimal position.
Where B−V is missing, it is estimated from the spectral class. One entry
without a magnitude is dropped.

## star_names.tsv

UTF-8, tab-separated, `#` starts a comment line: `hip<TAB>name`. From the
IAU Catalog of Star Names (WGSN), CC BY 4.0. Only stars present in
`stars.bin` are written.

## constellations.tsv

UTF-8, tab-separated, `#` comments. The 88 constellations and the
figures made for Hipparchus, built from `data/constellations.tsv` in the
repository (see [constellations.md](constellations.md)). Two kinds of
row; a constellation's `name` row comes before its `line` rows:

- `name<TAB>abbreviation<TAB>name<TAB>genitive<TAB>meaning`: the IAU
  abbreviation, name and genitive, and what the figure shows
  (`name	Ori	Orion	Orionis	the hunter`).
- `line<TAB>abbreviation<TAB>HIP HIP …`: one connected run of the
  figure, at least two stars; a figure usually has several.

The app refuses the whole file on any malformed row, and then draws no
figures.

## boundaries.tsv

UTF-8, tab-separated, `#` comments. The IAU constellation boundaries
(Delporte 1930) at the mean equator and equinox of B1875, all angles in
degrees. From Roman 1987 (CDS VI/42); the pipeline checks that every
corner of Davenhall and Leggett 1989 (CDS VI/49) lies on a boundary.

- `zone<TAB>RA low<TAB>RA up<TAB>Dec low<TAB>abbreviation`: Roman's
  table, in order of declination, north first. A position belongs to the
  first zone with `Dec ≥ Dec low` and `RA low ≤ RA < RA up`; the last zone
  covers the south pole, so every position finds one.
- `edge<TAB>RA1<TAB>Dec1<TAB>RA2<TAB>Dec2<TAB>left<TAB>right`: a boundary
  arc along a meridian (equal RA) or a parallel (equal Dec), found by
  walking the zone table cell by cell. `left` is the constellation west
  of a meridian arc or south of a parallel, `right` the other.

To find a constellation, the app precesses a position (ICRS, the star's
catalogue place at the date) to B1875 with the IAU 2006 model and reads
the zones. Arcs are drawn the same way, a parallel as points close
enough that the great circles between them stay within 2″ of it.

## designations.tsv

UTF-8, tab-separated, `#` comments:
`hip<TAB>Bayer<TAB>Flamsteed<TAB>abbreviation`, either designation
possibly empty. From Kostjuk 2002 (CDS IV/27A), for stars present in
`stars.bin`. Bayer letters are written as the catalogue abbreviates them
(`alf`, `alf02` for α², `b`, and variable-star names such as `RR`), with
`mu`, `nu` and `xi` for the catalogue's `mu.`, `nu.` and `ksi`.

## deepsky.tsv

UTF-8, tab-separated, `#` comments, then a header line naming the
columns: `id`, `type`, `ra`, `dec`, `major`, `minor`, `pa`, `vmag`,
`bmag`, `surface`, `hubble`, `constellation`, `messier`, `names`,
`aliases`. One row per galaxy, cluster or nebula, brightest first.

- `id`: the designation as people write it (`NGC 224`, `IC 434`,
  `Mel 22`).
- `type`: OpenNGC's code (`G` galaxy, `GPair`, `GTrpl`, `GGroup`, `OCl`
  open cluster, `GCl` globular cluster, `*Ass` association, `Cl+N`
  cluster with nebula, `PN` planetary nebula, `Neb`, `HII`, `EmN`, `RfN`,
  `SNR`, `DrkN`, and `*`, `**`, `Other` for the few Messier or named
  objects of those kinds).
- `ra`, `dec`: J2000 degrees. `major`, `minor`: axes in arcminutes.
  `pa`: position angle of the major axis, degrees from north through
  east. `vmag`, `bmag`: visual and blue magnitudes. `surface`: mean
  surface brightness, magnitudes per square arcsecond. `hubble`: a
  galaxy's Hubble type. Any of these may be empty when unknown.
- `constellation`: IAU abbreviation. `messier`: 1 to 110, or empty.
- `names`, `aliases`: common names and other designations, separated by
  `|`, for labels and search.

Made by `tools/pipeline/deepsky.py` from OpenNGC (Mattia Verga and
contributors), pinned to a release and checked against SHA-256 sums.
Duplicate entries become aliases of the object they repeat; entries
marked non-existent, and single and double stars that are neither
Messier objects nor named, are left out; common names that are a star's
name or Bayer designation are dropped, because the star's label carries
them. The file is under OpenNGC's licence, CC BY-SA 4.0, and says so in
its header. The reader refuses the whole file if any row is malformed or
out of range.

Six small galaxies round the Milky Way that OpenNGC leaves out (the
Sagittarius, Canis Major, Draco, Ursa Minor and Carina dwarf galaxies,
and Leo II) are added from `data/local_group.tsv`, which keeps
McConnachie's values (AJ 144, 4, 2012) as published. Their size is twice
the half-light radius along the major axis, and their surface brightness
the central one, made blue by adding 0.8, the colour the app takes for
galaxies, as OpenNGC's are blue. Canis Major has no size or magnitude: it
is a thin crowd of stars behind the Milky Way's disc, and whether it is a
galaxy is still argued. One the pipeline finds already in OpenNGC stops
the build.

## earth_orientation.tsv

UTF-8, tab-separated, `#` comments. From the IERS: `Leap_Second.dat` and
Bulletin A (`finals2000A.all`), which includes about a year of
predictions.

- `leap<TAB>MJD<TAB>TAI−UTC`: the leap-second table, ascending; each value
  applies from 0h UTC of that MJD.
- `MJD<TAB>x_p<TAB>y_p<TAB>UT1−UTC<TAB>flag`: one row per day at 0h UTC,
  consecutive. Polar motion in arcseconds, UT1−UTC in seconds, flag `I`
  for measured or `P` for predicted.

The app interpolates linearly between days, carrying UT1−UTC across leap
seconds. Outside the table it uses the Delta T model in `sky-core`.

## de440s.bsp

JPL's DE440 planetary and lunar ephemeris (Park and others, 2021) in
NAIF's SPK format, exactly as JPL publishes it, covering 1849-12-26 to
2150-01-22 TDB. `sky-ephem` reads it directly (`Spk`), following NAIF's
"DAF Required Reading" and "SPK Required Reading": little-endian DAF,
Chebyshev segments of type 2 (and 3) in the J2000 frame, which for DE440
is aligned with the ICRF. It holds 14 segments: the barycentres of the
planetary systems and the Sun relative to the solar-system barycentre,
the Earth and Moon relative to the Earth-Moon barycentre, and the
(zero) offsets of Mercury and Venus from their barycentres.

The pipeline checks the header and segment list after download and
records the file's size, SHA-256 and coverage in `manifest.json`. Without
the file the app runs without the Sun, Moon and planets, and takes the
Earth's orbit from mean elements (0.02″ in aberration).

## moons.bin

The major moons of Jupiter (Io, Europa, Ganymede, Callisto), Saturn
(Mimas, Enceladus, Tethys, Dione, Rhea, Titan, Hyperion, Iapetus), Uranus
(Miranda, Ariel, Umbriel, Titania, Oberon) and Neptune (Triton), from 1950
to 2100. The pipeline (`tools/pipeline/moons.py`) reads JPL's satellite
ephemerides (JUP365, SAT441, URA184, NEP098, from NASA NAIF) in part, by
HTTP range requests, and fits again each moon's position relative to its
planet's centre, and each planet's centre relative to its system's
barycentre (DE440 gives only the barycentre), to within 5 km of JPL at
every point tested.

Little-endian. A 64-byte header: `HIPMOONS`, the version (u32, 1), the
number of entries (u32), the first and last Julian dates covered (f64,
TDB), then zeros. Then one 40-byte entry per stretch of records: the NAIF
code of the body (u32: 501 Io and so on, or 599, 699, 799, 899 for a
planet's centre), the code it is measured from (u32: the planet's centre,
or the barycentre 5, 6, 7, 8), the start of the first record (f64, TDB
Julian date), the length of each record in days (f64), the number of
records (u32), the number of Chebyshev coefficients per component (u32, 1
to 32), and the byte offset of its data (u64). The data are, per record,
the coefficients for x, then y, then z (f32, km, ICRF). Within a record of
length L starting at t0, a time t maps to 2 (t − t0) / L − 1 in [−1, 1].
A body may have several entries (the test excerpt holds a few days around
each test date).

`sky-ephem` refuses the whole file if any table, offset or number is
wrong. Without it the planets are drawn at their barycentres (Jupiter up
to 0.07″ off) and without moons.

## milkyway.png

The glow of the Milky Way, from NASA's *Deep Star Maps 2020*: the version
without the Hipparcos and Tycho stars, which Hipparchus draws itself, so
only the light of fainter stars is left. Built by
`tools/pipeline/milkyway.py` from `milkyway_2020_4k.exr` (pinned by
SHA-256): smoothed by a Gaussian of one pixel, and scaled so that a linear
value of 0.8 is 20.3 magnitudes per square arcsecond in V, the star clouds
of Sagittarius (Leinert and others 1998). An 8-bit sRGB PNG, 4096 × 2048,
plate carrée in ICRS: rows from declination +90° down, columns from right
ascension 180° at the left through 0° in the middle to 180° at the right
(right ascension increases to the left). It has the maps' checks. Without
it the night sky has no Milky Way.

## photos.tsv and photos/

Photographs of galaxies, clusters and nebulae, from the image archives of
ESO, NSF NOIRLab and ESA/Hubble (CC BY 4.0), listed in
`data/deepsky_photos.tsv` and built by `tools/pipeline/photos.py`. Each is
an 8-bit sRGB PNG in `photos/`, named by the archive's id for it
(`eso0926a.png`), at most 1024 pixels on its longer side, in linear light
before encoding, with its sky background taken off and its brightest 0.2%
at 0.95.

`photos.tsv` has one row per photo, tab-separated, after `#` comments and a
header:

| Column | Meaning |
|---|---|
| image | the archive's id; the PNG is `photos/<image>.png` (lower-case letters, digits and hyphens only) |
| object | the object it shows, as `deepsky.tsv` names it |
| width, height | the PNG's size, pixels |
| ra, dec | the tangent point of its gnomonic projection, ICRS degrees |
| cx, cy | where the tangent point is in the image, pixels from its top-left corner |
| m00 m01 m10 m11 | degrees on the tangent plane (east, north) per pixel (right, down): a pixel at (x, y) lies at east = m00 (x − cx) + m01 (y − cy), north = m10 (x − cx) + m11 (y − cy) |
| surface | the mean surface brightness to show the object at, V magnitudes per square arcsecond, over the part of its catalogue ellipse in the frame |
| stretch | the power each pixel's linear luminance (0 to 1) is taken to, undoing the stretch the photo was published with |
| mean | the mean of that over the same part of the ellipse |
| credit, licence, page | the archive's credit, read from the image file; its licence; the archive's page for it |

Where a photo lies comes from the Astronomy Visualization Metadata in the
archive's file, under the FITS conventions (pixel (1, 1) the centre of the
bottom-left pixel; the rotation is CROTA2), then fitted to the brightest
Gaia DR3 stars over the frame (Hipparcos stars for frames wider than 1.4°)
by at most a small turn, scale and shift; the stars must then land within
1.5 pixels of the photo's own, the median over up to 20. The surface
brightness is the object's magnitude (the brighter of V and B, where V is
the fainter) spread over the part of its ellipse in the frame, taking all
of its light to be there; an open cluster's photo, whose stars Hipparchus
draws itself, is shown at 22 magnitudes per square arcsecond. The app
reads every row it can use and skips the rest with a warning; without the
file each object is a chart symbol.

## maps/

Surface maps of the Moon and planets, one PNG each (`moon.png`,
`mercury.png`, `mars.png`, `jupiter.png`, `saturn.png`, `pluto.png`; a body without one
is drawn as a plain shaded disc). All share one layout, whatever their source: simple
cylindrical, twice as wide as tall (64 to 8192 pixels wide), 8-bit sRGB,
rows from planetocentric latitude +90° at the top to −90° at the bottom,
east longitude increasing to the right from −180° at the left edge (0° in
the middle). The pipeline (`tools/pipeline/maps.py`) turns, resizes (in
linear light) and checks each source, and records its credit, licence and
SHA-256 in `manifest.json`.

Mercury's map is MESSENGER's grey global basemap, tinted with Mercury's
overall colour. Pluto's map is New Horizons' grey global mosaic, tinted with Pluto's
overall colour; what New Horizons did not see (most of the south) has
Pluto's average brightness. The pipeline finds Sputnik Planitia in it and
stops if the plain is not near 175° E.

Longitudes follow the IAU 2015 rotation models, with one exception:
Jupiter's clouds drift against its interior's rotation, so its map is
centred on the Great Red Spot, and the app turns it with System II and
places the spot at its published longitude of the day.

`sky-catalog` refuses a map that is not a PNG of that shape before
decoding its pixels; the renderer averages its mip levels in linear light
and scales it by its mean luminance, so the map shades the disc without
changing the body's brightness, which comes from its magnitude.

## places.tsv

Towns and cities for finding a place by name, from GeoNames (CC BY 4.0),
built by `tools/pipeline/places.py` (`skydata.py places`). UTF-8 text, one
record a line, fields separated by tabs. The first line names the format:
`# Hipparchus places, format 1`, then the credit; other lines starting with
`#` are comments. Records come in this order, and each refers only to those
before it:

| Kind | Fields |
|---|---|
| `C` | country: ISO 3166 two-letter code, three-letter code, name |
| `R` | region (state, province), numbered from 0 in order: country code, name (empty for places in no region) |
| `Z` | time zone, numbered from 0 in order: its IANA name |
| `P` | place: name, region number, latitude and longitude (degrees, four decimals, north and east positive), height above sea level (whole metres, -500 to 9000), time zone number, population, other names separated by `;` |

Places come largest first. A name is one line of at most 60 characters;
a place has at most 16 other names. Where GeoNames measured no height, it
comes from the SRTM or GTOPO30 elevation model, and 0 where that has none
(the sea). `sky-catalog` refuses the file if any record breaks these rules,
and reads it on its own thread the first time the place search is wanted.

## manifest.json

What was built, when, from which sources, with counts, checksums and the
licence and attribution of each third-party file. Anyone redistributing
the built data must keep those attributions.
