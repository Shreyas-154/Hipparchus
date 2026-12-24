// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Hipparchus: a planetarium and sky-planning app.

// A windowed program on Windows, so no console window opens behind it; a
// release build only, as a debug build's console shows its messages.
// console.rs attaches to a terminal it is started from.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod aim;
mod bench;
mod console;
mod cursor;
mod headless;
mod interface;
mod location;
mod music;
mod painter;
mod places;
mod quality;
mod settings;
mod startup;
mod state;
mod tonight;
mod updates;
mod window;

use anyhow::{Context, Result, anyhow, bail};
use sky_core::time::DateTime;
use sky_render::{Camera, GpuChoice};
use sky_ui::store;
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
  --place <name>        observe from a town or city, found by name in the
                        place list ('Flagstaff', 'Paris, Texas'); --lat,
                        --lon and --elev then adjust it
  --az <deg>            initial view azimuth, from north through east
  --alt <deg>           initial view altitude
  --fov <deg>           initial vertical field of view
  --turn <x,y>          with --look on a planet: turn it by hand, degrees
                        right and down, as a drag would
  --look <target>       centre on the Sun, Moon or a planet, a star (IAU
                        name, designation such as 'alf Ori', 'alpha
                        Orionis' or '61 Cyg', or HIP number), a galaxy,
                        cluster or nebula ('M31', 'NGC 7000', 'Orion
                        Nebula') or a constellation (name or abbreviation)
  --search <text>       start with this text in the search box
  --find-place <text>   start with the settings open at the place search,
                        with this text in it
  --show <list>         comma-separated: ground, figures, boundaries,
                        deepsky, milkyway, photos, altaz, eq,
                        refraction, atmosphere; prefix
                        an item with no- to turn it off
  --open <panel>        start with a panel open: tonight, about,
                        credits (About with every credit shown),
                        calendar (the time bar's), setup (the first-run
                        setup; setup:1 to setup:4 at a step), news (a
                        sample of the update card), keys (every
                        shortcut), or settings at a tab: sky, profile or
                        app (settings means sky)
  --screenshot <file>   render one frame to a PNG and exit
  --ui                  include the interface in the screenshot
  --gpu <which>         draw with auto, discrete, integrated or software
                        graphics, for this run; list shows what there is
  --bench <frames>      draw this many frames without a window and report
                        how long each takes, then exit (uses --size)
  --red, --no-red       red night mode on or off for this run
  --quality <level>     auto, high, medium or low, for this run
  --size <W>x<H>        screenshot size (default 1600x1000)
  --data-dir <dir>      folder with stars.bin (default: HIPPARCHUS_DATA_DIR)
  --reset-ui            put config.toml back to its defaults (the old one
                        is kept as config.toml.bak; the profile is kept)
  -h, --help            this text

Changes made with these options last for this run only; the settings
files keep what they hold. Settings, including your profile, are in
profile.toml and config.toml in the settings folder (HIPPARCHUS_CONFIG_DIR,
else %APPDATA%\\Hipparchus on Windows); docs/settings.md lists them all.

In the window: drag to look around, scroll to zoom, click a star to
identify it. Keys: / or Ctrl+F search, T track the selected object, V
visit it (zoom in close and track it), Esc let it go, space pause, [ ]
slower/faster, N now, - = step a day, K the time bar, G ground, C
constellations, B constellation boundaries, A alt-az grid, E equatorial
grid, W Milky Way, R red night mode, Shift+R refraction, D daylight (the
lit sky), arrows look around, PgUp/PgDn zoom, Home starting view, M
music, Ctrl+, settings, F3 frame times, F11 fullscreen, F12 screenshot
(always in full colour).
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
    turn: Option<(f64, f64)>,
    look: Option<String>,
    search: Option<String>,
    place: Option<String>,
    find_place: Option<String>,
    show: Vec<(String, bool)>,
    screenshot: Option<PathBuf>,
    ui: bool,
    red: Option<bool>,
    quality: Option<sky_ui::settings::Quality>,
    gpu: Option<String>,
    bench: Option<usize>,
    open_settings: Option<sky_ui::panel::Tab>,
    open_tonight: bool,
    open_about: bool,
    open_credits: bool,
    open_calendar: bool,
    open_setup: Option<usize>,
    open_news: bool,
    open_keys: bool,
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
            "--turn" => {
                let v = value()?;
                let parts: Vec<f64> = v.split(',').filter_map(|p| p.trim().parse().ok()).collect();
                let [x, y] = parts[..] else { bail!("--turn: give degrees right and down, as 90,20") };
                args.turn = Some((x, y));
            }
            "--look" => args.look = Some(value()?),
            "--search" => args.search = Some(value()?),
            "--place" => args.place = Some(value()?),
            "--find-place" => args.find_place = Some(value()?),
            "--show" => {
                for item in value()?.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    match item.strip_prefix("no-") {
                        Some(name) => args.show.push((name.to_string(), false)),
                        None => args.show.push((item.to_string(), true)),
                    }
                }
            }
            "--screenshot" => args.screenshot = Some(value()?.into()),
            "--ui" => args.ui = true,
            "--gpu" => args.gpu = Some(value()?),
            "--quality" => {
                let v = value()?;
                let q = sky_ui::settings::Quality::from_key(&v);
                args.quality =
                    Some(q.ok_or_else(|| anyhow!("--quality: expected auto, high, medium or low, got '{v}'"))?);
            }
            "--bench" => {
                let v = value()?;
                let n = v.parse::<usize>().ok().filter(|n| (1..=100_000).contains(n));
                args.bench = Some(n.ok_or_else(|| anyhow!("--bench: expected a number of frames, got '{v}'"))?);
            }
            "--red" => args.red = Some(true),
            "--no-red" => args.red = Some(false),
            "--open" => match value()?.as_str() {
                "tonight" => args.open_tonight = true,
                "settings" | "sky" => args.open_settings = Some(sky_ui::panel::Tab::Sky),
                "profile" => args.open_settings = Some(sky_ui::panel::Tab::Profile),
                "app" => args.open_settings = Some(sky_ui::panel::Tab::App),
                "about" => args.open_about = true,
                "credits" => {
                    args.open_about = true;
                    args.open_credits = true;
                }
                "calendar" => args.open_calendar = true,
                "setup" => args.open_setup = Some(0),
                "news" => args.open_news = true,
                "keys" => args.open_keys = true,
                other => match other.strip_prefix("setup:").and_then(|n| n.parse::<usize>().ok()) {
                    Some(n) if (1..=4).contains(&n) => args.open_setup = Some(n - 1),
                    _ => bail!(
                        "--open: unknown panel '{other}' (try tonight, about, credits, calendar, setup, setup:1 to \
                         setup:4, news, keys, sky, profile or app)"
                    ),
                },
            },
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

/// Applies the command line to the view: to the settings in effect for
/// this run (never to the files) and to the camera and clock.
fn apply_args(view: &mut ViewState, args: &Args) -> Result<()> {
    if let Some(jd) = args.time {
        view.clock = Clock::starting_at(jd);
    }
    let home = &mut view.settings.profile.home;
    if args.lat.is_some() || args.lon.is_some() {
        home.latitude = args.lat.unwrap_or(home.latitude).clamp(-90.0, 90.0);
        home.longitude = args.lon.unwrap_or(home.longitude);
        home.name = "Custom location".into();
    }
    if let Some(elev) = args.elev {
        home.elevation = elev;
    }
    if let Some(red) = args.red {
        view.settings.interface.red = red;
    }
    if let Some(quality) = args.quality {
        view.settings.interface.quality = quality;
    }
    let c = view.camera;
    view.camera = Camera::from_degrees(
        args.az.unwrap_or(c.azimuth.to_degrees()),
        args.alt.unwrap_or(c.altitude.to_degrees()),
        args.fov.unwrap_or(c.fov.to_degrees()),
    );
    for (name, on) in &args.show {
        let d = &mut view.settings.display;
        match name.as_str() {
            "ground" => d.ground = *on,
            "figures" | "constellations" => d.constellations = *on,
            "boundaries" => d.boundaries = *on,
            "altaz" => d.altaz_grid = *on,
            "eq" | "equatorial" => d.equatorial_grid = *on,
            "refraction" => d.refraction = *on,
            "atmosphere" | "daylight" => d.atmosphere = *on,
            "deepsky" | "deep-sky" => d.deep_sky = *on,
            "milkyway" | "milky-way" => d.milky_way = *on,
            "photos" => d.deep_sky_photos = *on,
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

    if args.gpu.as_deref() == Some("list") {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        for adapter in pollster::block_on(sky_render::list_adapters(&instance)) {
            println!("{adapter}");
        }
        return Ok(());
    }
    let config_dir = settings::config_dir();
    if args.reset_ui {
        let path = store::reset_config(&config_dir).map_err(|e| anyhow!(e))?;
        eprintln!("settings reset to defaults: {}", path.display());
    }
    let loaded = store::load(&config_dir);
    eprintln!("settings: {}", config_dir.display());
    for problem in &loaded.problems {
        eprintln!("settings: {problem}");
    }

    let data_dir = args.data_dir.clone().unwrap_or_else(settings::data_dir);
    let loading = std::time::Instant::now();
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
    eprintln!("sky data read in {:.1} s", loading.elapsed().as_secs_f64());

    let mut view = ViewState::new(loaded.settings.clone());
    if let Some(query) = &args.place {
        let places = sky.places.wait().map_err(|why| anyhow!("--place: {why}"))?;
        let place = places
            .search(query, 1)
            .first()
            .and_then(|hit| places.get(hit.index))
            .ok_or_else(|| anyhow!("--place: no town or city called '{query}' in the place list"))?;
        let system = sky_ui::format::Zone::from_setting(sky_ui::settings::SYSTEM_ZONE);
        places::move_to(&mut view.settings.profile.home, &place, system.name());
        view.sync_zone();
        eprintln!("place: {}", view.settings.profile.home.name);
    }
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
    if let (Some((x, y)), Some(sky_render::Selection::Body(body))) = (args.turn, view.selected) {
        // As a drag of that many radians across the disc, of a planet
        // followed, as one is when it is turned by hand.
        view.tracking = true;
        let r = 1.0;
        let height = 2.0 / view.camera.proj_scale();
        view.turn_by(body, r, x.to_radians(), y.to_radians(), height);
    }

    let mut interface = interface::Interface::new(&config_dir, loaded.problems.clone());
    if let Some(text) = &args.search {
        interface.search.prefill(text);
    }
    if let Some(tab) = args.open_settings {
        interface.panel.open = true;
        interface.panel.tab = tab;
    }
    if let Some(text) = &args.find_place {
        interface.panel.search_places();
        interface.panel.prefill_place(text);
    }
    interface.tonight.open = args.open_tonight;
    interface.about.open = args.open_about && !interface.panel.open;
    interface.about.full_credits = args.open_credits;
    interface.time.open = args.open_calendar;
    interface.keys.open = args.open_keys;
    interface.about.updates = updates::Updates::new(config_dir.clone()).status(view.settings.interface.updates);
    if args.open_news {
        interface.news = Some(updates::sample().shown);
    }
    // On a first run (no profile yet, and no place given), the setup.
    let first_run = loaded.texts[0].is_none()
        && !loaded.needs_save
        && args.lat.is_none()
        && args.lon.is_none()
        && args.place.is_none();
    if first_run && args.screenshot.is_none() && args.bench.is_none() {
        interface.setup.start(0);
    }
    if let Some(step) = args.open_setup {
        interface.setup.start(step);
    }
    let gpu = match &args.gpu {
        Some(name) => GpuChoice::parse(name)
            .ok_or_else(|| anyhow!("--gpu: unknown '{name}' (try auto, discrete, integrated, software or list)"))?,
        None => GpuChoice::parse(view.settings.interface.graphics.key()).unwrap_or_default(),
    };
    if let Some(frames) = args.bench {
        let size = args.size.unwrap_or((1920, 1080));
        let timing = bench::run(&view, &sky, size, frames, gpu)?;
        println!("{}", timing.report(size));
        return Ok(());
    }
    match &args.screenshot {
        Some(path) => {
            let ui = args.ui.then_some(&mut interface);
            let interface = &view.settings.interface;
            let red = interface.red.then_some(interface.red_brightness);
            headless::screenshot(&view, &sky, args.size.unwrap_or((1600, 1000)), path, ui, red, gpu)?;
            eprintln!("wrote {}", path.display());
            Ok(())
        }
        None => {
            let start = startup::Startup::begin(&config_dir, gpu, args.gpu.is_some());
            if let Some(failed) = start.stepped_down_from {
                eprintln!(
                    "the last start with {} graphics did not finish; using {}",
                    failed.name(),
                    start.choice.name()
                );
            }
            window::run(view, sky, interface, config_dir, loaded, start)
        }
    }
}

fn main() -> ExitCode {
    console::attach_to_parent();
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("hipparchus: {e:#}");
            ExitCode::FAILURE
        }
    }
}
