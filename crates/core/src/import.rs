//! Bringing choices over from the released (GTK) Fireside on first run. Its files are
//! only read.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::history::{History, Recent, Resume};
use crate::paths::Paths;
use crate::settings::Settings;
use crate::{media, playlist, store};

#[derive(Deserialize, Default)]
#[serde(default)]
struct OldState {
    resume: serde_json::Map<String, serde_json::Value>,
    recent: Vec<OldRecent>,
    lengths: HashMap<String, f64>,
}

#[derive(Deserialize)]
struct OldRecent {
    uri: String,
    #[serde(default)]
    title: String,
}

pub struct OldDirs {
    pub config: PathBuf,
    pub state: PathBuf,
    pub playlists: PathBuf,
}

impl OldDirs {
    /// The released app is Linux only.
    pub fn find() -> Option<OldDirs> {
        if !cfg!(target_os = "linux") || std::env::var_os("FIRESIDE_PROFILE_DIR").is_some() {
            return None;
        }
        let home = crate::paths::home()?;
        let base = |var: &str, fallback: &str| {
            std::env::var_os(var)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .unwrap_or_else(|| home.join(fallback))
        };
        Some(OldDirs {
            config: base("XDG_CONFIG_HOME", ".config").join("fireside"),
            state: base("XDG_STATE_HOME", ".local/state").join("fireside"),
            playlists: base("XDG_DATA_HOME", ".local/share").join("fireside/playlists"),
        })
    }
}

fn history(path: &Path) -> History {
    let old: OldState = store::load_without_backup(path);
    let mut out = History::default();
    // The old file keeps the newest resume point last.
    for (uri, position) in old.resume.iter().rev() {
        let (Some(location), Some(position)) = (media::safe_location(uri), position.as_f64()) else {
            continue;
        };
        let duration = old.lengths.get(uri).copied().unwrap_or(0.0);
        if duration > 0.0 {
            out.resume.push(Resume {
                location,
                position,
                duration,
            });
        }
    }
    for r in old.recent {
        if let Some(location) = media::safe_location(&r.uri) {
            let title = if r.title.is_empty() {
                media::title_for(&location)
            } else {
                r.title
            };
            out.recent.push(Recent { location, title });
        }
    }
    out
}

/// Does nothing once Fireside has saved settings of its own. Returns true if it copied.
pub fn first_run(old: &OldDirs, new: &Paths) -> bool {
    if new.settings.exists() || !old.config.join("settings.json").exists() {
        return false;
    }
    let mut settings: Settings = store::load_without_backup(&old.config.join("settings.json"));
    settings.favorites.retain(|f| !f.is_empty());
    settings.favorites = settings
        .favorites
        .iter()
        .filter_map(|f| media::safe_location(f))
        .collect();
    let _ = store::save(&new.settings, &settings.sanitized());
    let _ = store::save(&new.history, &history(&old.state.join("state.json")));
    for (name, path) in playlist::saved(&old.playlists) {
        let target = new.playlists.join(format!("{name}.m3u8"));
        if !target.exists() && fs::create_dir_all(&new.playlists).is_ok() {
            let _ = fs::copy(path, target);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_once_and_leaves_the_old_files() {
        let root = std::env::temp_dir().join(format!("fireside-import-{}", std::process::id()));
        let old = OldDirs {
            config: root.join("c"),
            state: root.join("s"),
            playlists: root.join("p"),
        };
        fs::create_dir_all(&old.config).unwrap();
        fs::create_dir_all(&old.state).unwrap();
        let settings = r#"{"theme":"ember","volume":0.5,"favorites":["file:///v/Camp%20Night"],"radius":16}"#;
        fs::write(old.config.join("settings.json"), settings).unwrap();
        let state = r#"{"resume":{"file:///v/a.mp4":40,"file:///v/b.mp4":90},"lengths":{"file:///v/a.mp4":600,"file:///v/b.mp4":700},"recent":[{"uri":"file:///v/b.mp4","title":"B"}]}"#;
        fs::write(old.state.join("state.json"), state).unwrap();
        let new = Paths::under(&root.join("new"));
        assert!(first_run(&old, &new));
        let got: Settings = store::load(&new.settings);
        assert_eq!((got.theme.as_str(), got.volume), ("ember", 0.5));
        assert_eq!(got.favorites, ["/v/Camp Night"]);
        let got: History = store::load(&new.history);
        assert_eq!(got.resume[0].location, "/v/b.mp4");
        assert_eq!(got.recent[0].title, "B");
        assert_eq!(
            fs::read_to_string(old.config.join("settings.json")).unwrap(),
            settings
        );
        assert!(!first_run(&old, &new));
        fs::remove_dir_all(&root).unwrap();
    }
}
