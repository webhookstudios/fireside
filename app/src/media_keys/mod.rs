//! The system's media keys and media controls: MPRIS on Linux, and the system's own on
//! Windows and macOS.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::MediaKeys;

#[cfg(any(target_os = "windows", target_os = "macos"))]
mod other;
#[cfg(any(target_os = "windows", target_os = "macos"))]
pub use other::MediaKeys;

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
mod none {
    pub struct MediaKeys;

    impl MediaKeys {
        pub fn new(_: &eframe::Frame, _: impl Fn() + Send + Sync + 'static) -> Option<MediaKeys> {
            None
        }

        pub fn update(&mut self, _: &super::NowPlaying) {}

        pub fn command(&mut self) -> Option<super::MediaCommand> {
            None
        }
    }
}
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub use none::MediaKeys;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Playback {
    #[default]
    Stopped,
    Paused,
    Playing,
}

/// What the system is told about what's on.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NowPlaying {
    pub playback: Playback,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub location: String,
    /// The address of a picture file on this computer.
    pub art: Option<String>,
    /// Seconds; zero when unknown or live.
    pub duration: f64,
    pub position: f64,
    pub volume: f64,
    pub can_next: bool,
    pub can_previous: bool,
}

/// Something the system asked for.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(dead_code, reason = "not every system sends every one")]
pub enum MediaCommand {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
    Stop,
    SeekBy(f64),
    SeekTo(f64),
    Volume(f64),
    Raise,
    Quit,
}

/// A `file://` address for a path.
pub fn file_address(path: &std::path::Path) -> String {
    let mut out = String::from("file://");
    let text = path.to_string_lossy().replace('\\', "/");
    if !text.starts_with('/') {
        out.push('/');
    }
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~:".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_addresses_are_escaped() {
        let address = file_address(std::path::Path::new("/tmp/Camp Night/a#1.jpg"));
        assert_eq!(address, "file:///tmp/Camp%20Night/a%231.jpg");
    }
}
