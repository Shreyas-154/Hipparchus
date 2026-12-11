# Copyright (C) 2026 Shreyas
# SPDX-License-Identifier: GPL-3.0-or-later
"""The major moons of Jupiter, Saturn, Uranus and Neptune, from JPL's
satellite ephemerides, for drawing them beside their planets.

JPL publishes each system as an SPK file (NASA NAIF, generic_kernels/spk/
satellites), public domain; these are the solutions JPL Horizons uses, holding positions to centimetres in files of
up to 2 GB. A planetarium needs kilometres: at Jupiter's distance one
kilometre is 0.0003 arcseconds. So only the records covering the years
wanted are read, by HTTP range requests, and each moon's position
relative to its planet's centre is fitted again with Chebyshev series in
single precision, of the lowest degree that stays within TOLERANCE_KM of
JPL at every tested point. Each planet's centre relative to its system's
barycentre (DE440 gives only the barycentre) is fitted the same way.

The file written, moons.bin, is described in docs/skydata-format.md.

Requires numpy (the `maps` extra in pyproject.toml).
"""

from __future__ import annotations

import math
import struct

from maps import RangeReader

BASE_URL = "https://naif.jpl.nasa.gov/pub/naif/generic_kernels/spk/satellites/"

# NAIF code, the file it is in, and the code of what it is measured from.
# Moons are fitted relative to their planet's centre (x99); the planet's
# centre relative to its system barycentre (x).
SYSTEMS = [
    ("jup365.bsp", [501, 502, 503, 504], 599, 5),
    ("sat441.bsp", [601, 602, 603, 604, 605, 606, 607, 608], 699, 6),
    ("ura184_part-3.bsp", [701, 702, 703, 704, 705], 799, 7),
    ("nep098_part-1.bsp", [801], 899, 8),
]
# Record lengths, days, where JPL's own are far shorter than needed
# (Triton's are half a day for an orbit of nearly six).
INTERVALS = {801: 2.0}

# The years covered, as TDB Julian dates: 1950 January 1 to 2100 January 1.
WINDOW = (2_433_282.5, 2_488_069.5)
TOLERANCE_KM = 5.0
MAX_DEGREE = 28
J2000 = 2_451_545.0
DAY = 86_400.0

MAGIC = b"HIPMOONS"
VERSION = 1
HEADER = struct.Struct("<8sIIdd32s")      # 64 bytes
ENTRY = struct.Struct("<IIddIIQ")         # 40 bytes


class RemoteSpk:
    """The type 2 segments of an SPK file on the web, read in part."""

    def __init__(self, url: str, user_agent: str):
        self.reader = RangeReader(url, user_agent)
        rec = self.reader.read(0, 1024)
        if rec[:8] != b"DAF/SPK ":
            raise SystemExit(f"{url}: not an SPK file")
        nd, ni = struct.unpack("<ii", rec[8:16])
        if (nd, ni) != (2, 6) or rec[88:96] != b"LTL-IEEE":
            raise SystemExit(f"{url}: expected a little-endian SPK with 2 doubles and 6 integers per summary")
        fward = struct.unpack("<i", rec[76:80])[0]
        self.segments = []
        record = fward
        while record:
            r = self.reader.read((record - 1) * 1024, 1024)
            nxt, _prev, count = struct.unpack("<ddd", r[:24])
            for i in range(int(count)):
                o = 24 + i * 40
                start, end = struct.unpack("<dd", r[o:o + 16])
                target, centre, frame, kind, begin, finish = struct.unpack("<6i", r[o + 16:o + 40])
                if kind != 2 or frame != 1:
                    continue
                init, intlen, rsize, n = struct.unpack("<dddd", self.reader.read((finish - 4) * 8, 32))
                self.segments.append({"target": target, "centre": centre, "start": start, "end": end,
                                      "begin": begin, "init": init, "intlen": intlen, "rsize": int(rsize),
                                      "n": int(n)})
            record = int(nxt)

    def series(self, target: int, centre: int, first_jd: float, last_jd: float) -> "Series":
        """The records for `target` relative to `centre` from first_jd to
        last_jd (TDB), read and ready to evaluate."""
        t0, t1 = (first_jd - J2000) * DAY, (last_jd - J2000) * DAY
        parts = []
        for s in self.segments:
            if s["target"] != target or s["centre"] != centre or s["end"] < t0 or s["start"] > t1:
                continue
            k0 = max(0, int((max(t0, s["start"]) - s["init"]) // s["intlen"]) - 1)
            k1 = min(s["n"] - 1, int((min(t1, s["end"]) - s["init"]) // s["intlen"]) + 1)
            parts.append((s, k0, self._records(s, k0, k1)))
        if not parts:
            raise SystemExit(f"no segment for {target} relative to {centre} from JD {first_jd} to {last_jd}")
        return Series(parts)

    def _records(self, s, k0: int, k1: int):
        import numpy as np
        size = s["rsize"] * 8
        start = (s["begin"] - 1) * 8 + k0 * size
        total = (k1 - k0 + 1) * size
        chunk = 4 * 1024 * 1024 // size * size
        data = bytearray()
        for offset in range(0, total, chunk):
            data += self.reader.read(start + offset, min(chunk, total - offset))
        return np.frombuffer(bytes(data), dtype="<f8").reshape(k1 - k0 + 1, s["rsize"])


class Series:
    """Positions (km, ICRF) from the Chebyshev records of one or more
    segments, at any TDB Julian dates they cover."""

    def __init__(self, parts):
        self.parts = parts

    def __call__(self, jd):
        import numpy as np
        et = (np.asarray(jd, dtype=np.float64) - J2000) * DAY
        out = np.full(et.shape + (3,), np.nan)
        for s, k0, records in self.parts:
            inside = (et >= s["start"]) & (et <= s["end"])
            if not inside.any():
                continue
            k = np.clip(((et[inside] - s["init"]) // s["intlen"]).astype(np.int64) - k0, 0, len(records) - 1)
            rec = records[k]
            x = (et[inside] - rec[:, 0]) / rec[:, 1]
            n = (s["rsize"] - 2) // 3
            t = chebyshev_terms(x, n)
            for c in range(3):
                out[inside, c] = np.einsum("ij,ij->i", t, rec[:, 2 + c * n:2 + (c + 1) * n])
        if np.isnan(out).any():
            raise SystemExit("a time fell outside the records read")
        return out


def chebyshev_terms(x, n: int):
    """T_0(x) .. T_{n-1}(x) for each x, as rows."""
    import numpy as np
    t = np.empty(x.shape + (n,))
    t[..., 0] = 1.0
    if n > 1:
        t[..., 1] = x
    for k in range(2, n):
        t[..., k] = 2.0 * x * t[..., k - 1] - t[..., k - 2]
    return t


def fit_degree(position, starts, interval: float, degree: int):
    """Single-precision Chebyshev coefficients [records, 3, degree] for
    records starting at `starts`, and their largest error in km, tested at
    the midpoints between nodes and at the records' ends."""
    import numpy as np
    count = len(starts)
    nodes = np.cos(np.pi * (np.arange(degree) + 0.5) / degree)
    values = position((starts[:, None] + (nodes[None, :] + 1.0) / 2.0 * interval).ravel()).reshape(count, degree, 3)
    coeffs = 2.0 / degree * np.einsum("nk,rnc->rck", chebyshev_terms(nodes, degree), values)
    coeffs[:, :, 0] /= 2.0
    coeffs = coeffs.astype(np.float32)
    probe = np.linspace(-1.0, 1.0, 2 * degree + 1)
    truth = position((starts[:, None] + (probe[None, :] + 1.0) / 2.0 * interval).ravel()).reshape(count, -1, 3)
    model = np.einsum("pk,rck->rpc", chebyshev_terms(probe, degree), coeffs.astype(np.float64))
    return coeffs, float(np.sqrt(((model - truth) ** 2).sum(axis=-1)).max())


def fit(position, start_jd: float, interval: float, count: int):
    """Chebyshev series in single precision, one per record of `interval`
    days, for `position` (a function of TDB Julian dates giving km): the
    lowest degree whose largest error, at the nodes' midpoints and the
    records' ends of every record, is under TOLERANCE_KM. The degree is
    found on a sample of records, then checked on all. Returns (degree,
    coefficients as float32 [count, 3, degree], largest error in km)."""
    import numpy as np
    starts = start_jd + interval * np.arange(count)
    sample = starts[:: max(1, count // 400)]
    degree = next((d for d in range(6, MAX_DEGREE + 1) if fit_degree(position, sample, interval, d)[1] < TOLERANCE_KM),
                  None)
    if degree is None:
        raise SystemExit(f"no fit within {TOLERANCE_KM} km up to degree {MAX_DEGREE}")
    while degree <= MAX_DEGREE:
        parts, worst = [], 0.0
        for i in range(0, count, 4000):
            coeffs, error = fit_degree(position, starts[i:i + 4000], interval, degree)
            parts.append(coeffs)
            worst = max(worst, error)
        if worst < TOLERANCE_KM:
            return degree, np.concatenate(parts), worst
        degree += 1
    raise SystemExit(f"no fit within {TOLERANCE_KM} km up to degree {MAX_DEGREE}")


def systems():
    """(file, target, centre) for everything fitted: each moon relative to
    its planet's centre, and each planet's centre relative to its
    barycentre."""
    out = []
    for file, moons, planet, barycentre in SYSTEMS:
        out += [(file, m, planet) for m in moons] + [(file, planet, barycentre)]
    return out


def build(user_agent: str, log, spans=None, cache=None) -> tuple[bytes, list[dict]]:
    """moons.bin's bytes, and a note of each entry. `spans` (pairs of TDB
    Julian dates) limits it to those stretches, for test excerpts;
    otherwise it covers WINDOW."""
    import numpy as np
    spans = spans or [WINDOW]
    first, last = min(a for a, _ in spans), max(b for _, b in spans)
    files: dict[str, RemoteSpk] = {}
    entries, notes = [], []
    def remote(file: str) -> RemoteSpk:
        if file not in files:
            log(f"moons: reading the segment list of {file}")
            files[file] = RemoteSpk(BASE_URL + file, user_agent)
        return files[file]

    for file, target, centre in systems():
        spk = remote(file)
        # What the target is measured from in its file (the barycentre).
        mine = next(s for s in spk.segments if s["target"] == target)
        base = mine["centre"]
        interval = INTERVALS.get(target, mine["intlen"] / DAY)
        # Each stretch is read on its own: a test excerpt needs a few days
        # around each date, not the years between them.
        for a, b in spans:
            count = max(1, math.ceil((b - a) / interval))
            # A fit already made from the same file and stretch is kept.
            saved = cache / f"{file}-{target}-{centre}-{a}-{b}-{interval}-{TOLERANCE_KM}.npz" if cache else None
            if saved and saved.exists():
                with np.load(saved) as z:
                    degree, coeffs, error = int(z["degree"]), z["coeffs"], float(z["error"])
            else:
                own = spk.series(target, base, a - 3, b + 3)
                if centre == base:
                    def position(jd, own=own):
                        return own(jd)
                else:
                    theirs = spk.series(centre, base, a - 3, b + 3)

                    def position(jd, own=own, theirs=theirs):
                        return own(jd) - theirs(jd)
                degree, coeffs, error = fit(position, a, interval, count)
                if saved:
                    saved.parent.mkdir(parents=True, exist_ok=True)
                    np.savez(saved, degree=degree, coeffs=coeffs, error=error)
            entries.append((target, centre, a, interval, count, degree, coeffs))
            notes.append({"naif": target, "from": centre, "interval_days": interval, "degree": degree,
                          "records": count, "max_error_km": round(error, 3)})
            log(f"moons: {target} from {centre}: {count} records of {interval} d, degree {degree}, "
                f"within {error:.2f} km")
    table = HEADER.size + ENTRY.size * len(entries)
    out = bytearray(HEADER.pack(MAGIC, VERSION, len(entries), first, last, b"\0" * 32))
    offset = table
    for target, centre, a, interval, count, degree, coeffs in entries:
        out += ENTRY.pack(target, centre, a, interval, count, degree, offset)
        offset += coeffs.nbytes
    for *_, coeffs in entries:
        out += np.ascontiguousarray(coeffs, dtype="<f4").tobytes()
    return bytes(out), notes
