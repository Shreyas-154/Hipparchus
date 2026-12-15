# Copyright (C) 2026 Shreyas
# SPDX-License-Identifier: GPL-3.0-or-later
"""Towns and cities from GeoNames, for finding a place without a network.

GeoNames (https://www.geonames.org) publishes every populated place with at
least 500 people, or that is the seat of a region, as `cities500`, with its
coordinates, height and IANA time zone. Its table of other names, tagged by
language, gives each place's English names (Munich, Bombay) and its names in
its own country's languages (München, Wien), so either finds it. Both are
under CC BY 4.0; the file this module writes carries that licence and credit.

The file is places.tsv (docs/skydata-format.md): countries, regions and
time zones each written once, then one line per place, the most populous
first.

Pure functions; skydata.py does the downloading and writing.
"""

from __future__ import annotations

import io
import unicodedata
import zipfile
from dataclasses import dataclass
from pathlib import Path

FORMAT = 1
BASE_URL = "https://download.geonames.org/export/dump/"
CITIES = "cities500.zip"
CITIES_TXT = "cities500.txt"
REGIONS = "admin1CodesASCII.txt"
COUNTRIES = "countryInfo.txt"
ALTERNATES = "alternateNamesV2.zip"
ALTERNATES_TXT = "alternateNamesV2.txt"
LICENCE = "CC BY 4.0"
CREDIT = "GeoNames (https://www.geonames.org)"

# Feature codes of places that are gone or no longer lived in: historical,
# abandoned, destroyed, and former capitals.
GONE = {"PPLH", "PPLQ", "PPLW", "PPLCH"}
MAX_ALTERNATES = 8
MAX_NAME = 60
# GeoNames' height from the SRTM or GTOPO30 model where nothing was
# measured; this value means the model had nothing there (the sea).
NO_HEIGHT = -9999


@dataclass
class Place:
    name: str
    region: int
    latitude: float
    longitude: float
    height: int
    zone: int
    population: int
    alternates: list[str]


def fold(text: str) -> str:
    """Lower case, accents and punctuation dropped: how names compare."""
    text = unicodedata.normalize("NFKD", text.lower())
    return "".join(c for c in text if c.isalnum())


def latin(text: str) -> bool:
    """True if every letter is Latin: what the app's fonts can show and
    what most keyboards type."""
    return all(not c.isalpha() or ord(c) < 0x250 or 0x1E00 <= ord(c) < 0x1F00 for c in text)


def usable(text: str) -> bool:
    """A name fit for the file: one line, no separators, not too long."""
    return bool(text.strip()) and len(text) <= MAX_NAME and not any(c in text for c in "\t;\r\n")


def alternates(name: str, ascii_name: str, others: list[str]) -> list[str]:
    """Other names a place is searched by, in Latin script: the ASCII
    spelling where it differs, then `others` in their order. A name that
    folds to one already kept is left out."""
    seen = {fold(name)}
    out = []
    for alt in [ascii_name] + others:
        alt = alt.strip()
        if not usable(alt) or not latin(alt) or any(c.isdigit() for c in alt):
            continue
        key = fold(alt)
        if not key or key in seen:
            continue
        seen.add(key)
        out.append(alt)
        if len(out) == MAX_ALTERNATES:
            break
    return out


def read_other_names(path: Path, languages: dict[int, set[str]]) -> dict[int, list[str]]:
    """Other names from alternateNamesV2, for the places in `languages`
    (GeoNames id to the languages wanted for it): preferred names first,
    colloquial ones and those for links or codes left out. Historic names
    are kept: people still search for Bombay."""
    found: dict[int, list[tuple[int, str]]] = {}
    with zipfile.ZipFile(path) as z, z.open(ALTERNATES_TXT) as raw:
        for line in io.TextIOWrapper(raw, encoding="utf-8"):
            f = line.rstrip("\n").split("\t")
            if len(f) < 8 or not f[1].isdigit():
                continue
            wanted = languages.get(int(f[1]))
            if wanted is None or f[2] not in wanted or f[6] == "1":
                continue
            # Preferred first, then current, then historic.
            rank = 0 if f[4] == "1" else 2 if f[7] == "1" else 1
            found.setdefault(int(f[1]), []).append((rank, f[3]))
    return {g: [n for _, n in sorted(names, key=lambda rn: rn[0])] for g, names in found.items()}


@dataclass
class Country:
    iso3: str
    name: str
    # Its languages, as GeoNames tags names: "de", "fr", not "de-AT".
    languages: set[str]


def read_countries(text: str) -> dict[str, Country]:
    """ISO code to the country, from countryInfo.txt."""
    out = {}
    for line in text.splitlines():
        if not line or line.startswith("#"):
            continue
        f = line.split("\t")
        if len(f) > 15 and len(f[0]) == 2 and usable(f[4]):
            languages = {lang.split("-")[0] for lang in f[15].split(",") if lang}
            out[f[0]] = Country(f[1], f[4], languages)
    return out


def read_regions(text: str) -> dict[str, str]:
    """"IN.16" to "Maharashtra", from admin1CodesASCII.txt."""
    out = {}
    for line in text.splitlines():
        f = line.split("\t")
        if len(f) >= 2 and usable(f[1]):
            out[f[0]] = f[1]
    return out


def build(cities: str, region_text: str, country_text: str, other_names: Path, log) -> tuple[str, dict]:
    """The places.tsv text and notes for the manifest. `other_names` is
    alternateNamesV2.zip."""
    countries = read_countries(country_text)
    regions = read_regions(region_text)
    languages = {}
    for line in cities.splitlines():
        f = line.split("\t", 9)
        if len(f) > 8 and f[0].isdigit() and f[8] in countries:
            languages[int(f[0])] = {"en"} | countries[f[8]].languages
    log(f"places: reading other names from {other_names.name}")
    others = read_other_names(other_names, languages)
    region_ids: dict[tuple[str, str], int] = {}
    zone_ids: dict[str, int] = {}
    places: list[Place] = []
    skipped = {"gone": 0, "unusable": 0, "no country": 0, "no zone": 0}
    for line in cities.splitlines():
        f = line.split("\t")
        if len(f) < 19:
            skipped["unusable"] += 1
            continue
        name, country, code = f[1].strip(), f[8], f[7]
        if not f[0].isdigit() or code in GONE:
            skipped["gone"] += 1
            continue
        if not usable(name):
            skipped["unusable"] += 1
            continue
        if country not in countries:
            skipped["no country"] += 1
            continue
        zone = f[17]
        if not zone or "/" not in zone and zone != "UTC":
            skipped["no zone"] += 1
            continue
        try:
            lat, lon = float(f[4]), float(f[5])
            population = int(f[14] or 0)
            height = int(f[15]) if f[15] else int(f[16] or NO_HEIGHT)
        except ValueError:
            skipped["unusable"] += 1
            continue
        if not (-90 <= lat <= 90 and -180 <= lon <= 180):
            skipped["unusable"] += 1
            continue
        if height == NO_HEIGHT:
            height = 0
        height = max(-450, min(8850, height))
        region_name = regions.get(f"{country}.{f[10]}", "")
        key = (country, region_name)
        region = region_ids.setdefault(key, len(region_ids))
        zone_id = zone_ids.setdefault(zone, len(zone_ids))
        places.append(Place(name, region, lat, lon, height, zone_id, population,
                            alternates(name, f[2], others.get(int(f[0]), []))))
    places.sort(key=lambda p: (-p.population, fold(p.name), p.latitude, p.longitude))

    used_countries = sorted({c for c, _ in region_ids})
    lines = [
        f"# Hipparchus places, format {FORMAT}: towns and cities from {CREDIT}, {LICENCE}.",
        "# C iso iso3 name / R country region (numbered from 0) / Z zone (numbered from 0) /",
        "# P name region latitude longitude height_m zone population other;names",
    ]
    for c in used_countries:
        lines.append(f"C\t{c}\t{countries[c].iso3}\t{countries[c].name}")
    for (country, region_name), _ in sorted(region_ids.items(), key=lambda kv: kv[1]):
        lines.append(f"R\t{country}\t{region_name}")
    for zone, _ in sorted(zone_ids.items(), key=lambda kv: kv[1]):
        lines.append(f"Z\t{zone}")
    for p in places:
        lines.append(f"P\t{p.name}\t{p.region}\t{p.latitude:.4f}\t{p.longitude:.4f}\t{p.height}\t{p.zone}"
                     f"\t{p.population}\t{';'.join(p.alternates)}")
    log(f"places: {len(places)} places, {len(region_ids)} regions, {len(used_countries)} countries, "
        f"{len(zone_ids)} time zones; left out {skipped}")
    notes = {"count": len(places), "regions": len(region_ids), "countries": len(used_countries),
             "time_zones": len(zone_ids)}
    return "\n".join(lines) + "\n", notes
