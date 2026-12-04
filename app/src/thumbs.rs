//! Pictures for lists and grids. They're made on worker threads, newest request first so
//! what's on screen comes before what has been scrolled past, and uploaded as textures
//! on the interface thread.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Condvar, Mutex};

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use fireside_core::{art, media};

const WORKERS: usize = 3;
/// Marks a request for a channel logo: this, its address, `\u{1}`, the stream's.
const LOGO: &str = "logo\u{1}";
const MAX_WAITING: usize = 200;
const MAX_TEXTURES: usize = 400;

enum Entry {
    Waiting,
    Nothing,
    Ready(TextureHandle, u64),
}

type Queue = Arc<(Mutex<Vec<String>>, Condvar)>;

pub struct Thumbs {
    queue: Queue,
    results: Receiver<(String, Option<ColorImage>)>,
    entries: HashMap<String, Entry>,
    frame: u64,
}

impl Thumbs {
    pub fn new(cache: PathBuf, ctx: &egui::Context) -> Thumbs {
        let queue: Queue = Arc::default();
        let (sender, results) = channel();
        for _ in 0..WORKERS {
            let (queue, sender, cache, ctx) = (queue.clone(), sender.clone(), cache.clone(), ctx.clone());
            std::thread::spawn(move || {
                loop {
                    let location = {
                        let (jobs, ready) = &*queue;
                        let mut jobs = jobs.lock().unwrap_or_else(|e| e.into_inner());
                        loop {
                            match jobs.pop() {
                                Some(job) => break job,
                                None => jobs = ready.wait(jobs).unwrap_or_else(|e| e.into_inner()),
                            }
                        }
                    };
                    let kept = match location.strip_prefix(LOGO).and_then(|l| l.split_once('\u{1}')) {
                        Some((logo, stream)) => art::logo(logo, stream, &cache),
                        None => art::picture(Path::new(&location), &cache),
                    };
                    let image = kept
                        .and_then(|kept| art::pixels(&kept))
                        .map(|(w, h, rgba)| ColorImage::from_rgba_unmultiplied([w, h], &rgba));
                    if sender.send((location, image)).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            });
        }
        Thumbs {
            queue,
            results,
            entries: HashMap::new(),
            frame: 0,
        }
    }

    /// The picture for a local file or folder if it's ready. Otherwise it's asked for,
    /// and a repaint follows when it arrives.
    pub fn get(&mut self, location: &str) -> Option<TextureHandle> {
        if location.is_empty() || media::is_stream(location) {
            return None;
        }
        self.request(location)
    }

    /// A channel's logo, fetched from the web the first time.
    pub fn logo(&mut self, logo: &str, stream: &str) -> Option<TextureHandle> {
        self.request(&format!("{LOGO}{logo}\u{1}{stream}"))
    }

    fn request(&mut self, location: &str) -> Option<TextureHandle> {
        match self.entries.get_mut(location) {
            Some(Entry::Ready(texture, used)) => {
                *used = self.frame;
                Some(texture.clone())
            }
            Some(_) => None,
            None => {
                self.entries.insert(location.to_string(), Entry::Waiting);
                let (jobs, ready) = &*self.queue;
                let mut jobs = jobs.lock().unwrap_or_else(|e| e.into_inner());
                jobs.push(location.to_string());
                // Whatever fell far behind is forgotten, to be asked for again if seen.
                if jobs.len() > MAX_WAITING {
                    let stale = jobs.remove(0);
                    self.entries.remove(&stale);
                }
                ready.notify_one();
                None
            }
        }
    }

    /// Call once a frame.
    pub fn update(&mut self, ctx: &egui::Context) {
        self.frame += 1;
        while let Ok((location, image)) = self.results.try_recv() {
            let entry = match image {
                Some(image) => Entry::Ready(
                    ctx.load_texture(location.as_str(), image, TextureOptions::LINEAR),
                    self.frame,
                ),
                None => Entry::Nothing,
            };
            self.entries.insert(location, entry);
        }
        let mut held: Vec<(u64, String)> = self
            .entries
            .iter()
            .filter_map(|(k, e)| match e {
                Entry::Ready(_, used) => Some((*used, k.clone())),
                _ => None,
            })
            .collect();
        if held.len() > MAX_TEXTURES {
            held.sort();
            for (used, location) in held.iter().take(held.len() - MAX_TEXTURES) {
                if used + 2 < self.frame {
                    self.entries.remove(location);
                }
            }
        }
    }

    /// Forgets everything, so changed files and new covers are seen.
    pub fn clear(&mut self) {
        self.queue.0.lock().unwrap_or_else(|e| e.into_inner()).clear();
        self.entries.clear();
    }

    /// How many pictures are showing and how many are still being made.
    pub fn counts(&self) -> (usize, usize) {
        let ready = self
            .entries
            .values()
            .filter(|e| matches!(e, Entry::Ready(..)))
            .count();
        let waiting = self
            .entries
            .values()
            .filter(|e| matches!(e, Entry::Waiting))
            .count();
        (ready, waiting)
    }
}
