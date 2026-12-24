// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The interactive window: input, the redraw loop, the interface over the
//! sky, and saving the settings as they change.

use crate::headless;
use crate::interface::{Interface, Shown};
use crate::location::{self, Locator};
use crate::music::Music;
use crate::painter::{Painter, Target, ui_format};
use crate::startup::Startup;
use crate::state::{Sky, ViewState, nameplate, search_rows, seen, selection_of, site, time_bar, title};
use crate::tonight::Planner;
use crate::updates::Updates;
use anyhow::{Context, Result, anyhow};
use sky_catalog::Found;
use sky_render::{GpuChoice, NightFilter, Renderer, Rescale, open_device, pick, scaled_size};
use sky_ui::egui;
use sky_ui::settings::{Settings, StartView, carry_changes, round_to};
use sky_ui::setup::Graphics;
use sky_ui::store;
use sky_ui::timebar::TimeAction;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
use winit::window::{Fullscreen, Theme, Window, WindowId};

/// A press that moves less than this is a click, not a drag (logical px).
const CLICK_SLOP: f64 = 4.0;
/// How close a click must be to a star or body to select it (logical px).
const PICK_RADIUS: f64 = 14.0;
const TITLE_INTERVAL: Duration = Duration::from_millis(250);
const IDLE_REDRAW: Duration = Duration::from_millis(500);
/// Settings are written this long after the last change, so dragging a
/// scale writes the files once, not every frame.
const SAVE_DELAY: Duration = Duration::from_millis(800);
/// How often to look for Windows' answer while it finds the location.
const LOCATION_POLL: Duration = Duration::from_millis(200);
/// How often to look for the update check's answer while it runs.
const UPDATES_POLL: Duration = Duration::from_millis(500);
/// How often to look whether the graphics are ready, while they start.
const GRAPHICS_POLL: Duration = Duration::from_millis(30);
/// The window opens when the sky is ready to draw, or after this long,
/// so a slow start still shows the window, which can then be closed.
const SHOW_AFTER: Duration = Duration::from_millis(2500);
/// After this long, the title says what to do if the graphics never start.
const STUCK_AFTER: Duration = Duration::from_secs(30);

pub fn run(
    view: ViewState,
    sky: Sky,
    interface: Interface,
    config_dir: PathBuf,
    loaded: store::Loaded,
    startup: Startup,
) -> Result<()> {
    let event_loop = EventLoop::new().context("cannot start the window system")?;
    let mut instance = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
    // After a start that did not finish, Windows' own interface: the one
    // its drivers are best tested with, and the one its software
    // renderer needs.
    if cfg!(windows) && startup.stepped_down_from.is_some() && std::env::var_os("WGPU_BACKEND").is_none() {
        instance.backends = wgpu::Backends::DX12;
    }
    let mut app = App {
        last: view.settings.clone(),
        saved: loaded.settings,
        updates: Updates::new(config_dir.clone()),
        red_pointers: crate::cursor::RedPointers::default(),
        files: Files {
            dir: config_dir,
            written: loaded.texts,
            keep_copy: loaded.keep_copy,
            due: loaded.needs_save.then(Instant::now),
        },
        view,
        sky: Arc::new(sky),
        interface,
        egui: None,
        instance: wgpu::Instance::new(instance),
        startup,
        started: Instant::now(),
        pending: None,
        stuck_said: false,
        window: None,
        gpu: None,
        error: None,
        cursor: (0.0, 0.0),
        drag: None,
        held: HashSet::new(),
        modifiers: ModifiersState::empty(),
        last_frame: Instant::now(),
        last_title: long_ago(),
        title: String::new(),
        next_idle_redraw: Instant::now(),
        ui_repaint: None,
        locator: Locator::default(),
        music: Music::new(),
        minimised: false,
        occluded: false,
        search_hits: Vec::new(),
        place_hits: Vec::new(),
        frame_times: crate::quality::FrameTimes::default(),
        planner: Planner::default(),
        dark_title: None,
    };
    event_loop.run_app(&mut app).context("window system error")?;
    app.save_now();
    match app.error {
        Some(e) => Err(anyhow!(e)),
        None => Ok(()),
    }
}

struct Gpu {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
    painter: Painter,
    /// The view format the interface is drawn into.
    ui_format: wgpu::TextureFormat,
    /// Red night mode: the frame goes to the screen through it.
    night: NightFilter,
    /// The render scale: the sky drawn smaller, then stretched.
    rescale: Rescale,
    /// What kind of graphics these are, for the automatic quality.
    kind: wgpu::DeviceType,
    /// The adapter's name and interface ("Some Graphics, Vulkan"), for the
    /// frame-time readout.
    adapter: String,
    /// The graphics asked for that it is drawing with.
    choice: GpuChoice,
}

struct Drag {
    start: (f64, f64),
    moved: bool,
}

/// The settings files, and when they are next due to be written.
struct Files {
    dir: PathBuf,
    written: [Option<String>; 2],
    keep_copy: [bool; 2],
    due: Option<Instant>,
}

struct App {
    view: ViewState,
    /// Shared with the thread that starts the graphics.
    sky: Arc<Sky>,
    interface: Interface,
    egui: Option<egui_winit::State>,
    /// What the settings files should hold: the settings as read, with
    /// every change the user has made since, but not the command line's.
    saved: Settings,
    /// The settings in effect as of the last frame, to see what changed.
    last: Settings,
    files: Files,
    instance: wgpu::Instance,
    /// This start, and the graphics it uses.
    startup: Startup,
    /// When the window was asked for.
    started: Instant,
    /// The graphics, while a thread of their own starts them: the window
    /// keeps answering however long that takes.
    pending: Option<Receiver<Result<Gpu, String>>>,
    /// Whether the title has said the graphics are slow to start.
    stuck_said: bool,
    window: Option<Arc<Window>>,
    gpu: Option<Gpu>,
    error: Option<String>,
    cursor: (f64, f64),
    drag: Option<Drag>,
    held: HashSet<KeyCode>,
    modifiers: ModifiersState,
    last_frame: Instant,
    last_title: Instant,
    title: String,
    next_idle_redraw: Instant,
    /// When the interface asked to be drawn again (an animation).
    ui_repaint: Option<Instant>,
    /// Asks Windows where the computer is, when the user wants that.
    locator: Locator,
    /// Asks github.com what the newest version is, if the user allows it.
    updates: Updates,
    /// The mouse pointers drawn for red night mode.
    red_pointers: crate::cursor::RedPointers,
    /// The background music, kept in step with the settings each frame.
    music: Music,
    /// The window is minimised (zero size) or hidden from view.
    minimised: bool,
    occluded: bool,
    /// What each row of the search list is.
    search_hits: Vec<Found>,
    /// Which town or city each row of the place search is.
    place_hits: Vec<usize>,
    /// How long frames take, for the readout.
    frame_times: crate::quality::FrameTimes,
    /// Whether the title bar was last asked to be dark (in red night
    /// mode) or to follow the system.
    dark_title: Option<bool>,
    /// The night ahead: the Tonight list, the timeline, rise and set.
    planner: Planner,
}

impl App {
    fn init(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        let attrs = Window::default_attributes()
            .with_title("Hipparchus")
            .with_inner_size(LogicalSize::new(1280.0, 800.0))
            .with_min_inner_size(LogicalSize::new(1024.0, 640.0))
            // Shown when the sky is ready to draw (see `graphics_ready`).
            .with_visible(false)
            // Windows draws this one small, in the title bar; other systems
            // use it for the taskbar too.
            .with_window_icon(icon(if cfg!(windows) { ICON_SMALL } else { ICON_LARGE }));
        // The taskbar and Alt+Tab show the larger one.
        #[cfg(windows)]
        let attrs = {
            use winit::platform::windows::WindowAttributesExtWindows;
            attrs.with_taskbar_icon(icon(ICON_LARGE))
        };
        let window = Arc::new(event_loop.create_window(attrs).map_err(|e| format!("cannot open a window: {e}"))?);
        let surface =
            self.instance.create_surface(window.clone()).map_err(|e| format!("cannot draw into the window: {e}"))?;
        // The graphics start on a thread of their own: opening the device,
        // compiling the shaders and preparing the maps and photos can take
        // many seconds on a modest computer, and a window that does not
        // answer for five is marked as not responding.
        let (tx, rx) = std::sync::mpsc::channel();
        let (instance, sky, choice) = (self.instance.clone(), self.sky.clone(), self.startup.choice);
        let (size, scale) = (window.inner_size(), window.scale_factor());
        std::thread::Builder::new()
            .name("graphics".into())
            .spawn(move || {
                let _ = tx.send(start_graphics(&instance, surface, choice, size, scale, &sky));
            })
            .map_err(|e| format!("cannot start the graphics: {e}"))?;
        self.pending = Some(rx);
        self.started = Instant::now();
        self.window = Some(window);
        if self.view.settings.profile.home.find_at_start {
            self.find_location();
        }
        Ok(())
    }

    /// Takes the graphics once their thread has started them, and shows
    /// the window; until then, shows it after a while so a slow start can
    /// be seen and closed. Returns whether they are still starting.
    fn graphics_ready(&mut self, event_loop: &ActiveEventLoop) -> bool {
        let Some(rx) = &self.pending else { return false };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => {
                if let Some(window) = &self.window {
                    let waited = self.started.elapsed();
                    if waited >= SHOW_AFTER && window.is_visible() == Some(false) {
                        window.set_title("Hipparchus, getting the sky ready");
                        window.set_visible(true);
                    }
                    if waited >= STUCK_AFTER && !self.stuck_said {
                        // The next start steps down to safer graphics.
                        window.set_title(
                            "Hipparchus is taking long to start: close it and open it again, and it will use safer graphics",
                        );
                        self.stuck_said = true;
                    }
                }
                event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + GRAPHICS_POLL));
                return true;
            }
            Err(TryRecvError::Disconnected) => Err("the graphics stopped while starting".into()),
        };
        self.pending = None;
        let gpu = match result {
            Ok(gpu) => gpu,
            Err(e) => {
                self.error = Some(e);
                event_loop.exit();
                return false;
            }
        };
        eprintln!("rendering on {} ({:.1} s to start the graphics)", gpu.adapter, self.started.elapsed().as_secs_f64());
        let Some(window) = self.window.clone() else { return false };
        let max_texture = gpu.device.limits().max_texture_dimension_2d as usize;
        self.egui = Some(egui_winit::State::new(
            self.interface.ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            Some(max_texture),
        ));
        let used = gpu.choice;
        self.gpu = Some(gpu);
        // The window may have changed size while it was shown and waiting.
        let size = window.inner_size();
        self.resize(size.width, size.height);
        window.set_title("Hipparchus");
        window.set_visible(true);
        if self.startup.stepped_down_from.is_some() {
            // Kept, so later starts use what worked; the user can change it.
            if let Some(setting) = sky_ui::settings::Graphics::from_key(used.name()) {
                self.view.settings.interface.graphics = setting;
                self.last.interface.graphics = setting;
                self.saved.interface.graphics = setting;
                self.files.due = Some(Instant::now());
            }
            self.notify(format!(
                "Hipparchus did not finish starting last time, so it now draws with {}. \
                 To change that: Settings, Interface, Graphics.",
                graphics_name(used)
            ));
        } else if used != self.startup.choice {
            self.notify(format!(
                "The graphics chosen in Settings would not start, so Hipparchus draws with {} this time.",
                graphics_name(used)
            ));
        }
        self.request_redraw();
        false
    }

    fn request_redraw(&self) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }

    fn scale(&self) -> f64 {
        self.window.as_ref().map_or(1.0, |w| w.scale_factor())
    }

    fn size(&self) -> (u32, u32) {
        self.gpu.as_ref().map_or((1, 1), |g| (g.config.width, g.config.height))
    }

    fn resize(&mut self, width: u32, height: u32) {
        if let Some(g) = &mut self.gpu
            && width > 0
            && height > 0
        {
            g.config.width = width;
            g.config.height = height;
            g.surface.configure(&g.device, &g.config);
        }
    }

    fn notify(&mut self, msg: impl Into<String>) {
        self.interface.notify(msg);
        self.request_redraw();
    }

    fn click(&mut self, at: (f64, f64)) {
        let frame = self.view.sky_frame(&self.sky);
        let bodies = self.view.bodies(&self.sky, &frame);
        let radius = PICK_RADIUS * self.scale();
        let moons = crate::state::moon_views(&self.sky, &frame, &bodies);
        let picked = pick(&self.view.scene(&self.sky, &frame, &bodies, &moons), self.size(), at, radius);
        self.view.clicked(picked);
        self.last_title = long_ago();
    }

    /// Selects what the search found and turns the view to it.
    fn go_to(&mut self, found: Found, frame: &sky_core::SkyFrame, bodies: &[sky_ephem::BodyView]) {
        self.view.selected = selection_of(found);
        self.view.tracking = false;
        let placed = self.view.aim(found, &self.sky, frame, bodies, Instant::now());
        match found {
            Found::Constellation(i) if placed => {
                if let Some(c) = self.sky.data.constellations.get(i) {
                    let text = if c.meaning.is_empty() { c.name.clone() } else { format!("{}, {}", c.name, c.meaning) };
                    self.notify(text);
                }
            }
            Found::Body(b) if !placed => {
                self.notify(format!("{} cannot be placed: there is no ephemeris for this date", b.name()))
            }
            _ => {}
        }
        self.last_title = long_ago();
    }

    /// Turns the view to a row of the Tonight panel. If it is down, or the
    /// sky too bright to see it, the clock first goes to when it is best.
    fn choose_tonight(&mut self, row: (usize, usize)) {
        let Some((found, best)) = self.planner.target(row) else { return };
        let frame = self.view.sky_frame(&self.sky);
        let bodies = self.view.bodies(&self.sky, &frame);
        let up = seen(found, &self.sky, &frame, &bodies).is_some_and(|enu| enu.z > 0.0);
        let sun_alt = bodies.iter().find(|v| v.body() == sky_core::Body::Sun).map_or(-1.0, |v| v.observed.z);
        if up && sun_alt < (-6f64).to_radians().sin() {
            self.go_to(found, &frame, &bodies);
            return;
        }
        self.view.clock.set_jd(best);
        let frame = self.view.sky_frame(&self.sky);
        let bodies = self.view.bodies(&self.sky, &frame);
        self.go_to(found, &frame, &bodies);
        let time = self.view.formats().time(&self.view.zone.local(best).time, false);
        self.notify(format!("Showing {time}, when it is best seen tonight"));
    }

    /// Does what the time bar asked of the clock.
    fn change_time(&mut self, asked: TimeAction) {
        let clock = &mut self.view.clock;
        match asked {
            TimeAction::StepBack => clock.step_days(-1.0),
            TimeAction::StepForward => clock.step_days(1.0),
            TimeAction::Run(running) => clock.run(running),
            TimeAction::Multiplier(m) => clock.set_speed(m, clock.speed().1),
            TimeAction::Pace(pace) => clock.set_speed(clock.speed().0, pace),
            TimeAction::Now => {
                clock.reset_to_now();
                self.notify("Back to the present");
            }
            TimeAction::GoTo(local) => {
                let jd = self.view.zone.utc_of(&local);
                self.view.clock.set_jd(jd);
            }
        }
        self.last_title = long_ago();
    }

    /// Goes close to the selected object, and tracks it there.
    fn visit(&mut self) {
        let Some(selected) = self.view.selected else { return };
        let frame = self.view.sky_frame(&self.sky);
        let bodies = self.view.bodies(&self.sky, &frame);
        let found = crate::state::found_of(selected);
        if !self.view.visit(found, &self.sky, &frame, &bodies, Instant::now()) {
            self.notify("It cannot be placed: there is no ephemeris for this date");
        }
    }

    /// Starts or stops tracking the selected object.
    fn toggle_tracking(&mut self) {
        let frame = self.view.sky_frame(&self.sky);
        let bodies = self.view.bodies(&self.sky, &frame);
        let was = self.view.tracking;
        let now = self.view.toggle_tracking(&self.sky, &frame, &bodies, Instant::now());
        if now != was {
            self.notify(if now { "Tracking: it stays in the middle as the sky turns" } else { "Tracking off" });
        }
    }

    /// Smooth motion from held keys.
    fn apply_held_keys(&mut self, dt: f64) {
        let cam = &mut self.view.camera;
        let step = cam.fov * 0.6 * dt;
        let (mut az, mut alt, mut zoom) = (0.0, 0.0, 0.0);
        for key in &self.held {
            match key {
                KeyCode::ArrowLeft => az -= step,
                KeyCode::ArrowRight => az += step,
                KeyCode::ArrowUp => alt += step,
                KeyCode::ArrowDown => alt -= step,
                KeyCode::PageUp => zoom -= 1.5 * dt,
                KeyCode::PageDown => zoom += 1.5 * dt,
                _ => {}
            }
        }
        cam.set(cam.azimuth + az, cam.altitude + alt, cam.fov);
        if az != 0.0 || alt != 0.0 {
            self.view.take_view();
        }
        if zoom != 0.0 {
            self.view.zoom(2f64.powf(zoom));
        }
    }

    fn key(&mut self, ev: &KeyEvent) {
        let PhysicalKey::Code(code) = ev.physical_key else { return };
        // The first-run setup has the keyboard; the sky's keys wait.
        if self.interface.setup.open && code != KeyCode::F11 {
            return;
        }
        let held_kind = matches!(
            code,
            KeyCode::ArrowLeft
                | KeyCode::ArrowRight
                | KeyCode::ArrowUp
                | KeyCode::ArrowDown
                | KeyCode::PageUp
                | KeyCode::PageDown
        );
        if held_kind {
            if ev.state == ElementState::Pressed {
                self.held.insert(code);
            } else {
                self.held.remove(&code);
            }
            return;
        }
        if ev.state != ElementState::Pressed {
            return;
        }
        let ctrl = self.modifiers.control_key();
        let shift = self.modifiers.shift_key();
        let clock = &mut self.view.clock;
        let d = &mut self.view.settings.display;
        match code {
            KeyCode::Comma if ctrl && !ev.repeat => self.interface.panel.open = !self.interface.panel.open,
            KeyCode::KeyF if ctrl && !ev.repeat => self.interface.search.focus(),
            _ if ctrl => return,
            // ? (shift and /) or F1: every shortcut.
            KeyCode::Slash if shift && !ev.repeat => self.interface.keys.open = !self.interface.keys.open,
            KeyCode::F1 if !ev.repeat => self.interface.keys.open = !self.interface.keys.open,
            KeyCode::Slash if !ev.repeat => self.interface.search.focus(),
            KeyCode::KeyT if !ev.repeat => self.toggle_tracking(),
            KeyCode::KeyV if !ev.repeat => self.visit(),
            KeyCode::KeyS if !ev.repeat => {
                let frame = self.view.sky_frame(&self.sky);
                let bodies = self.view.bodies(&self.sky, &frame);
                self.view.toggle_spin(&bodies, Instant::now());
            }
            KeyCode::Space if !ev.repeat => clock.toggle_pause(),
            KeyCode::BracketRight if !ev.repeat => clock.faster(),
            KeyCode::BracketLeft if !ev.repeat => clock.slower(),
            KeyCode::KeyN if !ev.repeat => {
                clock.reset_to_now();
                self.notify("Back to the present");
            }
            KeyCode::Equal => clock.step_days(1.0),
            KeyCode::Minus => clock.step_days(-1.0),
            KeyCode::KeyG if !ev.repeat => d.ground = !d.ground,
            KeyCode::KeyC if !ev.repeat => d.constellations = !d.constellations,
            KeyCode::KeyB if !ev.repeat => d.boundaries = !d.boundaries,
            KeyCode::KeyA if !ev.repeat => d.altaz_grid = !d.altaz_grid,
            KeyCode::KeyE if !ev.repeat => d.equatorial_grid = !d.equatorial_grid,
            KeyCode::KeyW if !ev.repeat => d.milky_way = !d.milky_way,
            KeyCode::KeyU if !ev.repeat => self.interface.tonight.open = !self.interface.tonight.open,
            KeyCode::KeyL if !ev.repeat => {
                let interface = &mut self.view.settings.interface;
                interface.timeline = !interface.timeline;
            }
            KeyCode::KeyK if !ev.repeat => {
                let interface = &mut self.view.settings.interface;
                interface.time_bar = !interface.time_bar;
            }
            KeyCode::KeyP if !ev.repeat => d.deep_sky_photos = !d.deep_sky_photos,
            KeyCode::KeyD if !ev.repeat => {
                d.atmosphere = !d.atmosphere;
                let on = d.atmosphere;
                self.notify(if on { "Daylight on" } else { "Daylight off: stars at any hour" });
            }
            KeyCode::KeyR if shift && !ev.repeat => {
                d.refraction = !d.refraction;
                let on = d.refraction;
                self.notify(if on { "Refraction on" } else { "Refraction off: the airless sky" });
            }
            KeyCode::KeyR if !ev.repeat => {
                let interface = &mut self.view.settings.interface;
                interface.red = !interface.red;
                let on = interface.red;
                self.notify(if on { "Red night mode on" } else { "Red night mode off" });
            }
            KeyCode::KeyM if !ev.repeat => {
                let sound = &mut self.view.settings.sound;
                sound.music = !sound.music;
                let on = sound.music;
                self.notify(if on { "Music on" } else { "Music off" });
            }
            KeyCode::Home if !ev.repeat => {
                self.view.take_view();
                self.view.camera = self.view.start_camera();
            }
            KeyCode::Escape if !ev.repeat => {
                if self.interface.keys.open {
                    self.interface.keys.open = false;
                } else if self.interface.time.open {
                    self.interface.time.open = false;
                } else if self.interface.panel.open {
                    self.interface.panel.open = false;
                } else if self.interface.about.open {
                    self.interface.about.open = false;
                } else if self.interface.tonight.open {
                    self.interface.tonight.open = false;
                } else if self.view.selected.take().is_none()
                    && let Some(w) = &self.window
                    && w.fullscreen().is_some()
                {
                    w.set_fullscreen(None);
                }
            }
            KeyCode::F11 if !ev.repeat => {
                if let Some(w) = &self.window {
                    let next = match w.fullscreen() {
                        Some(_) => None,
                        None => Some(Fullscreen::Borderless(None)),
                    };
                    w.set_fullscreen(next);
                }
            }
            KeyCode::F12 if !ev.repeat => self.screenshot(),
            KeyCode::F3 if !ev.repeat => {
                let interface = &mut self.view.settings.interface;
                interface.frame_times = !interface.frame_times;
            }
            _ => return,
        }
        self.request_redraw();
        self.last_title = long_ago();
    }

    fn screenshot(&mut self) {
        let dir = screenshot_dir();
        let stamp = sky_core::time::DateTime::from_jd(sky_core::time::now_jd()).to_string().replace([' ', ':'], "-");
        let path = dir.join(format!("hipparchus-{stamp}.png"));
        let result = std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display())).and_then(|_| {
            headless::screenshot(&self.view, &self.sky, self.size(), &path, None, None, self.startup.choice)
                .map_err(|e| format!("{e:#}"))
        });
        match result {
            Ok(()) => self.notify(format!("Saved {}", path.display())),
            Err(e) => self.notify(format!("The screenshot failed: {e}")),
        }
    }

    /// Notes what the user changed in the settings this frame, for the
    /// files, and keeps the rest of the view in step. Returns true if
    /// anything changed.
    fn settings_changed(&mut self) -> bool {
        // Only what changed goes to the files, so a location given on the
        // command line is never saved unless the user then edits it.
        if !carry_changes(&mut self.saved, &self.last, &self.view.settings) {
            return false;
        }
        self.view.sync_zone();
        self.last = self.view.settings.clone();
        self.files.due = Some(Instant::now() + SAVE_DELAY);
        true
    }

    /// Writes the settings files if a save is due.
    fn save_if_due(&mut self) {
        if self.files.due.is_some_and(|due| Instant::now() >= due) {
            self.save_now();
        }
    }

    fn save_now(&mut self) {
        if self.files.due.take().is_none() {
            return;
        }
        let f = &mut self.files;
        match store::save(&f.dir, &self.saved, &mut f.written, &mut f.keep_copy) {
            Ok(()) => self.interface.save_error = None,
            Err(e) => {
                eprintln!("settings: {e}");
                self.interface.save_error = Some(e);
            }
        }
    }

    /// Asks Windows where the computer is; the answer arrives in a later
    /// frame (`take_location`).
    fn find_location(&mut self) {
        // To name the place found by the town it is in.
        self.sky.places.start();
        if location::SUPPORTED {
            self.locator.start();
            self.interface.location = sky_ui::panel::LocationStatus::Finding;
        }
    }

    /// Moves the home site to a town or city from the place search.
    fn move_to_place(&mut self, index: usize) {
        let crate::places::Lookup::Ready(places) = self.sky.places.get() else { return };
        let Some(place) = places.get(index) else { return };
        let home = &mut self.view.settings.profile.home;
        crate::places::move_to(home, &place, self.interface.system_zone());
        let name = home.name.clone();
        self.notify(format!("Showing the sky from {name}"));
    }

    /// Applies an answer from Windows, if one has come.
    fn take_location(&mut self) {
        let Some(answer) = self.locator.poll() else { return };
        let formats = *self.view.formats();
        self.interface.location = location::status(&answer, &formats);
        if let Ok(fix) = &answer {
            let nearby = crate::places::nearby_name(&self.sky.places, fix.latitude, fix.longitude);
            location::apply(&mut self.view.settings.profile.home, fix, nearby);
        }
        self.notify(location::notice(&answer, &formats));
    }

    /// Runs the update check when it is allowed and due (never while the
    /// setup is open, which may yet turn it on), takes its answer, and
    /// keeps the news card and About in step.
    fn check_updates(&mut self, open: bool, close: bool) {
        if open && let Some(card) = &self.updates.card {
            open_link(&card.url);
        }
        if open || close {
            self.updates.told();
        }
        let allowed = self.view.settings.interface.updates;
        if !self.interface.setup.open {
            self.updates.start_if_due(allowed);
        }
        self.updates.poll(self.view.settings.interface.star_pack);
        self.interface.news = self.updates.card.as_ref().map(|card| card.shown.clone());
        if self.interface.about.open {
            self.interface.about.updates = self.updates.status(allowed);
        }
    }

    fn redraw(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f64().min(0.1);
        self.last_frame = now;
        self.apply_held_keys(dt);
        let Some(window) = self.window.clone() else { return };

        // The interface runs first, so what it changes shows this frame.
        let frame = self.view.sky_frame(&self.sky);
        let bodies = self.view.bodies(&self.sky, &frame);
        let site = site(&self.view, &self.sky, &frame, &bodies);
        let time = self.view.settings.interface.time_bar.then(|| time_bar(&self.view, &frame));
        let mut plate = nameplate(&self.view, &self.sky, &frame, &bodies);
        if let (Some(plate), Some(selected)) = (&mut plate, self.view.selected) {
            plate.readouts.extend(self.planner.readouts(&self.view, &self.sky, crate::state::found_of(selected)));
        }
        let timeline = self
            .view
            .settings
            .interface
            .timeline
            .then(|| self.planner.timeline(&self.view, &self.sky, self.view.selected.map(crate::state::found_of)));
        let timeline = timeline.flatten();
        let input = self.egui.as_mut().map(|s| s.take_egui_input(&window)).unwrap_or_default();
        let (sky, hits) = (&self.sky, &mut self.search_hits);
        let mut find = |query: &str| {
            let (found, rows) = search_rows(sky, &frame, &bodies, query);
            *hits = found;
            rows
        };
        let formats = *self.view.formats();
        let place_hits = &mut self.place_hits;
        let mut find_place = |query: &str| {
            let (answer, found) = crate::places::search(&sky.places, query, &formats);
            *place_hits = found;
            answer
        };
        let tonight = if self.interface.tonight.open { self.planner.tonight(&self.view, sky) } else { None };
        let readout: Option<Vec<String>> = match (&self.gpu, self.view.settings.interface.frame_times) {
            (Some(g), true) => Some(vec![
                self.frame_times.line(),
                g.adapter.clone(),
                format!("Quality {}", crate::quality::describe(self.view.settings.interface.quality, g.kind)),
            ]),
            _ => None,
        };
        let shown = Shown {
            site: &site,
            nameplate: plate.as_ref(),
            tonight,
            timeline: timeline.as_ref(),
            time: time.as_ref(),
            frame_times: readout.as_deref(),
            graphics: self.gpu.as_ref().map_or(Graphics::Unknown, |g| crate::quality::graphics_of(g.kind)),
        };
        let (mut output, actions) =
            self.interface.run(input, &mut self.view.settings, &shown, &mut find, &mut find_place);
        if actions.wants_places {
            self.sky.places.start();
        }
        if let Some(index) = actions.place.and_then(|i| self.place_hits.get(i).copied()) {
            self.move_to_place(index);
        }
        if let Some(row) = actions.tonight {
            self.choose_tonight(row);
        }
        if let Some(jd) = actions.scrub {
            self.view.clock.set_jd(jd);
        }
        if let Some(asked) = actions.time {
            self.change_time(asked);
        }
        if let Some(found) = actions.picked.and_then(|i| self.search_hits.get(i).copied()) {
            self.go_to(found, &frame, &bodies);
        }
        if actions.centre
            && let Some(selected) = self.view.selected
        {
            self.view.aim(crate::state::found_of(selected), &self.sky, &frame, &bodies, now);
        }
        if actions.track {
            self.toggle_tracking();
        }
        if actions.visit {
            self.visit();
        }
        if actions.real_view {
            self.view.turn = None;
            self.view.spin = None;
        }
        if actions.spin {
            self.view.toggle_spin(&bodies, now);
        }
        if actions.deselect {
            self.view.selected = None;
            self.view.tracking = false;
            self.last_title = long_ago();
        }
        if actions.find_location {
            self.find_location();
        }
        if actions.open_location_settings {
            location::open_settings();
        }
        if actions.setup_done {
            // Writing the profile now means the setup is not shown again.
            self.files.due = Some(Instant::now());
        }
        self.take_location();
        self.check_updates(actions.news_open, actions.news_close);
        let sound = &self.view.settings.sound;
        self.music.update(sound.music, sound.volume, self.minimised || self.occluded);
        if actions.use_current_view {
            let c = self.view.camera;
            self.view.settings.view = StartView {
                azimuth: round_to(c.azimuth.to_degrees().rem_euclid(360.0), 1),
                altitude: round_to(c.altitude.to_degrees(), 1),
                fov: round_to(c.fov.to_degrees(), 1),
            };
        }
        for command in &output.platform_output.commands {
            if let egui::OutputCommand::OpenUrl(link) = command {
                open_link(&link.url);
            }
        }
        // In red night mode the pointer is drawn red too.
        let interface = &self.view.settings.interface;
        if interface.red {
            let (icon, scale) = (output.platform_output.cursor_icon, self.interface.ctx.pixels_per_point());
            output.platform_output.cursor_image = self.red_pointers.get(icon, interface.red_brightness, scale);
        }
        if let Some(state) = &mut self.egui {
            state.handle_platform_output_with_event_loop(
                &window,
                event_loop,
                std::mem::take(&mut output.platform_output),
            );
        }
        self.ui_repaint = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map(|v| v.repaint_delay)
            .filter(|d| *d < Duration::from_secs(1))
            .map(|d| now + d);
        let (frame, bodies) = if self.settings_changed() {
            let frame = self.view.sky_frame(&self.sky);
            let bodies = self.view.bodies(&self.sky, &frame);
            (frame, bodies)
        } else {
            (frame, bodies)
        };
        // The camera moves on its own along a glide, or with what it tracks.
        self.view.steer(&self.sky, &frame, &bodies, now);

        // A light title bar would glare beside a red screen.
        let red = self.view.settings.interface.red;
        if self.dark_title != Some(red) {
            window.set_theme(red.then_some(Theme::Dark));
            self.dark_title = Some(red);
        }
        if now - self.last_title >= TITLE_INTERVAL {
            let t = title(&self.view, &self.sky, &frame, &bodies);
            if t != self.title {
                window.set_title(&t);
                self.title = t;
            }
            self.last_title = now;
        }

        let size = self.size();
        let scale = self.scale();
        let Some(g) = &mut self.gpu else {
            output.textures_delta.clear();
            return;
        };
        // Textures first: egui's font atlas must be kept even on a frame
        // that is not drawn.
        g.painter.update_textures(&g.device, &g.queue, &output.textures_delta);
        let texture = match g.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) => Some(t),
            wgpu::CurrentSurfaceTexture::Suboptimal(t) => {
                // Draw this one, reconfigure for the next.
                g.surface.configure(&g.device, &g.config);
                Some(t)
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                g.surface.configure(&g.device, &g.config);
                window.request_redraw();
                None
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => None,
            wgpu::CurrentSurfaceTexture::Validation => {
                eprintln!("surface validation error; skipping frame");
                None
            }
        };
        let shown = &self.view.settings.interface;
        let red = shown.red.then_some(shown.red_brightness);
        if red.is_none() {
            g.night.release();
        }
        // The quality setting: the sky drawn at a fraction of the window's
        // resolution, then stretched; the interface stays sharp.
        let render_scale = crate::quality::render_scale(shown.quality, g.kind);
        let sky_size = scaled_size(size, render_scale);
        if sky_size == size {
            g.rescale.release();
        }
        if let Some(texture) = texture {
            let moons = crate::state::moon_views(&self.sky, &frame, &bodies);
            let scene = self.view.scene(&self.sky, &frame, &bodies, &moons);
            let list = g.renderer.prepare_scaled(&scene, size, scale, sky_size);
            let screen = texture.texture.create_view(&wgpu::TextureViewDescriptor::default());
            // In red night mode the frame is drawn into a texture of its
            // own, then mapped to red on its way to the screen.
            let drawn = match red {
                Some(_) => g.night.frame(&g.device, size),
                None => &texture.texture,
            };
            let target = drawn.create_view(&wgpu::TextureViewDescriptor::default());
            let ui_view =
                drawn.create_view(&wgpu::TextureViewDescriptor { format: Some(g.ui_format), ..Default::default() });
            let mut encoder = g.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
            if sky_size == size {
                g.renderer.render(&g.queue, &mut encoder, &target, &list);
            } else {
                let small = g.rescale.target(&g.device, sky_size).create_view(&wgpu::TextureViewDescriptor::default());
                g.renderer.render(&g.queue, &mut encoder, &small, &list);
                g.rescale.apply(&g.device, &mut encoder, &target);
                g.renderer.render_labels(&g.queue, &mut encoder, &target, &list);
            }
            let ppp = output.pixels_per_point;
            let primitives = self.interface.ctx.tessellate(std::mem::take(&mut output.shapes), ppp);
            let target = Target { view: &ui_view, size, pixels_per_point: ppp };
            g.painter.paint(&g.device, &g.queue, &mut encoder, &target, &primitives);
            if let Some(brightness) = red {
                g.night.apply(&g.device, &g.queue, &mut encoder, &screen, brightness);
            }
            g.queue.submit([encoder.finish()]);
            self.frame_times.record(now, now.elapsed());
            window.pre_present_notify();
            g.queue.present(texture);
            if !self.startup.finished() {
                self.startup.finish();
                eprintln!("first frame {:.1} s after the window", self.started.elapsed().as_secs_f64());
            }
        }
        g.painter.free_textures(&output.textures_delta);
        output.textures_delta.clear();
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        if let Err(e) = self.init(event_loop) {
            self.error = Some(e);
            event_loop.exit();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let (Some(state), Some(window)) = (&mut self.egui, &self.window) {
            let response = state.on_window_event(window, &event);
            if response.repaint {
                window.request_redraw();
            }
        }
        match event {
            WindowEvent::CloseRequested => {
                self.save_now();
                event_loop.exit();
            }
            WindowEvent::Resized(size) => {
                self.resize(size.width, size.height);
                self.minimised = size.width == 0 || size.height == 0;
                let sound = &self.view.settings.sound;
                self.music.update(sound.music, sound.volume, self.minimised || self.occluded);
                self.request_redraw();
            }
            WindowEvent::Occluded(hidden) => {
                self.occluded = hidden;
                let sound = &self.view.settings.sound;
                self.music.update(sound.music, sound.volume, self.minimised || self.occluded);
                self.request_redraw();
            }
            WindowEvent::ModifiersChanged(m) => self.modifiers = m.state(),
            WindowEvent::CursorMoved { position, .. } => {
                let (x, y) = (position.x, position.y);
                let (dx, dy) = (x - self.cursor.0, y - self.cursor.1);
                self.cursor = (x, y);
                let slop = CLICK_SLOP * self.scale();
                let height = self.size().1 as f64;
                if let Some(drag) = &mut self.drag {
                    if !drag.moved && ((x - drag.start.0).powi(2) + (y - drag.start.1).powi(2)).sqrt() > slop {
                        drag.moved = true;
                    }
                    if drag.moved {
                        // A followed planet large in the view turns under the
                        // drag; otherwise the sky moves, and following stops.
                        let frame = self.view.sky_frame(&self.sky);
                        let bodies = self.view.bodies(&self.sky, &frame);
                        match self.view.turnable(&bodies) {
                            Some((body, radius)) => self.view.turn_by(body, radius, dx, dy, height),
                            None => {
                                self.view.take_view();
                                self.view.camera.drag(dx, dy, height);
                            }
                        }
                        self.request_redraw();
                    }
                }
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => match state {
                // A press on the interface belongs to it, not to the sky.
                ElementState::Pressed if !self.interface.pointer_over() => {
                    self.drag = Some(Drag { start: self.cursor, moved: false });
                }
                ElementState::Pressed => {}
                ElementState::Released => {
                    if let Some(drag) = self.drag.take()
                        && !drag.moved
                    {
                        self.click(self.cursor);
                    }
                    self.request_redraw();
                }
            },
            WindowEvent::MouseWheel { delta, .. } if !self.interface.pointer_over() => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y as f64,
                    MouseScrollDelta::PixelDelta(p) => p.y / 60.0,
                };
                self.view.zoom(0.87f64.powf(lines));
                self.request_redraw();
            }
            // While a field is being typed into, keys are text, not commands.
            WindowEvent::KeyboardInput { event, .. } if !self.interface.typing() => self.key(&event),
            WindowEvent::Focused(false) => {
                self.held.clear();
                self.drag = None;
            }
            WindowEvent::RedrawRequested => self.redraw(event_loop),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.save_if_due();
        if self.graphics_ready(event_loop) {
            return;
        }
        // While Windows looks for the location, check for its answer often.
        if self.locator.busy() {
            self.ui_repaint =
                Some(self.ui_repaint.map_or(Instant::now() + LOCATION_POLL, |t| t.min(Instant::now() + LOCATION_POLL)));
        }
        if self.updates.busy() {
            self.ui_repaint =
                Some(self.ui_repaint.map_or(Instant::now() + UPDATES_POLL, |t| t.min(Instant::now() + UPDATES_POLL)));
        }
        let animating =
            self.view.clock.is_fast() || !self.held.is_empty() || self.view.glide.is_some() || self.view.spin.is_some();
        if animating {
            event_loop.set_control_flow(ControlFlow::Poll);
            self.request_redraw();
            return;
        }
        // At real-time speed the sky moves well under a pixel a second, so
        // redraw only twice a second (for the clock), on input, when the
        // interface animates, or to clear a notice. At 2 to 8 times real
        // time, as much more often, so the clock's seconds keep up.
        let now = Instant::now();
        if now >= self.next_idle_redraw || self.ui_repaint.is_some_and(|t| now >= t) {
            self.request_redraw();
            self.next_idle_redraw = now + IDLE_REDRAW.div_f64(self.view.clock.rate().abs().max(1.0));
            self.ui_repaint = None;
        }
        let wake = [Some(self.next_idle_redraw), self.ui_repaint, self.files.due].into_iter().flatten().min();
        event_loop.set_control_flow(ControlFlow::WaitUntil(wake.unwrap_or(self.next_idle_redraw)));
    }
}

/// The graphics, in the words a notice uses.
fn graphics_name(choice: GpuChoice) -> &'static str {
    match choice {
        GpuChoice::Auto => "the fastest graphics",
        GpuChoice::Discrete => "the graphics card",
        GpuChoice::Integrated => "the built-in graphics",
        GpuChoice::Software => "software drawing",
    }
}

/// Opens the graphics `choice` asks for, or the software renderer if
/// those will not open, and prepares everything the sky is drawn with.
/// Runs on a thread of its own.
fn start_graphics(
    instance: &wgpu::Instance,
    surface: wgpu::Surface<'static>,
    choice: GpuChoice,
    size: winit::dpi::PhysicalSize<u32>,
    scale: f64,
    sky: &Sky,
) -> Result<Gpu, String> {
    let (adapter, device, queue, choice) = match pollster::block_on(open_device(instance, Some(&surface), choice)) {
        Ok((a, d, q)) => (a, d, q, choice),
        Err(e) if choice != GpuChoice::Software => {
            eprintln!("graphics: {e}; drawing in software instead");
            let (a, d, q) = pollster::block_on(open_device(instance, Some(&surface), GpuChoice::Software))
                .map_err(|e2| format!("{e}; and in software: {e2}"))?;
            (a, d, q, GpuChoice::Software)
        }
        Err(e) => return Err(e),
    };
    let info = adapter.get_info();
    let caps = surface.get_capabilities(&adapter);
    let mut config = surface
        .get_default_config(&adapter, size.width.max(1), size.height.max(1))
        .ok_or("the window surface is not supported by this adapter")?;
    // Shaders write linear light; an sRGB target applies the transfer curve.
    if let Some(srgb) = caps.formats.iter().copied().find(|f| f.has_srgb_suffix()) {
        config.format = srgb;
    }
    // The interface blends in sRGB space, through a view of the frame
    // without the curve, where the GPU allows one.
    // Red night mode draws into a texture viewed the same two ways.
    let flags = adapter.get_downlevel_capabilities().flags;
    let view_formats = flags.contains(wgpu::DownlevelFlags::SURFACE_VIEW_FORMATS)
        && flags.contains(wgpu::DownlevelFlags::VIEW_FORMATS);
    let ui_target = ui_format(config.format, view_formats && config.format.has_srgb_suffix());
    if ui_target != config.format {
        config.view_formats = vec![ui_target];
    }
    config.present_mode = wgpu::PresentMode::AutoVsync;
    surface.configure(&device, &config);

    let renderer = Renderer::new(
        &device,
        &queue,
        config.format,
        &sky.data,
        sky_render::Imagery { maps: Some(&sky.maps), milky_way: sky.milky_way.as_ref(), photos: &sky.photos },
        scale,
        sky_ui::fonts::ARCHIVO_80,
    );
    if let Some(problem) = &renderer.labels_problem {
        eprintln!("warning: {problem}");
    }
    let painter = Painter::new(&device, ui_target);
    let night = NightFilter::new(&device, config.format, &[ui_target]);
    let rescale = Rescale::new(&device, config.format);
    Ok(Gpu {
        surface,
        device,
        queue,
        config,
        renderer,
        painter,
        ui_format: ui_target,
        night,
        rescale,
        kind: info.device_type,
        adapter: format!("{}, {:?}", info.name, info.backend),
        choice,
    })
}

/// Opens a web address from the interface in the browser. Only https
/// addresses are opened: the interface has no others.
fn open_link(url: &str) {
    if !url.starts_with("https://") || url.contains(char::is_whitespace) {
        return;
    }
    #[cfg(windows)]
    let opener = "explorer.exe";
    #[cfg(target_os = "macos")]
    let opener = "open";
    #[cfg(not(any(windows, target_os = "macos")))]
    let opener = "xdg-open";
    if let Err(e) = std::process::Command::new(opener).arg(url).spawn() {
        eprintln!("could not open {url}: {e}");
    }
}

/// The program's icon, for the window's title bar and the taskbar; made
/// by tools/pipeline/icon.py, like the icon in hipparchus.exe.
const ICON_SMALL: &[u8] = include_bytes!("../../../assets/brand/hipparchus-icon-32.png");
const ICON_LARGE: &[u8] = include_bytes!("../../../assets/brand/hipparchus-icon-64.png");

/// An icon from a PNG, or None if it cannot be read (the window then
/// has the system's).
fn icon(png_bytes: &[u8]) -> Option<winit::window::Icon> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png_bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    if info.color_type != png::ColorType::Rgba {
        return None;
    }
    buf.truncate(info.buffer_size());
    winit::window::Icon::from_rgba(buf, info.width, info.height).ok()
}

fn screenshot_dir() -> PathBuf {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
    match home.map(|h| PathBuf::from(h).join("Pictures")) {
        Some(pictures) if pictures.is_dir() => pictures.join("Hipparchus"),
        _ => PathBuf::from("."),
    }
}

/// An instant far enough back that the next title update happens at once.
fn long_ago() -> Instant {
    Instant::now().checked_sub(TITLE_INTERVAL).unwrap_or_else(Instant::now)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both window icons decode, at their sizes, and nothing else does.
    #[test]
    fn the_icons_decode() {
        for (png_bytes, size) in [(ICON_SMALL, 32), (ICON_LARGE, 64)] {
            assert!(icon(png_bytes).is_some(), "{size} px");
            let decoder = png::Decoder::new(std::io::Cursor::new(png_bytes));
            let info = decoder.read_info().map(|r| (r.info().width, r.info().height)).ok();
            assert_eq!(info, Some((size, size)));
        }
        assert!(icon(b"not a png").is_none());
    }
}
