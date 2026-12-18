# Copyright (C) 2026 Shreyas
# SPDX-License-Identifier: GPL-3.0-or-later
"""Photographs of galaxies, clusters and nebulae, placed on the sky.

The list is data/deepsky_photos.tsv: for each object, an image from the
archives of ESO, NSF NOIRLab or ESA/Hubble. Those archives embed in each
image file its credit, its licence and its position on the sky in the
Astronomy Visualization Metadata standard (AVM: a reference point, the
scale, the rotation and the gnomonic projection). This module reads all
three from the file itself, so the credits shown can never drift from the
images, and refuses any image that is not CC BY 4.0 or that is built on the
Digitized Sky Survey.

The placement is checked, not trusted: the brightest stars of the Hipparcos
catalogue inside each frame are projected onto it, and must land on bright
points of the image. Both orders of the rows are tried (AVM follows FITS,
with rows counted up from the bottom, but files differ); one must match.

Each image is then brought to linear light, its sky background taken off,
and resized to at most MAX_SIDE pixels, in linear light. The changes are
recorded, as CC BY 4.0 asks. photos.tsv says where each pixel is on the sky
and how bright the object is, so the app shows it at its true size, angle
and surface brightness.

Requires numpy and Pillow (the `maps` extra in pyproject.toml).
"""

from __future__ import annotations

import html
import math
import re
import struct
import urllib.request
from dataclasses import dataclass

ARCHIVES = {
    "eso": "https://cdn.eso.org/images/{size}/{id}.jpg",
    "noirlab": "https://storage.noirlab.edu/media/archives/images/{size}/{id}.jpg",
    "esahubble": "https://cdn.esahubble.org/archives/images/{size}/{id}.jpg",
}
# Tried in order: the largest that is not far larger than needed.
SIZES = ("publicationjpg", "large", "screen")
MAX_SIDE = 1024
# Credits that mean the image is built on survey plates whose terms are not
# free; such images are refused.
REFUSED_CREDITS = ("Digitized Sky Survey", "Digital Sky Survey", "DSS")
LICENCE = "Creative Commons Attribution 4.0"
# Published photos are stretched to show faint detail beside bright, which
# flattens the range between them. The app takes each pixel's linear
# luminance to this power to undo a typical stretch before setting the
# object's mean to its catalogue surface brightness: a choice of look, not
# a measurement.
STRETCH = 2.0
# When an object's brightness is not known: a faint nebula.
DEFAULT_MAG_ARCSEC2 = 22.0
# Each image is fitted to the brightest stars over it: moved by at most
# MAX_SHIFT_PX at its centre, scaled by at most MAX_RESCALE and turned by at
# most MAX_TURN_DEG. Those stars must then land within STAR_TOLERANCE_PX of
# a bright point (the median over them; pixels of the resized image).
MAX_SHIFT_PX = 8.0
MAX_RESCALE = 0.01
MAX_TURN_DEG = 1.0
STAR_TOLERANCE_PX = 1.5
# The stars a frame is checked against: its brightest in Gaia DR3, fetched
# from ESA's Gaia archive, else from VizieR, or failing both the app's own
# to CHECK_MAG.
GAIA_ARCHIVE = "https://gea.esac.esa.int/tap-server/tap/sync"
GAIA_TABLE = "I/355/gaiadr3"
GAIA_FAINTEST = 16.0
GAIA_FAINTEST_WIDE = 13.0
# In crowded fields (globular clusters, the Milky Way's centre) VizieR may
# give up sorting every star to G 16; asked again, only to this.
GAIA_FAINTEST_CROWDED = 13.0
# Wider frames (radius, degrees) hold enough Hipparcos stars, and VizieR
# cannot sort Gaia over them in time. M33's frame, 0.74, is the widest
# checked against Gaia.
GAIA_WIDEST = 0.75
GAIA_ROWS = 200
# VizieR is asked for every star to the limit, unsorted, at most this
# many, and the brightest GAIA_ROWS are kept here: its mirrors stop a
# request whose sorting takes a minute, as it does in crowded fields, but
# send unsorted stars as they are found. An answer this long was cut
# short, and the brighter limit is asked for instead.
GAIA_FETCH_MAX = 5000
CHECK_MAG = 11.5
CHECK_STARS = 20
MIN_STARS = 5


@dataclass
class Avm:
    ref: tuple[float, float]       # RA, Dec of the reference point, degrees
    pixel: tuple[float, float]     # its pixel, FITS: 1-based
    dimension: tuple[float, float]  # the image size the solution is for
    scale: tuple[float, float]     # degrees per pixel (x is negative when east is left)
    rotation: float                # degrees
    credit: str
    terms: str
    title: str


def xmp_avm(data: bytes) -> Avm:
    i, j = data.find(b"<x:xmpmeta"), data.find(b"</x:xmpmeta>")
    if i < 0 or j < 0:
        raise ValueError("no XMP metadata")
    x = data[i:j].decode("utf-8", "replace")

    def text(tag):
        m = (re.search(re.escape(tag) + r"\s*=\s*\"([^\"]*)\"", x)
             or re.search(r"<" + re.escape(tag) + r">(.*?)</" + re.escape(tag) + ">", x, re.S))
        return " ".join(re.sub(r"<[^>]+>", " ", m.group(1)).split()) if m else ""

    def numbers(tag):
        return tuple(float(v) for v in text(tag).split())

    if text("avm:Spatial.CoordinateFrame") not in ("ICRS", "FK5"):
        raise ValueError(f"coordinate frame {text('avm:Spatial.CoordinateFrame')!r}")
    if text("avm:Spatial.CoordsystemProjection") != "TAN":
        raise ValueError("not a gnomonic (TAN) projection")
    if text("avm:Spatial.Quality") != "Full":
        raise ValueError("its sky position is not marked full quality")
    return Avm(numbers("avm:Spatial.ReferenceValue"), numbers("avm:Spatial.ReferencePixel"),
               numbers("avm:Spatial.ReferenceDimension"), numbers("avm:Spatial.Scale"),
               float(text("avm:Spatial.Rotation") or 0.0), tidy_credit(html.unescape(text("photoshop:Credit"))),
               text("xmpRights:UsageTerms"), html.unescape(text("dc:title")))


PAGES = {
    "eso": "https://www.eso.org/public/images/{id}/",
    "noirlab": "https://noirlab.edu/public/images/{id}/",
    "esahubble": "https://esahubble.org/images/{id}/",
}


@dataclass
class Entry:
    object: str
    archive: str
    image: str

    @property
    def page(self) -> str:
        return PAGES[self.archive].format(id=self.image)


def read_list(path) -> list[Entry]:
    """data/deepsky_photos.tsv: object, archive, image, one per line."""
    entries, seen = [], set()
    for n, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if not line.strip() or line.startswith("#"):
            continue
        cols = line.split("\t")
        if cols[0] == "object":
            continue
        if len(cols) != 3 or cols[1] not in ARCHIVES or not re.fullmatch(r"[a-z0-9-]+", cols[2]):
            raise SystemExit(f"{path}:{n}: expected object, archive ({', '.join(ARCHIVES)}) and image id")
        if cols[2] in seen or cols[0] in {e.object for e in entries}:
            raise SystemExit(f"{path}:{n}: {cols[0]} or {cols[2]} is listed twice")
        seen.add(cols[2])
        entries.append(Entry(*cols))
    return entries


def fetch(entry: Entry, user_agent: str) -> tuple[bytes, str]:
    """The image, at the first size the archive has, and where it came from."""
    errors = []
    for size in SIZES:
        url = ARCHIVES[entry.archive].format(size=size, id=entry.image)
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": user_agent}),
                                        timeout=600) as r:
                return r.read(), url
        except Exception as e:  # noqa: BLE001 - try the next size
            errors.append(f"{size}: {e}")
    raise SystemExit(f"photos: {entry.image}: no image could be fetched ({'; '.join(errors)})")


def tidy_credit(credit: str) -> str:
    """The archive's credit as written, with its lines kept apart: some
    files run "Image Processing:", "Acknowledgments:" or "CFHT image:" onto
    the line before, or end in a stray slash."""
    credit = re.sub(r"(?<=[^\s;,.:])\s*(Image [Pp]rocessing:|Acknowledge?ments?:)", r". \1", credit)
    credit = credit.replace("( ", "(").replace(" )", ")")
    credit = re.sub(r"(?<=[^\s;,.:])\s+(?=[A-Z]{2,}[A-Za-z]* image:)", ". ", credit)
    return credit.strip().rstrip("/").strip()


def admissible(avm: Avm) -> str | None:
    """Why the image cannot be used, if it cannot."""
    if LICENCE not in avm.terms:
        return f"its terms are not {LICENCE} ({avm.terms!r})"
    if not avm.credit:
        return "it names no credit"
    for refused in REFUSED_CREDITS:
        if re.search(r"\b" + re.escape(refused) + r"\b", avm.credit):
            return f"it is built on the Digitized Sky Survey ({avm.credit!r})"
    return None


def tangent(ra0, dec0, ra, dec):
    """Gnomonic offsets (east, north), degrees, of (ra, dec) from (ra0, dec0); arrays welcome."""
    import numpy as np
    ra0, dec0, ra, dec = (np.radians(v) for v in (ra0, dec0, ra, dec))
    c = np.sin(dec0) * np.sin(dec) + np.cos(dec0) * np.cos(dec) * np.cos(ra - ra0)
    xi = np.cos(dec) * np.sin(ra - ra0) / c
    eta = (np.cos(dec0) * np.sin(dec) - np.sin(dec0) * np.cos(dec) * np.cos(ra - ra0)) / c
    return np.degrees(xi), np.degrees(eta), c


def placement(avm: Avm, width: int, height: int):
    """For an image of `width` x `height`: the matrix M and centre (cx, cy)
    such that a point px, py (pixels from the top-left corner) is at
    tangent offsets M (px - cx, py - cy) from the reference, in degrees.
    AVM follows FITS: pixel (1, 1) is the centre of the bottom-left pixel,
    and the rotation is CROTA2."""
    s = width / avm.dimension[0]
    c1, c2 = avm.scale[0] / s, avm.scale[1] / s
    rho = math.radians(avm.rotation)
    cd = [[c1 * math.cos(rho), -c2 * math.sin(rho)], [c1 * math.sin(rho), c2 * math.cos(rho)]]
    crpix1 = (avm.pixel[0] - 0.5) * s + 0.5
    crpix2 = (avm.pixel[1] - 0.5) * s + 0.5
    # FITS pixel (p1, p2) is (px + 0.5, height + 0.5 - py).
    cx, cy = crpix1 - 0.5, height + 0.5 - crpix2
    return [[cd[0][0], -cd[0][1]], [cd[1][0], -cd[1][1]]], cx, cy


def to_pixels(m, cx, cy, xi, eta):
    import numpy as np
    det = m[0][0] * m[1][1] - m[0][1] * m[1][0]
    px = cx + (m[1][1] * xi - m[0][1] * eta) / det
    py = cy + (-m[1][0] * xi + m[0][0] * eta) / det
    return np.asarray(px), np.asarray(py)


def bright_stars(stars_bin):
    """RA, Dec (degrees) and magnitude of the app's own stars to CHECK_MAG:
    the check when no Gaia list was fetched."""
    import numpy as np
    data = stars_bin.read_bytes()
    count = struct.unpack("<8sIIIId32s", data[:64])[3]
    rec = np.frombuffer(data[64:64 + count * 40], dtype=np.dtype([("dir", "<f4", 3), ("vmag", "<f4"), ("vel", "<f4", 3),
                                                                  ("bv", "<f4"), ("hip", "<u4"), ("plx", "<f4")]))
    rec = rec[rec["vmag"] < CHECK_MAG]
    d = rec["dir"].astype(np.float64)
    return (np.degrees(np.arctan2(d[:, 1], d[:, 0])) % 360.0, np.degrees(np.arcsin(np.clip(d[:, 2], -1, 1))), rec["vmag"])


def gaia_cone(avm: Avm, faintest: float | None = None) -> tuple[float, float] | None:
    """The radius (degrees) around the frame and the faintest G its Gaia
    stars are fetched to (`faintest` if given); none for a frame too wide."""
    radius = 0.5 * math.hypot(avm.dimension[0] * avm.scale[0], avm.dimension[1] * avm.scale[1])
    if radius > GAIA_WIDEST:
        return None
    return radius, faintest if faintest is not None else GAIA_FAINTEST if radius < 0.3 else GAIA_FAINTEST_WIDE


def gaia_archive_url(avm: Avm) -> str | None:
    """ESA's Gaia archive, asked in ADQL for the brightest Gaia DR3 stars
    over the frame, sorted: its index answers even a globular cluster in
    seconds. None for a frame too wide."""
    import urllib.parse
    cone = gaia_cone(avm)
    if cone is None:
        return None
    radius, limit = cone
    adql = (f"SELECT TOP {GAIA_ROWS} ra, dec, phot_g_mean_mag FROM gaiadr3.gaia_source "
            f"WHERE 1=CONTAINS(POINT('ICRS', ra, dec), CIRCLE('ICRS', {avm.ref[0]:.6f}, {avm.ref[1]:.6f}, "
            f"{radius:.4f})) AND phot_g_mean_mag < {limit} ORDER BY phot_g_mean_mag")
    return GAIA_ARCHIVE + "?" + urllib.parse.urlencode(
        {"REQUEST": "doQuery", "LANG": "ADQL", "FORMAT": "csv", "QUERY": adql})


def gaia_query(avm: Avm, faintest: float | None = None) -> str | None:
    """The VizieR query for the brightest Gaia DR3 stars over the frame, to
    G `faintest` if given; none for a frame too wide."""
    import urllib.parse
    cone = gaia_cone(avm, faintest)
    if cone is None:
        return None
    radius, limit = cone
    return "/viz-bin/asu-tsv?" + urllib.parse.urlencode({
        "-source": GAIA_TABLE, "-c": f"{avm.ref[0]:.6f} {avm.ref[1]:+.6f}", "-c.rd": f"{radius:.4f}",
        "-out": "RA_ICRS,DE_ICRS,Gmag", "-out.max": str(GAIA_FETCH_MAX), "Gmag": f"<{limit}"})


def parse_gaia(text: str):
    """RA, Dec (degrees) and G magnitude of the brightest GAIA_ROWS stars in
    an answer from ESA's Gaia archive (CSV) or VizieR (TSV); an error if the
    answer was cut short."""
    import numpy as np
    rows, header = [], None
    archive = text.lstrip().startswith("ra,dec,phot_g_mean_mag")
    expected = ["ra", "dec", "phot_g_mean_mag"] if archive else ["RA_ICRS", "DE_ICRS", "Gmag"]
    for line in text.splitlines():
        if not line or line.startswith("#"):
            continue
        cols = line.split("," if archive else "\t")
        if header is None:
            header = cols
            if header[:3] != expected:
                raise ValueError("not an answer to the Gaia query")
            continue
        try:
            rows.append([float(c) for c in cols[:3]])
        except ValueError:
            continue  # the units and dashes under the header
    if header is None:
        raise ValueError("not an answer to the Gaia query")
    if len(rows) >= GAIA_FETCH_MAX:
        raise ValueError(f"cut short at {len(rows)} stars")
    a = np.array(rows, dtype=np.float64).reshape(-1, 3)
    a = a[np.argsort(a[:, 2], kind="stable")][:GAIA_ROWS]
    return a[:, 0], a[:, 1], a[:, 2]


def star_check(luma, m, cx, cy, avm: Avm, stars):
    """For each of the brightest stars in the frame, where the placement
    puts it, and how far (pixels, right and down) the brightest blob near
    it is from there."""
    import numpy as np
    h, w = luma.shape
    ra, dec, mag = stars
    xi, eta, c = tangent(avm.ref[0], avm.ref[1], ra, dec)
    px, py = to_pixels(m, cx, cy, xi, eta)
    inside = (c > 0) & (px > 8) & (px < w - 8) & (py > 8) & (py < h - 8)
    order = np.argsort(mag[inside])[:CHECK_STARS]
    offsets = []
    for x, y in zip(px[inside][order], py[inside][order]):
        r = 6
        x0, y0 = int(x) - r, int(y) - r
        patch = luma[y0:y0 + 2 * r + 1, x0:x0 + 2 * r + 1]
        if patch.size == 0 or patch.max() <= 0:
            continue
        # The centre of the brightest blob: a saturated star is flat on top.
        top = patch >= 0.9 * patch.max()
        yy, xx = np.nonzero(top)
        weight = patch[top]
        bx, by = (xx * weight).sum() / weight.sum(), (yy * weight).sum() / weight.sum()
        offsets.append((x, y, x0 + bx + 0.5 - x, y0 + by + 0.5 - y))
    return np.array(offsets, dtype=np.float64).reshape(-1, 4)


def similarity(found):
    """The turn, scale and shift (a, b, dx, dy: x' = a x - b y + dx,
    y' = b x + a y + dy) that best take the stars where the placement put
    them to where they are, by least squares."""
    import numpy as np
    x, y = found[:, 0], found[:, 1]
    tx, ty = x + found[:, 2], y + found[:, 3]
    one, zero = np.ones_like(x), np.zeros_like(x)
    a = np.concatenate([np.stack([x, -y, one, zero], 1), np.stack([y, x, zero, one], 1)])
    return np.linalg.lstsq(a, np.concatenate([tx, ty]), rcond=None)[0]


def register(luma, avm: Avm, stars):
    """The placement, fitted to the brightest stars over the frame (a small
    turn, scale and shift); how far that moved the frame's centre, and the
    stars' median distance from where it then puts them (pixels), over how
    many stars."""
    import numpy as np
    h, w = luma.shape
    m, cx, cy = placement(avm, w, h)
    found = star_check(luma, m, cx, cy, avm, stars)
    if len(found) < MIN_STARS:
        raise SystemExit(f"photos: only {len(found)} stars to check its sky position against")
    # A first shift, then the fit, without the stars that fit worst.
    shift = np.median(found[:, 2:], axis=0)
    cx, cy = cx + shift[0], cy + shift[1]
    found = star_check(luma, m, cx, cy, avm, stars)
    for _ in range(2):
        if len(found) >= MIN_STARS + 1:
            miss = np.hypot(found[:, 2], found[:, 3])
            keep = miss <= max(2.0 * np.median(miss), 0.5)
            fit = found[keep] if keep.sum() >= MIN_STARS else found
            a, b, dx, dy = similarity(fit)
            turn = np.array([[a, -b], [b, a]])
            if abs(math.hypot(a, b) - 1.0) > MAX_RESCALE or abs(math.degrees(math.atan2(b, a))) > MAX_TURN_DEG:
                raise SystemExit("photos: its sky position is too far off to be fitted "
                                 f"(scale {math.hypot(a, b):.4f}, turn {math.degrees(math.atan2(b, a)):.2f} deg)")
            # Pixel p goes to T p: the centre moves, and M turns back.
            cx, cy = turn @ np.array([cx, cy]) + np.array([dx, dy])
            m = (np.array(m) @ np.linalg.inv(turn)).tolist()
            found = star_check(luma, m, cx, cy, avm, stars)
    ref = placement(avm, w, h)
    moved = float(math.hypot(cx - ref[1], cy - ref[2]))
    if moved > MAX_SHIFT_PX:
        raise SystemExit(f"photos: the stars are {moved:.1f} px from where its sky position puts them")
    miss = float(np.median(np.hypot(found[:, 2], found[:, 3]))) if len(found) else math.inf
    if len(found) < MIN_STARS or miss > STAR_TOLERANCE_PX:
        raise SystemExit(f"photos: the stars do not fall where its sky position puts them "
                         f"(median {miss:.1f} px over {len(found)} stars)")
    return (m, float(cx), float(cy)), moved, miss, len(found)


def process(data: bytes, avm: Avm, obj: dict, stars, log):
    """The image resized, in linear light without its background; its
    placement; and the mean of its linear luminance over the object."""
    import io

    import numpy as np
    from PIL import Image

    import maps
    Image.MAX_IMAGE_PIXELS = 400_000_000
    im = Image.open(io.BytesIO(data)).convert("RGB")
    if abs(im.size[1] / im.size[0] - avm.dimension[1] / avm.dimension[0]) > 0.002:
        raise SystemExit(f"photos: the image is {im.size[0]} x {im.size[1]}, but its sky position is for "
                         f"{avm.dimension[0]:.0f} x {avm.dimension[1]:.0f}")
    k = MAX_SIDE / max(im.size)
    size = (max(1, round(im.size[0] * min(k, 1.0))), max(1, round(im.size[1] * min(k, 1.0))))
    linear = maps.to_linear(np.asarray(im))
    channels = [np.asarray(Image.fromarray(linear[..., c], mode="F").resize(size, Image.Resampling.LANCZOS))
                for c in range(3)]
    rgb = np.clip(np.stack(channels, axis=-1), 0.0, None)
    luma = rgb @ np.array([0.2126, 0.7152, 0.0722])
    w, h = size
    (m, cx, cy), shift, miss, count = register(luma, avm, stars)
    # The sky behind the object, taken off.
    background = np.percentile(rgb.reshape(-1, 3), 2.0, axis=0)
    rgb = np.clip(rgb - background, 0.0, None)
    luma = rgb @ np.array([0.2126, 0.7152, 0.0722])
    top = float(np.percentile(luma, 99.8))
    rgb = rgb * (0.95 / max(top, 1e-9))
    luma = luma * (0.95 / max(top, 1e-9))
    # The mean over the object's catalogue ellipse, as far as the frame holds it.
    yy, xx = np.mgrid[0:h, 0:w] + 0.5
    xi = m[0][0] * (xx - cx) + m[0][1] * (yy - cy)
    eta = m[1][0] * (xx - cx) + m[1][1] * (yy - cy)
    oxi, oeta, _ = tangent(avm.ref[0], avm.ref[1], obj["ra"], obj["dec"])
    pa = math.radians(float(obj.get("pa") or 0.0))
    a = float(obj.get("major") or 10.0) / 120.0
    b = float(obj.get("minor") or obj.get("major") or 10.0) / 120.0
    along = (xi - oxi) * math.sin(pa) + (eta - oeta) * math.cos(pa)
    across = (xi - oxi) * math.cos(pa) - (eta - oeta) * math.sin(pa)
    inside = (along / a) ** 2 + (across / b) ** 2 <= 1.0
    if not inside.any():
        raise SystemExit("photos: the object is not in the frame")
    mean = float((luma[inside] ** STRETCH).mean())
    # The part of the ellipse the frame holds, square arcseconds.
    area = float(inside.sum()) * abs(m[0][0] * m[1][1] - m[0][1] * m[1][0]) * 3600.0 ** 2
    return maps.to_srgb(rgb), (m, cx, cy), (mean, area), (shift, miss, count)


def objects(deepsky_tsv) -> dict[str, dict]:
    """The deep-sky catalogue the app reads, by id."""
    out, header = {}, None
    for line in deepsky_tsv.read_text(encoding="utf-8").splitlines():
        if line.startswith("#") or not line:
            continue
        cols = line.split("\t")
        if header is None:
            header = cols
            continue
        row = dict(zip(header, cols))
        for k in ("ra", "dec"):
            row[k] = float(row[k])
        out[row["id"]] = {k: v for k, v in row.items() if v != ""}
    return out


def brightness(obj: dict, in_frame: float) -> tuple[float, str]:
    """The mean surface brightness the photo shows its object at, over the
    part of its catalogue ellipse in the frame (`in_frame`, square
    arcseconds), and how it was found. All of the object's light is taken to
    be in the frame: a frame that holds only the bright middle of a large
    nebula shows that middle as bright as it is. An open cluster's stars are
    drawn from the star catalogue, so its photo stands only for the
    nebulosity among them."""
    if obj.get("type") == "OCl":
        return DEFAULT_MAG_ARCSEC2, "open cluster: its stars are drawn as stars; a faint nebula"
    # No galaxy or nebula is fainter in V than in B: where the catalogue
    # says so, its V is not the whole object's, and the B magnitude is used.
    mags = [float(obj[k]) for k in ("vmag", "bmag") if obj.get(k)]
    mag = min(mags) if mags else None
    a = float(obj.get("major") or 0)
    b = float(obj.get("minor") or a)
    if mag is not None and a > 0:
        area = min(math.pi / 4.0 * (a * 60.0) * (b * 60.0), in_frame)
        return mag + 2.5 * math.log10(area), "its magnitude over its catalogue ellipse in the frame"
    if obj.get("surface"):
        return float(obj["surface"]), "its catalogue surface brightness"
    return DEFAULT_MAG_ARCSEC2, "unknown: a faint nebula"


HEADER = """\
# Hipparchus deep-sky photographs, written by tools/pipeline/photos.py.
# Each image in photos/ is a photograph from the archive of ESO, NSF NOIRLab or
# ESA/Hubble, under CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/) with
# the credit given here, which is the archive's own, read from the image file. The
# changes made: resized, brought to linear light, its sky background taken off,
# brightened to a common scale, and written as PNG.
# ra, dec: the tangent point, ICRS degrees. cx, cy: where it is in the image,
# pixels from the top-left corner. m00 m01 m10 m11: degrees on the tangent plane
# (east, north) per pixel (right, down). surface: the mean surface brightness to
# show the object at, magnitudes per square arcsecond. stretch: the power the
# app takes each pixel's linear luminance (0 to 1) to, undoing the photo's
# stretch; mean: the mean of that over the object's catalogue ellipse.
"""
COLUMNS = ["image", "object", "width", "height", "ra", "dec", "cx", "cy", "m00", "m01", "m10", "m11",
           "surface", "stretch", "mean", "credit", "licence", "page"]


def build(entries: list[Entry], raw_dir, data_dir, stars, catalogue: dict, log, write_atomic, png_bytes):
    """Every listed photo that can be used, written to data_dir/photos, and
    data_dir/photos.tsv; the manifest's record of them. Each is checked
    against the Gaia stars fetched for it, or else against `stars`."""
    import hashlib
    rows, record, problems = [], [], []
    for e in entries:
        src = raw_dir / f"{e.image}.jpg"
        if not src.exists():
            log(f"photos: {e.image}: missing (run fetch); {e.object} is drawn without a photo")
            continue
        obj = catalogue.get(e.object)
        if obj is None:
            raise SystemExit(f"photos: {e.object} is not in the deep-sky catalogue")
        data = src.read_bytes()
        avm = xmp_avm(data)
        why = admissible(avm)
        if why:
            raise SystemExit(f"photos: {e.image} cannot be used: {why}")
        gaia = raw_dir / f"{e.image}.gaia.tsv"
        checked = parse_gaia(gaia.read_text(encoding="utf-8")) if gaia.exists() else stars
        against = "Gaia DR3" if gaia.exists() else "Hipparcos"
        try:
            srgb, (m, cx, cy), (mean, in_frame), (shift, miss, count) = process(data, avm, obj, checked, log)
        except SystemExit as err:
            problems.append(f"{e.image} ({e.object}): {str(err).removeprefix('photos: ')}")
            continue
        surface, how = brightness(obj, in_frame)
        png = png_bytes(srgb)
        write_atomic(data_dir / "photos" / f"{e.image}.png", png)
        h, w = srgb.shape[:2]
        rows.append([e.image, e.object, str(w), str(h), f"{avm.ref[0]:.6f}", f"{avm.ref[1]:.6f}",
                     f"{cx:.3f}", f"{cy:.3f}", *(f"{v:.8e}" for v in (m[0][0], m[0][1], m[1][0], m[1][1])),
                     f"{surface:.2f}", f"{STRETCH:.2f}", f"{mean:.8f}", avm.credit, "CC BY 4.0", e.page])
        record.append({"image": e.image, "object": e.object, "credit": avm.credit, "page": e.page,
                       "size": [w, h], "checked_against": against, "stars_checked": count,
                       "moved_px": round(shift, 2), "star_offset_px": round(miss, 2), "surface": round(surface, 2), "surface_from": how,
                       "sha256": hashlib.sha256(png).hexdigest()})
        log(f"photos: {e.image} ({e.object}): {w} x {h}, moved {shift:.1f} px; {count} {against} stars "
            f"within {miss:.1f} px, "
            f"{surface:.2f} mag/arcsec²; {avm.credit}")
    if problems:
        raise SystemExit("photos: refused, fix data/deepsky_photos.tsv:\n  " + "\n  ".join(problems))
    for row in rows:
        if any("\t" in c or "\n" in c for c in row):
            raise SystemExit(f"photos: {row[0]}: a field holds a tab or a line break")
    text = HEADER + "\t".join(COLUMNS) + "\n" + "".join("\t".join(r) + "\n" for r in rows)
    write_atomic(data_dir / "photos.tsv", text.encode("utf-8"))
    kept = {r[0] for r in rows}
    for stale in (data_dir / "photos").glob("*.png"):
        if stale.stem not in kept:
            stale.unlink()
            log(f"photos: removed {stale.name}, no longer listed")
    return {"file": "photos.tsv", "count": len(rows), "licence": "CC BY 4.0", "photos": record}
