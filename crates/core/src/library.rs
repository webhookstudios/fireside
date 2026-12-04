//! Looking through folders.

use std::fs;
use std::path::{Path, PathBuf};

use crate::media::{self, Kind};
use crate::playlist;

const MAX_ITEMS: usize = 20_000;
const MAX_DEPTH: usize = 8;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Listing {
    pub folders: Vec<PathBuf>,
    pub files: Vec<PathBuf>,
}

fn sort(paths: &mut [PathBuf]) {
    paths.sort_by_cached_key(|p| natural_key(&p.file_name().unwrap_or_default().to_string_lossy()));
}

/// Sorts "Part 2" before "Part 10".
fn natural_key(name: &str) -> Vec<(String, u128)> {
    let mut out = Vec::new();
    let mut chars = name.chars().peekable();
    while chars.peek().is_some() {
        let mut text = String::new();
        while let Some(c) = chars.next_if(|c| !c.is_ascii_digit()) {
            text.extend(c.to_lowercase());
        }
        let mut number: u128 = 0;
        while let Some(c) = chars.next_if(char::is_ascii_digit) {
            number = number
                .saturating_mul(10)
                .saturating_add(u128::from(c as u8 - b'0'));
        }
        out.push((text, number));
    }
    out
}

/// One folder's subfolders and media, without hidden entries.
pub fn list(folder: &Path) -> std::io::Result<Listing> {
    let mut out = Listing::default();
    for entry in fs::read_dir(folder)?.flatten() {
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            out.folders.push(path);
        } else if media::kind(&path.to_string_lossy()).is_some() {
            out.files.push(path);
        }
    }
    sort(&mut out.folders);
    sort(&mut out.files);
    Ok(out)
}

/// Every file of one kind below `root`. Links to folders aren't followed, so loops
/// can't happen.
pub fn collect(root: &Path, want: &[Kind]) -> Vec<PathBuf> {
    fn walk(folder: &Path, depth: usize, want: &[Kind], out: &mut Vec<PathBuf>) {
        let Ok(listing) = list(folder) else { return };
        for file in listing.files {
            if out.len() >= MAX_ITEMS {
                return;
            }
            if media::kind(&file.to_string_lossy()).is_some_and(|k| want.contains(&k)) {
                out.push(file);
            }
        }
        for sub in listing.folders {
            if depth < MAX_DEPTH && !sub.is_symlink() {
                walk(&sub, depth + 1, want, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, 0, want, &mut out);
    out
}

/// Turns what someone opened into playable items: folders become their media (with
/// subfolders), lists become their entries, and refused addresses are dropped.
pub fn expand(inputs: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for input in inputs {
        let Some(location) = media::safe_location(input) else {
            continue;
        };
        let path = Path::new(&location);
        if media::is_stream(&location) {
            out.push(location);
        } else if path.is_dir() {
            let found = collect(path, &[Kind::Video, Kind::Audio]);
            out.extend(found.iter().map(|p| p.to_string_lossy().into_owned()));
        } else if media::kind(&location) == Some(Kind::Playlist) {
            out.extend(playlist::read(path).unwrap_or_default());
        } else {
            out.push(location);
        }
        if out.len() >= MAX_ITEMS {
            out.truncate(MAX_ITEMS);
            break;
        }
    }
    out
}

/// The same items in a random order.
pub fn shuffled<T: Clone>(items: &[T], seed: u64) -> Vec<T> {
    let mut out = items.to_vec();
    // xorshift64: plenty for mixing up songs.
    let mut state = seed | 1;
    for i in (1..out.len()).rev() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        out.swap(i, (state % (i as u64 + 1)) as usize);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_sort_by_value() {
        let mut files: Vec<PathBuf> = ["Part 10.mp4", "part 2.mp4", "Part 1.mp4"]
            .map(PathBuf::from)
            .into();
        sort(&mut files);
        assert_eq!(
            files,
            ["Part 1.mp4", "part 2.mp4", "Part 10.mp4"].map(PathBuf::from)
        );
    }

    #[test]
    fn shuffling_keeps_every_item() {
        let items: Vec<u32> = (0..50).collect();
        let mut mixed = shuffled(&items, 12345);
        assert_ne!(mixed, items);
        mixed.sort();
        assert_eq!(mixed, items);
    }

    #[test]
    fn lists_and_expands_a_folder() {
        let root = std::env::temp_dir().join(format!("fireside-library-{}", std::process::id()));
        fs::create_dir_all(root.join("sub")).unwrap();
        for f in ["b.mp3", "a.mp4", "notes.txt", ".hidden.mp4", "sub/c.flac"] {
            fs::write(root.join(f), b"x").unwrap();
        }
        let listing = list(&root).unwrap();
        assert_eq!(listing.files.len(), 2);
        assert_eq!(listing.folders.len(), 1);
        assert_eq!(expand(&[root.to_string_lossy().into_owned()]).len(), 3);
        assert_eq!(collect(&root, &[Kind::Audio]).len(), 2);
        fs::remove_dir_all(&root).unwrap();
    }
}
