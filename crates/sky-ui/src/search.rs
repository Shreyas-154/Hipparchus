// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The search box in the top strip (DESIGN.md section 3): type a name,
//! choose from what it could mean, and the sky turns to it. The `/` key
//! puts the cursor in it; the arrow keys move through the list, Enter
//! goes, Esc clears.

use crate::theme::{PANEL_CHAMFER, Role, palette, size};
use crate::widgets::{self, Icon};
use egui::text::{LayoutJob, TextWrapping};
use egui::{Align2, Color32, FontId, Galley, Id, Key, Modifiers, Rect, Sense, Ui, pos2, vec2};
use std::sync::Arc;

/// Width of the box in the top strip, logical pixels.
pub const SEARCH_WIDTH: f32 = 320.0;
/// Width of the list under it.
const LIST_WIDTH: f32 = 400.0;
const ROW_HEIGHT: f32 = 44.0;
const LIST_MARGIN: f32 = 6.0;

/// One thing a search found, as the list shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SearchRow {
    /// "Betelgeuse"
    pub title: String,
    /// "α Ori · star in Orion · magnitude 0.4"
    pub detail: String,
    /// Where it is now: "34° up", "below the horizon".
    pub place: String,
    /// Above the horizon now.
    pub up: bool,
}

/// The search box and the list under it.
#[derive(Debug, Default)]
pub struct SearchBox {
    pub query: String,
    rows: Vec<SearchRow>,
    /// The query `rows` answer.
    answered: Option<String>,
    highlighted: usize,
    /// The list is showing (while the query is not empty).
    open: bool,
    focus_wanted: bool,
    /// Where the list was drawn last frame, to tell a click in it from a
    /// click elsewhere.
    list_rect: Option<Rect>,
}

impl SearchBox {
    fn id() -> Id {
        Id::unique("sky search")
    }

    /// Puts the cursor in the box on the next frame, as the `/` key does.
    pub fn focus(&mut self) {
        self.focus_wanted = true;
        self.open = true;
    }

    /// Starts with `text` in the box and its list showing.
    pub fn prefill(&mut self, text: &str) {
        self.query = text.to_string();
        self.open = true;
    }

    /// True while the list is showing.
    pub fn listing(&self) -> bool {
        self.open && !self.query.trim().is_empty()
    }

    fn clear(&mut self) {
        self.query.clear();
        self.open = false;
        self.list_rect = None;
    }

    /// Draws the box filling `rect` and, while a query is typed, the list
    /// under it. `find` is asked for the rows each time the query changes.
    /// Returns the row the user chose, by its place in `find`'s answer.
    pub fn show(&mut self, ui: &mut Ui, rect: Rect, find: &mut dyn FnMut(&str) -> Vec<SearchRow>) -> Option<usize> {
        let p = palette();
        let id = Self::id();
        let focusing = std::mem::take(&mut self.focus_wanted);
        if focusing {
            ui.memory_mut(|m| m.request_focus(id));
        }
        // The arrow keys move through the list, taken before the box sees
        // them.
        if ui.memory(|m| m.has_focus(id)) && self.listing() {
            let (down, up) = ui.input_mut(|i| {
                (i.consume_key(Modifiers::NONE, Key::ArrowDown), i.consume_key(Modifiers::NONE, Key::ArrowUp))
            });
            if down {
                self.highlighted = (self.highlighted + 1).min(self.rows.len().saturating_sub(1));
            }
            if up {
                self.highlighted = self.highlighted.saturating_sub(1);
            }
        }

        let field = ui.put(
            rect,
            egui::TextEdit::singleline(&mut self.query)
                .id(id)
                .hint_text("Search the sky")
                .font(Role::Body.font(size::MD))
                .margin(egui::Margin { left: 28, right: 30, top: 4, bottom: 4 })
                .desired_width(rect.width()),
        );
        if focusing {
            // The / that opened the box is not part of the name.
            self.query.retain(|c| c != '/');
        }
        widgets::paint_icon(ui, pos2(rect.left() + 15.0, rect.center().y), Icon::Search, p.text_dim);
        let end = Rect::from_center_size(pos2(rect.right() - 15.0, rect.center().y), vec2(22.0, 20.0));
        if self.query.is_empty() {
            // The key that opens the box, as a hint.
            if !field.has_focus() {
                ui.painter().add(widgets::plate(end.shrink2(vec2(3.0, 2.0)), 2.0, p.surface, p.rule));
                ui.painter().text(end.center(), Align2::CENTER_CENTER, "/", Role::Data.font(size::SM), p.text_dim);
            }
        } else {
            let clear = ui.interact(end, id.with("clear"), Sense::click()).on_hover_text("Clear (Esc)");
            let colour = if clear.hovered() { p.text } else { p.text_dim };
            widgets::paint_icon(ui, end.center(), Icon::Close, colour);
            if clear.clicked() {
                self.clear();
                ui.memory_mut(|m| m.request_focus(id));
            }
        }
        if field.changed() || field.gained_focus() {
            self.open = true;
        }

        let mut picked = None;
        if field.lost_focus() {
            let (enter, escape) = ui.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));
            if enter && self.listing() && !self.rows.is_empty() {
                picked = Some(self.highlighted.min(self.rows.len() - 1));
            }
            if escape {
                self.clear();
            }
        }
        // A press anywhere but the box and its list closes the list.
        let outside = ui.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|at| !field.rect.contains(at) && !self.list_rect.is_some_and(|r| r.contains(at)))
        });
        if outside {
            self.open = false;
        }

        let query = self.query.trim().to_string();
        if self.answered.as_deref() != Some(query.as_str()) {
            self.rows = if query.is_empty() { Vec::new() } else { find(&query) };
            self.answered = Some(query);
            self.highlighted = 0;
        }

        if picked.is_none() && self.listing() {
            picked = self.list(ui, field.rect);
        } else {
            self.list_rect = None;
        }
        if picked.is_some() {
            self.clear();
            ui.memory_mut(|m| m.surrender_focus(id));
        }
        picked
    }

    /// The list of what the query could mean, under the box.
    fn list(&mut self, ui: &mut Ui, field: Rect) -> Option<usize> {
        let p = palette();
        let mut picked = None;
        let area = egui::Area::new(Self::id().with("list"))
            .fixed_pos(pos2(field.left(), field.bottom() + 6.0))
            .order(egui::Order::Foreground)
            .fade_in(false)
            .show(ui.ctx(), |ui| {
                let behind = ui.painter().add(egui::Shape::Noop);
                let inner = egui::Frame::new().inner_margin(LIST_MARGIN).show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    let width = LIST_WIDTH - 2.0 * LIST_MARGIN;
                    ui.set_width(width);
                    if self.rows.is_empty() {
                        let (rect, _) = ui.allocate_exact_size(vec2(width, 32.0), Sense::hover());
                        ui.painter().text(
                            pos2(rect.left() + 10.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            "Nothing in the sky by that name.",
                            Role::Body.font(size::MD),
                            p.text_dim,
                        );
                        return;
                    }
                    for (i, row) in self.rows.iter().enumerate() {
                        let (rect, response) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), Sense::click());
                        if response.hovered() && ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO) {
                            self.highlighted = i;
                        }
                        if response.clicked() {
                            picked = Some(i);
                        }
                        paint_row(ui, rect, row, i == self.highlighted);
                    }
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.add_space(10.0);
                        ui.label(
                            egui::RichText::new("↑ ↓ to choose, Enter to go, Esc to close")
                                .font(Role::Ui.font(size::XS))
                                .color(p.text_dim),
                        );
                    });
                    ui.add_space(2.0);
                });
                let rect = inner.response.rect;
                ui.painter().set(behind, widgets::plate(rect, PANEL_CHAMFER, p.surface, p.rule));
                rect
            });
        self.list_rect = Some(area.inner);
        picked
    }
}

/// One row: the name and where it is now on the first line, what it is
/// under it. The highlighted row is lifted and marked with a bar.
fn paint_row(ui: &Ui, rect: Rect, row: &SearchRow, highlighted: bool) {
    let p = palette();
    let painter = ui.painter();
    if highlighted {
        painter.rect_filled(rect, 0.0, p.surface_hover);
        painter.rect_filled(Rect::from_min_size(rect.min, vec2(2.0, rect.height())), 0.0, p.now);
    }
    let left = rect.left() + 10.0;
    let right = rect.right() - 10.0;
    let place = one_line(ui, &row.place, Role::Data.font(size::SM), if row.up { p.text } else { p.text_dim }, 140.0);
    let place_at = pos2(right - place.size().x, rect.top() + 7.0);
    let title_width = (place_at.x - left - 12.0).max(40.0);
    let title = one_line(ui, &row.title, Role::Body.font(size::MD), p.text, title_width);
    painter.galley(pos2(left, rect.top() + 5.0), title, p.text);
    painter.galley(place_at, place, p.text);
    let detail = one_line(ui, &row.detail, Role::Ui.font(size::SM), p.text_dim, right - left);
    painter.galley(pos2(left, rect.top() + 24.0), detail, p.text_dim);
}

/// Text on one line, cut short with an ellipsis if wider than `width`.
pub(crate) fn one_line(ui: &Ui, text: &str, font: FontId, colour: Color32, width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_string(), font, colour);
    job.wrap = TextWrapping { max_width: width, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    ui.painter().layout_job(job)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::CONTROL_HEIGHT;

    fn rows(query: &str) -> Vec<SearchRow> {
        ["Betelgeuse", "Bellatrix", "Bételgeuse with a much longer name than the list has room for"]
            .iter()
            .filter(|t| t.to_lowercase().starts_with(&query.to_lowercase()))
            .map(|t| SearchRow {
                title: t.to_string(),
                detail: "α Ori · star in Orion · magnitude 0.4".into(),
                place: "34° up".into(),
                up: true,
            })
            .collect()
    }

    /// Runs one frame of a strip holding the box, with `events` as input.
    fn frame(ctx: &egui::Context, search: &mut SearchBox, events: Vec<egui::Event>) -> Option<usize> {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 800.0))),
            events,
            ..Default::default()
        };
        let mut picked = None;
        let mut asked = |q: &str| rows(q);
        let mut output = ctx.run_ui(input, |ui| {
            let rect = Rect::from_center_size(pos2(640.0, 18.0), vec2(SEARCH_WIDTH, CONTROL_HEIGHT));
            picked = search.show(ui, rect, &mut asked);
        });
        output.textures_delta.clear();
        picked
    }

    fn key(key: Key) -> egui::Event {
        egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }
    }

    #[test]
    fn typing_lists_and_the_keys_choose() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx, crate::theme::MIDNIGHT, true);
        let mut search = SearchBox::default();
        frame(&ctx, &mut search, Vec::new());
        // The / key opens the box; the / itself is not kept.
        search.focus();
        frame(&ctx, &mut search, vec![egui::Event::Text("/".into())]);
        assert_eq!(search.query, "");
        frame(&ctx, &mut search, vec![egui::Event::Text("be".into())]);
        assert_eq!(search.query, "be");
        assert!(search.listing());
        assert_eq!(search.rows.len(), 2, "the long name starts with an accent");
        frame(&ctx, &mut search, vec![key(Key::ArrowDown)]);
        frame(&ctx, &mut search, vec![key(Key::ArrowDown)]);
        assert_eq!(search.highlighted, 1, "the last row is as far as it goes");
        assert_eq!(frame(&ctx, &mut search, vec![key(Key::Enter)]), Some(1));
        assert!(search.query.is_empty() && !search.listing(), "choosing clears the box");

        // Esc clears without choosing.
        search.focus();
        frame(&ctx, &mut search, Vec::new());
        frame(&ctx, &mut search, vec![egui::Event::Text("bet".into())]);
        assert!(search.listing());
        assert_eq!(frame(&ctx, &mut search, vec![key(Key::Escape)]), None);
        assert!(search.query.is_empty() && !search.listing());
    }

    #[test]
    fn nothing_found_and_long_names_draw() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx, crate::theme::NIGHT, true);
        let mut search = SearchBox::default();
        for text in ["zzz", "Bé", "B"] {
            search.prefill(text);
            for _ in 0..2 {
                assert_eq!(frame(&ctx, &mut search, Vec::new()), None);
            }
            assert!(search.listing());
        }
    }
}
