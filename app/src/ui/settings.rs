//! The Settings page.

use std::ops::RangeInclusive;

use eframe::egui::{self, RichText, Role, Ui, WidgetInfo, vec2};
use fireside_core::settings::FITS;
use sedge_theme::{display, icons, strong};

use super::menus;
use super::widgets::{IconButton, secondary, section, switch};
use crate::app::{App, Pick, SettingsTab};

fn note(app: &App, ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).size(12.0).color(app.palette.muted)).wrap());
}

fn toggle(app: &App, ui: &mut Ui, value: &mut bool, label: &str, about: &str) {
    ui.horizontal(|ui| {
        if switch(ui, &app.palette, *value, label).clicked() {
            *value = !*value;
        }
        ui.label(label);
    });
    if !about.is_empty() {
        note(app, ui, about);
    }
    ui.add_space(4.0);
}

fn amount(ui: &mut Ui, value: &mut f64, range: RangeInclusive<f64>, label: &str, unit: &str, step: f64) {
    ui.label(label);
    ui.spacing_mut().slider_width = 220.0;
    sedge_theme::slider(
        ui,
        egui::Slider::new(value, range)
            .step_by(step)
            .fixed_decimals(0)
            .suffix(unit),
    );
    ui.add_space(4.0);
}

pub fn chips(app: &App, ui: &mut Ui, value: &mut String, choices: &[(&str, &str)]) {
    let p = app.palette;
    ui.horizontal_wrapped(|ui| {
        for (id, name) in choices {
            let selected = value == id;
            let color = if selected { p.accent_fg } else { p.window_fg };
            let mut button = egui::Button::new(RichText::new(*name).color(color))
                .corner_radius(14)
                .min_size(vec2(0.0, 30.0));
            if selected {
                button = button.fill(p.accent_bg);
            }
            let response = ui.add(button);
            response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, *name));
            if response.clicked() {
                *value = id.to_string();
            }
        }
    });
    ui.add_space(4.0);
}

fn appearance(app: &mut App, ui: &mut Ui) {
    let p = app.palette;
    menus::theme_choices(app, ui);
    menus::follow_row(app, ui);

    section(ui, &p, "Control bar");
    let mut style = app.settings.controls.clone();
    chips(
        app,
        ui,
        &mut style,
        &[
            ("floating", "Floating"),
            ("docked", "Docked"),
            ("minimal", "Minimal"),
        ],
    );
    app.settings.controls = style;
    note(
        app,
        ui,
        "Floating hovers over the video, docked sits under it, minimal is one thin row.",
    );
    ui.add_space(4.0);
    amount(
        ui,
        &mut app.settings.radius,
        0.0..=28.0,
        "Corner roundness",
        " px",
        2.0,
    );
    amount(
        ui,
        &mut app.settings.seek_height,
        2.0..=14.0,
        "Seek bar thickness",
        " px",
        1.0,
    );
    let mut opacity = (app.settings.controls_opacity * 100.0).round();
    amount(ui, &mut opacity, 40.0..=100.0, "Control bar opacity", "%", 5.0);
    app.settings.controls_opacity = opacity / 100.0;
    amount(
        ui,
        &mut app.settings.hide_delay,
        1.0..=15.0,
        "Hide controls after",
        " s",
        1.0,
    );
    let mut big = app.settings.big_play;
    toggle(
        app,
        ui,
        &mut big,
        "Big play button",
        "Shows a large play button over paused video.",
    );
    app.settings.big_play = big;

    section(ui, &p, "Queue side");
    let mut side = app.settings.playlist_side.clone();
    chips(app, ui, &mut side, &[("left", "Left"), ("right", "Right")]);
    app.settings.playlist_side = side;

    section(ui, &p, "Behind music");
    let mut backdrop = app.settings.backdrop.clone();
    chips(
        app,
        ui,
        &mut backdrop,
        &[
            ("embers", "Drifting embers"),
            ("cover", "Cover art on a warm glow"),
            ("plain", "Plain"),
        ],
    );
    app.settings.backdrop = backdrop;

    ui.add_space(10.0);
    if secondary(ui, "Reset appearance").clicked() {
        app.settings.reset_appearance();
    }
}

fn playback(app: &mut App, ui: &mut Ui) {
    let p = app.palette;
    let mut s = app.settings.clone();
    toggle(
        app,
        ui,
        &mut s.resume,
        "Resume where you left off",
        "Videos start again from where you stopped.",
    );
    toggle(
        app,
        ui,
        &mut s.autoplay_next,
        "Play the next item automatically",
        "",
    );
    toggle(app, ui, &mut s.start_fullscreen, "Start videos in fullscreen", "");
    toggle(
        app,
        ui,
        &mut s.inhibit,
        "Keep the screen awake",
        "While a video is playing.",
    );
    amount(
        ui,
        &mut s.skip_seconds,
        2.0..=120.0,
        "Skip length (buttons and arrow keys)",
        " s",
        1.0,
    );
    section(ui, &p, "Video size");
    chips(app, ui, &mut s.fit, FITS);
    section(ui, &p, "Equalizer preset");
    app.settings = s;
    menus::preset_choice(app, ui);

    section(ui, &p, "Snapshots");
    let folder = app.snapshot_folder();
    ui.add(egui::Label::new(RichText::new(folder.display().to_string()).monospace().size(12.0)).wrap());
    ui.horizontal(|ui| {
        if secondary(ui, "Choose folder…").clicked() {
            app.pick_requested = Some(Pick::SnapshotFolder);
        }
        if !app.settings.snapshot_dir.is_empty() && secondary(ui, "Use the usual one").clicked() {
            app.settings.snapshot_dir.clear();
        }
    });
}

fn subtitles(app: &mut App, ui: &mut Ui) {
    let mut s = app.settings.clone();
    toggle(
        app,
        ui,
        &mut s.sub_auto,
        "Find subtitle files",
        "Loads a subtitle file named like the video.",
    );
    ui.label("Font");
    ui.add(
        egui::TextEdit::singleline(&mut s.sub_font)
            .desired_width(260.0)
            .char_limit(80),
    );
    note(
        app,
        ui,
        "The name of a font on this computer, with Bold or Italic after it if you like.",
    );
    ui.add_space(4.0);
    amount(ui, &mut s.sub_size, 10.0..=72.0, "Size", " pt", 1.0);
    app.settings = s;
}

fn live_tv(app: &mut App, ui: &mut Ui) {
    let mut s = app.settings.clone();
    toggle(
        app,
        ui,
        &mut s.live_tv,
        "Offer Live TV",
        "Off takes Live TV out of the sidebar. Channels you've added are kept.",
    );
    if s.live_tv {
        toggle(
            app,
            ui,
            &mut s.channel_logos,
            "Show channel logos",
            "Logos are downloaded from the addresses your channel lists give.",
        );
    }
    app.settings = s;
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let p = app.palette;
    ui.horizontal(|ui| {
        if IconButton::new(icons::UP, "Back").show(ui, &p).clicked() {
            app.go(app.settings_back.clone());
        }
        ui.label(RichText::new("Settings").family(display()).size(24.0));
    });
    ui.horizontal_wrapped(|ui| {
        for (tab, name) in [
            (SettingsTab::Appearance, "Appearance"),
            (SettingsTab::Playback, "Playback"),
            (SettingsTab::Subtitles, "Subtitles"),
            (SettingsTab::LiveTv, "Live TV"),
        ] {
            let selected = app.settings_tab == tab;
            let color = if selected { p.accent_fg } else { p.window_fg };
            let mut button = egui::Button::new(RichText::new(name).family(strong()).color(color))
                .corner_radius(16)
                .min_size(vec2(84.0, 30.0));
            if selected {
                button = button.fill(p.accent_bg);
            }
            let response = ui.add(button);
            response.widget_info(|| WidgetInfo::selected(Role::Tab, true, selected, name));
            if response.clicked() {
                app.settings_tab = tab;
            }
        }
    });
    ui.add_space(6.0);
    egui::ScrollArea::vertical()
        .id_salt(("settings", app.settings_tab as u8))
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(560.0));
            match app.settings_tab {
                SettingsTab::Appearance => appearance(app, ui),
                SettingsTab::Playback => playback(app, ui),
                SettingsTab::Subtitles => subtitles(app, ui),
                SettingsTab::LiveTv => live_tv(app, ui),
            }
            ui.add_space(16.0);
        });
}
