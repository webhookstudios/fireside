//! What counts as media, what may be opened, and how names and times are shown.

use std::path::Path;

pub const VIDEO: &[&str] = &[
    "3gp", "asf", "avi", "divx", "f4v", "flv", "m2ts", "m4v", "mkv", "mov", "mp4", "mpeg", "mpg", "mts",
    "ogm", "ogv", "rm", "rmvb", "ts", "vob", "webm", "wmv",
];
pub const AUDIO: &[&str] = &[
    "aac", "ac3", "aif", "aiff", "alac", "amr", "ape", "dts", "flac", "m4a", "m4b", "mid", "mka", "mp2",
    "mp3", "oga", "ogg", "opus", "wav", "weba", "wma", "wv",
];
pub const PLAYLIST: &[&str] = &["m3u", "m3u8", "pls"];

/// Network protocols a playlist or the location box may name. mpv also understands
/// protocols that read arbitrary data or run filters, so anything else is refused.
const SCHEMES: &[&str] = &[
    "ftp", "ftps", "http", "https", "mms", "rtmp", "rtmps", "rtp", "rtsp", "rtsps", "srt", "udp",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Video,
    Audio,
    Playlist,
}

fn extension(location: &str) -> Option<String> {
    Path::new(location)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
}

pub fn kind(location: &str) -> Option<Kind> {
    let ext = extension(location)?;
    let has = |list: &[&str]| list.contains(&ext.as_str());
    if has(VIDEO) {
        Some(Kind::Video)
    } else if has(AUDIO) {
        Some(Kind::Audio)
    } else if has(PLAYLIST) {
        Some(Kind::Playlist)
    } else {
        None
    }
}

/// The protocol of a location, if it has one. A Windows drive letter isn't one.
pub fn scheme(location: &str) -> Option<&str> {
    let (head, _) = location.split_once("://")?;
    let valid = head.len() > 1
        && head.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && head
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
    valid.then_some(head)
}

pub fn is_stream(location: &str) -> bool {
    scheme(location).is_some_and(|s| !s.eq_ignore_ascii_case("file"))
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%')
            .then(|| bytes.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A location Fireside is willing to play: a local path (`file://` addresses become
/// paths) or a stream with a known protocol. Anything else gives `None`.
pub fn safe_location(location: &str) -> Option<String> {
    let location = location.trim();
    if location.is_empty() || location.contains('\0') {
        return None;
    }
    match scheme(location) {
        None => Some(location.to_string()),
        Some(s) if s.eq_ignore_ascii_case("file") => {
            let rest = &location[s.len() + 3..];
            let path = percent_decode(rest.strip_prefix("localhost").unwrap_or(rest));
            // file:///C:/… on Windows carries one slash too many.
            let bytes = path.as_bytes();
            let drive = bytes.len() > 2 && bytes[0] == b'/' && bytes[2] == b':';
            Some(if drive { path[1..].to_string() } else { path })
        }
        Some(s) => SCHEMES
            .iter()
            .any(|k| s.eq_ignore_ascii_case(k))
            .then(|| location.to_string()),
    }
}

/// A readable name for a location: the file name without its extension.
pub fn title_for(location: &str) -> String {
    let trimmed = location.trim_end_matches(['/', '\\']);
    if is_stream(trimmed) {
        let path = trimmed.split(['?', '#']).next().unwrap_or(trimmed);
        let last = path.rsplit('/').next().unwrap_or(path);
        return percent_decode(last);
    }
    let name = trimmed.rsplit(['/', '\\']).next().unwrap_or(trimmed);
    match name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() && kind(name).is_some() => stem.to_string(),
        _ => name.to_string(),
    }
}

/// `m:ss`, or `h:mm:ss` from an hour up.
pub fn clock(seconds: f64) -> String {
    let total = if seconds.is_finite() {
        seconds.max(0.0) as u64
    } else {
        0
    };
    let (h, m, s) = (total / 3600, total / 60 % 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_ignore_case() {
        assert_eq!(kind("/a/Clip.MKV"), Some(Kind::Video));
        assert_eq!(kind("song.flac"), Some(Kind::Audio));
        assert_eq!(kind("list.m3u8"), Some(Kind::Playlist));
        assert_eq!(kind("notes.txt"), None);
    }

    #[test]
    fn only_known_protocols_pass() {
        assert_eq!(
            safe_location("https://example.org/a.mp4").as_deref(),
            Some("https://example.org/a.mp4")
        );
        assert_eq!(
            safe_location("C:\\music\\a.mp3").as_deref(),
            Some("C:\\music\\a.mp3")
        );
        assert_eq!(
            safe_location("file:///tmp/Camp%20Night.mp4").as_deref(),
            Some("/tmp/Camp Night.mp4")
        );
        assert_eq!(safe_location("file:///C:/a.mp4").as_deref(), Some("C:/a.mp4"));
        for bad in [
            "edl://x",
            "memory://x",
            "av://lavfi:sine",
            "appending://x",
            "  ",
            "fd://0",
        ] {
            assert_eq!(safe_location(bad), None, "{bad}");
        }
    }

    #[test]
    fn titles_and_clocks() {
        assert_eq!(title_for("/v/Camp Night.mp4"), "Camp Night");
        assert_eq!(title_for("/v/Season.One"), "Season.One");
        assert_eq!(
            title_for("https://x.test/live/Show%201.m3u8?token=1"),
            "Show 1.m3u8"
        );
        assert_eq!(clock(5.9), "0:05");
        assert_eq!(clock(3725.0), "1:02:05");
        assert_eq!(clock(f64::NAN), "0:00");
    }
}
