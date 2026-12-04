//! The music library: every song under the music folder with its tags, and how songs
//! group into albums and artists.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use lofty::config::ParseOptions;
use lofty::prelude::{Accessor, AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::ItemKey;
use serde::{Deserialize, Serialize};

use crate::media::{self, Kind};
use crate::{library, store};

pub const UNKNOWN_ARTIST: &str = "Unknown artist";
pub const VARIOUS_ARTISTS: &str = "Various artists";
const NO_ALBUM: &str = "Other songs";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Song {
    pub location: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub disc: u32,
    pub track: u32,
    pub year: u32,
    pub duration: f64,
    /// When the file last changed and its size, to know if the tags need reading again.
    pub modified: u64,
    pub size: u64,
}

impl Song {
    /// The artist a song is filed under.
    pub fn filed_under(&self) -> &str {
        [&self.album_artist, &self.artist]
            .into_iter()
            .find(|a| !a.is_empty())
            .map_or(UNKNOWN_ARTIST, |a| a)
    }

    pub fn matches(&self, needle: &str) -> bool {
        [&self.title, &self.artist, &self.album, &self.album_artist]
            .iter()
            .any(|text| text.to_lowercase().contains(needle))
    }
}

/// Seconds since 1970 and length; zeroes if the file can't be looked at.
pub(crate) fn stamp(path: &Path) -> (u64, u64) {
    std::fs::metadata(path).map_or((0, 0), |m| {
        let modified = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok());
        (modified.map_or(0, |d| d.as_secs()), m.len())
    })
}

/// A song's tags. Files without any (or in a format that isn't understood) still get a
/// title from their name.
pub fn read_song(path: &Path) -> Song {
    let location = path.to_string_lossy().into_owned();
    let (modified, size) = stamp(path);
    let mut song = Song {
        title: media::title_for(&location),
        location,
        modified,
        size,
        ..Song::default()
    };
    let options = ParseOptions::new().read_cover_art(false);
    let Ok(file) = Probe::open(path).and_then(|p| Ok(p.options(options).guess_file_type()?)) else {
        return song;
    };
    let Ok(file) = file.read() else { return song };
    song.duration = file.properties().duration().as_secs_f64();
    let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) else {
        return song;
    };
    let text = |value: Option<std::borrow::Cow<'_, str>>| {
        value
            .map(|v| v.trim().trim_matches('\0').to_string())
            .filter(|v| !v.is_empty())
    };
    if let Some(title) = text(tag.title()) {
        song.title = title;
    }
    song.artist = text(tag.artist()).unwrap_or_default();
    song.album = text(tag.album()).unwrap_or_default();
    song.album_artist = tag
        .get_string(ItemKey::AlbumArtist)
        .map(str::trim)
        .unwrap_or_default()
        .to_string();
    song.track = tag.track().unwrap_or(0);
    song.disc = tag.disk().unwrap_or(0);
    song.year = tag.date().map_or(0, |d| u32::from(d.year));
    song
}

/// Reads every song below `root`, reusing what `cache` already knows about files that
/// haven't changed. `progress` is told how many of how many are done.
pub fn scan(root: &Path, cache: &Path, mut progress: impl FnMut(usize, usize)) -> Vec<Song> {
    let mut known: HashMap<String, Song> = store::load::<Vec<Song>>(cache)
        .into_iter()
        .map(|s| (s.location.clone(), s))
        .collect();
    let files = library::collect(root, &[Kind::Audio]);
    let total = files.len();
    let mut changed = false;
    let mut songs = Vec::with_capacity(total);
    for (done, path) in files.iter().enumerate() {
        let location = path.to_string_lossy();
        let song = match known.remove(location.as_ref()) {
            Some(song) if (song.modified, song.size) == stamp(path) => song,
            _ => {
                changed = true;
                // A damaged file mustn't end the whole scan.
                std::panic::catch_unwind(|| read_song(path)).unwrap_or_else(|_| Song {
                    title: media::title_for(&location),
                    location: location.to_string(),
                    ..Song::default()
                })
            }
        };
        songs.push(song);
        if done % 25 == 0 {
            progress(done, total);
        }
    }
    if changed || !known.is_empty() {
        let _ = store::save(cache, &songs);
    }
    songs
}

#[derive(Debug, Clone, PartialEq)]
pub struct Album {
    /// Tells albums apart, including two with the same name.
    pub key: String,
    pub title: String,
    pub artist: String,
    pub year: u32,
    /// Places in [`Library::songs`], in playing order.
    pub songs: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Artist {
    pub name: String,
    /// Places in [`Library::albums`] of albums with something by this artist.
    pub albums: Vec<usize>,
    pub songs: Vec<usize>,
}

#[derive(Debug, Clone, Default)]
pub struct Library {
    /// Ordered by artist, album, disc and track.
    pub songs: Vec<Song>,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
}

/// The folder an album lives in, looking past "CD 1" style folders.
fn album_folder(location: &str) -> PathBuf {
    let folder = Path::new(location).parent().unwrap_or(Path::new(""));
    let name = folder
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let disc = ["cd", "disc", "disk"].iter().any(|word| {
        name.strip_prefix(word)
            .map(|rest| rest.trim_start_matches([' ', '_', '-', '.']))
            .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
    });
    match folder.parent() {
        Some(parent) if disc => parent.to_path_buf(),
        _ => folder.to_path_buf(),
    }
}

fn album_key(song: &Song) -> String {
    let album = song.album.to_lowercase();
    if album.is_empty() {
        format!("loose\u{1}{}", song.filed_under().to_lowercase())
    } else if !song.album_artist.is_empty() {
        format!("by\u{1}{}\u{1}{album}", song.album_artist.to_lowercase())
    } else {
        // Without an album artist, songs of one album name in one folder belong together,
        // which keeps compilations whole and same-named albums apart.
        format!("in\u{1}{}\u{1}{album}", album_folder(&song.location).display())
    }
}

/// Alphabetical, with unnamed things last.
fn order(name: &str) -> (bool, String) {
    (name == UNKNOWN_ARTIST || name.is_empty(), name.to_lowercase())
}

impl Library {
    pub fn new(songs: Vec<Song>) -> Library {
        let mut groups: BTreeMap<String, Vec<Song>> = BTreeMap::new();
        for song in songs {
            groups.entry(album_key(&song)).or_default().push(song);
        }
        let mut albums: Vec<(String, String, u32, Vec<Song>)> = groups
            .into_iter()
            .map(|(key, mut songs)| {
                songs.sort_by_cached_key(|s| (s.disc, s.track, s.title.to_lowercase()));
                let first = songs[0].filed_under();
                let artist = if songs.iter().all(|s| s.filed_under().eq_ignore_ascii_case(first)) {
                    first.to_string()
                } else {
                    VARIOUS_ARTISTS.to_string()
                };
                let year = songs.iter().map(|s| s.year).max().unwrap_or(0);
                (key, artist, year, songs)
            })
            .collect();
        albums.sort_by_cached_key(|(_, artist, year, songs)| (order(artist), *year, order(&songs[0].album)));

        let mut library = Library::default();
        let mut artists: BTreeMap<(bool, String), Artist> = BTreeMap::new();
        for (key, artist, year, songs) in albums {
            let index = library.albums.len();
            let title = if songs[0].album.is_empty() {
                NO_ALBUM.into()
            } else {
                songs[0].album.clone()
            };
            let mut places = Vec::with_capacity(songs.len());
            for song in songs {
                let place = library.songs.len();
                let name = song.filed_under();
                let entry = artists.entry(order(name)).or_insert_with(|| Artist {
                    name: name.to_string(),
                    albums: Vec::new(),
                    songs: Vec::new(),
                });
                entry.songs.push(place);
                if entry.albums.last() != Some(&index) {
                    entry.albums.push(index);
                }
                places.push(place);
                library.songs.push(song);
            }
            library.albums.push(Album {
                key,
                title,
                artist,
                year,
                songs: places,
            });
        }
        library.artists = artists.into_values().collect();
        library
    }

    pub fn album(&self, key: &str) -> Option<&Album> {
        self.albums.iter().find(|a| a.key == key)
    }

    pub fn artist(&self, name: &str) -> Option<&Artist> {
        self.artists
            .iter()
            .find(|a| a.name.to_lowercase() == name.to_lowercase())
    }

    /// The album holding the song at `location`.
    pub fn album_of(&self, location: &str) -> Option<&Album> {
        self.albums
            .iter()
            .find(|a| a.songs.iter().any(|&s| self.songs[s].location == location))
    }

    pub fn locations(&self, places: &[usize]) -> Vec<String> {
        places.iter().map(|&p| self.songs[p].location.clone()).collect()
    }

    pub fn duration(&self, places: &[usize]) -> f64 {
        places.iter().map(|&p| self.songs[p].duration).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(location: &str, artist: &str, album: &str, track: u32) -> Song {
        Song {
            location: location.into(),
            title: media::title_for(location),
            artist: artist.into(),
            album: album.into(),
            track,
            ..Song::default()
        }
    }

    #[test]
    fn groups_albums_and_artists() {
        let library = Library::new(vec![
            song("/m/hits/b.mp3", "Birch", "Hits", 2),
            song("/m/hits/a.mp3", "Aspen", "Hits", 1),
            song("/m/aspen/CD 2/d.mp3", "Aspen", "Long One", 1),
            Song {
                disc: 1,
                ..song("/m/aspen/CD 1/c.mp3", "Aspen", "Long One", 1)
            },
            song("/m/other/hits/e.mp3", "Cedar", "Hits", 1),
            song("/m/loose.mp3", "", "", 0),
        ]);
        // The compilation stays whole; the same name elsewhere is a different album.
        let hits: Vec<_> = library.albums.iter().filter(|a| a.title == "Hits").collect();
        assert_eq!(hits.len(), 2);
        assert!(
            hits.iter()
                .any(|a| a.artist == VARIOUS_ARTISTS && a.songs.len() == 2)
        );
        // Disc folders are one album.
        assert_eq!(library.albums.iter().filter(|a| a.title == "Long One").count(), 1);
        let names: Vec<_> = library.artists.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Aspen", "Birch", "Cedar", UNKNOWN_ARTIST]);
        assert_eq!(library.artist("aspen").unwrap().songs.len(), 3);
        assert_eq!(library.artist("Aspen").unwrap().albums.len(), 2);
        assert_eq!(library.albums.last().unwrap().title, "Other songs");
    }

    #[test]
    fn album_artist_keeps_an_album_together_across_folders() {
        let with = |location: &str, artist: &str| Song {
            album_artist: "Aspen".into(),
            ..song(location, artist, "Duets", 1)
        };
        let library = Library::new(vec![with("/a/1.mp3", "Aspen & Birch"), with("/b/2.mp3", "Aspen")]);
        assert_eq!(library.albums.len(), 1);
        assert_eq!(library.albums[0].artist, "Aspen");
        assert_eq!(library.artists.len(), 1);
    }

    /// A short silent WAV file.
    fn wave() -> Vec<u8> {
        let samples = 8000_u32;
        let mut out = b"RIFF".to_vec();
        out.extend((36 + samples * 2).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16_u32.to_le_bytes());
        for v in [1_u16, 1] {
            out.extend(v.to_le_bytes());
        }
        out.extend(8000_u32.to_le_bytes());
        out.extend(16000_u32.to_le_bytes());
        for v in [2_u16, 16] {
            out.extend(v.to_le_bytes());
        }
        out.extend(b"data");
        out.extend((samples * 2).to_le_bytes());
        out.resize(out.len() + samples as usize * 2, 0);
        out
    }

    #[test]
    fn reads_tags_and_remembers_them() {
        use lofty::config::WriteOptions;
        use lofty::tag::{Tag, TagExt, TagType};
        let root = std::env::temp_dir().join(format!("fireside-music-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("01 take.wav");
        std::fs::write(&path, wave()).unwrap();
        std::fs::write(root.join("broken.mp3"), b"not music").unwrap();
        let mut tag = Tag::new(TagType::Id3v2);
        tag.set_title("Morning".into());
        tag.set_artist("The Embers".into());
        tag.set_album("Camp Songs".into());
        tag.set_track(3);
        tag.save_to_path(&path, WriteOptions::default()).unwrap();

        let cache = root.join("cache/music.json");
        let songs = scan(&root, &cache, |_, _| {});
        assert_eq!(songs.len(), 2);
        let morning = songs.iter().find(|s| s.title == "Morning").unwrap();
        assert_eq!(
            (morning.artist.as_str(), morning.album.as_str(), morning.track),
            ("The Embers", "Camp Songs", 3)
        );
        assert!((morning.duration - 1.0).abs() < 0.1);
        assert!(songs.iter().any(|s| s.title == "broken"));
        // The second scan comes from the cache and gives the same answer.
        assert_eq!(scan(&root, &cache, |_, _| {}), songs);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
