<!--
Copyright (C) 2026 Shreyas 
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Golden reference values

Reference positions used by the accuracy tests. They are generated once by
the pipeline, committed here, and read by the tests offline.

- **Planets, Moon, Sun**: JPL Horizons, apparent topocentric right
  ascension and declination (and altitude and azimuth without
  refraction) for a fixed set of dates and sites.
- **Stars**: ERFA through astropy, apparent places of a set of stars
  chosen to cover the sky, high proper motion and large parallax.

Each file records the source, the request, the date it was fetched and
the tolerance the tests apply (1 arcsecond, refraction excluded).
Nothing here yet; the first files arrive with nutation and aberration in
v0.1.
