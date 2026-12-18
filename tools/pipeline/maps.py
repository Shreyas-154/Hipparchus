# Copyright (C) 2026 Shreyas
# SPDX-License-Identifier: GPL-3.0-or-later
"""Surface maps of the Moon and planets, for drawing their discs up close.

Every map is written the same way, whatever its source: simple cylindrical
(equirectangular), planetocentric latitude from +90° at the top row to
-90° at the bottom, east longitude increasing to the right from -180° at
the left edge (0° in the middle), as an 8-bit sRGB PNG twice as wide as it
is tall. Resizing is done in linear light, so fine detail averages to the
right brightness.

Sources (all free to use and redistribute; credits go in CREDITS.md):

- Moon: LRO LROC WAC colour, from the CGI Moon Kit of NASA's Scientific
  Visualization Studio (public domain).
- Mars: the Viking MDIM 2.1 colorized global mosaic, NASA/JPL/USGS
  Astrogeology (public domain). The source is a single 12.7 GB image stored
  row by row; only the rows needed are read, by HTTP range requests.
- Jupiter: Cassini's map of December 2000, PIA07782, NASA/JPL/Space Science
  Institute (public domain). Its longitudes are System III west of that
  date; the clouds have drifted since, so the map is centred on the Great
  Red Spot and the app turns it with System II, placing the spot at its
  current longitude.
- Mercury: MESSENGER's MDIS global basemap at low incidence angles (LOI, 166 m
  a pixel), NASA/Johns Hopkins University Applied Physics Laboratory/
  Carnegie Institution of Washington and the USGS Astrogeology Science
  Center (public domain): its brightness, not shadows, so it is even
  across the images it is made of (the BDR basemap's mix of lighting shows
  as strips), and the app does the shading. Grey, tinted with Mercury's
  overall colour; read in part, like Mars.
- Pluto: the New Horizons LORRI and MVIC global mosaic of July 2017, 300 m
  a pixel, NASA/JHUAPL/SwRI and the USGS Astrogeology Science Center
  (public domain). It is grey: the app's map is it tinted with Pluto's
  overall colour, as the app draws the disc without a map. What New
  Horizons did not see (most of the south, in winter darkness in 2015) is
  given Pluto's average brightness; from Earth it is turned away. Read in
  part, like Mars.
- Saturn: the globe from Solar System Scope (INOVE), based on NASA imagery,
  CC BY 4.0. Its banding does not depend on longitude. The rings are not a
  picture: the app builds them from published radii and optical depths.

Requires Pillow and numpy (the `maps` extra in pyproject.toml).
"""

from __future__ import annotations

import concurrent.futures
import hashlib
import http.client
import struct
import threading
import urllib.parse
import urllib.request
from dataclasses import dataclass
from pathlib import Path


@dataclass(frozen=True)
class Source:
    name: str
    url: str
    sha256: str
    width: int
    credit: str
    licence: str


MOON = Source(
    name="moon",
    url="https://assets.science.nasa.gov/content/dam/science/cds/svs/a000000/a004700/a004720/lroc_color_poles_4k.tif",
    sha256="918649a7f8ed2f1329b2cd95bb0d25483befdcb60ae1a66db681a637cc21344f",
    width=4096,
    credit="NASA's Scientific Visualization Studio, CGI Moon Kit (LRO LROC WAC colour)",
    licence="public domain (NASA)",
)
JUPITER = Source(
    name="jupiter",
    url="https://assets.science.nasa.gov/content/dam/science/psd/photojournal/pia/pia07/pia07782/PIA07782.tif",
    sha256="f92ffc7a2fa0235c47ec8f1f168dd36bffeb6acc318292b237878a00a48cf7d9",
    width=2048,
    credit="NASA/JPL/Space Science Institute (Cassini, PIA07782)",
    licence="public domain (NASA)",
)
SATURN = Source(
    name="saturn",
    url="https://www.solarsystemscope.com/textures/download/2k_saturn.jpg",
    sha256="54a900ca9bf7ab62e70f862852759abdf342e6d6436a95a2fe9ebdb6bcd3bbac",
    width=2048,
    credit="Solar System Scope (INOVE), based on NASA imagery",
    licence="CC BY 4.0",
)
WHOLE = [MOON, JUPITER, SATURN]

MARS_URL = "https://planetarymaps.usgs.gov/mosaic/Mars_Viking_MDIM21_ClrMosaic_global_232m.tif"
MARS_BYTES = 12_742_411_029
MARS_SIZE = (92_160, 46_080)
MARS_WIDTH = 2048
MARS_CREDIT = "NASA/JPL/USGS Astrogeology Science Center (Viking MDIM 2.1 colorized global mosaic)"
# Source rows read for each output row, spread through its band.
MARS_ROWS_PER_BAND = 2
# The sampled map, as written by this module from the source above.
MARS_SHA256 = "639864d760592807f6e9982e609a5aaa014667fdf0394bbe94800d4fd462fb01"

MERCURY_URL = ("https://planetarymaps.usgs.gov/mosaic/"
               "Mercury_MESSENGER_MDIS_Basemap_LOI_Mosaic_Global_166m.tif")
MERCURY_BYTES = 4_247_471_083
MERCURY_SIZE = (92_160, 46_080)
MERCURY_WIDTH = 2048
MERCURY_CREDIT = ("NASA/Johns Hopkins University Applied Physics Laboratory/Carnegie Institution of "
                  "Washington (MESSENGER MDIS); USGS Astrogeology Science Center (global basemap, low incidence)")
MERCURY_ROWS_PER_BAND = 2
# Mercury's overall colour, as sky-ephem's physical::tint gives it.
MERCURY_TINT = (1.0, 0.92, 0.84)
# The sampled map, as written by this module from the source above.
MERCURY_SHA256 = "b3f3c2b8c44c7300132e4dfc7e6e2080182cd64264185118847cdd83aa7cdf95"

PLUTO_URL = "https://planetarymaps.usgs.gov/mosaic/Pluto_NewHorizons_Global_Mosaic_300m_Jul2017_8bit.tif"
PLUTO_BYTES = 309_806_463
PLUTO_SIZE = (24_888, 12_444)
PLUTO_WIDTH = 2048
PLUTO_CREDIT = ("NASA/Johns Hopkins University Applied Physics Laboratory/Southwest Research Institute "
                "(New Horizons LORRI and MVIC); USGS Astrogeology Science Center (global mosaic, July 2017)")
PLUTO_ROWS_PER_BAND = 2
# Pluto's overall colour, as sky-ephem's physical::tint gives it.
PLUTO_TINT = (1.0, 0.9, 0.78)
# Sputnik Planitia, the bright west lobe of Pluto's heart: centred near
# 20° N and 175° E, some 50° of longitude across. Found in the map (its
# brightest stretch, about 198° E), then checked, so a turned map stops
# the build.
SPUTNIK_LATITUDE = 20.0
SPUTNIK_EXPECTED_EAST = (155.0, 205.0)
# The sampled map, as written by this module from the source above.
PLUTO_SHA256 = "e80ee5e2a569f6511eea3defb9d2c9e3b7f3741f2010e4434292a4eacb8fa63d"

# Jupiter's Great Red Spot in the Cassini map: near 22° S, and (System III
# west) near 50° in December 2000. Found in the image, then checked.
GRS_LATITUDE = -22.0
GRS_EXPECTED_WEST = (35.0, 65.0)


def to_linear(srgb):
    import numpy as np
    c = srgb.astype(np.float32) / 255.0
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def to_srgb(linear):
    import numpy as np
    c = np.clip(linear, 0.0, 1.0)
    s = np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1.0 / 2.4) - 0.055)
    return (s * 255.0 + 0.5).astype(np.uint8)


def resize_linear(rgb, width: int):
    """An RGB uint8 array resized to `width` x `width / 2`, in linear light."""
    import numpy as np
    from PIL import Image
    lin = to_linear(rgb)
    size = (width, width // 2)
    channels = [np.asarray(Image.fromarray(lin[..., k], mode="F").resize(size, Image.Resampling.LANCZOS))
                for k in range(3)]
    return to_srgb(np.stack(channels, axis=-1))


def great_red_spot_west(rgb) -> float:
    """The System III west longitude of the Great Red Spot in the Cassini
    map, whose west longitude runs from 180° at the left edge through 0° in
    the middle: the reddest place in a band around 22° S."""
    import numpy as np
    h, w, _ = rgb.shape
    row = int(round((90.0 - GRS_LATITUDE) / 180.0 * h))
    band = rgb[row - h // 60: row + h // 60].astype(np.float32)
    red = (band[..., 0] - band[..., 2]).mean(axis=0)
    # Smooth over the spot's width (about 12° of longitude).
    k = max(3, w // 30)
    smooth = np.convolve(np.concatenate([red[-k:], red, red[:k]]), np.ones(k) / k, mode="same")[k:-k]
    x = int(np.argmax(smooth))
    east = (x + 0.5) / w * 360.0 - 180.0
    return (-east) % 360.0


def jupiter_centred(rgb):
    """The Cassini map turned so the Great Red Spot is at the middle."""
    import numpy as np
    west = great_red_spot_west(rgb)
    if not GRS_EXPECTED_WEST[0] <= west <= GRS_EXPECTED_WEST[1]:
        raise SystemExit(f"Jupiter map: the Great Red Spot was found at {west:.1f}° W, not near 50° W; "
                         "has the source changed?")
    east = -west
    w = rgb.shape[1]
    shift = int(round(-east / 360.0 * w))
    return np.roll(rgb, shift, axis=1), west


# --- Mars, read in part --------------------------------------------------

class RangeReader:
    """Byte ranges of one large file over HTTPS, one connection per thread."""

    def __init__(self, url: str, user_agent: str):
        # Follow the redirect once, then talk to the final host directly.
        req = urllib.request.Request(url, method="HEAD", headers={"User-Agent": user_agent})
        with urllib.request.urlopen(req, timeout=60) as resp:
            self.url = resp.geturl()
            self.length = int(resp.headers["Content-Length"])
        parts = urllib.parse.urlsplit(self.url)
        self.host, self.path = parts.netloc, parts.path + (f"?{parts.query}" if parts.query else "")
        self.user_agent = user_agent
        self.local = threading.local()

    def read(self, start: int, n: int) -> bytes:
        for attempt in range(4):
            conn = getattr(self.local, "conn", None)
            if conn is None:
                conn = self.local.conn = http.client.HTTPSConnection(self.host, timeout=300)
            try:
                conn.request("GET", self.path, headers={"Range": f"bytes={start}-{start + n - 1}",
                                                        "User-Agent": self.user_agent})
                resp = conn.getresponse()
                data = resp.read()
                if resp.status != 206 or len(data) != n:
                    raise OSError(f"HTTP {resp.status}, {len(data)} bytes for {n}")
                return data
            except (OSError, http.client.HTTPException):
                conn.close()
                self.local.conn = None
                if attempt == 3:
                    raise
        raise AssertionError("unreachable")


def bigtiff_strips(reader: RangeReader) -> tuple[list[int], tuple[int, int]]:
    """Strip offsets and the image size of a BigTIFF that stores each plane
    of an uncompressed 8-bit RGB image as one strip per row."""
    head = reader.read(0, 16)
    if head[:4] != b"II+\x00":
        raise SystemExit("Mars mosaic: not a little-endian BigTIFF")
    ifd = struct.unpack("<Q", head[8:16])[0]
    count = struct.unpack("<Q", reader.read(ifd, 8))[0]
    raw = reader.read(ifd + 8, count * 20)
    tags = {}
    for i in range(count):
        tag, typ, n = struct.unpack("<HHQ", raw[i * 20:i * 20 + 12])
        tags[tag] = (typ, n, raw[i * 20 + 12:i * 20 + 20])

    def scalar(tag):
        typ, n, val = tags[tag]
        return struct.unpack("<Q", val)[0] if typ == 16 else struct.unpack("<I", val[:4])[0] if typ == 4 \
            else struct.unpack("<H", val[:2])[0]

    width, height = scalar(256), scalar(257)
    if (scalar(259), scalar(277), scalar(284), scalar(278)) != (1, 3, 2, 1):
        raise SystemExit("Mars mosaic: expected uncompressed, 3 planes, one row per strip")
    typ, n, val = tags[273]
    offsets_at = struct.unpack("<Q", val)[0]
    size = {16: 8, 4: 4}[typ]
    raw = reader.read(offsets_at, n * size)
    offsets = list(struct.unpack(f"<{n}{'Q' if size == 8 else 'I'}", raw))
    return offsets, (width, height)


def mars_sampled(user_agent: str, log) -> "object":
    """The Mars mosaic at MARS_WIDTH x MARS_WIDTH / 2: each output row the
    mean, in linear light, of MARS_ROWS_PER_BAND source rows spread through
    its band, each averaged across its columns."""
    import numpy as np
    reader = RangeReader(MARS_URL, user_agent)
    if reader.length != MARS_BYTES:
        raise SystemExit(f"Mars mosaic: {reader.length} bytes, not the expected {MARS_BYTES}; check the source")
    offsets, (width, height) = bigtiff_strips(reader)
    if (width, height) != MARS_SIZE or len(offsets) != 3 * height:
        raise SystemExit(f"Mars mosaic: {width} x {height}, {len(offsets)} strips; expected {MARS_SIZE}")
    out_w, out_h = MARS_WIDTH, MARS_WIDTH // 2
    band = height // out_h
    picks = [(j, band * j + int((k + 0.5) * band / MARS_ROWS_PER_BAND))
             for j in range(out_h) for k in range(MARS_ROWS_PER_BAND)]
    acc = np.zeros((out_h, out_w, 3), dtype=np.float64)
    done = [0]
    lock = threading.Lock()

    def row(job):
        j, r = job
        planes = []
        for p in range(3):
            data = reader.read(offsets[p * height + r], width)
            line = to_linear(np.frombuffer(data, dtype=np.uint8))
            planes.append(line.reshape(out_w, width // out_w).mean(axis=1))
        with lock:
            acc[j] += np.stack(planes, axis=-1)
            done[0] += 1
            if done[0] % 256 == 0:
                log(f"Mars: {done[0]} of {len(picks)} rows read")

    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
        list(pool.map(row, picks))
    return to_srgb(acc / MARS_ROWS_PER_BAND)


def tiff_strips(reader: RangeReader, what: str) -> tuple[list[int], tuple[int, int]]:
    """Strip offsets and the image size of a little-endian TIFF or BigTIFF
    that stores an uncompressed 8-bit grey image one row per strip."""
    head = reader.read(0, 16)
    tags = {}
    if head[:4] == b"II*\x00":
        ifd = struct.unpack("<I", head[4:8])[0]
        count = struct.unpack("<H", reader.read(ifd, 2))[0]
        raw = reader.read(ifd + 2, count * 12)
        for i in range(count):
            tag, typ, n, val = struct.unpack("<HHII", raw[i * 12:(i + 1) * 12])
            tags[tag] = (typ, n, val)
    elif head[:4] == b"II+\x00":
        ifd = struct.unpack("<Q", head[8:16])[0]
        count = struct.unpack("<Q", reader.read(ifd, 8))[0]
        raw = reader.read(ifd + 8, count * 20)
        for i in range(count):
            tag, typ, n = struct.unpack("<HHQ", raw[i * 20:i * 20 + 12])
            val = raw[i * 20 + 12:i * 20 + 20]
            # A value that fits is stored in place: a short or long, or an
            # offset to the values.
            tags[tag] = (typ, n, struct.unpack("<Q", val)[0] if typ == 16 or n > 1 else
                         struct.unpack("<I", val[:4])[0] if typ == 4 else struct.unpack("<H", val[:2])[0])
    else:
        raise SystemExit(f"{what}: not a little-endian TIFF")
    width, height = tags[256][2], tags[257][2]
    if (tags[258][2], tags[259][2], tags[277][2], tags[278][2]) != (8, 1, 1, 1):
        raise SystemExit(f"{what}: expected 8-bit, uncompressed, one plane, one row per strip")
    typ, n, at = tags[273]
    size = {4: 4, 16: 8}.get(typ)
    if size is None or n != height:
        raise SystemExit(f"{what}: expected one strip offset per row")
    offsets = list(struct.unpack(f"<{n}{'I' if size == 4 else 'Q'}", reader.read(at, n * size)))
    return offsets, (width, height)


def sputnik_east(rgb) -> float:
    """The east longitude of Sputnik Planitia in a map whose east
    longitude runs from -180° at the left edge: the brightest stretch of
    a band round 20° N, smoothed over the plain's width (some 20°)."""
    import numpy as np
    h, w, _ = rgb.shape
    row = int(round((90.0 - SPUTNIK_LATITUDE) / 180.0 * h))
    band = to_linear(rgb[row - h // 60: row + h // 60]).mean(axis=(0, 2))
    k = max(3, w // 18)
    smooth = np.convolve(np.concatenate([band[-k:], band, band[:k]]), np.ones(k) / k, mode="same")[k:-k]
    x = int(np.argmax(smooth))
    return ((x + 0.5) / w * 360.0 - 180.0) % 360.0


def grey_sampled(what: str, url: str, length: int, size: tuple[int, int], out_w: int, rows_per_band: int,
                 tint: tuple[float, float, float], east_at_left: float, user_agent: str, log):
    """A grey global mosaic, read in part, at out_w x out_w / 2 in this
    module's layout: each output pixel the mean, in linear light, of the
    imaged source pixels in its cell (rows_per_band rows of it), tinted.
    The source is a linear stretch of reflectance, 0 where nothing was
    imaged, with `east_at_left` degrees east at its left edge. What was
    never imaged is given the mean of what was."""
    import numpy as np
    reader = RangeReader(url, user_agent)
    if reader.length != length:
        raise SystemExit(f"{what} mosaic: {reader.length} bytes, not the expected {length}; check the source")
    offsets, (width, height) = tiff_strips(reader, f"{what} mosaic")
    if (width, height) != size:
        raise SystemExit(f"{what} mosaic: {width} x {height}; expected {size}")
    out_h = out_w // 2
    picks = [(j, min(height - 1, int((j + (k + 0.5) / rows_per_band) * height / out_h)))
             for j in range(out_h) for k in range(rows_per_band)]
    edges = np.round(np.arange(out_w) * width / out_w).astype(np.int64)
    total = np.zeros((out_h, out_w))
    count = np.zeros((out_h, out_w))
    done = [0]
    lock = threading.Lock()

    def row(job):
        j, r = job
        line = np.frombuffer(reader.read(offsets[r], width), dtype=np.uint8).astype(np.float64) / 255.0
        seen = (line > 0).astype(np.float64)
        sums, ns = np.add.reduceat(line * seen, edges), np.add.reduceat(seen, edges)
        with lock:
            total[j] += sums
            count[j] += ns
            done[0] += 1
            if done[0] % 256 == 0:
                log(f"{what}: {done[0]} of {len(picks)} rows read")

    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
        list(pool.map(row, picks))
    seen = count > 0
    if seen.mean() < 0.5:
        raise SystemExit(f"{what} mosaic: only {seen.mean():.0%} of the map was imaged; check the source")
    grey = np.where(seen, total / np.maximum(count, 1), (total[seen] / count[seen]).mean())
    # Turned so that -180° east is at the left edge.
    grey = np.roll(grey, int(round((east_at_left + 180.0) / 360.0 * out_w)) % out_w, axis=1)
    return to_srgb(grey[..., None] * np.array(tint)[None, None, :])


def pluto_sampled(user_agent: str, log):
    """The Pluto mosaic, whose left edge is 0° east."""
    return grey_sampled("Pluto", PLUTO_URL, PLUTO_BYTES, PLUTO_SIZE, PLUTO_WIDTH, PLUTO_ROWS_PER_BAND,
                        PLUTO_TINT, 0.0, user_agent, log)


def mercury_sampled(user_agent: str, log):
    """The Mercury basemap, whose left edge is -180° east."""
    return grey_sampled("Mercury", MERCURY_URL, MERCURY_BYTES, MERCURY_SIZE, MERCURY_WIDTH,
                        MERCURY_ROWS_PER_BAND, MERCURY_TINT, -180.0, user_agent, log)


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def png_bytes(rgb) -> bytes:
    import io
    from PIL import Image
    buf = io.BytesIO()
    Image.fromarray(rgb, mode="RGB").save(buf, format="PNG", optimize=True)
    return buf.getvalue()


def read_rgb(path: Path):
    import numpy as np
    from PIL import Image
    Image.MAX_IMAGE_PIXELS = 200_000_000
    with Image.open(path) as im:
        return np.asarray(im.convert("RGB"))
