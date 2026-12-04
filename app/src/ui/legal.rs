//! Legal and privacy: what stays on the computer, when Fireside goes online, the terms,
//! and the licenses of everything built into it.

use std::path::Path;
use std::sync::LazyLock;

use eframe::egui::{self, Align, Align2, FontId, Layout, RichText, Role, Sense, Ui, WidgetInfo, vec2};
use sedge_theme::{display, icons, strong};

use super::widgets::{IconButton, secondary};
use crate::app::{App, Dialog, LegalDoc, LegalTab};

/// Change this whenever the wording below changes.
const UPDATED: &str = "December 4, 2026";
const SOURCE: &str = "https://github.com/webhookstudios";
const WEBSITE_PRIVACY: &str = "https://webhookstudioapps.netlify.app/privacy";

const GPL: &str = include_str!("../../../LICENSE");
const YOUNG_SERIF: &str = include_str!("../../../crates/theme/assets/fonts/OFL-YoungSerif.txt");
const PUBLIC_SANS: &str = include_str!("../../../crates/theme/assets/fonts/OFL-PublicSans.txt");
const LIBRARIES: &str = include_str!("../../assets/third-party.txt");

static FONTS: LazyLock<String> =
    LazyLock::new(|| format!("YOUNG SERIF\n\n{YOUNG_SERIF}\n\nPUBLIC SANS\n\n{PUBLIC_SANS}"));

enum Part {
    Heading(&'static str),
    Text(&'static str),
    Point(&'static str),
}

use Part::{Heading, Point, Text};

const PRIVACY: &[Part] = &[
    Text(
        "The short version: Fireside has no accounts, no ads, no analytics and no tracking. \
         webhookstudios receives nothing from the app.",
    ),
    Heading("What stays on your computer"),
    Point("Your settings and theme."),
    Point("What you played recently and where you stopped in videos."),
    Point("Your playlists, favorite folders and Live TV channels."),
    Point(
        "Small pictures made from your videos and songs, copies of channel logos, and a list of your music's tags.",
    ),
    Point("Snapshots you take, saved in a Fireside folder in your Pictures."),
    Text(
        "None of it is sent anywhere. On Linux, the first run reads your settings and history \
         from the earlier version of Fireside, if you have it, without changing them. The two \
         share your playlists.",
    ),
    Heading("When Fireside goes online"),
    Text("Only for these, and only because of something you added or asked for:"),
    Point("playing a web address you enter, a Live TV channel, or an entry that points online,"),
    Point("downloading a channel list you add by its web address, and again when you press Update,"),
    Point(
        "downloading channel logos from the addresses your lists give (you can turn this off in Settings),",
    ),
    Point("casting, described below."),
    Text(
        "The server you reach, and your network provider, can see your IP address and what you \
         asked for. Their own terms and privacy policies apply; webhookstudios doesn't control \
         or receive any of it.",
    ),
    Text(
        "If the playback library is missing, the Install it for me button asks your system's \
         installer to fetch it from your system's own software sources. Fireside doesn't check \
         for updates or send crash reports.",
    ),
    Heading("Casting"),
    Text(
        "When you open the cast menu, Fireside looks for TVs and speakers on your local network. \
         When you cast, it tells the device you pick what to play. For a file on this computer, \
         it shares just that file with your network, at a long random address, only while \
         casting. Casting is meant for networks you trust: Chromecast devices sign their own \
         certificates, so Fireside can't confirm a device is what it says it is.",
    ),
    Heading("Media keys"),
    Text(
        "Fireside tells your system what's playing, including its title and cover picture, so \
         media keys and the system's media controls work. Other apps on your computer may be \
         able to read this.",
    ),
    Heading("One window, and the screen"),
    Text(
        "Opening a file while Fireside runs hands it to the window already open, over a \
         connection that never leaves this computer, protected by a secret only your files \
         hold. While a video plays, Fireside can ask your system to keep the screen awake.",
    ),
    Heading("Children"),
    Text("Fireside collects no information from anyone, children included."),
    Heading("Your choices"),
    Text(
        "You can clear your viewing history below, remove channels and playlists inside the \
         app, and delete any of the folders listed here.",
    ),
];

const TERMS: &[Part] = &[
    Text(
        "The short version: Fireside is free software. Use it, share it and change it under its \
         license. It comes with no warranty.",
    ),
    Heading("License"),
    Text(
        "Fireside is released under the GNU General Public License, version 2 or later \
         (GPL-2.0-or-later). You are free to use, study, share and change it under those terms. \
         The full text is under Licenses.",
    ),
    Heading("No warranty"),
    Text(
        "Fireside is provided “as is”, without warranty of any kind, either express or implied, \
         including merchantability and fitness for a particular purpose. This is also a preview \
         version: things may change or not work.",
    ),
    Heading("Limitation of liability"),
    Text(
        "To the extent the law allows, webhookstudios is not liable for any loss or damage from \
         using the software, including lost or damaged files.",
    ),
    Heading("Your responsibility"),
    Text("Use Fireside lawfully, and keep backups of anything important."),
    Heading("Changes and contact"),
    Text(
        "These terms and the privacy notes may change; the date at the top changes with them. \
         Questions? Open an issue on the webhookstudios GitHub page.",
    ),
];

const CONTENT: &[Part] = &[
    Text(
        "Fireside is a player. It comes with no channels, programs, music or videos: everything \
         it plays comes from your own files or from addresses you add.",
    ),
    Heading("Live TV and streams"),
    Point("You are responsible for having the right to watch or listen to what you add."),
    Point("Use only sources you are allowed to use. The rules differ from country to country."),
    Point(
        "webhookstudios doesn't run, host, check or endorse any stream or channel list, and \
         isn't affiliated with whoever provides them.",
    ),
    Point(
        "Streams can stop working, be limited to certain regions, or carry content that isn't \
         suitable for everyone, including children.",
    ),
    Point("A channel list can point anywhere on the internet. Add only lists you trust."),
    Heading("Copyright"),
    Text(
        "Names, logos and content belong to their owners. Respect copyright when you share \
         files, playlists or snapshots.",
    ),
    Heading("Audio and video formats"),
    Text(
        "Some formats may be covered by patents in some countries. It is your responsibility to \
         find out whether you need a license for them where you live.",
    ),
    Heading("Independence"),
    Text(
        "webhookstudios is an independent project and is not affiliated with or endorsed by the \
         makers of your operating system, your TV or any service you play from. Chromecast is a \
         trademark of Google LLC. Other names belong to their owners.",
    ),
];

fn parts(app: &App, ui: &mut Ui, parts: &[Part]) {
    for part in parts {
        match part {
            Heading(text) => {
                ui.add_space(8.0);
                ui.label(RichText::new(*text).family(strong()).size(15.0));
            }
            Text(text) => {
                ui.add(egui::Label::new(*text).wrap().selectable(true));
            }
            Point(text) => {
                ui.horizontal_top(|ui| {
                    ui.label(RichText::new("•").color(app.palette.accent));
                    ui.add(egui::Label::new(*text).wrap().selectable(true));
                });
            }
        }
    }
}

fn folder(app: &App, ui: &mut Ui, what: &str, path: &Path) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(what).color(app.palette.muted).size(12.5));
        ui.add(
            egui::Label::new(RichText::new(path.display().to_string()).monospace().size(12.0))
                .wrap()
                .selectable(true),
        );
    });
}

/// A long license text, drawn only where it's in view.
fn document(app: &mut App, ui: &mut Ui, doc: LegalDoc) {
    let (title, text): (&str, &str) = match doc {
        LegalDoc::Fireside => ("GNU General Public License, version 2", GPL),
        LegalDoc::Fonts => ("Font licenses", &FONTS),
        LegalDoc::Libraries => ("Open-source libraries", LIBRARIES),
    };
    ui.horizontal(|ui| {
        if IconButton::new(icons::UP, "Back to Licenses")
            .show(ui, &app.palette)
            .clicked()
        {
            app.legal_doc = None;
        }
        ui.add(egui::Label::new(RichText::new(title).family(strong())).truncate());
    });
    let lines: Vec<&str> = text.lines().collect();
    let height = 16.0;
    egui::ScrollArea::both()
        .id_salt(title)
        .auto_shrink(false)
        .show_rows(ui, height, lines.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            // Wide enough for the longest line, so narrow windows can scroll sideways.
            let width = ui.available_width().max(680.0);
            for line in &lines[range] {
                let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
                ui.painter().text(
                    rect.left_center() + vec2(6.0, 0.0),
                    Align2::LEFT_CENTER,
                    line,
                    FontId::monospace(11.5),
                    ui.visuals().text_color(),
                );
            }
        });
}

fn licenses(app: &mut App, ui: &mut Ui) {
    parts(
        app,
        ui,
        &[
            Text("Fireside © 2026 webhookstudios, GPL-2.0-or-later."),
            Heading("Built with"),
            Point(
                "Playback by the mpv library, which uses FFmpeg. Both are free software under the \
                 GNU GPL and LGPL, and keep their own copyrights.",
            ),
            Point(
                "On Windows and macOS those libraries, and the ones they need, come inside the \
                 app. Their licenses and where to get their source are in its licenses folder.",
            ),
            Point("The interface uses egui and many other open-source libraries."),
            Point("Fonts: Young Serif and Public Sans, under the SIL Open Font License."),
        ],
    );
    ui.add_space(6.0);
    ui.hyperlink_to("Source code from webhookstudios", SOURCE);
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        for (doc, name) in [
            (LegalDoc::Fireside, "Read the GPL"),
            (LegalDoc::Libraries, "Library licenses"),
            (LegalDoc::Fonts, "Font licenses"),
        ] {
            if secondary(ui, name).clicked() {
                app.legal_doc = Some(doc);
            }
        }
    });
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let p = app.palette;
    ui.horizontal(|ui| {
        if IconButton::new(icons::UP, "Back").show(ui, &p).clicked() {
            app.go(app.legal_back.clone());
        }
        ui.add(egui::Label::new(RichText::new("Legal & privacy").family(display()).size(24.0)).truncate());
    });
    ui.horizontal_wrapped(|ui| {
        for (tab, name) in [
            (LegalTab::Privacy, "Privacy"),
            (LegalTab::Terms, "Terms"),
            (LegalTab::Content, "Live TV & content"),
            (LegalTab::Licenses, "Licenses"),
        ] {
            let selected = app.legal_tab == tab;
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
                app.legal_tab = tab;
                app.legal_doc = None;
            }
        }
    });
    ui.add_space(6.0);
    if app.legal_tab == LegalTab::Licenses
        && let Some(doc) = app.legal_doc
    {
        document(app, ui, doc);
        return;
    }
    egui::ScrollArea::vertical()
        .id_salt(("legal", app.legal_tab as u8))
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(640.0));
            ui.label(
                RichText::new(format!("Last updated {UPDATED}"))
                    .size(12.0)
                    .color(p.muted),
            );
            ui.add_space(4.0);
            match app.legal_tab {
                LegalTab::Privacy => {
                    parts(app, ui, PRIVACY);
                    ui.add_space(6.0);
                    let paths = app.paths.clone();
                    if let Some(dir) = paths.settings.parent() {
                        folder(app, ui, "Settings:", dir);
                    }
                    if let Some(dir) = paths.history.parent() {
                        folder(app, ui, "History:", dir);
                    }
                    folder(app, ui, "Playlists:", &paths.playlists);
                    folder(app, ui, "Channels:", &paths.channels);
                    folder(app, ui, "Pictures and music list:", &paths.cache);
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        if app.player.is_some() && secondary(ui, "Clear viewing history…").clicked() {
                            app.dialog = Some(Dialog::ClearHistory);
                        }
                        ui.hyperlink_to("Website privacy policy", WEBSITE_PRIVACY);
                    });
                }
                LegalTab::Terms => parts(app, ui, TERMS),
                LegalTab::Content => parts(app, ui, CONTENT),
                LegalTab::Licenses => licenses(app, ui),
            }
            ui.add_space(12.0);
            ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                ui.label(
                    RichText::new(format!("Fireside {}", env!("CARGO_PKG_VERSION")))
                        .size(12.0)
                        .color(p.muted),
                );
            });
        });
}
