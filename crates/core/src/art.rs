//! Small pictures for lists and grids: a frame from a video, a song's cover art, or the
//! cover image kept in a folder. Each is made once and kept as a JPEG.

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use fireside_mpv::{Event, Mpv};
use image::{DynamicImage, ImageReader, Limits};
use lofty::prelude::TaggedFileExt;

use crate::media::{self, Kind};
use crate::{music, net, store};

/// The longest side of a kept picture.
const SIZE: u32 = 384;
const COVER_NAMES: &[&str] = &["cover", "folder", "front", "album", "albumart"];
const COVER_TYPES: &[&str] = &["jpg", "jpeg", "png", "webp"];
const PATIENCE: Duration = Duration::from_secs(10);

/// A cover image sitting in a folder, such as `cover.jpg`.
pub fn folder_cover(folder: &Path) -> Option<PathBuf> {
    let mut found: Vec<(usize, PathBuf)> = fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter_map(|path| {
            let stem = path.file_stem()?.to_string_lossy().to_lowercase();
            let ext = path.extension()?.to_string_lossy().to_lowercase();
            let rank = COVER_NAMES.iter().position(|n| *n == stem)?;
            COVER_TYPES.contains(&ext.as_str()).then_some((rank, path))
        })
        .collect();
    found.sort();
    found.into_iter().next().map(|(_, path)| path)
}

/// FNV-1a, which gives the same names from one version of Rust to the next.
fn hash(parts: &[&[u8]]) -> u64 {
    parts
        .iter()
        .flat_map(|p| p.iter().chain(&[0xff]))
        .fold(0xcbf2_9ce4_8422_2325, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3)
        })
}

/// Changes whenever the file does, or (for songs and folders, which may borrow a cover
/// image) when something is added beside it.
fn name_for(path: &Path) -> String {
    let (modified, size) = music::stamp(path);
    let beside = match media::kind(&path.to_string_lossy()) {
        Some(Kind::Audio) => path.parent().map_or(0, |p| music::stamp(p).0),
        _ => 0,
    };
    let id = hash(&[
        path.to_string_lossy().as_bytes(),
        &modified.to_le_bytes(),
        &size.to_le_bytes(),
        &beside.to_le_bytes(),
    ]);
    format!("{id:016x}")
}

fn limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_image_width = Some(12_000);
    limits.max_image_height = Some(12_000);
    limits.max_alloc = Some(256 * 1024 * 1024);
    limits
}

fn decode(bytes: &[u8]) -> Option<DynamicImage> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    reader.limits(limits());
    reader.decode().ok()
}

fn decode_file(path: &Path) -> Option<DynamicImage> {
    if fs::metadata(path).ok()?.len() > 32 * 1024 * 1024 {
        return None;
    }
    decode(&fs::read(path).ok()?)
}

fn embedded_cover(path: &Path) -> Option<DynamicImage> {
    let file = lofty::read_from_path(path).ok()?;
    let pictures = file.tags().iter().flat_map(|t| t.pictures());
    let front = pictures
        .clone()
        .find(|p| p.pic_type() == lofty::picture::PictureType::CoverFront)
        .or_else(|| pictures.clone().next())?;
    decode(front.data())
}

/// A frame a little way into a video, past any black lead-in. mpv writes it into
/// `scratch`, which must be a folder nothing else uses.
fn video_frame(path: &Path, scratch: &Path) -> Option<DynamicImage> {
    fs::create_dir_all(scratch).ok()?;
    let folder = scratch.to_string_lossy();
    let mpv = Mpv::new(&[
        ("config", "no"),
        ("load-scripts", "no"),
        ("ytdl", "no"),
        ("terminal", "no"),
        // Files are looked at without being asked for, so nothing they point to is opened.
        ("access-references", "no"),
        ("vo", "image"),
        ("vo-image-format", "jpg"),
        ("vo-image-outdir", &folder),
        ("ao", "null"),
        ("aid", "no"),
        ("sid", "no"),
        ("sub-auto", "no"),
        ("audio-file-auto", "no"),
        ("cover-art-auto", "no"),
        ("hwdec", "no"),
        ("start", "10%"),
        ("hr-seek", "no"),
        ("frames", "1"),
    ])
    .ok()?;
    mpv.command(&["loadfile", &path.to_string_lossy()]).ok()?;
    let began = Instant::now();
    while began.elapsed() < PATIENCE {
        if matches!(mpv.wait_event(0.2), Some(Event::EndFile { .. } | Event::Shutdown)) {
            break;
        }
    }
    drop(mpv);
    let frame = fs::read_dir(scratch).ok()?.flatten().map(|e| e.path()).next()?;
    decode_file(&frame)
}

fn render(path: &Path, cache: &Path) -> Option<DynamicImage> {
    if path.is_dir() {
        return decode_file(&folder_cover(path)?);
    }
    match media::kind(&path.to_string_lossy())? {
        Kind::Video => {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let scratch = cache.join(format!(
                "work-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let frame = video_frame(path, &scratch);
            let _ = fs::remove_dir_all(&scratch);
            frame
        }
        Kind::Audio => embedded_cover(path).or_else(|| decode_file(&folder_cover(path.parent()?)?)),
        Kind::Playlist => None,
    }
}

/// The kept picture for a file or folder, making it first if need be. `None` when it has
/// none. This reads and decodes files, so call it off the interface thread.
pub fn picture(path: &Path, cache: &Path) -> Option<PathBuf> {
    // Only real files: an address must never be fetched just to draw a list.
    if !path.is_absolute() || !path.exists() {
        return None;
    }
    let name = name_for(path);
    let kept = cache.join(format!("{name}.jpg"));
    if kept.exists() {
        return Some(kept);
    }
    let none = cache.join(format!("{name}.none"));
    if none.exists() {
        return None;
    }
    let made = std::panic::catch_unwind(|| render(path, cache))
        .ok()
        .flatten()
        .and_then(|image| {
            let small = image.thumbnail(SIZE, SIZE).to_rgb8();
            let mut bytes = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 85)
                .encode_image(&small)
                .ok()?;
            store::write(&kept, &bytes).ok()?;
            Some(kept.clone())
        });
    // Remember a blank, unless it's a video and mpv itself couldn't be started.
    if made.is_none() && (media::kind(&path.to_string_lossy()) != Some(Kind::Video) || Mpv::new(&[]).is_ok())
    {
        let _ = store::write(&none, b"");
    }
    made
}

/// A channel's logo, fetched once and kept. A list can't use this to poke at the
/// person's own network: a logo there is only fetched if the channel is on that machine
/// too.
pub fn logo(url: &str, stream: &str, cache: &Path) -> Option<PathBuf> {
    let name = format!("logo-{:016x}", hash(&[url.as_bytes()]));
    let kept = cache.join(format!("{name}.png"));
    if kept.exists() {
        return Some(kept);
    }
    let none = cache.join(format!("{name}.none"));
    let failed_lately = fs::metadata(&none).and_then(|m| m.modified()).is_ok_and(|t| {
        t.elapsed()
            .is_ok_and(|age| age < Duration::from_secs(24 * 60 * 60))
    });
    if failed_lately {
        return None;
    }
    let own = net::host(stream);
    let allowed = |u: &str| net::host(u).is_some_and(|h| !net::is_private(&h) || Some(&h) == own.as_ref());
    let made = net::get_checked(url, 2 * 1024 * 1024, PATIENCE, allowed)
        .ok()
        .and_then(|bytes| std::panic::catch_unwind(move || decode(&bytes)).ok().flatten())
        .and_then(|image| {
            let mut bytes = Vec::new();
            image
                .thumbnail(128, 128)
                .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
                .ok()?;
            store::write(&kept, &bytes).ok()?;
            Some(kept.clone())
        });
    if made.is_none() {
        let _ = store::write(&none, b"");
    }
    made
}

/// Loads a kept picture as `(width, height, rgba)`.
pub fn pixels(kept: &Path) -> Option<(usize, usize, Vec<u8>)> {
    let image = decode_file(kept)?.to_rgba8();
    Some((image.width() as usize, image.height() as usize, image.into_raw()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("fireside-art-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn songs_and_folders_use_the_folder_cover() {
        let root = temp("cover");
        let cache = root.join("cache");
        let album = root.join("album");
        fs::create_dir_all(&album).unwrap();
        fs::write(album.join("song.mp3"), b"x").unwrap();
        assert_eq!(picture(&album.join("song.mp3"), &cache), None);
        // Another album, with a cover: made once, shrunk, and found again.
        let other = root.join("other");
        fs::create_dir_all(&other).unwrap();
        fs::write(other.join("song.mp3"), b"x").unwrap();
        DynamicImage::new_rgb8(900, 600)
            .save(other.join("Cover.png"))
            .unwrap();
        let kept = picture(&other.join("song.mp3"), &cache).unwrap();
        let (w, h, rgba) = pixels(&kept).unwrap();
        assert_eq!((w, h, rgba.len()), (384, 256, 384 * 256 * 4));
        assert_eq!(picture(&other.join("song.mp3"), &cache), Some(kept));
        assert!(picture(&other, &cache).is_some());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn logos_come_only_from_where_they_may() {
        let mut png = Vec::new();
        DynamicImage::new_rgba8(300, 150)
            .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let server = crate::net::testserver::serve(move |path, _| match path {
            "/logo.png" => (200, vec![], png.clone()),
            _ => (200, vec![], b"not a picture".to_vec()),
        });
        let cache = temp("logo");
        let url = format!("{server}/logo.png");
        // A far-off channel may not make Fireside fetch from this computer.
        assert_eq!(logo(&url, "https://tv.example.org/live", &cache), None);
        fs::remove_dir_all(&cache).unwrap();
        let kept = logo(&url, &format!("{server}/live"), &cache).unwrap();
        assert_eq!(pixels(&kept).map(|p| (p.0, p.1)), Some((128, 64)));
        assert_eq!(logo(&format!("{server}/other"), &url, &cache), None);
        fs::remove_dir_all(&cache).unwrap();
    }

    #[test]
    fn addresses_are_never_fetched() {
        let cache = temp("address");
        assert_eq!(picture(Path::new("https://example.org/a.mp4"), &cache), None);
        assert_eq!(picture(Path::new("relative.mp4"), &cache), None);
        assert_eq!(fs::read_dir(&cache).unwrap().count(), 0);
        fs::remove_dir_all(&cache).unwrap();
    }
}
