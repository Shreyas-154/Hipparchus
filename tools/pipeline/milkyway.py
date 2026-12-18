# Copyright (C) 2026 Shreyas
# SPDX-License-Identifier: GPL-3.0-or-later
"""The glow of the Milky Way, for the night sky.

From NASA's Deep Star Maps 2020 (NASA/Goddard Space Flight Center
Scientific Visualization Studio; Gaia DR2: ESA/Gaia/DPAC): the version of
the map that leaves out the Hipparcos and Tycho stars, so that what remains
is the light of the faint stars Hipparchus does not draw one by one. It is
plate carree in ICRF right ascension and declination, centred on 0h with
right ascension increasing to the left, in linear light (OpenEXR).

Changes made here, as the source's credit asks to state them: the map is
smoothed by a Gaussian of one pixel (the speckle of single faint stars),
and scaled so that 0.8 in linear light is the surface brightness of the
brightest broad parts of the Milky Way, the star clouds of Sagittarius:
20.3 magnitudes per square arcsecond in V (Leinert and others 1998, A&AS
127, 1, about 1000 S10 units of integrated starlight). It is written as an
8-bit sRGB PNG with rows from declination +90 down, columns from right
ascension 180 (left) through 0 (middle) to 180 again, as in the source.

Requires numpy, Pillow and OpenEXR (the `maps` extra in pyproject.toml).
"""

from __future__ import annotations

SOURCE_URL = "https://assets.science.nasa.gov/content/dam/science/cds/svs/a000000/a004800/a004851/milkyway_2020_4k.exr"
SOURCE_SHA256 = "2eb802d6e68d170b410f766c7fec07f7518619f6b6708fdc81e9302d93e74fdb"
CREDIT = "NASA/Goddard Space Flight Center Scientific Visualization Studio; Gaia DR2: ESA/Gaia/DPAC"
# The linear value given to the reference surface brightness, leaving room
# for the few brighter places (the Large Magellanic Cloud's bar, clusters).
REFERENCE_VALUE = 0.8
REFERENCE_MAG_ARCSEC2 = 20.3
# The reference is the brightness that the brightest thousandth of the
# sky, smoothed over about a degree, reaches.
REFERENCE_PERCENTILE = 99.9


def blur(a, sigma: float):
    """A separable Gaussian blur of an [h, w, c] array, wrapping east-west."""
    import numpy as np
    r = int(3 * sigma + 0.5)
    k = np.exp(-0.5 * (np.arange(-r, r + 1) / sigma) ** 2)
    k /= k.sum()
    out = np.zeros_like(a)
    for i, w in enumerate(k):
        out += w * np.roll(a, i - r, axis=1)
    a, out = out, np.zeros_like(a)
    padded = np.concatenate([a[:1].repeat(r, 0), a, a[-1:].repeat(r, 0)], axis=0)
    for i, w in enumerate(k):
        out += w * padded[i:i + a.shape[0]]
    return out


def build(exr_path) -> "object":
    """The calibrated map as an [h, w, 3] uint8 sRGB array."""
    import numpy as np
    import OpenEXR
    from maps import to_srgb
    rgb = OpenEXR.File(str(exr_path)).channels()["RGB"].pixels.astype(np.float32)
    rgb = np.nan_to_num(np.clip(rgb, 0.0, None))
    rgb = blur(rgb, 1.0)
    luma = rgb @ np.array([0.2126, 0.7152, 0.0722], dtype=np.float32)
    degree = rgb.shape[1] / 360.0
    smooth = blur(luma[..., None], degree / 2.0)[..., 0]
    reference = float(np.percentile(smooth, REFERENCE_PERCENTILE))
    if not reference > 0.0:
        raise SystemExit("Milky Way map: no light to calibrate by")
    return to_srgb(rgb * (REFERENCE_VALUE / reference))
