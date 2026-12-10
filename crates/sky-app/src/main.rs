// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Hipparchus: a planetarium and sky-planning app.

mod headless;
mod settings;
mod state;
mod window;

use anyhow::{Context, Result, anyhow, bail};
use sky_core::Observer;
use sky_core::time::DateTime;
use sky_render::Camera;
use state::{Clock, Sky, ViewState};
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "\
Hipparchus, a planetarium and sky-planning app

usage: hipparchus [options]

  --time <UTC>          start at this time: YYYY-MM-DD[THH:MM[:SS]], UTC
  --lat <deg>           observer latitude, north positive
  --lon <deg>           observer longitude, east positive
  --elev <m>            observer height above sea level, metres
  --az <deg>            initial view azimuth, from north through east
  --alt <deg>           initial view altitude
  --fov <deg>           initial vertical field of view
  --look <target>       centre on the Sun, Moon or a planet, a star (IAU
                        name, designation such as 'alf Ori' or '61 Cyg',
                        or HIP number) or a constellation (name or
                        abbreviation)
  --show <list>         comma-separated: ground, figures, boundaries,
                        altaz, eq, refraction, atmosphere; prefix an item
                        with no- to turn it off
  --screenshot <file>   render one frame to a PNG and exit
  --size <W>x<H>        screenshot size (default 1600x1000)
  --data-dir <dir>      folder with stars.bin (default: HIPPARCHUS_DATA_DIR)
  --reset-ui            put the settings file back to its defaults
                        (the old one is kept as config.toml.bak)
  -h, --help            this text

In the window: drag to look around, scroll to zoom, click a star to
identify it. Keys: space pause, [ ] slower/faster, N now, - = step a day,
G ground, C constellations, B constellation boundaries, A alt-az grid,
E equatorial grid, R refraction, D daylight (the lit sky), arrows look
around, PgUp/PgDn zoom, F11 fullscreen, F12 screenshot.
";

#[derive(Default)]
struct Args {
    time: Option<f64>,
    lat: Option<f64>,
    lon: Option<f64>,
    elev: Option<f64>,
    az: Option<f64>,
    alt: Option<f64>,
    fov: Option<f64>,
    look: Option<String>,
    show: Vec<(String, bool)>,
    screenshot: Option<PathBuf>,
    size: Option<(u32, u32)>,
    data_dir: Option<PathBuf>,
    reset_ui: bool,
}

fn parse_args() -> Result<Option<Args>> {
    let mut args = Args::default();
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        if flag == "-h" || flag == "--help" {
            return Ok(None);
        }
        let mut value = || it.next().ok_or_else(|| anyhow!("{flag} needs a value"));
        let number = |v: String| v.parse::<f64>().map_err(|_| anyhow!("{flag}: '{v}' is not a number"));
        match flag.as_str() {
            "--time" => {
                let v = value()?;
                let dt = DateTime::parse(&v).ok_or_else(|| anyhow!("--time: cannot read '{v}'"))?;
                args.time = Some(dt.to_jd());
            }
            "--lat" => args.lat = Some(number(value()?)?),
            "--lon" => args.lon = Some(number(value()?)?),
            "--elev" => args.elev = Some(number(value()?)?),
            "--az" => args.az = Some(number(value()?)?),
            "--alt" => args.alt = Some(number(value()?)?),
            "--fov" => args.fov = Some(number(value()?)?),
            "--look" => args.look = Some(value()?),
            "--show" => {
                for item in value()?.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    match item.strip_prefix("no-") {
                        Some(name) => args.show.push((name.to_string(), false)),
                        None => args.show.push((item.to_string(), true)),
                    }
                }
            }
            "--screenshot" => args.screenshot = Some(value()?.into()),
            "--size" => {
                let v = value()?;
                let (w, h) = v
                    .split_once(['x', 'X'])
                    .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
                    .filter(|&(w, h): &(u32, u32)| (16..=8192).contains(&w) && (16..=8192).contains(&h))
                    .ok_or_else(|| anyhow!("--size: expected WxH between 16 and 8192, got '{v}'"))?;
                args.size = Some((w, h));
            }
            "--data-dir" => args.data_dir = Some(value()?.into()),
            "--reset-ui" => args.reset_ui = true,
            other => bail!("unknown option '{other}' (try --help)"),
        }
    }
    Ok(Some(args))
}

fn apply_args(view: &mut ViewState, args: &Args) -> Result<()> {
    if let Some(jd) = args.time {
        view.clock = Clock::starting_at(jd);
    }
    if args.lat.is_some() || args.lon.is_some() {
        let lat = args.lat.unwrap_or(view.observer.latitude.to_degrees());
        let lon = args.lon.unwrap_or(view.observer.longitude.to_degrees());
        view.observer = Observer::from_degrees(lat, lon).at_height(view.observer.height);
        view.observer_name = "Custom location".into();
    }
    if let Some(elev) = args.elev {
        view.observer = view.observer.at_height(elev);
    }
    let c = view.camera;
    view.camera = Camera::from_degrees(
        args.az.unwrap_or(c.azimuth.to_degrees()),
        args.alt.unwrap_or(c.altitude.to_degrees()),
        args.fov.unwrap_or(c.fov.to_degrees()),
    );
    for (name, on) in &args.show {
        let t = &mut view.toggles;
        match name.as_str() {
            "ground" => t.ground = *on,
            "figures" | "constellations" => t.figures = *on,
            "boundaries" => t.boundaries = *on,
            "altaz" => t.altaz_grid = *on,
            "eq" | "equatorial" => t.equatorial_grid = *on,
            "refraction" => view.refraction = *on,
            "atmosphere" | "daylight" => t.atmosphere = *on,
            other => bail!("--show: unknown item '{other}'"),
        }
    }
    Ok(())
}

fn run() -> Result<()> {
    let Some(args) = parse_args()? else {
        print!("{USAGE}");
        return Ok(());
    };

    if args.reset_ui {
        let path = settings::reset(&settings::config_dir())?;
        eprintln!("settings reset to defaults: {}", path.display());
    }
    let loaded = settings::load(&settings::config_dir());
    match &loaded.problem {
        Some(problem) => eprintln!("settings: {problem}; using defaults"),
        None => eprintln!("settings: {}", loaded.path.display()),
    }

    let data_dir = args.data_dir.clone().unwrap_or_else(settings::data_dir);
    let sky = Sky::load(&data_dir).with_context(|| {
        format!(
            "could not load the star data from {}\n\
             Build it with:  python tools/pipeline/skydata.py all\n\
             (or point --data-dir or HIPPARCHUS_DATA_DIR at a folder holding stars.bin)",
            data_dir.display()
        )
    })?;
    for w in &sky.data.warnings {
        eprintln!("warning: {w}");
    }

    let mut view = ViewState::from_settings(&loaded.settings);
    apply_args(&mut view, &args)?;
    if args.screenshot.is_some() {
        // A screenshot shows one instant: the camera is aimed and the sky
        // drawn for the same time, however long the GPU takes to start.
        view.clock.toggle_pause();
    }
    if let Some(target) = &args.look {
        let alt = state::look_at(&mut view, &sky, target)?;
        if alt < 0.0 {
            eprintln!("note: {target} is {:.0}° below the horizon at this time and place", -alt);
        }
    }

    match &args.screenshot {
        Some(path) => {
            headless::screenshot(&view, &sky, args.size.unwrap_or((1600, 1000)), path)?;
            eprintln!("wrote {}", path.display());
            Ok(())
        }
        None => window::run(view, sky),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("hipparchus: {e:#}");
            ExitCode::FAILURE
        }
    }
}
