//! The app's state, what happens each frame, and the actions the interface asks for.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eframe::egui::{self, ViewportCommand};
use eframe::glow;
use fireside_core::cast::{Command, Device};
use fireside_core::history::History;
use fireside_core::instance;
use fireside_core::media::{self, Kind};
use fireside_core::mpv::Error;
use fireside_core::music;
use fireside_core::paths::{self, Paths};
use fireside_core::player::{Output, Player};
use fireside_core::settings::{FITS, Settings};
use fireside_core::tv::{self, Channels, Imported};
use fireside_core::{art, import, library, net, playlist, store};
use sedge_theme::{Palette, icons};

use crate::awake::Awake;
use crate::install;
use crate::media_keys::{MediaCommand, MediaKeys, NowPlaying, Playback, file_address};
use crate::selftest::SelfTest;
use crate::thumbs::Thumbs;
use crate::transport::Casting;
use crate::ui;
use crate::video::Video;

#[derive(Debug, Clone, PartialEq)]
pub enum Page {
    Home,
    Videos,
    Music,
    /// An album, by its key in the music library.
    Album(String),
    Artist(String),
    LiveTv,
    Legal,
    Settings,
    Folder(PathBuf),
    Playlist(PathBuf),
    Playing,
}

impl Page {
    fn is_music(&self) -> bool {
        matches!(self, Page::Music | Page::Album(_) | Page::Artist(_))
    }
}

/// What to put back when the mini player closes.
pub struct Mini {
    size: egui::Vec2,
    maximized: bool,
}

/// The smallest the full window goes.
pub const SMALLEST: egui::Vec2 = egui::vec2(480.0, 340.0);

/// Installing the missing playback library from inside the app.
#[derive(Debug, Clone, PartialEq)]
pub enum Setup {
    /// Not offered: nothing is missing, or this system can't do it from here.
    No,
    Ready,
    Working,
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SettingsTab {
    Appearance,
    Playback,
    Subtitles,
    LiveTv,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LegalTab {
    Privacy,
    Terms,
    Content,
    Licenses,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LegalDoc {
    Fireside,
    Fonts,
    Libraries,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MusicTab {
    Songs,
    Albums,
    Artists,
}

/// What the current page lists. Scans run off the interface thread.
#[derive(Default)]
pub struct Contents {
    pub folders: Vec<PathBuf>,
    pub files: Vec<String>,
    pub loading: bool,
    pub problem: Option<String>,
}

pub enum Dialog {
    Location(String),
    NewPlaylist {
        name: String,
        items: Vec<String>,
    },
    DeletePlaylist(PathBuf),
    Shortcuts,
    ClearHistory,
    AddWebList {
        url: String,
    },
    AddChannel {
        name: String,
        url: String,
        group: String,
    },
    RemoveChannels {
        urls: Vec<String>,
        what: String,
    },
}

impl Dialog {
    pub fn add_channel() -> Dialog {
        Dialog::AddChannel {
            name: String::new(),
            url: String::new(),
            group: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Pick {
    Files,
    Folder,
    Subtitles,
    Channels,
    SnapshotFolder,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Sleep {
    At(Instant),
    EndOfItem,
}

pub enum Message {
    Devices(Vec<Device>),
    ListFetched(String, Result<Vec<u8>, String>),
    /// A cover or frame for what's on, for the system's media controls.
    NowArt(String, Option<PathBuf>),
    Picked(Pick, Vec<String>),
    Listed(u64, Contents),
    MusicProgress(usize, usize),
    /// `None` when there is no music folder.
    Music(Option<Arc<music::Library>>),
    Installed(Result<(), String>),
}

pub struct App {
    pub paths: Paths,
    pub settings: Settings,
    /// Keeps Fireside in the shared Sedge look (webhookstudios/theme.json); `open` is the main
    /// menu's themes fold.
    pub follower: sedge_theme::shared::Follower,
    saved_settings: Settings,
    save_due: Option<Instant>,
    /// `None` when libmpv is missing; `problem` then says why.
    pub player: Option<Player>,
    pub problem: Option<String>,
    pub video: Option<Video>,
    pub setup: Setup,
    pub palette: Palette,
    themed: Option<(String, String, String, bool)>,
    pub page: Page,
    /// The library page to go back to from what's playing.
    pub back: Page,
    pub contents: Contents,
    contents_serial: u64,
    pub search: String,
    pub thumbs: Thumbs,
    /// `None` until the music folder has been read.
    pub music: Option<Arc<music::Library>>,
    /// Songs read and to read, while a scan runs.
    pub music_progress: Option<(usize, usize)>,
    pub music_tab: MusicTab,
    /// Where an album page's back button leads.
    pub album_back: Page,
    pub legal_tab: LegalTab,
    /// The license text being read, if any.
    pub legal_doc: Option<LegalDoc>,
    pub legal_back: Page,
    pub channels: Channels,
    /// The Live TV page is turning channels on and off rather than watching.
    pub tv_choosing: bool,
    /// The channel group being looked at; empty for all.
    pub tv_group: String,
    pub playlists: Vec<(String, PathBuf)>,
    pub dialog: Option<Dialog>,
    notice: Option<(String, Instant)>,
    pub volume_shown_until: Instant,
    pub last_pointer: Instant,
    /// Set while the pointer is over the controls or a menu from them is open.
    pub controls_held: bool,
    pub sleep: Option<Sleep>,
    sleep_item: Option<usize>,
    pub audio_only: bool,
    pub shuffled: bool,
    pub sender: Sender<Message>,
    receiver: Receiver<Message>,
    picking: bool,
    pub pick_requested: Option<Pick>,
    title: String,
    history_due: Option<Instant>,
    /// Asks the header to open the main menu, for the self-test.
    pub open_menu: bool,
    pub selftest: Option<SelfTest>,
    pub repaint: egui::Context,
    pub cast: Option<Casting>,
    pub devices: Vec<Device>,
    pub looking_for_devices: bool,
    pub looked_for_devices: bool,
    pub mini: Option<Mini>,
    media: Option<MediaKeys>,
    media_tried: bool,
    /// The item `now_art` belongs to.
    art_for: String,
    now_art: Option<String>,
    /// Web lists being downloaded.
    pub fetching: Vec<String>,
    /// Live TV is showing only favorite channels.
    pub tv_favorites_only: bool,
    pub settings_tab: SettingsTab,
    pub settings_back: Page,
    /// The settings the player has been told about.
    applied: Settings,
    awake: Awake,
    pub hearth: ui::Hearth,
    /// Hears from later starts, to keep to one window.
    instance: Option<instance::Listener>,
    /// The item whose arrival has been acted on.
    arrived: String,
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        inputs: Vec<String>,
        instance: Option<instance::Listener>,
    ) -> App {
        let paths = Paths::find();
        if let Some(old) = import::OldDirs::find() {
            import::first_run(&old, &paths);
        }
        let existed = paths.settings.exists();
        let mut settings: Settings = store::load::<Settings>(&paths.settings).sanitized();
        let follower = sedge_theme::shared::Follower::new(
            "io.github.webhookstudios.Fireside",
            "Fireside",
            &mut settings.theme,
            &mut settings.scheme,
            &mut settings.accent,
            existed,
        );
        let history: History = store::load(&paths.history);

        sedge_theme::install_fonts(&cc.egui_ctx);
        icons::install(&cc.egui_ctx);

        let (sender, receiver) = channel();
        let mut problem = None;
        let mut video = None;
        let mut missing = false;
        let player = match Player::new(Output::Embedded, &settings, history) {
            Ok(player) => match &cc.get_proc_address {
                Some(lookup) => match Video::new(player.mpv().clone(), lookup.clone(), cc.egui_ctx.clone()) {
                    Ok(v) => {
                        video = Some(v);
                        let ctx = cc.egui_ctx.clone();
                        player.mpv().on_wakeup(move || ctx.request_repaint());
                        Some(player)
                    }
                    Err(e) => {
                        problem = Some(format!("Video couldn't be set up: {e}"));
                        None
                    }
                },
                None => {
                    problem = Some("This window has no OpenGL, which Fireside needs for video.".into());
                    None
                }
            },
            Err(e) => {
                missing = matches!(e, Error::Load(_));
                problem = Some(e.to_string());
                None
            }
        };

        let channels = Channels::load(&paths.channels);
        #[cfg(target_os = "macos")]
        {
            let ctx = cc.egui_ctx.clone();
            crate::mac_open::on_open(move || ctx.request_repaint());
        }
        if let Some(listener) = &instance {
            let ctx = cc.egui_ctx.clone();
            listener.on_request(move || ctx.request_repaint());
        }
        let mut app = App {
            settings_tab: SettingsTab::Appearance,
            follower,
            settings_back: Page::Home,
            applied: settings.clone(),
            awake: Awake::default(),
            hearth: ui::Hearth::default(),
            instance,
            arrived: String::new(),
            cast: None,
            devices: Vec::new(),
            looking_for_devices: false,
            looked_for_devices: false,
            mini: None,
            media: None,
            media_tried: false,
            art_for: String::new(),
            now_art: None,
            fetching: Vec::new(),
            tv_favorites_only: false,
            setup: if missing && install::possible() {
                Setup::Ready
            } else {
                Setup::No
            },
            legal_tab: LegalTab::Privacy,
            legal_doc: None,
            legal_back: Page::Home,
            channels,
            tv_choosing: false,
            tv_group: String::new(),
            thumbs: Thumbs::new(paths.cache.join("pictures"), &cc.egui_ctx),
            music: None,
            music_progress: None,
            music_tab: MusicTab::Albums,
            album_back: Page::Music,
            playlists: playlist::saved(&paths.playlists),
            saved_settings: settings.clone(),
            palette: sedge_theme::palette(&settings.theme, &settings.scheme, &settings.accent, true),
            themed: None,
            paths,
            settings,
            save_due: None,
            player,
            problem,
            video,
            page: Page::Home,
            back: Page::Home,
            contents: Contents::default(),
            contents_serial: 0,
            search: String::new(),
            dialog: None,
            notice: None,
            volume_shown_until: Instant::now(),
            last_pointer: Instant::now(),
            controls_held: false,
            sleep: None,
            sleep_item: None,
            audio_only: false,
            shuffled: false,
            sender,
            receiver,
            picking: false,
            pick_requested: None,
            title: String::new(),
            history_due: None,
            open_menu: false,
            selftest: SelfTest::from_env(),
            repaint: cc.egui_ctx.clone(),
        };
        if let Some(player) = &mut app.player {
            player.set_names(app.channels.names());
            // So the usual subtitle font is there on every system.
            let fonts = app.paths.cache.join("fonts");
            let file = fonts.join("PublicSans.ttf");
            if file.exists() || store::write(&file, sedge_theme::PUBLIC_SANS).is_ok() {
                player.set_fonts_folder(&fonts.to_string_lossy());
            }
        }
        if !inputs.is_empty() {
            app.open(&inputs, 0);
        }
        app
    }

    pub fn notify(&mut self, text: impl Into<String>) {
        let text = text.into();
        let seconds = 4 + text.len() as u64 / 25;
        self.notice = Some((text, Instant::now() + Duration::from_secs(seconds)));
    }

    pub fn notice(&self) -> Option<&str> {
        self.notice.as_ref().map(|(text, _)| text.as_str())
    }

    /// Replaces the queue and shows what's playing.
    pub fn open(&mut self, inputs: &[String], start: usize) {
        self.play(inputs, start, true);
    }

    /// Replaces the queue, showing what's playing only if `show`.
    pub fn play(&mut self, inputs: &[String], start: usize, show: bool) {
        let Some(player) = &mut self.player else { return };
        self.shuffled = false;
        if self.audio_only {
            self.audio_only = false;
            let _ = player.mpv().set("vid", "auto");
        }
        if player.open(inputs, start) > 0 {
            if show {
                self.go(Page::Playing);
            }
            self.last_pointer = Instant::now();
        }
    }

    pub fn open_as_audio(&mut self, inputs: &[String], start: usize) {
        self.open(inputs, start);
        self.set_audio_only(true);
    }

    pub fn set_audio_only(&mut self, on: bool) {
        if let Some(player) = &mut self.player {
            self.audio_only = on;
            let _ = player.mpv().set("vid", if on { "no" } else { "auto" });
        }
    }

    pub fn enqueue(&mut self, inputs: &[String]) {
        if let Some(player) = &mut self.player {
            let added = player.enqueue(inputs);
            self.notify(match added {
                0 => "Nothing there to add.".to_string(),
                1 => "Added to the queue.".to_string(),
                n => format!("Added {n} items to the queue."),
            });
        }
    }

    pub fn go(&mut self, page: Page) {
        if self.page == page && !matches!(page, Page::Videos | Page::Music) {
            return;
        }
        if page == Page::Settings && self.page != Page::Settings {
            self.settings_back = self.page.clone();
        }
        if page == Page::Legal && self.page != Page::Legal {
            self.legal_back = self.page.clone();
            self.legal_doc = None;
        }
        if matches!(page, Page::Album(_)) && matches!(self.page, Page::Music | Page::Artist(_)) {
            self.album_back = self.page.clone();
        }
        // Coming into the music pages looks for changes; moving among them doesn't.
        if page.is_music() && (self.music.is_none() || !(self.page.is_music() || self.page == Page::Playing))
        {
            self.scan_music();
        }
        if page == Page::Playing && self.page != Page::Playing {
            self.back = self.page.clone();
        }
        self.page = page;
        self.search.clear();
        self.refresh();
    }

    /// The "Look again" button: reads the page and its pictures afresh.
    pub fn look_again(&mut self) {
        self.thumbs.clear();
        if self.page.is_music() {
            self.scan_music();
        } else {
            self.refresh();
        }
    }

    /// Reads the music folder in the background. What was found before stays on screen.
    fn scan_music(&mut self) {
        if self.music_progress.is_some() {
            return;
        }
        self.music_progress = Some((0, 0));
        let cache = self.paths.cache.join("music.json");
        let (sender, ctx) = (self.sender.clone(), self.repaint.clone());
        std::thread::spawn(move || {
            let library = media_folder(Kind::Audio).map(|folder| {
                let songs = music::scan(&folder, &cache, |done, total| {
                    let _ = sender.send(Message::MusicProgress(done, total));
                    ctx.request_repaint();
                });
                Arc::new(music::Library::new(songs))
            });
            let _ = sender.send(Message::Music(library));
            ctx.request_repaint();
        });
    }

    /// "Artist · Album" for a song, from the library or else what the player read.
    pub fn credit(&self, location: &str) -> String {
        if let Some(status) = self.player.as_ref().map(|p| &p.status)
            && status.location == location
            && !status.artist.is_empty()
        {
            let parts: Vec<&str> = [status.artist.as_str(), status.album.as_str()]
                .into_iter()
                .filter(|p| !p.is_empty())
                .collect();
            return parts.join(" · ");
        }
        let song = self
            .music
            .iter()
            .flat_map(|l| &l.songs)
            .find(|s| s.location == location);
        song.map_or_else(String::new, |s| {
            let parts: Vec<&str> = [s.artist.as_str(), s.album.as_str()]
                .into_iter()
                .filter(|p| !p.is_empty())
                .collect();
            parts.join(" · ")
        })
    }

    pub fn clear_history(&mut self) {
        if let Some(player) = &mut self.player {
            player.history = History::default();
            player.history_changed = true;
            self.notify("Viewing history cleared.");
        }
    }

    /// Saves the channels and tells the player what they're called.
    pub fn channels_changed(&mut self) {
        if let Err(e) = self.channels.save(&self.paths.channels) {
            self.notify(format!("Your channels couldn't be saved: {e}"));
        }
        if let Some(player) = &mut self.player {
            player.set_names(self.channels.names());
        }
    }

    /// Saves what an import brought in and says how it went.
    fn imported(&mut self, result: Result<Imported, String>) {
        match result {
            Ok(found) => {
                self.channels_changed();
                let count = |n: usize| format!("{n} channel{}", if n == 1 { "" } else { "s" });
                let mut text = if found.added > 0 {
                    format!("Added {}.", count(found.added))
                } else {
                    "No new channels.".to_string()
                };
                if found.already_there > 0 {
                    text.push_str(&format!(" {} already there.", found.already_there));
                }
                if found.removed > 0 {
                    text.push_str(&format!(" Removed {} no longer listed.", count(found.removed)));
                }
                self.notify(text);
            }
            Err(why) => self.notify(why),
        }
    }

    pub fn import_channels(&mut self, path: &std::path::Path) {
        let result = self.channels.import(path);
        self.imported(result);
    }

    /// Downloads the channel list at a web address. Returns false if it isn't one.
    pub fn fetch_list(&mut self, url: &str) -> bool {
        let url = url.trim().to_string();
        if !net::is_web(&url) {
            self.notify("A list's web address starts with http:// or https://.");
            return false;
        }
        if !self.fetching.contains(&url) {
            self.fetching.push(url.clone());
            self.notify("Downloading the channel list…");
            let (sender, ctx) = (self.sender.clone(), self.repaint.clone());
            std::thread::spawn(move || {
                let result = tv::download(&url);
                let _ = sender.send(Message::ListFetched(url, result));
                ctx.request_repaint();
            });
        }
        true
    }

    pub fn toggle_mini(&mut self, ctx: &egui::Context) {
        if self.mini.is_some() {
            self.leave_mini(ctx);
        } else {
            self.enter_mini(ctx);
        }
    }

    fn enter_mini(&mut self, ctx: &egui::Context) {
        let Some(status) = self.player.as_ref().map(|p| &p.status) else {
            return;
        };
        if !status.loaded() && status.queue.is_empty() {
            self.notify("Play something first, then open the mini player.");
            return;
        }
        let video = status.has_video() && !self.audio_only && self.cast.is_none();
        let (size, maximized) = ctx.input(|i| {
            let view = i.viewport();
            (
                view.inner_rect.map_or(egui::vec2(1100.0, 680.0), |r| r.size()),
                view.maximized.unwrap_or(false),
            )
        });
        let small = if video {
            egui::vec2(420.0, 236.0)
        } else {
            egui::vec2(400.0, 116.0)
        };
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
        ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(egui::vec2(300.0, 100.0)));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(small));
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
        self.dialog = None;
        self.mini = Some(Mini { size, maximized });
    }

    pub fn leave_mini(&mut self, ctx: &egui::Context) {
        let Some(mini) = self.mini.take() else { return };
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(SMALLEST));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(mini.size));
        ctx.send_viewport_cmd(ViewportCommand::Maximized(mini.maximized));
    }

    fn now_playing(&mut self) -> NowPlaying {
        let location = match &self.player {
            Some(p) if p.status.loaded() => p.status.location.clone(),
            _ => String::new(),
        };
        if location != self.art_for {
            self.art_for = location.clone();
            self.now_art = None;
            if !location.is_empty() && !media::is_stream(&location) {
                let (sender, ctx) = (self.sender.clone(), self.repaint.clone());
                let cache = self.paths.cache.join("pictures");
                std::thread::spawn(move || {
                    let kept = art::picture(std::path::Path::new(&location), &cache);
                    let _ = sender.send(Message::NowArt(location, kept));
                    ctx.request_repaint();
                });
            }
        }
        let now = self.now();
        let volume = self.level().0;
        let Some(player) = &self.player else {
            return NowPlaying::default();
        };
        let status = &player.status;
        if !status.loaded() && !player.is_tuned() {
            return NowPlaying {
                volume,
                ..NowPlaying::default()
            };
        }
        NowPlaying {
            playback: if now.paused {
                Playback::Paused
            } else {
                Playback::Playing
            },
            title: status.heading(),
            artist: status.artist.clone(),
            album: status.album.clone(),
            location: status.location.clone(),
            art: self.now_art.clone(),
            duration: if player.is_tuned() { 0.0 } else { now.duration },
            position: now.position,
            volume,
            can_next: player.has_next(),
            can_previous: status.loaded() || player.is_tuned(),
        }
    }

    fn media_command(&mut self, command: MediaCommand, ctx: &egui::Context) {
        match command {
            MediaCommand::Play => self.set_playing(true),
            MediaCommand::Pause => self.set_playing(false),
            MediaCommand::Toggle => self.toggle_play(),
            MediaCommand::Next => self.next_item(),
            MediaCommand::Previous => self.previous_item(),
            MediaCommand::Stop => self.stop_all(),
            MediaCommand::SeekBy(by) => self.skip(by),
            MediaCommand::SeekTo(to) => self.seek_to(to),
            MediaCommand::Volume(level) => self.set_volume(level),
            MediaCommand::Raise => ctx.send_viewport_cmd(ViewportCommand::Focus),
            MediaCommand::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),
        }
    }

    fn run_media_keys(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        if !self.media_tried {
            self.media_tried = true;
            if self.player.is_some() {
                let wake = ctx.clone();
                self.media = MediaKeys::new(frame, move || wake.request_repaint());
            }
        }
        while let Some(command) = self.media.as_mut().and_then(MediaKeys::command) {
            self.media_command(command, ctx);
        }
        if self.media.is_some() {
            let now = self.now_playing();
            if let Some(media) = &mut self.media {
                media.update(&now);
            }
        }
    }

    /// Returns false, and says why, if the channel couldn't be added.
    pub fn add_channel(&mut self, name: &str, url: &str, group: &str) -> bool {
        match self.channels.add(name, url, group) {
            Ok(()) => {
                self.channels_changed();
                self.notify("Channel added.");
                true
            }
            Err(why) => {
                self.notify(why);
                false
            }
        }
    }

    pub fn remove_channels(&mut self, urls: &[String]) {
        self.channels.remove(urls);
        if self.channels.all.is_empty() {
            self.tv_choosing = false;
        }
        self.channels_changed();
    }

    /// Watches a channel; next and previous flip through `lineup`.
    pub fn tune(&mut self, lineup: Vec<String>, at: usize) {
        if let Some(player) = &mut self.player {
            self.audio_only = false;
            let _ = player.mpv().set("vid", "auto");
            player.tune(lineup, at);
            self.go(Page::Playing);
            self.last_pointer = Instant::now();
        }
    }

    /// Asks the system to install the playback library; it asks for the password itself.
    pub fn install_library(&mut self) {
        if matches!(self.setup, Setup::Ready | Setup::Failed(_)) {
            self.setup = Setup::Working;
            let (sender, ctx) = (self.sender.clone(), self.repaint.clone());
            std::thread::spawn(move || {
                let _ = sender.send(Message::Installed(install::libmpv()));
                ctx.request_repaint();
            });
        }
    }

    pub fn shuffle_of(&self, items: &[String]) -> Vec<String> {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64);
        library::shuffled(items, seed)
    }

    /// Reads the current page's folder or list again, in the background.
    pub fn refresh(&mut self) {
        self.contents_serial += 1;
        let serial = self.contents_serial;
        self.contents = Contents {
            loading: true,
            ..Contents::default()
        };
        let page = self.page.clone();
        let (sender, ctx) = (self.sender.clone(), self.repaint.clone());
        std::thread::spawn(move || {
            let contents = read_page(&page);
            if sender.send(Message::Listed(serial, contents)).is_ok() {
                ctx.request_repaint();
            }
        });
    }

    pub fn is_favorite(&self, folder: &std::path::Path) -> bool {
        self.settings
            .favorites
            .iter()
            .any(|f| std::path::Path::new(f) == folder)
    }

    pub fn toggle_favorite(&mut self, folder: &std::path::Path) {
        if self.is_favorite(folder) {
            self.settings
                .favorites
                .retain(|f| std::path::Path::new(f) != folder);
        } else {
            self.settings
                .favorites
                .push(folder.to_string_lossy().into_owned());
        }
    }

    pub fn save_playlist(&mut self, name: &str, items: &[String]) {
        let Some(file) = playlist::file_name(name) else {
            self.notify("Give the playlist a name.");
            return;
        };
        let path = self.paths.playlists.join(file);
        if path.exists() {
            self.notify("A playlist with that name already exists.");
        } else if let Err(e) = playlist::write(&path, items) {
            self.notify(format!("The playlist couldn't be saved: {e}"));
        } else {
            self.playlists = playlist::saved(&self.paths.playlists);
            self.notify("Playlist saved.");
        }
    }

    pub fn add_to_playlist(&mut self, path: &std::path::Path, items: &[String]) {
        let result = playlist::read(path).and_then(|mut all| {
            all.extend_from_slice(items);
            playlist::write(path, &all)
        });
        match result {
            Ok(()) => self.notify("Added to the playlist."),
            Err(e) => self.notify(format!("The playlist couldn't be changed: {e}")),
        }
        if self.page == Page::Playlist(path.to_path_buf()) {
            self.refresh();
        }
    }

    pub fn remove_from_playlist(&mut self, path: &std::path::Path, index: usize) {
        let result = playlist::read(path).and_then(|mut all| {
            if index < all.len() {
                all.remove(index);
            }
            playlist::write(path, &all)
        });
        if let Err(e) = result {
            self.notify(format!("The playlist couldn't be changed: {e}"));
        }
        self.refresh();
    }

    pub fn delete_playlist(&mut self, path: &std::path::Path) {
        if let Err(e) = std::fs::remove_file(path) {
            self.notify(format!("The playlist couldn't be deleted: {e}"));
        }
        self.playlists = playlist::saved(&self.paths.playlists);
        if self.page == Page::Playlist(path.to_path_buf()) {
            self.go(Page::Home);
        }
    }

    pub fn queue_locations(&self) -> Vec<String> {
        self.player
            .iter()
            .flat_map(|p| p.status.queue.iter().map(|e| e.location.clone()))
            .collect()
    }

    pub fn snapshot_folder(&self) -> PathBuf {
        if self.settings.snapshot_dir.is_empty() {
            paths::pictures()
                .unwrap_or_else(std::env::temp_dir)
                .join("Fireside")
        } else {
            PathBuf::from(&self.settings.snapshot_dir)
        }
    }

    pub fn cycle_fit(&mut self) {
        let at = FITS.iter().position(|f| f.0 == self.settings.fit).unwrap_or(0);
        let (id, name) = FITS[(at + 1) % FITS.len()];
        self.settings.fit = id.into();
        self.notify(name);
    }

    /// Tells the player about settings changed since last time.
    fn apply_settings(&mut self) {
        if self.settings == self.applied {
            return;
        }
        let (new, old) = (&self.settings, &self.applied);
        if let Some(player) = &mut self.player {
            if new.resume != old.resume {
                player.set_resume(new.resume);
            }
            if new.autoplay_next != old.autoplay_next {
                player.set_autoplay(new.autoplay_next && self.sleep != Some(Sleep::EndOfItem));
            }
            if (new.eq_on, new.eq_bands) != (old.eq_on, old.eq_bands) {
                player.set_equalizer(new.eq_on, &new.eq_bands);
            }
            let viewing = |s: &Settings| {
                (
                    [s.brightness, s.contrast, s.saturation, s.hue, s.gamma, s.sub_size],
                    s.fit.clone(),
                    s.sub_font.clone(),
                    s.sub_auto,
                )
            };
            if viewing(new) != viewing(old) {
                player.set_viewing(new);
            }
        }
        self.applied = self.settings.clone();
    }

    /// Things to do when something starts, and while it plays.
    fn watch_playback(&mut self, ctx: &egui::Context) {
        let status = self.player.as_ref().map(|p| &p.status);
        let video = status.is_some_and(|s| s.loaded() && s.has_video()) && !self.audio_only;
        let playing = status.is_some_and(|s| !s.paused);
        if let Some(status) = status
            && video
            && status.location != self.arrived
        {
            self.arrived = status.location.clone();
            if self.settings.start_fullscreen
                && self.page == Page::Playing
                && self.mini.is_none()
                && !is_fullscreen(ctx)
            {
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(true));
            }
        }
        self.awake
            .set(self.settings.inhibit && video && playing && self.cast.is_none());
    }

    /// Takes on what a later start of Fireside, or the Mac's Finder, asked for.
    fn hear_other_starts(&mut self, ctx: &egui::Context) {
        #[cfg(target_os = "macos")]
        {
            let files = crate::mac_open::take();
            if !files.is_empty() {
                self.open(&files, 0);
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
        }
        while let Some(open) = self.instance.as_ref().and_then(instance::Listener::request) {
            if !open.is_empty() {
                self.open(&open, 0);
            }
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
            // Some systems won't let a window raise itself, only ask.
            ctx.send_viewport_cmd(ViewportCommand::RequestUserAttention(
                egui::UserAttentionType::Informational,
            ));
        }
    }

    pub fn snapshot(&mut self) {
        let folder = self.snapshot_folder();
        let Some(player) = &mut self.player else { return };
        if !player.status.has_video() {
            self.notify("Snapshots need a video.");
            return;
        }
        let stem = playlist::file_name(&format!(
            "{} at {}",
            player.status.title,
            media::clock(player.status.position).replace(':', ".")
        ))
        .map_or_else(
            || "snapshot".to_string(),
            |f| f.trim_end_matches(".m3u8").to_string(),
        );
        if std::fs::create_dir_all(&folder).is_err() {
            self.notify("The Pictures folder couldn't be written to.");
            return;
        }
        let mut path = folder.join(format!("{stem}.png"));
        for n in 2..1000 {
            if !path.exists() {
                break;
            }
            path = folder.join(format!("{stem} ({n}).png"));
        }
        if player.snapshot(&path.to_string_lossy()) {
            self.notify(format!("Snapshot saved to {}", path.display()));
        }
    }

    pub fn set_volume(&mut self, volume: f64) {
        let Some(player) = &mut self.player else { return };
        self.settings.volume = volume.clamp(0.0, 1.0);
        self.settings.muted = false;
        player.set_volume(self.settings.volume);
        match &self.cast {
            // This computer stays silent while the TV plays.
            Some(cast) => cast.session.send(Command::Volume(self.settings.volume)),
            None => player.set_muted(false),
        }
        self.volume_shown_until = Instant::now() + Duration::from_millis(900);
    }

    pub fn toggle_mute(&mut self) {
        let muted = !self.level().1;
        self.settings.muted = muted;
        match (&self.cast, &mut self.player) {
            (Some(cast), _) => {
                cast.session
                    .send(Command::Volume(if muted { 0.0 } else { self.settings.volume }))
            }
            (None, Some(player)) => player.set_muted(muted),
            (None, None) => {}
        }
    }

    pub fn set_speed(&mut self, speed: f64) {
        if let Some(player) = &mut self.player {
            player.set_speed(speed);
            self.settings.speed = player.status.speed;
        }
    }

    pub fn cycle_repeat(&mut self) {
        let next = match self.settings.repeat.as_str() {
            "off" => "all",
            "all" => "one",
            _ => "off",
        };
        self.settings.repeat = next.into();
        if let Some(player) = &mut self.player {
            player.set_repeat(next);
        }
    }

    pub fn toggle_shuffle(&mut self) {
        if let Some(player) = &mut self.player {
            self.shuffled = !self.shuffled;
            player.shuffle(self.shuffled);
        }
    }

    pub fn set_sleep(&mut self, sleep: Option<Sleep>) {
        let Some(player) = &mut self.player else { return };
        if self.sleep.is_some() {
            // Undo anything a running timer changed.
            player.set_volume(self.settings.volume);
        }
        player.set_autoplay(self.settings.autoplay_next && sleep != Some(Sleep::EndOfItem));
        self.sleep = sleep;
        self.sleep_item = player.status.queue_index();
    }

    fn run_sleep_timer(&mut self, ctx: &egui::Context) {
        const FADE: f64 = 10.0;
        let Some(sleep) = self.sleep else { return };
        let Some(player) = &mut self.player else { return };
        let done = match sleep {
            Sleep::At(when) => {
                let left = when.saturating_duration_since(Instant::now()).as_secs_f64();
                if left < FADE {
                    player.set_volume(self.settings.volume * left / FADE);
                    ctx.request_repaint_after(Duration::from_millis(100));
                } else {
                    ctx.request_repaint_after(Duration::from_secs_f64((left - FADE).min(30.0)));
                }
                left <= 0.0
            }
            Sleep::EndOfItem => {
                let status = &player.status;
                let ended =
                    status.paused && status.duration > 0.0 && status.position >= status.duration - 0.5;
                ended || !status.loaded() || status.queue_index() != self.sleep_item
            }
        };
        if done {
            self.set_playing(false);
            self.set_sleep(None);
            self.notify("The sleep timer stopped playback.");
        }
    }

    pub fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        let full = is_fullscreen(ctx);
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(!full));
        self.last_pointer = Instant::now();
    }

    /// Opens the system's file chooser without holding up playback.
    fn start_pick(&mut self, pick: Pick, frame: &eframe::Frame) {
        if self.picking {
            return;
        }
        self.picking = true;
        let dialog = rfd::AsyncFileDialog::new().set_parent(frame);
        // The dialog is created here, on the main thread, as macOS requires.
        let future: std::pin::Pin<Box<dyn Future<Output = Vec<rfd::FileHandle>> + Send>> = match pick {
            Pick::Files => {
                let all: Vec<&str> = [media::VIDEO, media::AUDIO, media::PLAYLIST].concat();
                let chosen = dialog
                    .set_title("Open")
                    .add_filter("Media", &all)
                    .add_filter("All files", &["*"])
                    .pick_files();
                Box::pin(async move { chosen.await.unwrap_or_default() })
            }
            Pick::SnapshotFolder => {
                let chosen = dialog.set_title("Save snapshots in").pick_folder();
                Box::pin(async move { chosen.await.into_iter().collect() })
            }
            Pick::Folder => {
                let chosen = dialog.set_title("Open a folder").pick_folder();
                Box::pin(async move { chosen.await.into_iter().collect() })
            }
            Pick::Channels => {
                let chosen = dialog
                    .set_title("Add a channel list")
                    .add_filter("Channel lists (.m3u, .m3u8)", &["m3u", "m3u8"])
                    .pick_file();
                Box::pin(async move { chosen.await.into_iter().collect() })
            }
            Pick::Subtitles => {
                let chosen = dialog
                    .set_title("Add subtitles")
                    .add_filter("Subtitles", &["srt", "ass", "ssa", "vtt", "sub"])
                    .pick_file();
                Box::pin(async move { chosen.await.into_iter().collect() })
            }
        };
        let (sender, ctx) = (self.sender.clone(), self.repaint.clone());
        std::thread::spawn(move || {
            let files = pollster::block_on(future)
                .iter()
                .map(|f| f.path().to_string_lossy().into_owned())
                .collect();
            let _ = sender.send(Message::Picked(pick, files));
            ctx.request_repaint();
        });
    }

    fn receive(&mut self) {
        while let Ok(message) = self.receiver.try_recv() {
            match message {
                Message::Listed(serial, contents) => {
                    if serial == self.contents_serial {
                        self.contents = contents;
                    }
                }
                Message::MusicProgress(done, total) => self.music_progress = Some((done, total)),
                Message::Music(library) => {
                    self.music = library;
                    self.music_progress = None;
                }
                Message::Installed(result) => match result.and_then(|()| {
                    install::restart().map_err(|e| format!("Installed. Please open Fireside again. ({e})"))
                }) {
                    // The new copy is starting; this one has nothing left to do.
                    Ok(()) => self.repaint.send_viewport_cmd(ViewportCommand::Close),
                    Err(why) => self.setup = Setup::Failed(why),
                },
                Message::Devices(found) => {
                    self.devices = found;
                    self.looking_for_devices = false;
                }
                Message::ListFetched(url, result) => {
                    self.fetching.retain(|u| *u != url);
                    let result = result.and_then(|bytes| self.channels.import_web(&url, &bytes));
                    self.imported(result);
                }
                Message::NowArt(location, kept) => {
                    if location == self.art_for {
                        self.now_art = kept.map(|k| file_address(&k));
                    }
                }
                Message::Picked(pick, files) => {
                    self.picking = false;
                    let Some(first) = files.first() else { continue };
                    match pick {
                        Pick::Files => self.open(&files, 0),
                        Pick::SnapshotFolder => self.settings.snapshot_dir = first.clone(),
                        Pick::Folder => self.go(Page::Folder(PathBuf::from(first))),
                        Pick::Channels => self.import_channels(std::path::Path::new(first)),
                        Pick::Subtitles => {
                            if let Some(player) = &mut self.player {
                                player.add_subtitles(first);
                            }
                        }
                    }
                }
            }
        }
    }

    fn drops(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if dropped.is_empty() {
            return;
        }
        // A list dropped on the Live TV page is added to the channels, not played.
        let list = |f: &PathBuf| {
            f.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("m3u") || e.eq_ignore_ascii_case("m3u8"))
        };
        if self.page == Page::LiveTv && dropped.iter().all(list) {
            for file in &dropped {
                self.import_channels(file);
            }
            return;
        }
        if let [only] = dropped.as_slice() {
            if only.is_dir() {
                self.go(Page::Folder(only.clone()));
                return;
            }
            let name = only.to_string_lossy();
            let subtitle = ["srt", "ass", "ssa", "vtt", "sub"]
                .iter()
                .any(|e| only.extension().is_some_and(|x| x.eq_ignore_ascii_case(e)));
            if let Some(player) = self.player.as_mut().filter(|p| subtitle && p.status.loaded()) {
                player.add_subtitles(&name);
                return;
            }
        }
        let files: Vec<String> = dropped.iter().map(|p| p.to_string_lossy().into_owned()).collect();
        self.open(&files, 0);
    }

    fn apply_theme(&mut self, ctx: &egui::Context) {
        // Another app (or Grove) changed the shared look; the settings save themselves.
        let s = &mut self.settings;
        self.follower
            .poll(ctx, &mut s.theme, &mut s.scheme, &mut s.accent);
        // egui follows the system until told otherwise, which is how its choice is read.
        let system_dark = ctx.system_theme().is_none_or(|t| t == egui::Theme::Dark);
        let key = (
            self.settings.theme.clone(),
            self.settings.scheme.clone(),
            self.settings.accent.clone(),
            system_dark,
        );
        if self.themed.as_ref() != Some(&key) {
            self.palette = sedge_theme::palette(&key.0, &key.1, &key.2, system_dark);
            sedge_theme::apply(ctx, &self.palette);
            self.themed = Some(key);
        }
    }

    fn keep(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        if self.settings != self.saved_settings && self.save_due.is_none() {
            self.save_due = Some(now + Duration::from_secs(1));
            ctx.request_repaint_after(Duration::from_millis(1100));
        }
        if self.save_due.is_some_and(|due| now >= due) {
            self.save_settings();
        }
        if self.player.as_ref().is_some_and(|p| p.history_changed) && self.history_due.is_none() {
            self.history_due = Some(now + Duration::from_secs(2));
            ctx.request_repaint_after(Duration::from_millis(2100));
        }
        if self.history_due.is_some_and(|due| now >= due) {
            self.save_history();
        }
    }

    fn save_settings(&mut self) {
        self.save_due = None;
        if let Err(e) = store::save(&self.paths.settings, &self.settings) {
            self.notify(format!("Settings couldn't be saved: {e}"));
        }
        self.saved_settings = self.settings.clone();
    }

    fn save_history(&mut self) {
        self.history_due = None;
        if let Some(player) = &mut self.player {
            player.history_changed = false;
            if let Err(e) = store::save(&self.paths.history, &player.history) {
                eprintln!("fireside: history couldn't be saved: {e}");
            }
        }
    }
}

pub fn is_fullscreen(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.viewport().fullscreen.unwrap_or(false))
}

/// The system's Videos or Music folder, if it has a proper one.
fn media_folder(kind: Kind) -> Option<PathBuf> {
    let folder = if kind == Kind::Video {
        paths::videos()
    } else {
        paths::music()
    };
    // Without a folder of its own the system may point at the home folder; scanning all
    // of that isn't what anyone asked for.
    folder.filter(|f| f.is_dir() && Some(f) != paths::home().as_ref())
}

fn read_page(page: &Page) -> Contents {
    let strings = |paths: Vec<PathBuf>| paths.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    let mut out = Contents::default();
    match page {
        Page::Videos => match media_folder(Kind::Video) {
            Some(folder) => out.files = strings(library::collect(&folder, &[Kind::Video])),
            None => out.problem = Some("There's no folder for videos on your computer yet.".into()),
        },
        Page::Folder(folder) => match library::list(folder) {
            Ok(listing) => {
                out.folders = listing.folders;
                out.files = strings(listing.files);
            }
            Err(e) => out.problem = Some(format!("This folder couldn't be opened: {e}")),
        },
        Page::Playlist(path) => match playlist::read(path) {
            Ok(items) => out.files = items,
            Err(e) => out.problem = Some(format!("This playlist couldn't be read: {e}")),
        },
        // The music pages draw from the music library instead.
        Page::Home
        | Page::Playing
        | Page::Settings
        | Page::Legal
        | Page::LiveTv
        | Page::Music
        | Page::Album(_)
        | Page::Artist(_) => {}
    }
    out
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.apply_theme(ctx);
        self.receive();
        self.thumbs.update(ctx);
        if let Some(player) = &mut self.player {
            player.poll();
            if let Some(error) = player.status.error.take() {
                self.notify(error);
            }
        }
        self.hear_other_starts(ctx);
        self.drops(ctx);
        self.apply_settings();
        self.run_cast();
        self.watch_playback(ctx);
        self.run_media_keys(ctx, frame);
        if !self.settings.live_tv && self.page == Page::LiveTv {
            self.go(Page::Home);
        }
        self.run_sleep_timer(ctx);
        if let Some(pick) = self.pick_requested.take() {
            self.start_pick(pick, frame);
        }
        if let Some((_, until)) = &self.notice {
            let now = Instant::now();
            if now >= *until {
                self.notice = None;
            } else {
                ctx.request_repaint_after(*until - now);
            }
        }
        let title = match &self.player {
            Some(p) if p.status.loaded() => format!("{} — Fireside", p.status.title),
            _ => "Fireside".into(),
        };
        if title != self.title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.title = title;
        }
        self.keep(ctx);
        if let Some(mut test) = self.selftest.take() {
            test.step(self, ctx);
            self.selftest = Some(test);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui::draw(self, ui);
    }

    fn on_exit(&mut self, gl: Option<&glow::Context>) {
        if let Some(cast) = self.cast.take() {
            // Remember where the TV had got to, and tell it to stop.
            if let Some(player) = &mut self.player {
                player.status.position = cast.report.position.max(player.status.position);
            }
            cast.session.finish();
        }
        if let Some(player) = &mut self.player {
            player.remember();
        }
        self.save_history();
        if self.settings != self.saved_settings {
            self.save_settings();
        }
        self.awake.set(false);
        self.instance = None;
        if let Some(video) = self.video.take() {
            video.close(gl);
        }
    }
}
