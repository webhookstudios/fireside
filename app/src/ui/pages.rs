//! What fills the middle of the window.

use std::time::Duration;

use eframe::egui::{
    self, Align, Color32, CornerRadius, Layout, RichText, Role, Sense, Ui, Vec2, WidgetInfo, vec2,
};
use fireside_core::media::{self, Kind, clock};
use sedge_theme::{display, icons, strong};

use super::cards::picture;
use super::widgets::{IconButton, clipped_text, fade, primary, row, secondary, section};
use super::{browse, controls, hearth, legal, menus, music, settings, tv};
use crate::app::{App, Dialog, Page, Pick, Setup, is_fullscreen};

/// How much of the bottom of the picture each style of floating bar covers.
const FLOATING_COVERS: f32 = 118.0;
const MINIMAL_COVERS: f32 = 68.0;
/// The bar under the video.
const DOCK: f32 = 92.0;

const LOGO: egui::ImageSource<'static> = egui::include_image!("../../assets/fireside.svg");

pub fn show(app: &mut App, ui: &mut Ui) {
    match app.page.clone() {
        Page::Home => home(app, ui),
        Page::Playing => playing(app, ui),
        Page::Videos => browse::show(app, ui, "Videos", None),
        Page::Music => music::main(app, ui),
        Page::LiveTv => tv::show(app, ui),
        Page::Legal => legal::show(app, ui),
        Page::Settings => settings::show(app, ui),
        Page::Album(key) => music::album(app, ui, &key),
        Page::Artist(name) => music::artist(app, ui, &name),
        Page::Folder(path) => {
            let name = path.file_name().map_or_else(
                || path.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            );
            browse::show(app, ui, &name, Some(&path));
        }
        Page::Playlist(path) => {
            let name = path
                .file_stem()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            browse::show(app, ui, &name, None);
        }
    }
}

/// Shown when libmpv isn't there.
pub fn missing(app: &mut App, ui: &mut Ui) {
    let p = app.palette;
    ui.vertical_centered(|ui| {
        ui.add_space((ui.available_height() * 0.12).max(8.0));
        ui.add(egui::Image::new(LOGO).fit_to_exact_size(Vec2::splat(96.0)));
        ui.add_space(10.0);
        ui.label(
            RichText::new("Fireside needs one more piece")
                .family(display())
                .size(24.0),
        );
        ui.add_space(4.0);
        ui.label("Playback comes from the mpv library, which wasn't found on this computer.");
        ui.add_space(10.0);
        if app.setup != Setup::No {
            if app.setup == Setup::Working {
                ui.spinner();
                ui.label("Installing… your computer may ask for your password.");
                ui.ctx().request_repaint_after(Duration::from_millis(100));
            } else {
                if primary(ui, &p, "Install it for me").clicked() {
                    app.install_library();
                }
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Your computer asks for your password, then Fireside reopens.")
                        .color(p.muted),
                );
            }
            if let Setup::Failed(why) = &app.setup {
                ui.add_space(6.0);
                ui.add(egui::Label::new(RichText::new(why).color(p.accent)).wrap());
            }
        } else if cfg!(target_os = "macos") {
            ui.label("In Terminal, with Homebrew:");
            ui.label(RichText::new("brew install mpv").monospace().color(p.accent));
        } else if cfg!(target_os = "windows") {
            ui.label("Put libmpv-2.dll next to fireside.exe, or set FIRESIDE_LIBMPV to it.");
        } else {
            ui.label("Install your system's mpv library (often called libmpv2), then open Fireside again.");
        }
        ui.add_space(8.0);
        if let Some(problem) = &app.problem {
            ui.add_space(12.0);
            ui.add(egui::Label::new(RichText::new(problem).small().color(p.muted)).wrap());
        }
    });
}

fn home(app: &mut App, ui: &mut Ui) {
    let p = app.palette;
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        let width = ui.available_width().min(560.0);
        ui.vertical_centered(|ui| {
            ui.set_max_width(width);
            ui.add_space(12.0);
            ui.add(egui::Image::new(LOGO).fit_to_exact_size(Vec2::splat(104.0)));
            ui.label(RichText::new("Fireside").family(display()).size(30.0));
            ui.label("Open a video or some music, or drop files here.");
            ui.add_space(8.0);
            // Centered by hand: a horizontal row doesn't center itself.
            let buttons = 3.0 * 132.0 + 16.0;
            ui.horizontal(|ui| {
                ui.add_space(((ui.available_width() - buttons) / 2.0).max(0.0));
                ui.spacing_mut().item_spacing.x = 8.0;
                if primary(ui, &p, "Open files").clicked() {
                    app.pick_requested = Some(Pick::Files);
                }
                if secondary(ui, "Open folder").clicked() {
                    app.pick_requested = Some(Pick::Folder);
                }
                if secondary(ui, "Open address").clicked() {
                    app.dialog = Some(Dialog::Location(String::new()));
                }
            });
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                continue_watching(app, ui);
                recent(app, ui);
            });
        });
    });
}

fn continue_watching(app: &mut App, ui: &mut Ui) {
    let p = app.palette;
    let Some(player) = &app.player else { return };
    let items: Vec<_> = player.history.unfinished_videos().take(8).cloned().collect();
    if items.is_empty() {
        return;
    }
    section(ui, &p, "Continue watching");
    let mut play = None;
    let mut forget = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
        for item in &items {
            let size = vec2(160.0, 134.0);
            let (rect, response) = ui.allocate_exact_size(size, Sense::click());
            let title = media::title_for(&item.location);
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &title));
            let art = egui::Rect::from_min_size(rect.min, vec2(size.x, 90.0));
            let over = ui.rect_contains_pointer(rect);
            picture(app, ui, art, &item.location, icons::FILM, 10);
            if over {
                ui.painter().rect_stroke(
                    art,
                    CornerRadius::same(10),
                    egui::Stroke::new(2.0, fade(p.window_fg, 120)),
                    egui::StrokeKind::Outside,
                );
            }
            let bar = egui::Rect::from_min_max(
                art.left_bottom() + vec2(10.0, -10.0),
                art.right_bottom() + vec2(-10.0, -6.0),
            );
            ui.painter().rect_filled(bar, 2.0, Color32::from_black_alpha(150));
            let done = (item.position / item.duration).clamp(0.0, 1.0) as f32;
            ui.painter()
                .rect_filled(bar.with_max_x(bar.left() + bar.width() * done), 2.0, p.accent);
            clipped_text(
                ui,
                art.left_bottom() + vec2(0.0, 15.0),
                size.x,
                &title,
                14.0,
                p.window_fg,
            );
            clipped_text(
                ui,
                art.left_bottom() + vec2(0.0, 33.0),
                size.x,
                &format!("{} left", clock(item.left())),
                12.0,
                p.muted,
            );
            let mut removed = false;
            if over {
                let corner = egui::Rect::from_min_size(art.right_top() + vec2(-30.0, 4.0), Vec2::splat(26.0));
                ui.painter()
                    .circle_filled(corner.center(), 13.0, fade(p.window_bg, 220));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(corner));
                removed = IconButton::new(icons::CLOSE, "Remove from this list")
                    .size(26.0)
                    .show(&mut child, &p)
                    .clicked();
            }
            if removed {
                forget = Some(item.location.clone());
            } else if response.on_hover_text(title).clicked() {
                play = Some(item.location.clone());
            }
        }
    });
    if let Some(location) = forget {
        if let Some(player) = &mut app.player {
            player.history.forget(&location);
            player.history_changed = true;
        }
    } else if let Some(location) = play {
        app.open(&[location], 0);
    }
}

fn recent(app: &mut App, ui: &mut Ui) {
    let p = app.palette;
    let Some(player) = &app.player else { return };
    let items = player.history.recent.clone();
    if items.is_empty() {
        return;
    }
    let mut clear = false;
    ui.horizontal(|ui| {
        section(ui, &p, "Recent");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            clear = IconButton::new(icons::BROOM, "Clear recent items")
                .size(28.0)
                .show(ui, &p)
                .clicked();
        });
    });
    let mut play = None;
    for item in &items {
        let icon = if media::kind(&item.location) == Some(Kind::Audio) {
            icons::MUSIC
        } else {
            icons::FILM
        };
        if row(ui, &p, Some(icon), &item.title, "", false)
            .on_hover_text(item.location.as_str())
            .clicked()
        {
            play = Some(item.location.clone());
        }
    }
    if clear {
        if let Some(player) = &mut app.player {
            player.history.recent.clear();
            player.history_changed = true;
        }
    } else if let Some(location) = play {
        app.open(&[location], 0);
    }
}

fn playing(app: &mut App, ui: &mut Ui) {
    let p = app.palette;
    let (whole, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    let fullscreen = is_fullscreen(ui.ctx());
    // Docked bars give way to floating ones in fullscreen.
    let docked = app.settings.controls == "docked" && !fullscreen;
    let minimal = app.settings.controls == "minimal";
    let rect = if docked {
        whole.with_max_y(whole.bottom() - DOCK)
    } else {
        whole
    };
    let response = ui.interact(rect, egui::Id::unique("stage"), Sense::click());
    let Some(player) = &app.player else { return };
    let status = &player.status;
    let on_tv = app.cast.as_ref().map(|c| c.session.device.name.clone());
    let here = on_tv.is_none() && !app.audio_only;
    let picture = status.has_picture() && here;
    let (paused, video, buffering) = (
        app.now().paused,
        status.has_video() && here,
        status.buffering && on_tv.is_none(),
    );
    let title = status.heading();
    // A live channel that hasn't arrived yet, or never will.
    let waiting = player.is_tuned() && !status.loaded();
    let failed = waiting && status.failed;
    let location = status.location.clone();
    let by = if let Some(name) = &on_tv {
        format!("Playing on {name}")
    } else if failed {
        "This channel isn't responding. Press Next to try another.".to_string()
    } else if waiting {
        "Tuning in…".to_string()
    } else {
        app.credit(&location)
    };
    let volume = app.settings.volume;

    let stage = sedge_theme::mix(
        Color32::from_rgb(p.view_bg.r(), p.view_bg.g(), p.view_bg.b()),
        Color32::BLACK,
        0.55,
    );
    ui.painter()
        .rect_filled(rect, 0.0, if video { Color32::BLACK } else { stage });
    if !video {
        let moving = !paused && !waiting;
        hearth::paint(app, ui, rect, moving);
    }
    let art_shown = app.settings.backdrop != "plain" || on_tv.is_some() || waiting;
    match &app.video {
        Some(output) if video => output.show(ui, rect),
        output => {
            // Music: cover art if the file has it, else a note.
            let side = (rect.height() * 0.4).clamp(96.0, 300.0);
            let art = egui::Rect::from_center_size(rect.center() - vec2(0.0, 70.0), Vec2::splat(side));
            match output {
                _ if !art_shown => {}
                Some(output) if picture => output.show(ui, art),
                _ => match app.thumbs.get(&location) {
                    Some(cover) => egui::Image::new(&cover)
                        .corner_radius(18)
                        .paint_at(ui, fit(cover.resolution_vec2(), art)),
                    None => {
                        ui.painter()
                            .rect_filled(art, CornerRadius::same(18), fade(p.accent_bg, 110));
                        let icon = if on_tv.is_some() {
                            icons::CAST
                        } else if waiting {
                            icons::TV
                        } else {
                            icons::MUSIC
                        };
                        icon.paint(ui, art, side * 0.4, Color32::WHITE);
                    }
                },
            }
            let mut job = egui::text::LayoutJob::simple_singleline(
                title.clone(),
                egui::FontId::new(22.0, display()),
                Color32::WHITE,
            );
            job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 40.0);
            let galley = ui.painter().layout_job(job);
            let at = egui::pos2(rect.center().x - galley.size().x / 2.0, art.bottom() + 18.0);
            let below = at.y + galley.size().y + 6.0;
            ui.painter().galley(at, galley, Color32::WHITE);
            if !by.is_empty() {
                let muted = Color32::from_white_alpha(170);
                let mut job =
                    egui::text::LayoutJob::simple_singleline(by, egui::FontId::proportional(14.0), muted);
                job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 40.0);
                let galley = ui.painter().layout_job(job);
                let at = egui::pos2(rect.center().x - galley.size().x / 2.0, below);
                ui.painter().galley(at, galley, muted);
            }
        }
    }
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Video: click to play or pause"));
    if buffering {
        let spot = egui::Rect::from_center_size(rect.center(), Vec2::splat(36.0));
        ui.put(spot, egui::Spinner::new().size(36.0).color(Color32::WHITE));
    }

    if app.settings.big_play && video && paused && !waiting {
        ui.painter()
            .circle_filled(rect.center(), 42.0, fade(p.accent_bg, 225));
        icons::PLAY.paint(
            ui,
            egui::Rect::from_center_size(rect.center(), Vec2::splat(84.0)),
            40.0,
            p.accent_fg,
        );
    }

    // The controls come and go with the pointer while a video plays.
    let idle = app.last_pointer.elapsed();
    let hide_after = Duration::from_secs_f64(app.settings.hide_delay);
    let held = ui.ctx().data(|d| {
        d.get_temp::<bool>(egui::Id::unique("controls-held"))
            .unwrap_or(false)
    });
    let visible = docked || !video || paused || held || idle < hide_after;
    if visible && video && !paused {
        ui.ctx()
            .request_repaint_after(hide_after.saturating_sub(idle) + Duration::from_millis(20));
    }
    if on_tv.is_some() {
        let spot =
            egui::Rect::from_center_size(egui::pos2(rect.center().x, rect.top() + 34.0), vec2(150.0, 36.0));
        if ui
            .put(spot, egui::Button::new("Stop casting").corner_radius(18))
            .clicked()
        {
            app.stop_cast(true);
        }
    }
    if response.double_clicked() {
        app.toggle_fullscreen(ui.ctx());
    }
    if response.clicked() {
        app.toggle_play();
    }
    if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta().y);
        if scroll.abs() > 0.5 {
            app.set_volume(volume + f64::from(scroll) / 800.0);
        }
        if !visible && fullscreen {
            ui.ctx().set_cursor_icon(egui::CursorIcon::None);
        }
    }
    if let Some(player) = &mut app.player {
        let height = if minimal { MINIMAL_COVERS } else { FLOATING_COVERS };
        let covered = if visible && video && !docked {
            (height / rect.height() * 100.0).round() as u8
        } else {
            0
        };
        player.lift_subtitles(covered);
    }
    if docked {
        let bar = whole.with_min_y(rect.bottom());
        ui.painter().rect_filled(bar, 0.0, p.headerbar_bg);
        ui.painter()
            .hline(bar.x_range(), bar.top(), egui::Stroke::new(1.0, p.line));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(bar.shrink2(vec2(14.0, 8.0))));
        child.spacing_mut().item_spacing.y = 2.0;
        controls::full(app, &mut child);
        return;
    }
    let alpha = ui
        .ctx()
        .animate_bool_with_time(egui::Id::unique("controls-alpha"), visible, 0.2);
    let mut hovering = false;
    if alpha > 0.0 {
        let width = (rect.width() - 28.0).min(980.0);
        let area = egui::Area::new(egui::Id::unique("controls"))
            .order(egui::Order::Middle)
            .pivot(egui::Align2::CENTER_BOTTOM)
            .fixed_pos(rect.center_bottom() - vec2(0.0, 14.0))
            .show(ui.ctx(), |ui| {
                ui.set_opacity(alpha);
                menus::bar_frame(app).show(ui, |ui| {
                    ui.set_width(width - 30.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    if minimal {
                        controls::minimal(app, ui);
                    } else {
                        controls::full(app, ui);
                    }
                });
            });
        hovering = area.response.contains_pointer();
        // A drag on the seek bar or an open menu keeps them up.
        hovering |=
            app.controls_held || ui.ctx().dragged_id().is_some() || egui::Popup::is_any_open(ui.ctx());
    }
    ui.ctx()
        .data_mut(|d| d.insert_temp(egui::Id::unique("controls-held"), hovering));
    if app.video.is_none() {
        ui.label(RichText::new("No video output").family(strong()));
    }
}

/// `size` scaled to fit inside `space`, centered.
fn fit(size: Vec2, space: egui::Rect) -> egui::Rect {
    let scale = (space.width() / size.x).min(space.height() / size.y);
    egui::Rect::from_center_size(space.center(), size * scale)
}
