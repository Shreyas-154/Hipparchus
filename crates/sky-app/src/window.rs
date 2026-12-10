// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The interactive window: input, the redraw loop and the title-bar status.

use crate::headless;
use crate::state::{Sky, ViewState, status_line};
use anyhow::{Context, Result, anyhow};
use sky_render::{Camera, Renderer, open_device, pick};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

/// A press that moves less than this is a click, not a drag (logical px).
const CLICK_SLOP: f64 = 4.0;
/// How close a click must be to a star or body to select it (logical px).
const PICK_RADIUS: f64 = 14.0;
const TITLE_INTERVAL: Duration = Duration::from_millis(250);
const IDLE_REDRAW: Duration = Duration::from_millis(500);

pub fn run(view: ViewState, sky: Sky) -> Result<()> {
    let event_loop = EventLoop::new().context("cannot start the window system")?;
    let mut app = App {
        home: view.camera,
        view,
        sky,
        instance: wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env()),
        window: None,
        gpu: None,
        error: None,
        cursor: (0.0, 0.0),
        drag: None,
        held: HashSet::new(),
        last_frame: Instant::now(),
        last_title: long_ago(),
        next_idle_redraw: Instant::now(),
        notice: None,
    };
    event_loop.run_app(&mut app).context("window system error")?;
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
}

struct Drag {
    start: (f64, f64),
    moved: bool,
}

struct App {
    view: ViewState,
    sky: Sky,
    /// Camera to return to with Home.
    home: Camera,
    instance: wgpu::Instance,
    window: Option<Arc<Window>>,
    gpu: Option<Gpu>,
    error: Option<String>,
    cursor: (f64, f64),
    drag: Option<Drag>,
    held: HashSet<KeyCode>,
    last_frame: Instant,
    last_title: Instant,
    next_idle_redraw: Instant,
    /// A short message shown in the title for a few seconds.
    notice: Option<(String, Instant)>,
}

impl App {
    fn init(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        let attrs =
            Window::default_attributes().with_title("Hipparchus").with_inner_size(LogicalSize::new(1280.0, 800.0));
        let window = Arc::new(event_loop.create_window(attrs).map_err(|e| format!("cannot open a window: {e}"))?);
        let surface =
            self.instance.create_surface(window.clone()).map_err(|e| format!("cannot draw into the window: {e}"))?;
        let (adapter, device, queue) = pollster::block_on(open_device(&self.instance, Some(&surface)))?;
        let info = adapter.get_info();
        eprintln!("rendering on {} ({:?})", info.name, info.backend);

        let size = window.inner_size();
        let caps = surface.get_capabilities(&adapter);
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("the window surface is not supported by this adapter")?;
        // Shaders write linear light; an sRGB target applies the transfer curve.
        if let Some(srgb) = caps.formats.iter().copied().find(|f| f.has_srgb_suffix()) {
            config.format = srgb;
        }
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&device, &config);

        let renderer = Renderer::new(&device, &queue, config.format, &self.sky.data, window.scale_factor());
        if let Some(problem) = &renderer.labels_problem {
            eprintln!("warning: {problem}");
        }
        self.gpu = Some(Gpu { surface, device, queue, config, renderer });
        self.window = Some(window);
        Ok(())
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
        self.notice = Some((msg.into(), Instant::now()));
        self.last_title = long_ago();
    }

    fn click(&mut self, at: (f64, f64)) {
        let frame = self.view.sky_frame(&self.sky);
        let bodies = self.view.bodies(&self.sky, &frame);
        let radius = PICK_RADIUS * self.scale();
        let picked = pick(&self.view.scene(&self.sky, &frame, &bodies), self.size(), at, radius);
        self.view.selected = picked;
        self.last_title = long_ago();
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
        cam.set(cam.azimuth + az, cam.altitude + alt, cam.fov * 2f64.powf(zoom));
    }

    fn key(&mut self, ev: &KeyEvent) {
        let PhysicalKey::Code(code) = ev.physical_key else { return };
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
        let clock = &mut self.view.clock;
        let toggles = &mut self.view.toggles;
        match code {
            KeyCode::Space if !ev.repeat => clock.toggle_pause(),
            KeyCode::BracketRight if !ev.repeat => clock.faster(),
            KeyCode::BracketLeft if !ev.repeat => clock.slower(),
            KeyCode::KeyN if !ev.repeat => {
                clock.reset_to_now();
                self.notify("back to the present");
            }
            KeyCode::Equal => clock.step_days(1.0),
            KeyCode::Minus => clock.step_days(-1.0),
            KeyCode::KeyG if !ev.repeat => toggles.ground = !toggles.ground,
            KeyCode::KeyC if !ev.repeat => toggles.figures = !toggles.figures,
            KeyCode::KeyB if !ev.repeat => toggles.boundaries = !toggles.boundaries,
            KeyCode::KeyA if !ev.repeat => toggles.altaz_grid = !toggles.altaz_grid,
            KeyCode::KeyE if !ev.repeat => toggles.equatorial_grid = !toggles.equatorial_grid,
            KeyCode::KeyD if !ev.repeat => {
                toggles.atmosphere = !toggles.atmosphere;
                let on = toggles.atmosphere;
                self.notify(if on { "daylight on" } else { "daylight off: stars at any hour" });
            }
            KeyCode::KeyR if !ev.repeat => {
                self.view.refraction = !self.view.refraction;
                self.notify(if self.view.refraction { "refraction on" } else { "refraction off: the airless sky" });
            }
            KeyCode::Home if !ev.repeat => self.view.camera = self.home,
            KeyCode::Escape if !ev.repeat => {
                if self.view.selected.take().is_none()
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
            headless::screenshot(&self.view, &self.sky, self.size(), &path).map_err(|e| format!("{e:#}"))
        });
        match result {
            Ok(()) => self.notify(format!("saved {}", path.display())),
            Err(e) => self.notify(format!("screenshot failed: {e}")),
        }
    }

    fn redraw(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f64().min(0.1);
        self.last_frame = now;
        self.apply_held_keys(dt);

        let size = self.size();
        let frame = self.view.sky_frame(&self.sky);
        let bodies = self.view.bodies(&self.sky, &frame);
        let scale = self.scale();

        if now - self.last_title >= TITLE_INTERVAL
            && let Some(w) = &self.window
        {
            let mut title = status_line(&self.view, &self.sky, &frame, &bodies);
            if let Some((msg, at)) = &self.notice {
                if now - *at < Duration::from_secs(4) {
                    title = format!("{msg}  ·  {title}");
                } else {
                    self.notice = None;
                }
            }
            w.set_title(&title);
            self.last_title = now;
        }

        let Some(g) = &mut self.gpu else { return };
        let texture = match g.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) => t,
            wgpu::CurrentSurfaceTexture::Suboptimal(t) => {
                // Draw this one, reconfigure for the next.
                g.surface.configure(&g.device, &g.config);
                t
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                g.surface.configure(&g.device, &g.config);
                self.request_redraw();
                return;
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => return,
            wgpu::CurrentSurfaceTexture::Validation => {
                eprintln!("surface validation error; skipping frame");
                return;
            }
        };
        let list = g.renderer.prepare(&self.view.scene(&self.sky, &frame, &bodies), size, scale);
        let target = texture.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = g.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        g.renderer.render(&g.queue, &mut encoder, &target, &list);
        g.queue.submit([encoder.finish()]);
        if let Some(w) = &self.window {
            w.pre_present_notify();
        }
        g.queue.present(texture);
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
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                self.resize(size.width, size.height);
                self.request_redraw();
            }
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
                        self.view.camera.drag(dx, dy, height);
                        self.request_redraw();
                    }
                }
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => match state {
                ElementState::Pressed => self.drag = Some(Drag { start: self.cursor, moved: false }),
                ElementState::Released => {
                    if let Some(drag) = self.drag.take()
                        && !drag.moved
                    {
                        self.click(self.cursor);
                    }
                    self.request_redraw();
                }
            },
            WindowEvent::MouseWheel { delta, .. } => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y as f64,
                    MouseScrollDelta::PixelDelta(p) => p.y / 60.0,
                };
                self.view.camera.zoom(0.87f64.powf(lines));
                self.request_redraw();
            }
            WindowEvent::KeyboardInput { event, .. } => self.key(&event),
            WindowEvent::Focused(false) => {
                self.held.clear();
                self.drag = None;
            }
            WindowEvent::RedrawRequested => self.redraw(),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let animating = self.view.clock.is_fast() || !self.held.is_empty();
        if animating {
            event_loop.set_control_flow(ControlFlow::Poll);
            self.request_redraw();
            return;
        }
        // At real-time speed the sky moves well under a pixel a second, so
        // redraw only twice a second (for the clock) or on input.
        let now = Instant::now();
        if now >= self.next_idle_redraw {
            self.request_redraw();
            self.next_idle_redraw = now + IDLE_REDRAW;
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_idle_redraw));
    }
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
