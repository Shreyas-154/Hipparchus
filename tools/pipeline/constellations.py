# Copyright (C) 2026 Shreyas
# SPDX-License-Identifier: GPL-3.0-or-later
"""Constellations for the Hipparchus data: the IAU boundaries, the names,
and the figures drawn for Hipparchus.

Pure functions, text in and text out; skydata.py downloads the sources and
writes the files. The sources:

- VI/42 (Roman 1987): the IAU boundaries as a table of declination zones,
  equinox B1875. Every point of the sky belongs to the first zone that
  contains it, so the table both finds a position's constellation and,
  walked cell by cell, gives the boundary lines themselves.
- VI/49 (Davenhall and Leggett 1989): the boundary corners, B1875. Only
  used as an independent check: every corner must lie on a boundary.
- IV/27A (Kostjuk 2002): Bayer and Flamsteed designations by HIP number,
  so figures can be written as "alf bet gam" rather than numbers.
- data/constellations.tsv: the names and figures, written for Hipparchus.
"""
from __future__ import annotations

import math
import re
from collections import defaultdict
from dataclasses import dataclass

J2000_JD = 2_451_545.0
B1875_JD = 2_405_889.258_550_475  # Besselian epoch 1875.0
ARCSEC = math.pi / (180.0 * 3600.0)


# ============================================================================
# precession, the same model as sky-core's earth::precession_matrix
# ============================================================================

def _rot_x(a):
    s, c = math.sin(a), math.cos(a)
    return ((1.0, 0.0, 0.0), (0.0, c, s), (0.0, -s, c))


def _rot_y(a):
    s, c = math.sin(a), math.cos(a)
    return ((c, 0.0, -s), (0.0, 1.0, 0.0), (s, 0.0, c))


def _rot_z(a):
    s, c = math.sin(a), math.cos(a)
    return ((c, s, 0.0), (-s, c, 0.0), (0.0, 0.0, 1.0))


def _mul(a, b):
    return tuple(tuple(sum(a[i][k] * b[k][j] for k in range(3)) for j in range(3)) for i in range(3))


def _apply(m, v):
    return tuple(sum(m[i][k] * v[k] for k in range(3)) for i in range(3))


def precession_matrix(jd_tt: float):
    """J2000 mean equator to the mean equator of date, P03 (IERS 2010 eq. 5.40)."""
    t = (jd_tt - J2000_JD) / 36_525.0
    zeta = 2.650545 + t * (2306.083227 + t * (0.2988499 + t * (0.01801828 + t * (-0.000005971 + t * -0.0000003173))))
    z = -2.650545 + t * (2306.077181 + t * (1.0927348 + t * (0.01826837 + t * (-0.000028596 + t * -0.0000002904))))
    theta = t * (2004.191903 + t * (-0.4294934 + t * (-0.04182264 + t * (-0.000007089 + t * -0.0000001274))))
    return _mul(_mul(_rot_z(-z * ARCSEC), _rot_y(theta * ARCSEC)), _rot_z(-zeta * ARCSEC))


FRAME_BIAS = _mul(_mul(_rot_x(0.0068192 * ARCSEC), _rot_y(-0.0166170 * ARCSEC)), _rot_z(-0.0146 * ARCSEC))
ICRS_TO_B1875 = _mul(precession_matrix(B1875_JD), FRAME_BIAS)


def to_b1875(v) -> tuple[float, float]:
    """An ICRS unit vector as RA and Dec (degrees), mean equator and equinox B1875."""
    x, y, z = _apply(ICRS_TO_B1875, v)
    return math.degrees(math.atan2(y, x)) % 360.0, math.degrees(math.asin(max(-1.0, min(1.0, z))))


def from_spherical(ra_deg: float, dec_deg: float):
    a, d = math.radians(ra_deg), math.radians(dec_deg)
    return (math.cos(d) * math.cos(a), math.cos(d) * math.sin(a), math.sin(d))


def precess(ra_deg: float, dec_deg: float, from_jd: float, to_jd: float) -> tuple[float, float]:
    """Mean place from one equinox to another (for test positions)."""
    m = _mul(precession_matrix(to_jd), tuple(zip(*precession_matrix(from_jd))))
    x, y, z = _apply(m, from_spherical(ra_deg, dec_deg))
    return math.degrees(math.atan2(y, x)) % 360.0, math.degrees(math.asin(z))


# ============================================================================
# zones: which constellation contains a position
# ============================================================================

@dataclass(frozen=True)
class Zone:
    ra_low: float   # degrees, B1875
    ra_up: float
    dec_low: float
    cst: str


def parse_zones(rows) -> list[Zone]:
    zones = [Zone(round(float(r["RA_low"]) * 15.0, 6), round(float(r["RA_up"]) * 15.0, 6),
                  float(r["DE_low"]), r["const"].strip()) for r in rows]
    if len({z.cst for z in zones}) != 88:
        raise ValueError(f"zones name {len({z.cst for z in zones})} constellations, not 88")
    for a, b in zip(zones, zones[1:]):
        if b.dec_low > a.dec_low:
            raise ValueError(f"zones are not in order of declination at {b}")
    for z in zones:
        if not (0.0 <= z.ra_low < z.ra_up <= 360.0 and -90.0 <= z.dec_low <= 90.0):
            raise ValueError(f"implausible zone {z}")
    if zones[-1].dec_low != -90.0 or (zones[-1].ra_low, zones[-1].ra_up) != (0.0, 360.0):
        raise ValueError("the last zone must cover the south pole")
    return zones


def zone_lookup(zones: list[Zone], ra: float, dec: float) -> str:
    """The constellation at a B1875 position: the first zone that holds it."""
    ra %= 360.0
    for z in zones:
        if dec >= z.dec_low and z.ra_low <= ra < z.ra_up:
            return z.cst
    raise ValueError(f"no zone holds RA {ra}, Dec {dec}")


# ============================================================================
# boundary lines, walked from the zones
# ============================================================================

@dataclass(frozen=True)
class Edge:
    """A boundary arc in B1875: constant RA (a meridian) or constant Dec."""
    ra1: float
    dec1: float
    ra2: float
    dec2: float
    left: str   # west of a meridian arc, south of a declination arc
    right: str


def boundary_edges(zones: list[Zone]) -> list[Edge]:
    """Every place where the constellation changes, as merged arcs."""
    decs = sorted({z.dec_low for z in zones} | {-90.0, 90.0})
    ras = sorted({z.ra_low for z in zones} | {z.ra_up for z in zones} | {0.0, 360.0})
    mid_dec = [(a + b) / 2 for a, b in zip(decs, decs[1:])]
    mid_ra = [(a + b) / 2 for a, b in zip(ras, ras[1:])]
    cell = [[zone_lookup(zones, ra, dec) for ra in mid_ra] for dec in mid_dec]
    rows, cols = len(mid_dec), len(mid_ra)

    pieces: list[Edge] = []
    # Declination arcs: between a cell and the one north of it.
    for i in range(rows - 1):
        dec = decs[i + 1]
        for j in range(cols):
            south, north = cell[i][j], cell[i + 1][j]
            if south != north:
                pieces.append(Edge(ras[j], dec, ras[j + 1], dec, south, north))
    # Meridian arcs: between a cell and the one east of it, round through 0h.
    for j in range(cols):
        ra = ras[j + 1] % 360.0
        for i in range(rows):
            west, east = cell[i][j], cell[i][(j + 1) % cols]
            if west != east:
                pieces.append(Edge(ra, decs[i], ra, decs[i + 1], west, east))
    return _merge(pieces)


def _merge(pieces: list[Edge]) -> list[Edge]:
    """Joins pieces that continue each other along one line with the same sides."""
    out: list[Edge] = []
    for e in sorted(pieces, key=lambda e: (e.dec1 != e.dec2, e.dec1 if e.dec1 == e.dec2 else e.ra1,
                                           e.ra1 if e.dec1 == e.dec2 else e.dec1)):
        last = out[-1] if out else None
        if last and (last.left, last.right) == (e.left, e.right) and (last.ra2, last.dec2) == (e.ra1, e.dec1) \
                and (last.dec1 == last.dec2) == (e.dec1 == e.dec2):
            out[-1] = Edge(last.ra1, last.dec1, e.ra2, e.dec2, e.left, e.right)
        else:
            out.append(e)
    return out


def check_corners(zones: list[Zone], rows, step: float = 0.01) -> int:
    """Every VI/49 corner away from the poles must sit where constellations
    meet: the four points around it may not all fall in one constellation.
    Returns the number of corners checked."""
    checked = 0
    bad = []
    for r in rows:
        ra, dec = float(r["RAB1875"]), float(r["DEB1875"])
        if abs(dec) > 89.0:
            continue
        around = {zone_lookup(zones, ra + dr, dec + dd) for dr in (-step, step) for dd in (-step, step)}
        checked += 1
        if len(around) < 2:
            bad.append((ra, dec, r["cst"].strip()))
    if bad:
        raise ValueError(f"{len(bad)} VI/49 corners are not on a VI/42 boundary, e.g. {bad[:5]}")
    return checked


def boundaries_text(zones: list[Zone], edges: list[Edge]) -> str:
    lines = [
        "# Hipparchus constellation boundaries: the IAU boundaries (Delporte 1930),",
        "# mean equator and equinox B1875, degrees. From Roman 1987 (CDS VI/42),",
        "# checked against Davenhall and Leggett 1989 (CDS VI/49).",
        "# zone<TAB>RA low<TAB>RA up<TAB>Dec low<TAB>constellation: the first zone",
        "#   holding a position names its constellation.",
        "# edge<TAB>RA1<TAB>Dec1<TAB>RA2<TAB>Dec2<TAB>left<TAB>right: an arc of constant",
        "#   RA or Dec; left is west of a meridian arc, south of a declination arc.",
    ]
    lines += [f"zone\t{z.ra_low:.6f}\t{z.ra_up:.6f}\t{z.dec_low:.6f}\t{z.cst}" for z in zones]
    lines += [f"edge\t{e.ra1:.6f}\t{e.dec1:.6f}\t{e.ra2:.6f}\t{e.dec2:.6f}\t{e.left}\t{e.right}" for e in edges]
    return "\n".join(lines) + "\n"


# ============================================================================
# designations
# ============================================================================

@dataclass
class Designation:
    bayer: str      # "alf", "alf02", "A", "RR"; empty if none
    flamsteed: int  # 0 if none
    cst: str


def normal_bayer(s: str) -> str:
    """IV/27A writes "mu.", "nu.01" and "ksi"; Hipparchus writes "mu", "nu01", "xi"."""
    s = s.replace(".", "")
    return "xi" + s[3:] if s.startswith("ksi") else s


def parse_designations(rows, known_hip: set[int]) -> dict[int, Designation]:
    out: dict[int, Designation] = {}
    for r in rows:
        hip = r.get("HIP", "")
        if not hip or int(hip) not in known_hip:
            continue
        bayer, fl = normal_bayer(r.get("Bayer", "")), r.get("Fl", "")
        if not bayer and not fl:
            continue
        d = Designation(bayer, int(fl) if fl else 0, r["Cst"].strip())
        old = out.get(int(hip))
        # A HIP number can carry two HD entries (a double star); keep the
        # one with the fuller designation.
        if old is None or (not old.bayer and d.bayer):
            out[int(hip)] = d
    return out


def designations_text(designations: dict[int, Designation]) -> str:
    lines = ["# Hipparchus star designations, from Kostjuk 2002 (CDS IV/27A).",
             "# hip<TAB>Bayer letter (may be empty)<TAB>Flamsteed number (may be empty)<TAB>constellation"]
    for hip, d in sorted(designations.items()):
        lines.append(f"{hip}\t{d.bayer}\t{d.flamsteed or ''}\t{d.cst}")
    return "\n".join(lines) + "\n"


# ============================================================================
# names and figures
# ============================================================================

@dataclass
class Constellation:
    abbr: str
    name: str
    genitive: str
    meaning: str
    lines: list[list[int]]


# Figures whose lines may cross: the Southern Cross is two crossing bars.
CROSSING_ALLOWED = {"Cru"}

TOKEN = re.compile(r"^(?:(?P<hip>HIP\d+)|(?P<fl>\d+)|(?P<bayer>[A-Za-z]+\d*))(?:\.(?P<cst>[A-Za-z]{3}))?$")


def _bayer_key(s: str) -> str:
    """'alf2' and 'alf02' are the same letter."""
    s = normal_bayer(s)
    m = re.fullmatch(r"([A-Za-z]+)(\d*)", s)
    return f"{m.group(1)}{int(m.group(2)):02d}" if m and m.group(2) else s


def parse_figures(text: str, designations: dict[int, Designation], zones: list[Zone],
                  positions: dict[int, tuple[float, float, float]]) -> tuple[list[Constellation], list[str]]:
    """Reads data/constellations.tsv, resolves every star and checks it.
    Returns the constellations and every problem found; the build refuses
    any problem.

    A star must lie inside the constellation of its line, unless the token
    names another constellation ("alf.And" in Pegasus): those are the
    traditional shared stars."""
    canonical = {z.cst.upper(): z.cst for z in zones}
    by_name: dict[tuple[str, str], int] = {}
    for hip, d in designations.items():
        if d.bayer:
            by_name[(d.cst.upper(), _bayer_key(d.bayer))] = hip
        if d.flamsteed:
            by_name[(d.cst.upper(), str(d.flamsteed))] = hip

    cons: dict[str, Constellation] = {}
    errors: list[str] = []
    for n, raw in enumerate(text.splitlines(), 1):
        if not raw.strip() or raw.startswith("#"):
            continue
        cols = raw.split("\t")
        kind, abbr = cols[0], canonical.get(cols[1].upper()) if len(cols) > 1 else None
        if abbr is None:
            errors.append(f"line {n}: unknown constellation")
            continue
        if kind == "name" and len(cols) == 5:
            if abbr in cons:
                errors.append(f"line {n}: {abbr} named twice")
            cons[abbr] = Constellation(abbr, cols[2], cols[3], cols[4], [])
        elif kind == "line" and len(cols) == 3 and abbr in cons:
            hips = []
            for token in cols[2].split():
                m = TOKEN.match(token)
                if not m:
                    errors.append(f"line {n}: cannot read '{token}'")
                    continue
                home = (m.group("cst") or abbr).upper()
                if m.group("hip"):
                    hip = int(m.group("hip")[3:])
                elif m.group("fl"):
                    hip = by_name.get((home, m.group("fl")))
                else:
                    hip = by_name.get((home, _bayer_key(m.group("bayer"))))
                if hip is None or hip not in positions:
                    errors.append(f"line {n}: no star '{token}' in {home}")
                    continue
                inside = zone_lookup(zones, *to_b1875(positions[hip]))
                if inside.upper() != home:
                    errors.append(f"line {n}: '{token}' (HIP {hip}) lies in {inside}, not {home}")
                hips.append(hip)
            if len(hips) >= 2:
                cons[abbr].lines.append(hips)
        else:
            errors.append(f"line {n}: expected 'name' with 4 fields or 'line' with 2, after its name")
    missing = sorted(set(canonical.values()) - set(cons))
    if missing:
        errors.append(f"no name for {', '.join(missing)}")
    for c in cons.values():
        segments = [tuple(sorted(p)) for line in c.lines for p in zip(line, line[1:])]
        dupes = {s for s in segments if segments.count(s) > 1}
        if dupes:
            errors.append(f"{c.abbr}: segments drawn twice: {sorted(dupes)}")
        if any(a == b for a, b in segments):
            errors.append(f"{c.abbr}: a segment joins a star to itself")
        for i, (a, b) in enumerate(segments):
            for d, e in segments[i + 1:]:
                if {a, b} & {d, e} or c.abbr in CROSSING_ALLOWED:
                    continue
                if _arcs_cross(positions[a], positions[b], positions[d], positions[e]):
                    errors.append(f"{c.abbr}: segments HIP {a}-{b} and HIP {d}-{e} cross")
    return sorted(cons.values(), key=lambda c: c.abbr), errors


def _cross(u, v):
    return (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])


def _dot(u, v):
    return u[0] * v[0] + u[1] * v[1] + u[2] * v[2]


def _arcs_cross(a, b, c, d) -> bool:
    """True if the short great-circle arcs a-b and c-d meet."""
    n1, n2 = _cross(a, b), _cross(c, d)
    p = _cross(n1, n2)
    if _dot(p, p) < 1e-24:
        return False  # on one great circle; figures never overlap that way
    for s in (p, (-p[0], -p[1], -p[2])):
        on_ab = _dot(_cross(a, s), n1) > 0 and _dot(_cross(s, b), n1) > 0
        on_cd = _dot(_cross(c, s), n2) > 0 and _dot(_cross(s, d), n2) > 0
        if on_ab and on_cd:
            return True
    return False


def figures_text(cons: list[Constellation]) -> str:
    lines = ["# Hipparchus constellations: names, and figures made for Hipparchus.",
             "# name<TAB>abbreviation<TAB>name<TAB>genitive<TAB>meaning",
             "# line<TAB>abbreviation<TAB>HIP HIP ...: one connected run of the figure"]
    for c in cons:
        lines.append(f"name\t{c.abbr}\t{c.name}\t{c.genitive}\t{c.meaning}")
        lines += [f"line\t{c.abbr}\t{' '.join(map(str, hips))}" for hips in c.lines]
    return "\n".join(lines) + "\n"
