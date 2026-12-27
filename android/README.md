# Fireside for Android

Videos, music and your own Live TV channels on the phone, and the music in the car through
Android Auto. It uses the same Rust library as the desktop Fireside
(`../crates/core`) for settings, history, playlists and channels, with
screens made for Android. Playing itself is Android's Media3.

## Layout

- `rust/`: the bridge to the shared library. One call, `Native.call(method, json)`; the methods are in `rust/src/api.rs`, and those for TVs in `rust/src/cast.rs`.
- `app/src/main/java/.../core/`: the bridge's other end, and `Library.kt`, which reads Android's own list of videos and songs.
  `Added.kt` reads folders people add by hand (hidden ones, USB drives) file by file, and `Folders.kt` decides which folders show.
  What Home shows is all in Settings, Customize Home (`HomeSettings.kt`). Its tiles are `Pin`s: video folders,
  music folders and playlists, with covers in `FolderCovers.kt`.
- `app/src/main/java/.../play/`: playback, the lock screen, and Android Auto (`CarLibrary.kt`, `PlaybackService.kt`).
  `Cast.kt` follows a TV or speaker, `Rtmp.kt` reads RTMP, and `Renderers.kt` has the extra sound formats and the subtitle timing.
  `Lineup.kt` turns one short text, such as `album/12|/storage/…/song.mp3`, into a queue.
- `app/src/main/java/.../ui/`: the screens (Compose). Videos have an activity of their own, `VideoActivity.kt`, with `VideoScreen.kt` for its gestures and buttons.
- `tools/icons.py`: makes the icon drawables from Phosphor.

## Build

Needs the Android SDK (API 36), an NDK, and Rust with the
`aarch64-linux-android` and `x86_64-linux-android` targets.

    ./gradlew :app:assembleDebug      # also builds the Rust part
    ./gradlew :app:assembleRelease    # small version, as published

## Test

    (cd rust && cargo test)                      # settings, places, playlists, channels
    tools/test-media.sh                          # puts test videos and songs on an emulator
    ./gradlew :app:connectedDebugAndroidTest     # on that emulator: the car, folders, sound formats, subtitles, RTMP
    tools/pretend-tv.sh 90                       # a TV called "Living Room" on the emulator, for trying "Play on"

Open Fireside once and allow music and videos before the last one. It uses its own settings
folder. Gradle removes the app afterwards, so don't run it on a phone whose Fireside you use.

The pretend TV says what it's asked to do. It fetches the file but doesn't play it, and refuses
anything with "refuse" in its name. For RTMP, let FFmpeg be the server and open
`rtmp://10.0.2.2:1935/live/x` on the emulator:

    ffmpeg -re -i video.mp4 -c copy -f flv -listen 1 rtmp://0.0.0.0:1935/live/x

## Rules to keep

- A folder shows the folders in it first, then only its own videos or songs, never everything mixed together. One that only holds another folder is skipped.
- Customize Home is in Settings only, not on Home.
- Only folders and playlists people add to Home become tiles there. The Videos and Music tabs stay as they are.
- Video folders, music folders and playlists are three lists on Home, each with its own columns and rows.
- A hidden folder is left out of every list and the car, but a playlist or another app can still play from it (`Shelf.find`).
- A video playing as sound only opens as a video again from the notification, the lock screen and the mini player.
- Live TV starts empty. People add their own channels, and one switch in Settings takes it out of the app.
- The car gets music only, never videos or channels.
- Entries in a channel list or playlist that point at files on the phone are left out (`media::safe_location` in the shared library).

## Before a release

- Raise `versionCode` and `versionName` in `app/build.gradle.kts`.
- Published versions are signed with the webhookstudios Android key, read from `~/.config/webhookstudios/android-release.properties`
  (or the file `ANDROID_RELEASE_KEY` names). It isn't in the project. Android only installs an update signed with the same key, so
  it has to be kept. Without it, a build is signed for trying out, and can't replace a published one.
- Publish it as `android-v<version>` in the Fireside repository, never as the latest release: that one is the desktop app's, which Grove looks for.
- The app as a whole is GPL-3.0, because of the FFmpeg sound decoders; its text is in `app/src/main/assets/license.txt`. `rust/` and the Kotlin code are GPL-2.0-or-later.
- Every native library must be 16 KB aligned (`zipalign -c -P 16 4 app.apk`), or it won't start on newer phones.
- Going to `targetSdk` 37 needs Android's local network permission, or no TV will be found.
- `LegalPage.kt` has to stay in step with the desktop app's legal pages.
- Android Auto hides apps from outside the Play Store until "Unknown sources" is on. Settings, In the car explains it.

## Not here yet

- Subtitles on a TV: only the picture and sound are sent.
- Sound in Dolby AC-4 or MPEG-H, unless the phone itself can play it.
- Subtitles stored inside a video, opened in the middle of a line that hasn't been read yet, begin with the next one.
- Sharing history and playlists with the desktop app.
- A trip in a real car. The emulator has no real Android Auto, so the car side is tested through the same media browser a car uses.
