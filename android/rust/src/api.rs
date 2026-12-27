//! Every method Kotlin can call. Saved files have the same shape as the desktop app's.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};

use fireside_core::history::History;
use fireside_core::paths::Paths;
use fireside_core::settings::{EQ_FREQUENCIES, EQ_PRESETS, Settings};
use fireside_core::tv::{Channel, Channels};
use fireside_core::{art, media, playlist, store, tv};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

type Answer = Result<Value, String>;

/// The desktop's settings, plus a few that only make sense on a phone.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Prefs {
    #[serde(flatten)]
    desktop: Settings,
    /// What happens to a video when the person goes elsewhere: "window", "sound" or "pause".
    #[serde(default = "window")]
    leaving: String,
    /// "newest", "name" or "longest".
    #[serde(default = "newest")]
    video_sort: String,
    /// Swiping up and down over a video changes its brightness and volume.
    #[serde(default = "yes")]
    swipes: bool,
    /// The last thing played, as Kotlin wrote it down, so it can be picked up again.
    #[serde(default)]
    last: String,
    /// How far into it they were, in seconds.
    #[serde(default)]
    last_at: f64,
    /// The rows Home shows by itself.
    #[serde(default = "yes")]
    new_videos: bool,
    #[serde(default = "yes")]
    new_music: bool,
    #[serde(default = "yes")]
    home_going: bool,
    #[serde(default = "yes")]
    home_played: bool,
    #[serde(default = "yes")]
    home_channels: bool,
    /// Starred folders show as "folders" to open, or with their "videos" in a grid each.
    #[serde(default = "folders")]
    home_folders: String,
    /// The size of each list of tiles there, across and down, by the setting that holds the list.
    #[serde(default)]
    home_grids: std::collections::BTreeMap<String, [u8; 2]>,
    /// Folders of videos kept on Home, in the order they were starred.
    #[serde(default)]
    starred: Vec<String>,
    /// Folders of music, and playlists by name, kept there too.
    #[serde(default)]
    starred_music: Vec<String>,
    #[serde(default)]
    home_playlists: Vec<String>,
    /// Pictures chosen for them: "item:" and a video or song, or "file:" and a name in folder-covers.
    /// Music folders are listed as "music:…" and playlists as "playlist:…".
    #[serde(default)]
    folder_covers: std::collections::BTreeMap<String, String>,
    /// Folders left out of Videos and of Music, with everything in them.
    #[serde(default)]
    hidden_videos: Vec<String>,
    #[serde(default)]
    hidden_music: Vec<String>,
    /// Folders Android doesn't list by itself, by the address it gave when they were picked.
    #[serde(default)]
    added_videos: Vec<String>,
    #[serde(default)]
    added_music: Vec<String>,
}

fn window() -> String {
    "window".into()
}
fn newest() -> String {
    "newest".into()
}
fn yes() -> bool {
    true
}
fn folders() -> String {
    "folders".into()
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs {
            desktop: Settings::default(),
            leaving: window(),
            video_sort: newest(),
            swipes: true,
            last: String::new(),
            last_at: 0.0,
            new_videos: true,
            new_music: true,
            home_going: true,
            home_played: true,
            home_channels: true,
            home_folders: folders(),
            home_grids: Default::default(),
            starred: Vec::new(),
            starred_music: Vec::new(),
            home_playlists: Vec::new(),
            folder_covers: Default::default(),
            hidden_videos: Vec::new(),
            hidden_music: Vec::new(),
            added_videos: Vec::new(),
            added_music: Vec::new(),
        }
    }
}

impl Prefs {
    /// The lists of folders, by the name Kotlin uses.
    fn folders(&mut self, which: &str) -> Option<&mut Vec<String>> {
        Some(match which {
            "starred" => &mut self.starred,
            "starred_music" => &mut self.starred_music,
            "home_playlists" => &mut self.home_playlists,
            "hidden_videos" => &mut self.hidden_videos,
            "hidden_music" => &mut self.hidden_music,
            "added_videos" => &mut self.added_videos,
            "added_music" => &mut self.added_music,
            _ => return None,
        })
    }
}

struct Core {
    paths: Paths,
    prefs: Prefs,
    history: History,
    channels: Channels,
}

static CORE: OnceLock<Mutex<Core>> = OnceLock::new();

fn core() -> Result<MutexGuard<'static, Core>, String> {
    let m = CORE.get().ok_or("Fireside isn't ready yet.")?;
    Ok(m.lock().unwrap_or_else(|e| e.into_inner()))
}

fn s<'a>(a: &'a Value, key: &str) -> &'a str {
    a[key].as_str().unwrap_or_default()
}
fn n(a: &Value, key: &str) -> f64 {
    a[key].as_f64().unwrap_or(0.0)
}
fn yn(a: &Value, key: &str) -> bool {
    a[key].as_bool().unwrap_or(false)
}
fn list(a: &Value, key: &str) -> Vec<String> {
    a[key].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
}
fn written(r: std::io::Result<()>) -> Result<(), String> {
    r.map_err(|e| format!("That couldn't be saved: {e}."))
}

pub fn run(method: &str, a: &Value) -> Answer {
    Ok(match method {
        "start" => {
            CORE.get_or_init(|| {
                let paths = Paths::under(Path::new(s(a, "data")));
                let _ = std::fs::create_dir_all(&paths.cache);
                let mut prefs: Prefs = store::load(&paths.settings);
                prefs.desktop = prefs.desktop.sanitized();
                Mutex::new(Core { history: store::load(&paths.history), channels: Channels::load(&paths.channels), prefs, paths })
            });
            Value::Null
        }
        "themes" => serde_json::from_str(include_str!("../../../crates/theme/assets/themes.json")).map_err(|e| e.to_string())?,
        "settings" => json!(core()?.prefs),
        "set" => set(a)?,
        // One folder on or off a list, so quick taps never undo each other.
        "folder" => {
            let mut c = core()?;
            let (name, on) = (s(a, "folder").trim_end_matches('/').to_string(), yn(a, "on"));
            let list = c.prefs.folders(s(a, "list")).ok_or("That setting couldn't be changed.")?;
            let there = list.contains(&name);
            if on && !there && !name.is_empty() {
                list.push(name);
            } else if !on {
                list.retain(|x| *x != name);
            }
            written(store::save(&c.paths.settings, &c.prefs))?;
            json!(c.prefs)
        }

        "grid" => {
            let mut c = core()?;
            let which = s(a, "list");
            c.prefs.folders(which).ok_or("That setting couldn't be changed.")?;
            c.prefs.home_grids.insert(which.into(), [n(a, "columns").clamp(1.0, 5.0) as u8, n(a, "rows").clamp(1.0, 6.0) as u8]);
            written(store::save(&c.paths.settings, &c.prefs))?;
            json!(c.prefs)
        }
        "cover" => {
            let mut c = core()?;
            let name = s(a, "folder").trim_end_matches('/').to_string();
            match s(a, "cover") {
                "" => c.prefs.folder_covers.remove(&name),
                cover => c.prefs.folder_covers.insert(name, cover.into()),
            };
            written(store::save(&c.paths.settings, &c.prefs))?;
            json!(c.prefs)
        }

        // The equalizer's shapes are the desktop's; Kotlin fits them to the phone's own bands.
        "presets" => json!({
            "frequencies": EQ_FREQUENCIES,
            "presets": EQ_PRESETS.iter().map(|(id, name, gains)| json!({ "id": id, "name": name, "gains": gains })).collect::<Vec<_>>(),
        }),
        "choose_preset" => {
            let mut c = core()?;
            c.prefs.desktop.choose_preset(s(a, "id"));
            written(store::save(&c.paths.settings, &c.prefs))?;
            json!(c.prefs)
        }

        // Where things were left.
        "place" => {
            let mut c = core()?;
            c.history.remember(s(a, "loc"), n(a, "pos"), n(a, "dur"));
            written(store::save(&c.paths.history, &c.history))?;
            Value::Null
        }
        "position" => {
            let c = core()?;
            json!(if c.prefs.desktop.resume { c.history.position(s(a, "loc")).unwrap_or(0.0) } else { 0.0 })
        }
        "started" => {
            let mut c = core()?;
            c.history.add_recent(s(a, "loc"), s(a, "title"));
            written(store::save(&c.paths.history, &c.history))?;
            Value::Null
        }
        "forget" => {
            let mut c = core()?;
            c.history.forget(s(a, "loc"));
            written(store::save(&c.paths.history, &c.history))?;
            Value::Null
        }
        "history" => {
            let c = core()?;
            json!({ "resume": c.history.resume, "recent": c.history.recent })
        }
        "clear_history" => {
            let mut c = core()?;
            c.history = History::default();
            c.prefs.last.clear();
            written(store::save(&c.paths.history, &c.history))?;
            written(store::save(&c.paths.settings, &c.prefs))?;
            Value::Null
        }

        "playlists" => {
            let folder = core()?.paths.playlists.clone();
            json!(
                playlist::saved(&folder)
                    .into_iter()
                    .map(|(name, file)| json!({ "name": name, "items": playlist::read(&file).unwrap_or_default() }))
                    .collect::<Vec<_>>()
            )
        }
        "playlist" => json!(playlist::read(&playlist_file(s(a, "name"))?).map_err(|_| "That playlist is gone.")?),
        "playlist_save" => {
            written(playlist::write(&playlist_file(s(a, "name"))?, &list(a, "items")))?;
            Value::Null
        }
        "playlist_add" => {
            let file = playlist_file(s(a, "name"))?;
            let mut items = playlist::read(&file).unwrap_or_default();
            items.extend(list(a, "items"));
            written(playlist::write(&file, &items))?;
            json!(items.len())
        }
        "playlist_delete" => {
            let file = playlist_file(s(a, "name"))?;
            let items = playlist::read(&file).unwrap_or_default();
            written(std::fs::remove_file(&file))?;
            json!(items)
        }
        "playlist_rename" => {
            let (from, to) = (playlist_file(s(a, "name"))?, playlist_file(s(a, "to"))?);
            if to.exists() {
                return Err("There's already a playlist with that name.".into());
            }
            written(std::fs::rename(&from, &to))?;
            // Its tile on Home keeps its place and its cover.
            let name = |p: &Path| p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let mut c = core()?;
            for x in c.prefs.home_playlists.iter_mut().filter(|x| **x == name(&from)) {
                *x = name(&to);
            }
            if let Some(cover) = c.prefs.folder_covers.remove(&format!("playlist:{}", name(&from))) {
                c.prefs.folder_covers.insert(format!("playlist:{}", name(&to)), cover);
            }
            written(store::save(&c.paths.settings, &c.prefs))?;
            json!(c.prefs)
        }
        // The entries of a list file someone opened from another app.
        "parse_list" => json!(playlist::parse(s(a, "text"), Path::new(s(a, "folder")), yn(a, "pls"))),
        "address" => json!(media::safe_location(s(a, "text")).filter(|l| media::is_stream(l)).ok_or("That isn't an address Fireside can play. It usually starts with https:// or http://.")?),
        "title" => json!(media::title_for(s(a, "loc"))),

        "tv" => tv_summary(&core()?.channels),
        "channels" => channels(&core()?.channels, a),
        "channel" => {
            let c = core()?;
            json!(c.channels.all.iter().find(|x| x.url == s(a, "url")))
        }
        "neighbor" => neighbor(&core()?.channels, s(a, "url"), n(a, "step") as i64),
        "tv_file" => {
            // The shared code reads a file, and names the list after it.
            let name = playlist::file_name(s(a, "name").rsplit_once('.').map_or(s(a, "name"), |x| x.0)).unwrap_or_else(|| "Channels.m3u8".into());
            let mut c = core()?;
            let folder = c.paths.cache.join("incoming");
            let file = folder.join(name);
            written(store::write(&file, s(a, "text").as_bytes()))?;
            let found = c.channels.import(&file);
            let _ = std::fs::remove_dir_all(&folder);
            changed(&mut c, found?)?
        }
        "tv_web" => {
            let url = s(a, "url").trim().to_string();
            let bytes = tv::download(&url)?;
            let mut c = core()?;
            let found = c.channels.import_web(&url, &bytes)?;
            changed(&mut c, found)?
        }
        "tv_add" => {
            let mut c = core()?;
            c.channels.add(s(a, "name"), s(a, "url"), s(a, "group"))?;
            written(c.channels.save(&c.paths.channels))?;
            Value::Null
        }
        "tv_remove" => {
            let mut c = core()?;
            let gone = chosen(&c.channels, a);
            c.channels.remove(&gone);
            written(c.channels.save(&c.paths.channels))?;
            json!(gone.len())
        }
        "tv_on" => {
            let mut c = core()?;
            let which = chosen(&c.channels, a);
            c.channels.set_on(&which, yn(a, "on"));
            written(c.channels.save(&c.paths.channels))?;
            Value::Null
        }
        "tv_favorite" => {
            let mut c = core()?;
            c.channels.set_favorite(s(a, "url"), yn(a, "on"));
            written(c.channels.save(&c.paths.channels))?;
            Value::Null
        }
        "logo" => {
            let (cache, wanted) = {
                let c = core()?;
                (c.paths.cache.clone(), c.prefs.desktop.channel_logos)
            };
            json!(if wanted { art::logo(s(a, "logo"), s(a, "url"), &cache) } else { None })
        }
        _ => return Err(format!("Fireside doesn't know how to “{method}”.")),
    })
}

/// Changes the settings named, leaves the rest, and gives them all back.
fn set(a: &Value) -> Answer {
    let mut c = core()?;
    let mut all = serde_json::to_value(&c.prefs).map_err(|e| e.to_string())?;
    if let (Some(all), Some(new)) = (all.as_object_mut(), a.as_object()) {
        all.extend(new.iter().map(|(k, v)| (k.clone(), v.clone())));
    }
    let mut prefs: Prefs = serde_json::from_value(all).map_err(|_| "That setting couldn't be changed.")?;
    prefs.desktop = prefs.desktop.sanitized();
    c.prefs = prefs;
    written(store::save(&c.paths.settings, &c.prefs))?;
    Ok(json!(c.prefs))
}

fn playlist_file(name: &str) -> Result<PathBuf, String> {
    let name = playlist::file_name(name).ok_or("Give the playlist a name.")?;
    Ok(core()?.paths.playlists.join(name))
}

fn changed(c: &mut Core, found: tv::Imported) -> Answer {
    written(c.channels.save(&c.paths.channels))?;
    Ok(json!({ "added": found.added, "known": found.already_there, "removed": found.removed }))
}

fn tv_summary(t: &Channels) -> Value {
    let mut lists: Vec<Value> = Vec::new();
    let mut names: Vec<&str> = t.all.iter().map(|c| c.list.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    for name in names {
        let mine = t.all.iter().filter(|c| c.list == name);
        lists.push(json!({
            "name": name,
            "url": t.sources.iter().find(|x| x.list == name).map_or("", |x| x.url.as_str()),
            "count": mine.clone().count(),
            "on": mine.filter(|c| c.on).count(),
        }));
    }
    json!({
        "total": t.all.len(),
        "on": t.all.iter().filter(|c| c.on).count(),
        "favorites": t.all.iter().filter(|c| c.on && c.favorite).count(),
        "groups": t.groups(true),
        "all_groups": t.groups(false),
        "lists": lists,
    })
}

/// Which channels a change is about: addresses, or a whole list or group.
fn chosen(t: &Channels, a: &Value) -> Vec<String> {
    if a["urls"].is_array() {
        return list(a, "urls");
    }
    t.all
        .iter()
        .filter(|c| a["list"].as_str().is_none_or(|x| x == c.list) && a["group"].as_str().is_none_or(|x| x == c.group))
        .map(|c| c.url.clone())
        .collect()
}

/// Channels for a page. Favorites come first; lists can be huge, so only so many are sent.
fn channels(t: &Channels, a: &Value) -> Value {
    const MOST: usize = 1500;
    let needle = s(a, "q").trim().to_lowercase();
    let (group, from) = (s(a, "group"), a["list"].as_str());
    let (every, liked) = (yn(a, "every"), yn(a, "favorites"));
    let mut found: Vec<&Channel> = t
        .all
        .iter()
        .filter(|c| (every || c.on) && (!liked || c.favorite))
        .filter(|c| (group.is_empty() || c.group == group) && from.is_none_or(|l| c.list == l))
        .filter(|c| needle.is_empty() || c.matches(&needle))
        .collect();
    if !every {
        found.sort_by_key(|c| !c.favorite);
    }
    json!({ "found": found.len(), "channels": found.into_iter().take(MOST).collect::<Vec<_>>() })
}

/// The channel before or after this one: among favorites if it's one, else in its group.
fn neighbor(t: &Channels, url: &str, step: i64) -> Value {
    let Some(here) = t.all.iter().find(|c| c.url == url) else { return Value::Null };
    let around: Vec<&Channel> = t.all.iter().filter(|c| c.url == url || (c.on && if here.favorite { c.favorite } else { c.group == here.group })).collect();
    let at = around.iter().position(|c| c.url == url).unwrap_or(0) as i64;
    let next = around[(at + step).rem_euclid(around.len() as i64) as usize];
    if next.url == url { Value::Null } else { json!(next) }
}
