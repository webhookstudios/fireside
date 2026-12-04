//! MPRIS, the D-Bus interface Linux desktops use for media keys and media controls.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;
use zbus::interface;
use zbus::zvariant::{ObjectPath, OwnedValue, Value};

use super::{MediaCommand, NowPlaying, Playback};

const PATH: &str = "/org/mpris/MediaPlayer2";
const NAME: &str = "org.mpris.MediaPlayer2.fireside";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";

#[derive(Default)]
struct Shared {
    now: NowPlaying,
    /// Counts items, so each gets its own track id.
    track: u64,
    /// When `now.position` was true.
    at: Option<Instant>,
}

impl Shared {
    fn position(&self) -> i64 {
        let drift = match (self.now.playback, self.at) {
            (Playback::Playing, Some(at)) => at.elapsed().as_secs_f64(),
            _ => 0.0,
        };
        micros(self.now.position + drift.min(5.0))
    }

    fn track_id(&self) -> String {
        if self.now.playback == Playback::Stopped {
            "/org/mpris/MediaPlayer2/TrackList/NoTrack".into()
        } else {
            format!("/io/github/webhookstudios/Fireside/track{}", self.track)
        }
    }

    fn status(&self) -> &'static str {
        match self.now.playback {
            Playback::Playing => "Playing",
            Playback::Paused => "Paused",
            Playback::Stopped => "Stopped",
        }
    }

    fn metadata(&self) -> HashMap<String, OwnedValue> {
        let now = &self.now;
        let mut out: Vec<(&str, Value<'_>)> = Vec::new();
        if let Ok(id) = ObjectPath::try_from(self.track_id()) {
            out.push(("mpris:trackid", id.into()));
        }
        if now.playback != Playback::Stopped {
            out.push(("xesam:title", now.title.clone().into()));
            if !now.artist.is_empty() {
                out.push(("xesam:artist", vec![now.artist.clone()].into()));
            }
            if !now.album.is_empty() {
                out.push(("xesam:album", now.album.clone().into()));
            }
            if now.duration > 0.0 {
                out.push(("mpris:length", micros(now.duration).into()));
            }
            if let Some(art) = &now.art {
                out.push(("mpris:artUrl", art.clone().into()));
            }
        }
        out.into_iter()
            .filter_map(|(k, v)| Some((k.to_string(), OwnedValue::try_from(v).ok()?)))
            .collect()
    }
}

fn micros(seconds: f64) -> i64 {
    (seconds * 1e6) as i64
}

#[derive(Clone)]
struct Link {
    shared: Arc<Mutex<Shared>>,
    commands: Sender<MediaCommand>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl Link {
    fn ask(&self, command: MediaCommand) {
        if self.commands.send(command).is_ok() {
            (self.wake)();
        }
    }

    fn read<T>(&self, f: impl FnOnce(&Shared) -> T) -> T {
        f(&self.shared.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

struct Application(Link);

#[interface(name = "org.mpris.MediaPlayer2")]
impl Application {
    fn raise(&self) {
        self.0.ask(MediaCommand::Raise);
    }

    fn quit(&self) {
        self.0.ask(MediaCommand::Quit);
    }

    #[zbus(property)]
    fn can_quit(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_raise(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn has_track_list(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn identity(&self) -> &str {
        "Fireside"
    }

    #[zbus(property)]
    fn desktop_entry(&self) -> &str {
        "io.github.webhookstudios.Fireside"
    }

    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<String> {
        Vec::new()
    }

    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<String> {
        Vec::new()
    }
}

struct Controls(Link);

#[interface(name = "org.mpris.MediaPlayer2.Player")]
impl Controls {
    fn next(&self) {
        self.0.ask(MediaCommand::Next);
    }

    fn previous(&self) {
        self.0.ask(MediaCommand::Previous);
    }

    fn pause(&self) {
        self.0.ask(MediaCommand::Pause);
    }

    fn play_pause(&self) {
        self.0.ask(MediaCommand::Toggle);
    }

    fn stop(&self) {
        self.0.ask(MediaCommand::Stop);
    }

    fn play(&self) {
        self.0.ask(MediaCommand::Play);
    }

    fn seek(&self, offset: i64) {
        self.0.ask(MediaCommand::SeekBy(offset as f64 / 1e6));
    }

    fn set_position(&self, track: ObjectPath<'_>, position: i64) {
        // A request about an item that has since changed is ignored.
        if self.0.read(|s| s.track_id() == track.as_str()) && position >= 0 {
            self.0.ask(MediaCommand::SeekTo(position as f64 / 1e6));
        }
    }

    fn open_uri(&self, _uri: &str) {}

    #[zbus(property)]
    fn playback_status(&self) -> &str {
        self.0.read(Shared::status)
    }

    #[zbus(property)]
    fn rate(&self) -> f64 {
        1.0
    }

    #[zbus(property)]
    fn minimum_rate(&self) -> f64 {
        1.0
    }

    #[zbus(property)]
    fn maximum_rate(&self) -> f64 {
        1.0
    }

    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, OwnedValue> {
        self.0.read(Shared::metadata)
    }

    #[zbus(property)]
    fn volume(&self) -> f64 {
        self.0.read(|s| s.now.volume)
    }

    #[zbus(property)]
    fn set_volume(&mut self, volume: f64) {
        self.0.ask(MediaCommand::Volume(volume.clamp(0.0, 1.0)));
    }

    #[zbus(property(emits_changed_signal = "false"))]
    fn position(&self) -> i64 {
        self.0.read(Shared::position)
    }

    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        self.0.read(|s| s.now.can_next)
    }

    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        self.0.read(|s| s.now.can_previous)
    }

    #[zbus(property)]
    fn can_play(&self) -> bool {
        self.0.read(|s| s.now.playback != Playback::Stopped)
    }

    #[zbus(property)]
    fn can_pause(&self) -> bool {
        self.0.read(|s| s.now.playback != Playback::Stopped)
    }

    #[zbus(property)]
    fn can_seek(&self) -> bool {
        self.0.read(|s| s.now.duration > 0.0)
    }

    #[zbus(property)]
    fn can_control(&self) -> bool {
        true
    }
}

pub struct MediaKeys {
    connection: Connection,
    shared: Arc<Mutex<Shared>>,
    commands: Receiver<MediaCommand>,
}

impl MediaKeys {
    pub fn new(_: &eframe::Frame, wake: impl Fn() + Send + Sync + 'static) -> Option<MediaKeys> {
        let shared: Arc<Mutex<Shared>> = Arc::default();
        let (sender, commands) = channel();
        let link = Link {
            shared: shared.clone(),
            commands: sender,
            wake: Arc::new(wake),
        };
        let build = |name: &str| {
            Builder::session()?
                .name(name.to_string())?
                .serve_at(PATH, Application(link.clone()))?
                .serve_at(PATH, Controls(link.clone()))?
                .build()
        };
        // Another copy may hold the plain name.
        let connection = build(NAME)
            .or_else(|_| build(&format!("{NAME}.instance{}", std::process::id())))
            .map_err(|e| eprintln!("fireside: media controls aren't available: {e}"))
            .ok()?;
        Some(MediaKeys {
            connection,
            shared,
            commands,
        })
    }

    pub fn update(&mut self, now: &NowPlaying) {
        let changed = {
            let mut shared = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            let old = shared.now.clone();
            if (&old.location, &old.title) != (&now.location, &now.title) {
                shared.track += 1;
            }
            shared.now = now.clone();
            shared.at = Some(Instant::now());
            let mut changed: Vec<&str> = Vec::new();
            if old.playback != now.playback {
                changed.extend(["PlaybackStatus", "CanPlay", "CanPause", "Metadata"]);
            }
            if (&old.title, &old.artist, &old.album, &old.location, &old.art)
                != (&now.title, &now.artist, &now.album, &now.location, &now.art)
                || old.duration != now.duration
            {
                changed.extend(["Metadata", "CanSeek"]);
            }
            if old.volume != now.volume {
                changed.push("Volume");
            }
            if old.can_next != now.can_next || old.can_previous != now.can_previous {
                changed.extend(["CanGoNext", "CanGoPrevious"]);
            }
            changed.sort_unstable();
            changed.dedup();
            let values: HashMap<&str, Value<'_>> = changed
                .into_iter()
                .filter_map(|name| {
                    let value: Value<'_> = match name {
                        "PlaybackStatus" => shared.status().into(),
                        "Metadata" => shared.metadata().into(),
                        "Volume" => shared.now.volume.into(),
                        "CanGoNext" => shared.now.can_next.into(),
                        "CanGoPrevious" => shared.now.can_previous.into(),
                        "CanPlay" | "CanPause" => (shared.now.playback != Playback::Stopped).into(),
                        "CanSeek" => (shared.now.duration > 0.0).into(),
                        _ => return None,
                    };
                    Some((name, value.try_to_owned().ok()?.into()))
                })
                .collect();
            values
        };
        if !changed.is_empty() {
            let _ = self.connection.emit_signal(
                None::<&str>,
                PATH,
                "org.freedesktop.DBus.Properties",
                "PropertiesChanged",
                &(PLAYER, changed, Vec::<&str>::new()),
            );
        }
    }

    pub fn command(&mut self) -> Option<MediaCommand> {
        self.commands.try_recv().ok()
    }
}
