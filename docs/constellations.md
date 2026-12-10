<!--
Copyright (C) 2026 Shreyas
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Constellations

Hipparchus draws its own figures for the 88 constellations. They live in
[`data/constellations.tsv`](../data/constellations.tsv), are licensed like
the code, and are written from the stars themselves: no figure, line list
or sky culture from Stellarium or any other project is used.

## How the figures are drawn

1. **Trace the shape people learn to find**, with stars a suburban sky
   shows, to about magnitude 4.5; fainter only where a constellation has
   nothing brighter (Mensa, Microscopium).
2. **Draw the namesake where the stars allow**: Orion's shoulders, belt,
   legs, club and shield; the Scorpion's head and curled tail; the
   Swan's long neck and wings. Do not string faint stars together just
   to finish a picture.
3. **Stay inside the boundary.** A figure uses only its own stars, except
   two shared by tradition: Alpheratz (α And) closes the Square of
   Pegasus, and Elnath (β Tau) closes Auriga's pentagon.
4. **No crossing lines** and no segment drawn twice. The Southern Cross is
   the one figure whose lines cross.

## Editing a figure

Each constellation has a `name` row and one or more `line` rows, each a
connected run of stars:

```
name	Lyr	Lyra	Lyrae	the lyre
line	Lyr	eps1 alf zet1 bet gam del2 zet1
```

Stars are written as their Bayer letter (`alf`, `bet`, `gam1` for γ¹),
their Flamsteed number (`58`), or `HIP12345`, and belong to the
constellation of the line. A star of another constellation names it:
`alf.And`. The catalogues write the letters `alf bet gam del eps zet eta
the iot kap lam mu nu xi omi pi rho sig tau ups phi chi psi ome`.

Then:

```
python tools/pipeline/figure_chart.py Lyr --out charts   # needs Pillow
python tools/pipeline/skydata.py build
```

The chart shows the constellation's boundary, its stars to magnitude 6
with their letters and magnitudes (stars outside the boundary in grey),
and the figure, east to the left as on the sky. The build turns every
star into its HIP number and refuses the data, listing every problem,
when a star cannot be found, lies outside its constellation without
being named as shared, or when two lines cross.

## Boundaries and names

The boundaries are the IAU's (Delporte 1930), from Roman's table at the
equinox of 1875 (CDS VI/42), checked against Davenhall and Leggett's
corners (CDS VI/49). The names, genitives and abbreviations are the
IAU's; the meanings are plain English. The file formats are in
[skydata-format.md](skydata-format.md).
