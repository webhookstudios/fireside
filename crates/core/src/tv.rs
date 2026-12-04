//! Live TV channels. Fireside ships with none: people add their own, from a channel list
//! file (`.m3u` / `.m3u8`) or one stream address at a time, and turn each on or off.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{media, store};

const MAX_BYTES: u64 = 32 * 1024 * 1024;
const MAX_CHANNELS: usize = 30_000;
const MAX_NAME: usize = 200;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Channel {
    pub name: String,
    pub url: String,
    pub group: String,
    /// The list it was imported from; empty when added by hand.
    pub list: String,
    /// Channels that are off stay saved but aren't offered for watching.
    pub on: bool,
}

impl Default for Channel {
    fn default() -> Channel {
        Channel {
            name: String::new(),
            url: String::new(),
            group: String::new(),
            list: String::new(),
            on: true,
        }
    }
}

impl Channel {
    pub fn matches(&self, needle: &str) -> bool {
        self.name.to_lowercase().contains(needle) || self.group.to_lowercase().contains(needle)
    }
}

fn tidy(text: &str) -> String {
    let cleaned: String = text.chars().filter(|c| !c.is_control()).take(MAX_NAME).collect();
    cleaned.trim().to_string()
}

/// A stream address a channel may use, or `None`. Files on this computer aren't channels.
pub fn address(text: &str) -> Option<String> {
    // Some lists add player settings after a bar, which aren't part of the address.
    let text = text.split('|').next().unwrap_or(text);
    media::safe_location(text).filter(|l| media::is_stream(l) && !l.contains(char::is_whitespace))
}

/// The value of `key="…"` in an `#EXTINF` line.
fn attribute<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let start = line.find(&format!("{key}=\""))? + key.len() + 2;
    let length = line[start..].find('"')?;
    Some(&line[start..start + length])
}

/// The name in an `#EXTINF` line: what follows the first comma outside quotes.
fn extinf_name(line: &str) -> &str {
    let mut quoted = false;
    for (i, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            ',' if !quoted => return &line[i + 1..],
            _ => {}
        }
    }
    ""
}

/// Reads the text of a channel list. The error says what is wrong in words for people.
pub fn parse(text: &str) -> Result<Vec<Channel>, String> {
    if text.contains("#EXT-X-") {
        return Err("That file is one stream's own playlist, not a channel list. \
                    Add the stream's web address as a single channel instead."
            .into());
    }
    let mut out: Vec<Channel> = Vec::new();
    let (mut name, mut group, mut extra_group) = (String::new(), String::new(), String::new());
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.trim();
        if let Some(info) = line.strip_prefix("#EXTINF:") {
            name = tidy(extinf_name(info));
            if name.is_empty() {
                name = tidy(attribute(info, "tvg-name").unwrap_or_default());
            }
            group = tidy(attribute(info, "group-title").unwrap_or_default());
        } else if let Some(g) = line.strip_prefix("#EXTGRP:") {
            extra_group = tidy(g);
        } else if !line.is_empty() && !line.starts_with('#') {
            if let Some(url) = address(line) {
                let group = if group.is_empty() { &extra_group } else { &group };
                out.push(Channel {
                    name: if name.is_empty() {
                        tidy(&media::title_for(&url))
                    } else {
                        name.clone()
                    },
                    group: group.split(';').next().unwrap_or_default().trim().to_string(),
                    url,
                    ..Channel::default()
                });
                if out.len() >= MAX_CHANNELS {
                    break;
                }
            }
            name.clear();
            group.clear();
            extra_group.clear();
        }
    }
    if out.is_empty() {
        return Err(
            "No channels were found in that file. A channel list is a text file ending \
                    in .m3u or .m3u8 with a web address for each channel."
                .into(),
        );
    }
    Ok(out)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Channels {
    pub all: Vec<Channel>,
}

#[derive(Debug, PartialEq)]
pub struct Imported {
    pub added: usize,
    pub already_there: usize,
}

impl Channels {
    pub fn load(path: &Path) -> Channels {
        let mut channels: Channels = store::load(path);
        // A file edited by hand mustn't slip in something that isn't a stream.
        channels.all.retain(|c| address(&c.url).is_some());
        channels
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        store::save(path, self)
    }

    /// Adds the channels of a list file. Ones already saved keep their on/off choice and
    /// pick up the list's latest name and group.
    pub fn import(&mut self, path: &Path) -> Result<Imported, String> {
        let size = fs::metadata(path)
            .map_err(|e| format!("That file couldn't be read: {e}"))?
            .len();
        if size > MAX_BYTES {
            return Err("That file is too large to be a channel list.".into());
        }
        let bytes = fs::read(path).map_err(|e| format!("That file couldn't be read: {e}"))?;
        let found = parse(&String::from_utf8_lossy(&bytes))?;
        let list = tidy(&path.file_stem().unwrap_or_default().to_string_lossy());
        let mut at: HashMap<String, usize> = self
            .all
            .iter()
            .enumerate()
            .map(|(i, c)| (c.url.clone(), i))
            .collect();
        let mut result = Imported {
            added: 0,
            already_there: 0,
        };
        for mut channel in found {
            if let Some(&i) = at.get(&channel.url) {
                self.all[i].name = channel.name;
                self.all[i].group = channel.group;
                result.already_there += 1;
            } else if self.all.len() < MAX_CHANNELS {
                channel.list = list.clone();
                at.insert(channel.url.clone(), self.all.len());
                self.all.push(channel);
                result.added += 1;
            }
        }
        Ok(result)
    }

    /// Adds one channel by hand.
    pub fn add(&mut self, name: &str, url: &str, group: &str) -> Result<(), String> {
        let url = address(url).ok_or(
            "That isn't a stream address. It usually starts with https://, http://, rtsp:// or rtmp://.",
        )?;
        if self.all.iter().any(|c| c.url == url) {
            return Err("That channel is already in your list.".into());
        }
        let name = Some(tidy(name))
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| media::title_for(&url));
        self.all.push(Channel {
            name,
            url,
            group: tidy(group),
            ..Channel::default()
        });
        Ok(())
    }

    pub fn remove(&mut self, urls: &[String]) {
        let gone: BTreeSet<&str> = urls.iter().map(String::as_str).collect();
        self.all.retain(|c| !gone.contains(c.url.as_str()));
    }

    pub fn set_on(&mut self, urls: &[String], on: bool) {
        let chosen: BTreeSet<&str> = urls.iter().map(String::as_str).collect();
        for channel in self.all.iter_mut().filter(|c| chosen.contains(c.url.as_str())) {
            channel.on = on;
        }
    }

    /// The groups among channels, in order. `only_on` leaves out switched-off channels.
    pub fn groups(&self, only_on: bool) -> Vec<String> {
        let names: BTreeSet<&str> = self
            .all
            .iter()
            .filter(|c| (c.on || !only_on) && !c.group.is_empty())
            .map(|c| c.group.as_str())
            .collect();
        names.into_iter().map(str::to_string).collect()
    }

    /// Address to name, so what's playing is called by its channel.
    pub fn names(&self) -> HashMap<String, String> {
        self.all.iter().map(|c| (c.url.clone(), c.name.clone())).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = "\u{feff}#EXTM3U\n\
        #EXTINF:-1 tvg-id=\"a\" group-title=\"News;World\",Channel, One\n\
        https://example.org/one.m3u8\n\
        #EXTINF:-1 tvg-name=\"Two\" group-title=\"Kids\",\n\
        #EXTVLCOPT:http-user-agent=x\n\
        http://example.org/two|User-Agent=x\n\
        #EXTGRP:Music\n\
        rtsp://example.org/three\n\
        /home/someone/film.mp4\n\
        edl://nope\n";

    #[test]
    fn reads_a_channel_list() {
        let channels = parse(LIST).unwrap();
        assert_eq!(channels.len(), 3);
        assert_eq!(
            (channels[0].name.as_str(), channels[0].group.as_str()),
            ("Channel, One", "News")
        );
        assert_eq!(
            (channels[1].name.as_str(), channels[1].url.as_str()),
            ("Two", "http://example.org/two")
        );
        assert_eq!(
            (channels[2].name.as_str(), channels[2].group.as_str()),
            ("three", "Music")
        );
        assert!(channels.iter().all(|c| c.on));
    }

    #[test]
    fn explains_the_wrong_kind_of_file() {
        let stream = "#EXTM3U\n#EXT-X-TARGETDURATION:6\n#EXTINF:6,\nseg1.ts\n";
        assert!(parse(stream).unwrap_err().contains("single channel"));
        assert!(parse("just some notes").unwrap_err().contains(".m3u"));
    }

    #[test]
    fn adds_toggles_removes_and_remembers() {
        let root = std::env::temp_dir().join(format!("fireside-tv-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let list = root.join("My TV.m3u");
        fs::write(&list, LIST).unwrap();
        let mut channels = Channels::default();
        assert!(channels.all.is_empty(), "starts blank");
        assert_eq!(
            channels.import(&list).unwrap(),
            Imported {
                added: 3,
                already_there: 0
            }
        );
        assert_eq!(channels.all[0].list, "My TV");
        channels.set_on(&["https://example.org/one.m3u8".into()], false);
        assert_eq!(
            channels.import(&list).unwrap(),
            Imported {
                added: 0,
                already_there: 3
            }
        );
        assert!(!channels.all[0].on, "importing again keeps the choice");
        assert_eq!(channels.groups(true), ["Kids", "Music"]);

        assert!(channels.add("Mine", "not an address", "").is_err());
        assert!(channels.add("Mine", "https://example.org/mine", "Home").is_ok());
        assert!(channels.add("Again", "https://example.org/mine", "").is_err());
        channels.remove(&["http://example.org/two".into()]);
        assert_eq!(channels.all.len(), 3);

        let file = root.join("channels.json");
        channels.save(&file).unwrap();
        assert_eq!(Channels::load(&file).all, channels.all);
        fs::remove_dir_all(&root).unwrap();
    }
}
