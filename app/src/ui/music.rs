//! The music library: songs, albums and artists, and a page for each album and artist.

use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, Align, Layout, RichText, Role, Sense, Ui, Vec2, WidgetInfo, vec2};
use fireside_core::media::clock;
use fireside_core::music::{Album, Library};
use sedge_theme::{display, icons, strong};

use super::cards::{Action, Row, caption, grid, item_menu, media_row, perform, picture};
use super::widgets::{IconButton, primary, secondary};
use crate::app::{App, MusicTab, Page};

fn counted(n: usize, one: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {one}s")
    }
}

fn length(seconds: f64) -> String {
    if seconds > 0.0 {
        clock(seconds)
    } else {
        String::new()
    }
}

fn current(app: &App) -> String {
    app.player
        .as_ref()
        .map(|p| p.status.location.clone())
        .unwrap_or_default()
}

/// What to show instead while there's no library yet. Returns the library once there is.
fn ready(app: &mut App, ui: &mut Ui) -> Option<Arc<Library>> {
    let p = app.palette;
    match (&app.music, app.music_progress) {
        (Some(library), _) => return Some(library.clone()),
        (None, Some((done, total))) => {
            ui.horizontal(|ui| {
                ui.spinner();
                let text = if total == 0 {
                    "Looking for music…".to_string()
                } else {
                    format!("Reading song {} of {total}", done + 1)
                };
                ui.label(RichText::new(text).color(p.muted));
            });
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        (None, None) => {
            ui.label(RichText::new("There's no folder for music on your computer yet.").color(p.muted));
        }
    }
    None
}

/// A page's heading, with a way back and the buttons for playing what's listed.
fn heading(app: &mut App, ui: &mut Ui, title: &str, back: Option<Page>, shown: &[String], search: bool) {
    let p = app.palette;
    let mut action = None;
    ui.horizontal(|ui| {
        if let Some(back) = back
            && IconButton::new(icons::UP, "Back").show(ui, &p).clicked()
        {
            action = Some(Action::Go(back));
        }
        let buttons = if search { 304.0 } else { 120.0 };
        let room = (ui.available_width() - buttons).max(60.0);
        ui.allocate_ui(vec2(room, 34.0), |ui| {
            ui.set_width(room);
            ui.add(egui::Label::new(RichText::new(title).family(display()).size(24.0)).truncate());
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if search
                && IconButton::new(icons::REFRESH, "Look for new music")
                    .show(ui, &p)
                    .clicked()
            {
                app.look_again();
            }
            if IconButton::new(icons::SHUFFLE, "Shuffle these")
                .needs(!shown.is_empty(), "there's nothing listed")
                .show(ui, &p)
                .clicked()
            {
                action = Some(Action::Shuffle);
            }
            if IconButton::new(icons::PLAY, "Play these")
                .needs(!shown.is_empty(), "there's nothing listed")
                .show(ui, &p)
                .clicked()
            {
                action = Some(Action::Play(0));
            }
            if search {
                ui.add(
                    egui::TextEdit::singleline(&mut app.search)
                        .hint_text("Search")
                        .desired_width(170.0),
                );
            }
        });
    });
    if let Some(action) = action {
        perform(app, shown, action);
    }
}

/// The right-click menu for a song, with the ways to its album and artist.
fn song_menu(
    app: &App,
    ui: &mut Ui,
    library: &Library,
    place: usize,
    at: usize,
    action: &mut Option<Action>,
) {
    let song = &library.songs[place];
    item_menu(app, ui, &song.location, at, action);
    ui.separator();
    if let Some(album) = library.album_of(&song.location)
        && app.page != Page::Album(album.key.clone())
        && ui.button("Go to album").clicked()
    {
        *action = Some(Action::Go(Page::Album(album.key.clone())));
        ui.close();
    }
    if ui.button("Go to artist").clicked() {
        *action = Some(Action::Go(Page::Artist(song.filed_under().to_string())));
        ui.close();
    }
}

fn album_cards(app: &mut App, ui: &mut Ui, library: &Library, albums: &[&Album], id: &str) {
    let playing = current(app);
    let mut action = None;
    grid(
        ui,
        id,
        albums.len(),
        138.0,
        1.0,
        46.0,
        |ui, index, rect, art, response| {
            let album = albums[index];
            let first = &library.songs[album.songs[0]].location;
            picture(app, ui, art, first, icons::MUSIC, 10);
            let holds = album.songs.iter().any(|&s| library.songs[s].location == playing);
            caption(
                app,
                ui,
                (rect, art),
                &response,
                (&album.title, &album.artist),
                holds,
            );
            response.context_menu(|ui| {
                if ui.button("Play").clicked() {
                    action = Some((album.songs.clone(), Action::Play(0)));
                    ui.close();
                }
                if ui.button("Add to the queue").clicked() {
                    action = Some((Vec::new(), Action::Enqueue(library.locations(&album.songs))));
                    ui.close();
                }
            });
            if response
                .on_hover_text(format!("{} · {}", album.title, album.artist))
                .clicked()
            {
                action = Some((Vec::new(), Action::Go(Page::Album(album.key.clone()))));
            }
        },
    );
    if let Some((places, action)) = action {
        perform(app, &library.locations(&places), action);
    }
}

pub fn main(app: &mut App, ui: &mut Ui) {
    let p = app.palette;
    let needle = app.search.to_lowercase();
    let library = app.music.clone();
    let songs: Vec<usize> = library.as_ref().map_or_else(Vec::new, |l| {
        (0..l.songs.len())
            .filter(|&i| l.songs[i].matches(&needle))
            .collect()
    });
    let shown = library.as_ref().map_or_else(Vec::new, |l| l.locations(&songs));
    heading(app, ui, "Music", None, &shown, true);
    ui.horizontal(|ui| {
        for (tab, name) in [
            (MusicTab::Songs, "Songs"),
            (MusicTab::Albums, "Albums"),
            (MusicTab::Artists, "Artists"),
        ] {
            let selected = app.music_tab == tab;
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
                app.music_tab = tab;
            }
        }
        if app.music.is_some() && app.music_progress.is_some() {
            ui.spinner();
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
    });
    ui.add_space(6.0);
    let Some(library) = ready(app, ui) else { return };
    if library.songs.is_empty() {
        ui.label(RichText::new("No music yet. Songs in your Music folder show up here.").color(p.muted));
        return;
    }
    if songs.is_empty() {
        ui.label(RichText::new("Nothing matches that search.").color(p.muted));
        return;
    }
    match app.music_tab {
        MusicTab::Songs => {
            let playing = current(app);
            let mut action = None;
            egui::ScrollArea::vertical()
                .id_salt("songs")
                .auto_shrink(false)
                .show_rows(ui, 48.0, songs.len(), |ui, range| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for at in range {
                        let place = songs[at];
                        let song = &library.songs[place];
                        let detail: Vec<&str> = [song.filed_under(), &song.album]
                            .into_iter()
                            .filter(|s| !s.is_empty())
                            .collect();
                        let row = Row {
                            location: &song.location,
                            logo: None,
                            icon: icons::MUSIC,
                            art: Vec2::splat(38.0),
                            round: false,
                            title: &song.title,
                            detail: &detail.join(" · "),
                            note: &length(song.duration),
                            current: song.location == playing,
                        };
                        let response = media_row(app, ui, 48.0, row);
                        response.context_menu(|ui| song_menu(app, ui, &library, place, at, &mut action));
                        if response.clicked() {
                            action = Some(Action::Play(at));
                        }
                    }
                });
            if let Some(action) = action {
                perform(app, &shown, action);
            }
        }
        MusicTab::Albums => {
            let albums: Vec<&Album> = library
                .albums
                .iter()
                .filter(|a| {
                    a.title.to_lowercase().contains(&needle) || a.artist.to_lowercase().contains(&needle)
                })
                .collect();
            if albums.is_empty() {
                ui.label(RichText::new("No album or artist matches that search.").color(p.muted));
            }
            album_cards(app, ui, &library, &albums, "albums");
        }
        MusicTab::Artists => {
            let artists: Vec<_> = library
                .artists
                .iter()
                .filter(|a| a.name.to_lowercase().contains(&needle))
                .collect();
            if artists.is_empty() {
                ui.label(RichText::new("No artist matches that search.").color(p.muted));
            }
            let mut open = None;
            egui::ScrollArea::vertical()
                .id_salt("artists")
                .auto_shrink(false)
                .show_rows(ui, 52.0, artists.len(), |ui, range| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for artist in &artists[range] {
                        let detail = format!(
                            "{} · {}",
                            counted(artist.albums.len(), "album"),
                            counted(artist.songs.len(), "song")
                        );
                        let row = Row {
                            location: &library.songs[artist.songs[0]].location,
                            logo: None,
                            icon: icons::MUSIC,
                            art: Vec2::splat(40.0),
                            round: true,
                            title: &artist.name,
                            detail: &detail,
                            note: "",
                            current: false,
                        };
                        if media_row(app, ui, 52.0, row).clicked() {
                            open = Some(artist.name.clone());
                        }
                    }
                });
            if let Some(name) = open {
                app.go(Page::Artist(name));
            }
        }
    }
}

fn gone(app: &mut App, ui: &mut Ui, what: &str) {
    let p = app.palette;
    heading(app, ui, what, Some(Page::Music), &[], false);
    ui.label(RichText::new("It isn't in your music folder anymore.").color(p.muted));
}

/// A line in an album's track list.
enum Line {
    Disc(u32),
    Song { place: usize, at: usize },
}

pub fn album(app: &mut App, ui: &mut Ui, key: &str) {
    let p = app.palette;
    let Some(library) = ready(app, ui) else { return };
    let Some(album) = library.album(key) else {
        gone(app, ui, "Album");
        return;
    };
    let shown = library.locations(&album.songs);
    let first = &shown[0];
    let mut action = None;
    let side = (ui.available_width() * 0.24).clamp(96.0, 168.0);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            if IconButton::new(icons::UP, "Back").show(ui, &p).clicked() {
                action = Some(Action::Go(app.album_back.clone()));
            }
        });
        let (art, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
        picture(app, ui, art, first, icons::MUSIC, 12);
        ui.add_space(8.0);
        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(RichText::new(&album.title).family(display()).size(24.0)).truncate());
            let artist = egui::Label::new(RichText::new(&album.artist).color(p.accent))
                .truncate()
                .sense(Sense::click());
            if library.artist(&album.artist).is_some() {
                if ui.add(artist).on_hover_text("Go to artist").clicked() {
                    action = Some(Action::Go(Page::Artist(album.artist.clone())));
                }
            } else {
                ui.label(RichText::new(&album.artist).color(p.muted));
            }
            let mut facts = Vec::new();
            if album.year > 0 {
                facts.push(album.year.to_string());
            }
            facts.push(counted(album.songs.len(), "song"));
            facts.extend(Some(length(library.duration(&album.songs))).filter(|l| !l.is_empty()));
            ui.label(RichText::new(facts.join(" · ")).size(12.5).color(p.muted));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if primary(ui, &p, "Play").clicked() {
                    action = Some(Action::Play(0));
                }
                if secondary(ui, "Shuffle").clicked() {
                    action = Some(Action::Shuffle);
                }
                if secondary(ui, "Add to queue").clicked() {
                    action = Some(Action::Enqueue(shown.clone()));
                }
            });
        });
    });
    ui.add_space(10.0);

    let several_discs = album.songs.iter().any(|&s| library.songs[s].disc > 1);
    let mut lines = Vec::new();
    let mut disc = None;
    for (at, &place) in album.songs.iter().enumerate() {
        let number = library.songs[place].disc.max(1);
        if several_discs && disc != Some(number) {
            lines.push(Line::Disc(number));
            disc = Some(number);
        }
        lines.push(Line::Song { place, at });
    }
    let playing = current(app);
    egui::ScrollArea::vertical()
        .id_salt(key)
        .auto_shrink(false)
        .show_rows(ui, 38.0, lines.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for line in &lines[range] {
                match *line {
                    Line::Disc(number) => {
                        let (rect, _) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
                        ui.painter().text(
                            rect.left_center() + vec2(8.0, 4.0),
                            egui::Align2::LEFT_CENTER,
                            format!("Disc {number}"),
                            egui::FontId::new(13.0, strong()),
                            p.muted,
                        );
                    }
                    Line::Song { place, at } => {
                        let song = &library.songs[place];
                        let title = if song.track > 0 {
                            format!("{}.  {}", song.track, song.title)
                        } else {
                            song.title.clone()
                        };
                        // Name the performer only where it isn't the album's.
                        let other = Some(song.artist.as_str())
                            .filter(|a| !a.eq_ignore_ascii_case(&album.artist))
                            .unwrap_or_default();
                        let mut note = vec![other.to_string(), length(song.duration)];
                        note.retain(|n| !n.is_empty());
                        let row = Row {
                            location: &song.location,
                            logo: None,
                            icon: icons::MUSIC,
                            art: Vec2::ZERO,
                            round: false,
                            title: &title,
                            detail: "",
                            note: &note.join("   "),
                            current: song.location == playing,
                        };
                        let response = media_row(app, ui, 38.0, row);
                        response.context_menu(|ui| song_menu(app, ui, &library, place, at, &mut action));
                        if response.clicked() {
                            action = Some(Action::Play(at));
                        }
                    }
                }
            }
        });
    if let Some(action) = action {
        perform(app, &shown, action);
    }
}

pub fn artist(app: &mut App, ui: &mut Ui, name: &str) {
    let p = app.palette;
    let Some(library) = ready(app, ui) else { return };
    let Some(artist) = library.artist(name) else {
        gone(app, ui, "Artist");
        return;
    };
    let shown = library.locations(&artist.songs);
    heading(app, ui, &artist.name, Some(Page::Music), &shown, false);
    let facts = format!(
        "{} · {}",
        counted(artist.albums.len(), "album"),
        counted(artist.songs.len(), "song")
    );
    ui.label(RichText::new(facts).size(12.5).color(p.muted));
    ui.add_space(8.0);
    let albums: Vec<&Album> = artist.albums.iter().map(|&a| &library.albums[a]).collect();
    album_cards(app, ui, &library, &albums, name);
}
