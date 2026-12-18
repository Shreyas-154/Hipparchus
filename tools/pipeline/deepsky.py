# Copyright (C) 2026 Shreyas
# SPDX-License-Identifier: GPL-3.0-or-later
"""Galaxies, clusters and nebulae from OpenNGC, for the sky view.

OpenNGC (Mattia Verga and contributors, https://github.com/mattiaverga/OpenNGC)
lists every NGC and IC object with modern positions, sizes, magnitudes and
cross-identifications, plus an addendum of famous objects outside those
catalogues (the Pleiades, M40, Caldwell and Melotte objects). It is under
CC BY-SA 4.0; the file this module writes carries that licence and credit.
A few small galaxies round the Milky Way that OpenNGC does not list come
from data/local_group.tsv (McConnachie 2012).

Pure functions; skydata.py does the downloading and writing.
"""

from __future__ import annotations

import re
from dataclasses import dataclass, field

# Object types kept for the sky: OpenNGC's codes.
KEPT_TYPES = {
    "G", "GPair", "GTrpl", "GGroup",          # galaxies
    "OCl", "GCl", "*Ass",                      # clusters and associations
    "Cl+N", "PN", "Neb", "HII", "EmN", "RfN", "SNR", "DrkN",  # nebulae
}
# Dropped unless a Messier object or one with a common name: single and
# double stars, novae, and the few objects OpenNGC cannot classify.
DROPPED_TYPES = {"*", "**", "Nova", "Other"}
# Never kept: an entry that repeats another, or names nothing in the sky.
DUPLICATE, NONEXISTENT = "Dup", "NonEx"

# Catalogue prefixes whose numbers are written without leading zeros.
PLAIN_NUMBERS = {"NGC", "IC", "M", "Mel", "Cl", "B", "C", "H", "HCG", "MWSC", "PGC", "UGC"}

COLUMNS = ["id", "type", "ra", "dec", "major", "minor", "pa", "vmag", "bmag",
           "surface", "hubble", "constellation", "messier", "names", "aliases"]


@dataclass
class DeepSky:
    id: str
    kind: str
    ra: float              # degrees, J2000
    dec: float             # degrees, J2000
    major: float | None    # arcminutes
    minor: float | None
    pa: float | None       # degrees, north through east
    vmag: float | None
    bmag: float | None
    surface: float | None  # magnitudes per square arcsecond
    hubble: str
    constellation: str
    messier: int | None
    names: list[str] = field(default_factory=list)
    aliases: list[str] = field(default_factory=list)

    def brightness(self) -> float:
        """For sorting, brightest first: V, else B, else very faint."""
        if self.vmag is not None:
            return self.vmag
        if self.bmag is not None:
            return self.bmag
        return 99.0


def designation(name: str) -> str:
    """OpenNGC's compact names as people write them: NGC0224 -> NGC 224,
    IC0434 -> IC 434, Mel022 -> Mel 22, M040 -> M40, ESO056-115 -> ESO 056-115."""
    m = re.fullmatch(r"([A-Za-z]+)(\d+)(.*)", name.strip())
    if not m:
        return name.strip()
    prefix, number, rest = m.groups()
    if prefix in PLAIN_NUMBERS:
        number = str(int(number))
    if prefix == "M":
        return f"M{number}{rest}"
    return f"{prefix} {number}{rest}"


def cross_id(catalogue: str, value: str) -> str | None:
    """A cross-identification column value as a designation: NGC '0281'
    -> 'NGC 281'. Empty values give None."""
    value = value.strip()
    if not value:
        return None
    return designation(catalogue + value)


def sexagesimal(text: str, hours: bool) -> float:
    """'00:42:44.35' (hours) or '+41:16:08.6' (degrees) as degrees."""
    text = text.strip()
    sign = -1.0 if text.startswith("-") else 1.0
    parts = text.lstrip("+-").split(":")
    if len(parts) != 3:
        raise ValueError(f"not h:m:s or d:m:s: {text!r}")
    a, b, c = (float(p) for p in parts)
    if not (0 <= b < 60 and 0 <= c < 60):
        raise ValueError(f"minutes or seconds out of range: {text!r}")
    value = sign * (a + b / 60 + c / 3600)
    return value * 15 if hours else value


def number(text: str) -> float | None:
    text = text.strip()
    return float(text) if text else None


# A Bayer designation used as a nebula's name ("gam Cyg"): the star's
# label already says it.
BAYER_NAME = re.compile(r"^[a-z]{2,3}\d? [A-Z][a-z]{2}$")


def parse(rows: list[dict], star_names: set[str] = frozenset()) -> tuple[list[DeepSky], list[str]]:
    """Turns OpenNGC rows into the objects drawn on the sky. Returns the
    objects, brightest first, and every problem found (none is expected).
    Common names that are a star's name or designation are dropped: the
    star's own label carries them, and a nebula round a bright star would
    otherwise take its name."""
    problems: list[str] = []
    kept: list[DeepSky] = []
    by_id: dict[str, DeepSky] = {}
    aliases: list[tuple[str, str]] = []  # (alias, designation it stands for)

    for row in rows:
        name, kind = row["Name"].strip(), row["Type"].strip()
        ident = designation(name)
        messier = int(row["M"]) if row["M"].strip() else None
        names = [n.strip() for n in row["Common names"].split(",") if n.strip()]
        names = [n for n in names if not BAYER_NAME.match(n) and n not in star_names]
        if kind == NONEXISTENT:
            continue
        if kind == DUPLICATE:
            # The entry repeats another: its name becomes a search alias.
            target = (cross_id("NGC", row["NGC"]) or cross_id("IC", row["IC"])
                      or (f"M{messier}" if messier else None))
            if target:
                aliases.append((ident, target))
            continue
        if kind not in KEPT_TYPES and kind not in DROPPED_TYPES:
            problems.append(f"{name}: unknown type {kind!r}")
            continue
        if kind in DROPPED_TYPES and messier is None and not names:
            continue
        try:
            obj = DeepSky(
                id=ident, kind=kind,
                ra=sexagesimal(row["RA"], hours=True), dec=sexagesimal(row["Dec"], hours=False),
                major=number(row["MajAx"]), minor=number(row["MinAx"]), pa=number(row["PosAng"]),
                vmag=number(row["V-Mag"]), bmag=number(row["B-Mag"]), surface=number(row["SurfBr"]),
                hubble=row["Hubble"].strip(), constellation=row["Const"].strip(),
                messier=messier, names=names,
            )
        except ValueError as e:
            problems.append(f"{name}: {e}")
            continue
        if not (0 <= obj.ra < 360 and -90 <= obj.dec <= 90):
            problems.append(f"{name}: position out of range ({obj.ra}, {obj.dec})")
            continue
        for value, what in ((obj.major, "major axis"), (obj.minor, "minor axis")):
            if value is not None and not 0 <= value < 2000:
                problems.append(f"{name}: impossible {what} {value}")
        # Cross-identifications in other catalogues, for search.
        for catalogue in ("NGC", "IC"):
            other = cross_id(catalogue, row[catalogue])
            if other and other != ident:
                obj.aliases.append(other)
        if ident in by_id:
            problems.append(f"{name}: listed twice")
            continue
        by_id[ident] = obj
        kept.append(obj)

    # A Messier number may be claimed by one object only. A second claim
    # (OpenNGC gives M102 to an entry that repeats M101) becomes an alias.
    owners: dict[int, DeepSky] = {}
    for obj in sorted(kept, key=lambda o: (o.kind in DROPPED_TYPES, o.brightness())):
        if obj.messier is None:
            continue
        if obj.messier in owners:
            owners[obj.messier].aliases.append(obj.id)
            obj.messier = None
        else:
            owners[obj.messier] = obj
    for alias, target in aliases:
        obj = by_id.get(target) or next((o for o in kept if f"M{o.messier}" == target), None)
        if obj is not None and alias not in obj.aliases and alias != obj.id:
            obj.aliases.append(alias)
    missing = [m for m in range(1, 111) if m not in owners and not any(f"M{m}" in o.aliases for o in kept)]
    if missing:
        problems.append(f"Messier objects missing: {missing}")
    kept.sort(key=lambda o: (o.brightness(), o.id))
    return kept, problems


# Galaxies are about this much brighter in V than in B, as the app takes
# them (sky-catalog's GALAXY_B_MINUS_V).
GALAXY_B_MINUS_V = 0.8

LOCAL_GROUP_COLUMNS = ["id", "ra", "dec", "v", "r_half", "mu_v", "pa", "ell", "hubble",
                       "constellation", "names", "aliases"]


def local_group(text: str) -> tuple[list[DeepSky], list[str]]:
    """The galaxies in data/local_group.tsv (McConnachie 2012), in the
    shape of deepsky.tsv: across twice the half-light radius, and the
    central surface brightness made a blue one, as OpenNGC's are."""
    problems: list[str] = []
    out: list[DeepSky] = []
    lines = [line for line in text.splitlines() if line and not line.startswith("#")]
    if not lines or lines[0].split("\t") != LOCAL_GROUP_COLUMNS:
        return [], ["local_group.tsv: the header is not " + " ".join(LOCAL_GROUP_COLUMNS)]
    for line in lines[1:]:
        cells = line.split("\t")
        if len(cells) != len(LOCAL_GROUP_COLUMNS):
            problems.append(f"local_group.tsv: {cells[0]}: {len(cells)} columns")
            continue
        row = dict(zip(LOCAL_GROUP_COLUMNS, cells))
        try:
            ra = sexagesimal(row["ra"].replace(" ", ":"), hours=True)
            dec = sexagesimal(row["dec"].replace(" ", ":"), hours=False)
            r_half, ell, mu_v = number(row["r_half"]), number(row["ell"]), number(row["mu_v"])
            pa = number(row["pa"])
            v = number(row["v"])
        except ValueError as e:
            problems.append(f"local_group.tsv: {row['id']}: {e}")
            continue
        major = None if r_half is None else 2 * r_half
        minor = None if major is None or ell is None else major * (1 - ell)
        out.append(DeepSky(
            id=row["id"].strip(), kind="G", ra=ra, dec=dec, major=major, minor=minor,
            pa=None if pa is None else pa % 180, vmag=v, bmag=None,
            surface=None if mu_v is None else mu_v + GALAXY_B_MINUS_V,
            hubble=row["hubble"].strip(), constellation=row["constellation"].strip(), messier=None,
            names=[n.strip() for n in row["names"].split("|") if n.strip()],
            aliases=[n.strip() for n in row["aliases"].split("|") if n.strip()],
        ))
    return out, problems


def merge(objects: list[DeepSky], extra: list[DeepSky]) -> tuple[list[DeepSky], list[str]]:
    """OpenNGC's objects with the extra ones, brightest first. An extra
    one OpenNGC already has, by designation or name, is a problem: the
    extra file should then lose it."""
    known = {o.id for o in objects} | {n for o in objects for n in o.names + o.aliases}
    problems = [f"local_group.tsv: {o.id} is already in OpenNGC" for o in extra
                if o.id in known or any(n in known for n in o.names)]
    merged = objects + [o for o in extra if o.id not in known]
    merged.sort(key=lambda o: (o.brightness(), o.id))
    return merged, problems


def tsv(objects: list[DeepSky], source_note: str, extra_note: str = "") -> str:
    """The deepsky.tsv file (docs/skydata-format.md)."""
    def f(x: float | None, digits: int) -> str:
        return "" if x is None else f"{x:.{digits}f}"

    lines = [
        "# Hipparchus deep-sky objects: galaxies, clusters and nebulae.",
        "# From OpenNGC by Mattia Verga and contributors, https://github.com/mattiaverga/OpenNGC,",
        "# under CC BY-SA 4.0 (https://creativecommons.org/licenses/by-sa/4.0/). This file is",
        "# derived from it and is under the same licence.",
        f"# {source_note}",
        *([f"# {extra_note}"] if extra_note else []),
        "# ra, dec: J2000 degrees. major, minor: arcminutes. pa: degrees, north through east.",
        "# vmag, bmag: magnitudes. surface: magnitudes per square arcsecond. names, aliases:",
        "# separated by |. Brightest first. Empty fields are unknown.",
        "\t".join(COLUMNS),
    ]
    for o in objects:
        lines.append("\t".join([
            o.id, o.kind, f"{o.ra:.5f}", f"{o.dec:.5f}", f(o.major, 2), f(o.minor, 2), f(o.pa, 0),
            f(o.vmag, 2), f(o.bmag, 2), f(o.surface, 2), o.hubble, o.constellation,
            "" if o.messier is None else str(o.messier),
            "|".join(o.names), "|".join(o.aliases),
        ]))
    return "\n".join(lines) + "\n"
