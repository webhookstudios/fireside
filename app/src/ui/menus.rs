//! What drops down from the header and the control bar.

use std::time::{Duration, Instant};

use eframe::egui::{self, CornerRadius, Popup, PopupCloseBehavior, Response, Sense, Stroke, Ui, Vec2, vec2};
use fireside_core::settings::{EQ_FREQUENCIES, EQ_PRESETS};
use sedge_theme::{Palette, icons};

use super::widgets::{IconButton, fade, section};
use crate::app::{App, Dialog, Page, Pick, Sleep};

/// Shows `content` in a popup that opens from `button` and stays while it's used.
pub fn from(app: &mut App, button: &Response, content: impl FnOnce(&mut App, &mut Ui)) {
    let open = Popup::menu(button)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            egui::ScrollArea::vertical()
                .max_height(420.0)
                .show(ui, |ui| content(app, ui));
        });
    if open.is_some() {
        app.controls_held = true;
    }
}

fn swatch(
    ui: &mut Ui,
    p: &Palette,
    left: egui::Color32,
    right: egui::Color32,
    selected: bool,
    name: &str,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, name));
    let (center, radius) = (rect.center(), 12.0);
    for (color, from, to) in [(left, 0.5_f32, 1.5_f32), (right, 1.5, 2.5)] {
        let mut points = Vec::new();
        for i in 0..=24 {
            let angle = std::f32::consts::PI * (from + (to - from) * i as f32 / 24.0);
            points.push(center + radius * vec2(angle.cos(), angle.sin()));
        }
        ui.painter()
            .add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
    }
    ui.painter()
        .circle_stroke(center, radius, Stroke::new(1.0, fade(p.window_fg, 60)));
    if selected || response.has_focus() {
        ui.painter()
            .circle_stroke(center, radius + 2.5, Stroke::new(2.0, p.accent));
    }
    response.on_hover_text(name).clicked()
}

/// Theme, light or dark, and accent: at the top of the main menu and in Settings.
pub fn theme_choices(app: &mut App, ui: &mut Ui) {
    let p = app.palette;
    section(ui, &p, "Theme");
    ui.horizontal_wrapped(|ui| {
        for (id, label) in sedge_theme::themes() {
            let sample = sedge_theme::palette(id, "light", "", false);
            if swatch(
                ui,
                &p,
                sample.window_bg,
                sample.accent_bg,
                app.settings.theme == id,
                label,
            ) {
                app.settings.theme = id.into();
            }
        }
    });
    if sedge_theme::forced_dark(&app.settings.theme, "system").is_none() {
        ui.horizontal(|ui| {
            for (id, label) in [("system", "System"), ("light", "Light"), ("dark", "Dark")] {
                if ui.selectable_label(app.settings.scheme == id, label).clicked() {
                    app.settings.scheme = id.into();
                }
            }
        });
    }
    section(ui, &p, "Accent");
    ui.horizontal_wrapped(|ui| {
        let own = sedge_theme::palette(&app.settings.theme, &app.settings.scheme, "", p.dark);
        for (color, label) in sedge_theme::accents() {
            let (a, b) = match sedge_theme::parse_color(color) {
                Some(c) => (c, c),
                None => (own.window_bg, own.accent_bg),
            };
            if swatch(ui, &p, a, b, app.settings.accent == color, label) {
                app.settings.accent = color.into();
            }
        }
    });
}

pub fn main_menu(app: &mut App, ui: &mut Ui) {
    let p = app.palette;
    ui.set_width(250.0);
    theme_choices(app, ui);
    ui.separator();
    if ui.button("Settings").clicked() {
        app.go(Page::Settings);
        ui.close();
    }
    if ui.button("Legal and privacy").clicked() {
        app.go(Page::Legal);
        ui.close();
    }
    if ui.button("Keyboard shortcuts").clicked() {
        app.dialog = Some(Dialog::Shortcuts);
        ui.close();
    }
    ui.label(
        egui::RichText::new(format!("Fireside {}", env!("CARGO_PKG_VERSION")))
            .small()
            .color(p.muted),
    );
}

pub fn speed(app: &mut App, ui: &mut Ui) {
    ui.set_width(130.0);
    let now = app.player.as_ref().map_or(1.0, |p| p.status.speed);
    for value in [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 3.0, 4.0] {
        let label = if value == 1.0 {
            "Normal".to_string()
        } else {
            format!("{value}×")
        };
        if ui.selectable_label((now - value).abs() < 0.01, label).clicked() {
            app.set_speed(value);
        }
    }
}

fn tracks(app: &mut App, ui: &mut Ui, kind: &str, allow_off: bool) {
    let Some(player) = &app.player else { return };
    let list: Vec<_> = player
        .status
        .tracks_of(kind)
        .map(|t| (t.id, t.label(), t.selected))
        .collect();
    let mut choice = None;
    if allow_off && ui.selectable_label(list.iter().all(|t| !t.2), "Off").clicked() {
        choice = Some(None);
    }
    for (id, label, selected) in list {
        if ui.selectable_label(selected, label).clicked() {
            choice = Some(Some(id));
        }
    }
    if let (Some(choice), Some(player)) = (choice, &mut app.player) {
        player.select_track(kind, choice);
    }
}

pub fn audio(app: &mut App, ui: &mut Ui) {
    ui.set_width(220.0);
    section(ui, &app.palette, "Audio track");
    tracks(app, ui, "audio", true);
}

pub fn subtitles(app: &mut App, ui: &mut Ui) {
    ui.set_width(240.0);
    section(ui, &app.palette, "Subtitles");
    tracks(app, ui, "sub", true);
    if ui.button("Add subtitle file…").clicked() {
        app.pick_requested = Some(Pick::Subtitles);
        ui.close();
    }
    ui.separator();
    let delay = app.player.as_ref().map_or(0.0, |p| p.status.subtitle_delay);
    let mut next = None;
    ui.horizontal(|ui| {
        if ui.button("Earlier").on_hover_text("G").clicked() {
            next = Some(delay - 0.1);
        }
        if ui.button("Later").on_hover_text("H").clicked() {
            next = Some(delay + 0.1);
        }
        if ui
            .button(format!("{delay:+.1} s"))
            .on_hover_text("Back to zero")
            .clicked()
        {
            next = Some(0.0);
        }
    });
    if let (Some(next), Some(player)) = (next, &mut app.player) {
        player.set_subtitle_delay((next * 10.0).round() / 10.0);
    }
}

/// The equalizer's ready-made shapes.
pub fn preset_choice(app: &mut App, ui: &mut Ui) {
    let current = EQ_PRESETS
        .iter()
        .find(|p| p.0 == app.settings.eq_preset)
        .map_or("Custom", |p| p.1);
    let mut chosen = None;
    // Inside a popup a drop-down would close it, so the choices are laid out.
    ui.horizontal_wrapped(|ui| {
        for (id, name, _) in EQ_PRESETS {
            if ui.selectable_label(current == *name, *name).clicked() {
                chosen = Some(*id);
            }
        }
        if current == "Custom" {
            let _ = ui.selectable_label(true, "Custom");
        }
    });
    if let Some(id) = chosen {
        app.settings.choose_preset(id);
    }
}

pub fn adjust(app: &mut App, ui: &mut Ui) {
    let p = app.palette;
    ui.set_width(380.0);
    section(ui, &p, "Equalizer");
    ui.checkbox(&mut app.settings.eq_on, "On");
    preset_choice(app, ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.spacing_mut().slider_width = 110.0;
        for (frequency, gain) in EQ_FREQUENCIES.iter().zip(&mut app.settings.eq_bands) {
            ui.vertical(|ui| {
                ui.set_width(31.0);
                let slider = egui::Slider::new(gain, -12.0..=12.0).vertical().show_value(false);
                if ui.add(slider).on_hover_text(format!("{gain:+.0} dB")).changed() {
                    app.settings.eq_on = true;
                    app.settings.eq_preset = "custom".into();
                }
                let label = if *frequency < 1000 {
                    frequency.to_string()
                } else {
                    format!("{}k", frequency / 1000)
                };
                ui.label(egui::RichText::new(label).small().color(p.muted));
            });
        }
    });
    if !app.player.as_ref().is_some_and(|p| p.status.has_video()) {
        return;
    }
    section(ui, &p, "Picture");
    let s = &mut app.settings;
    for (value, low, high, name) in [
        (&mut s.brightness, -1.0, 1.0, "Brightness"),
        (&mut s.contrast, 0.0, 2.0, "Contrast"),
        (&mut s.saturation, 0.0, 2.0, "Saturation"),
        (&mut s.gamma, -1.0, 1.0, "Gamma"),
        (&mut s.hue, -1.0, 1.0, "Hue"),
    ] {
        ui.add(egui::Slider::new(value, low..=high).show_value(false).text(name));
    }
    if ui.button("Reset picture").clicked() {
        app.settings.reset_picture();
    }
}

pub fn sleep(app: &mut App, ui: &mut Ui) {
    ui.set_width(210.0);
    section(ui, &app.palette, "Sleep timer");
    if let Some(Sleep::At(when)) = app.sleep {
        let minutes = when
            .saturating_duration_since(Instant::now())
            .as_secs()
            .div_ceil(60);
        ui.label(egui::RichText::new(format!("Stops in about {minutes} min")).color(app.palette.accent));
    }
    if ui.selectable_label(app.sleep.is_none(), "Off").clicked() {
        app.set_sleep(None);
        ui.close();
    }
    for minutes in [15_u64, 30, 45, 60, 90] {
        if ui.button(format!("In {minutes} minutes")).clicked() {
            app.set_sleep(Some(Sleep::At(
                Instant::now() + Duration::from_secs(minutes * 60),
            )));
            ui.close();
        }
    }
    if ui
        .selectable_label(app.sleep == Some(Sleep::EndOfItem), "At the end of this item")
        .clicked()
    {
        app.set_sleep(Some(Sleep::EndOfItem));
        ui.close();
    }
}

pub fn cast(app: &mut App, ui: &mut Ui) {
    let p = app.palette;
    ui.set_width(290.0);
    if !app.looked_for_devices {
        app.find_devices();
    }
    ui.horizontal(|ui| {
        section(ui, &p, "Play on a TV or speaker");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if app.looking_for_devices {
                ui.spinner();
            } else if IconButton::new(icons::REFRESH, "Search again")
                .size(28.0)
                .show(ui, &p)
                .clicked()
            {
                app.find_devices();
            }
        });
    });
    if let Some(cast) = &app.cast {
        ui.label(egui::RichText::new(format!("Playing on {}", cast.session.device.name)).color(p.accent));
        if ui.button("Stop casting").clicked() {
            app.stop_cast(true);
            ui.close();
        }
        ui.separator();
    }
    let playing = app.cast.as_ref().map(|c| c.session.device.clone());
    let mut chosen = None;
    for device in &app.devices {
        let text = format!("{}\n{}", device.name, device.describe());
        if ui
            .selectable_label(playing.as_ref() == Some(device), text)
            .clicked()
        {
            chosen = Some(device.clone());
        }
    }
    if let Some(device) = chosen {
        app.start_cast(device);
        ui.close();
    }
    let hint = if app.looking_for_devices {
        "Looking on your network…"
    } else if app.devices.is_empty() {
        "Nothing found. Make sure the TV is on and on the same network. If this computer has a \
         firewall, allow connections from your local network."
    } else {
        ""
    };
    if !hint.is_empty() {
        ui.add(egui::Label::new(egui::RichText::new(hint).size(12.0).color(p.muted)).wrap());
    }
}

/// The panel the floating and minimal control bars sit in, shaped as chosen.
pub fn bar_frame(app: &App) -> egui::Frame {
    let p = &app.palette;
    floating_frame(p)
        .fill(fade(p.popover_bg, (app.settings.controls_opacity * 255.0) as u8))
        .corner_radius(CornerRadius::same(app.settings.radius as u8))
}

/// A rounded panel in the popup color, for things floating over the video.
pub fn floating_frame(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(fade(p.popover_bg, 232))
        .stroke(Stroke::new(1.0, fade(p.line, 180)))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(egui::Margin::symmetric(14, 10))
}
