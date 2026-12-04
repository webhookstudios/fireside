//! Pictures, grids, rows with pictures, and what can be done with an item.

use std::path::PathBuf;

use eframe::egui::{
    self, Align2, CornerRadius, FontId, Rect, Response, Role, Sense, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use fireside_core::media::{self, Kind};
use sedge_theme::icons::Icon;

use super::widgets::{clipped_text, fade};
use crate::app::{App, Dialog, Page};

const GAP: f32 = 14.0;

/// Paints the picture for `location` into `rect`, or `icon` on a tinted ground while
/// there is none. A picture shaped much like the space fills it; others are shown whole.
pub fn picture(app: &mut App, ui: &Ui, rect: Rect, location: &str, icon: Icon, radius: u8) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let p = app.palette;
    let texture = app.thumbs.get(location);
    let corners = CornerRadius::same(radius);
    let Some(texture) = texture else {
        ui.painter().rect_filled(rect, corners, fade(p.accent_bg, 55));
        icon.paint(ui, rect, (rect.height() * 0.42).min(36.0), p.window_fg);
        return;
    };
    let size = texture.resolution_vec2();
    let (have, want) = (size.x / size.y.max(1.0), rect.width() / rect.height().max(1.0));
    let alike = (have / want).max(want / have) < 1.45;
    if alike {
        // Crop the long side.
        let uv = if have > want {
            let side = want / have;
            Rect::from_min_max(pos2((1.0 - side) / 2.0, 0.0), pos2((1.0 + side) / 2.0, 1.0))
        } else {
            let side = have / want;
            Rect::from_min_max(pos2(0.0, (1.0 - side) / 2.0), pos2(1.0, (1.0 + side) / 2.0))
        };
        egui::Image::new(&texture)
            .uv(uv)
            .corner_radius(corners)
            .paint_at(ui, rect);
    } else {
        ui.painter().rect_filled(rect, corners, fade(p.accent_bg, 55));
        let scale = (rect.width() / size.x).min(rect.height() / size.y);
        egui::Image::new(&texture)
            .corner_radius(if have < want { 0 } else { radius })
            .paint_at(ui, Rect::from_center_size(rect.center(), size * scale));
    }
}

/// A scrolling grid of cards that fill the width. `card` draws item `index` in its
/// place; the picture is the top `shape` (height over width) of it.
pub fn grid(
    ui: &mut Ui,
    id: &str,
    count: usize,
    narrowest: f32,
    shape: f32,
    words: f32,
    mut card: impl FnMut(&mut Ui, usize, Rect, Rect, Response),
) {
    let room = (ui.available_width() - 10.0).max(narrowest);
    let columns = (((room + GAP) / (narrowest + GAP)).floor() as usize).max(1);
    let width = ((room - GAP * (columns - 1) as f32) / columns as f32).floor();
    let height = (width * shape).round() + words;
    let rows = count.div_ceil(columns);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(GAP);
        egui::ScrollArea::vertical()
            .id_salt(id)
            .auto_shrink(false)
            .show_rows(ui, height, rows, |ui, range| {
                for line in range {
                    ui.horizontal(|ui| {
                        for index in (line * columns..count).take(columns) {
                            let (rect, response) =
                                ui.allocate_exact_size(vec2(width, height), Sense::click());
                            let art = Rect::from_min_size(rect.min, vec2(width, height - words));
                            card(ui, index, rect, art, response);
                        }
                    });
                }
            });
    });
}

/// The title (and a quieter second line) under a card's picture, with its hover and
/// "playing now" marks.
pub fn caption(
    app: &App,
    ui: &Ui,
    (rect, art): (Rect, Rect),
    response: &Response,
    (title, note): (&str, &str),
    current: bool,
) {
    let p = app.palette;
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, current, title));
    if response.hovered() || response.has_focus() || current {
        let color = if current { p.accent } else { fade(p.window_fg, 120) };
        ui.painter().rect_stroke(
            art,
            CornerRadius::same(10),
            egui::Stroke::new(2.0, color),
            egui::StrokeKind::Outside,
        );
    }
    let color = if current { p.accent } else { p.window_fg };
    clipped_text(
        ui,
        art.left_bottom() + vec2(1.0, 15.0),
        rect.width(),
        title,
        14.0,
        color,
    );
    if !note.is_empty() {
        clipped_text(
            ui,
            art.left_bottom() + vec2(1.0, 33.0),
            rect.width(),
            note,
            12.0,
            p.muted,
        );
    }
}

pub struct Row<'a> {
    pub location: &'a str,
    /// For channels: the logo's address, perhaps empty. Room is left at the end for a
    /// star.
    pub logo: Option<&'a str>,
    pub icon: Icon,
    /// The size of the picture; zero width for none.
    pub art: Vec2,
    pub round: bool,
    pub title: &'a str,
    pub detail: &'a str,
    pub note: &'a str,
    pub current: bool,
}

/// A full-width row with a small picture, one or two lines of text and a note.
pub fn media_row(app: &mut App, ui: &mut Ui, height: f32, row: Row<'_>) -> Response {
    let p = app.palette;
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, row.current, row.title));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    if row.current {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(9), fade(p.accent_bg, 60));
    } else if response.hovered() || response.has_focus() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(9), fade(p.window_fg, 20));
    }
    let mut left = rect.left() + 8.0;
    if row.art.x > 0.0 {
        let art = Rect::from_min_size(pos2(left, rect.center().y - row.art.y / 2.0), row.art);
        let radius = if row.round { (row.art.y / 2.0) as u8 } else { 6 };
        let logo = row.logo.filter(|l| !l.is_empty() && app.settings.channel_logos);
        match logo.and_then(|l| app.thumbs.logo(l, row.location)) {
            Some(texture) => {
                // Many logos are dark on nothing, so they get a light card.
                ui.painter()
                    .rect_filled(art, CornerRadius::same(radius), egui::Color32::from_gray(232));
                let space = art.shrink(3.0);
                let size = texture.resolution_vec2();
                let scale = (space.width() / size.x).min(space.height() / size.y);
                egui::Image::new(&texture).paint_at(ui, Rect::from_center_size(art.center(), size * scale));
            }
            None => picture(app, ui, art, row.location, row.icon, radius),
        }
        left = art.right() + 12.0;
    }
    let mut right = rect.right() - if row.logo.is_some() { 48.0 } else { 10.0 };
    if !row.note.is_empty() {
        let used = ui.painter().text(
            pos2(right, rect.center().y),
            Align2::RIGHT_CENTER,
            row.note,
            FontId::proportional(12.0),
            p.muted,
        );
        right = used.left() - 12.0;
    }
    let color = if row.current { p.accent } else { p.window_fg };
    let width = right - left;
    if row.detail.is_empty() {
        clipped_text(ui, pos2(left, rect.center().y), width, row.title, 14.5, color);
    } else {
        clipped_text(
            ui,
            pos2(left, rect.center().y - 9.0),
            width,
            row.title,
            14.5,
            color,
        );
        clipped_text(
            ui,
            pos2(left, rect.center().y + 10.0),
            width,
            row.detail,
            12.0,
            p.muted,
        );
    }
    response
}

/// What someone can ask for from a list of items.
pub enum Action {
    /// Play the listed items, starting here.
    Play(usize),
    Shuffle,
    AsAudio(usize),
    Enqueue(Vec<String>),
    AddTo(PathBuf, Vec<String>),
    NewList(Vec<String>),
    Remove(usize),
    Go(Page),
}

/// The right-click menu for one playable item. `at` is its place in the list.
pub fn item_menu(app: &App, ui: &mut Ui, location: &str, at: usize, action: &mut Option<Action>) {
    if ui.button("Play").clicked() {
        *action = Some(Action::Play(at));
        ui.close();
    }
    if media::kind(location) == Some(Kind::Video) && ui.button("Play as audio").clicked() {
        *action = Some(Action::AsAudio(at));
        ui.close();
    }
    if ui.button("Add to the queue").clicked() {
        *action = Some(Action::Enqueue(vec![location.to_string()]));
        ui.close();
    }
    ui.menu_button("Add to playlist", |ui| {
        for (list, path) in &app.playlists {
            if ui.button(list).clicked() {
                *action = Some(Action::AddTo(path.clone(), vec![location.to_string()]));
                ui.close();
            }
        }
        if ui.button("New playlist…").clicked() {
            *action = Some(Action::NewList(vec![location.to_string()]));
            ui.close();
        }
    });
}

/// Carries out an action on the `shown` items. Music keeps you where you are while it
/// plays; a video takes over the window.
pub fn perform(app: &mut App, shown: &[String], action: Action) {
    let watch = |at: usize| shown.get(at).is_some_and(|l| media::kind(l) != Some(Kind::Audio));
    match action {
        Action::Play(at) => app.play(shown, at, watch(at)),
        Action::Shuffle => {
            let mixed = app.shuffle_of(shown);
            let show = mixed.first().is_some_and(|l| media::kind(l) != Some(Kind::Audio));
            app.play(&mixed, 0, show);
        }
        Action::AsAudio(at) => app.open_as_audio(shown, at),
        Action::Enqueue(items) => app.enqueue(&items),
        Action::AddTo(path, items) => app.add_to_playlist(&path, &items),
        Action::NewList(items) => {
            app.dialog = Some(Dialog::NewPlaylist {
                name: String::new(),
                items,
            });
        }
        Action::Remove(index) => {
            if let Page::Playlist(path) = app.page.clone() {
                app.remove_from_playlist(&path, index);
            }
        }
        Action::Go(page) => app.go(page),
    }
}
