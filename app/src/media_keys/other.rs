//! The media controls of Windows and macOS, through the souvlaki library.

use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
    SeekDirection,
};

use super::{MediaCommand, NowPlaying, Playback};

/// A step for "seek forward" requests that name no amount.
const STEP: f64 = 10.0;

pub struct MediaKeys {
    controls: MediaControls,
    commands: Receiver<MediaCommand>,
    last: NowPlaying,
}

#[cfg(target_os = "windows")]
fn window(frame: &eframe::Frame) -> Option<*mut std::ffi::c_void> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match frame.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as *mut std::ffi::c_void),
        _ => None,
    }
}

impl MediaKeys {
    pub fn new(frame: &eframe::Frame, wake: impl Fn() + Send + Sync + 'static) -> Option<MediaKeys> {
        #[cfg(target_os = "windows")]
        let hwnd = Some(window(frame)?);
        #[cfg(not(target_os = "windows"))]
        let hwnd = {
            let _ = frame;
            None
        };
        let config = PlatformConfig {
            display_name: "Fireside",
            dbus_name: "fireside",
            hwnd,
        };
        let mut controls = MediaControls::new(config).ok()?;
        let (sender, commands) = channel();
        controls
            .attach(move |event| {
                let seek = |direction, amount: f64| match direction {
                    SeekDirection::Forward => MediaCommand::SeekBy(amount),
                    SeekDirection::Backward => MediaCommand::SeekBy(-amount),
                };
                let command = match event {
                    MediaControlEvent::Play => MediaCommand::Play,
                    MediaControlEvent::Pause => MediaCommand::Pause,
                    MediaControlEvent::Toggle => MediaCommand::Toggle,
                    MediaControlEvent::Next => MediaCommand::Next,
                    MediaControlEvent::Previous => MediaCommand::Previous,
                    MediaControlEvent::Stop => MediaCommand::Stop,
                    MediaControlEvent::Seek(direction) => seek(direction, STEP),
                    MediaControlEvent::SeekBy(direction, by) => seek(direction, by.as_secs_f64()),
                    MediaControlEvent::SetPosition(MediaPosition(to)) => {
                        MediaCommand::SeekTo(to.as_secs_f64())
                    }
                    MediaControlEvent::Raise => MediaCommand::Raise,
                    MediaControlEvent::Quit => MediaCommand::Quit,
                    _ => return,
                };
                if sender.send(command).is_ok() {
                    wake();
                }
            })
            .ok()?;
        Some(MediaKeys {
            controls,
            commands,
            last: NowPlaying::default(),
        })
    }

    pub fn update(&mut self, now: &NowPlaying) {
        let old = &self.last;
        if (&old.title, &old.artist, &old.album, &old.art) != (&now.title, &now.artist, &now.album, &now.art)
            || old.duration != now.duration
        {
            let some = |text: &'_ str| !text.is_empty();
            let _ = self.controls.set_metadata(MediaMetadata {
                title: Some(now.title.as_str()).filter(|t| some(t)),
                artist: Some(now.artist.as_str()).filter(|t| some(t)),
                album: Some(now.album.as_str()).filter(|t| some(t)),
                cover_url: now.art.as_deref(),
                duration: (now.duration > 0.0).then(|| Duration::from_secs_f64(now.duration)),
            });
        }
        // The system counts along by itself; only jumps and changes need saying.
        let jumped = (now.position - old.position).abs() > 2.0;
        if old.playback != now.playback || jumped {
            let progress = Some(MediaPosition(Duration::from_secs_f64(now.position.max(0.0))));
            let _ = self.controls.set_playback(match now.playback {
                Playback::Playing => MediaPlayback::Playing { progress },
                Playback::Paused => MediaPlayback::Paused { progress },
                Playback::Stopped => MediaPlayback::Stopped,
            });
        }
        let position = if old.playback == now.playback && !jumped {
            old.position.max(now.position)
        } else {
            now.position
        };
        self.last = NowPlaying {
            position,
            ..now.clone()
        };
    }

    pub fn command(&mut self) -> Option<MediaCommand> {
        self.commands.try_recv().ok()
    }
}
