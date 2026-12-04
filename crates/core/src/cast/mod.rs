//! Playing on a TV or speaker on the local network. Two kinds of receiver are spoken to
//! directly: DLNA / UPnP media renderers (most smart TVs, many speakers) and Chromecast
//! devices.

mod chromecast;
mod dlna;
pub mod server;

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use crate::media;

const LOOK_FOR: Duration = Duration::from_secs(4);

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Dlna {
        /// Where playback and volume commands go.
        control: String,
        volume: Option<String>,
    },
    Chromecast {
        port: u16,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    pub name: String,
    pub host: String,
    pub kind: Kind,
}

impl Device {
    pub fn describe(&self) -> &'static str {
        match self.kind {
            Kind::Dlna { .. } => "TV or speaker (DLNA)",
            Kind::Chromecast { .. } => "Chromecast",
        }
    }
}

/// The DLNA renderer whose description is at `address`, for tests and for a TV that
/// doesn't answer searches.
pub fn dlna_at(address: &str) -> Option<Device> {
    dlna::describe(address)
}

/// Looks around the network for a few seconds. Blocks, so call it off the interface
/// thread.
pub fn discover() -> Vec<Device> {
    let chromecasts = std::thread::spawn(|| chromecast::discover(LOOK_FOR));
    let mut found = dlna::discover(LOOK_FOR);
    found.extend(chromecasts.join().unwrap_or_default());
    found.sort_by_key(|d| d.name.to_lowercase());
    found
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Loading,
    Playing,
    Paused,
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Report {
    pub state: State,
    pub position: f64,
    pub duration: f64,
    /// The receiver says it reached the end.
    pub ended: bool,
}

/// What a receiver is asked to play.
#[derive(Debug, Clone, PartialEq)]
pub struct Media {
    pub url: String,
    pub mime: &'static str,
    pub title: String,
    pub live: bool,
}

trait Remote: Send {
    fn load(&mut self, media: &Media, start: f64) -> Result<(), String>;
    fn play(&mut self) -> Result<(), String>;
    fn pause(&mut self) -> Result<(), String>;
    fn seek(&mut self, seconds: f64) -> Result<(), String>;
    fn volume(&mut self, level: f64) -> Result<(), String>;
    fn status(&mut self) -> Result<Report, String>;
    fn stop(&mut self);
}

fn connect(device: &Device) -> Result<Box<dyn Remote>, String> {
    Ok(match &device.kind {
        Kind::Dlna { control, volume } => Box::new(dlna::Renderer::new(control.clone(), volume.clone())),
        Kind::Chromecast { port } => Box::new(chromecast::connect(&device.host, *port)?),
    })
}

#[derive(Debug, Clone)]
pub enum Command {
    /// A file on this computer or a web stream, from `start` seconds.
    Load {
        location: String,
        title: String,
        start: f64,
        live: bool,
    },
    Play,
    Pause,
    Seek(f64),
    /// 0 to 1.
    Volume(f64),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Status(Report),
    /// Played to the end.
    Finished,
    /// Something went wrong; casting is over.
    Failed(String),
}

/// One cast, running on its own thread. Dropping it stops the receiver and the file
/// server.
pub struct Session {
    pub device: Device,
    commands: Sender<Command>,
    events: Receiver<Event>,
    over: Receiver<()>,
}

impl Session {
    /// `wake` is called whenever there's an event to read.
    pub fn start(device: Device, wake: impl Fn() + Send + 'static) -> Session {
        let (commands, inbox) = channel();
        let (outbox, events) = channel();
        let (ended, over) = channel();
        let target = device.clone();
        std::thread::spawn(move || {
            let report = |event| {
                let sent = outbox.send(event).is_ok();
                wake();
                sent
            };
            if let Err(why) = run(&target, &inbox, &report) {
                report(Event::Failed(why));
            }
            let _ = ended.send(());
        });
        Session {
            device,
            commands,
            events,
            over,
        }
    }

    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    /// Stops the receiver and waits a moment for it to hear, for when the app is closing.
    pub fn finish(self) {
        let Session { commands, over, .. } = self;
        drop(commands);
        let _ = over.recv_timeout(Duration::from_secs(3));
    }

    pub fn event(&self) -> Option<Event> {
        self.events.try_recv().ok()
    }
}

/// Turns a location into something the receiver can fetch.
fn prepare(
    location: &str,
    title: &str,
    live: bool,
    device: &Device,
    files: &mut Option<server::FileServer>,
) -> Result<Media, String> {
    let mime = server::mime_for(location);
    let url = if media::is_stream(location) {
        if !crate::net::is_web(location) {
            return Err("Only web streams (http or https) can be sent to a TV.".into());
        }
        location.to_string()
    } else {
        if files.is_none() {
            *files = Some(server::FileServer::start().map_err(|e| format!("Couldn't share the file: {e}"))?);
        }
        let files = files.as_ref().ok_or("Couldn't share the file.")?;
        files.offer(std::path::Path::new(location), &device.host)?
    };
    Ok(Media {
        url,
        mime,
        title: title.to_string(),
        live,
    })
}

fn run(device: &Device, inbox: &Receiver<Command>, report: &impl Fn(Event) -> bool) -> Result<(), String> {
    let unreachable = |e: String| format!("{} couldn't be reached: {e}", device.name);
    let mut remote = connect(device).map_err(unreachable)?;
    let mut files = None;
    let mut watch = Watch::default();
    let mut misses = 0;
    loop {
        match inbox.recv_timeout(Duration::from_secs(1)) {
            Ok(command) => {
                let result = match command {
                    Command::Load {
                        location,
                        title,
                        start,
                        live,
                    } => {
                        let media = prepare(&location, &title, live, device, &mut files)?;
                        watch = Watch::default();
                        remote.load(&media, start)
                    }
                    Command::Play => remote.play(),
                    Command::Pause => remote.pause(),
                    Command::Seek(to) => remote.seek(to),
                    // Not every receiver lets its volume be set; that's no reason to stop.
                    Command::Volume(level) => {
                        let _ = remote.volume(level);
                        Ok(())
                    }
                };
                result.map_err(unreachable)?;
            }
            Err(RecvTimeoutError::Timeout) => {}
            // The app let go of the session.
            Err(RecvTimeoutError::Disconnected) => {
                remote.stop();
                return Ok(());
            }
        }
        match remote.status() {
            Ok(now) => {
                misses = 0;
                let (shown, finished) = watch.see(now);
                if let Some(shown) = shown
                    && !report(Event::Status(shown))
                {
                    remote.stop();
                    return Ok(());
                }
                if finished {
                    report(Event::Finished);
                }
            }
            Err(e) => {
                misses += 1;
                if misses > 8 {
                    return Err(unreachable(e));
                }
            }
        }
    }
}

/// Makes sense of a receiver's reports: when something has really started, and when it
/// has really finished.
#[derive(Default)]
struct Watch {
    played: bool,
    position: f64,
    duration: f64,
}

impl Watch {
    /// Returns what to show, if anything, and whether the item just finished.
    fn see(&mut self, now: Report) -> (Option<Report>, bool) {
        match now.state {
            State::Playing => self.played = true,
            State::Stopped if !self.played => return (None, false),
            _ => {}
        }
        let near_end = |at: f64, of: f64| of > 0.0 && at >= of - 3.0;
        let finished = now.state == State::Stopped
            && self.played
            && (now.ended || near_end(self.position, self.duration) || near_end(now.position, now.duration));
        if finished {
            self.played = false;
        }
        if now.position > 0.0 {
            self.position = now.position;
        }
        if now.duration > 0.0 {
            self.duration = now.duration;
        }
        let shown = Report {
            position: self.position,
            duration: self.duration,
            ..now
        };
        (Some(shown), finished)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(state: State, position: f64, ended: bool) -> Report {
        Report {
            state,
            position,
            duration: 100.0,
            ended,
        }
    }

    #[test]
    fn finishing_is_told_apart_from_stopping() {
        let mut watch = Watch::default();
        assert_eq!(
            watch.see(at(State::Stopped, 0.0, false)),
            (None, false),
            "still starting"
        );
        assert!(!watch.see(at(State::Playing, 10.0, false)).1);
        assert!(!watch.see(at(State::Stopped, 0.0, false)).1, "stopped partway");
        watch.see(at(State::Playing, 99.0, false));
        // Many TVs report zero once they've stopped at the end.
        let (shown, finished) = watch.see(at(State::Stopped, 0.0, false));
        assert!(finished);
        assert_eq!(shown.unwrap().position, 99.0);
        assert!(!watch.see(at(State::Stopped, 0.0, false)).1, "only once");
    }

    #[test]
    fn only_web_streams_and_files_are_sent() {
        let device = Device {
            name: "TV".into(),
            host: "127.0.0.1".into(),
            kind: Kind::Chromecast { port: 1 },
        };
        let mut files = None;
        assert!(prepare("rtsp://x.test/a", "a", true, &device, &mut files).is_err());
        let media = prepare("https://x.test/live.m3u8", "News", true, &device, &mut files).unwrap();
        assert_eq!(media.mime, "application/x-mpegURL");
        assert!(files.is_none(), "a stream needs no file server");
    }
}
