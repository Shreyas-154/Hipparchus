// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Colour tokens, the type scale, and egui's style set from them
//! (DESIGN.md sections 2 and 4). Code uses the roles here, never raw
//! colours or sizes. The palette in use is set once by `install` and read
//! with `palette()`.

use crate::fonts;
use egui::{Color32, CornerRadius, FontFamily, FontId, Margin, Stroke, TextStyle, Vec2};
use std::sync::RwLock;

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
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub name: &'static str,
    pub sky_ground: Color32,
    /// Panels and plates.
    pub surface: Color32,
    /// Fields and tracks, set into the surface.
    pub surface_inset: Color32,
    /// A row under the pointer, a lifted control.
    pub surface_hover: Color32,
    /// Borders and dividers.
    pub rule: Color32,
    /// Ticks, and the edges of controls under the pointer.
    pub scale: Color32,
    pub text: Color32,
    /// Labels, units, help.
    pub text_dim: Color32,
    /// The accent: what is on, chosen or current.
    pub now: Color32,
    /// The selected object on the sky.
    pub select: Color32,
    /// The celestial equator; values set by the user.
    pub set: Color32,
    pub go: Color32,
    pub caution: Color32,
    pub nogo: Color32,
}

/// Night: the logo's own colours. Navy-black plates, the mark's cool white
/// for text, and its Sun's gold for whatever is on or chosen.
pub const NIGHT: Palette = Palette {
    name: "night",
    sky_ground: hex("#07090F"),
    surface: hex("#0D1018"),
    surface_inset: hex("#080A10"),
    surface_hover: hex("#151A25"),
    rule: hex("#232A3A"),
    scale: hex("#5E6880"),
    text: hex("#DDE3F0"),
    text_dim: hex("#8C94A8"),
    now: hex("#E8C27A"),
    select: hex("#E8C27A"),
    set: hex("#7FA8C9"),
    go: hex("#72B39A"),
    caution: hex("#E0B055"),
    nogo: hex("#E2705B"),
};

/// Midnight, the default: deep blue plates that continue the night sky,
/// blue-white text and an ice-blue accent.
pub const MIDNIGHT: Palette = Palette {
    name: "midnight",
    sky_ground: hex("#07090F"),
    surface: hex("#0F1524"),
    surface_inset: hex("#0A0F1B"),
    surface_hover: hex("#172036"),
    rule: hex("#26314A"),
    scale: hex("#62739A"),
    text: hex("#E1E8F5"),
    text_dim: hex("#8E9BB5"),
    now: hex("#86B6FF"),
    select: hex("#86B6FF"),
    set: hex("#8FD3C5"),
    go: hex("#6FC2A0"),
    caution: hex("#E8B85C"),
    nogo: hex("#EE7A66"),
};

/// Aurora: blue-black plates with a teal accent.
pub const AURORA: Palette = Palette {
    name: "aurora",
    sky_ground: hex("#07090F"),
    surface: hex("#0B1016"),
    surface_inset: hex("#070A0F"),
    surface_hover: hex("#131B24"),
    rule: hex("#1F2A36"),
    scale: hex("#557083"),
    text: hex("#D8E6EC"),
    text_dim: hex("#87A0AB"),
    now: hex("#5FD3BE"),
    select: hex("#5FD3BE"),
    set: hex("#8DB8E8"),
    go: hex("#74C69D"),
    caution: hex("#E6B566"),
    nogo: hex("#EE7A66"),
};

/// Graphite: neutral grey plates, warm white text, a brass accent.
pub const GRAPHITE: Palette = Palette {
    name: "graphite",
    sky_ground: hex("#07090F"),
    surface: hex("#131315"),
    surface_inset: hex("#0C0C0E"),
    surface_hover: hex("#1B1B1E"),
    rule: hex("#2B2B30"),
    scale: hex("#6A6A72"),
    text: hex("#E6E2D8"),
    text_dim: hex("#9B968B"),
    now: hex("#D9B46E"),
    select: hex("#D9B46E"),
    set: hex("#83AFA4"),
    go: hex("#7CB39A"),
    caution: hex("#DDB05A"),
    nogo: hex("#DC6E58"),
};

/// Alidade as first drawn: brass engraving on a bronze plate.
pub const ALIDADE: Palette = Palette {
    name: "alidade",
    sky_ground: hex("#07090F"),
    surface: hex("#15120E"),
    surface_inset: hex("#100E0B"),
    surface_hover: hex("#1D1914"),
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

/// Every palette; Midnight, the default, first.
pub const PALETTES: [Palette; 5] = [MIDNIGHT, NIGHT, AURORA, GRAPHITE, ALIDADE];

impl Palette {
    pub fn by_name(name: &str) -> Option<Palette> {
        PALETTES.into_iter().find(|p| p.name == name)
    }
}

static CURRENT: RwLock<Palette> = RwLock::new(MIDNIGHT);

/// The palette in use.
pub fn palette() -> Palette {
    match CURRENT.read() {
        Ok(p) => *p,
        Err(poisoned) => *poisoned.into_inner(),
    }
}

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
pub const PANEL_CHAMFER: f32 = 6.0;
pub const KEY_CHAMFER: f32 = 3.0;
/// The smallest pointer target, logical pixels (section 7).
pub const MIN_TARGET: f32 = 28.0;
/// Height of fields, switches and segmented controls.
pub const CONTROL_HEIGHT: f32 = 26.0;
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

/// Sets egui's fonts and style from `palette`, and makes it the palette in
/// use. Call once, and again when the palette or reduced motion changes.
pub fn install(ctx: &egui::Context, palette: Palette, reduced_motion: bool) {
    if let Ok(mut current) = CURRENT.write() {
        *current = palette;
    }
    ctx.set_fonts(fonts::definitions());
    ctx.all_styles_mut(|style| apply(style, &palette, reduced_motion));
}

/// Writes the palette, type scale and spacing into an egui style.
pub fn apply(style: &mut egui::Style, p: &Palette, reduced_motion: bool) {
    use size::*;
    style.text_styles = [
        (TextStyle::Small, Role::Ui.font(XS)),
        (TextStyle::Body, Role::Body.font(MD)),
        (TextStyle::Button, Role::Body.font(MD)),
        (TextStyle::Heading, Role::Display.font(LG)),
        (TextStyle::Monospace, Role::Data.font(MD)),
    ]
    .into();
    style.drag_value_text_style = TextStyle::Monospace;
    style.animation_time = if reduced_motion { 0.0 } else { QUICK };
    style.explanation_tooltips = false;
    style.url_in_tooltip = false;

    let s = &mut style.spacing;
    s.item_spacing = Vec2::new(8.0, 6.0);
    s.button_padding = Vec2::new(8.0, 4.0);
    s.interact_size = Vec2::new(40.0, CONTROL_HEIGHT);
    s.window_margin = Margin::same(10);
    s.menu_margin = Margin::same(4);
    s.combo_height = 320.0;
    s.tooltip_width = 260.0;
    s.text_edit_width = 150.0;
    s.icon_width = 12.0;
    s.icon_width_inner = 6.0;
    s.icon_spacing = 6.0;

    let v = &mut style.visuals;
    v.dark_mode = true;
    v.override_text_color = None;
    v.weak_text_color = Some(p.text_dim);
    v.hyperlink_color = p.now;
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
    v.selection.bg_fill = p.now.gamma_multiply(0.28);
    v.selection.stroke = Stroke::new(1.0, p.now);
    v.text_cursor.stroke = Stroke::new(1.5, p.now);
    v.indent_has_left_vline = false;
    v.slider_trailing_fill = true;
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
    w.active = widget(p.surface_inset, p.now, p.text);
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
        // against every surface they are drawn on, in every palette.
        for p in PALETTES {
            for (name, ground) in [
                ("surface", p.surface),
                ("surface.inset", p.surface_inset),
                ("surface.hover", p.surface_hover),
                ("sky", p.sky_ground),
            ] {
                for (role, colour) in [("text", p.text), ("text.dim", p.text_dim), ("now", p.now)] {
                    let c = contrast(colour, ground);
                    assert!(c >= 4.5, "{}: {role} on {name}: {c:.2}", p.name);
                }
                for (role, colour) in [("scale", p.scale), ("set", p.set), ("caution", p.caution), ("select", p.select)]
                {
                    let c = contrast(colour, ground);
                    assert!(c >= 3.0, "{}: {role} on {name}: {c:.2}", p.name);
                }
            }
        }
    }

    #[test]
    fn palettes_are_found_by_name() {
        assert_eq!(Palette::by_name("night"), Some(NIGHT));
        assert_eq!(Palette::by_name("graphite"), Some(GRAPHITE));
        assert_eq!(Palette::by_name("pink"), None);
        assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
    }
}
