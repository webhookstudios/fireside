//! Reading `.m3u` / `.pls` lists and keeping saved playlists as `.m3u8`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::{media, store};

const MAX_BYTES: u64 = 8 * 1024 * 1024;

/// The playable entries of a list. Relative paths are taken from `folder`.
pub fn parse(text: &str, folder: &Path, pls: bool) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        let mut line = line.trim();
        if pls {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            if !key.trim().to_ascii_lowercase().starts_with("file") {
                continue;
            }
            line = value.trim();
        } else if line.starts_with('#') {
            continue;
        }
        let Some(location) = media::safe_location(line) else {
            continue;
        };
        if media::is_stream(&location) || Path::new(&location).is_absolute() {
            out.push(location);
        } else {
            out.push(folder.join(location).to_string_lossy().into_owned());
        }
    }
    out
}

pub fn read(path: &Path) -> io::Result<Vec<String>> {
    if fs::metadata(path)?.len() > MAX_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "that list is too large",
        ));
    }
    let text = String::from_utf8_lossy(&fs::read(path)?).into_owned();
    let pls = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pls"));
    Ok(parse(&text, path.parent().unwrap_or(Path::new("")), pls))
}

pub fn write(path: &Path, locations: &[String]) -> io::Result<()> {
    let mut text = String::from("#EXTM3U\n");
    for location in locations.iter().filter(|l| !l.contains(['\n', '\r'])) {
        text.push_str(&format!(
            "#EXTINF:-1,{}\n{location}\n",
            media::title_for(location)
        ));
    }
    store::write(path, text.as_bytes())
}

/// A playlist name turned into a safe file name on every system.
pub fn file_name(name: &str) -> Option<String> {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_control() || "/\\:*?\"<>|".contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let cleaned = cleaned.trim().trim_matches('.').trim();
    (!cleaned.is_empty()).then(|| format!("{}.m3u8", cleaned.chars().take(80).collect::<String>()))
}

/// Saved playlists as (name, file), by name.
pub fn saved(folder: &Path) -> Vec<(String, PathBuf)> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut out: Vec<_> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("m3u8")))
        .filter_map(|p| Some((p.file_stem()?.to_string_lossy().into_owned(), p)))
        .collect();
    out.sort_by_key(|(name, _)| name.to_lowercase());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_m3u_and_pls() {
        let m3u = "\u{feff}#EXTM3U\n#EXTINF:3,A\nsongs/a.mp3\nhttps://x.test/b\nedl://nope\n\n";
        let got = parse(m3u, Path::new("/m"), false);
        assert_eq!(got.len(), 2);
        assert!(got[0].ends_with("a.mp3") && got[0].starts_with("/m"));
        let pls = "[playlist]\nFile1=file:///m/c%20d.ogg\nTitle1=C\n";
        assert_eq!(parse(pls, Path::new("/x"), true), ["/m/c d.ogg"]);
    }

    #[test]
    fn names_become_safe_files() {
        assert_eq!(file_name("Road Trip").as_deref(), Some("Road Trip.m3u8"));
        assert_eq!(file_name("../a/b").as_deref(), Some("a b.m3u8"));
        assert_eq!(file_name(" .. "), None);
    }
}
