# Fireside

*Part of the Sedge family of webhookstudios apps.*

A media player for Linux, Windows and Mac. Fireside plays videos, music, web streams and
playlists, and keeps your library close by: videos as thumbnails, music by album and artist,
favorite folders, saved playlists, and live TV from your own channel lists.

![A video playing with the floating control bar](docs/screenshots/video.png)

## Download

Get the newest version from the **[latest release](https://github.com/webhookstudios/fireside/releases/latest)**:

| System | File | How to install |
| --- | --- | --- |
| Linux (Ubuntu 24.04 or newer, 64-bit Intel or AMD) | `fireside_<version>_amd64.deb` | Open it with your software installer. Grove also installs and updates it. |
| Windows 10 and 11, 64-bit | `Fireside-<version>-windows-setup.exe` | Open it and follow the steps. There is also a portable `.zip`. |
| Mac (Apple silicon or Intel), macOS 12 or newer | `Fireside-<version>-macos-universal.dmg` | Open it and drag Fireside to Applications. |

Everything Fireside needs comes with it or is installed alongside it.

The Windows and Mac files aren't signed with a paid certificate, so your system asks you to
confirm the first time. On Windows choose **More info**, then **Run anyway**. On a Mac, open
Fireside once, then go to **System Settings › Privacy & Security** and choose **Open Anyway**.

## What it does

- **Plays nearly anything:** MKV, MP4, WebM, AVI, MOV, MP3, FLAC, Ogg, Opus, AAC, WAV and
  more, web streams (Ctrl+L) and `.m3u` / `.pls` lists.
- **Library.** Videos and folders as thumbnails or a list. Star a folder to keep it under
  Favorites.
- **Music** by song, album or artist, with cover art, search, and gapless playback.
- **Playlists** you make yourself, kept as `.m3u8` files.
- **Continue watching:** videos you stopped partway pick up where you left off.
- **Live TV** from your own channel lists.
- **Casting** to a TV or speaker on your network.
- **Mini player,** media keys, a sleep timer, snapshots and play-as-audio.
- **Watching:** subtitles with timing, font and size; audio tracks; speed; frame step; a
  ten-band equalizer with presets; picture adjustments; video size.
- **Yours:** twelve themes and ten accent colors; floating, docked or minimal controls;
  drifting embers, a warm glow or plain behind music.

![Videos as thumbnails](docs/screenshots/videos.png)

![Albums](docs/screenshots/albums.png)

![A song playing over drifting embers](docs/screenshots/music.png)

![The mini player](docs/screenshots/mini.png)

![Settings](docs/screenshots/settings.png)

## Live TV

Fireside comes with no channels, because what you can watch depends on where you live. Add
your own:

- **A channel list**: a text file ending in `.m3u` or `.m3u8`, or its web address, with two
  lines per channel:

  ```
  #EXTM3U
  #EXTINF:-1 group-title="News",Channel name
  https://example.com/news/live.m3u8
  ```

- **One channel at a time**: a name and its stream address (`https://`, `http://`,
  `rtsp://`, `rtmp://` and a few others).

Channels can be marked as favorites, switched on and off, and removed one at a time or a
whole list at once. A list added by web address can be fetched again with **Update**. Logos
named in a list are downloaded (this can be turned off), and Live TV can be turned off
altogether in Settings. Only add sources you are allowed to watch.

![Choosing channels](docs/screenshots/live-tv.png)

## Casting

Casting sends what's playing to a DLNA / UPnP TV or speaker, or to a Chromecast, on the same
network. A file on your computer is shared with that device only, at a random address, while
casting. If a firewall is on, allow connections from your local network. Casting has been
tested against stand-in devices; please report how your TV behaves.

## Keys

| Key | Does |
| --- | --- |
| Space or K | Play or pause |
| Left / Right | Skip back or forward (Shift for six times as far) |
| Up / Down, M | Volume, mute |
| , and . | Step one frame |
| [ ] = | Slower, faster, normal speed |
| N / P | Next, previous |
| V / B | Next subtitle / audio track |
| G / H | Subtitles earlier / later |
| A | Change the video size |
| S | Snapshot |
| F, Esc | Fullscreen, leave fullscreen |
| F9 | Show the queue |
| Ctrl+M | Mini player |
| Ctrl+O / Ctrl+L / Ctrl+S | Open files / a web address / save the queue as a playlist |

On a Mac, use ⌘ in place of Ctrl.

## Coming from Fireside 1.x

Your theme, volume, favorites, resume points and recent items carry over on Linux, and your
playlists are shared. Live TV now starts empty: add the channel list you'd like. The earlier
version's settings file is left as it was, and its releases are still available.

## How it's built

Rust, with [egui](https://github.com/emilk/egui) for the interface and the
[mpv](https://mpv.io) library for playback, loaded when the app starts.

| Folder | What it is |
| --- | --- |
| `app/` | The window: pages, control bars, menus, and video drawn with OpenGL |
| `crates/core/` | Everything that isn't drawing: player, queue, folders, music, pictures, channels, casting, settings |
| `crates/mpv/` | A small safe layer over libmpv |
| `crates/theme/` | The Sedge look: themes, accents, fonts and icons |
| `packaging/` | The Windows and macOS installers |
| `tools/licenses.py` | Regenerates the library license list shown in the app |

```bash
cargo run --release
```

Running from source needs the mpv library: `sudo apt install libmpv2` on Ubuntu,
`brew install mpv` on a Mac, or `libmpv-2.dll` beside the program on Windows.
`FIRESIDE_LIBMPV` names a particular library file. `./build-deb.sh` makes a `.deb`. The
**Installers** workflow builds all three systems and checks that each copy plays; a version
tag also publishes the release.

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
and quit; add `FIRESIDE_SELFTEST_MEDIA=/path/to/video` to play something on the way, and
use `FIRESIDE_PROFILE_DIR` so your own data isn't touched.
`fireside --self-check` plays a silent test sound without opening a window.

## Your data

On Linux: settings in `~/.config/fireside/preferences.json`; playlists and channels in
`~/.local/share/fireside/`; thumbnails and the music list in `~/.cache/fireside/`. The Legal
& privacy page in the app lists the folders on your system.

## License

GPL-2.0-or-later. The Young Serif and Public Sans fonts are under the SIL Open Font License.
Libraries bundled with the Windows and Mac apps keep their own licenses, included in each.
