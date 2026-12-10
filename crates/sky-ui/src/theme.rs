// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Alidade theme: colour tokens, the type scale and egui's style set
//! from them (DESIGN.md sections 2 and 4). Code uses the roles here, never
//! raw colours or sizes.

use crate::fonts;
use egui::{Color32, CornerRadius, FontFamily, FontId, Margin, Stroke, TextStyle, Vec2};

/// A colour from a `#RRGGBB` literal, checked when compiled.
const fn hex(s: &str) -> Color32 {
    let b = s.as_bytes();
    assert!(b.len() == 7 && b[0] == b'#', "colours are written #RRGGBB");
    const fn digit(c: u8) -> u8 {
        match c {
            b'0'..=b'9' => c - b'0',
            b'a'..=b'f' => c - b'a' + 10,
            b'A'..=b'F' => c - b'A' + 10,
            _ => panic!("not a hex digit"),
        }
    }
    Color32::from_rgb(digit(b[1]) * 16 + digit(b[2]), digit(b[3]) * 16 + digit(b[4]), digit(b[5]) * 16 + digit(b[6]))
}

/// The colour roles of section 2.1 that the interface uses.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub sky_ground: Color32,
    pub surface: Color32,
    pub surface_inset: Color32,
    pub rule: Color32,
    pub scale: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub now: Color32,
    pub select: Color32,
    pub set: Color32,
    pub go: Color32,
    pub caution: Color32,
    pub nogo: Color32,
}

/// Alidade, dark scheme: the default.
pub const ALIDADE: Palette = Palette {
    sky_ground: hex("#07090F"),
    surface: hex("#15120E"),
    surface_inset: hex("#100E0B"),
    rule: hex("#5A4C38"),
    scale: hex("#8A7350"),
    text: hex("#C2A472"),
    text_dim: hex("#977F59"),
    now: hex("#E8C27A"),
    select: hex("#CB5E42"),
    set: hex("#5E9A88"),
    go: hex("#5E9A88"),
    caution: hex("#D9A441"),
    nogo: hex("#CB5E42"),
};

/// The type scale of section 2.2, in logical pixels.
pub mod size {
    pub const XS: f32 = 11.0;
    pub const SM: f32 = 12.0;
    pub const MD: f32 = 13.0;
    pub const LG: f32 = 15.0;
    pub const XL: f32 = 18.0;
    pub const XXL: f32 = 24.0;
}

/// Chamfers, logical pixels (section 2.3).
pub const PANEL_CHAMFER: f32 = 8.0;
pub const KEY_CHAMFER: f32 = 5.0;
/// The smallest pointer target, logical pixels (section 7).
pub const MIN_TARGET: f32 = 28.0;
/// Interface changes: keys, toggles, tooltips (section 5).
pub const QUICK: f32 = 0.12;

/// Letter spacing for capitals in the `ui` role, as a fraction of the size.
pub const UI_CAPS_SPACING: f32 = 0.08;
/// Letter spacing for capitals in the `display` role.
pub const DISPLAY_CAPS_SPACING: f32 = 0.12;

/// The four type roles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Nameplates, panel titles, constellation names.
    Display,
    /// Keys, labels, scale numerals.
    Ui,
    /// Descriptions, notes, help.
    Body,
    /// Every number.
    Data,
}

impl Role {
    pub fn family(self) -> FontFamily {
        match self {
            Role::Display => FontFamily::Name(fonts::DISPLAY_FAMILY.into()),
            Role::Ui => FontFamily::Name(fonts::UI_FAMILY.into()),
            Role::Body => FontFamily::Proportional,
            Role::Data => FontFamily::Monospace,
        }
    }

    pub fn font(self, size: f32) -> FontId {
        FontId::new(size, self.family())
    }
}

/// Text styles used by name, beyond egui's own five.
pub const STYLE_LABEL: &str = "label";
pub const STYLE_SECTION: &str = "section";
pub const STYLE_GROUP: &str = "group";

/// Sets egui's fonts and style from the theme. Call once, and again when
/// the theme or reduced motion changes.
pub fn install(ctx: &egui::Context, reduced_motion: bool) {
    ctx.set_fonts(fonts::definitions());
    ctx.all_styles_mut(|style| apply(style, &ALIDADE, reduced_motion));
}

/// Writes the palette, type scale and spacing into an egui style.
pub fn apply(style: &mut egui::Style, p: &Palette, reduced_motion: bool) {
    use size::*;
    style.text_styles = [
        (TextStyle::Small, Role::Ui.font(XS)),
        (TextStyle::Body, Role::Body.font(MD)),
        (TextStyle::Button, Role::Ui.font(SM)),
        (TextStyle::Heading, Role::Display.font(LG)),
        (TextStyle::Monospace, Role::Data.font(MD)),
        (TextStyle::Name(STYLE_LABEL.into()), Role::Ui.font(SM)),
        (TextStyle::Name(STYLE_SECTION.into()), Role::Display.font(XXL)),
        (TextStyle::Name(STYLE_GROUP.into()), Role::Ui.font(XS)),
    ]
    .into();
    style.drag_value_text_style = TextStyle::Monospace;
    style.animation_time = if reduced_motion { 0.0 } else { QUICK };
    style.explanation_tooltips = false;
    style.url_in_tooltip = false;

    let s = &mut style.spacing;
    s.item_spacing = Vec2::new(8.0, 8.0);
    s.button_padding = Vec2::new(8.0, 4.0);
    s.interact_size = Vec2::new(40.0, 24.0);
    s.window_margin = Margin::same(12);
    s.menu_margin = Margin::same(8);
    s.combo_height = 320.0;
    s.tooltip_width = 280.0;
    s.text_edit_width = 160.0;
    s.icon_width = 14.0;
    s.icon_width_inner = 8.0;
    s.icon_spacing = 8.0;

    let v = &mut style.visuals;
    v.dark_mode = true;
    v.override_text_color = None;
    v.weak_text_color = Some(p.text_dim);
    v.hyperlink_color = p.set;
    v.faint_bg_color = p.surface_inset;
    v.extreme_bg_color = p.surface_inset;
    v.text_edit_bg_color = Some(p.surface_inset);
    v.warn_fg_color = p.caution;
    v.error_fg_color = p.nogo;
    v.window_corner_radius = CornerRadius::ZERO;
    v.menu_corner_radius = CornerRadius::ZERO;
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;
    v.window_fill = p.surface;
    v.window_stroke = Stroke::new(1.0, p.rule);
    v.panel_fill = p.surface;
    v.selection.bg_fill = p.rule;
    v.selection.stroke = Stroke::new(1.0, p.text);
    v.text_cursor.stroke = Stroke::new(1.5, p.now);
    v.indent_has_left_vline = false;
    v.slider_trailing_fill = false;
    v.disabled_alpha = 0.5;

    let widget = |fill: Color32, edge: Color32, text: Color32| egui::style::WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: fill,
        bg_stroke: Stroke::new(1.0, edge),
        corner_radius: CornerRadius::ZERO,
        fg_stroke: Stroke::new(1.0, text),
        expansion: 0.0,
    };
    let w = &mut v.widgets;
    w.noninteractive = widget(p.surface, p.rule, p.text);
    w.inactive = widget(p.surface_inset, p.rule, p.text);
    w.hovered = widget(p.surface_inset, p.scale, p.text);
    w.active = widget(p.surface_inset, p.select, p.now);
    w.open = widget(p.surface_inset, p.scale, p.text);
}

/// Contrast ratio of two colours, as WCAG defines it: 1 to 21.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    fn channel(c: u8) -> f32 {
        let c = f32::from(c) / 255.0;
        if c <= 0.040_45 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    }
    let luminance = |c: Color32| 0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b());
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_readable_on_every_ground() {
        // Section 7: text at least 4.5:1, essential marks at least 3:1,
        // against every surface they are drawn on.
        let p = ALIDADE;
        for (name, ground) in [("surface", p.surface), ("surface.inset", p.surface_inset), ("sky", p.sky_ground)] {
            for (role, colour) in [("text", p.text), ("text.dim", p.text_dim), ("now", p.now), ("select", p.select)] {
                let c = contrast(colour, ground);
                assert!(c >= 4.5, "{role} on {name}: {c:.2}");
            }
            for (role, colour) in [("scale", p.scale), ("set", p.set), ("caution", p.caution)] {
                let c = contrast(colour, ground);
                assert!(c >= 3.0, "{role} on {name}: {c:.2}");
            }
        }
    }

    #[test]
    fn contrast_matches_wcag() {
        assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
        assert!((contrast(Color32::WHITE, Color32::WHITE) - 1.0).abs() < 1e-6);
        assert_eq!(ALIDADE.surface, Color32::from_rgb(0x15, 0x12, 0x0E));
    }
}
