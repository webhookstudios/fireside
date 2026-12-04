//! Choices made in the app. Names match the released Fireside where the meaning does.

use serde::{Deserialize, Serialize};

pub const EQ_FREQUENCIES: [u32; 10] = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

/// Ready-made equalizer shapes: id, name, gains in decibels.
pub const EQ_PRESETS: &[(&str, &str, [f64; 10])] = &[
    ("flat", "Flat", [0.0; 10]),
    (
        "bass",
        "Bass boost",
        [7.0, 6.0, 5.0, 3.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    ),
    (
        "treble",
        "Treble boost",
        [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 3.0, 5.0, 6.0, 7.0],
    ),
    (
        "voice",
        "Voices",
        [-3.0, -2.0, -1.0, 1.0, 4.0, 5.0, 4.0, 2.0, 0.0, -2.0],
    ),
    (
        "cinema",
        "Cinema",
        [5.0, 4.0, 2.0, 0.0, -1.0, 0.0, 2.0, 3.0, 3.0, 2.0],
    ),
    (
        "rock",
        "Rock",
        [5.0, 4.0, 2.0, -1.0, -2.0, -1.0, 2.0, 4.0, 5.0, 5.0],
    ),
    (
        "pop",
        "Pop",
        [-1.0, 2.0, 4.0, 5.0, 3.0, 0.0, -1.0, -1.0, 0.0, 1.0],
    ),
    (
        "jazz",
        "Jazz",
        [3.0, 2.0, 1.0, 2.0, -1.0, -1.0, 0.0, 1.0, 2.0, 3.0],
    ),
    (
        "classical",
        "Classical",
        [4.0, 3.0, 2.0, 1.0, -1.0, -1.0, 0.0, 2.0, 3.0, 4.0],
    ),
    (
        "electronic",
        "Electronic",
        [5.0, 4.0, 1.0, 0.0, -2.0, 2.0, 1.0, 2.0, 4.0, 5.0],
    ),
    (
        "night",
        "Late night",
        [-4.0, -3.0, -1.0, 1.0, 3.0, 3.0, 2.0, 0.0, -2.0, -4.0],
    ),
];

/// How video fits the window: id and name.
pub const FITS: &[(&str, &str)] = &[
    ("contain", "Fit to window"),
    ("cover", "Fill the window (crop edges)"),
    ("fill", "Stretch to window"),
    ("original", "Original size"),
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: String,
    /// "system", "light" or "dark"; only the Sedge theme follows it.
    pub scheme: String,
    /// Empty for the theme's own accent, else `#rrggbb`.
    pub accent: String,
    /// 0 to 1.
    pub volume: f64,
    pub muted: bool,
    pub speed: f64,
    pub resume: bool,
    pub autoplay_next: bool,
    /// "off", "all" or "one".
    pub repeat: String,
    pub skip_seconds: f64,
    pub show_remaining: bool,
    pub queue_open: bool,
    pub favorites: Vec<String>,
    /// "grid" or "list", for videos and folders.
    pub folder_view: String,
    /// Whether Live TV is offered at all.
    pub live_tv: bool,
    /// Whether channel logos named in lists are downloaded.
    pub channel_logos: bool,
    pub eq_on: bool,
    pub eq_bands: [f64; 10],
    /// A preset's id, or "custom".
    pub eq_preset: String,

    // The control bar and what's around it.
    /// "floating", "docked" or "minimal".
    pub controls: String,
    /// Corner roundness of the control bar, in points.
    pub radius: f64,
    pub seek_height: f64,
    pub controls_opacity: f64,
    /// Seconds without the pointer moving before the controls hide.
    pub hide_delay: f64,
    /// A large play button over paused video.
    pub big_play: bool,
    /// "left" or "right".
    pub playlist_side: String,
    /// What fills the window for music: "embers", "cover" or "plain".
    pub backdrop: String,

    pub start_fullscreen: bool,
    /// Keep the screen awake while a video plays.
    pub inhibit: bool,
    /// One of [`FITS`].
    pub fit: String,
    /// Empty for a Fireside folder in Pictures.
    pub snapshot_dir: String,

    pub sub_auto: bool,
    pub sub_size: f64,
    /// A font family, with "Bold" or "Italic" after it if wanted.
    pub sub_font: String,

    // Picture adjustments: brightness, hue and gamma -1 to 1; the others 0 to 2.
    pub brightness: f64,
    pub contrast: f64,
    pub saturation: f64,
    pub hue: f64,
    pub gamma: f64,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            theme: "sedge".into(),
            scheme: "system".into(),
            accent: String::new(),
            volume: 0.8,
            muted: false,
            speed: 1.0,
            resume: true,
            autoplay_next: true,
            repeat: "off".into(),
            skip_seconds: 10.0,
            show_remaining: true,
            queue_open: false,
            favorites: Vec::new(),
            folder_view: "grid".into(),
            live_tv: true,
            channel_logos: true,
            eq_on: false,
            eq_bands: [0.0; 10],
            eq_preset: "flat".into(),
            controls: "floating".into(),
            radius: 16.0,
            seek_height: 6.0,
            controls_opacity: 0.9,
            hide_delay: 3.0,
            big_play: true,
            playlist_side: "right".into(),
            backdrop: "embers".into(),
            start_fullscreen: false,
            inhibit: true,
            fit: "contain".into(),
            snapshot_dir: String::new(),
            sub_auto: true,
            sub_size: 24.0,
            sub_font: "Public Sans Semi-Bold".into(),
            brightness: 0.0,
            contrast: 1.0,
            saturation: 1.0,
            hue: 0.0,
            gamma: 0.0,
        }
    }
}

impl Settings {
    /// Puts values from a file someone edited back into range.
    pub fn sanitized(mut self) -> Settings {
        let finite =
            |v: f64, low: f64, high: f64, or: f64| if v.is_finite() { v.clamp(low, high) } else { or };
        self.volume = finite(self.volume, 0.0, 1.0, 0.8);
        self.speed = finite(self.speed, 0.25, 4.0, 1.0);
        self.skip_seconds = finite(self.skip_seconds, 1.0, 120.0, 10.0);
        for band in &mut self.eq_bands {
            *band = finite(*band, -12.0, 12.0, 0.0);
        }
        self.radius = finite(self.radius, 0.0, 28.0, 16.0);
        self.seek_height = finite(self.seek_height, 2.0, 14.0, 6.0);
        self.controls_opacity = finite(self.controls_opacity, 0.4, 1.0, 0.9);
        self.hide_delay = finite(self.hide_delay, 1.0, 15.0, 3.0);
        self.sub_size = finite(self.sub_size, 10.0, 72.0, 24.0);
        self.brightness = finite(self.brightness, -1.0, 1.0, 0.0);
        self.contrast = finite(self.contrast, 0.0, 2.0, 1.0);
        self.saturation = finite(self.saturation, 0.0, 2.0, 1.0);
        self.hue = finite(self.hue, -1.0, 1.0, 0.0);
        self.gamma = finite(self.gamma, -1.0, 1.0, 0.0);
        self
    }

    /// Puts everything under Appearance back as it came.
    pub fn reset_appearance(&mut self) {
        let new = Settings::default();
        self.theme = new.theme;
        self.scheme = new.scheme;
        self.accent = new.accent;
        self.controls = new.controls;
        self.radius = new.radius;
        self.seek_height = new.seek_height;
        self.controls_opacity = new.controls_opacity;
        self.hide_delay = new.hide_delay;
        self.big_play = new.big_play;
        self.playlist_side = new.playlist_side;
        self.backdrop = new.backdrop;
    }

    pub fn reset_picture(&mut self) {
        (self.brightness, self.contrast, self.saturation) = (0.0, 1.0, 1.0);
        (self.hue, self.gamma) = (0.0, 0.0);
    }

    /// Chooses an equalizer preset and turns the equalizer on, unless it's the flat one.
    pub fn choose_preset(&mut self, id: &str) {
        if let Some((id, _, bands)) = EQ_PRESETS.iter().find(|p| p.0 == id) {
            self.eq_preset = id.to_string();
            self.eq_bands = *bands;
            self.eq_on |= *id != "flat";
        }
    }

    /// The subtitle font as (family, bold, italic).
    pub fn subtitle_font(&self) -> (String, bool, bool) {
        let (mut bold, mut italic) = (false, false);
        let mut words: Vec<&str> = self.sub_font.split_whitespace().collect();
        while let Some(last) = words.last() {
            match last.to_ascii_lowercase().replace('-', "").as_str() {
                "bold" | "semibold" | "extrabold" | "black" => bold = true,
                "italic" | "oblique" => italic = true,
                "regular" | "medium" | "light" | "extralight" | "thin" => {}
                // A trailing size, as the earlier version could save.
                w if w.chars().all(|c| c.is_ascii_digit() || c == '.') => {}
                _ => break,
            }
            words.pop();
        }
        let family = words.join(" ");
        let family = if family.is_empty() {
            "Public Sans".into()
        } else {
            family
        };
        (family, bold, italic)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_earlier_versions_numbers() {
        let old = r#"{"radius":16,"seek_height":6,"controls_opacity":0.86,"hide_delay":3,"skip_seconds":10,
            "sub_size":24,"brightness":0.0,"contrast":1.0,"eq_preset":"rock","controls":"docked"}"#;
        let settings: Settings = serde_json::from_str(old).unwrap();
        assert_eq!(
            (settings.controls.as_str(), settings.eq_preset.as_str()),
            ("docked", "rock")
        );
        assert_eq!(settings.sanitized().controls_opacity, 0.86);
    }

    #[test]
    fn fonts_presets_and_ranges() {
        let mut s = Settings::default();
        assert_eq!(s.subtitle_font(), ("Public Sans".into(), true, false));
        s.sub_font = "Noto Serif Italic 11".into();
        assert_eq!(s.subtitle_font(), ("Noto Serif".into(), false, true));
        s.choose_preset("bass");
        assert!(s.eq_on && s.eq_bands[0] == 7.0);
        s.contrast = f64::NAN;
        s.radius = 900.0;
        let s = s.sanitized();
        assert_eq!((s.contrast, s.radius), (1.0, 28.0));
    }
}
