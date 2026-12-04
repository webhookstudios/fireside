# Fireside (Rust)

The rewrite of Fireside, the media player, in Rust, so one app can run on Linux, macOS and
Windows. It's an early build (2.0.0-alpha.1). The released Fireside in `../fireside` is
unchanged. This one is also called Fireside and replaces it once it's finished.

**Tested so far:** Linux (Ubuntu 26.04, GNOME on Wayland). The build check also compiles it
and runs the unit tests on macOS and Windows, but it hasn't been used on either.

## Install (no terminal)

Every installer brings playback with it or pulls it in, so nobody needs a terminal.

| System | File | Playback library |
| --- | --- | --- |
| Linux (Ubuntu 24.04 or newer, and Debian-style systems with `libmpv2`) | `.deb` | installed along with it |
| Windows 10 and 11, 64-bit | `-windows-setup.exe`, or the portable `.zip` | inside the app |
| macOS on Apple silicon | `.dmg` | inside the app |

The **Installers** workflow on GitHub (Actions › Installers › Run workflow) builds all
three, or one you choose, and checks that each copy plays. A `.deb` can also be made here with
`./build-deb.sh`; one built on this PC needs Ubuntu 26.04 or newer. It upgrades the earlier
(1.x) Fireside package; to go back, install that package again.

The Windows and Mac builds aren't signed with a paid certificate, so Windows SmartScreen and
macOS ask for confirmation the first time (on a Mac: System Settings › Privacy & Security ›
Open Anyway). The Mac build needs the version of macOS it was built on or newer.

A copy run some other way on Ubuntu or Debian offers **Install it for me** when the library
is missing. `fireside --self-check` plays a silent test sound without opening a window.

## How it's put together

| Folder | What it is |
| --- | --- |
| `app/` | The window: pages, control bars, menus, and video drawn with OpenGL (egui) |
| `crates/core/` | Everything that isn't drawing: player, queue, folders, music, pictures, channels, casting, settings |
| `crates/mpv/` | A small safe layer over libmpv, loaded when the app starts |
| `crates/theme/` | The Sedge look: the shared 12 themes and 10 accents, fonts and icons |
| `packaging/` | The Windows and macOS installers |
| `tools/licenses.py` | Regenerates the library license list shown in the app |

Playback is [mpv](https://mpv.io)'s library. It isn't linked at build time, so building needs
only Rust. `FIRESIDE_LIBMPV` names a particular library file to use.

## Build and run

```bash
cargo run --release
```

## Your data

On Linux it lives where Fireside's always has. Settings go in a new file
(`~/.config/fireside/preferences.json`), so the earlier version's own settings stay as they
were; the first run reads its theme, volume, favorites, resume points and recent items.
Playlists are shared. `FIRESIDE_PROFILE_DIR` puts everything in a folder of your choosing.

## Live TV

Fireside comes with no channels. People add their own:

- **A channel list**: a text file ending in `.m3u` or `.m3u8`, with two lines per channel:

  ```
  #EXTM3U
  #EXTINF:-1 group-title="News",Channel name
  https://example.com/news/live.m3u8
  ```

- **One channel at a time**: a name and its stream address (`https://`, `http://`,
  `rtsp://`, `rtmp://` and a few others).

A list can also be added by its web address, and fetched again with **Update**. Channels can
be marked as favorites, switched on and off, and removed one at a time or a whole list at
once. Logos named in a list are downloaded (this can be turned off), and Live TV can be
turned off altogether in Settings.

## Casting, mini player and media keys

- **Casting** sends what's playing to a DLNA / UPnP TV or speaker, or to a Chromecast, on the
  same network. A file on this computer is shared with that device only, at a random address,
  while casting. If a firewall is on, allow connections from your local network. It has been
  tested against stand-ins, not yet on a real TV.
- **Mini player** (Ctrl+M): a small window with the picture or cover art. On Linux, right-click
  its title bar and choose Always on Top to keep it above other windows.
- **Media keys** and the system's media controls: MPRIS on Linux (tested); the Windows and
  macOS controls are built but untried.

## Where it stands

**Working:** video, music, streams and `.m3u`/`.pls` lists; queue with shuffle and repeat;
videos and folders as a grid of thumbnails or a list; music by song, album and artist with
cover art, over drifting embers, a warm glow or plain; favorites and saved playlists;
continue watching and recent; resume; subtitles with timing, font and size; audio tracks;
speed; frame step; equalizer with presets; picture adjustments; video size; snapshots; play
as audio; sleep timer; gapless audio (mpv's); keeping the screen awake; drag and drop; your
own Live TV channels with logos and favorites; casting; mini player; media keys; one window;
floating, docked and minimal control bars; themes and accents; Settings; Legal & privacy.

**Limits:**

- Casting hasn't been tried on a real TV.
- The Windows and Mac apps are built and checked by machine, but nobody has used them yet.
- On a Mac, opening a file from Finder doesn't reach the app yet; drag it onto the window
  or use the open button. Intel Macs aren't built for.

**Before sharing the packages:** the app is GPL, so this source has to be published where the
people who get it can reach it. The wording under Legal & privacy (`app/src/ui/legal.rs`) is
a plain-language draft and hasn't had a legal review.

## Tests

```bash
cargo test
```

Playback tests need libmpv and a folder holding `Sample Clip.webm` (about a minute), a
matching `Sample Clip.srt` and two songs:

```bash
FIRESIDE_TEST_MEDIA=/path/to/folder cargo test -p fireside-core --test playback -- --ignored --test-threads=1
```

`FIRESIDE_SELFTEST=/path/for/pictures` makes the app visit its pages, save a picture of each
and quit; add `FIRESIDE_SELFTEST_MEDIA=/path/to/video` to play something on the way and
`FIRESIDE_SELFTEST_CHANNELS=/path/to/list.m3u` to try Live TV (also
`FIRESIDE_SELFTEST_LIST_URL`, `FIRESIDE_SELFTEST_SONG` and `FIRESIDE_SELFTEST_TV`, the
description address of a DLNA TV). Use it
with `FIRESIDE_PROFILE_DIR` so your own data isn't touched.

## License

GPL-2.0-or-later. Young Serif and Public Sans are under the SIL Open Font License.
