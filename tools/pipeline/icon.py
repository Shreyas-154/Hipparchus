# Copyright (C) 2026 Shreyas
# SPDX-License-Identifier: GPL-3.0-or-later
"""Draws the program's icon: the Hipparchus mark simplified to stay clear
at 16 to 256 pixels. The ring is thicker, with its four ticks; the H with
its bowed stems; and the Sun as a gold dot. The meridians and stars of the
full mark (assets/brand/) are left out, as they blur away when small.

    python tools/pipeline/icon.py

Writes assets/brand/hipparchus.ico (every size Windows asks for, each
drawn at four times its size and scaled down) and the window's icons,
assets/brand/hipparchus-icon-32.png and -64.png. Needs Pillow. Not part
of the app.
"""
from __future__ import annotations

import math
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[2]
BRAND = ROOT / "assets" / "brand"

# The logo's colours: its navy ground, light strokes and gold Sun.
NAVY = (7, 9, 15, 255)
LINE = (221, 227, 240, 255)
SUN = (232, 194, 122, 255)

# Drawn in the mark's own 720-unit square.
UNITS = 720
CENTRE = 360

ICO_SIZES = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256]
WINDOW_SIZES = [32, 64]
SUPERSAMPLE = 4


def draw(size: int) -> Image.Image:
    """The icon at `size` pixels: drawn at SUPERSAMPLE times and scaled down."""
    big = size * SUPERSAMPLE
    scale = big / UNITS
    im = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)

    def p(v: float) -> float:
        return v * scale

    def circle(r: float, **kw) -> None:
        d.ellipse([p(CENTRE - r), p(CENTRE - r), p(CENTRE + r), p(CENTRE + r)], **kw)

    # A navy disc under the ring, so the icon reads on a light taskbar too.
    circle(262, fill=NAVY)
    circle(236, outline=LINE, width=round(p(26)))
    # The four ticks, through the ring and out past it.
    r, out, w = 236, 62, round(p(22))
    for x0, y0, x1, y1 in [(CENTRE, CENTRE - r - out, CENTRE, CENTRE - r + 10),
                           (CENTRE, CENTRE + r - 10, CENTRE, CENTRE + r + out),
                           (CENTRE - r - out, CENTRE, CENTRE - r + 10, CENTRE),
                           (CENTRE + r - 10, CENTRE, CENTRE + r + out, CENTRE)]:
        d.line([p(x0), p(y0), p(x1), p(y1)], fill=LINE, width=w)
    # The H: two stems bowed outward, each an arc of a circle, and its bar.
    top, bottom, sag, inner, stem = 265, 455, 22, 92, 40
    half = (bottom - top) / 2
    radius = (half * half + sag * sag) / (2 * sag)
    reach = math.degrees(math.asin(half / radius))
    mid = (top + bottom) / 2
    for side in (1, -1):
        x_mid = CENTRE - side * inner
        cx = x_mid + side * radius
        box = [p(cx - radius), p(mid - radius), p(cx + radius), p(mid + radius)]
        start, end = (180 - reach, 180 + reach) if side > 0 else (-reach, reach)
        d.arc(box, start, end, fill=LINE, width=round(p(stem)))
    d.rectangle([p(286), p(CENTRE - 17), p(434), p(CENTRE + 17)], fill=LINE)
    # The Sun.
    sx, sy, sr = 482, 236, 30
    d.ellipse([p(sx - sr), p(sy - sr), p(sx + sr), p(sy + sr)], fill=SUN)
    return im.resize((size, size), Image.LANCZOS)


def main() -> None:
    images = {size: draw(size) for size in sorted(set(ICO_SIZES + WINDOW_SIZES))}
    largest = images[max(ICO_SIZES)]
    others = [images[s] for s in ICO_SIZES if s != max(ICO_SIZES)]
    ico = BRAND / "hipparchus.ico"
    largest.save(ico, format="ICO", sizes=[(s, s) for s in ICO_SIZES], append_images=others)
    print(f"icon: {ico} ({', '.join(str(s) for s in ICO_SIZES)} px)")
    for size in WINDOW_SIZES:
        png = BRAND / f"hipparchus-icon-{size}.png"
        images[size].save(png, optimize=True)
        print(f"icon: {png}")


if __name__ == "__main__":
    main()
