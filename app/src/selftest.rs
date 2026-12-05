//! Drives the real window for checks and screenshots when `FIRESIDE_SELFTEST` is set to
//! a folder: it visits pages, saves a picture of each, writes what it saw, and quits.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use eframe::egui::{self, ViewportCommand};

use fireside_core::cast;

use crate::app::{App, LegalDoc, LegalTab, MusicTab, Page, SettingsTab};

pub struct SelfTest {
    folder: PathBuf,
    steps: Vec<(f32, Step)>,
    started: Instant,
    next: usize,
    waiting_for: Option<(String, Receiver<Arc<egui::ColorImage>>)>,
    report: Vec<String>,
}

#[derive(Clone)]
enum Step {
    Go(Page),
    Theme(&'static str, &'static str),
    Open,
    View(&'static str),
    Tab(MusicTab),
    FirstAlbum,
    FirstArtist,
    PlayShown,
    Channels,
    Choosing(bool),
    Tune(usize),
    WebList,
    Favorite(usize),
    Mini,
    Song,
    Cast,
    StopCast,
    Next,
    Dialog,
    LiveTvOff,
    Style(&'static str),
    SettingsTab(SettingsTab),
    Pause(bool),
    Legal(LegalTab, Option<LegalDoc>),
    Menu,
    CloseMenu,
    Queue(bool),
    Seek(f64),
    Note(&'static str),
    Shot(&'static str),
    Quit,
}

impl SelfTest {
    pub fn from_env() -> Option<SelfTest> {
        let folder = PathBuf::from(std::env::var_os("FIRESIDE_SELFTEST")?);
        std::fs::create_dir_all(&folder).ok()?;
        let media = std::env::var_os("FIRESIDE_SELFTEST_MEDIA").is_some();
        let mut steps = vec![(1.5, Step::Note("start")), (0.2, Step::Shot("home"))];
        if media {
            steps.extend([
                (0.5, Step::Open),
                (2.5, Step::Note("playing")),
                (0.2, Step::Shot("playing")),
                (0.4, Step::Seek(20.0)),
                (0.2, Step::Queue(true)),
                (1.2, Step::Note("after seek")),
                (0.2, Step::Shot("queue")),
                (0.3, Step::Queue(false)),
                (0.3, Step::Menu),
                (0.6, Step::Shot("menu")),
                (0.2, Step::CloseMenu),
                (0.3, Step::Go(Page::Home)),
                (1.0, Step::Note("browsing")),
                (0.2, Step::Shot("browsing")),
                (0.2, Step::Queue(true)),
                (0.8, Step::Shot("browsing-queue")),
                (0.2, Step::Queue(false)),
                (0.3, Step::Go(Page::Videos)),
                (3.5, Step::Note("videos")),
                (0.2, Step::Shot("videos")),
                (0.2, Step::View("list")),
                (0.8, Step::Shot("videos-list")),
                (0.2, Step::View("grid")),
                (0.2, Step::Tab(MusicTab::Albums)),
                (0.2, Step::Go(Page::Music)),
                (3.0, Step::Note("music")),
                (0.2, Step::Shot("albums")),
                (0.2, Step::Tab(MusicTab::Songs)),
                (1.5, Step::Shot("songs")),
                (0.2, Step::Tab(MusicTab::Artists)),
                (1.5, Step::Shot("artists")),
                (0.2, Step::FirstAlbum),
                (1.5, Step::Shot("album")),
                (0.2, Step::PlayShown),
                (1.5, Step::Note("playing a song")),
                (0.2, Step::Shot("album-playing")),
                (0.2, Step::Queue(false)),
                (0.2, Step::FirstArtist),
                (1.5, Step::Shot("artist")),
                (0.2, Step::Go(Page::Playing)),
                (1.5, Step::Shot("song")),
            ]);
        }
        steps.extend([
            (0.3, Step::Go(Page::LiveTv)),
            (0.8, Step::Shot("tv-empty")),
            (0.2, Step::Channels),
            (0.8, Step::Shot("tv")),
            (0.2, Step::WebList),
            (2.0, Step::Favorite(0)),
            (0.2, Step::Favorite(2)),
            (1.5, Step::Shot("tv-logos")),
            (0.2, Step::Choosing(true)),
            (0.8, Step::Shot("tv-choose")),
            (0.2, Step::Choosing(false)),
            (0.2, Step::Tune(0)),
            (3.0, Step::Note("watching a channel")),
            (0.2, Step::Shot("tv-playing")),
            (0.2, Step::Next),
            (3.0, Step::Note("a dead channel")),
            (0.2, Step::Shot("tv-dead")),
            (0.2, Step::Tune(0)),
            (2.5, Step::Mini),
            (1.5, Step::Note("mini player")),
            (0.2, Step::Shot("mini-video")),
            (0.2, Step::Mini),
            (0.8, Step::Song),
            (1.5, Step::Mini),
            (1.5, Step::Shot("mini-song")),
            (0.2, Step::Mini),
            (0.8, Step::Cast),
            (5.0, Step::Note("casting")),
            (0.2, Step::Go(Page::Playing)),
            (0.8, Step::Shot("casting")),
            (0.2, Step::Go(Page::Home)),
            (0.8, Step::Shot("casting-bar")),
            (0.2, Step::StopCast),
            (1.0, Step::Note("cast stopped")),
            (0.2, Step::Go(Page::Home)),
            (0.3, Step::Dialog),
            (0.8, Step::Shot("settings")),
            (0.2, Step::SettingsTab(SettingsTab::Playback)),
            (0.6, Step::Shot("settings-playback")),
            (0.2, Step::SettingsTab(SettingsTab::Subtitles)),
            (0.6, Step::Shot("settings-subtitles")),
            (0.2, Step::Open),
            (2.5, Step::Style("docked")),
            (1.0, Step::Shot("style-docked")),
            (0.2, Step::Style("minimal")),
            (1.0, Step::Shot("style-minimal")),
            (0.2, Step::Style("floating")),
            (0.2, Step::Pause(true)),
            (1.0, Step::Shot("big-play")),
            (0.2, Step::Pause(false)),
            (0.2, Step::Queue(true)),
            (0.2, Step::Song),
            (2.5, Step::Shot("embers")),
            (0.2, Step::Queue(false)),
            (0.2, Step::LiveTvOff),
            (0.8, Step::Note("live tv off")),
            (0.2, Step::Shot("tv-off")),
            (0.2, Step::Go(Page::Legal)),
            (0.8, Step::Shot("legal")),
            (0.2, Step::Legal(LegalTab::Licenses, Some(LegalDoc::Libraries))),
            (0.8, Step::Shot("legal-libraries")),
        ]);
        steps.extend([
            (0.3, Step::Go(Page::Home)),
            (0.3, Step::Theme("ember", "dark")),
            (0.8, Step::Shot("ember")),
            (0.3, Step::Theme("sedge", "light")),
            (0.8, Step::Shot("light")),
            (0.5, Step::Quit),
        ]);
        Some(SelfTest {
            folder,
            steps,
            started: Instant::now(),
            next: 0,
            waiting_for: None,
            report: Vec::new(),
        })
    }

    fn keep_report(&self) {
        let _ = std::fs::write(self.folder.join("report.txt"), self.report.join("\n") + "\n");
    }

    pub fn step(&mut self, app: &mut App, ctx: &egui::Context) {
        self.keep_report();
        ctx.request_repaint_after(Duration::from_millis(50));
        if let Some((name, picture)) = &self.waiting_for {
            if self.started.elapsed() > Duration::from_secs(8) {
                self.report.push(format!("screenshot {name} never arrived"));
                self.waiting_for = None;
                self.started = Instant::now();
                return;
            }
            if let Ok(image) = picture.try_recv() {
                if let Err(e) = save(&self.folder.join(format!("{name}.png")), &image) {
                    self.report.push(format!("screenshot {name} failed: {e}"));
                }
                self.waiting_for = None;
                self.started = Instant::now();
            }
            return;
        }
        let Some((delay, step)) = self.steps.get(self.next).cloned() else {
            return;
        };
        if self.started.elapsed().as_secs_f32() < delay {
            return;
        }
        self.next += 1;
        self.started = Instant::now();
        // Keep the controls up for pictures.
        app.last_pointer = Instant::now();
        match step {
            Step::Go(page) => app.go(page),
            Step::Theme(theme, scheme) => {
                app.settings.theme = theme.into();
                app.settings.scheme = scheme.into();
            }
            Step::Open => {
                if let Ok(media) = std::env::var("FIRESIDE_SELFTEST_MEDIA") {
                    app.open(&[media], 0);
                }
            }
            Step::Menu => app.open_menu = true,
            Step::CloseMenu => egui::Popup::close_all(ctx),
            Step::View(view) => app.settings.folder_view = view.into(),
            Step::Tab(tab) => app.music_tab = tab,
            Step::FirstAlbum => {
                if let Some(key) = app
                    .music
                    .as_ref()
                    .and_then(|l| l.albums.first())
                    .map(|a| a.key.clone())
                {
                    app.go(Page::Album(key));
                }
            }
            Step::FirstArtist => {
                if let Some(name) = app
                    .music
                    .as_ref()
                    .and_then(|l| l.artists.first())
                    .map(|a| a.name.clone())
                {
                    app.go(Page::Artist(name));
                }
            }
            Step::PlayShown => {
                if let (Some(library), Page::Album(key)) = (app.music.clone(), app.page.clone())
                    && let Some(album) = library.album(&key)
                {
                    app.play(&library.locations(&album.songs), 0, false);
                }
            }
            Step::Channels => {
                if let Some(list) = std::env::var_os("FIRESIDE_SELFTEST_CHANNELS") {
                    app.import_channels(std::path::Path::new(&list));
                }
            }
            Step::Choosing(on) => app.tv_choosing = on,
            Step::Tune(at) => {
                let lineup: Vec<String> = app
                    .channels
                    .all
                    .iter()
                    .filter(|c| c.on)
                    .map(|c| c.url.clone())
                    .collect();
                app.tune(lineup, at);
            }
            Step::WebList => {
                if let Ok(url) = std::env::var("FIRESIDE_SELFTEST_LIST_URL") {
                    app.fetch_list(&url);
                }
            }
            Step::Favorite(at) => {
                if let Some(url) = app.channels.all.get(at).map(|c| c.url.clone()) {
                    app.channels.set_favorite(&url, true);
                    app.channels_changed();
                }
            }
            Step::Mini => app.toggle_mini(ctx),
            Step::Song => {
                if let Ok(song) = std::env::var("FIRESIDE_SELFTEST_SONG") {
                    app.play(&[song], 0, true);
                }
            }
            Step::Cast => {
                let device = std::env::var("FIRESIDE_SELFTEST_TV")
                    .ok()
                    .and_then(|a| cast::dlna_at(&a));
                if let Some(device) = device {
                    app.devices = vec![device.clone()];
                    app.looked_for_devices = true;
                    app.start_cast(device);
                }
            }
            Step::StopCast => app.stop_cast(true),
            Step::Next => {
                if let Some(player) = &mut app.player {
                    player.next();
                }
            }
            Step::Dialog => app.go(Page::Settings),
            Step::Style(style) => app.settings.controls = style.into(),
            Step::SettingsTab(tab) => app.settings_tab = tab,
            Step::Pause(on) => app.set_playing(!on),
            Step::LiveTvOff => {
                app.dialog = None;
                app.settings.live_tv = false;
            }
            Step::Legal(tab, doc) => {
                app.legal_tab = tab;
                app.legal_doc = doc;
            }
            Step::Queue(open) => app.settings.queue_open = open,
            Step::Seek(to) => {
                if let Some(player) = &mut app.player {
                    player.seek(to);
                }
            }
            Step::Note(label) => {
                let line = match &app.player {
                    Some(p) => format!(
                        "{label}: page={:?} loaded={} title={:?} position={:.1} duration={:.1} video={} paused={} queue={} tracks={}",
                        app.page,
                        p.status.loaded(),
                        p.status.title,
                        p.status.position,
                        p.status.duration,
                        p.status.has_video(),
                        p.status.paused,
                        p.status.queue.len(),
                        p.status.tracks.len(),
                    ),
                    None => format!("{label}: no player: {}", app.problem.as_deref().unwrap_or("?")),
                };
                let (pictures, making) = app.thumbs.counts();
                let library = app
                    .music
                    .as_ref()
                    .map(|l| (l.songs.len(), l.albums.len(), l.artists.len()));
                self.report.push(format!(
                    "{line}\n    pictures={pictures} making={making} songs/albums/artists={library:?}\n    mini={} cast={:?} channels={}",
                    app.mini.is_some(),
                    app.cast.as_ref().map(|c| (c.report.state, c.report.position.round())),
                    app.channels.all.len()
                ));
            }
            Step::Shot(name) => {
                let (sender, receiver) = channel();
                let wake = ctx.clone();
                let callback = egui::ScreenshotCallback::new(move |image| {
                    let _ = sender.send(image);
                    wake.request_repaint();
                });
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(callback));
                self.waiting_for = Some((name.into(), receiver));
            }
            Step::Quit => {
                let _ = std::fs::write(self.folder.join("report.txt"), self.report.join("\n") + "\n");
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }
}

fn save(path: &std::path::Path, image: &egui::ColorImage) -> Result<(), Box<dyn std::error::Error>> {
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut encoder = png::Encoder::new(file, image.width() as u32, image.height() as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    // The window itself is opaque.
    let bytes: Vec<u8> = image
        .pixels()
        .iter()
        .flat_map(|p| [p.r(), p.g(), p.b(), 255])
        .collect();
    writer.write_image_data(&bytes)?;
    Ok(())
}
