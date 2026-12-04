//! Live TV: the channels someone has added, which of them are on, and how to add more.

use eframe::egui::{self, Align, Frame, Layout, Margin, RichText, Role, Sense, Ui, Vec2, WidgetInfo, vec2};
use fireside_core::tv::Channel;
use sedge_theme::{display, icons, strong};

use super::cards::{Row, media_row};
use super::widgets::{IconButton, clipped_text, fade, primary, secondary, switch};
use crate::app::{App, Dialog, Pick};

const EXAMPLE: &str =
    "#EXTM3U\n#EXTINF:-1 group-title=\"News\",Channel name\nhttps://example.com/news/live.m3u8";

pub fn show(app: &mut App, ui: &mut Ui) {
    if app.channels.all.is_empty() {
        empty(app, ui);
    } else {
        channels(app, ui);
    }
}

/// What a channel list looks like, for people who haven't met one.
pub fn file_help(app: &App, ui: &mut Ui) {
    let p = app.palette;
    ui.label(RichText::new("What to add").family(strong()));
    ui.add(
        egui::Label::new(
            "A channel list is a text file ending in .m3u or .m3u8, often offered by TV \
             providers and public channel directories. Add the file itself, or its web \
             address. Each channel in it takes two lines:",
        )
        .wrap(),
    );
    Frame::new()
        .fill(p.view_bg)
        .corner_radius(8)
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(RichText::new(EXAMPLE).monospace().size(12.0)).wrap());
        });
    ui.add(
        egui::Label::new(
            RichText::new(
                "To add just one channel, all you need is its stream address, which usually \
                 starts with https://, http://, rtsp:// or rtmp://.",
            )
            .color(p.muted),
        )
        .wrap(),
    );
}

fn empty(app: &mut App, ui: &mut Ui) {
    let p = app.palette;
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        let width = ui.available_width().min(520.0);
        let side = ((ui.available_width() - width) / 2.0).max(0.0);
        ui.horizontal(|ui| {
            ui.add_space(side);
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.add_space(12.0);
                ui.label(RichText::new("Live TV").family(display()).size(28.0));
                ui.add(
                    egui::Label::new(
                        "Fireside doesn't come with any channels, because what you can watch \
                         depends on where you live. Add your own and they show up here.",
                    )
                    .wrap(),
                );
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if primary(ui, &p, "Add a channel list…").clicked() {
                        app.pick_requested = Some(Pick::Channels);
                    }
                    if secondary(ui, "Add from a web address").clicked() {
                        app.dialog = Some(Dialog::AddWebList { url: String::new() });
                    }
                    if secondary(ui, "Add one channel").clicked() {
                        app.dialog = Some(Dialog::add_channel());
                    }
                });
                ui.label(
                    RichText::new("You can also drop a list file on this window.")
                        .size(12.5)
                        .color(p.muted),
                );
                ui.add_space(14.0);
                file_help(app, ui);
                ui.add_space(14.0);
                ui.add(
                    egui::Label::new(
                        RichText::new("Don't want Live TV? Turn it off in Settings, in the main menu.")
                            .size(12.5)
                            .color(p.muted),
                    )
                    .wrap(),
                );
            });
        });
    });
}

fn chip(ui: &mut Ui, app: &App, text: &str, selected: bool) -> bool {
    let p = app.palette;
    let color = if selected { p.accent_fg } else { p.window_fg };
    let mut button = egui::Button::new(RichText::new(text).size(13.0).color(color))
        .corner_radius(14)
        .min_size(vec2(0.0, 28.0));
    if selected {
        button = button.fill(p.accent_bg);
    }
    let response = ui.add(button);
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, text));
    response.clicked()
}

enum Action {
    Favorite(String, bool),
    Watch(usize),
    Set(Vec<String>, bool),
    AskRemove(Vec<String>, String),
}

fn channels(app: &mut App, ui: &mut Ui) {
    let p = app.palette;
    let choosing = app.tv_choosing;
    ui.horizontal(|ui| {
        let room = (ui.available_width() - 340.0).max(60.0);
        ui.allocate_ui(vec2(room, 34.0), |ui| {
            ui.set_width(room);
            let title = if choosing { "Choose channels" } else { "Live TV" };
            ui.add(egui::Label::new(RichText::new(title).family(display()).size(24.0)).truncate());
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let tip = if choosing {
                "Done choosing"
            } else {
                "Choose channels: turn them on or off, or remove them"
            };
            if IconButton::new(icons::CHECKLIST, tip)
                .active(choosing)
                .show(ui, &p)
                .clicked()
            {
                app.tv_choosing = !choosing;
            }
            if IconButton::new(icons::PLUS, "Add one channel")
                .show(ui, &p)
                .clicked()
            {
                app.dialog = Some(Dialog::add_channel());
            }
            if IconButton::new(icons::LINK, "Add a channel list from a web address")
                .show(ui, &p)
                .clicked()
            {
                app.dialog = Some(Dialog::AddWebList { url: String::new() });
            }
            if IconButton::new(icons::FILE, "Add a channel list (.m3u or .m3u8 file)")
                .show(ui, &p)
                .clicked()
            {
                app.pick_requested = Some(Pick::Channels);
            }
            ui.add(
                egui::TextEdit::singleline(&mut app.search)
                    .hint_text("Search")
                    .desired_width(160.0),
            );
        });
    });

    // Favorites, then the groups a list names.
    let groups = app.channels.groups(!choosing);
    if !groups.contains(&app.tv_group) {
        app.tv_group.clear();
    }
    let favorites = app.channels.all.iter().any(|c| c.favorite && (c.on || choosing));
    app.tv_favorites_only &= favorites;
    if favorites || !groups.is_empty() {
        egui::ScrollArea::horizontal().id_salt("groups").show(ui, |ui| {
            ui.horizontal(|ui| {
                if chip(ui, app, "All", app.tv_group.is_empty() && !app.tv_favorites_only) {
                    app.tv_group.clear();
                    app.tv_favorites_only = false;
                }
                if favorites && chip(ui, app, "Favorites", app.tv_favorites_only) {
                    app.tv_group.clear();
                    app.tv_favorites_only = true;
                }
                for group in &groups {
                    if chip(ui, app, group, app.tv_group == *group) {
                        app.tv_group = group.clone();
                        app.tv_favorites_only = false;
                    }
                }
            });
            ui.add_space(4.0);
        });
    }

    let needle = app.search.to_lowercase();
    let shown: Vec<usize> = (0..app.channels.all.len())
        .filter(|&i| {
            let c = &app.channels.all[i];
            (c.on || choosing)
                && (!app.tv_favorites_only || c.favorite)
                && (app.tv_group.is_empty() || c.group == app.tv_group)
                && c.matches(&needle)
        })
        .collect();
    let urls: Vec<String> = shown.iter().map(|&i| app.channels.all[i].url.clone()).collect();
    let mut action = None;
    let mut update = None;

    if choosing {
        let on = app.channels.all.iter().filter(|c| c.on).count();
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!("{on} of {} channels on", app.channels.all.len()))
                    .size(12.5)
                    .color(p.muted),
            );
            if !urls.is_empty() {
                if ui.button("Turn these on").clicked() {
                    action = Some(Action::Set(urls.clone(), true));
                }
                if ui.button("Turn these off").clicked() {
                    action = Some(Action::Set(urls.clone(), false));
                }
                if ui.button("Remove these…").clicked() {
                    let what = format!("the {} listed channels", urls.len());
                    action = Some(Action::AskRemove(urls.clone(), what));
                }
            }
        });
        // Whole imported lists can go in one step.
        let mut lists: Vec<&str> = app.channels.all.iter().map(|c| c.list.as_str()).collect();
        lists.retain(|l| !l.is_empty());
        lists.sort_unstable();
        lists.dedup();
        if !lists.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Lists:").size(12.5).color(p.muted));
                for list in lists {
                    let of_list: Vec<String> = app
                        .channels
                        .all
                        .iter()
                        .filter(|c| c.list == list)
                        .map(|c| c.url.clone())
                        .collect();
                    let source = app.channels.sources.iter().find(|s| s.list == list);
                    if let Some(source) = source {
                        let busy = app.fetching.contains(&source.url);
                        if ui
                            .add_enabled(!busy, egui::Button::new(format!("Update “{list}”")))
                            .on_hover_text(source.url.as_str())
                            .on_disabled_hover_text("Downloading…")
                            .clicked()
                        {
                            update = Some(source.url.clone());
                        }
                    }
                    if ui
                        .button(format!("Remove “{list}” ({})", of_list.len()))
                        .clicked()
                    {
                        action = Some(Action::AskRemove(of_list, format!("the list “{list}”")));
                    }
                }
            });
        }
    }
    ui.add_space(6.0);

    if shown.is_empty() {
        let text = if !needle.is_empty() {
            "No channel matches that search."
        } else {
            "All your channels are turned off. Use Choose channels, above, to turn some on."
        };
        ui.label(RichText::new(text).color(p.muted));
    }

    let current = app
        .player
        .as_ref()
        .and_then(|p| p.status.queue.iter().find(|e| e.current))
        .map(|e| e.location.clone())
        .unwrap_or_default();
    let height = 48.0;
    egui::ScrollArea::vertical()
        .id_salt(("channels", choosing))
        .auto_shrink(false)
        .show_rows(ui, height, shown.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for at in range {
                let channel = app.channels.all[shown[at]].clone();
                if choosing {
                    choice_row(app, ui, height, &channel, &mut action);
                    continue;
                }
                let row = Row {
                    location: &channel.url,
                    logo: Some(&channel.logo),
                    icon: icons::TV,
                    art: Vec2::splat(38.0),
                    round: false,
                    title: &channel.name,
                    detail: &channel.group,
                    note: "",
                    current: channel.url == current,
                };
                let response = media_row(app, ui, height, row);
                // The star shows on favorites, and on whatever the pointer is over.
                let mut starred = false;
                if channel.favorite || ui.rect_contains_pointer(response.rect) {
                    let spot = egui::Rect::from_center_size(
                        response.rect.right_center() - vec2(24.0, 0.0),
                        Vec2::splat(32.0),
                    );
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(spot));
                    let (icon, tip) = if channel.favorite {
                        (icons::STARRED, "Remove from favorites")
                    } else {
                        (icons::STAR, "Add to favorites")
                    };
                    starred = IconButton::new(icon, tip)
                        .size(32.0)
                        .active(channel.favorite)
                        .show(&mut child, &p)
                        .clicked();
                    if starred {
                        action = Some(Action::Favorite(channel.url.clone(), !channel.favorite));
                    }
                }
                response.context_menu(|ui| {
                    let text = if channel.favorite {
                        "Remove from favorites"
                    } else {
                        "Add to favorites"
                    };
                    if ui.button(text).clicked() {
                        action = Some(Action::Favorite(channel.url.clone(), !channel.favorite));
                        ui.close();
                    }
                    if ui.button("Watch").clicked() {
                        action = Some(Action::Watch(at));
                        ui.close();
                    }
                    if ui.button("Turn off").clicked() {
                        action = Some(Action::Set(vec![channel.url.clone()], false));
                        ui.close();
                    }
                    if ui.button("Remove…").clicked() {
                        let what = format!("“{}”", channel.name);
                        action = Some(Action::AskRemove(vec![channel.url.clone()], what));
                        ui.close();
                    }
                });
                if response.clicked() && !starred {
                    action = Some(Action::Watch(at));
                }
            }
        });

    if let Some(url) = update {
        app.fetch_list(&url);
    }
    match action {
        Some(Action::Favorite(url, on)) => {
            app.channels.set_favorite(&url, on);
            app.channels_changed();
        }
        Some(Action::Watch(at)) => app.tune(urls, at),
        Some(Action::Set(urls, on)) => {
            app.channels.set_on(&urls, on);
            app.channels_changed();
        }
        Some(Action::AskRemove(urls, what)) => app.dialog = Some(Dialog::RemoveChannels { urls, what }),
        None => {}
    }
}

/// A channel while choosing: its switch, name and a way to remove it.
fn choice_row(app: &App, ui: &mut Ui, height: f32, channel: &Channel, action: &mut Option<Action>) {
    let p = app.palette;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(vec2(8.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    let label = format!("Show {}", channel.name);
    if switch(&mut row, &p, channel.on, &label).clicked() {
        *action = Some(Action::Set(vec![channel.url.clone()], !channel.on));
    }
    row.add_space(6.0);
    let room = (row.available_width() - 40.0).max(40.0);
    let (spot, response) = row.allocate_exact_size(vec2(room, height), Sense::hover());
    let color = if channel.on {
        p.window_fg
    } else {
        fade(p.window_fg, 110)
    };
    let detail: Vec<&str> = [channel.group.as_str(), channel.list.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect();
    if detail.is_empty() {
        clipped_text(&row, spot.left_center(), room, &channel.name, 14.5, color);
    } else {
        clipped_text(
            &row,
            spot.left_center() - vec2(0.0, 9.0),
            room,
            &channel.name,
            14.5,
            color,
        );
        clipped_text(
            &row,
            spot.left_center() + vec2(0.0, 10.0),
            room,
            &detail.join(" · "),
            12.0,
            p.muted,
        );
    }
    response.on_hover_text(channel.url.as_str());
    if IconButton::new(icons::CLOSE, "Remove this channel")
        .size(28.0)
        .show(&mut row, &p)
        .clicked()
    {
        let what = format!("“{}”", channel.name);
        *action = Some(Action::AskRemove(vec![channel.url.clone()], what));
    }
}
