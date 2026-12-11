# Copyright (C) 2026 Shreyas
# SPDX-License-Identifier: GPL-3.0-or-later
"""Makes the fonts the app ships, in assets/fonts/.

    python tools/pipeline/fonts.py

The interface uses the fonts DESIGN.md names for the Alidade theme. All
are under the SIL Open Font License 1.1. The script downloads them from
the Google Fonts repository, checks each file against the checksum below,
and writes the fixed cuts the app embeds:

- MarcellusSC-Regular.ttf: copied unchanged. Its licence reserves the name
  "Marcellus", so it is never modified.
- Archivo80-Regular.ttf: Archivo at 80% width and regular weight, with the
  tabular figures made the default so digits never change width.
- Archivo-Regular.ttf: Archivo at full width and regular weight.
- NotoSansGreek80-Regular.ttf: Noto Sans at 80% width, cut down to Greek
  letters and superscript digits. Archivo has no Greek, and star
  designations need it (α Ori, π⁴ Ori).

Archivo and Noto Sans reserve no names. The modified cuts are renamed so
they are not confused with the originals, and stay under the OFL.

Needs fontTools (pip install "fonttools>=4.55").
"""

from __future__ import annotations

import hashlib
import io
import shutil
import sys
import urllib.request
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
OUT = REPO / "assets" / "fonts"
BASE = "https://raw.githubusercontent.com/google/fonts/main/ofl/"
USER_AGENT = "hipparchus-fonts/0.1 (+https://www.gnu.org/licenses/gpl-3.0.html)"

# path under ofl/, sha256 of the file as fetched on 2026-12-10.
SOURCES = {
    "archivo": ("archivo/Archivo%5Bwdth,wght%5D.ttf",
                "0e094a7d3c7c4c25cf1310c4b30014f1dae9332220b1c2c88f4fa996f0b05053"),
    "archivo-ofl": ("archivo/OFL.txt",
                    "108b4e57c9c796d3d38d0428ca7ee39de47ad93187302718d9b2d8864b9b716b"),
    "marcellus": ("marcellussc/MarcellusSC-Regular.ttf",
                  "03044ab65228b0554c9a5c1e63df29d4e58a71857e212801aaf768dfd106bdf0"),
    "marcellus-ofl": ("marcellussc/OFL.txt",
                      "715ba72697e14daa9b29a333545f69bde7c497b9f77d0a2a4c4a5a752d961801"),
    "noto": ("notosans/NotoSans%5Bwdth,wght%5D.ttf",
             "bfb7bb691513f12e734dc346c03a03f784912432d7e3fa8e56efcf906fe86b3d"),
    "noto-ofl": ("notosans/OFL.txt",
                 "cee9892f9f0cc8fe882c9e9537ee6a89621d86ee7ceaf70b02e2b2b1c25c061a"),
}

# Greek and Coptic, superscript and subscript digits, and the primes.
GREEK = list(range(0x0370, 0x0400)) + [0x00B2, 0x00B3, 0x00B9] + list(range(0x2070, 0x20A0)) \
    + [0x2032, 0x2033]


def fetch(name: str) -> bytes:
    path, digest = SOURCES[name]
    req = urllib.request.Request(BASE + path, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(req, timeout=120) as resp:
        data = resp.read()
    got = hashlib.sha256(data).hexdigest()
    if got != digest:
        sys.exit(f"{path}: checksum {got} differs from the pinned {digest}. "
                 "The upstream file changed: check it, then update SOURCES.")
    return data


def rename(font, family: str, style: str = "Regular") -> None:
    """Sets the family and full names, and drops the variable-font names.
    Also keeps the source's timestamp, so the same sources give the same
    bytes on every run."""
    font.recalcTimestamp = False
    name = font["name"]
    full = f"{family} {style}"
    postscript = f"{family.replace(' ', '')}-{style}"
    for record in list(name.names):
        if record.nameID in (16, 17, 21, 22, 25):
            name.removeNames(nameID=record.nameID)
    for name_id, value in ((1, family), (2, style), (3, f"{postscript};Hipparchus"), (4, full),
                           (6, postscript)):
        name.setName(value, name_id, 3, 1, 0x409)
        name.setName(value, name_id, 1, 0, 0)


def tabular_by_default(font) -> None:
    """Points the digits at their tabular forms, so they never change width."""
    gsub = font["GSUB"].table
    swaps = {}
    for record in gsub.FeatureList.FeatureRecord:
        if record.FeatureTag != "tnum":
            continue
        for index in record.Feature.LookupListIndex:
            for sub in gsub.LookupList.Lookup[index].SubTable:
                swaps.update(getattr(sub, "mapping", {}) or {})
    digits = [ord(c) for c in "0123456789"]
    for table in font["cmap"].tables:
        if table.isUnicode():
            for code in digits:
                glyph = table.cmap.get(code)
                if glyph in swaps:
                    table.cmap[code] = swaps[glyph]
    widths = {font["hmtx"][font.getBestCmap()[d]][0] for d in digits}
    if len(widths) != 1:
        sys.exit(f"digits still differ in width: {sorted(widths)}")


def instance(data: bytes, width: float, weight: float):
    from fontTools.ttLib import TTFont
    from fontTools.varLib import instancer
    font = TTFont(io.BytesIO(data))
    return instancer.instantiateVariableFont(font, {"wdth": width, "wght": weight})


def main() -> None:
    try:
        from fontTools import subset
    except ImportError:
        sys.exit('needs fontTools: pip install "fonttools>=4.55"')
    OUT.mkdir(parents=True, exist_ok=True)

    archivo = fetch("archivo")
    narrow = instance(archivo, 80, 400)
    tabular_by_default(narrow)
    rename(narrow, "Archivo80 Hipparchus")
    narrow.save(OUT / "Archivo80-Regular.ttf")

    wide = instance(archivo, 100, 400)
    rename(wide, "Archivo Hipparchus")
    wide.save(OUT / "Archivo-Regular.ttf")

    greek = instance(fetch("noto"), 80, 400)
    options = subset.Options()
    options.layout_features = ["kern", "mark", "mkmk", "ccmp", "locl"]
    options.name_IDs = ["*"]
    options.notdef_outline = True
    sub = subset.Subsetter(options)
    sub.populate(unicodes=GREEK)
    sub.subset(greek)
    rename(greek, "NotoSansGreek80 Hipparchus")
    greek.save(OUT / "NotoSansGreek80-Regular.ttf")

    (OUT / "MarcellusSC-Regular.ttf").write_bytes(fetch("marcellus"))
    for key, target in (("archivo-ofl", "OFL-Archivo.txt"), ("marcellus-ofl", "OFL-MarcellusSC.txt"),
                        ("noto-ofl", "OFL-NotoSans.txt")):
        (OUT / target).write_bytes(fetch(key))

    for path in sorted(OUT.glob("*.ttf")):
        print(f"{path.name}: {path.stat().st_size:,} bytes, sha256 "
              f"{hashlib.sha256(path.read_bytes()).hexdigest()[:16]}")
    shutil.rmtree(OUT / "__pycache__", ignore_errors=True)


if __name__ == "__main__":
    main()
