//! The control bar over the video, and the slim one under other pages.

use std::time::Instant;

use eframe::egui::{self, Align, Layout, RichText, Sense, Ui, vec2};
use fireside_core::media::clock;
use sedge_theme::{icons, strong};

use super::cards::picture;
use super::widgets::{IconButton, clipped_text, play_button, track};
use super::{menus, mini};
use crate::app::{App, Page, is_fullscreen};

const GAP: f32 = 4.0;

pub fn seek_row(app: &mut App, ui: &mut Ui) {
    let p = app.palette;
    if app.player.is_none() {
        return;
    }
    let now = app.now();
    let (position, duration) = (now.position, now.duration);
    let seekable = duration > 0.0;
    let mut target = None;
    ui.horizontal(|ui| {
        ui.add_sized(
            [46.0, 20.0],
            egui::Label::new(RichText::new(clock(position)).size(12.5).color(p.muted)),
        );
        if seekable {
            let width = ui.available_width() - 66.0;
            let thickness = app.settings.seek_height as f32;
            let (response, value) = track(ui, &p, "Position", (position / duration) as f32, width, thickness);
            target = value.map(|v| f64::from(v) * duration);
            if let Some(at) = response.hover_pos() {
                let fraction =
                    ((at.x - response.rect.left() - 6.0) / (response.rect.width() - 12.0)).clamp(0.0, 1.0);
                response.on_hover_text_at_pointer(clock(f64::from(fraction) * duration));
            }
            let text = if app.settings.show_remaining {
                format!("-{}", clock(duration - position))
            } else {
                clock(duration)
            };
            let label = egui::Label::new(RichText::new(text).size(12.5).color(p.muted)).sense(Sense::click());
            if ui
                .add_sized([54.0, 20.0], label)
                .on_hover_text("Time left or total length")
                .clicked()
            {
                app.settings.show_remaining = !app.settings.show_remaining;
            }
        } else {
            ui.label(RichText::new("Live").family(strong()).size(12.5).color(p.accent));
        }
    });
    // Only seek when the pointer has really moved somewhere new.
    if let Some(target) = target
        && (target - position).abs() > 0.25
    {
        app.seek_to(target);
    }
}

fn volume(app: &mut App, ui: &mut Ui, slider: bool) {
    let p = app.palette;
    if app.player.is_none() {
        return;
    }
    let (level, muted) = app.level();
    // Laid out right to left: slider, speaker, then the percentage, which only shows
    // for a moment after a change and so sits where its empty space isn't noticed.
    if slider {
        let (_, value) = track(
            ui,
            &p,
            "Volume",
            if muted { 0.0 } else { level as f32 },
            92.0,
            6.0,
        );
        if let Some(value) = value {
            app.set_volume(f64::from(value));
        }
    }
    let icon = if muted || level <= 0.0 {
        icons::MUTED
    } else {
        icons::VOLUME
    };
    if IconButton::new(icon, if muted { "Unmute (M)" } else { "Mute (M)" })
        .show(ui, &p)
        .clicked()
    {
        app.toggle_mute();
    }
    if slider {
        let showing = Instant::now() < app.volume_shown_until;
        let text = if showing {
            format!("{:.0}%", level * 100.0)
        } else {
            String::new()
        };
        ui.add_sized(
            [38.0, 20.0],
            egui::Label::new(RichText::new(text).size(12.0).color(p.muted)),
        );
        if showing {
            ui.ctx()
                .request_repaint_after(app.volume_shown_until.saturating_duration_since(Instant::now()));
        }
    }
}

fn transport(app: &mut App, ui: &mut Ui, full: bool) {
    let p = app.palette;
    let Some(player) = &app.player else { return };
    let has_next = player.has_next();
    let now = app.now();
    let seekable = now.duration > 0.0;
    let skip = app.settings.skip_seconds;
    if IconButton::new(icons::PREVIOUS, "Previous (P)")
        .show(ui, &p)
        .clicked()
    {
        app.previous_item();
    }
    if full {
        let back = IconButton::new(icons::BACK, format!("Back {skip:.0} seconds (Left)"));
        if back
            .needs(seekable, "not for live streams")
            .show(ui, &p)
            .clicked()
        {
            app.skip(-skip);
        }
    }
    if play_button(ui, &p, now.paused, if full { 46.0 } else { 36.0 }).clicked() {
        app.toggle_play();
    }
    if full {
        let forward = IconButton::new(icons::FORWARD, format!("Forward {skip:.0} seconds (Right)"));
        if forward
            .needs(seekable, "not for live streams")
            .show(ui, &p)
            .clicked()
        {
            app.skip(skip);
        }
    }
    if IconButton::new(icons::NEXT, "Next (N)")
        .needs(has_next, "add more to the queue first")
        .show(ui, &p)
        .clicked()
    {
        app.next_item();
    }
}

/// How wide [`transport`] comes out: its buttons and the gaps between them.
fn transport_width(full: bool) -> f32 {
    if full {
        4.0 * 34.0 + 46.0 + 4.0 * GAP
    } else {
        2.0 * 34.0 + 36.0 + 2.0 * GAP
    }
}

/// A part of a bar with its own direction.
fn part(ui: &mut Ui, rect: egui::Rect, layout: Layout) -> Ui {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout));
    child.spacing_mut().item_spacing.x = GAP;
    child
}

/// Puts play / pause and its neighbors exactly in the middle of `bar`, whatever is on
/// either side. Returns the room left over on each side.
fn centered_transport(app: &mut App, ui: &mut Ui, bar: egui::Rect, full: bool) -> f32 {
    let width = transport_width(full);
    let middle = egui::Rect::from_center_size(bar.center(), vec2(width, bar.height()));
    let mut child = part(ui, middle, Layout::left_to_right(Align::Center));
    transport(app, &mut child, full);
    ((bar.width() - width) / 2.0 - 2.0 * GAP).max(0.0)
}

/// A tool on one side of the full bar.
#[derive(Clone, Copy)]
enum Tool {
    Subtitles,
    Tracks,
    Speed,
    Adjust,
    AsAudio,
    Sleep,
    Snapshot,
}

/// In the order they're shown; a narrow window keeps those with the lowest ranks.
const TOOLS: [(Tool, usize); 7] = [
    (Tool::Subtitles, 0),
    (Tool::Tracks, 2),
    (Tool::Speed, 3),
    (Tool::Adjust, 1),
    (Tool::AsAudio, 4),
    (Tool::Sleep, 5),
    (Tool::Snapshot, 6),
];

fn tool(app: &mut App, ui: &mut Ui, which: Tool) {
    let p = app.palette;
    let Some(player) = &app.player else { return };
    let status = &player.status;
    let (has_video, has_picture) = (status.has_video(), status.has_picture());
    let has_video_track = status.tracks_of("video").any(|t| !t.cover);
    match which {
        Tool::Subtitles => {
            let b = IconButton::new(icons::SUBTITLES, "Subtitles")
                .needs(has_video, "play a video first")
                .show(ui, &p);
            menus::from(app, &b, menus::subtitles);
        }
        Tool::Tracks => {
            let b = IconButton::new(icons::TRACKS, "Audio track").show(ui, &p);
            menus::from(app, &b, menus::audio);
        }
        Tool::Speed => {
            let b = IconButton::new(icons::SPEED, "Speed").show(ui, &p);
            menus::from(app, &b, menus::speed);
        }
        Tool::Adjust => {
            let b = IconButton::new(icons::SLIDERS, "Equalizer and picture")
                .active(app.settings.eq_on)
                .show(ui, &p);
            menus::from(app, &b, menus::adjust);
        }
        Tool::AsAudio => {
            let tip = if app.audio_only {
                "Show the picture"
            } else {
                "Play as audio"
            };
            let b = IconButton::new(icons::HEADPHONES, tip)
                .active(app.audio_only)
                .needs(has_video_track || has_picture, "play a video first")
                .show(ui, &p);
            if b.clicked() {
                let on = !app.audio_only;
                app.set_audio_only(on);
            }
        }
        Tool::Sleep => {
            let b = IconButton::new(icons::MOON, "Sleep timer")
                .active(app.sleep.is_some())
                .show(ui, &p);
            menus::from(app, &b, menus::sleep);
        }
        Tool::Snapshot => {
            let b = IconButton::new(icons::CAMERA, "Snapshot (S)")
                .needs(has_video, "play a video first")
                .show(ui, &p);
            if b.clicked() {
                app.snapshot();
            }
        }
    }
}

/// The full bar: seek row on top, then tools, transport and volume.
pub fn full(app: &mut App, ui: &mut Ui) {
    let p = app.palette;
    seek_row(app, ui);
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 48.0), Sense::hover());
    if app.player.is_none() {
        return;
    }
    let side = centered_transport(app, ui, rect, width >= 520.0);
    // How many buttons fit beside the transport.
    let fits = ((side + GAP) / (34.0 + GAP)).floor() as usize;

    let mut left = part(
        ui,
        rect.with_max_x(rect.left() + side),
        Layout::left_to_right(Align::Center),
    );
    for (which, rank) in TOOLS {
        if rank < fits {
            tool(app, &mut left, which);
        }
    }

    let mut right = part(
        ui,
        rect.with_min_x(rect.right() - side),
        Layout::right_to_left(Align::Center),
    );
    let full_screen = is_fullscreen(ui.ctx());
    let (icon, tip) = if full_screen {
        (icons::SHRINK, "Leave fullscreen (F)")
    } else {
        (icons::EXPAND, "Fullscreen (F)")
    };
    if IconButton::new(icon, tip).show(&mut right, &p).clicked() {
        app.toggle_fullscreen(right.ctx());
    }
    // Fullscreen, speaker, cast, mini player and queue; then the slider if there's
    // still room for it and its percentage.
    let slider = side >= 5.0 * (34.0 + GAP) + 92.0 + 38.0 + 2.0 * GAP;
    volume(app, &mut right, slider);
    if fits >= 3 {
        let b = IconButton::new(icons::CAST, "Play on a TV or speaker")
            .active(app.cast.is_some())
            .show(&mut right, &p);
        menus::from(app, &b, menus::cast);
    }
    if fits >= 4 {
        let tip = format!("Mini player (Ctrl+M). {}", mini::keep_on_top_hint());
        if IconButton::new(icons::MINI, tip).show(&mut right, &p).clicked() {
            app.toggle_mini(right.ctx());
        }
    }
    if fits >= 5 {
        let b = IconButton::new(icons::QUEUE, "Queue (F9)")
            .active(app.settings.queue_open)
            .show(&mut right, &p);
        if b.clicked() {
            app.settings.queue_open = !app.settings.queue_open;
        }
    }
}

/// The one-row bar: play, the seek bar and a few buttons.
pub fn minimal(app: &mut App, ui: &mut Ui) {
    let p = app.palette;
    if app.player.is_none() {
        return;
    }
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 36.0), Sense::hover());
    let mut row = part(ui, rect, Layout::right_to_left(Align::Center));
    let full_screen = is_fullscreen(row.ctx());
    let (icon, tip) = if full_screen {
        (icons::SHRINK, "Leave fullscreen (F)")
    } else {
        (icons::EXPAND, "Fullscreen (F)")
    };
    if IconButton::new(icon, tip).show(&mut row, &p).clicked() {
        app.toggle_fullscreen(row.ctx());
    }
    volume(app, &mut row, false);
    if width >= 520.0 {
        let b = IconButton::new(icons::QUEUE, "Queue (F9)")
            .active(app.settings.queue_open)
            .show(&mut row, &p);
        if b.clicked() {
            app.settings.queue_open = !app.settings.queue_open;
        }
        tool(app, &mut row, Tool::Subtitles);
        tool(app, &mut row, Tool::Tracks);
    }
    if width >= 700.0 {
        let b = IconButton::new(icons::CAST, "Play on a TV or speaker")
            .active(app.cast.is_some())
            .show(&mut row, &p);
        menus::from(app, &b, menus::cast);
        let tip = format!("Mini player (Ctrl+M). {}", mini::keep_on_top_hint());
        if IconButton::new(icons::MINI, tip).show(&mut row, &p).clicked() {
            app.toggle_mini(row.ctx());
        }
    }
    // Play first, then the seek bar in whatever is left.
    let left = row.available_rect_before_wrap();
    let mut start = part(ui, left, Layout::left_to_right(Align::Center));
    let paused = app.now().paused;
    if play_button(&mut start, &p, paused, 32.0).clicked() {
        app.toggle_play();
    }
    let seek = start.available_rect_before_wrap();
    let mut middle = part(ui, seek, Layout::left_to_right(Align::Center));
    seek_row(app, &mut middle);
}

/// The bar under the library while something plays: a small live picture, the title,
/// and the main buttons.
pub fn slim(app: &mut App, ui: &mut Ui) {
    let p = app.palette;
    seek_row(app, ui);
    let Some(player) = &app.player else { return };
    let title = match &app.cast {
        Some(cast) => format!("{} · on {}", player.status.heading(), cast.session.device.name),
        None => player.status.heading(),
    };
    let location = player.status.location.clone();
    let here = app.cast.is_none() && !app.audio_only;
    let drawn = player.status.has_picture() && here;
    // Cover art is square; moving pictures are wide.
    let wide = player.status.has_video() && here;
    let idle_icon = if player.is_tuned() {
        icons::TV
    } else {
        icons::MUSIC
    };
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
    let side = centered_transport(app, ui, bar, false);

    let mut left = part(
        ui,
        bar.with_max_x(bar.left() + side),
        Layout::left_to_right(Align::Center),
    );
    // The picture shrinks rather than disappear: mpv expects somewhere to draw.
    let thumb_width = side.clamp(24.0, if wide { 80.0 } else { 45.0 });
    let height = if wide {
        thumb_width * 9.0 / 16.0
    } else {
        thumb_width
    };
    let (thumb, response) = left.allocate_exact_size(vec2(thumb_width, height), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Now playing"));
    left.painter().rect_filled(thumb, 6.0, egui::Color32::BLACK);
    match &app.video {
        Some(video) if drawn => video.show(&left, thumb),
        _ => picture(app, &left, thumb, &location, idle_icon, 6),
    }
    let mut open = response.on_hover_text("Now playing").clicked();
    let room = side - thumb_width - 2.0 * GAP;
    if room > 30.0 {
        left.add_space(GAP);
        let (spot, response) = left.allocate_exact_size(vec2(room, bar.height()), Sense::click());
        clipped_text(&left, spot.left_center(), room, &title, 14.5, p.window_fg);
        open |= response.on_hover_text(title.as_str()).clicked();
    }

    let mut right = part(
        ui,
        bar.with_min_x(bar.right() - side),
        Layout::right_to_left(Align::Center),
    );
    if IconButton::new(icons::CLOSE, "Stop and clear the queue")
        .show(&mut right, &p)
        .clicked()
    {
        app.stop_all();
    }
    if side >= 34.0 * 3.0 + 2.0 * GAP {
        let b = IconButton::new(icons::CAST, "Play on a TV or speaker")
            .active(app.cast.is_some())
            .show(&mut right, &p);
        menus::from(app, &b, menus::cast);
    }
    if side >= 34.0 * 4.0 + 3.0 * GAP {
        let tip = format!("Mini player (Ctrl+M). {}", mini::keep_on_top_hint());
        if IconButton::new(icons::MINI, tip).show(&mut right, &p).clicked() {
            app.toggle_mini(right.ctx());
        }
    }
    if side >= 34.0 * 2.0 + GAP {
        volume(app, &mut right, side >= 310.0);
    }
    if open {
        app.go(Page::Playing);
    }
}
