//! Videos, folders and playlists, as a grid of pictures or a list.

use std::path::{Path, PathBuf};
use std::time::Duration;

use eframe::egui::{self, Align, Layout, RichText, Ui, vec2};
use fireside_core::media::{self, Kind};
use sedge_theme::{display, icons};

use super::cards::{Action, Row, caption, grid, item_menu, media_row, perform, picture};
use super::widgets::IconButton;
use crate::app::{App, Page};

/// A shown file: its place in the unfiltered list, name and location.
struct File {
    original: usize,
    name: String,
    location: String,
}

fn icon_for(location: &str) -> icons::Icon {
    match media::kind(location) {
        Some(Kind::Audio) => icons::MUSIC,
        Some(Kind::Playlist) => icons::LIST,
        _ => icons::FILM,
    }
}

fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

pub fn show(app: &mut App, ui: &mut Ui, title: &str, folder: Option<&Path>) {
    let p = app.palette;
    let page = app.page.clone();
    let playlist = matches!(page, Page::Playlist(_));
    let as_grid = !playlist && app.settings.folder_view != "list";
    let needle = app.search.to_lowercase();
    let folders: Vec<PathBuf> = app
        .contents
        .folders
        .iter()
        .filter(|f| name_of(f).to_lowercase().contains(&needle))
        .cloned()
        .collect();
    let files: Vec<File> = app
        .contents
        .files
        .iter()
        .enumerate()
        .map(|(original, location)| File {
            original,
            name: media::title_for(location),
            location: location.clone(),
        })
        .filter(|f| f.name.to_lowercase().contains(&needle))
        .collect();
    let shown: Vec<String> = files.iter().map(|f| f.location.clone()).collect();
    let mut action = None;

    ui.horizontal(|ui| {
        if let Some(folder) = folder {
            let parent = folder.parent().filter(|p| !p.as_os_str().is_empty());
            let up = IconButton::new(icons::UP, "Up one folder").needs(parent.is_some(), "this is the top");
            if up.show(ui, &p).clicked() {
                action = parent.map(|p| Action::Go(Page::Folder(p.to_path_buf())));
            }
        }
        let room = (ui.available_width() - 372.0).max(60.0);
        ui.allocate_ui(vec2(room, 34.0), |ui| {
            ui.set_width(room);
            ui.add(egui::Label::new(RichText::new(title).family(display()).size(24.0)).truncate());
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if IconButton::new(icons::REFRESH, "Look again")
                .show(ui, &p)
                .clicked()
            {
                app.look_again();
            }
            if !playlist {
                let (icon, tip) = if as_grid {
                    (icons::LIST, "Show as a list")
                } else {
                    (icons::GRID, "Show as a grid")
                };
                if IconButton::new(icon, tip).show(ui, &p).clicked() {
                    app.settings.folder_view = if as_grid { "list" } else { "grid" }.into();
                }
            }
            if let Some(folder) = folder {
                let starred = app.is_favorite(folder);
                let (icon, tip) = if starred {
                    (icons::STARRED, "Remove from favorites")
                } else {
                    (icons::STAR, "Add to favorites")
                };
                if IconButton::new(icon, tip).active(starred).show(ui, &p).clicked() {
                    app.toggle_favorite(folder);
                }
            }
            if IconButton::new(icons::PLUS, "Add all of these to the queue")
                .needs(!shown.is_empty(), "there's nothing listed")
                .show(ui, &p)
                .clicked()
            {
                action = Some(Action::Enqueue(shown.clone()));
            }
            if IconButton::new(icons::PLAY, "Play all of these")
                .needs(!shown.is_empty(), "there's nothing listed")
                .show(ui, &p)
                .clicked()
            {
                action = Some(Action::Play(0));
            }
            ui.add(
                egui::TextEdit::singleline(&mut app.search)
                    .hint_text("Search")
                    .desired_width(150.0),
            );
        });
    });
    ui.add_space(8.0);

    if app.contents.loading {
        ui.spinner();
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    } else if let Some(problem) = &app.contents.problem {
        ui.label(RichText::new(problem).color(p.muted));
    } else if folders.is_empty() && files.is_empty() {
        let text = if !needle.is_empty() {
            "Nothing matches that search."
        } else if playlist {
            "This playlist is empty. Right-click a song or video and choose Add to playlist."
        } else {
            "There's nothing to play here."
        };
        ui.label(RichText::new(text).color(p.muted));
    }

    let current = app
        .player
        .as_ref()
        .map(|p| p.status.location.clone())
        .unwrap_or_default();
    let total = folders.len() + files.len();
    let id = format!("{page:?}");
    // In the video library, the folder a file is in says more than its whole path.
    let place = |location: &str| {
        Path::new(location)
            .parent()
            .filter(|_| page == Page::Videos)
            .map(name_of)
            .unwrap_or_default()
    };

    if as_grid {
        grid(
            ui,
            &id,
            total,
            168.0,
            0.6,
            46.0,
            |ui, index, rect, art, response| {
                if let Some(sub) = folders.get(index) {
                    let name = name_of(sub);
                    picture(app, ui, art, &sub.to_string_lossy(), icons::FOLDER, 10);
                    caption(app, ui, (rect, art), &response, (&name, "Folder"), false);
                    if response.on_hover_text(name).clicked() {
                        action = Some(Action::Go(Page::Folder(sub.clone())));
                    }
                    return;
                }
                let at = index - folders.len();
                let file = &files[at];
                picture(app, ui, art, &file.location, icon_for(&file.location), 10);
                caption(
                    app,
                    ui,
                    (rect, art),
                    &response,
                    (&file.name, &place(&file.location)),
                    file.location == current,
                );
                response.context_menu(|ui| item_menu(app, ui, &file.location, at, &mut action));
                if response.on_hover_text(file.name.as_str()).clicked() {
                    action = Some(Action::Play(at));
                }
            },
        );
    } else {
        egui::ScrollArea::vertical()
            .id_salt(&id)
            .auto_shrink(false)
            .show_rows(ui, 44.0, total, |ui, range| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for index in range {
                    if let Some(sub) = folders.get(index) {
                        let location = sub.to_string_lossy();
                        let row = Row {
                            location: &location,
                            logo: None,
                            icon: icons::FOLDER,
                            art: vec2(56.0, 34.0),
                            round: false,
                            title: &name_of(sub),
                            detail: "",
                            note: "Folder",
                            current: false,
                        };
                        if media_row(app, ui, 44.0, row).clicked() {
                            action = Some(Action::Go(Page::Folder(sub.clone())));
                        }
                        continue;
                    }
                    let at = index - folders.len();
                    let file = &files[at];
                    let row = Row {
                        location: &file.location,
                        logo: None,
                        icon: icon_for(&file.location),
                        art: vec2(56.0, 34.0),
                        round: false,
                        title: &file.name,
                        detail: "",
                        note: &place(&file.location),
                        current: file.location == current,
                    };
                    let response = media_row(app, ui, 44.0, row);
                    response.context_menu(|ui| {
                        item_menu(app, ui, &file.location, at, &mut action);
                        if playlist && ui.button("Remove from this playlist").clicked() {
                            action = Some(Action::Remove(file.original));
                            ui.close();
                        }
                    });
                    if response.clicked() {
                        action = Some(Action::Play(at));
                    }
                }
            });
    }

    if let Some(action) = action {
        perform(app, &shown, action);
    }
}
