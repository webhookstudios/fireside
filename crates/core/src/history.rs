//! Resume points and recently played items.

use serde::{Deserialize, Serialize};

use crate::media::{self, Kind};

const MAX_RECENT: usize = 12;
const MAX_RESUME: usize = 300;
/// A spot this close to either end isn't worth coming back to.
const NEAR_START: f64 = 15.0;
const NEAR_END: f64 = 20.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Resume {
    pub location: String,
    pub position: f64,
    pub duration: f64,
}

impl Resume {
    pub fn left(&self) -> f64 {
        (self.duration - self.position).max(0.0)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recent {
    pub location: String,
    pub title: String,
}

/// Newest first in both lists.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    pub resume: Vec<Resume>,
    pub recent: Vec<Recent>,
}

impl History {
    pub fn remember(&mut self, location: &str, position: f64, duration: f64) {
        // Streams without a length are live; there is nowhere to return to.
        if duration.is_nan() || duration <= 0.0 {
            return;
        }
        self.forget(location);
        if position >= NEAR_START && position <= duration - NEAR_END {
            self.resume.insert(
                0,
                Resume {
                    location: location.into(),
                    position,
                    duration,
                },
            );
            self.resume.truncate(MAX_RESUME);
        }
    }

    pub fn forget(&mut self, location: &str) {
        self.resume.retain(|r| r.location != location);
    }

    pub fn position(&self, location: &str) -> Option<f64> {
        self.resume
            .iter()
            .find(|r| r.location == location)
            .map(|r| r.position)
    }

    /// Videos stopped partway, for "Continue watching".
    pub fn unfinished_videos(&self) -> impl Iterator<Item = &Resume> {
        self.resume
            .iter()
            .filter(|r| media::kind(&r.location) == Some(Kind::Video))
    }

    pub fn add_recent(&mut self, location: &str, title: &str) {
        self.recent.retain(|r| r.location != location);
        self.recent.insert(
            0,
            Recent {
                location: location.into(),
                title: title.into(),
            },
        );
        self.recent.truncate(MAX_RECENT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_spots_in_the_middle() {
        let mut h = History::default();
        h.remember("a.mp4", 100.0, 600.0);
        assert_eq!(h.position("a.mp4"), Some(100.0));
        h.remember("a.mp4", 595.0, 600.0);
        assert_eq!(h.position("a.mp4"), None);
        h.remember("a.mp4", 5.0, 600.0);
        assert_eq!(h.position("a.mp4"), None);
        h.remember("live", 500.0, 0.0);
        assert!(h.resume.is_empty());
    }

    #[test]
    fn recent_moves_to_front_and_is_capped() {
        let mut h = History::default();
        for i in 0..20 {
            h.add_recent(&i.to_string(), "t");
        }
        h.add_recent("15", "t");
        assert_eq!(h.recent.len(), MAX_RECENT);
        assert_eq!(h.recent[0].location, "15");
        assert_eq!(h.recent.iter().filter(|r| r.location == "15").count(), 1);
    }
}
