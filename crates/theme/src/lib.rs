//! The Sedge look for Rust apps: the shared theme list, fonts, and egui styling.
//!
//! `assets/themes.json` is a copy of `sedge-design/themes.json`, the one list every
//! Sedge app uses. Change it there and copy it over.

pub mod icons;
/// The shared theme (copied from sedge-design/rust/shared.rs).
pub mod shared;

use std::sync::{Arc, LazyLock};

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
    epaint::text::{FontTweak, VariationCoords},
};
use serde_json::Value;

const THEMES_JSON: &str = include_str!("../assets/themes.json");

static DATA: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(THEMES_JSON).expect("the bundled themes.json is valid"));

/// (id, label) for every theme, in the list's order.
pub fn themes() -> Vec<(&'static str, &'static str)> {
    DATA["themes"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(id, t)| (id.as_str(), t["label"].as_str().unwrap_or(id)))
        .collect()
}

/// (color, label) for every accent; the empty color means the theme's own.
pub fn accents() -> Vec<(&'static str, &'static str)> {
    DATA["accents"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|a| {
            (
                a["color"].as_str().unwrap_or(""),
                a["label"].as_str().unwrap_or(""),
            )
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub accent_bg: Color32,
    pub accent_fg: Color32,
    pub accent: Color32,
    pub window_bg: Color32,
    pub window_fg: Color32,
    pub view_bg: Color32,
    pub headerbar_bg: Color32,
    pub sidebar_bg: Color32,
    pub card_bg: Color32,
    pub popover_bg: Color32,
    pub muted: Color32,
    pub line: Color32,
}

/// `#rrggbb` or `rgb(r g b / a%)`.
pub fn parse_color(text: &str) -> Option<Color32> {
    let text = text.trim();
    if let Some(hex) = text.strip_prefix('#') {
        if hex.len() != 6 || !hex.is_ascii() {
            return None;
        }
        let n = u32::from_str_radix(hex, 16).ok()?;
        return Some(Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8));
    }
    let body = text.strip_prefix("rgb(")?.strip_suffix(')')?;
    let mut parts = body.split([' ', '/', ',']).filter(|p| !p.is_empty());
    let mut channel = || {
        parts
            .next()?
            .parse::<f32>()
            .ok()
            .map(|v| v.clamp(0.0, 255.0) as u8)
    };
    let (r, g, b) = (channel()?, channel()?, channel()?);
    let alpha = match parts.next() {
        Some(a) => match a.strip_suffix('%') {
            Some(p) => p.parse::<f32>().ok()? / 100.0,
            None => a.parse::<f32>().ok()?,
        },
        None => 1.0,
    };
    Some(Color32::from_rgba_unmultiplied(
        r,
        g,
        b,
        (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
    ))
}

/// `a` moved `t` of the way toward `b`.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let channel = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgb(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
    )
}

fn luma(c: Color32) -> f32 {
    (0.2126 * f32::from(c.r()) + 0.7152 * f32::from(c.g()) + 0.0722 * f32::from(c.b())) / 255.0
}

/// True or false when the choice fixes light or dark, `None` to follow the system.
pub fn forced_dark(theme: &str, scheme: &str) -> Option<bool> {
    match DATA["themes"].get(theme).unwrap_or(&DATA["themes"]["sedge"])["dark"].as_bool() {
        Some(dark) => Some(dark),
        None => match scheme {
            "light" => Some(false),
            "dark" => Some(true),
            _ => None,
        },
    }
}

/// The colors for a choice, worked out the same way as the other Sedge apps do it.
pub fn palette(theme: &str, scheme: &str, accent: &str, system_dark: bool) -> Palette {
    let entry = DATA["themes"].get(theme).unwrap_or(&DATA["themes"]["sedge"]);
    let dark = forced_dark(theme, scheme).unwrap_or(system_dark);
    let colors = if entry["dark"].is_boolean() {
        &entry["colors"]
    } else if dark {
        &entry["dark_colors"]
    } else {
        &entry["light_colors"]
    };
    let get = |key: &str| colors[key].as_str().and_then(parse_color);
    let need = |key: &str| get(key).unwrap_or(Color32::MAGENTA);
    let mut accent_bg = need("accent_bg");
    let mut accent_color = need("accent");
    let mut accent_fg = get("accent_fg");
    if let Some(chosen) = parse_color(accent).filter(|_| accent.starts_with('#')) {
        accent_bg = chosen;
        accent_color = if dark {
            mix(chosen, Color32::WHITE, 0.45)
        } else {
            mix(chosen, Color32::BLACK, 0.12)
        };
        accent_fg = None;
    }
    Palette {
        dark,
        accent_bg,
        accent_fg: accent_fg.unwrap_or(if luma(accent_bg) > 0.55 {
            Color32::from_rgb(0x1a, 0x12, 0x06)
        } else {
            Color32::WHITE
        }),
        accent: accent_color,
        window_bg: need("window_bg"),
        window_fg: need("window_fg"),
        view_bg: need("view_bg"),
        headerbar_bg: need("headerbar_bg"),
        sidebar_bg: need("sidebar_bg"),
        card_bg: need("card_bg"),
        popover_bg: need("popover_bg"),
        muted: need("muted"),
        line: need("line"),
    }
}

/// The heading font.
pub fn display() -> FontFamily {
    FontFamily::Name("display".into())
}

/// Public Sans, semibold.
pub fn strong() -> FontFamily {
    FontFamily::Name("strong".into())
}

/// The body font's file, for things that need it on disk, such as subtitles.
pub const PUBLIC_SANS: &[u8] = include_bytes!("../assets/fonts/PublicSans[wght].ttf");

pub fn install_fonts(ctx: &egui::Context) {
    const YOUNG_SERIF: &[u8] = include_bytes!("../assets/fonts/YoungSerif-Regular.ttf");
    let weight = |w: f32| FontTweak {
        coords: VariationCoords::new([(b"wght", w)]),
        ..Default::default()
    };
    let mut fonts = FontDefinitions::default();
    // The built-in fonts stay behind these for symbols and other scripts.
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    for (name, data) in [
        ("public", FontData::from_static(PUBLIC_SANS).tweak(weight(400.0))),
        (
            "public-strong",
            FontData::from_static(PUBLIC_SANS).tweak(weight(620.0)),
        ),
        ("young", FontData::from_static(YOUNG_SERIF)),
    ] {
        fonts.font_data.insert(name.into(), Arc::new(data));
    }
    for (family, first) in [
        (FontFamily::Proportional, "public"),
        (strong(), "public-strong"),
        (display(), "young"),
    ] {
        let mut list = vec![first.to_string()];
        list.extend(fallback.iter().cloned());
        fonts.families.insert(family, list);
    }
    ctx.set_fonts(fonts);
}

/// Styles egui with a palette.
pub fn apply(ctx: &egui::Context, p: &Palette) {
    ctx.set_theme(if p.dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Heading, FontId::new(22.0, display())),
            (TextStyle::Body, FontId::new(14.5, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(14.5, FontFamily::Proportional)),
            (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.spacing.interact_size.y = 30.0;
        style.spacing.menu_margin = egui::Margin::same(10);
        style.interaction.selectable_labels = false;

        let v = &mut style.visuals;
        *v = if p.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        v.panel_fill = p.window_bg;
        v.window_fill = p.popover_bg;
        v.window_stroke = Stroke::new(1.0, p.line);
        v.window_corner_radius = CornerRadius::same(14);
        v.menu_corner_radius = CornerRadius::same(12);
        v.extreme_bg_color = p.view_bg;
        v.faint_bg_color = p.card_bg;
        v.hyperlink_color = p.accent;
        v.selection.bg_fill = p.accent_bg;
        v.selection.stroke = Stroke::new(1.0, p.accent_fg);
        v.slider_trailing_fill = true;
        let hover = Color32::from_rgba_unmultiplied(p.window_fg.r(), p.window_fg.g(), p.window_fg.b(), 22);
        let rest = Color32::from_rgba_unmultiplied(p.window_fg.r(), p.window_fg.g(), p.window_fg.b(), 14);
        let radius = CornerRadius::same(9);
        for (w, fill) in [
            (&mut v.widgets.noninteractive, p.window_bg),
            (&mut v.widgets.inactive, rest),
            (&mut v.widgets.hovered, hover),
            (&mut v.widgets.active, p.accent_bg),
            (&mut v.widgets.open, hover),
        ] {
            w.corner_radius = radius;
            w.bg_fill = fill;
            w.weak_bg_fill = fill;
            w.fg_stroke = Stroke::new(1.2, p.window_fg);
            w.bg_stroke = Stroke::NONE;
            w.expansion = 0.0;
        }
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.line);
        v.widgets.active.fg_stroke = Stroke::new(1.2, p.accent_fg);
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.line);
        v.weak_text_color = Some(p.muted);
    });
}

/// A slider with a small knob. Use this, never a bare `ui.add(egui::Slider…)`: that one sizes
/// its knob from the button height, which is far too big here.
pub fn slider(ui: &mut egui::Ui, slider: egui::Slider<'_>) -> egui::Response {
    ui.scope(|ui| {
        // The number beside it gets the same height, or it would hang below the track.
        ui.spacing_mut().interact_size.y = 20.0;
        ui.spacing_mut().button_padding.y = 1.0;
        ui.visuals_mut().handle_shape = egui::style::HandleShape::Circle;
        // A track that shows against the panel even when the value is at zero.
        let track = ui.visuals().weak_text_color().gamma_multiply(0.5);
        ui.visuals_mut().widgets.inactive.bg_fill = track;
        ui.add(slider)
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_and_accent_is_complete() {
        assert_eq!(themes().len(), 12);
        assert_eq!(accents().len(), 10);
        for (id, _) in themes() {
            for scheme in ["light", "dark"] {
                let p = palette(id, scheme, "", false);
                let all = [
                    p.accent_bg,
                    p.accent,
                    p.window_bg,
                    p.window_fg,
                    p.view_bg,
                    p.headerbar_bg,
                    p.sidebar_bg,
                    p.card_bg,
                    p.popover_bg,
                    p.muted,
                    p.line,
                ];
                assert!(!all.contains(&Color32::MAGENTA), "{id} is missing a color");
            }
        }
    }

    #[test]
    fn colors_and_accents() {
        assert_eq!(parse_color("#247268"), Some(Color32::from_rgb(0x24, 0x72, 0x68)));
        assert_eq!(parse_color("rgb(10 20 30 / 50%)").map(|c| c.a()), Some(128));
        assert_eq!(parse_color("teal"), None);
        assert!(palette("ember", "light", "", false).dark);
        assert!(!palette("sedge", "system", "", false).dark);
        assert_eq!(
            palette("sedge", "dark", "#c9a227", false).accent_bg,
            Color32::from_rgb(0xc9, 0xa2, 0x27)
        );
    }
}
