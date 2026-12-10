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

UTF-8, tab-separated, `#` comments: `abbreviation<TAB>name<TAB>HIP HIP …`.
Each line is one connected polyline of a constellation figure; a figure
usually spans several lines. The figures are made for Hipparchus and are
not built yet; until they exist the file is absent and no figures are
drawn.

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

## manifest.json

What was built, when, from which sources, with counts, checksums and the
licence and attribution of each third-party file. Anyone redistributing
the built data must keep those attributions.
