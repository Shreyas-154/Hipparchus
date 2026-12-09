# Copyright (C) 2026 Shreyas 
# SPDX-License-Identifier: GPL-3.0-or-later
"""Hipparchus sky-data pipeline.

Downloads source catalogues into the raw folder, then turns them into the
compact files the app reads from the sky-data folder.

    python tools/pipeline/skydata.py fetch   # download sources into raw/
    python tools/pipeline/skydata.py build   # raw/ -> skydata/
    python tools/pipeline/skydata.py all     # both

Folders come from HIPPARCHUS_RAW_DIR and HIPPARCHUS_DATA_DIR; without
those, raw/ and skydata/ at the top of the repository are used. Standard library only for now, so it runs on a plain Python 3.12+.

The binary star format is described in docs/skydata-format.md.
"""

from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import json
import math
import os
import re
import struct
import sys
import tempfile
import urllib.error
import urllib.parse
import urllib.request
from dataclasses import dataclass
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
RAW_DIR = Path(os.environ.get("HIPPARCHUS_RAW_DIR", REPO / "raw"))
DATA_DIR = Path(os.environ.get("HIPPARCHUS_DATA_DIR", REPO / "skydata"))

USER_AGENT = "hipparchus-skydata/0.1 (+https://www.gnu.org/licenses/gpl-3.0.html)"

# VizieR mirrors, tried in order. They serve identical data.
VIZIER_MIRRORS = [
    "https://vizier.cds.unistra.fr",
    "https://vizier.cfa.harvard.edu",
    "https://vizier.iucaa.in",
    "https://vizier.nao.ac.jp",
    "https://vizier.idia.ac.za",
    "https://vizier.china-vo.org",
]

HIP_COLUMNS = ["HIP", "RAICRS", "DEICRS", "RAhms", "DEdms", "Vmag",
               "Plx", "pmRA", "pmDE", "B-V", "SpType"]
HIP_ROWS_EXPECTED = 118_218  # rows in I/239/hip_main

NAMES_URL = "https://www.pas.rochester.edu/~emamajek/WGSN/IAU-CSN.txt"
NAMES_TAIL = re.compile(
    r"\s(?P<mag>\S+)\s+(?P<band>\S+)\s+(?P<hip>\d+|_)\s+(?P<hd>\d+|_)"
    r"\s+-?\d+\.\d+\s+-?\d+\.\d+\s+\d{4}-\d{2}-\d{2}")

# --- binary format (see docs/skydata-format.md) -----------------------------
STAR_MAGIC = b"HIPSTARS"
STAR_VERSION = 1
STAR_HEADER = struct.Struct("<8sIIIId32s")   # 64 bytes
STAR_RECORD = struct.Struct("<3ff3ffIf")      # 40 bytes
assert STAR_HEADER.size == 64 and STAR_RECORD.size == 40

HIP_EPOCH = 1991.25    # Julian year of Hipparcos positions
OUT_EPOCH = 2000.0     # Julian year written to stars.bin
MAS = math.pi / (180.0 * 3600.0 * 1000.0)  # one milliarcsecond in radians

# Rough B-V by spectral class, used only when the catalogue has none.
BV_BY_CLASS = {"O": -0.30, "B": -0.15, "A": 0.10, "F": 0.45, "G": 0.68,
               "K": 1.10, "M": 1.55, "C": 2.0, "R": 1.7, "N": 2.5, "S": 1.7}
BV_DEFAULT = 0.65


def log(msg: str) -> None:
    print(msg, flush=True)


# ============================================================================
# fetch
# ============================================================================

def http_get(url: str, timeout: float = 180.0) -> bytes:
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        return resp.read()


def write_atomic(path: Path, data: bytes) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp = tempfile.mkstemp(dir=path.parent, prefix=path.name + ".", suffix=".part")
    try:
        with os.fdopen(fd, "wb") as f:
            f.write(data)
        os.replace(tmp, path)
    except BaseException:
        Path(tmp).unlink(missing_ok=True)
        raise


def write_source_note(path: Path, url: str, data: bytes, **extra) -> None:
    note = {
        "url": url,
        "retrieved_utc": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "bytes": len(data),
        "sha256": hashlib.sha256(data).hexdigest(),
        **extra,
    }
    write_atomic(path.with_suffix(path.suffix + ".source.json"),
                 (json.dumps(note, indent=2) + "\n").encode())


def fetch_hipparcos() -> None:
    dest = RAW_DIR / "hipparcos" / "hip_main.tsv"
    query = urllib.parse.urlencode({
        "-source": "I/239/hip_main",
        "-out": ",".join(HIP_COLUMNS),
        "-out.max": "unlimited",
    }, safe="/,")
    errors = []
    for mirror in VIZIER_MIRRORS:
        url = f"{mirror}/viz-bin/asu-tsv?{query}"
        log(f"hipparcos: trying {mirror}")
        try:
            data = http_get(url)
        except (urllib.error.URLError, TimeoutError, OSError) as e:
            errors.append(f"{mirror}: {e}")
            continue
        # A mirror that is down tends to answer 200 with an HTML page.
        if not data.lstrip().startswith(b"#"):
            errors.append(f"{mirror}: answered with something other than VizieR TSV")
            continue
        rows = sum(1 for _ in parse_vizier_tsv(data.decode("latin-1")))
        if rows != HIP_ROWS_EXPECTED:
            errors.append(f"{mirror}: {rows} rows, expected {HIP_ROWS_EXPECTED}")
            continue
        write_atomic(dest, data)
        write_source_note(dest, url, data, catalogue="I/239/hip_main", rows=rows,
                          citation="ESA 1997, The Hipparcos and Tycho Catalogues, ESA SP-1200")
        log(f"hipparcos: {rows} stars -> {dest}")
        return
    raise SystemExit("hipparcos: every mirror failed:\n  " + "\n  ".join(errors))


def fetch_optional(name: str, url: str, dest: Path, **extra) -> None:
    log(f"{name}: downloading {url}")
    try:
        data = http_get(url)
    except (urllib.error.URLError, TimeoutError, OSError) as e:
        log(f"{name}: download failed ({e}); the app will run without it")
        return
    write_atomic(dest, data)
    write_source_note(dest, url, data, **extra)
    log(f"{name}: {len(data)} bytes -> {dest}")


def cmd_fetch(_args) -> None:
    fetch_hipparcos()
    fetch_optional("star names", NAMES_URL, RAW_DIR / "names" / "IAU-CSN.txt",
                   licence="CC BY 4.0 (IAU)",
                   citation="IAU Working Group on Star Names (WGSN), IAU Catalog of Star Names")


# ============================================================================
# build
# ============================================================================

def parse_vizier_tsv(text: str):
    """Yield one dict per data row of a VizieR asu-tsv response."""
    lines = iter(text.splitlines())
    header = None
    for line in lines:
        if not line or line.startswith("#"):
            continue
        header = line.split("\t")
        next(lines)  # units
        next(lines)  # dashes
        break
    if header is None:
        return
    for line in lines:
        if not line.strip() or line.startswith("#"):
            continue
        cells = line.split("\t")
        yield {k: v.strip() for k, v in zip(header, cells)}


def opt_float(s: str) -> float | None:
    return float(s) if s else None


def sexagesimal(s: str, hours: bool) -> float:
    """'HH MM SS.SS' or '+DD MM SS.S' to degrees."""
    sign = -1.0 if s.startswith("-") else 1.0
    a, b, c = (abs(float(x)) for x in s.replace("+", "").replace("-", "").split())
    deg = a + b / 60 + c / 3600
    return sign * deg * (15.0 if hours else 1.0)


def unit_vector(ra_deg: float, dec_deg: float) -> tuple[float, float, float]:
    a, d = math.radians(ra_deg), math.radians(dec_deg)
    return (math.cos(d) * math.cos(a), math.cos(d) * math.sin(a), math.sin(d))


def normalize(v):
    n = math.sqrt(v[0] ** 2 + v[1] ** 2 + v[2] ** 2)
    return (v[0] / n, v[1] / n, v[2] / n)


@dataclass
class Star:
    hip: int
    pos: tuple[float, float, float]  # ICRS unit vector at OUT_EPOCH
    vel: tuple[float, float, float]  # tangential proper motion, rad/yr
    vmag: float
    bv: float
    plx: float  # mas; NaN if unknown


def star_from_row(row: dict) -> Star | None:
    vmag = opt_float(row["Vmag"])
    if vmag is None:
        return None
    ra, de = opt_float(row["RAICRS"]), opt_float(row["DEICRS"])
    if ra is None or de is None:
        # 263 entries have no astrometric solution; the catalogue still
        # gives an approximate position in sexagesimal form.
        if not row["RAhms"] or not row["DEdms"]:
            return None
        ra, de = sexagesimal(row["RAhms"], True), sexagesimal(row["DEdms"], False)

    p = unit_vector(ra, de)
    pm_ra, pm_de = opt_float(row["pmRA"]) or 0.0, opt_float(row["pmDE"]) or 0.0
    a, d = math.radians(ra), math.radians(de)
    east = (-math.sin(a), math.cos(a), 0.0)
    north = (-math.sin(d) * math.cos(a), -math.sin(d) * math.sin(a), math.cos(d))
    v = tuple((pm_ra * e + pm_de * n) * MAS for e, n in zip(east, north))

    # Carry the position from the Hipparcos epoch to J2000, then keep only
    # the part of the motion that lies in the sky plane at the new position.
    t = OUT_EPOCH - HIP_EPOCH
    p2 = normalize(tuple(pi + vi * t for pi, vi in zip(p, v)))
    radial = sum(vi * pi for vi, pi in zip(v, p2))
    v2 = tuple(vi - radial * pi for vi, pi in zip(v, p2))

    bv = opt_float(row["B-V"])
    if bv is None:
        sp = row["SpType"].lstrip("dgsD")
        bv = BV_BY_CLASS.get(sp[:1], BV_DEFAULT)
    plx = opt_float(row["Plx"])
    return Star(int(row["HIP"]), p2, v2, vmag, bv, math.nan if plx is None else plx)


def build_stars() -> tuple[list[Star], dict]:
    src = RAW_DIR / "hipparcos" / "hip_main.tsv"
    if not src.exists():
        raise SystemExit(f"{src} is missing; run 'fetch' first")
    stars, skipped = [], 0
    for row in parse_vizier_tsv(src.read_text(encoding="latin-1")):
        s = star_from_row(row)
        if s is None:
            skipped += 1
        else:
            stars.append(s)
    # Brightest first: the app can stop early, and picking prefers bright stars.
    stars.sort(key=lambda s: (s.vmag, s.hip))

    source = b"ESA 1997 Hipparcos (CDS I/239)".ljust(32, b"\0")
    out = bytearray(STAR_HEADER.pack(STAR_MAGIC, STAR_VERSION, STAR_RECORD.size,
                                     len(stars), 0, OUT_EPOCH, source))
    for s in stars:
        out += STAR_RECORD.pack(*s.pos, s.vmag, *s.vel, s.bv, s.hip, s.plx)
    dest = DATA_DIR / "stars.bin"
    write_atomic(dest, bytes(out))
    log(f"stars: {len(stars)} written, {skipped} without magnitude or position skipped -> {dest}")
    return stars, {"file": "stars.bin", "count": len(stars),
                   "sha256": hashlib.sha256(out).hexdigest()}


def build_names(known_hip: set[int]) -> dict | None:
    src = RAW_DIR / "names" / "IAU-CSN.txt"
    if not src.exists():
        log("star names: no source file, skipped")
        return None
    names: dict[int, str] = {}
    for line in src.read_text(encoding="utf-8").splitlines():
        if not line.strip() or line.startswith(("#", "$")):
            continue
        # Fixed-width table. The ASCII name fills the first 18 characters
        # and may contain spaces ("Rigil Kentaurus"); after the double-star
        # column come mag, band, HIP, HD, RA, Dec and the adoption date.
        m = NAMES_TAIL.search(line, 18)
        if not m or m.group("hip") == "_":
            continue
        hip = int(m.group("hip"))
        if hip in known_hip:
            names.setdefault(hip, line[:18].strip())
    lines = ["# hip\tIAU name"] + [f"{h}\t{n}" for h, n in sorted(names.items())]
    dest = DATA_DIR / "star_names.tsv"
    write_atomic(dest, ("\n".join(lines) + "\n").encode())
    log(f"star names: {len(names)} -> {dest}")
    return {"file": "star_names.tsv", "count": len(names),
            "licence": "CC BY 4.0", "attribution": "IAU WGSN, IAU Catalog of Star Names"}



def cmd_build(_args) -> None:
    stars, star_info = build_stars()
    known = {s.hip for s in stars}
    manifest = {
        "format": 1,
        "built_utc": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "stars": star_info,
        "star_names": build_names(known),
    }
    write_atomic(DATA_DIR / "manifest.json", (json.dumps(manifest, indent=2) + "\n").encode())
    log(f"manifest -> {DATA_DIR / 'manifest.json'}")


def main(argv=None) -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("fetch", help="download source catalogues into the raw folder")
    sub.add_parser("build", help="convert raw catalogues into app data")
    sub.add_parser("all", help="fetch, then build")
    args = ap.parse_args(argv)
    log(f"raw folder:  {RAW_DIR}\ndata folder: {DATA_DIR}")
    if args.cmd in ("fetch", "all"):
        cmd_fetch(args)
    if args.cmd in ("build", "all"):
        cmd_build(args)


if __name__ == "__main__":
    sys.exit(main())
