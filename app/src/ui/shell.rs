//! The window's frame: header, sidebar, queue, the bar below, dialogs and keys.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, CentralPanel, Frame, Id, Key, KeyboardShortcut, Layout, Margin, Modifiers, Panel,
    RichText, Ui, vec2,
};
use fireside_core::media;
use sedge_theme::{display, icons, strong};

use super::widgets::{IconButton, primary, row, secondary, section, switch};
use super::{controls, menus, mini, pages};
use crate::app::{App, Dialog, Page, Pick, is_fullscreen};

pub fn draw(app: &mut App, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    app.controls_held = false;
    if ctx.input(|i| i.pointer.delta() != egui::Vec2::ZERO || i.pointer.any_down()) {
        app.last_pointer = Instant::now();
    }
    keys(app, &ctx);

    let loaded = app
        .player
        .as_ref()
        .is_some_and(|p| p.status.loaded() || !p.status.queue.is_empty());
    if app.mini.is_some() {
        if loaded {
            mini::draw(app, ui);
            return;
        }
        app.leave_mini(&ctx);
    }
    if app.page == Page::Playing && !loaded && app.player.is_some() {
        app.go(app.back.clone());
    }
    let playing = app.page == Page::Playing;
    let fullscreen = is_fullscreen(&ctx);
    let width = ui.available_width();
    let p = app.palette;
    let bar = |fill| Frame::new().fill(fill).inner_margin(Margin::symmetric(8, 6));

    if !(fullscreen && playing) {
        Panel::top("header")
            .frame(bar(p.headerbar_bg))
            .show(ui, |ui| header(app, ui));
    }
    if app.player.is_none() {
        // Settings and the legal pages still work without the playback library.
        CentralPanel::default().show(ui, |ui| {
            if app.page == Page::Legal {
                pages::show(app, ui);
            } else {
                pages::missing(app, ui);
            }
        });
        dialogs(app, &ctx);
        toast(app, &ctx);
        return;
    }
    if !playing && width >= 720.0 {
        Panel::left("sidebar")
            .exact_size(210.0)
            .resizable(false)
            .frame(bar(p.sidebar_bg))
            .show(ui, |ui| sidebar(app, ui));
    }
    if app.settings.queue_open && width >= 600.0 && !(fullscreen && playing) {
        Panel::right("queue")
            .default_size(270.0)
            .size_range(220.0..=420.0)
            .frame(bar(p.sidebar_bg))
            .show(ui, |ui| queue(app, ui));
    }
    if !playing && loaded {
        Panel::bottom("now-playing")
            .resizable(false)
            .frame(bar(p.headerbar_bg))
            .show(ui, |ui| controls::slim(app, ui));
    }
    let margin = if playing { 0 } else { 18 };
    CentralPanel::default()
        .frame(Frame::new().fill(p.window_bg).inner_margin(Margin::same(margin)))
        .show(ui, |ui| pages::show(app, ui));

    dialogs(app, &ctx);
    toast(app, &ctx);
}

fn header(app: &mut App, ui: &mut Ui) {
    let p = app.palette;
    ui.horizontal(|ui| {
        ui.set_height(34.0);
        ui.spacing_mut().item_spacing.x = 4.0;
        let full = ui.available_rect_before_wrap();
        let ready = app.player.is_some();
        if app.page == Page::Playing
            && IconButton::new(icons::UP, "Back to the library")
                .show(ui, &p)
                .clicked()
        {
            app.go(app.back.clone());
        }
        if IconButton::new(icons::FILE, "Open files (Ctrl+O)")
            .needs(ready, "install libmpv first")
            .show(ui, &p)
            .clicked()
        {
            app.pick_requested = Some(Pick::Files);
        }
        if IconButton::new(icons::FOLDER, "Open a folder")
            .needs(ready, "install libmpv first")
            .show(ui, &p)
            .clicked()
        {
            app.pick_requested = Some(Pick::Folder);
        }
        if IconButton::new(icons::LINK, "Open a web address (Ctrl+L)")
            .needs(ready, "install libmpv first")
            .show(ui, &p)
            .clicked()
        {
            app.dialog = Some(Dialog::Location(String::new()));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let b = IconButton::new(icons::MENU, "Main menu").show(ui, &p);
            if std::mem::take(&mut app.open_menu) {
                egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(&b));
            }
            menus::from(app, &b, menus::main_menu);
            let b = IconButton::new(icons::QUEUE, "Queue (F9)")
                .active(app.settings.queue_open)
                .needs(ready, "install libmpv first")
                .show(ui, &p);
            if b.clicked() {
                app.settings.queue_open = !app.settings.queue_open;
            }
        });
        // The title sits in the middle of the window, clear of the buttons on both sides.
        let title = match &app.player {
            Some(player) if app.page == Page::Playing => player.status.heading(),
            _ => "Fireside".into(),
        };
        let room = (full.width() - 2.0 * 168.0).max(0.0);
        let mut job =
            egui::text::LayoutJob::simple_singleline(title, egui::FontId::new(17.0, display()), p.window_fg);
        job.wrap = egui::text::TextWrapping::truncate_at_width(room);
        let galley = ui.painter().layout_job(job);
        ui.painter()
            .galley(full.center() - galley.size() / 2.0, galley, p.window_fg);
    });
}

fn sidebar(app: &mut App, ui: &mut Ui) {
    let p = app.palette;
    // Quietly in the bottom corner.
    Panel::bottom("legal-link")
        .frame(Frame::new().inner_margin(Margin::symmetric(10, 2)))
        .show_separator_line(false)
        .show(ui, |ui| {
            let color = if app.page == Page::Legal {
                p.accent
            } else {
                p.muted
            };
            let link = egui::Label::new(RichText::new("Legal & privacy").size(11.5).color(color))
                .sense(egui::Sense::click());
            let response = ui.add(link).on_hover_cursor(egui::CursorIcon::PointingHand);
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, "Legal & privacy"));
            if response.clicked() {
                app.go(Page::Legal);
            }
        });
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        for (page, icon, name) in [
            (Page::Home, icons::HOME, "Home"),
            (Page::Music, icons::MUSIC, "Music"),
            (Page::Videos, icons::FILM, "Videos"),
            (Page::LiveTv, icons::TV, "Live TV"),
        ] {
            if page == Page::LiveTv && !app.settings.live_tv {
                continue;
            }
            let here = app.page == page
                || (page == Page::Music && matches!(app.page, Page::Album(_) | Page::Artist(_)));
            if row(ui, &p, Some(icon), name, "", here).clicked() {
                app.go(page);
            }
        }
        if !app.settings.favorites.is_empty() {
            section(ui, &p, "Favorites");
            let mut unstar = None;
            for favorite in app.settings.favorites.clone() {
                let path = PathBuf::from(&favorite);
                let name = path
                    .file_name()
                    .map_or(favorite.clone(), |n| n.to_string_lossy().into_owned());
                let selected = app.page == Page::Folder(path.clone());
                let response = row(ui, &p, Some(icons::STARRED), &name, "", selected);
                response.context_menu(|ui| {
                    if ui.button("Remove from favorites").clicked() {
                        unstar = Some(path.clone());
                        ui.close();
                    }
                });
                if response.on_hover_text(favorite.as_str()).clicked() {
                    app.go(Page::Folder(path));
                }
            }
            if let Some(path) = unstar {
                app.toggle_favorite(&path);
            }
        }
        section(ui, &p, "Playlists");
        for (name, path) in app.playlists.clone() {
            let response = row(
                ui,
                &p,
                Some(icons::LIST),
                &name,
                "",
                app.page == Page::Playlist(path.clone()),
            );
            response.context_menu(|ui| {
                if ui.button("Delete playlist…").clicked() {
                    app.dialog = Some(Dialog::DeletePlaylist(path.clone()));
                    ui.close();
                }
            });
            if response.clicked() {
                app.go(Page::Playlist(path));
            }
        }
        if row(ui, &p, Some(icons::PLUS), "New playlist", "", false).clicked() {
            app.dialog = Some(Dialog::NewPlaylist {
                name: String::new(),
                items: Vec::new(),
            });
        }
    });
}

fn queue(app: &mut App, ui: &mut Ui) {
    let p = app.palette;
    let Some(player) = &app.player else { return };
    let entries: Vec<(String, bool)> = player
        .status
        .queue
        .iter()
        .map(|e| (e.name(), e.current))
        .collect();
    ui.horizontal(|ui| {
        ui.label(RichText::new("Queue").family(display()).size(18.0));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let count = if entries.len() == 1 {
                "1 item".into()
            } else {
                format!("{} items", entries.len())
            };
            ui.label(RichText::new(count).size(12.0).color(p.muted));
        });
    });
    let any = !entries.is_empty();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        if IconButton::new(
            icons::SHUFFLE,
            if app.shuffled {
                "Back to the original order"
            } else {
                "Shuffle"
            },
        )
        .active(app.shuffled)
        .needs(entries.len() > 1, "add more to the queue first")
        .show(ui, &p)
        .clicked()
        {
            app.toggle_shuffle();
        }
        let (icon, tip) = match app.settings.repeat.as_str() {
            "one" => (icons::REPEAT_ONE, "Repeating this item"),
            "all" => (icons::REPEAT, "Repeating the queue"),
            _ => (icons::REPEAT, "Repeat is off"),
        };
        if IconButton::new(icon, tip)
            .active(app.settings.repeat != "off")
            .show(ui, &p)
            .clicked()
        {
            app.cycle_repeat();
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if IconButton::new(icons::BROOM, "Clear the queue")
                .needs(any, "it's already empty")
                .show(ui, &p)
                .clicked()
            {
                app.stop_all();
            }
            if IconButton::new(icons::SAVE, "Save as a playlist (Ctrl+S)")
                .needs(any, "add something to the queue first")
                .show(ui, &p)
                .clicked()
            {
                app.dialog = Some(Dialog::NewPlaylist {
                    name: String::new(),
                    items: app.queue_locations(),
                });
            }
        });
    });
    ui.separator();
    if !any {
        ui.label(RichText::new("Open something, or drop files on the window.").color(p.muted));
        return;
    }
    let mut play = None;
    let mut remove = None;
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show_rows(ui, 36.0, entries.len(), |ui, range| {
            for index in range {
                let (name, current) = &entries[index];
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let width = ui.available_width() - 30.0;
                    ui.allocate_ui(vec2(width, 36.0), |ui| {
                        ui.set_width(width);
                        let icon = current.then_some(icons::PLAY);
                        if row(ui, &p, icon, name, "", *current)
                            .on_hover_text(name.as_str())
                            .clicked()
                        {
                            play = Some(index);
                        }
                    });
                    if IconButton::new(icons::CLOSE, "Remove from the queue")
                        .size(28.0)
                        .show(ui, &p)
                        .clicked()
                    {
                        remove = Some(index);
                    }
                });
            }
        });
    if let Some(player) = &mut app.player {
        if let Some(index) = play {
            player.play_index(index);
        } else if let Some(index) = remove {
            player.remove(index);
        }
    }
}

fn typing(ctx: &egui::Context) -> bool {
    ctx.text_edit_focused()
}

fn keys(app: &mut App, ctx: &egui::Context) {
    if app.dialog.is_some() || typing(ctx) {
        return;
    }
    let command =
        |key| ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, key)));
    if command(Key::O) {
        app.pick_requested = Some(Pick::Files);
    }
    if command(Key::L) {
        app.dialog = Some(Dialog::Location(String::new()));
    }
    if command(Key::M) {
        app.toggle_mini(ctx);
    }
    if command(Key::S) && !app.queue_locations().is_empty() {
        app.dialog = Some(Dialog::NewPlaylist {
            name: String::new(),
            items: app.queue_locations(),
        });
    }
    // Leave menus their own keys.
    if egui::Popup::is_any_open(ctx) {
        return;
    }
    // Space and the arrows belong to whatever has keyboard focus, if anything does.
    let focused = ctx.memory(|m| m.focused()).is_some();
    let key = |key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key));
    if key(Key::F) || key(Key::F11) {
        app.toggle_fullscreen(ctx);
    }
    if !focused && is_fullscreen(ctx) && key(Key::Escape) {
        app.toggle_fullscreen(ctx);
    }
    if key(Key::F9) {
        app.settings.queue_open = !app.settings.queue_open;
    }
    if app.mini.is_some() && !focused && key(Key::Escape) {
        app.leave_mini(ctx);
    }
    let big = ctx.input(|i| i.modifiers.shift);
    let skip = app.settings.skip_seconds * if big { 6.0 } else { 1.0 };
    let active = app
        .player
        .as_ref()
        .is_some_and(|p| p.status.loaded() || p.is_tuned());
    if !active {
        return;
    }
    // These follow the TV while casting.
    if (!focused && key(Key::Space)) || key(Key::K) {
        app.toggle_play();
    }
    let arrow = |k| {
        !focused && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k) || i.consume_key(Modifiers::SHIFT, k))
    };
    if arrow(Key::ArrowLeft) {
        app.skip(-skip);
    }
    if arrow(Key::ArrowRight) {
        app.skip(skip);
    }
    if key(Key::N) {
        app.next_item();
    }
    if key(Key::P) {
        app.previous_item();
    }
    if let Some(player) = &mut app.player {
        if key(Key::Comma) {
            player.frame_step(true);
        }
        if key(Key::Period) {
            player.frame_step(false);
        }
        for (k, kind) in [(Key::V, "sub"), (Key::B, "audio")] {
            if key(k) {
                // Step through the tracks, with "off" after the last subtitle.
                let ids: Vec<_> = player
                    .status
                    .tracks_of(kind)
                    .map(|t| (t.id, t.selected))
                    .collect();
                let next = match ids.iter().position(|t| t.1) {
                    Some(i) => ids
                        .get(i + 1)
                        .map(|t| t.0)
                        .or_else(|| (kind == "audio").then(|| ids[0].0)),
                    None => ids.first().map(|t| t.0),
                };
                player.select_track(kind, next);
            }
        }
        let delay = player.status.subtitle_delay;
        if key(Key::G) {
            player.set_subtitle_delay(delay - 0.1);
        }
        if key(Key::H) {
            player.set_subtitle_delay(delay + 0.1);
        }
    }
    let volume = app.settings.volume;
    if !focused && key(Key::ArrowUp) {
        app.set_volume(volume + 0.05);
    }
    if !focused && key(Key::ArrowDown) {
        app.set_volume(volume - 0.05);
    }
    if key(Key::M) {
        app.toggle_mute();
    }
    let speed = app.settings.speed;
    if key(Key::OpenBracket) {
        app.set_speed(speed - 0.25);
    }
    if key(Key::CloseBracket) {
        app.set_speed(speed + 0.25);
    }
    if key(Key::Equals) {
        app.set_speed(1.0);
    }
    if key(Key::S) {
        app.snapshot();
    }
}

const SHORTCUTS: &[(&str, &str)] = &[
    ("Space or K", "Play or pause"),
    (
        "Left / Right",
        "Skip back or forward (Shift for six times as far)",
    ),
    ("Up / Down, M", "Volume, mute"),
    (", and .", "Step one frame"),
    ("[  ]  =", "Slower, faster, normal speed"),
    ("N / P", "Next, previous"),
    ("V / B", "Next subtitle / audio track"),
    ("G / H", "Subtitles earlier / later"),
    ("S", "Snapshot"),
    ("F, Esc", "Fullscreen, leave fullscreen"),
    ("F9", "Show the queue"),
    ("Ctrl+M", "Mini player"),
    ("Ctrl+O / Ctrl+L", "Open files / a web address (⌘ on a Mac)"),
    ("Ctrl+S", "Save the queue as a playlist"),
];

fn dialogs(app: &mut App, ctx: &egui::Context) {
    let Some(mut dialog) = app.dialog.take() else {
        return;
    };
    let p = app.palette;
    let mut done = false;
    let modal = egui::Modal::new(Id::unique("dialog")).show(ctx, |ui| {
        ui.set_width(380.0_f32.min(ctx.content_rect().width() - 60.0));
        let heading = |ui: &mut Ui, text: &str| {
            ui.label(RichText::new(text).family(display()).size(19.0));
            ui.add_space(6.0);
        };
        let field = |ui: &mut Ui, text: &mut String, hint: &str| {
            let edit = ui.add(
                egui::TextEdit::singleline(text)
                    .hint_text(hint)
                    .desired_width(f32::INFINITY),
            );
            let entered = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if ui.memory(|m| m.focused().is_none()) {
                edit.request_focus();
            }
            entered
        };
        let buttons = |ui: &mut Ui, action: &str| {
            ui.add_space(10.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let yes = primary(ui, &p, action).clicked();
                let no = secondary(ui, "Cancel").clicked();
                (yes, no)
            })
            .inner
        };
        match &mut dialog {
            Dialog::Location(text) => {
                heading(ui, "Open a web address");
                let entered = field(ui, text, "https://…");
                let (yes, no) = buttons(ui, "Play");
                done = no;
                if yes || entered {
                    match media::safe_location(text).filter(|l| media::is_stream(l)) {
                        Some(location) => {
                            app.open(&[location], 0);
                            done = true;
                        }
                        None => app.notify("That isn't a web address Fireside can play."),
                    }
                }
            }
            Dialog::NewPlaylist { name, items } => {
                heading(
                    ui,
                    if items.is_empty() {
                        "New playlist"
                    } else {
                        "Save playlist"
                    },
                );
                let entered = field(ui, name, "Name");
                let (yes, no) = buttons(ui, "Save");
                done = no;
                if yes || entered {
                    app.save_playlist(name, items);
                    done = playlist_exists(app, name);
                }
            }
            Dialog::DeletePlaylist(path) => {
                heading(ui, "Delete this playlist?");
                let name = path
                    .file_stem()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                ui.label(format!(
                    "“{name}” will be deleted. The songs and videos in it stay where they are."
                ));
                let (yes, no) = buttons(ui, "Delete");
                done = no || yes;
                if yes {
                    app.delete_playlist(path);
                }
            }
            Dialog::AddChannel { name, url, group } => {
                heading(ui, "Add a channel");
                ui.label("Name");
                let edit = |text: &mut String, hint: &str, ui: &mut Ui| {
                    let field = egui::TextEdit::singleline(text)
                        .hint_text(hint)
                        .desired_width(f32::INFINITY);
                    let response = ui.add(field);
                    response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
                };
                let mut entered = edit(name, "Optional", ui);
                ui.label("Stream address");
                entered |= edit(url, "https://…", ui);
                ui.label("Group");
                entered |= edit(group, "Optional, such as News", ui);
                let hint =
                    "Have a .m3u or .m3u8 file with many channels? Close this and use Add a channel list.";
                ui.add(egui::Label::new(RichText::new(hint).size(12.0).color(p.muted)).wrap());
                let (yes, no) = buttons(ui, "Add");
                done = no;
                if yes || entered {
                    done = app.add_channel(name, url, group);
                }
            }
            Dialog::RemoveChannels { urls, what } => {
                heading(ui, "Remove channels?");
                let text =
                    format!("This removes {what} from Fireside. A list file on your computer isn't touched.");
                ui.add(egui::Label::new(text).wrap());
                let (yes, no) = buttons(ui, "Remove");
                done = no || yes;
                if yes {
                    app.remove_channels(urls);
                }
            }
            Dialog::Settings => {
                heading(ui, "Settings");
                section(ui, &p, "Playback");
                if ui
                    .checkbox(&mut app.settings.resume, "Resume where you left off")
                    .changed()
                    && let Some(player) = &mut app.player
                {
                    player.set_resume(app.settings.resume);
                }
                if ui
                    .checkbox(
                        &mut app.settings.autoplay_next,
                        "Play the next item automatically",
                    )
                    .changed()
                    && let Some(player) = &mut app.player
                {
                    player.set_autoplay(app.settings.autoplay_next);
                }
                section(ui, &p, "Live TV");
                ui.horizontal(|ui| {
                    if switch(ui, &p, app.settings.live_tv, "Offer Live TV").clicked() {
                        app.settings.live_tv = !app.settings.live_tv;
                    }
                    ui.label("Offer Live TV");
                });
                let note = "Off takes Live TV out of the sidebar. Channels you've added are kept.";
                ui.add(egui::Label::new(RichText::new(note).size(12.0).color(p.muted)).wrap());
                if app.settings.live_tv {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if switch(ui, &p, app.settings.channel_logos, "Show channel logos").clicked() {
                            app.settings.channel_logos = !app.settings.channel_logos;
                        }
                        ui.label("Show channel logos");
                    });
                    let note = "Logos are downloaded from the addresses your channel lists give.";
                    ui.add(egui::Label::new(RichText::new(note).size(12.0).color(p.muted)).wrap());
                }
                ui.add_space(10.0);
                done = ui
                    .with_layout(Layout::right_to_left(Align::Center), |ui| {
                        secondary(ui, "Close").clicked()
                    })
                    .inner;
            }
            Dialog::AddWebList { url } => {
                heading(ui, "Add a list from a web address");
                let entered = field(ui, url, "https://…/channels.m3u");
                let hint = "The address of a channel list (.m3u or .m3u8). Fireside downloads it now; \
                            Update, under Choose channels, fetches it again.";
                ui.add(egui::Label::new(RichText::new(hint).size(12.0).color(p.muted)).wrap());
                let (yes, no) = buttons(ui, "Add");
                done = no;
                if yes || entered {
                    done = app.fetch_list(url);
                }
            }
            Dialog::ClearHistory => {
                heading(ui, "Clear viewing history?");
                ui.add(
                    egui::Label::new(
                        "This forgets recent items and where you stopped in videos. Your files stay.",
                    )
                    .wrap(),
                );
                let (yes, no) = buttons(ui, "Clear");
                done = no || yes;
                if yes {
                    app.clear_history();
                }
            }
            Dialog::Shortcuts => {
                heading(ui, "Keyboard shortcuts");
                egui::Grid::new("shortcuts")
                    .num_columns(2)
                    .spacing([16.0, 6.0])
                    .show(ui, |ui| {
                        for (keys, what) in SHORTCUTS {
                            ui.label(RichText::new(*keys).family(strong()));
                            ui.add(egui::Label::new(*what).wrap());
                            ui.end_row();
                        }
                    });
                ui.add_space(10.0);
                done = ui
                    .with_layout(Layout::right_to_left(Align::Center), |ui| {
                        secondary(ui, "Close").clicked()
                    })
                    .inner;
            }
        }
    });
    if !done && !modal.should_close() && app.dialog.is_none() {
        app.dialog = Some(dialog);
    }
}

fn playlist_exists(app: &App, name: &str) -> bool {
    fireside_core::playlist::file_name(name).is_some_and(|f| app.paths.playlists.join(f).exists())
}

fn toast(app: &mut App, ctx: &egui::Context) {
    let Some(text) = app.notice().map(str::to_string) else {
        return;
    };
    let p = app.palette;
    egui::Area::new(Id::unique("notice"))
        .anchor(Align2::CENTER_TOP, vec2(0.0, 58.0))
        .order(egui::Order::Foreground)
        .interactable(false)
        .show(ctx, |ui| {
            menus::floating_frame(&p).show(ui, |ui| {
                let width = (ctx.content_rect().width() - 80.0).clamp(200.0, 520.0);
                let mut job =
                    egui::text::LayoutJob::simple(text, egui::FontId::proportional(13.5), p.window_fg, width);
                job.halign = Align::Min;
                ui.label(job);
            });
        });
    ctx.request_repaint_after(Duration::from_secs(1));
}
