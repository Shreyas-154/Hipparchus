// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The interface over the sky: the top strip with the search box, the
//! site and object nameplates, the time bar and the settings panel, run
//! once a frame.
//! The window and the headless screenshot share it.

use sky_ui::about::AboutPanel;
use sky_ui::chrome::{self, Nameplate, STRIP_HEIGHT, Site, StripKeys};
use sky_ui::egui;
use sky_ui::keys::KeysPanel;
use sky_ui::panel::{LocationStatus, PanelContext, PlaceAnswer, SettingsPanel};
use sky_ui::search::{SearchBox, SearchRow};
use sky_ui::settings::Settings;
use sky_ui::setup::{Graphics, Setup, SetupContext};
use sky_ui::timebar::{TIME_BAR_HEIGHT, TIME_BAR_INSET, TimeAction, TimeBar, TimeBarView};
use sky_ui::timeline::{TIMELINE_HEIGHT, TimelineView};
use sky_ui::tonight::{TonightPanel, TonightView};
use std::time::{Duration, Instant};

/// The mark at its size in the top strip, logical pixels.
const MARK_SIZE: f32 = 20.0;
const MARK_PNG: &[u8] = include_bytes!("../../../assets/brand/transparent/hipparchus-mark-dark.png");
/// Hipparchus at his observatory, a 19th-century engraving (public domain),
/// for the About panel.
const ENGRAVING_PNG: &[u8] = include_bytes!("../../../assets/images/hipparchus-engraving.png");
/// How long a notice stays on screen.
const NOTICE_TIME: Duration = Duration::from_secs(4);

/// What the user asked for that the app must do.
#[derive(Debug, Default)]
pub struct Actions {
    /// Copy the current view into the starting view.
    pub use_current_view: bool,
    /// Ask Windows where the computer is.
    pub find_location: bool,
    /// Open Windows' location settings.
    pub open_location_settings: bool,
    /// The first-run setup was finished or skipped.
    pub setup_done: bool,
    /// A search result was chosen: its place in what the search returned.
    pub picked: Option<usize>,
    /// Turn the view to the selected object.
    pub centre: bool,
    /// Start or stop tracking it.
    pub track: bool,
    /// Go close to it.
    pub visit: bool,
    /// Undo the selected planet's turn by hand.
    pub real_view: bool,
    /// Start or stop the followed planet spinning.
    pub spin: bool,
    /// Let it go.
    pub deselect: bool,
    /// A row of the Tonight panel was chosen: (section, row).
    pub tonight: Option<(usize, usize)>,
    /// A time was chosen on the night timeline.
    pub scrub: Option<f64>,
    /// Something was asked of the clock on the time bar.
    pub time: Option<TimeAction>,
    /// A town or city was chosen: its place in what the place search
    /// returned.
    pub place: Option<usize>,
    /// The place search is showing, so its list will be wanted.
    pub wants_places: bool,
    /// The news card's key was followed: open its release page.
    pub news_open: bool,
    /// The news card was closed.
    pub news_close: bool,
}

/// What the interface shows this frame, besides the settings.
pub struct Shown<'a> {
    pub site: &'a Site,
    /// The selected object, if any.
    pub nameplate: Option<&'a Nameplate>,
    /// Tonight, while its panel is open and the ephemeris allows it.
    pub tonight: Option<&'a TonightView>,
    /// The night timeline, while it is on and the ephemeris allows it.
    pub timeline: Option<&'a TimelineView>,
    /// The time bar, while it is on.
    pub time: Option<&'a TimeBarView>,
    /// The frame-time readout's lines, while it is on.
    pub frame_times: Option<&'a [String]>,
    /// The kind of graphics drawing the sky, for the setup's advice.
    pub graphics: Graphics,
}

pub struct Interface {
    pub ctx: egui::Context,
    pub panel: SettingsPanel,
    pub about: AboutPanel,
    /// The card of every shortcut.
    pub keys: KeysPanel,
    pub tonight: TonightPanel,
    pub search: SearchBox,
    /// The time bar, and whether its calendar is open.
    pub time: TimeBar,
    /// Values from the settings files that could not be used as written.
    pub problems: Vec<String>,
    /// Why the last save failed, if it did.
    pub save_error: Option<String>,
    /// Where finding the computer's location has got to.
    pub location: LocationStatus,
    /// The first-run setup.
    pub setup: Setup,
    /// News from the update check, until closed.
    pub news: Option<chrome::News>,
    /// This copy offers the update check: a Windows build not installed
    /// from the Microsoft Store, which delivers its own updates.
    pub updates_offered: bool,
    folder: String,
    system_zone: Option<String>,
    mark: Option<(egui::TextureHandle, f32)>,
    /// The engraving for the About panel, made when it first opens.
    engraving: Option<Option<egui::TextureHandle>>,
    notice: Option<(String, Instant)>,
    /// The colours and reduced-motion setting the theme was last
    /// installed with.
    installed: Option<(sky_ui::settings::Colours, bool)>,
    zoom: f32,
}

impl Interface {
    pub fn new(folder: &std::path::Path, problems: Vec<String>) -> Self {
        let ctx = egui::Context::default();
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        Self {
            ctx,
            panel: SettingsPanel::default(),
            about: AboutPanel::default(),
            keys: KeysPanel::default(),
            tonight: TonightPanel::default(),
            search: SearchBox::default(),
            time: TimeBar::default(),
            problems,
            save_error: None,
            location: if crate::location::SUPPORTED { LocationStatus::Idle } else { LocationStatus::Unsupported },
            setup: Setup::default(),
            news: None,
            updates_offered: sky_net::updates::SUPPORTED && !crate::updates::from_store(),
            folder: folder.display().to_string(),
            system_zone: sky_ui::format::Zone::from_setting(sky_ui::settings::SYSTEM_ZONE).name().map(str::to_string),
            mark: None,
            engraving: None,
            notice: None,
            installed: None,
            zoom: 1.0,
        }
    }

    /// The time zone this computer is set to, if it has a name.
    pub fn system_zone(&self) -> Option<&str> {
        self.system_zone.as_deref()
    }

    /// A short message near the bottom of the window, for a few seconds.
    pub fn notify(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), Instant::now()));
    }

    /// True while the user is typing into a field, when the sky's keys
    /// must leave the keyboard alone.
    pub fn typing(&self) -> bool {
        self.ctx.memory(|m| m.focused()).is_some_and(|id| egui::text_edit::TextEditState::load(&self.ctx, id).is_some())
    }

    /// True if the pointer is over the interface rather than the sky.
    pub fn pointer_over(&self) -> bool {
        self.ctx.is_pointer_over_egui() || self.ctx.egui_is_using_pointer()
    }

    /// Runs one frame of the interface. Edits go straight into `settings`;
    /// `find` answers the search box and `find_place` the place search as
    /// the user types.
    pub fn run(
        &mut self,
        input: egui::RawInput,
        settings: &mut Settings,
        shown: &Shown,
        find: &mut dyn FnMut(&str) -> Vec<SearchRow>,
        find_place: &mut dyn FnMut(&str) -> PlaceAnswer,
    ) -> (egui::FullOutput, Actions) {
        let wanted = (settings.interface.colours, settings.interface.reduced_motion);
        if self.installed != Some(wanted) {
            let palette = sky_ui::theme::Palette::by_name(wanted.0.key()).unwrap_or(sky_ui::theme::MIDNIGHT);
            sky_ui::theme::install(&self.ctx, palette, wanted.1);
            self.installed = Some(wanted);
        }
        let zoom = settings.interface.scale.factor().unwrap_or(1.0);
        if zoom != self.zoom {
            self.ctx.set_zoom_factor(zoom);
            self.zoom = zoom;
        }
        if self.notice.as_ref().is_some_and(|(_, at)| at.elapsed() >= NOTICE_TIME) {
            self.notice = None;
        }

        let mut actions = Actions::default();
        let ctx = self.ctx.clone();
        let output = ctx.run_ui(input, |ui| {
            let mark = self.mark(ui.ctx());
            let red = settings.interface.red;
            let keys = StripKeys {
                tonight: self.tonight.open,
                red,
                about: self.about.open,
                keys: self.keys.open,
                settings: self.panel.open,
            };
            let strip = chrome::top_strip(ui, mark.as_ref(), keys, &mut self.search, find);
            if strip.toggle_red {
                settings.interface.red = !red;
            }
            // About and the settings share the right dock: one at a time.
            if strip.toggle_about {
                self.about.open = !self.about.open;
                self.panel.open &= !self.about.open;
            }
            if strip.toggle_keys {
                self.keys.open = !self.keys.open;
            }
            if strip.toggle_settings {
                self.panel.open = !self.panel.open;
            }
            if self.panel.open {
                self.about.open = false;
            }
            if strip.toggle_tonight {
                self.tonight.open = !self.tonight.open;
            }
            actions.picked = strip.picked;
            actions.tonight = self.tonight.show(ui, shown.tonight);
            let cx = PanelContext {
                problems: &self.problems,
                folder: &self.folder,
                save_error: self.save_error.as_deref(),
                system_zone: self.system_zone.as_deref(),
                location: &self.location,
                hidden: if self.updates_offered { &[] } else { &["interface.updates"] },
            };
            let panel = self.panel.show(ui, settings, &cx, find_place);
            // The setup again, from the panel: it takes the panel's place.
            if panel.run_setup {
                self.panel.open = false;
                self.setup.start(0);
            }
            if self.about.open {
                let engraving = self.engraving(ui.ctx());
                self.about.show(ui, engraving.as_ref());
            }
            actions.use_current_view = panel.use_current_view;
            actions.find_location = panel.find_location;
            actions.open_location_settings = panel.open_location_settings;
            actions.place = panel.place;
            actions.wants_places = panel.wants_places;
            if let Some(lines) = shown.frame_times {
                chrome::frame_times(ui, STRIP_HEIGHT, lines);
            }
            if chrome::site_nameplate(ui, STRIP_HEIGHT, shown.site) {
                self.panel.search_places();
            }
            // The time bar takes the foot of the sky; the rest stands on it.
            let mut lift = 0.0;
            if let Some(time) = shown.time {
                actions.time = self.time.show(ui, time);
                lift = TIME_BAR_HEIGHT + TIME_BAR_INSET;
            } else {
                self.time.open = false;
            }
            if let Some(timeline) = shown.timeline {
                let gap = if shown.nameplate.is_some() { chrome::NAMEPLATE_WIDTH + 12.0 } else { 0.0 };
                actions.scrub = sky_ui::timeline::night_timeline(ui, timeline, gap, lift);
            }
            if let Some(plate) = shown.nameplate {
                let response = chrome::object_nameplate(ui, plate, lift);
                actions.centre = response.centre;
                actions.track = response.track;
                actions.visit = response.visit;
                actions.real_view = response.real_view;
                actions.spin = response.spin;
                actions.deselect = response.close;
            }
            if let Some(news) = self.news.as_ref().filter(|_| !self.setup.open) {
                let response = chrome::news_card(ui, news, STRIP_HEIGHT);
                actions.news_open = response.open;
                actions.news_close = response.close;
            }
            if let Some((text, _)) = &self.notice {
                let lift = lift + if shown.timeline.is_some() { TIMELINE_HEIGHT + 12.0 } else { 0.0 };
                chrome::notice(ui, text, lift);
            }
            // Every shortcut, over the sky; the setup comes before it.
            if !self.setup.open {
                self.keys.show(ui);
            }
            // The first-run setup, over everything.
            if self.setup.open {
                let cx =
                    SetupContext { location: &self.location, graphics: shown.graphics, updates: self.updates_offered };
                let asked = self.setup.show(ui, settings, &cx, find_place);
                actions.find_location |= asked.find_location;
                actions.open_location_settings |= asked.open_location_settings;
                actions.place = actions.place.or(asked.place);
                actions.wants_places |= asked.wants_places;
                actions.setup_done = asked.done;
            }
        });
        (output, actions)
    }

    /// The engraving as a texture, made once: white, with its light in the
    /// alpha, so the panel can draw it in the theme's text colour.
    fn engraving(&mut self, ctx: &egui::Context) -> Option<egui::TextureHandle> {
        self.engraving
            .get_or_insert_with(|| {
                engraving_image().map(|image| ctx.load_texture("engraving", image, egui::TextureOptions::LINEAR))
            })
            .clone()
    }

    /// The mark as a texture, made at the pixel size it is shown at so it
    /// stays sharp; remade when the scale changes.
    fn mark(&mut self, ctx: &egui::Context) -> Option<egui::TextureHandle> {
        let px = (MARK_SIZE * ctx.pixels_per_point()).round().max(1.0);
        if self.mark.as_ref().is_none_or(|(_, made)| *made != px) {
            self.mark = mark_image(px as usize)
                .map(|image| (ctx.load_texture("mark", image, egui::TextureOptions::LINEAR), px));
        }
        self.mark.as_ref().map(|(texture, _)| texture.clone())
    }
}

/// The engraving, decoded: each pixel white, as opaque as the original is
/// light, so its night sky stays dark on the panel and only the lit parts
/// show (alpha premultiplied, as egui wants).
fn engraving_image() -> Option<egui::ColorImage> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(ENGRAVING_PNG));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let channels = match info.color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => return None,
    };
    let (w, h) = (info.width as usize, info.height as usize);
    let pixels = buf
        .chunks_exact(channels)
        .take(w * h)
        .map(|px| {
            let grey = if channels >= 3 {
                (u16::from(px[0]) * 3 + u16::from(px[1]) * 6 + u16::from(px[2])) / 10
            } else {
                u16::from(px[0])
            };
            let light = grey.min(255) as u8;
            egui::Color32::from_rgba_premultiplied(light, light, light, light)
        })
        .collect::<Vec<_>>();
    (pixels.len() == w * h).then(|| egui::ColorImage::new([w, h], pixels))
}

/// The mark, decoded and scaled down to `size` pixels square by averaging
/// (the source is 720 pixels), with its alpha premultiplied as egui wants.
fn mark_image(size: usize) -> Option<egui::ColorImage> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(MARK_PNG));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width as usize, info.height as usize);
    let channels = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Grayscale => 1,
        png::ColorType::Indexed => return None,
    };
    let pixel = |x: usize, y: usize| -> [f32; 4] {
        let i = (y * w + x) * channels;
        let get = |k: usize| f32::from(buf[i + k]) / 255.0;
        match channels {
            4 => [get(0), get(1), get(2), get(3)],
            3 => [get(0), get(1), get(2), 1.0],
            2 => [get(0), get(0), get(0), get(1)],
            _ => [get(0), get(0), get(0), 1.0],
        }
    };
    let size = size.min(w).min(h).max(1);
    let mut out = Vec::with_capacity(size * size);
    for oy in 0..size {
        for ox in 0..size {
            let (x0, x1) = (ox * w / size, ((ox + 1) * w / size).max(ox * w / size + 1));
            let (y0, y1) = (oy * h / size, ((oy + 1) * h / size).max(oy * h / size + 1));
            // Premultiply before averaging, so transparent edges do not darken.
            let mut sum = [0.0f32; 4];
            for y in y0..y1 {
                for x in x0..x1 {
                    let [r, g, b, a] = pixel(x, y);
                    sum[0] += r * a;
                    sum[1] += g * a;
                    sum[2] += b * a;
                    sum[3] += a;
                }
            }
            let n = ((x1 - x0) * (y1 - y0)) as f32;
            let byte = |v: f32| (v / n * 255.0).round().clamp(0.0, 255.0) as u8;
            out.push(egui::Color32::from_rgba_premultiplied(byte(sum[0]), byte(sum[1]), byte(sum[2]), byte(sum[3])));
        }
    }
    Some(egui::ColorImage::new([size, size], out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_decodes_and_scales() {
        let image = mark_image(40).expect("the mark decodes");
        assert_eq!(image.resolution(), [40, 40]);
        // Some of it is drawn, some of it is clear.
        assert!(image.pixels().iter().any(|p| p.a() > 200));
        assert!(image.pixels().iter().any(|p| p.a() == 0));
    }
}
