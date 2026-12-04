//! Where Fireside keeps things on each system.

use std::path::{Path, PathBuf};

use directories::{ProjectDirs, UserDirs};

#[derive(Debug, Clone)]
pub struct Paths {
    pub settings: PathBuf,
    pub history: PathBuf,
    pub channels: PathBuf,
    pub playlists: PathBuf,
    /// Thumbnails and the song index; safe to delete.
    pub cache: PathBuf,
    /// How a second start finds a window already open.
    pub instance: PathBuf,
}

impl Paths {
    /// Everything under one folder, for tests and portable copies.
    pub fn under(root: &Path) -> Paths {
        Paths {
            settings: root.join("settings.json"),
            history: root.join("history.json"),
            channels: root.join("channels.json"),
            playlists: root.join("playlists"),
            cache: root.join("cache"),
            instance: root.join("instance.json"),
        }
    }

    /// `FIRESIDE_PROFILE_DIR` if set, else the system's usual folders. The settings file
    /// has its own name so the earlier (1.x) Fireside's is left as it was; playlists
    /// are in the same format and place, so both see them.
    pub fn find() -> Paths {
        if let Some(root) = std::env::var_os("FIRESIDE_PROFILE_DIR") {
            return Paths::under(Path::new(&root));
        }
        match ProjectDirs::from("io.github", "webhookstudios", "fireside") {
            Some(dirs) => Paths {
                settings: dirs.config_dir().join("preferences.json"),
                history: dirs.data_local_dir().join("history.json"),
                channels: dirs.data_dir().join("channels.json"),
                playlists: dirs.data_dir().join("playlists"),
                cache: dirs.cache_dir().to_path_buf(),
                instance: dirs.cache_dir().join("instance.json"),
            },
            None => Paths::under(Path::new("fireside-data")),
        }
    }
}

pub fn home() -> Option<PathBuf> {
    UserDirs::new().map(|d| d.home_dir().to_path_buf())
}

/// The system's folder, or the usual name in the home folder where none is set up.
fn user_folder(set: impl Fn(&UserDirs) -> Option<&Path>, usual: &str) -> Option<PathBuf> {
    let dirs = UserDirs::new()?;
    set(&dirs)
        .map(Path::to_path_buf)
        .or_else(|| Some(dirs.home_dir().join(usual)).filter(|p| p.is_dir()))
}

pub fn music() -> Option<PathBuf> {
    user_folder(UserDirs::audio_dir, "Music")
}

pub fn videos() -> Option<PathBuf> {
    user_folder(UserDirs::video_dir, "Videos")
}

pub fn pictures() -> Option<PathBuf> {
    UserDirs::new().and_then(|d| d.picture_dir().map(Path::to_path_buf))
}
