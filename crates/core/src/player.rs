//! The player: mpv does the playing and holds the queue, this keeps a copy of what the
//! interface needs to show and remembers where videos were left.

use std::collections::HashMap;
use std::sync::Arc;

use fireside_mpv::{Error, Event, Format, Mpv, Value};
use serde::Deserialize;

use crate::history::History;
use crate::settings::{EQ_FREQUENCIES, Settings};
use crate::{library, media};

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Track {
    pub id: i64,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub lang: Option<String>,
    #[serde(default)]
    pub selected: bool,
    /// Cover art stored in a music file shows up as a video track.
    #[serde(default, rename = "albumart")]
    pub cover: bool,
}

impl Track {
    pub fn label(&self) -> String {
        match (&self.title, &self.lang) {
            (Some(t), Some(l)) => format!("{t} ({l})"),
            (Some(t), None) => t.clone(),
            (None, Some(l)) => l.clone(),
            (None, None) => format!("Track {}", self.id),
        }
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Entry {
    #[serde(rename = "filename")]
    pub location: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub current: bool,
}

impl Entry {
    pub fn name(&self) -> String {
        self.title
            .clone()
            .unwrap_or_else(|| media::title_for(&self.location))
    }
}

#[derive(Debug, Clone, Default)]
pub struct Status {
    /// The file that is loaded, empty when nothing is.
    pub location: String,
    pub title: String,
    /// From the file's own tags, empty when it has none.
    pub artist: String,
    pub album: String,
    pub position: f64,
    pub duration: f64,
    pub paused: bool,
    pub buffering: bool,
    /// 0 to 1.
    pub volume: f64,
    pub muted: bool,
    pub speed: f64,
    pub subtitle_delay: f64,
    /// How far subtitles are raised to stay clear of the controls, in percent.
    pub subtitle_lift: u8,
    pub tracks: Vec<Track>,
    pub queue: Vec<Entry>,
    /// The last file couldn't be played.
    pub failed: bool,
    /// The last problem, until the next file loads.
    pub error: Option<String>,
}

impl Status {
    pub fn loaded(&self) -> bool {
        !self.location.is_empty()
    }

    /// A moving picture is showing (cover art doesn't count).
    pub fn has_video(&self) -> bool {
        self.tracks
            .iter()
            .any(|t| t.kind == "video" && t.selected && !t.cover)
    }

    /// There is something for the video area to draw, cover art included.
    pub fn has_picture(&self) -> bool {
        self.tracks.iter().any(|t| t.kind == "video" && t.selected)
    }

    pub fn tracks_of<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = &'a Track> {
        self.tracks.iter().filter(move |t| t.kind == kind)
    }

    /// What to call what's on, even while it loads or after it has failed.
    pub fn heading(&self) -> String {
        if !self.title.is_empty() {
            return self.title.clone();
        }
        let entry = self
            .queue
            .iter()
            .find(|e| e.current)
            .or_else(|| self.queue.first());
        entry.map(Entry::name).unwrap_or_default()
    }

    pub fn queue_index(&self) -> Option<usize> {
        self.queue.iter().position(|e| e.current)
    }
}

/// How the player is set up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Output {
    /// Video is drawn by the app through the render API.
    Embedded,
    /// No picture or sound, for tests.
    Silent,
}

pub struct Player {
    mpv: Arc<Mpv>,
    pub status: Status,
    pub history: History,
    resume: bool,
    /// Set when the history has changed and should be written.
    pub history_changed: bool,
    last_saved_position: f64,
    /// Live channels being flipped through, and where; empty otherwise.
    lineup: Vec<String>,
    tuned: usize,
    /// Names for addresses that don't carry their own, such as channels.
    names: HashMap<String, String>,
}

const OBSERVED: &[(&str, Format)] = &[
    ("pause", Format::Flag),
    ("paused-for-cache", Format::Flag),
    ("eof-reached", Format::Flag),
    ("time-pos", Format::Double),
    ("duration", Format::Double),
    ("volume", Format::Double),
    ("mute", Format::Flag),
    ("speed", Format::Double),
    ("sub-delay", Format::Double),
    ("media-title", Format::Text),
    ("track-list", Format::Text),
    ("playlist", Format::Text),
];

/// The mpv filter for a ten-band equalizer, or nothing when flat or off.
pub fn equalizer_filter(on: bool, bands: &[f64; 10]) -> String {
    if !on || bands.iter().all(|g| g.abs() < 0.05) {
        return String::new();
    }
    let chain: Vec<String> = EQ_FREQUENCIES
        .iter()
        .zip(bands)
        .map(|(f, g)| format!("equalizer=f={f}:t=o:w=1:g={g:.1}"))
        .collect();
    format!("lavfi=[{}]", chain.join(","))
}

impl Player {
    pub fn new(output: Output, settings: &Settings, history: History) -> Result<Player, Error> {
        let mut options: Vec<(&str, &str)> = vec![
            // Fireside has its own settings; a personal mpv setup stays out of it.
            ("config", "no"),
            ("load-scripts", "no"),
            ("ytdl", "no"),
            ("terminal", "no"),
            ("input-default-bindings", "no"),
            ("osc", "no"),
            ("osd-level", "0"),
            ("idle", "yes"),
            ("keep-open", "yes"),
            ("hwdec", "auto-safe"),
            ("audio-display", "embedded-first"),
            ("gapless-audio", "weak"),
            ("audio-client-name", "Fireside"),
            ("screenshot-format", "png"),
        ];
        match output {
            Output::Embedded => options.extend([("vo", "libmpv"), ("video-timing-offset", "0")]),
            Output::Silent => options.extend([("vo", "null"), ("ao", "null")]),
        }
        let mpv = Mpv::new(&options)?;
        for (name, format) in OBSERVED {
            mpv.observe(name, *format)?;
        }
        let mut player = Player {
            mpv,
            status: Status {
                volume: settings.volume,
                speed: settings.speed,
                ..Status::default()
            },
            history,
            resume: settings.resume,
            history_changed: false,
            last_saved_position: 0.0,
            lineup: Vec::new(),
            tuned: 0,
            names: HashMap::new(),
        };
        player.set_volume(settings.volume);
        player.set_muted(settings.muted);
        player.set_speed(settings.speed);
        player.set_repeat(&settings.repeat);
        player.set_autoplay(settings.autoplay_next);
        player.set_equalizer(settings.eq_on, &settings.eq_bands);
        player.set_viewing(settings);
        Ok(player)
    }

    pub fn mpv(&self) -> &Arc<Mpv> {
        &self.mpv
    }

    /// Applies everything mpv has reported since the last call. Returns true if there
    /// was anything.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Some(event) = self.mpv.wait_event(0.0) {
            changed = true;
            self.apply(event);
        }
        changed
    }

    /// Like [`Player::poll`], waiting up to `seconds` for the first event.
    pub fn wait(&mut self, seconds: f64) {
        if let Some(event) = self.mpv.wait_event(seconds) {
            self.apply(event);
            self.poll();
        }
    }

    fn apply(&mut self, event: Event) {
        match event {
            Event::StartFile => {
                self.status.failed = false;
                self.status.error = None;
                self.status.position = 0.0;
                self.status.duration = 0.0;
            }
            Event::FileLoaded => self.loaded(),
            Event::EndFile { finished, error } => {
                if finished {
                    self.forget_current();
                } else {
                    self.remember();
                }
                if let Some(why) = error {
                    self.status.failed = true;
                    let current = self
                        .status
                        .queue
                        .iter()
                        .find(|e| e.current)
                        .or_else(|| self.status.queue.first());
                    let name = current.map(Entry::name);
                    self.status.error = Some(match name {
                        Some(name) => format!("Couldn't play “{name}”: {why}"),
                        None => format!("Couldn't play that: {why}"),
                    });
                }
                self.status.location.clear();
                self.status.title.clear();
                self.status.artist.clear();
                self.status.album.clear();
                self.status.tracks.clear();
            }
            Event::Property { name, value } => self.property(&name, value),
            Event::Shutdown => {}
        }
    }

    fn loaded(&mut self) {
        let Some(location) = self.mpv.get("path") else {
            return;
        };
        self.status.location = location.clone();
        let title = self.mpv.get("media-title").unwrap_or_default();
        let title = match self.names.get(&location) {
            Some(name) => name.clone(),
            None => display_title(&location, &title),
        };
        self.status.title = title.clone();
        let tag = |key: &str| {
            self.mpv
                .get(&format!("metadata/by-key/{key}"))
                .unwrap_or_default()
        };
        let (artist, album) = (tag("artist"), tag("album"));
        self.status.artist = artist;
        self.status.album = album;
        self.history.add_recent(&location, &title);
        self.history_changed = true;
        self.last_saved_position = 0.0;
        if self.resume
            && !self.names.contains_key(&location)
            && let Some(position) = self.history.position(&location)
        {
            self.last_saved_position = position;
            self.status.position = position;
            self.report(self.mpv.command(&["seek", &position.to_string(), "absolute"]));
        }
    }

    fn property(&mut self, name: &str, value: Value) {
        let status = &mut self.status;
        match (name, value) {
            ("pause", Value::Flag(v)) => status.paused = v,
            ("paused-for-cache", Value::Flag(v)) => status.buffering = v,
            ("eof-reached", Value::Flag(true)) => self.forget_current(),
            ("time-pos", Value::Double(v)) if status.loaded() => {
                status.position = v;
                // Keep the spot reasonably fresh in case of a crash or power cut.
                if (v - self.last_saved_position).abs() >= 10.0 {
                    self.remember();
                }
            }
            ("duration", Value::Double(v)) => status.duration = v,
            ("volume", Value::Double(v)) => status.volume = v / 100.0,
            ("mute", Value::Flag(v)) => status.muted = v,
            ("speed", Value::Double(v)) => status.speed = v,
            ("sub-delay", Value::Double(v)) => status.subtitle_delay = v,
            ("media-title", Value::Text(v)) if status.loaded() => {
                if !self.names.contains_key(&status.location) {
                    status.title = display_title(&status.location, &v);
                }
            }
            ("track-list", Value::Text(json)) => {
                status.tracks = serde_json::from_str(&json).unwrap_or_default()
            }
            ("playlist", Value::Text(json)) => {
                status.queue = serde_json::from_str(&json).unwrap_or_default();
                for entry in &mut status.queue {
                    if let Some(name) = self.names.get(&entry.location) {
                        entry.title = Some(name.clone());
                    }
                }
            }
            _ => {}
        }
    }

    /// Saves where the current file is now.
    pub fn remember(&mut self) {
        // Channels are live: there's no spot to come back to.
        if !self.status.loaded() || self.names.contains_key(&self.status.location) {
            return;
        }
        let (location, position) = (self.status.location.clone(), self.status.position);
        self.history.remember(&location, position, self.status.duration);
        self.last_saved_position = position;
        self.history_changed = true;
    }

    fn forget_current(&mut self) {
        if self.status.loaded() {
            self.history.forget(&self.status.location);
            self.history_changed = true;
        }
    }

    fn report(&mut self, result: Result<(), Error>) {
        if let Err(e) = result {
            self.status.error = Some(e.to_string());
        }
    }

    fn run(&mut self, args: &[&str]) {
        let result = self.mpv.command(args);
        self.report(result);
    }

    fn put(&mut self, name: &str, value: &str) {
        let result = self.mpv.set(name, value);
        self.report(result);
    }

    /// Replaces the queue and starts playing at `start`. Folders and lists are opened
    /// up. Returns how many items there were.
    pub fn open(&mut self, inputs: &[String], start: usize) -> usize {
        let items = library::expand(inputs);
        if items.is_empty() {
            self.status.error = Some("There's nothing there that Fireside can play.".into());
            return 0;
        }
        self.remember();
        self.lineup.clear();
        self.run(&["stop"]);
        for item in &items {
            self.run(&["loadfile", item, "append"]);
        }
        let start = start.min(items.len() - 1);
        self.run(&["playlist-play-index", &start.to_string()]);
        self.put("pause", "no");
        // mpv reports the new queue a moment later; the interface needs it right away.
        self.status.queue = items
            .iter()
            .enumerate()
            .map(|(i, location)| Entry {
                location: location.clone(),
                title: None,
                current: i == start,
            })
            .collect();
        items.len()
    }

    /// Adds to the end of the queue, starting playback if nothing was playing.
    pub fn enqueue(&mut self, inputs: &[String]) -> usize {
        let items = library::expand(inputs);
        self.lineup.clear();
        for item in &items {
            self.run(&["loadfile", item, "append-play"]);
        }
        items.len()
    }

    pub fn play_index(&mut self, index: usize) {
        self.remember();
        self.run(&["playlist-play-index", &index.to_string()]);
        self.put("pause", "no");
    }

    pub fn remove(&mut self, index: usize) {
        self.run(&["playlist-remove", &index.to_string()]);
    }

    /// Stops and empties the queue.
    pub fn stop(&mut self) {
        self.remember();
        self.lineup.clear();
        self.run(&["stop"]);
    }

    pub fn toggle_pause(&mut self) {
        // A channel that couldn't be reached is tried again.
        if self.is_tuned() && self.status.failed {
            let lineup = std::mem::take(&mut self.lineup);
            self.tune(lineup, self.tuned);
            return;
        }
        // At the very end, play starts the file over.
        if self.status.paused
            && self.status.duration > 0.0
            && self.status.position >= self.status.duration - 0.25
        {
            self.seek(0.0);
            self.put("pause", "no");
        } else {
            self.run(&["cycle", "pause"]);
        }
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.put("pause", if paused { "yes" } else { "no" });
    }

    pub fn seek(&mut self, seconds: f64) {
        if self.status.loaded() {
            self.status.position = seconds.max(0.0);
            self.run(&["seek", &seconds.max(0.0).to_string(), "absolute"]);
        }
    }

    pub fn skip(&mut self, seconds: f64) {
        if self.status.loaded() {
            self.run(&["seek", &seconds.to_string(), "relative"]);
        }
    }

    /// Names to use for these addresses wherever they show.
    pub fn set_names(&mut self, names: HashMap<String, String>) {
        self.names = names;
    }

    /// Plays the live channel at `at`, with [`Player::next`] and [`Player::previous`]
    /// flipping through the rest of `lineup`. Only one is queued at a time, so a channel
    /// that's off the air doesn't set off a run through all the others.
    pub fn tune(&mut self, lineup: Vec<String>, at: usize) {
        let Some(url) = lineup.get(at).and_then(|u| media::safe_location(u)) else {
            return;
        };
        self.remember();
        self.tuned = at;
        self.lineup = lineup;
        self.status.failed = false;
        self.run(&["loadfile", &url, "replace"]);
        self.put("pause", "no");
        let title = self.names.get(&url).cloned();
        self.status.queue = vec![Entry {
            location: url,
            title,
            current: true,
        }];
    }

    /// Live channels are being watched.
    pub fn is_tuned(&self) -> bool {
        !self.lineup.is_empty()
    }

    fn flip(&mut self, by: usize) {
        let count = self.lineup.len();
        if count > 1 {
            let lineup = std::mem::take(&mut self.lineup);
            self.tune(lineup, (self.tuned + by) % count);
        }
    }

    pub fn has_next(&self) -> bool {
        self.lineup.len() > 1
            || self
                .status
                .queue_index()
                .is_some_and(|i| i + 1 < self.status.queue.len())
    }

    pub fn next(&mut self) {
        if self.is_tuned() {
            self.flip(1);
            return;
        }
        if self
            .status
            .queue_index()
            .is_some_and(|i| i + 1 < self.status.queue.len())
        {
            self.remember();
            self.run(&["playlist-next"]);
            self.put("pause", "no");
        }
    }

    /// Goes back to the start of the file first, as music players do.
    pub fn previous(&mut self) {
        if self.is_tuned() {
            self.flip(self.lineup.len() - 1);
            return;
        }
        if self.status.position > 4.0 || self.status.queue_index() == Some(0) {
            self.seek(0.0);
        } else if self.status.queue_index().is_some() {
            self.remember();
            self.run(&["playlist-prev"]);
            self.put("pause", "no");
        }
    }

    pub fn frame_step(&mut self, back: bool) {
        self.run(&[if back { "frame-back-step" } else { "frame-step" }]);
    }

    pub fn set_volume(&mut self, volume: f64) {
        self.status.volume = volume.clamp(0.0, 1.0);
        let value = (self.status.volume * 100.0).to_string();
        self.put("volume", &value);
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.status.muted = muted;
        self.put("mute", if muted { "yes" } else { "no" });
    }

    pub fn set_speed(&mut self, speed: f64) {
        self.status.speed = speed.clamp(0.25, 4.0);
        let value = self.status.speed.to_string();
        self.put("speed", &value);
    }

    pub fn set_repeat(&mut self, mode: &str) {
        self.put("loop-file", if mode == "one" { "inf" } else { "no" });
        self.put("loop-playlist", if mode == "all" { "inf" } else { "no" });
    }

    pub fn set_autoplay(&mut self, on: bool) {
        self.put("keep-open", if on { "yes" } else { "always" });
    }

    pub fn set_resume(&mut self, on: bool) {
        self.resume = on;
    }

    pub fn shuffle(&mut self, on: bool) {
        self.run(&[if on {
            "playlist-shuffle"
        } else {
            "playlist-unshuffle"
        }]);
    }

    /// `kind` is "audio", "sub" or "video"; `None` turns that kind off.
    pub fn select_track(&mut self, kind: &str, id: Option<i64>) {
        let property = match kind {
            "audio" => "aid",
            "sub" => "sid",
            _ => "vid",
        };
        let value = id.map_or_else(|| "no".to_string(), |i| i.to_string());
        self.put(property, &value);
    }

    pub fn add_subtitles(&mut self, path: &str) {
        self.run(&["sub-add", path, "select"]);
    }

    pub fn set_subtitle_delay(&mut self, seconds: f64) {
        self.status.subtitle_delay = seconds;
        self.put("sub-delay", &seconds.to_string());
    }

    /// Raises subtitles by `percent` of the picture's height while something covers
    /// the bottom of it.
    pub fn lift_subtitles(&mut self, percent: u8) {
        let percent = percent.min(50);
        if self.status.subtitle_lift != percent {
            self.status.subtitle_lift = percent;
            self.put("sub-pos", &(100 - percent).to_string());
        }
    }

    /// Applies how things look: picture adjustments, how video fits, and subtitles.
    pub fn set_viewing(&mut self, settings: &Settings) {
        let percent = |v: f64| (v * 100.0).round().clamp(-100.0, 100.0).to_string();
        for (name, value) in [
            ("brightness", settings.brightness),
            ("contrast", settings.contrast - 1.0),
            ("saturation", settings.saturation - 1.0),
            ("hue", settings.hue),
            ("gamma", settings.gamma),
        ] {
            self.put(name, &percent(value));
        }
        let fit = settings.fit.as_str();
        self.put("keepaspect", if fit == "fill" { "no" } else { "yes" });
        self.put("panscan", if fit == "cover" { "1.0" } else { "0.0" });
        self.put(
            "video-unscaled",
            if fit == "original" { "downscale-big" } else { "no" },
        );
        self.put("sub-auto", if settings.sub_auto { "fuzzy" } else { "no" });
        let (family, bold, italic) = settings.subtitle_font();
        self.put("sub-font", &family);
        self.put("sub-bold", if bold { "yes" } else { "no" });
        self.put("sub-italic", if italic { "yes" } else { "no" });
        // mpv measures subtitles against a 720-line picture.
        self.put("sub-font-size", &(settings.sub_size * 1.6).round().to_string());
    }

    /// A folder of fonts subtitles may use besides the system's.
    pub fn set_fonts_folder(&mut self, folder: &str) {
        self.put("sub-fonts-dir", folder);
    }

    pub fn set_equalizer(&mut self, on: bool, bands: &[f64; 10]) {
        self.put("af", &equalizer_filter(on, bands));
    }

    /// Saves the current frame, with subtitles, to `path`.
    pub fn snapshot(&mut self, path: &str) -> bool {
        let result = self.mpv.command(&["screenshot-to-file", path, "subtitles"]);
        let ok = result.is_ok();
        self.report(result);
        ok
    }
}

/// mpv's title is the file name when a file has none of its own; show that tidier.
fn display_title(location: &str, media_title: &str) -> String {
    let file = location.rsplit(['/', '\\']).next().unwrap_or(location);
    if media_title.is_empty() || media_title == file {
        media::title_for(location)
    } else {
        media_title.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equalizer_is_empty_when_flat_or_off() {
        assert_eq!(equalizer_filter(true, &[0.0; 10]), "");
        let mut bands = [0.0; 10];
        bands[0] = 6.0;
        assert_eq!(equalizer_filter(false, &bands), "");
        let filter = equalizer_filter(true, &bands);
        assert!(filter.starts_with("lavfi=[equalizer=f=31:t=o:w=1:g=6.0,"));
        assert_eq!(filter.matches("equalizer=").count(), 10);
    }

    #[test]
    fn reads_mpv_lists() {
        let tracks: Vec<Track> = serde_json::from_str(
            r#"[{"id":1,"type":"video","selected":true,"albumart":true},{"id":1,"type":"audio","selected":true,"lang":"eng"}]"#,
        )
        .unwrap();
        let status = Status {
            tracks,
            ..Status::default()
        };
        assert!(!status.has_video() && status.has_picture());
        let queue: Vec<Entry> =
            serde_json::from_str(r#"[{"filename":"/m/a.mp3","current":true,"id":1}]"#).unwrap();
        assert_eq!(queue[0].name(), "a");
    }

    #[test]
    fn titles_prefer_tags() {
        assert_eq!(display_title("/v/clip.mp4", "clip.mp4"), "clip");
        assert_eq!(display_title("/v/01.mp3", "Morning"), "Morning");
    }
}
