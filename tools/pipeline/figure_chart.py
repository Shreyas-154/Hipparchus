# Copyright (C) 2026 Shreyas
# SPDX-License-Identifier: GPL-3.0-or-later
"""Draws charts of constellations, for checking figures by eye while
editing data/constellations.tsv.

    python tools/pipeline/figure_chart.py Ori UMa --out charts
    python tools/pipeline/figure_chart.py --all --out charts

Each chart shows the constellation's boundary, its stars to magnitude 6
labelled with their Bayer letter or Flamsteed number and magnitude (stars
outside the boundary in grey), and the figure as written. East is to the
left, as on the sky. Needs Pillow and the files 'skydata.py all' makes.
Not part of the app.
"""
from __future__ import annotations

import argparse
import math
import struct
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

import constellations as con
from skydata import (DATA_DIR, DESIGNATIONS_SOURCE, FIGURES_SOURCE, STAR_HEADER,
                     STAR_RECORD, ZONES_SOURCE, read_vizier)

SIZE = 1000
GREEK = {"alf": "α", "bet": "β", "gam": "γ", "del": "δ", "eps": "ε", "zet": "ζ", "eta": "η", "the": "θ",
         "iot": "ι", "kap": "κ", "lam": "λ", "mu": "μ", "nu": "ν", "xi": "ξ", "omi": "ο", "pi": "π",
         "rho": "ρ", "sig": "σ", "tau": "τ", "ups": "υ", "phi": "φ", "chi": "χ", "psi": "ψ", "ome": "ω"}
SUPERSCRIPT = str.maketrans("0123456789", "⁰¹²³⁴⁵⁶⁷⁸⁹")


def load_stars() -> dict[int, tuple[tuple[float, float, float], float]]:
    data = (DATA_DIR / "stars.bin").read_bytes()
    _, _, size, count, *_ = STAR_HEADER.unpack_from(data)
    out = {}
    for i in range(count):
        x, y, z, vmag, _, _, _, _, hip, _ = STAR_RECORD.unpack_from(data, STAR_HEADER.size + i * size)
        out[hip] = ((x, y, z), vmag)
    return out


def label(d: con.Designation | None) -> str:
    if d is None:
        return ""
    if d.bayer:
        letters = d.bayer.rstrip("0123456789")
        digits = d.bayer[len(letters):].lstrip("0")
        return GREEK.get(letters, letters) + digits.translate(SUPERSCRIPT)
    return str(d.flamsteed) if d.flamsteed else ""


def edge_points(e: con.Edge, step: float = 0.5):
    """Points along a boundary arc, ICRS unit vectors."""
    to_icrs = tuple(zip(*con.ICRS_TO_B1875))
    if e.dec1 == e.dec2:
        n = max(1, math.ceil(abs(e.ra2 - e.ra1) * math.cos(math.radians(e.dec1)) / step))
        pts = [(e.ra1 + (e.ra2 - e.ra1) * k / n, e.dec1) for k in range(n + 1)]
    else:
        n = max(1, math.ceil(abs(e.dec2 - e.dec1) / step))
        pts = [(e.ra1, e.dec1 + (e.dec2 - e.dec1) * k / n) for k in range(n + 1)]
    return [con._apply(to_icrs, con.from_spherical(ra, dec)) for ra, dec in pts]


class Projection:
    """Stereographic, centred on `c`, east to the left."""

    def __init__(self, c, points):
        self.c = c
        up = (0.0, 0.0, 1.0) if abs(c[2]) < 0.99 else (1.0, 0.0, 0.0)
        e = (up[1] * c[2] - up[2] * c[1], up[2] * c[0] - up[0] * c[2], up[0] * c[1] - up[1] * c[0])
        n = math.sqrt(sum(x * x for x in e))
        self.east = tuple(x / n for x in e)
        self.north = (c[1] * self.east[2] - c[2] * self.east[1], c[2] * self.east[0] - c[0] * self.east[2],
                      c[0] * self.east[1] - c[1] * self.east[0])
        reach = max(max(abs(x), abs(y)) for x, y in (self.plane(p) for p in points))
        self.scale = 0.43 * SIZE / max(reach, 1e-3)

    def plane(self, v):
        d = sum(a * b for a, b in zip(v, self.c))
        k = 2.0 / (1.0 + d) if d > -0.9 else 20.0
        return (k * sum(a * b for a, b in zip(v, self.east)), k * sum(a * b for a, b in zip(v, self.north)))

    def __call__(self, v):
        x, y = self.plane(v)
        return (SIZE / 2 - x * self.scale, SIZE / 2 + 30 - y * self.scale)

    def visible(self, v):
        if sum(a * b for a, b in zip(v, self.c)) < 0.2:
            return False
        x, y = self(v)
        return -50 < x < SIZE + 50 and -50 < y < SIZE + 50


def chart(abbr: str, zones, edges, stars, designations, cons, errors, out: Path) -> Path:
    mine = [e for e in edges if abbr in (e.left, e.right)]
    border = [p for e in mine for p in edge_points(e)]
    sx, sy, sz = (sum(p[i] for p in border) for i in range(3))
    n = math.sqrt(sx * sx + sy * sy + sz * sz)
    proj = Projection((sx / n, sy / n, sz / n), border)

    img = Image.new("RGB", (SIZE, SIZE), (8, 10, 16))
    draw = ImageDraw.Draw(img)
    try:
        font = ImageFont.truetype("arial.ttf", 15)
        small = ImageFont.truetype("arial.ttf", 11)
        title = ImageFont.truetype("arial.ttf", 22)
    except OSError:
        font = small = title = ImageFont.load_default()

    for e in edges:
        pts = edge_points(e)
        if not any(proj.visible(p) for p in pts):
            continue
        colour = (150, 120, 70) if e in mine else (55, 50, 45)
        draw.line([proj(p) for p in pts], fill=colour, width=2 if e in mine else 1)

    by_abbr = {c.abbr: c for c in cons}
    for c in cons:
        for line in c.lines:
            pts = [stars[h][0] for h in line if h in stars]
            if not any(proj.visible(p) for p in pts):
                continue
            colour = (90, 150, 255) if c.abbr == abbr else (40, 60, 100)
            draw.line([proj(p) for p in pts], fill=colour, width=3 if c.abbr == abbr else 1)

    members = []
    for hip, (pos, vmag) in stars.items():
        if vmag > 6.0 or not proj.visible(pos):
            continue
        inside = con.zone_lookup(zones, *con.to_b1875(pos)) == abbr
        x, y = proj(pos)
        r = max(1.0, 6.5 - 1.1 * vmag)
        shade = (235, 235, 225) if inside else (110, 110, 110)
        draw.ellipse([x - r, y - r, x + r, y + r], fill=shade)
        text = label(designations.get(hip))
        if inside and (vmag <= 5.5 or text):
            members.append((vmag, hip))
            tag = f"{text} {vmag:.1f}" if text else f"HIP{hip} {vmag:.1f}"
            draw.text((x + r + 3, y - 9), tag, fill=(230, 200, 140) if vmag < 4.5 else (150, 140, 120),
                      font=font if vmag < 4.5 else small)
        elif not inside and vmag <= 3.5:
            draw.text((x + r + 3, y - 8), f"{text} {designations[hip].cst if hip in designations else ''}",
                      fill=(110, 110, 110), font=small)

    c = by_abbr.get(abbr)
    head = f"{abbr}  {c.name if c else ''}   ({len(c.lines) if c else 0} lines)"
    draw.text((20, 14), head, fill=(240, 240, 240), font=title)
    mine_errors = [e for e in errors if f"{abbr}" in e]
    for i, e in enumerate(mine_errors[:6]):
        draw.text((20, 44 + 16 * i), e[:120], fill=(255, 110, 90), font=small)
    draw.text((20, SIZE - 24), "E ←   (north up, stars to V 6; grey = outside the boundary)", fill=(120, 120, 120),
              font=small)
    path = out / f"{abbr}.png"
    img.save(path)
    return path


def main(argv=None) -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("abbr", nargs="*", help="constellation abbreviations, e.g. Ori UMa")
    ap.add_argument("--all", action="store_true", help="every constellation")
    ap.add_argument("--out", type=Path, default=Path("charts"))
    args = ap.parse_args(argv)

    zones = con.parse_zones(read_vizier(ZONES_SOURCE[2]))
    edges = con.boundary_edges(zones)
    stars = load_stars()
    positions = {h: p for h, (p, _) in stars.items()}
    designations = con.parse_designations(read_vizier(DESIGNATIONS_SOURCE[2]), set(stars))
    cons, errors = con.parse_figures(FIGURES_SOURCE.read_text(encoding="utf-8"), designations, zones, positions)
    for e in errors:
        print("problem:", e)
    wanted = sorted({z.cst for z in zones}) if args.all else args.abbr
    args.out.mkdir(parents=True, exist_ok=True)
    for abbr in wanted:
        print(chart(abbr, zones, edges, stars, designations, cons, errors, args.out))


if __name__ == "__main__":
    main()
