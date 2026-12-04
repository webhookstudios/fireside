//! The mini player: the window shrunk to the picture (or cover art) and the play buttons.

use eframe::egui::{
    self, Align, CentralPanel, Color32, Frame, Layout, Rect, Sense, Ui, Vec2, ViewportCommand, vec2,
};
use sedge_theme::icons;

use super::cards::picture;
use super::widgets::{IconButton, clipped_text, fade, play_button};
use crate::app::App;

/// Said where the system won't let an app raise itself.
pub fn keep_on_top_hint() -> &'static str {
    if cfg!(target_os = "linux") {
        "To keep it above other windows, right-click its title bar and choose Always on Top."
    } else {
        "It stays above other windows."
    }
}

fn buttons(app: &mut App, ui: &mut Ui, p: &sedge_theme::Palette) {
    ui.spacing_mut().item_spacing.x = 4.0;
    let paused = app.now().paused;
    let has_next = app.player.as_ref().is_some_and(|p| p.has_next());
    if IconButton::new(icons::PREVIOUS, "Previous (P)")
        .show(ui, p)
        .clicked()
    {
        app.previous_item();
    }
    if play_button(ui, p, paused, 38.0).clicked() {
        app.toggle_play();
    }
    if IconButton::new(icons::NEXT, "Next (N)")
        .needs(has_next, "add more to the queue first")
        .show(ui, p)
        .clicked()
    {
        app.next_item();
    }
}

fn progress(app: &App, ui: &Ui, line: Rect, p: &sedge_theme::Palette) {
    let now = app.now();
    ui.painter().rect_filled(line, 2.0, fade(p.window_fg, 60));
    if now.duration > 0.0 {
        let done = (now.position / now.duration).clamp(0.0, 1.0) as f32;
        ui.painter()
            .rect_filled(line.with_max_x(line.left() + line.width() * done), 2.0, p.accent);
    }
}

/// Lets the window be dragged by its picture, and double-clicked back to full size.
fn handle(app: &mut App, ui: &Ui, response: &egui::Response) {
    if response.double_clicked() {
        app.leave_mini(ui.ctx());
    } else if response.drag_started() {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
}

pub fn draw(app: &mut App, ui: &mut Ui) {
    let p = app.palette;
    let video = app
        .player
        .as_ref()
        .is_some_and(|p| p.status.has_video() && !app.audio_only && app.cast.is_none());
    let back_tip = "Back to the full window (Ctrl+M)";
    CentralPanel::default()
        .frame(Frame::new().fill(if video { Color32::BLACK } else { p.window_bg }))
        .show(ui, |ui| {
            let rect = ui.available_rect_before_wrap();
            let response = ui.allocate_rect(rect, Sense::click_and_drag());
            handle(app, ui, &response);
            if video {
                if let Some(output) = &app.video {
                    output.show(ui, rect);
                }
                let over = ui.rect_contains_pointer(rect);
                if !over && !app.now().paused {
                    return;
                }
                let strip = rect.with_min_y(rect.bottom() - 58.0);
                ui.painter().rect_filled(strip, 0.0, fade(p.popover_bg, 225));
                progress(app, ui, strip.with_max_y(strip.top() + 3.0), &p);
                let middle = Rect::from_center_size(strip.center(), vec2(34.0 * 2.0 + 38.0 + 8.0, 40.0));
                let mut row = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(middle)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                buttons(app, &mut row, &p);
                let corner =
                    Rect::from_min_size(strip.right_center() + vec2(-42.0, -17.0), Vec2::splat(34.0));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(corner));
                if IconButton::new(icons::EXPAND, back_tip)
                    .show(&mut child, &p)
                    .clicked()
                {
                    app.leave_mini(child.ctx());
                }
                return;
            }
            let inner = rect.shrink(10.0);
            let side = inner.height().min(inner.width() * 0.32);
            let art = Rect::from_min_size(inner.left_center() - vec2(0.0, side / 2.0), Vec2::splat(side));
            let (location, title, credit, tuned) = match &app.player {
                Some(player) => (
                    player.status.location.clone(),
                    player.status.heading(),
                    app.credit(&player.status.location),
                    player.is_tuned(),
                ),
                None => Default::default(),
            };
            let credit = match &app.cast {
                Some(cast) => format!("On {}", cast.session.device.name),
                None => credit,
            };
            picture(
                app,
                ui,
                art,
                &location,
                if tuned { icons::TV } else { icons::MUSIC },
                10,
            );
            let column = inner.with_min_x(art.right() + 12.0);
            let room = column.width() - 36.0;
            clipped_text(
                ui,
                column.left_top() + vec2(0.0, 12.0),
                room,
                &title,
                15.0,
                p.window_fg,
            );
            clipped_text(
                ui,
                column.left_top() + vec2(0.0, 32.0),
                column.width(),
                &credit,
                12.0,
                p.muted,
            );
            let corner = Rect::from_min_size(column.right_top() + vec2(-30.0, -2.0), Vec2::splat(30.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(corner));
            if IconButton::new(icons::EXPAND, back_tip)
                .size(30.0)
                .show(&mut child, &p)
                .clicked()
            {
                app.leave_mini(child.ctx());
            }
            let line = Rect::from_min_size(column.left_top() + vec2(0.0, 46.0), vec2(column.width(), 3.0));
            progress(app, ui, line, &p);
            let under = column.with_min_y(line.bottom() + 6.0);
            let mut row = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(under)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            buttons(app, &mut row, &p);
            let muted = app.level().1;
            let icon = if muted { icons::MUTED } else { icons::VOLUME };
            if IconButton::new(icon, if muted { "Unmute (M)" } else { "Mute (M)" })
                .show(&mut row, &p)
                .clicked()
            {
                app.toggle_mute();
            }
        });
}
