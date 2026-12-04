//! Choices made in the app. Names match the released Fireside where the meaning does.

use serde::{Deserialize, Serialize};

pub const EQ_FREQUENCIES: [u32; 10] = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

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
        self
    }
}
