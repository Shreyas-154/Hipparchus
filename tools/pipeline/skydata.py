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
import http.client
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
import zipfile
from dataclasses import dataclass
from pathlib import Path

import constellations
import deepsky
import maps
import milkyway
import moons
import photos
import places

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

# Constellations: (VizieR table, rows expected, raw file, citation).
ZONES_SOURCE = ("VI/42/data", 357, "constellations/zones.tsv",
                "Roman 1987, PASP 99, 695: Identification of a Constellation from a Position")
CORNERS_SOURCE = ("VI/49/bound_18", 1565, "constellations/corners.tsv",
                  "Davenhall and Leggett 1989, Catalogue of Constellation Boundary Data")
DESIGNATIONS_SOURCE = ("IV/27A/catalog", 3690, "designations/catalog.tsv",
                       "Kostjuk 2002, HD-DM-GC-HR-HIP-Bayer-Flamsteed Cross Index")
FIGURES_SOURCE = REPO / "data" / "constellations.tsv"
PHOTOS_LIST = REPO / "data" / "deepsky_photos.tsv"

NAMES_URL = "https://www.pas.rochester.edu/~emamajek/WGSN/IAU-CSN.txt"

# OpenNGC (CC BY-SA 4.0), pinned to a release; each file is checked
# against the SHA-256 it had then. A new release means new checksums.
OPENNGC_TAG = "v20260501"
OPENNGC_FILES = {
    "NGC.csv": "840fe0c9ee1332e551b2e722a0e92726cd7b157914a3d2177602832aadd3aa9e",
    "addendum.csv": "1d8f0914e643ada325a5a94d88d8fefad6a4937a2f77cc34f21483af22b11983",
}
OPENNGC_URL = "https://raw.githubusercontent.com/mattiaverga/OpenNGC/{tag}/database_files/{name}"

# IERS: leap seconds, daily Earth orientation (Bulletin A, with about a
# year of predictions), and the IAU 2000A nutation series as published in
# the IERS Conventions (2010), tables 5.3a and 5.3b.
IERS_LEAP_URL = "https://hpiers.obspm.fr/iers/bul/bulc/Leap_Second.dat"
IERS_EOP_URLS = [
    "https://datacenter.iers.org/data/9/finals2000A.all",
    "https://maia.usno.navy.mil/ser7/finals2000A.all",
]
IERS_NUTATION_URLS = {
    "tab5.3a.txt": "https://iers-conventions.obspm.fr/content/chapter5/additional_info/tab5.3a.txt",
    "tab5.3b.txt": "https://iers-conventions.obspm.fr/content/chapter5/additional_info/tab5.3b.txt",
}
NUTATION_RS = REPO / "crates" / "sky-core" / "src" / "nutation_series.rs"

# JPL's DE440 planetary ephemeris in NAIF's SPK format, as published. The
# short file covers 1849-12-26 to 2150-01-22 (32 MB); the app reads it
# directly. Both URLs serve the same file.
EPHEMERIS_FILE = "de440s.bsp"
EPHEMERIS_URLS = [
    "https://ssd.jpl.nasa.gov/ftp/eph/planets/bsp/de440s.bsp",
    "https://naif.jpl.nasa.gov/pub/naif/generic_kernels/spk/planets/de440s.bsp",
]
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


# A release must ship every part of the data. With HIPPARCHUS_REQUIRE_ALL
# set (the release workflow sets it), a part that would be left out stops
# the build instead of being skipped.
REQUIRE_ALL = os.environ.get("HIPPARCHUS_REQUIRE_ALL", "") not in ("", "0")


def left_out(msg: str) -> None:
    """Says a part of the data is left out; fatal when REQUIRE_ALL."""
    if REQUIRE_ALL:
        raise SystemExit(f"{msg}\nHIPPARCHUS_REQUIRE_ALL is set: a release needs every part.")
    log(msg)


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


def fetch_vizier(name: str, source: str, dest: Path, rows_expected: int, citation: str,
                 columns: list[str] | None = None) -> None:
    """Downloads a whole VizieR table as TSV, trying each mirror in turn."""
    params = {"-source": source, "-out.max": "unlimited"}
    if columns:
        params["-out"] = ",".join(columns)
    query = urllib.parse.urlencode(params, safe="/,") + ("" if columns else "&-out.all")
    errors = []
    for mirror in VIZIER_MIRRORS:
        url = f"{mirror}/viz-bin/asu-tsv?{query}"
        log(f"{name}: trying {mirror}")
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
        if rows != rows_expected:
            errors.append(f"{mirror}: {rows} rows, expected {rows_expected}")
            continue
        write_atomic(dest, data)
        write_source_note(dest, url, data, catalogue=source, rows=rows, citation=citation)
        log(f"{name}: {rows} rows -> {dest}")
        return
    raise SystemExit(f"{name}: every mirror failed:\n  " + "\n  ".join(errors))


def fetch_hipparcos() -> None:
    fetch_vizier("hipparcos", "I/239/hip_main", RAW_DIR / "hipparcos" / "hip_main.tsv", HIP_ROWS_EXPECTED,
                 "ESA 1997, The Hipparcos and Tycho Catalogues, ESA SP-1200", HIP_COLUMNS)


def fetch_constellations() -> None:
    for name, (source, rows, path, citation) in [("constellation zones", ZONES_SOURCE),
                                                 ("constellation corners", CORNERS_SOURCE),
                                                 ("designations", DESIGNATIONS_SOURCE)]:
        fetch_vizier(name, source, RAW_DIR / path, rows, citation)


def fetch_deepsky() -> None:
    for name, digest in OPENNGC_FILES.items():
        url = OPENNGC_URL.format(tag=OPENNGC_TAG, name=name)
        log(f"OpenNGC: downloading {name}")
        data = http_get(url)
        got = hashlib.sha256(data).hexdigest()
        if got != digest:
            raise SystemExit(f"OpenNGC {name}: checksum {got} is not the pinned {digest}; "
                             "check the new release, then update OPENNGC_FILES")
        dest = RAW_DIR / "openngc" / name
        write_atomic(dest, data)
        write_source_note(dest, url, data, release=OPENNGC_TAG, licence="CC BY-SA 4.0",
                          citation="OpenNGC, Mattia Verga and contributors")
        log(f"OpenNGC: {name} -> {dest}")


def fetch_optional(name: str, url: str, dest: Path, **extra) -> None:
    log(f"{name}: downloading {url}")
    try:
        data = http_get(url)
    except (urllib.error.URLError, TimeoutError, OSError) as e:
        left_out(f"{name}: download failed ({e}); the app will run without it")
        return
    write_atomic(dest, data)
    write_source_note(dest, url, data, **extra)
    log(f"{name}: {len(data)} bytes -> {dest}")


def fetch_iers() -> None:
    """Leap seconds and Earth orientation are needed for 1″ accuracy; the
    nutation tables only for regenerating sky-core's nutation series."""
    iers = RAW_DIR / "iers"
    data = http_get(IERS_LEAP_URL)
    if b"MJD" not in data or b"TAI-UTC" not in data:
        raise SystemExit("leap seconds: unexpected response from " + IERS_LEAP_URL)
    write_atomic(iers / "Leap_Second.dat", data)
    write_source_note(iers / "Leap_Second.dat", IERS_LEAP_URL, data, citation="IERS Bulletin C")
    log(f"leap seconds: {len(data)} bytes")

    errors = []
    for url in IERS_EOP_URLS:
        try:
            data = http_get(url)
        except (urllib.error.URLError, TimeoutError, OSError) as e:
            errors.append(f"{url}: {e}")
            continue
        rows = parse_finals(data.decode("ascii", "replace"))
        if len(rows) < 10_000:
            errors.append(f"{url}: only {len(rows)} usable rows")
            continue
        write_atomic(iers / "finals2000A.all", data)
        write_source_note(iers / "finals2000A.all", url, data, rows=len(rows),
                          citation="IERS Rapid Service/Prediction Center, Bulletin A (finals2000A)")
        log(f"earth orientation: {len(rows)} days from {url}")
        break
    else:
        raise SystemExit("earth orientation: every source failed:\n  " + "\n  ".join(errors))

    # Not shipped: only `skydata.py nutation` reads these, and its output is
    # in the repository, so a release does not wait on their server.
    for name, url in IERS_NUTATION_URLS.items():
        try:
            data = http_get(url)
        except (urllib.error.URLError, TimeoutError, OSError) as e:
            log(f"nutation table {name}: not fetched ({e}); needed only by `skydata.py nutation`")
            continue
        write_atomic(iers / name, data)
        write_source_note(iers / name, url, data, citation="IERS Conventions (2010), Chapter 5")
        log(f"nutation table {name}: {len(data)} bytes")


def spk_segments(data: bytes) -> list[dict]:
    """The segment list of a little-endian DAF/SPK file (NAIF's SPK and DAF
    Required Reading); raises ValueError for anything else."""
    if data[:8] != b"DAF/SPK " or data[88:96] != b"LTL-IEEE":
        raise ValueError("not a little-endian DAF/SPK file")
    nd, ni = struct.unpack_from("<ii", data, 8)
    if (nd, ni) != (2, 6):
        raise ValueError(f"unexpected summary layout ND={nd} NI={ni}")
    record, seen, out = struct.unpack_from("<i", data, 76)[0], set(), []
    while record and record not in seen:
        seen.add(record)
        base = (record - 1) * 1024
        nxt, _prev, nsum = struct.unpack_from("<3d", data, base)
        for k in range(int(nsum)):
            start, end = struct.unpack_from("<2d", data, base + 24 + k * 40)
            target, center, frame, kind, first, last = struct.unpack_from("<6i", data, base + 40 + k * 40)
            out.append(dict(target=target, center=center, frame=frame, type=kind,
                            start_et=start, end_et=end, first=first, last=last))
        record = int(nxt)
    return out


def fetch_ephemeris() -> None:
    errors = []
    for url in EPHEMERIS_URLS:
        log(f"ephemeris: downloading {url}")
        try:
            data = http_get(url, timeout=900.0)
            segments = spk_segments(data)
        except (urllib.error.URLError, TimeoutError, OSError, ValueError, struct.error) as e:
            errors.append(f"{url}: {e}")
            continue
        dest = RAW_DIR / "ephemeris" / EPHEMERIS_FILE
        write_atomic(dest, data)
        write_source_note(dest, url, data, segments=len(segments),
                          citation="Park, Folkner, Williams and Boggs (2021), AJ 161:105, "
                                   "The JPL Planetary and Lunar Ephemerides DE440 and DE441")
        log(f"ephemeris: {len(data)} bytes, {len(segments)} segments")
        return
    raise SystemExit("ephemeris: every source failed:\n  " + "\n  ".join(errors))


def have_imaging() -> bool:
    try:
        import numpy  # noqa: F401
        import PIL  # noqa: F401
    except ImportError:
        return False
    return True


def fetch_maps() -> None:
    """Surface maps of the Moon and planets (optional: the app draws plain
    discs without them). Needs Pillow and numpy."""
    if not have_imaging():
        left_out("maps: Pillow and numpy are not installed; skipping (pip install pillow numpy)")
        return
    folder = RAW_DIR / "maps"
    for src in maps.WHOLE:
        dest = folder / Path(urllib.parse.urlsplit(src.url).path).name
        if dest.exists() and (not src.sha256 or hashlib.sha256(dest.read_bytes()).hexdigest() == src.sha256):
            log(f"maps: {src.name}: already downloaded")
            continue
        log(f"maps: {src.name}: downloading {src.url}")
        data = http_get(src.url, timeout=600)
        got = hashlib.sha256(data).hexdigest()
        if src.sha256 and got != src.sha256:
            raise SystemExit(f"maps: {src.name}: checksum {got} is not the pinned {src.sha256}")
        if not src.sha256:
            log(f"maps: {src.name}: not pinned yet; sha256 {got}")
        write_atomic(dest, data)
        write_source_note(dest, src.url, data, credit=src.credit, licence=src.licence)
    # Mars and Pluto are read in part from mosaics too large to download.
    sampled = [
        ("mars", maps.MARS_URL, "about 0.6 GB of 12.7", lambda: maps.mars_sampled(USER_AGENT, log),
         maps.MARS_SHA256, maps.MARS_CREDIT, maps.MARS_ROWS_PER_BAND),
        ("pluto", maps.PLUTO_URL, "about 50 MB of 310", lambda: maps.pluto_sampled(USER_AGENT, log),
         maps.PLUTO_SHA256, maps.PLUTO_CREDIT, maps.PLUTO_ROWS_PER_BAND),
        ("mercury", maps.MERCURY_URL, "about 190 MB of 4.2 GB", lambda: maps.mercury_sampled(USER_AGENT, log),
         maps.MERCURY_SHA256, maps.MERCURY_CREDIT, maps.MERCURY_ROWS_PER_BAND),
    ]
    for name, url, share, read, pinned, credit, rows in sampled:
        dest = folder / f"{name}.png"
        if dest.exists():
            log(f"maps: {name}: already sampled")
            continue
        log(f"maps: {name}: reading {url} in part ({share})")
        data = maps.png_bytes(read())
        got = hashlib.sha256(data).hexdigest()
        if pinned and got != pinned:
            raise SystemExit(f"maps: {name}: the sampled map's checksum {got} is not the pinned {pinned}")
        if not pinned:
            log(f"maps: {name}: not pinned yet; sha256 {got}")
        write_atomic(dest, data)
        write_source_note(dest, url, data, credit=credit, licence="public domain (NASA/USGS)",
                          sampled=f"{rows} rows per band, averaged in linear light")


def fetch_milky_way() -> None:
    """The Milky Way's glow from NASA's Deep Star Maps 2020 (optional: the
    night sky has no Milky Way without it). Needs numpy, Pillow, OpenEXR."""
    if not have_imaging():
        left_out("Milky Way: numpy and Pillow are not installed; skipping")
        return
    dest = RAW_DIR / "milkyway" / Path(urllib.parse.urlsplit(milkyway.SOURCE_URL).path).name
    if dest.exists() and hashlib.sha256(dest.read_bytes()).hexdigest() == milkyway.SOURCE_SHA256:
        log("Milky Way: already downloaded")
        return
    log(f"Milky Way: downloading {milkyway.SOURCE_URL}")
    data = http_get(milkyway.SOURCE_URL, timeout=600)
    got = hashlib.sha256(data).hexdigest()
    if got != milkyway.SOURCE_SHA256:
        raise SystemExit(f"Milky Way: checksum {got} is not the pinned {milkyway.SOURCE_SHA256}")
    write_atomic(dest, data)
    write_source_note(dest, milkyway.SOURCE_URL, data, credit=milkyway.CREDIT,
                      licence="NASA SVS (public domain); Gaia DR2 under CC BY-NC 3.0 IGO (ESA/Gaia/DPAC)")


def build_milky_way() -> dict | None:
    src = RAW_DIR / "milkyway" / Path(urllib.parse.urlsplit(milkyway.SOURCE_URL).path).name
    if not src.exists():
        left_out("Milky Way: the source is missing (run fetch); the night sky will have no Milky Way")
        return None
    try:
        rgb = milkyway.build(src)
    except ImportError as e:
        left_out(f"Milky Way: {e}; skipping (pip install OpenEXR)")
        return None
    data = maps.png_bytes(rgb)
    write_atomic(DATA_DIR / "milkyway.png", data)
    log(f"Milky Way: {rgb.shape[1]} x {rgb.shape[0]} -> {DATA_DIR / 'milkyway.png'}")
    return {"file": "milkyway.png", "credit": milkyway.CREDIT, "reference_value": milkyway.REFERENCE_VALUE,
            "reference_mag_arcsec2": milkyway.REFERENCE_MAG_ARCSEC2, "sha256": hashlib.sha256(data).hexdigest()}


def fetch_photos() -> None:
    """Photographs of nebulae, galaxies and clusters from the ESO, NOIRLab and
    ESA/Hubble archives (optional: without them each object is a chart
    symbol). Each is refused unless its own metadata says CC BY 4.0. With
    each, the brightest Gaia DR3 stars over it, to check where it lies."""
    folder = RAW_DIR / "photos"
    for entry in photos.read_list(PHOTOS_LIST):
        dest = folder / f"{entry.image}.jpg"
        if dest.exists():
            data = dest.read_bytes()
        else:
            log(f"photos: downloading {entry.image} ({entry.object})")
            data, url = photos.fetch(entry, USER_AGENT)
        avm = photos.xmp_avm(data)
        why = photos.admissible(avm)
        if why:
            raise SystemExit(f"photos: {entry.image} cannot be used: {why}")
        if not dest.exists():
            write_atomic(dest, data)
            write_source_note(dest, url, data, page=entry.page, credit=avm.credit, licence=avm.terms,
                              title=avm.title)
        stars = folder / f"{entry.image}.gaia.tsv"
        query, errors = photos.gaia_query(avm), []
        if stars.exists() or query is None:
            continue
        # ESA's Gaia archive first; then each VizieR mirror, and each again
        # for the brighter stars only, which it answers sooner in a crowded
        # field.
        crowded = photos.gaia_query(avm, photos.GAIA_FAINTEST_CROWDED)
        tries = [photos.gaia_archive_url(avm)] + [
            mirror + q for q in dict.fromkeys([query, crowded]) for mirror in VIZIER_MIRRORS]
        for url in tries:
            host = urllib.parse.urlsplit(url).netloc
            try:
                text = http_get(url, timeout=300).decode("utf-8")
                photos.parse_gaia(text)
            except (OSError, ValueError, http.client.HTTPException) as e:
                errors.append(f"{host}: {e}")
                continue
            write_atomic(stars, text.encode("utf-8"))
            write_source_note(stars, url, text.encode("utf-8"), catalogue="Gaia DR3 (gaiadr3.gaia_source, I/355)",
                              citation="Gaia Collaboration, Vallenari et al. 2023, A&A 674, A1")
            if errors:
                log(f"photos: {entry.image}: Gaia stars from {host}")
            break
        else:
            log(f"photos: {entry.image}: no Gaia stars ({'; '.join(errors)}); it will be checked against Hipparcos")


def fetch_moons() -> None:
    """The major moons of Jupiter, Saturn, Uranus and Neptune, read in part
    from JPL's satellite ephemerides and fitted again (optional: the app
    draws the planets without their moons otherwise). Needs numpy."""
    if not have_imaging():
        left_out("moons: numpy is not installed; skipping (pip install numpy)")
        return
    dest = RAW_DIR / "moons" / "moons.bin"
    if dest.exists():
        log("moons: already built")
        return
    data, notes = moons.build(USER_AGENT, log, cache=RAW_DIR / "moons" / "fits")
    write_atomic(dest, data)
    write_source_note(dest, moons.BASE_URL, data, licence="public domain (NASA JPL)",
                      citation="JPL satellite ephemerides JUP365, SAT441, URA184, NEP098 (NASA NAIF)",
                      window_jd_tdb=list(moons.WINDOW), tolerance_km=moons.TOLERANCE_KM, entries=notes)
    log(f"moons: {len(data)} bytes -> {dest}")


def fetch_places() -> None:
    """Towns and cities from GeoNames, for finding a place by name without
    a network (optional: the app then takes coordinates only). GeoNames
    updates its files every day, so they are not pinned: the checksum of
    what was fetched goes in the source note and the manifest. Files
    already downloaded are kept; delete raw/places to fetch them again."""
    for name in (places.CITIES, places.REGIONS, places.COUNTRIES, places.ALTERNATES):
        dest = RAW_DIR / "places" / name
        if dest.exists():
            log(f"places: {name} already downloaded")
            continue
        url = places.BASE_URL + name
        log(f"places: downloading {url}")
        try:
            data = http_get(url, timeout=900)
        except (urllib.error.URLError, TimeoutError, OSError) as e:
            log(f"places: download failed ({e}); the app will take coordinates only")
            return
        write_atomic(dest, data)
        write_source_note(dest, url, data, licence=places.LICENCE, credit=places.CREDIT)
        log(f"places: {len(data)} bytes -> {dest}")


def cmd_fetch(_args) -> None:
    fetch_hipparcos()
    fetch_constellations()
    fetch_deepsky()
    fetch_iers()
    fetch_ephemeris()
    fetch_optional("star names", NAMES_URL, RAW_DIR / "names" / "IAU-CSN.txt",
                   licence="CC BY 4.0 (IAU)",
                   citation="IAU Working Group on Star Names (WGSN), IAU Catalog of Star Names")
    fetch_maps()
    fetch_milky_way()
    fetch_moons()
    fetch_photos()
    fetch_places()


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
                   "licence": "CC BY-NC 3.0 IGO",
                   "attribution": "ESA 1997, The Hipparcos and Tycho Catalogues, ESA SP-1200",
                   "sha256": hashlib.sha256(out).hexdigest()}


def build_names(known_hip: set[int]) -> dict | None:
    src = RAW_DIR / "names" / "IAU-CSN.txt"
    if not src.exists():
        left_out("star names: no source file, skipped")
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



def read_vizier(path: str) -> list[dict]:
    src = RAW_DIR / path
    if not src.exists():
        raise SystemExit(f"{src} is missing; run 'fetch' first")
    return list(parse_vizier_tsv(src.read_text(encoding="latin-1")))


def build_constellations(stars: list[Star]) -> dict:
    """Boundaries, designations, names and figures (see constellations.py)."""
    zones = constellations.parse_zones(read_vizier(ZONES_SOURCE[2]))
    edges = constellations.boundary_edges(zones)
    corners = constellations.check_corners(zones, read_vizier(CORNERS_SOURCE[2]))
    write_atomic(DATA_DIR / "boundaries.tsv", constellations.boundaries_text(zones, edges).encode())
    log(f"boundaries: {len(zones)} zones, {len(edges)} arcs, all {corners} VI/49 corners on a boundary")

    positions = {s.hip: s.pos for s in stars}
    designations = constellations.parse_designations(read_vizier(DESIGNATIONS_SOURCE[2]), set(positions))
    write_atomic(DATA_DIR / "designations.tsv", constellations.designations_text(designations).encode())
    log(f"designations: {len(designations)} stars")

    cons, errors = constellations.parse_figures(FIGURES_SOURCE.read_text(encoding="utf-8"),
                                                designations, zones, positions)
    if errors:
        raise SystemExit("constellation figures:\n  " + "\n  ".join(errors))
    write_atomic(DATA_DIR / "constellations.tsv", constellations.figures_text(cons).encode())
    segments = sum(len(line) - 1 for c in cons for line in c.lines)
    log(f"constellations: {len(cons)} names, {sum(1 for c in cons if c.lines)} figures, {segments} segments")
    return {
        "boundaries": {"file": "boundaries.tsv", "zones": len(zones), "arcs": len(edges),
                       "source": "Roman 1987 (CDS VI/42), checked against CDS VI/49"},
        "designations": {"file": "designations.tsv", "count": len(designations),
                         "source": "Kostjuk 2002 (CDS IV/27A)"},
        "constellations": {"file": "constellations.tsv", "names": len(cons),
                           "figures": sum(1 for c in cons if c.lines), "segments": segments,
                           "source": "made for Hipparchus (data/constellations.tsv)"},
    }


def parse_finals(text: str) -> list[tuple[int, float, float, float, str]]:
    """Daily rows of finals2000A.all: (MJD, x_p ″, y_p ″, UT1−UTC s, flag).

    Fixed columns (IERS readme.finals2000A): MJD 8-15, polar motion flag
    17, x 19-27, y 38-46, UT1 flag 58, UT1−UTC 59-68 (Bulletin A values).
    Rows past the end of the predictions have blank fields and end the list.
    """
    rows = []
    for line in text.splitlines():
        if len(line) < 68:
            continue
        try:
            mjd = int(float(line[7:15]))
            xp, yp, dut1 = float(line[18:27]), float(line[37:46]), float(line[58:68])
        except ValueError:
            if rows:
                break
            continue
        flag = "P" if "P" in (line[16], line[57]) else "I"
        if not (-1.0 < xp < 1.0 and -1.0 < yp < 1.0 and -1.0 < dut1 < 1.0):
            raise SystemExit(f"earth orientation: implausible values at MJD {mjd}")
        if rows and mjd != rows[-1][0] + 1:
            raise SystemExit(f"earth orientation: gap before MJD {mjd}")
        rows.append((mjd, xp, yp, dut1, flag))
    return rows


def parse_leap_seconds(text: str) -> list[tuple[int, int]]:
    """(MJD from which it applies, TAI−UTC in whole seconds)."""
    out = []
    for line in text.splitlines():
        if line.startswith("#") or not line.strip():
            continue
        parts = line.split()
        out.append((int(float(parts[0])), int(parts[4])))
    if not out or out[0] != (41317, 10):
        raise SystemExit("leap seconds: table does not start at 1972-01-01 with 10 s")
    return out


def build_earth_orientation() -> dict | None:
    iers = RAW_DIR / "iers"
    leap_path, eop_path = iers / "Leap_Second.dat", iers / "finals2000A.all"
    if not (leap_path.exists() and eop_path.exists()):
        left_out("earth orientation: no source files, skipped (the app falls back to a Delta T model)")
        return None
    leaps = parse_leap_seconds(leap_path.read_text(encoding="ascii", errors="replace"))
    rows = parse_finals(eop_path.read_text(encoding="ascii", errors="replace"))
    lines = [
        "# Earth orientation for Hipparchus, from the IERS (Leap_Second.dat, finals2000A.all).",
        "# leap<TAB>MJD from which it applies<TAB>TAI-UTC (s)",
    ]
    lines += [f"leap\t{mjd}\t{s}" for mjd, s in leaps]
    lines.append("# MJD (0h UTC)<TAB>x_p (arcsec)<TAB>y_p (arcsec)<TAB>UT1-UTC (s)<TAB>I measured, P predicted")
    lines += [f"{mjd}\t{xp:.6f}\t{yp:.6f}\t{dut1:.7f}\t{flag}" for mjd, xp, yp, dut1, flag in rows]
    out = ("\n".join(lines) + "\n").encode()
    dest = DATA_DIR / "earth_orientation.tsv"
    write_atomic(dest, out)
    measured = sum(1 for r in rows if r[4] == "I")
    log(f"earth orientation: {len(rows)} days (MJD {rows[0][0]} to {rows[-1][0]}, "
        f"{measured} measured), {len(leaps)} leap-second steps -> {dest}")
    return {"file": "earth_orientation.tsv", "days": len(rows), "first_mjd": rows[0][0],
            "last_mjd": rows[-1][0], "sha256": hashlib.sha256(out).hexdigest(),
            "attribution": "IERS Earth Orientation Centre and Rapid Service/Prediction Center"}


def parse_nutation_table(text: str) -> dict[int, list[tuple[list[int], float, float]]]:
    """Rows of an IERS table 5.3a/5.3b, grouped by j (0: constant, 1: times t).

    Each row is (14 argument multipliers, first coefficient, second
    coefficient) in the column order of the table.
    """
    groups: dict[int, list] = {}
    j = None
    for line in text.splitlines():
        m = re.match(r"\s*j\s*=\s*(\d)\s+Number\s+of\s+terms\s*=\s*(\d+)", line)
        if m:
            j = int(m.group(1))
            groups[j] = []
            groups[j + 10] = [int(m.group(2))]  # expected count, checked below
            continue
        parts = line.split()
        if j is None or len(parts) != 17 or not parts[0].isdigit():
            continue
        groups[j].append(([int(p) for p in parts[3:17]], float(parts[1]), float(parts[2])))
    for k in (0, 1):
        if len(groups.get(k, [])) != groups.get(k + 10, [None])[0]:
            raise SystemExit("nutation: row count does not match the table header")
    return {0: groups[0], 1: groups[1]}


def generate_nutation(_args=None) -> None:
    """Writes sky-core's nutation series from the IERS tables. Run after
    `fetch`; the generated file is committed, so builds need no data."""
    iers = RAW_DIR / "iers"
    if not (iers / "tab5.3a.txt").exists() or not (iers / "tab5.3b.txt").exists():
        raise SystemExit("nutation: the IERS tables are not downloaded; run `skydata.py fetch` when "
                         "iers-conventions.obspm.fr can be reached")
    a = parse_nutation_table((iers / "tab5.3a.txt").read_text(encoding="utf-8", errors="replace"))
    b = parse_nutation_table((iers / "tab5.3b.txt").read_text(encoding="utf-8", errors="replace"))

    def rows(name: str, terms) -> list[str]:
        # Both tables list the sine coefficient first (5.3a: A, A"; 5.3b:
        # B", B), so terms are stored as (multipliers, sine, cosine).
        out = ["#[rustfmt::skip]", f"pub(crate) static {name}: &[Term] = &["]
        for k, s, c in terms:
            out.append(f"    ([{', '.join(map(str, k))}], {s!r}, {c!r}),")
        out.append("];")
        return out

    src = [
        "// Copyright (C) 2026 Shreyas",
        "// SPDX-License-Identifier: GPL-3.0-or-later",
        "",
        "//! IAU 2000A nutation series with the IAU 2006 adjustments (\"IAU 2000_R06\"),",
        "//! from the IERS Conventions (2010), tables 5.3a and 5.3b.",
        "//!",
        "//! Generated by `python tools/pipeline/skydata.py nutation`; do not edit.",
        "//! Each term is (multipliers of l, l', F, D, Ω, L_Me, L_Ve, L_E, L_Ma, L_J,",
        "//! L_Sa, L_U, L_Ne, p_A; sine coefficient; cosine coefficient), in",
        "//! microarcseconds. The `_T` series are multiplied by t (Julian centuries TT).",
        "",
        "// Coefficients such as 6.28 µas are data, not approximations of 2π.",
        "#![allow(clippy::approx_constant)]",
        "",
        "pub(crate) type Term = ([i8; 14], f64, f64);",
        "",
    ]
    src += rows("PSI", a[0]) + [""] + rows("PSI_T", a[1]) + [""]
    src += rows("EPS", b[0]) + [""] + rows("EPS_T", b[1])
    write_atomic(NUTATION_RS, ("\n".join(src) + "\n").encode())
    log(f"nutation: {len(a[0])}+{len(a[1])} longitude and {len(b[0])}+{len(b[1])} obliquity terms -> {NUTATION_RS}")


def build_ephemeris() -> dict | None:
    src = RAW_DIR / "ephemeris" / EPHEMERIS_FILE
    if not src.exists():
        left_out(f"ephemeris: {src} missing; the app will run without the Sun, Moon and planets")
        return None
    data = src.read_bytes()
    segments = spk_segments(data)
    write_atomic(DATA_DIR / EPHEMERIS_FILE, data)
    j2000 = 2_451_545.0
    start = max(s["start_et"] for s in segments) / 86_400.0 + j2000
    end = min(s["end_et"] for s in segments) / 86_400.0 + j2000
    log(f"ephemeris: {EPHEMERIS_FILE}, JD {start:.1f} to {end:.1f} (TDB)")
    return {"file": EPHEMERIS_FILE, "source": "JPL DE440 (SPK)", "segments": len(segments),
            "first_jd_tdb": start, "last_jd_tdb": end, "sha256": hashlib.sha256(data).hexdigest()}


def build_deepsky() -> dict:
    import csv
    rows: list[dict] = []
    for name in OPENNGC_FILES:
        src = RAW_DIR / "openngc" / name
        if not src.exists():
            raise SystemExit(f"{src} is missing: run `skydata.py fetch` first")
        rows += list(csv.DictReader(src.read_text(encoding="utf-8").splitlines(), delimiter=";"))
    star_names: set[str] = set()
    names_file = DATA_DIR / "star_names.tsv"
    if names_file.exists():
        for line in names_file.read_text(encoding="utf-8").splitlines():
            if line and not line.startswith("#") and "\t" in line:
                star_names.add(line.split("\t", 1)[1].strip())
    objects, problems = deepsky.parse(rows, star_names)
    if problems:
        raise SystemExit("OpenNGC: " + "; ".join(problems))
    kept = len(objects)
    # The small galaxies round the Milky Way that OpenNGC leaves out.
    extra, problems = deepsky.local_group((REPO / "data" / "local_group.tsv").read_text(encoding="utf-8"))
    objects, more = deepsky.merge(objects, extra)
    if problems or more:
        raise SystemExit("; ".join(problems + more))
    dest = DATA_DIR / "deepsky.tsv"
    text = deepsky.tsv(objects, f"OpenNGC release {OPENNGC_TAG}; {len(rows)} rows read, {kept} kept.",
                       f"With {len(extra)} galaxies round the Milky Way from McConnachie 2012, AJ 144, 4.")
    write_atomic(dest, text.encode("utf-8"))
    log(f"deep sky: {len(objects)} objects -> {dest}")
    return {"file": "deepsky.tsv", "count": len(objects), "release": OPENNGC_TAG,
            "licence": "CC BY-SA 4.0",
            "attribution": "OpenNGC, Mattia Verga and contributors; McConnachie 2012, AJ 144, 4",
            "sha256": hashlib.sha256(text.encode("utf-8")).hexdigest()}


def build_maps() -> dict | None:
    """The surface maps in the app's one layout (see maps.py), as PNGs in
    the maps folder of the sky data."""
    if not have_imaging():
        left_out("maps: Pillow and numpy are not installed; skipping")
        return None
    folder = RAW_DIR / "maps"
    out = {}
    for src in maps.WHOLE + ["mars", "pluto", "mercury"]:
        if src == "mars":
            name, path, credit, licence, width = ("mars", folder / "mars.png", maps.MARS_CREDIT,
                                                  "public domain (NASA/USGS)", maps.MARS_WIDTH)
        elif src == "mercury":
            name, path, credit, licence, width = ("mercury", folder / "mercury.png", maps.MERCURY_CREDIT,
                                                  "public domain (NASA/USGS)", maps.MERCURY_WIDTH)
        elif src == "pluto":
            name, path, credit, licence, width = ("pluto", folder / "pluto.png", maps.PLUTO_CREDIT,
                                                  "public domain (NASA/USGS)", maps.PLUTO_WIDTH)
        else:
            name, credit, licence, width = src.name, src.credit, src.licence, src.width
            path = folder / Path(urllib.parse.urlsplit(src.url).path).name
        if not path.exists():
            left_out(f"maps: {name}: {path} is missing (run fetch); the app will draw a plain disc")
            continue
        rgb = maps.read_rgb(path)
        extra = {}
        if name == "jupiter":
            rgb, west = maps.jupiter_centred(rgb)
            extra["great_red_spot_west_in_source"] = round(west, 2)
        if name == "pluto":
            east = maps.sputnik_east(rgb)
            lo, hi = maps.SPUTNIK_EXPECTED_EAST
            if not lo <= east <= hi:
                raise SystemExit(f"Pluto map: Sputnik Planitia was found at {east:.1f}° E, not near 175° E; "
                                 "has the source changed?")
            extra["sputnik_planitia_east"] = round(east, 2)
        if rgb.shape[1] != width or rgb.shape[0] * 2 != rgb.shape[1]:
            rgb = maps.resize_linear(rgb, width)
        data = maps.png_bytes(rgb)
        dest = DATA_DIR / "maps" / f"{name}.png"
        write_atomic(dest, data)
        log(f"maps: {name}: {rgb.shape[1]} x {rgb.shape[0]} -> {dest}")
        out[name] = {"file": f"maps/{name}.png", "width": int(rgb.shape[1]), "credit": credit,
                     "licence": licence, "sha256": hashlib.sha256(data).hexdigest(), **extra}
    return out


def build_moons() -> dict | None:
    src = RAW_DIR / "moons" / "moons.bin"
    if not src.exists():
        left_out("moons: raw/moons/moons.bin is missing (run fetch); the app will draw no moons")
        return None
    data = src.read_bytes()
    write_atomic(DATA_DIR / "moons.bin", data)
    log(f"moons: {len(data)} bytes -> {DATA_DIR / 'moons.bin'}")
    return {"file": "moons.bin", "source": "JPL satellite ephemerides, refitted", "licence": "public domain (NASA JPL)",
            "first_jd_tdb": moons.WINDOW[0], "last_jd_tdb": moons.WINDOW[1], "tolerance_km": moons.TOLERANCE_KM,
            "sha256": hashlib.sha256(data).hexdigest()}


def build_photos() -> dict | None:
    if not have_imaging():
        left_out("photos: Pillow and numpy are not installed; skipping")
        return None
    deepsky_tsv, stars_bin = DATA_DIR / "deepsky.tsv", DATA_DIR / "stars.bin"
    if not deepsky_tsv.exists() or not stars_bin.exists():
        raise SystemExit("photos: build the stars and the deep-sky catalogue first (`skydata.py build`)")
    return photos.build(photos.read_list(PHOTOS_LIST), RAW_DIR / "photos", DATA_DIR,
                        photos.bright_stars(stars_bin), photos.objects(deepsky_tsv), log, write_atomic,
                        maps.png_bytes)


def build_places() -> dict | None:
    folder = RAW_DIR / "places"
    needed = [folder / n for n in (places.CITIES, places.REGIONS, places.COUNTRIES, places.ALTERNATES)]
    if not all(p.exists() for p in needed):
        left_out("places: the GeoNames files are missing (run fetch); the app will take coordinates only")
        return None
    with zipfile.ZipFile(folder / places.CITIES) as z:
        cities = z.read(places.CITIES_TXT).decode("utf-8")
    text, notes = places.build(cities, (folder / places.REGIONS).read_text(encoding="utf-8"),
                               (folder / places.COUNTRIES).read_text(encoding="utf-8"),
                               folder / places.ALTERNATES, log)
    data = text.encode("utf-8")
    write_atomic(DATA_DIR / "places.tsv", data)
    log(f"places: {len(data)} bytes -> {DATA_DIR / 'places.tsv'}")
    sources = {}
    for path in needed:
        note = path.with_suffix(path.suffix + ".source.json")
        if note.exists():
            info = json.loads(note.read_text(encoding="utf-8"))
            sources[path.name] = {"retrieved_utc": info.get("retrieved_utc"), "sha256": info.get("sha256")}
    return {"file": "places.tsv", "format": places.FORMAT, "licence": places.LICENCE,
            "attribution": places.CREDIT, **notes, "sources": sources, "sha256": hashlib.sha256(data).hexdigest()}


def cmd_build(_args) -> None:
    stars, star_info = build_stars()
    known = {s.hip for s in stars}
    manifest = {
        "format": 1,
        "built_utc": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "stars": star_info,
        "star_names": build_names(known),
        **build_constellations(stars),
        "deep_sky": build_deepsky(),
        "earth_orientation": build_earth_orientation(),
        "ephemeris": build_ephemeris(),
        "maps": build_maps(),
        "milky_way": build_milky_way(),
        "moons": build_moons(),
        "photos": build_photos(),
        "places": build_places(),
    }
    write_atomic(DATA_DIR / "manifest.json", (json.dumps(manifest, indent=2) + "\n").encode())
    log(f"manifest -> {DATA_DIR / 'manifest.json'}")


def update_manifest(key: str, entry: dict | None) -> None:
    """Puts one entry into an existing manifest, after building one part
    alone."""
    path = DATA_DIR / "manifest.json"
    if entry is None or not path.exists():
        return
    manifest = json.loads(path.read_text(encoding="utf-8"))
    manifest[key] = entry
    write_atomic(path, (json.dumps(manifest, indent=2) + "\n").encode())
    log(f"manifest -> {path}")


def main(argv=None) -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("fetch", help="download source catalogues into the raw folder")
    sub.add_parser("build", help="convert raw catalogues into app data")
    sub.add_parser("all", help="fetch, then build")
    sub.add_parser("nutation", help="regenerate sky-core's nutation series from the IERS tables")
    sub.add_parser("maps", help="fetch and build only the surface maps of the Moon and planets")
    sub.add_parser("moons", help="fetch and build only the moons of the planets")
    sub.add_parser("milkyway", help="fetch and build only the Milky Way's glow")
    sub.add_parser("photos", help="fetch and build only the photographs of deep-sky objects")
    sub.add_parser("places", help="fetch and build only the towns and cities for place search")
    sub.add_parser("deepsky", help="build only the deep-sky objects, from the OpenNGC already fetched")
    args = ap.parse_args(argv)
    log(f"raw folder:  {RAW_DIR}\ndata folder: {DATA_DIR}")
    if args.cmd in ("fetch", "all"):
        cmd_fetch(args)
    if args.cmd in ("build", "all"):
        cmd_build(args)
    if args.cmd == "nutation":
        generate_nutation(args)
    if args.cmd == "maps":
        fetch_maps()
        update_manifest("maps", build_maps())
    if args.cmd == "milkyway":
        fetch_milky_way()
        build_milky_way()
    if args.cmd == "moons":
        fetch_moons()
        build_moons()
    if args.cmd == "photos":
        fetch_photos()
        build_photos()
    if args.cmd == "places":
        fetch_places()
        update_manifest("places", build_places())
    if args.cmd == "deepsky":
        update_manifest("deep_sky", build_deepsky())


if __name__ == "__main__":
    sys.exit(main())
