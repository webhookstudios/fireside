# Fireside 2.0.0

Fireside, rebuilt in Rust, and now for **Linux, Windows and Mac**.

## New

- Runs on Windows 10 and 11, and on macOS 12 or newer (Apple silicon and Intel), as well as Linux.
- Live TV from your own channel lists: add an `.m3u` / `.m3u8` file, its web address, or one stream at a time. Switch channels on or off, mark favorites, and turn Live TV off altogether if you don't want it.
- Casting to Chromecast devices needs nothing extra, alongside DLNA TVs and speakers.
- A Settings page, and a Legal & privacy page.
- Keeping to one window, and subtitle font and size.

## Changed since 1.1.1

- **Live TV starts empty.** The built-in channel directory is gone; add the list you'd like.
- The Linux package is now for 64-bit Intel and AMD computers.
- Your theme, volume, favorites, resume points and recent items carry over, and your playlists are shared.

## Installing

| System | File |
| --- | --- |
| Linux (Ubuntu 24.04 or newer) | `fireside_2.0.0_amd64.deb` |
| Windows 10 and 11 | `Fireside-2.0.0-windows-setup.exe`, or the portable `.zip` |
| Mac (macOS 12 or newer) | `Fireside-2.0.0-macos-universal.dmg` |

The Windows and Mac files aren't signed with a paid certificate. On Windows choose **More info**, then **Run anyway**. On a Mac, open Fireside once, then choose **Open Anyway** under System Settings › Privacy & Security.

This is the first Rust release. The builds are checked by machine on all three systems; the Windows and Mac apps and casting to real TVs have had little use so far, so please report anything that misbehaves.
