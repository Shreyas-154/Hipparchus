// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The first-run setup (DESIGN.md section 4.2c): a card over the dimmed sky
//! the first time Hipparchus starts, in four steps. You: a welcome and
//! the user's name. Place: finding the computer's location, or a town or
//! city by name. Experience: how much the app explains. Stars: the star
//! pack wanted, with the one that suits the user's experience and graphics
//! recommended, and whether to be told when updates are out (off unless
//! the user ticks it). Every answer goes straight into the settings, and
//! can be changed there later; the setup can be skipped at any step.

use crate::panel::{LocationStatus, PlaceAnswer, PlaceSearch, location_finder};
use crate::settings::{Experience, Settings, StarPack};
use crate::theme::{PANEL_CHAMFER, Role, palette, size};
use crate::widgets::{self, tint};
use egui::{Align2, Color32, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};

/// The card's width, logical pixels.
const WIDTH: f32 = 500.0;
/// The steps, as the progress row names them.
pub const STEPS: [&str; 4] = ["You", "Place", "Experience", "Stars"];

/// The kind of graphics drawing the sky, for the star pack recommended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Graphics {
    /// A graphics card.
    Card,
    /// Graphics built into the processor.
    BuiltIn,
    /// Drawing in software, with no graphics driver.
    Software,
    #[default]
    Unknown,
}

/// The star pack that suits an experience level on these graphics: more
/// stars for more experience, but no more than the graphics draw easily.
pub fn recommended(experience: Experience, graphics: Graphics) -> StarPack {
    let wanted = match experience {
        Experience::Beginner => StarPack::Base,
        Experience::Observer => StarPack::Extended,
        Experience::Expert => StarPack::Deep,
    };
    let most = match graphics {
        Graphics::Card | Graphics::Unknown => StarPack::Deep,
        Graphics::BuiltIn => StarPack::Extended,
        Graphics::Software => StarPack::Base,
    };
    let rank = |pack: StarPack| match pack {
        StarPack::Base => 0,
        StarPack::Extended => 1,
        StarPack::Deep => 2,
    };
    if rank(wanted) <= rank(most) { wanted } else { most }
}

/// What the setup needs to know from the app.
pub struct SetupContext<'a> {
    /// Where finding the computer's location has got to.
    pub location: &'a LocationStatus,
    pub graphics: Graphics,
    /// This build can check for updates.
    pub updates: bool,
}

/// What the user asked for that the setup cannot do itself.
#[derive(Debug, Default)]
pub struct SetupResponse {
    /// Ask Windows where the computer is.
    pub find_location: bool,
    /// Open Windows' location settings.
    pub open_location_settings: bool,
    /// Move to this town or city: its place in the place search's answer.
    pub place: Option<usize>,
    /// The place search is showing, so its list will be wanted.
    pub wants_places: bool,
    /// Finished or skipped: the setup is over.
    pub done: bool,
}

/// The setup's state between frames.
#[derive(Default)]
pub struct Setup {
    pub open: bool,
    /// The step showing, 0 to 3.
    pub step: usize,
    places: PlaceSearch,
    /// The user has chosen a star pack, so it is not changed to the one
    /// recommended.
    pack_chosen: bool,
}

/// Experience levels: what each is called here, and what it changes.
const LEVELS: [(Experience, &str, &str); 3] = [
    (
        Experience::Beginner,
        "New to the night sky",
        "Plain words, help beside every setting, and names for the brightest stars only.",
    ),
    (
        Experience::Observer,
        "I find my way around",
        "Sky coordinates for whatever you select, and names for more stars.",
    ),
    (
        Experience::Expert,
        "I know the sky well",
        "Every detail: coordinates of date and J2000, surface brightness, and the most star names.",
    ),
];

/// Star packs: what each holds, and its size.
const PACKS: [(StarPack, &str, &str, &str); 3] = [
    (
        StarPack::Base,
        "Base",
        "The stars that come with Hipparchus: 118,000 now, every star the eye can see.",
        "Included",
    ),
    (
        StarPack::Extended,
        "Extended",
        "About 30 million stars, to magnitude 15: what binoculars and small telescopes show.",
        "About 600 MB",
    ),
    (
        StarPack::Deep,
        "Deep",
        "About 300 million stars, to magnitude 18: what large telescopes and cameras show.",
        "About 6 GB",
    ),
];

impl Setup {
    pub fn id() -> egui::Id {
        egui::Id::unique("first-run setup")
    }

    /// Opens it at `step` (0 to 3).
    pub fn start(&mut self, step: usize) {
        self.open = true;
        self.step = step.min(STEPS.len() - 1);
    }

    /// Draws the setup over everything while it is open. Answers go
    /// straight into `settings`; `find_place` answers the place search.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        settings: &mut Settings,
        cx: &SetupContext,
        find_place: &mut dyn FnMut(&str) -> PlaceAnswer,
    ) -> SetupResponse {
        let mut out = SetupResponse::default();
        if !self.open {
            return out;
        }
        let p = palette();
        let screen = ui.ctx().content_rect();
        egui::Area::new(Self::id()).fixed_pos(screen.min).order(egui::Order::Foreground).fade_in(false).show(
            ui.ctx(),
            |ui| {
                // The sky dims behind the card and takes no clicks.
                let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click_and_drag());
                ui.painter().rect_filled(rect, 0.0, Color32::from_black_alpha(150));
                let top = (screen.center().y - 270.0).max(screen.top() + 24.0);
                let room =
                    Rect::from_min_size(pos2(screen.center().x - WIDTH / 2.0, top), vec2(WIDTH, screen.height()));
                ui.scope_builder(egui::UiBuilder::new().max_rect(room), |ui| {
                    let behind = ui.painter().add(egui::Shape::Noop);
                    let inner = egui::Frame::new()
                        .inner_margin(egui::Margin { left: 28, right: 28, top: 20, bottom: 20 })
                        .show(ui, |ui| {
                            ui.set_width(WIDTH - 56.0);
                            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                            progress(ui, self.step);
                            ui.add_space(6.0);
                            match self.step {
                                0 => self.you(ui, settings),
                                1 => self.place(ui, settings, cx, find_place, &mut out),
                                2 => level(ui, settings),
                                _ => self.stars(ui, settings, cx),
                            }
                            ui.add_space(10.0);
                            self.footer(ui, &mut out);
                        });
                    ui.painter().set(behind, widgets::plate(inner.response.rect, PANEL_CHAMFER, p.surface, p.rule));
                });
            },
        );
        if out.done {
            self.open = false;
        }
        out
    }

    fn you(&mut self, ui: &mut Ui, settings: &mut Settings) {
        let p = palette();
        title(ui, "Welcome to Hipparchus");
        text(
            ui,
            "The sky as it really is, from wherever you stand. Four short questions set it up for you; \
             every answer can be changed later in Settings.",
        );
        ui.add_space(4.0);
        ui.label(RichText::new("Your name").font(Role::Ui.font(size::SM)).color(p.text_dim));
        ui.add(
            egui::TextEdit::singleline(&mut settings.profile.you.name)
                .hint_text("Optional")
                .char_limit(60)
                .desired_width(f32::INFINITY)
                .font(Role::Body.font(size::MD))
                .margin(egui::Margin::symmetric(8, 5)),
        );
        small(ui, "Kept on this computer only, like everything Hipparchus knows about you.");
    }

    fn place(
        &mut self,
        ui: &mut Ui,
        settings: &mut Settings,
        cx: &SetupContext,
        find_place: &mut dyn FnMut(&str) -> PlaceAnswer,
        out: &mut SetupResponse,
    ) {
        let p = palette();
        title(ui, "Where do you watch the sky from?");
        text(ui, "The sky, its times, and what is up tonight are worked out for this place.");
        let asked = location_finder(ui, cx.location, 0.0);
        out.find_location |= asked.find;
        out.open_location_settings |= asked.open_settings;
        ui.label(RichText::new("Or search for your town or city").font(Role::Ui.font(size::SM)).color(p.text_dim));
        out.wants_places = true;
        out.place = self.places.show(ui, 0.0, find_place);
        let home = &settings.profile.home;
        let f = &settings.profile.formats;
        let name = if home.name.trim().is_empty() { "an unnamed place" } else { home.name.as_str() };
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Showing the sky from").font(Role::Body.font(size::SM)).color(p.text_dim));
            ui.label(RichText::new(name).font(Role::Body.font(size::SM)).color(p.text));
            ui.label(
                RichText::new(format!("{}  {}", f.latitude(home.latitude), f.longitude(home.longitude)))
                    .font(Role::Data.font(size::XS))
                    .color(p.text_dim),
            );
        });
    }

    fn stars(&mut self, ui: &mut Ui, settings: &mut Settings, cx: &SetupContext) {
        let best = recommended(settings.profile.you.experience, cx.graphics);
        if !self.pack_chosen {
            settings.interface.star_pack = best;
        }
        title(ui, "How many stars?");
        for (pack, name, detail, weight) in PACKS {
            let tag = if pack == best { format!("{weight} \u{b7} recommended for you") } else { weight.to_string() };
            if option(ui, settings.interface.star_pack == pack, name, detail, Some(&tag)) {
                settings.interface.star_pack = pack;
                self.pack_chosen = true;
            }
        }
        small(ui, "Hipparchus comes with Base. Extended and Deep arrive in a later update.");
        if cx.updates {
            ui.add_space(6.0);
            let detail = "Once a day, Hipparchus asks github.com which version is newest and which star packs \
                          are ready, and tells you about anything new, such as the pack chosen above. It sends \
                          only the version you have, and downloads nothing by itself.";
            if option(ui, settings.interface.updates, "Tell me when updates are out", detail, None) {
                settings.interface.updates = !settings.interface.updates;
            }
        }
    }

    fn footer(&mut self, ui: &mut Ui, out: &mut SetupResponse) {
        let last = self.step + 1 == STEPS.len();
        ui.horizontal(|ui| {
            if widgets::text_button(ui, "Skip setup").on_hover_text("Start with what is set now").clicked() {
                out.done = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::key(ui, if last { "Start" } else { "Next" }, true).clicked() {
                    if last {
                        out.done = true;
                    } else {
                        self.step += 1;
                    }
                }
                if self.step > 0 && widgets::key(ui, "Back", false).clicked() {
                    self.step -= 1;
                }
            });
        });
    }
}

fn level(ui: &mut Ui, settings: &mut Settings) {
    title(ui, "How well do you know the sky?");
    text(ui, "This sets how much Hipparchus explains, and how much detail it shows.");
    for (experience, name, detail) in LEVELS {
        if option(ui, settings.profile.you.experience == experience, name, detail, None) {
            settings.profile.you.experience = experience;
        }
    }
}

/// The steps in a row, the one showing lit with a bar under it, those
/// done in full text, those to come dim.
fn progress(ui: &mut Ui, step: usize) {
    let p = palette();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    let cell = rect.width() / STEPS.len() as f32;
    for (i, name) in STEPS.iter().enumerate() {
        let x = rect.left() + i as f32 * cell;
        let colour = match i.cmp(&step) {
            std::cmp::Ordering::Less => p.text,
            std::cmp::Ordering::Equal => p.now,
            std::cmp::Ordering::Greater => p.text_dim,
        };
        let job = widgets::caps(name, size::XS, colour);
        let galley = ui.painter().layout_job(job);
        ui.painter().galley(pos2(x + 2.0, rect.top() + 2.0), galley, colour);
        let bar = Rect::from_min_max(pos2(x + 2.0, rect.bottom() - 3.0), pos2(x + cell - 6.0, rect.bottom() - 1.0));
        let fill = if i <= step { colour } else { p.rule };
        ui.painter().rect_filled(bar, 0.0, fill);
    }
}

fn title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(Role::Display.font(size::XL)).color(palette().text));
}

fn text(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).font(Role::Body.font(size::MD)).color(palette().text)).wrap());
}

fn small(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).font(Role::Body.font(size::SM)).color(palette().text_dim)).wrap());
}

/// One choice of several: a row with a square marker, filled when chosen,
/// its name, a line on what it means, and a tag at the right. True when
/// clicked.
fn option(ui: &mut Ui, chosen: bool, name: &str, detail: &str, tag: Option<&str>) -> bool {
    let p = palette();
    let width = ui.available_width();
    let indent = 34.0;
    let name_galley = ui.painter().layout_no_wrap(name.to_string(), Role::Body.font(size::MD), p.text);
    let detail_galley =
        ui.painter().layout(detail.to_string(), Role::Body.font(size::SM), p.text_dim, width - indent - 12.0);
    let height = 10.0 + name_galley.size().y + 3.0 + detail_galley.size().y + 10.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let (fill, edge) = if chosen {
            (tint(p.surface, p.now, 0.10), p.now)
        } else if hovered {
            (p.surface_hover, p.scale)
        } else {
            (p.surface_inset, p.rule)
        };
        let painter = ui.painter();
        painter.rect(rect, 0.0, fill, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
        let top = rect.top() + 10.0;
        let square =
            Rect::from_center_size(pos2(rect.left() + 17.0, top + name_galley.size().y / 2.0), vec2(10.0, 10.0));
        painter.rect_stroke(
            square,
            0.0,
            Stroke::new(1.0, if chosen { p.now } else { p.text_dim }),
            egui::StrokeKind::Inside,
        );
        if chosen {
            painter.rect_filled(square.shrink(2.0), 0.0, p.now);
        }
        painter.galley(pos2(rect.left() + indent, top), name_galley.clone(), p.text);
        if let Some(tag) = tag {
            let colour = if tag.contains("recommended") { p.now } else { p.text_dim };
            painter.text(pos2(rect.right() - 10.0, top), Align2::RIGHT_TOP, tag, Role::Ui.font(size::SM), colour);
        }
        painter.galley(pos2(rect.left() + indent, top + name_galley.size().y + 3.0), detail_galley, p.text_dim);
    }
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pack_recommended_suits_experience_and_graphics() {
        use Experience::{Beginner, Expert, Observer};
        assert_eq!(recommended(Beginner, Graphics::Card), StarPack::Base);
        assert_eq!(recommended(Observer, Graphics::Card), StarPack::Extended);
        assert_eq!(recommended(Expert, Graphics::Card), StarPack::Deep);
        assert_eq!(recommended(Expert, Graphics::Unknown), StarPack::Deep);
        assert_eq!(recommended(Expert, Graphics::BuiltIn), StarPack::Extended);
        assert_eq!(recommended(Observer, Graphics::BuiltIn), StarPack::Extended);
        assert_eq!(recommended(Expert, Graphics::Software), StarPack::Base);
        assert_eq!(recommended(Beginner, Graphics::Software), StarPack::Base);
    }

    /// Every step draws in every theme, in a small window too, and the star
    /// step chooses the pack recommended until the user picks one.
    #[test]
    fn every_step_draws() {
        let location = LocationStatus::Idle;
        let cx = SetupContext { location: &location, graphics: Graphics::BuiltIn, updates: true };
        for palette in crate::theme::PALETTES {
            for (step, size) in
                (0..STEPS.len()).zip([(1280.0, 800.0), (1024.0, 640.0), (1600.0, 1000.0), (1024.0, 640.0)])
            {
                let ctx = egui::Context::default();
                crate::theme::install(&ctx, palette, true);
                let mut settings = Settings::default();
                settings.profile.you.experience = Experience::Expert;
                let mut setup = Setup::default();
                setup.start(step);
                for _ in 0..2 {
                    let input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(size.0, size.1))),
                        ..Default::default()
                    };
                    let mut output = ctx.run_ui(input, |ui| {
                        let out = setup.show(ui, &mut settings, &cx, &mut |_| PlaceAnswer::Reading);
                        assert!(!out.done && out.place.is_none() && !out.find_location);
                    });
                    output.textures_delta.clear();
                }
                assert!(setup.open);
                let rect = ctx.memory(|m| m.area_rect(Setup::id())).expect("drawn");
                assert!(rect.width() >= size.0 - 1.0, "it covers the window");
                assert!(!settings.interface.updates, "updates stay off unless ticked");
                if step == 3 {
                    assert_eq!(settings.interface.star_pack, StarPack::Extended, "recommended for built-in graphics");
                } else {
                    assert_eq!(settings.interface.star_pack, StarPack::Base, "untouched before the star step");
                }
            }
        }
    }
}
