# Copyright (C) 2026 Shreyas
# SPDX-License-Identifier: GPL-3.0-or-later
"""Reference values from ERFA for Hipparchus' accuracy tests.

    pip install pyerfa
    python tools/pipeline/golden.py

Writes tests/golden/*.tsv. ERFA is the open, BSD-licensed version of the
IAU's SOFA software; the Rust tests compare against these files offline.
Inputs are chosen values, so the tests check the algorithms, not the IERS
data.
"""

from __future__ import annotations

import datetime as dt
import math
import struct
from pathlib import Path

import erfa

REPO = Path(__file__).resolve().parents[2]
GOLDEN = REPO / "tests" / "golden"
AS2R = math.pi / 648_000.0  # arcseconds to radians

# (label, TT as a Julian date, UT1 − TT in seconds, x_p and y_p in arcsec)
CASES = [
    ("1900-01-01", 2415020.5, -2.8 - 32.184, 0.0, 0.0),
    ("1980-03-21", 2444319.75, -50.5, 0.08, 0.25),
    ("1995-07-01", 2449899.5, -60.8, -0.12, 0.41),
    ("J2000", 2451545.0, -63.83, 0.04, 0.38),
    ("2010-06-15", 2455363.25, -66.07, 0.13, 0.48),
    ("2017-01-01", 2457754.5008, -68.59, 0.02, 0.28),
    ("2026-12-08", 2461383.2090, -69.21, 0.19, 0.33),
    ("2035-02-01", 2464359.6, -71.0, -0.05, 0.30),
    ("2050-12-31", 2470171.4, -80.0, 0.10, 0.35),
    ("2100-06-01", 2488215.0, -200.0, 0.0, 0.0),
]


def split(jd: float) -> tuple[float, float]:
    # Same instant as the single float the Rust side uses, in ERFA's
    # two-part form; jd − 2400000.5 is exact for these magnitudes.
    return 2_400_000.5, jd - 2_400_000.5


def fmt(x: float) -> str:
    return repr(float(x))


def earth_orientation() -> None:
    header = ["label", "jd_tt", "jd_ut1", "xp_arcsec", "yp_arcsec", "gmst", "gast", "dpsi", "deps", "eps_mean"]
    header += [f"npb{i}{j}" for i in range(3) for j in range(3)]
    header += [f"c2t{i}{j}" for i in range(3) for j in range(3)]
    lines = [
        "# Earth orientation from ERFA (pnm06a, gmst06, gst06a, nut06a, obl06, pom00, c2teqx).",
        f"# Generated {dt.date.today().isoformat()} with pyerfa {erfa.__version__} by tools/pipeline/golden.py.",
        "# Angles in radians. Tests require agreement within 1 milliarcsecond.",
        "\t".join(header),
    ]
    for label, jd_tt, ut1_minus_tt, xp, yp in CASES:
        jd_ut1 = jd_tt + ut1_minus_tt / 86_400.0
        tt1, tt2 = split(jd_tt)
        u1, u2 = split(jd_ut1)
        npb = erfa.pnm06a(tt1, tt2)
        gmst = erfa.gmst06(u1, u2, tt1, tt2)
        gast = erfa.gst06a(u1, u2, tt1, tt2)
        dpsi, deps = erfa.nut06a(tt1, tt2)
        eps = erfa.obl06(tt1, tt2)
        pom = erfa.pom00(xp * AS2R, yp * AS2R, erfa.sp00(tt1, tt2))
        c2t = erfa.c2teqx(npb, gast, pom)
        row = [label, fmt(jd_tt), fmt(jd_ut1), fmt(xp), fmt(yp), fmt(gmst), fmt(gast), fmt(dpsi), fmt(deps), fmt(eps)]
        row += [fmt(npb[i][j]) for i in range(3) for j in range(3)]
        row += [fmt(c2t[i][j]) for i in range(3) for j in range(3)]
        lines.append("\t".join(row))
    path = GOLDEN / "earth_orientation.tsv"
    path.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(CASES)} cases -> {path}")


def leap_seconds() -> None:
    lines = [
        "# TAI - UTC from ERFA (dat) for checking the IERS leap-second table.",
        f"# Generated {dt.date.today().isoformat()} with pyerfa {erfa.__version__} by tools/pipeline/golden.py.",
        "year\tmonth\tday\ttai_minus_utc",
    ]
    for y, m, d in [(1972, 1, 1), (1972, 6, 30), (1972, 7, 1), (1980, 1, 1), (1990, 6, 15),
                    (1999, 1, 1), (2005, 12, 31), (2006, 1, 1), (2012, 7, 1), (2015, 6, 30),
                    (2016, 12, 31), (2017, 1, 1), (2026, 12, 8)]:
        lines.append(f"{y}\t{m}\t{d}\t{erfa.dat(y, m, d, 0.5)}")
    path = GOLDEN / "leap_seconds.tsv"
    path.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    print(f"leap seconds -> {path}")


# Observed places: (name, latitude, longitude in degrees, height in metres).
SITES = [
    ("Greenwich", 51.4769, -0.0005, 46.0),
    ("Mauna Kea", 19.8207, -155.4681, 4205.0),
    ("Paranal", -24.6272, -70.4042, 2635.0),
    ("Longyearbyen", 78.2232, 15.6267, 10.0),
    ("South Pole", -89.99, -45.0, 2835.0),
]

# (name, ICRS RA and Dec at J2000 in degrees, proper motion in RA·cos Dec
# and in Dec in mas/yr, parallax in mas). Regulus passes 0.5° from the Sun
# on 2026-08-23, which tests light bending; Rigil Kentaurus and Barnard's
# Star test parallax and fast proper motion.
STARS = [
    ("Sirius", 101.28715533, -16.71611586, -546.01, -1223.07, 379.21),
    ("Vega", 279.23473479, 38.78368896, 200.94, 286.23, 130.23),
    ("Polaris", 37.95456067, 89.26410897, 44.48, -11.85, 7.54),
    ("Rigil Kentaurus", 219.90205833, -60.83399269, -3679.25, 473.67, 754.81),
    ("Barnard's Star", 269.45207511, 4.69339088, -802.803, 10362.542, 548.31),
    ("Regulus", 152.09296244, 11.96720878, -249.40, 4.91, 41.13),
    ("Canopus", 95.98795782, -52.69566138, 19.93, 23.24, 10.55),
    ("Betelgeuse", 88.79293899, 7.40706399, 27.54, 11.30, 6.55),
]

# (UTC as y, m, d, h, min; UT1 - UTC in s; x_p, y_p in arcsec). Earth
# orientation values are chosen, not measured.
DATES = [
    ((1985, 6, 10, 20, 0), 0.19, 0.05, 0.30),
    ((2003, 8, 27, 23, 0), -0.39, 0.24, 0.39),
    ((2026, 8, 23, 12, 0), 0.05, 0.17, 0.42),
    ((2026, 12, 9, 18, 30), 0.07, 0.12, 0.29),
    ((2041, 3, 14, 2, 0), -0.20, 0.00, 0.30),
]

TEMPERATURE_C = 10.0


def standard_pressure(height_m: float) -> float:
    # Same isothermal atmosphere as sky_core::refraction::Atmosphere::standard.
    scale_height = 8.314462618 / (0.0289644 * 9.80665) * (273.15 + TEMPERATURE_C)
    return 1013.25 * math.exp(-height_m / scale_height)


def observed_places() -> None:
    import warnings

    header = ["star", "site", "mjd_utc", "tai_minus_utc", "dut1", "xp_arcsec", "yp_arcsec",
              "lat_deg", "lon_deg", "height_m", "ra_deg", "dec_deg", "pmra_cosdec_mas", "pmdec_mas", "plx_mas",
              "az", "zd", "ra_app", "dec_app", "pressure_hpa", "temperature_c", "az_refracted", "zd_refracted"]
    lines = [
        "# Observed places from ERFA (atco13): catalogue place to azimuth and zenith distance,",
        "# first without air (phpa = 0), then refracted through dry air at the site's standard",
        "# pressure. ra_app/dec_app: topocentric apparent place of date, equinox based (apco13 and",
        "# atciq: the CIRS place with diurnal aberration, minus the equation of the origins).",
        f"# Generated {dt.date.today().isoformat()} with pyerfa {erfa.__version__} by tools/pipeline/golden.py.",
        "# Angles in radians unless named. Tests: 1 arcsecond, refraction from 15 degrees up.",
        "\t".join(header),
    ]
    mas = AS2R / 1000.0
    with warnings.catch_warnings():
        warnings.simplefilter("ignore", erfa.ErfaWarning)  # "dubious year" past the leap-second table
        for (y, mo, d, h, mi), dut1, xp, yp in DATES:
            utc1, utc2 = erfa.dtf2d("UTC", y, mo, d, h, mi, 0.0)
            tai_utc = erfa.dat(y, mo, d, (h + mi / 60.0) / 24.0)
            for site, lat, lon, height in SITES:
                pressure = standard_pressure(height)
                for star, ra, dec, pmra, pmdec, plx in STARS:
                    rc, dc = math.radians(ra), math.radians(dec)
                    args = (rc, dc, pmra * mas / math.cos(dc), pmdec * mas, plx / 1000.0, 0.0,
                            utc1, utc2, dut1, math.radians(lon), math.radians(lat), height, xp * AS2R, yp * AS2R)
                    aob, zob, *_ = erfa.atco13(*args, 0.0, TEMPERATURE_C, 0.0, 0.55)
                    aob2, zob2, *_ = erfa.atco13(*args, pressure, TEMPERATURE_C, 0.0, 0.55)
                    # atco13's own RA/Dec are measured from the crust's pole (after
                    # polar motion), so the apparent place comes from atciq instead.
                    astrom, eo = erfa.apco13(*args[6:], 0.0, TEMPERATURE_C, 0.0, 0.55)
                    ri, di = erfa.atciq(*args[:6], astrom)
                    row = [star, site, fmt(utc1 - 2_400_000.5 + utc2), fmt(tai_utc), fmt(dut1), fmt(xp), fmt(yp),
                           fmt(lat), fmt(lon), fmt(height), fmt(ra), fmt(dec), fmt(pmra), fmt(pmdec), fmt(plx),
                           fmt(aob), fmt(zob), fmt(erfa.anp(ri - eo)), fmt(di),
                           fmt(pressure), fmt(TEMPERATURE_C), fmt(aob2), fmt(zob2)]
                    lines.append("\t".join(row))
    path = GOLDEN / "observed_places.tsv"
    path.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(lines) - 7} observed places -> {path}")


def earth_orbit() -> None:
    import warnings

    header = ["jd_tdb"] + [f"helio_pos{i}" for i in range(3)] + [f"bary_vel{i}" for i in range(3)]
    lines = [
        "# Earth from ERFA (epv00): heliocentric position (AU) and barycentric velocity (AU/day), ICRS axes.",
        f"# Generated {dt.date.today().isoformat()} with pyerfa {erfa.__version__} by tools/pipeline/golden.py.",
        "\t".join(header),
    ]
    with warnings.catch_warnings():
        warnings.simplefilter("ignore", erfa.ErfaWarning)  # epv00 is fitted to 1900-2100
        for year in range(1600, 2401, 25):
            for frac in (0.1, 0.37, 0.62, 0.85):
                jd = 2_451_545.0 + (year + frac - 2000.0) * 365.25
                helio, bary = erfa.epv00(2_400_000.5, jd - 2_400_000.5)
                lines.append("\t".join([fmt(jd)] + [fmt(x) for x in helio[0]] + [fmt(x) for x in bary[1]]))
    path = GOLDEN / "earth_orbit.tsv"
    path.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(lines) - 3} Earth states -> {path}")


# --- Sun, Moon and planets: JPL Horizons, and an excerpt of DE440 ----------

# NAIF codes Horizons and the ephemeris use.
BODIES = [("Sun", "10"), ("Moon", "301"), ("Mercury", "199"), ("Venus", "299"), ("Mars", "499"),
          ("Jupiter", "599"), ("Saturn", "699"), ("Uranus", "799"), ("Neptune", "899"), ("Pluto", "999")]

# UTC dates with measured Earth orientation, chosen for variety: Venus
# crossing the Sun (2004), a total solar eclipse (2017), the Jupiter-Saturn
# conjunction (2020).
BODY_DATES = [(1987, 3, 14, 3, 0), (2004, 6, 8, 8, 20), (2017, 8, 21, 18, 25), (2020, 12, 21, 18, 0),
              (2026, 12, 9, 21, 0)]
BODY_SITES = SITES[:4]

HORIZONS_API = "https://ssd.jpl.nasa.gov/api/horizons.api"


def earth_orientation_table() -> tuple[list[tuple[int, float]], dict[int, tuple[float, float, float]]]:
    """Leap seconds and daily (x_p, y_p, UT1 - UTC) from the built sky data."""
    path = REPO / "skydata" / "earth_orientation.tsv"
    leaps, days = [], {}
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line or line.startswith("#"):
            continue
        c = line.split("\t")
        if c[0] == "leap":
            leaps.append((int(c[1]), float(c[2])))
        else:
            days[int(c[0])] = (float(c[1]), float(c[2]), float(c[3]))
    return leaps, days


def eop_at(days, mjd: float) -> tuple[float, float, float]:
    # Linear between days, as the app does (no leap second falls on these dates).
    d0 = math.floor(mjd)
    a, b = days[d0], days[d0 + 1]
    f = mjd - d0
    return tuple(x + f * (y - x) for x, y in zip(a, b))


def horizons(command: str, lon: float, lat: float, height_m: float, jds: list[float]) -> list[list[str]]:
    import json
    import urllib.parse
    import urllib.request

    params = {
        "format": "json", "COMMAND": f"'{command}'", "OBJ_DATA": "'NO'", "MAKE_EPHEM": "'YES'",
        "EPHEM_TYPE": "'OBSERVER'", "CENTER": "'coord@399'", "COORD_TYPE": "'GEODETIC'",
        "SITE_COORD": f"'{lon},{lat},{height_m / 1000.0}'", "TLIST": "'" + " ".join(f"{float(j):.9f}" for j in jds) + "'",
        "TLIST_TYPE": "'JD'", "TIME_TYPE": "'UT'", "QUANTITIES": "'2,4,9,10,13,20'", "ANG_FORMAT": "'DEG'",
        "CSV_FORMAT": "'YES'", "APPARENT": "'AIRLESS'", "EXTRA_PREC": "'YES'",
    }
    url = HORIZONS_API + "?" + urllib.parse.urlencode(params)
    req = urllib.request.Request(url, headers={"User-Agent": "hipparchus-golden/0.1"})
    with urllib.request.urlopen(req, timeout=120) as resp:
        text = json.load(resp)["result"]
    lines = text.splitlines()
    first = lines.index("$$SOE") + 1
    last = lines.index("$$EOE")
    return [[f.strip() for f in line.split(",")] for line in lines[first:last]]


def sun_moon_planets() -> None:
    leaps, days = earth_orientation_table()
    header = ["body", "site", "mjd_utc", "tai_minus_utc", "dut1", "xp_arcsec", "yp_arcsec", "lat_deg", "lon_deg",
              "height_m", "ra_deg", "dec_deg", "az_deg", "el_deg", "magnitude", "illuminated_pct",
              "diameter_arcsec", "distance_au"]
    lines = [
        "# The Sun, Moon and planets from JPL Horizons (DE440): airless apparent topocentric RA/Dec of date",
        "# (equinox from EOP-corrected IAU 1976/80, offset about 53 mas from IAU 2006/2000A), azimuth and",
        "# elevation, visual magnitude (Saturn with its rings), illuminated percentage, equatorial angular",
        "# diameter and light-time distance. Earth orientation (UT1 - UTC, polar motion) is the IERS value",
        f"# used by the app. Generated {dt.date.today().isoformat()} from {HORIZONS_API} by tools/pipeline/golden.py.",
        "\t".join(header),
    ]
    jds, eops = [], []
    for y, mo, d, h, mi in BODY_DATES:
        u1, u2 = erfa.dtf2d("UTC", y, mo, d, h, mi, 0.0)
        mjd = (u1 - 2_400_000.5) + u2
        jds.append(u1 + u2)
        tai_utc = [s for m, s in leaps if m <= mjd][-1]
        eops.append((mjd, tai_utc) + eop_at(days, mjd))
    for site, lat, lon, height in BODY_SITES:
        for name, command in BODIES:
            rows = horizons(command, lon, lat, height, jds)
            assert len(rows) == len(jds), (site, name, rows)
            for (mjd, tai_utc, xp, yp, dut1), r in zip(eops, rows):
                # date, sun flag, moon flag, RA, Dec, az, el, APmag, S-brt, Illu%, Ang-diam, delta, deldot
                lines.append("\t".join([name, site, fmt(mjd), fmt(tai_utc), fmt(dut1), fmt(xp), fmt(yp),
                                        fmt(lat), fmt(lon), fmt(height), r[3], r[4], r[5], r[6], r[7], r[9],
                                        r[10], r[11]]))
            print(f"  {site:12} {name}")
    path = GOLDEN / "sun_moon_planets.tsv"
    path.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(lines) - 6} Horizons rows -> {path}")


def orientation() -> None:
    """Where each body's north pole and centre point face, from JPL Horizons:
    the sub-observer and sub-solar points and the pole's position angle, for
    the rotation models (IAU 2015) the app draws the surfaces with."""
    import json
    import urllib.parse
    import urllib.request

    leaps, days = earth_orientation_table()
    header = ["body", "site", "mjd_utc", "tai_minus_utc", "dut1", "xp_arcsec", "yp_arcsec", "lat_deg", "lon_deg",
              "height_m", "longitude_west", "obs_lon_deg", "obs_lat_deg", "sun_lon_deg", "sun_lat_deg",
              "pole_angle_deg", "pole_distance_arcsec"]
    lines = [
        "# Orientation of the Moon and planets from JPL Horizons (IAU 2015 rotation models): apparent",
        "# planetodetic longitude and latitude of the sub-observer and sub-solar points (longitude_west 1",
        "# where Horizons counts longitude to the west), and the position angle of the north pole on the sky,",
        "# east of north, with its distance from the disc centre (negative when it is on the far side).",
        f"# Generated {dt.date.today().isoformat()} from {HORIZONS_API} by tools/pipeline/golden.py.",
        "\t".join(header),
    ]
    jds, eops = [], []
    for y, mo, d, h, mi in BODY_DATES:
        u1, u2 = erfa.dtf2d("UTC", y, mo, d, h, mi, 0.0)
        mjd = (u1 - 2_400_000.5) + u2
        jds.append(u1 + u2)
        tai_utc = [s for m, s in leaps if m <= mjd][-1]
        eops.append((mjd, tai_utc) + eop_at(days, mjd))
    for site, lat, lon, height in [BODY_SITES[0], BODY_SITES[2]]:
        for name, command in BODIES[1:]:
            params = {
                "format": "json", "COMMAND": f"'{command}'", "OBJ_DATA": "'NO'", "MAKE_EPHEM": "'YES'",
                "EPHEM_TYPE": "'OBSERVER'", "CENTER": "'coord@399'", "COORD_TYPE": "'GEODETIC'",
                "SITE_COORD": f"'{lon},{lat},{height / 1000.0}'",
                "TLIST": "'" + " ".join(f"{float(j):.9f}" for j in jds) + "'", "TLIST_TYPE": "'JD'",
                "TIME_TYPE": "'UT'", "QUANTITIES": "'14,15,17'", "ANG_FORMAT": "'DEG'", "CSV_FORMAT": "'YES'",
                "APPARENT": "'AIRLESS'", "EXTRA_PREC": "'YES'",
            }
            url = HORIZONS_API + "?" + urllib.parse.urlencode(params)
            req = urllib.request.Request(url, headers={"User-Agent": "hipparchus-golden/0.1"})
            with urllib.request.urlopen(req, timeout=120) as resp:
                text = json.load(resp)["result"]
            rows = text.splitlines()
            target = next(r for r in rows if r.startswith("Target pole/equ"))
            west = "1" if "West-longitude positive" in target else "0"
            body = rows[rows.index("$$SOE") + 1:rows.index("$$EOE")]
            assert len(body) == len(jds), (site, name, body)
            for (mjd, tai_utc, xp, yp, dut1), r in zip(eops, body):
                f = [x.strip() for x in r.split(",")]
                # date, sun flag, moon flag, obs lon, obs lat, sun lon, sun lat, NP.ang, NP.dist
                lines.append("\t".join([name, site, fmt(mjd), fmt(tai_utc), fmt(dut1), fmt(xp), fmt(yp), fmt(lat),
                                        fmt(lon), fmt(height), west, f[3], f[4], f[5], f[6], f[7], f[8]]))
            print(f"  {site:12} {name}")
    path = GOLDEN / "orientation.tsv"
    path.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(lines) - 6} Horizons rows -> {path}")


# The major moons, by NAIF code, and the planets' centres.
MOONS = [("Io", "501"), ("Europa", "502"), ("Ganymede", "503"), ("Callisto", "504"), ("Mimas", "601"),
         ("Enceladus", "602"), ("Tethys", "603"), ("Dione", "604"), ("Rhea", "605"), ("Titan", "606"),
         ("Hyperion", "607"), ("Iapetus", "608"), ("Miranda", "705"), ("Ariel", "701"), ("Umbriel", "702"),
         ("Titania", "703"), ("Oberon", "704"), ("Triton", "801")]
PLANET_CENTRES = [("Jupiter", "599"), ("Saturn", "699"), ("Uranus", "799"), ("Neptune", "899")]


def moons_table() -> None:
    """The moons and the planets' centres from JPL Horizons: apparent place,
    magnitude, separation from the planet and Horizons' visibility code
    (* clear, u or p in the planet's umbra or penumbra, O or P hidden by
    it, / in front of it)."""
    import json
    import urllib.parse
    import urllib.request

    leaps, days = earth_orientation_table()
    header = ["body", "site", "mjd_utc", "tai_minus_utc", "dut1", "xp_arcsec", "yp_arcsec", "lat_deg", "lon_deg",
              "height_m", "ra_deg", "dec_deg", "magnitude", "separation_arcsec", "visibility"]
    lines = [
        "# The major moons and the planets' centres from JPL Horizons (DE440 with the satellite ephemerides",
        "# JUP365, SAT441, URA184, NEP098): airless apparent topocentric RA/Dec of date (equinox as in",
        "# sun_moon_planets.tsv), visual magnitude, separation from the planet's centre and visibility code.",
        f"# Generated {dt.date.today().isoformat()} from {HORIZONS_API} by tools/pipeline/golden.py.",
        "\t".join(header),
    ]
    jds, eops = [], []
    for y, mo, d, h, mi in BODY_DATES:
        u1, u2 = erfa.dtf2d("UTC", y, mo, d, h, mi, 0.0)
        mjd = (u1 - 2_400_000.5) + u2
        jds.append(u1 + u2)
        tai_utc = [s for m, s in leaps if m <= mjd][-1]
        eops.append((mjd, tai_utc) + eop_at(days, mjd))
    for site, lat, lon, height in [BODY_SITES[0], BODY_SITES[2]]:
        for name, command in MOONS + PLANET_CENTRES:
            moon = (name, command) in MOONS
            params = {
                "format": "json", "COMMAND": f"'{command}'", "OBJ_DATA": "'NO'", "MAKE_EPHEM": "'YES'",
                "EPHEM_TYPE": "'OBSERVER'", "CENTER": "'coord@399'", "COORD_TYPE": "'GEODETIC'",
                "SITE_COORD": f"'{lon},{lat},{height / 1000.0}'",
                "TLIST": "'" + " ".join(f"{float(j):.9f}" for j in jds) + "'", "TLIST_TYPE": "'JD'",
                "TIME_TYPE": "'UT'", "QUANTITIES": "'2,9,12'" if moon else "'2,9'", "ANG_FORMAT": "'DEG'",
                "CSV_FORMAT": "'YES'", "APPARENT": "'AIRLESS'", "EXTRA_PREC": "'YES'",
            }
            url = HORIZONS_API + "?" + urllib.parse.urlencode(params)
            req = urllib.request.Request(url, headers={"User-Agent": "hipparchus-golden/0.1"})
            with urllib.request.urlopen(req, timeout=120) as resp:
                text = json.load(resp)["result"]
            rows = text.splitlines()
            body = rows[rows.index("$$SOE") + 1:rows.index("$$EOE")]
            assert len(body) == len(jds), (site, name, body)
            for (mjd, tai_utc, xp, yp, dut1), r in zip(eops, body):
                f = [x.strip() for x in r.split(",")]
                # date, sun flag, moon flag, RA, Dec, APmag, S-brt[, ang-sep, vis.]
                sep, vis = (f[7], f[8]) if moon else ("", "")
                lines.append("\t".join([name, site, fmt(mjd), fmt(tai_utc), fmt(dut1), fmt(xp), fmt(yp), fmt(lat),
                                        fmt(lon), fmt(height), f[3], f[4], f[5], sep, vis]))
            print(f"  {site:12} {name}")
    path = GOLDEN / "moons.tsv"
    path.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(lines) - 5} Horizons rows -> {path}")


# Nights for the rise, set and twilight times: (site, the moment "now" is,
# as UTC y, m, d, h, min). A winter and a summer night at Greenwich (the
# summer one never gets astronomically dark), a night at Paranal, and the
# polar night and the midnight Sun at Longyearbyen.
RISE_SET_NIGHTS = [("Greenwich", (2026, 12, 12, 12, 0)), ("Greenwich", (2026, 6, 21, 11, 0)),
                   ("Paranal", (2026, 12, 12, 16, 0)), ("Longyearbyen", (2026, 12, 12, 11, 0)),
                   ("Longyearbyen", (2026, 6, 21, 11, 0))]
RISE_SET_BODIES = [("Sun", "10"), ("Moon", "301"), ("Venus", "299"), ("Jupiter", "599")]
# From a day before "now" to 1.6 days after: what the planner looks at.
RISE_SET_SPAN = (-1.0, 1.6)


def horizons_text(params: dict) -> list[str]:
    import json
    import urllib.parse
    import urllib.request

    url = HORIZONS_API + "?" + urllib.parse.urlencode({"format": "json", **params})
    req = urllib.request.Request(url, headers={"User-Agent": "hipparchus-golden/0.1"})
    with urllib.request.urlopen(req, timeout=300) as resp:
        text = json.load(resp)["result"]
    lines = text.splitlines()
    return lines[lines.index("$$SOE") + 1:lines.index("$$EOE")]


def rise_set() -> None:
    """Rise and set times from Horizons (the upper limb on the refracted
    sea-level horizon, at one-minute steps), and the ends of the three
    twilights from Horizons' airless solar elevation every minute."""
    months = {m: i for i, m in enumerate(["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct",
                                          "Nov", "Dec"], 1)}
    out = [
        "# Rise and set times for Hipparchus tests (sky-plan). Generated "
        f"{dt.date.today().isoformat()} from {HORIZONS_API} by tools/pipeline/golden.py.",
        "# rise, set: R_T_S_ONLY='TVH' with the site at sea level (no dip): the minute in which the upper",
        "# limb crosses the refracted horizon. civil, nautical, astronomical: when the Sun's airless",
        "# elevation crosses -6, -12, -18 degrees, between one-minute values. jd: UTC.",
        "site\tlatitude\tlongitude\tnow\tbody\tevent\tjd",
    ]

    def jd_of(stamp: str) -> float:
        day, hm = stamp.split()
        y, mon, d = day.split("-")
        h, mi, *sec = hm.split(":")
        u1, u2 = erfa.dtf2d("UTC", int(y), months[mon], int(d), int(h), int(mi), float(sec[0]) if sec else 0.0)
        return u1 + u2

    for name, when in RISE_SET_NIGHTS:
        _, lat, lon, _ = next(s for s in SITES if s[0] == name)
        u1, u2 = erfa.dtf2d("UTC", *when, 0.0)
        now = u1 + u2
        start, stop = now + RISE_SET_SPAN[0], now + RISE_SET_SPAN[1]
        common = {
            "OBJ_DATA": "'NO'", "MAKE_EPHEM": "'YES'", "EPHEM_TYPE": "'OBSERVER'", "CENTER": "'coord@399'",
            "COORD_TYPE": "'GEODETIC'", "SITE_COORD": f"'{lon},{lat},0'", "START_TIME": f"'JD {start:.6f}'",
            "STOP_TIME": f"'JD {stop:.6f}'", "STEP_SIZE": "'1m'", "QUANTITIES": "'4'", "CSV_FORMAT": "'YES'",
            "TIME_TYPE": "'UT'", "ANG_FORMAT": "'DEG'",
        }
        for body, command in RISE_SET_BODIES:
            for line in horizons_text({**common, "COMMAND": f"'{command}'", "R_T_S_ONLY": "'TVH'"}):
                f = [x.strip() for x in line.split(",")]
                event = {"r": "rise", "s": "set"}.get(f[2]) if len(f) > 2 else None
                if event:
                    out.append(f"{name}\t{lat}\t{lon}\t{now:.6f}\t{body}\t{event}\t{jd_of(f[0]):.6f}")
        rows = horizons_text({**common, "COMMAND": "'10'", "APPARENT": "'AIRLESS'", "EXTRA_PREC": "'YES'"})
        series = [(jd_of(f[0]), float(f[4])) for f in ([x.strip() for x in r.split(",")] for r in rows)]
        for event, level in [("civil", -6.0), ("nautical", -12.0), ("astronomical", -18.0)]:
            for (t0, e0), (t1, e1) in zip(series, series[1:]):
                if (e0 < level) != (e1 < level):
                    t = t0 + (level - e0) / (e1 - e0) * (t1 - t0)
                    kind = f"{event}-{'dawn' if e1 > e0 else 'dusk'}"
                    out.append(f"{name}\t{lat}\t{lon}\t{now:.6f}\tSun\t{kind}\t{t:.6f}")
    path = GOLDEN / "rise_set.tsv"
    path.write_text("\n".join(out) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(out) - 5} rise, set and twilight times -> {path}")


def moons_excerpt() -> None:
    """The moons' Chebyshev records around the test dates, in the app's
    own moons.bin format (tools/pipeline/moons.py), for the tests."""
    import moons

    spans = []
    for y, mo, d, h, mi in BODY_DATES:
        u1, u2 = erfa.dtf2d("UTC", y, mo, d, h, mi, 0.0)
        spans.append((u1 + u2 - 3.0, u1 + u2 + 3.0))
    data, _ = moons.build("hipparchus-golden/0.1", print, spans)
    path = GOLDEN / "moons_excerpt.bin"
    path.write_bytes(data)
    print(f"{len(data)} bytes of moon records -> {path}")


def write_spk(path: Path, segments: list[tuple[int, int, int, float, float, list[float]]], name: str) -> None:
    """A little-endian DAF/SPK file of type 2 segments, laid out as NAIF's
    DAF Required Reading describes: file record, summary and name records
    in pairs, then the data. Each segment is (target, center, frame, start
    ET, end ET, words)."""
    per_record = 25  # summaries of 5 words in a 128-word record, after 3 control words
    n_summary = max(1, math.ceil(len(segments) / per_record))
    data_record = 2 + 2 * n_summary
    words, addresses, address = [], [], (data_record - 1) * 128 + 1
    for seg in segments:
        addresses.append((address, address + len(seg[5]) - 1))
        words.extend(seg[5])
        address += len(seg[5])
    ftp = b"FTPSTR:\r:\n:\r\n:\r\x00:\x81:\x10\xce:ENDFTP"
    head = struct.pack("<8sii60siii8s", b"DAF/SPK ", 2, 6, name.encode().ljust(60), 2, data_record - 2,
                       address, b"LTL-IEEE")
    out = bytearray(head + bytes(699 - len(head)) + ftp)
    out += bytes(1024 - len(out))
    for k in range(n_summary):
        chunk = list(zip(segments, addresses))[k * per_record:(k + 1) * per_record]
        nxt = 0 if k == n_summary - 1 else 2 + 2 * (k + 1)
        prev = 0 if k == 0 else 2 * k
        rec = bytearray(struct.pack("<3d", nxt, prev, len(chunk)))
        for (target, center, frame, start, end, _w), (first, last) in chunk:
            rec += struct.pack("<2d6i", start, end, target, center, frame, 2, first, last)
        out += rec + bytes(1024 - len(rec))
        names = b"".join(f"{t} wrt {c}".encode().ljust(40) for (t, c, *_), _a in chunk)
        out += names + bytes(1024 - len(names))
    out += struct.pack(f"<{len(words)}d", *words)
    out += bytes(-len(out) % 1024)
    path.write_bytes(bytes(out))


def de440_excerpt() -> None:
    """The DE440 records the tests need: every body, around every test date
    (from a day before, for light time, to an hour after)."""
    import sys
    sys.path.insert(0, str(REPO / "tools" / "pipeline"))
    import skydata

    data = (REPO / "skydata" / skydata.EPHEMERIS_FILE).read_bytes()
    dates = [erfa.dtf2d("UTC", *d, 0.0) for d in BODY_DATES]
    dates += [erfa.dtf2d("UTC", *d[0], 0.0) for d in DATES]
    windows = [((u1 - 2_451_545.0 + u2) * 86_400.0 - 86_400.0, (u1 - 2_451_545.0 + u2) * 86_400.0 + 3_600.0)
               for u1, u2 in dates]
    for _, when in RISE_SET_NIGHTS:
        u1, u2 = erfa.dtf2d("UTC", *when, 0.0)
        mid = (u1 - 2_451_545.0 + u2) * 86_400.0
        windows.append((mid + (RISE_SET_SPAN[0] - 1.0) * 86_400.0, mid + (RISE_SET_SPAN[1] + 0.1) * 86_400.0))
    out, seen = [], set()
    for seg in skydata.spk_segments(data):
        init, intlen, rsize, n = struct.unpack_from("<4d", data, (seg["last"] - 4) * 8)
        rsize, n = int(rsize), int(n)
        for lo, hi in windows:
            first_rec = max(0, int((lo - init) // intlen))
            last_rec = min(n - 1, int((hi - init) // intlen))
            for i in range(first_rec, last_rec + 1):
                key = (seg["target"], seg["center"], i)
                if key in seen:
                    continue
                seen.add(key)
                at = (seg["first"] - 1) * 8 + i * rsize * 8
                record = list(struct.unpack_from(f"<{rsize}d", data, at))
                start = init + i * intlen
                out.append((seg["target"], seg["center"], seg["frame"], start, start + intlen,
                            record + [start, intlen, float(rsize), 1.0]))
    out.sort(key=lambda s: (s[0], s[1], s[3]))
    path = GOLDEN / "de440_excerpt.bsp"
    write_spk(path, out, "DE440 excerpt for Hipparchus tests")
    print(f"{len(out)} DE440 records -> {path} ({path.stat().st_size} bytes)")


if __name__ == "__main__":
    import sys

    GOLDEN.mkdir(parents=True, exist_ok=True)
    # `golden.py orientation`, `golden.py planets` or `golden.py moons`
    # writes only those files.
    if sys.argv[1:] == ["planets"]:
        sun_moon_planets()
        orientation()
        sys.exit()
    if sys.argv[1:] == ["orientation"]:
        orientation()
        sys.exit()
    if sys.argv[1:] == ["rise_set"]:
        rise_set()
        de440_excerpt()
        sys.exit()
    if sys.argv[1:] == ["moons"]:
        moons_table()
        moons_excerpt()
        sys.exit()
    earth_orientation()
    leap_seconds()
    observed_places()
    earth_orbit()
    sun_moon_planets()
    orientation()
    moons_table()
    moons_excerpt()
    rise_set()
    de440_excerpt()
