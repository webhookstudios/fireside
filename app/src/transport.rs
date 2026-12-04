//! Playing, pausing and moving about, whether that happens on this computer or on a TV.

use std::time::{Duration, Instant};

use fireside_core::cast::{self, Command, Device, Event, Report, Session, State};
use fireside_core::media;

use crate::app::{App, Message};

/// A cast in progress. This computer keeps the queue, paused and silent, and the TV
/// follows it.
pub struct Casting {
    pub session: Session,
    /// What the TV was last told to play.
    sent: String,
    pub report: Report,
}

const WAITING: Report = Report {
    state: State::Loading,
    position: 0.0,
    duration: 0.0,
    ended: false,
};

/// What the controls show.
pub struct Now {
    pub paused: bool,
    pub position: f64,
    pub duration: f64,
}

impl App {
    pub fn now(&self) -> Now {
        let Some(player) = &self.player else {
            return Now {
                paused: true,
                position: 0.0,
                duration: 0.0,
            };
        };
        let status = &player.status;
        match &self.cast {
            Some(cast) => Now {
                paused: cast.report.state == State::Paused,
                position: cast.report.position,
                duration: Some(cast.report.duration)
                    .filter(|d| *d > 0.0)
                    .unwrap_or(status.duration),
            },
            // A channel that failed offers play, which tries it again.
            None => Now {
                paused: status.paused || (player.is_tuned() && status.failed),
                position: status.position,
                duration: status.duration,
            },
        }
    }

    /// Volume and mute as the controls show them.
    pub fn level(&self) -> (f64, bool) {
        match &self.player {
            Some(player) if self.cast.is_none() => (player.status.volume, player.status.muted),
            _ => (self.settings.volume, self.settings.muted),
        }
    }

    pub fn toggle_play(&mut self) {
        if let Some(cast) = &mut self.cast {
            let pause = cast.report.state != State::Paused;
            cast.report.state = if pause { State::Paused } else { State::Playing };
            cast.session
                .send(if pause { Command::Pause } else { Command::Play });
        } else if let Some(player) = &mut self.player {
            player.toggle_pause();
        }
        self.last_pointer = Instant::now();
    }

    pub fn set_playing(&mut self, on: bool) {
        if self.now().paused == on {
            self.toggle_play();
        }
    }

    pub fn seek_to(&mut self, seconds: f64) {
        if let Some(cast) = &mut self.cast {
            cast.report.position = seconds.max(0.0);
            cast.session.send(Command::Seek(seconds.max(0.0)));
        } else if let Some(player) = &mut self.player {
            player.seek(seconds);
        }
    }

    pub fn skip(&mut self, seconds: f64) {
        if self.cast.is_some() {
            self.seek_to(self.now().position + seconds);
        } else if let Some(player) = &mut self.player {
            player.skip(seconds);
        }
        self.last_pointer = Instant::now();
    }

    pub fn next_item(&mut self) {
        if let Some(player) = &mut self.player {
            player.next();
        }
    }

    pub fn previous_item(&mut self) {
        let casting_partway = self.cast.as_ref().map(|c| c.report.position > 4.0);
        match casting_partway {
            // Back to the start first, as when playing here.
            Some(true) => self.seek_to(0.0),
            other => {
                if let Some(player) = &mut self.player {
                    if other.is_some() {
                        player.status.position = 0.0;
                    }
                    player.previous();
                }
            }
        }
    }

    /// Stops playing and empties the queue.
    pub fn stop_all(&mut self) {
        self.stop_cast(false);
        if let Some(player) = &mut self.player {
            player.stop();
        }
    }

    /// Looks for TVs and speakers, in the background.
    pub fn find_devices(&mut self) {
        self.looked_for_devices = true;
        if self.looking_for_devices {
            return;
        }
        self.looking_for_devices = true;
        let (sender, ctx) = (self.sender.clone(), self.repaint.clone());
        std::thread::spawn(move || {
            let _ = sender.send(Message::Devices(cast::discover()));
            ctx.request_repaint();
        });
    }

    pub fn start_cast(&mut self, device: Device) {
        if !self.player.as_ref().is_some_and(|p| p.status.loaded()) {
            self.notify("Play something first, then send it to a TV.");
            return;
        }
        self.stop_cast(false);
        let ctx = self.repaint.clone();
        let session = Session::start(device, move || ctx.request_repaint());
        session.send(Command::Volume(if self.settings.muted {
            0.0
        } else {
            self.settings.volume
        }));
        if let Some(player) = &mut self.player {
            player.set_paused(true);
            player.set_muted(true);
        }
        self.cast = Some(Casting {
            session,
            sent: String::new(),
            report: WAITING,
        });
        self.run_cast();
    }

    /// Ends a cast. With `resume_here`, playing carries on here from where the TV was.
    pub fn stop_cast(&mut self, resume_here: bool) {
        let Some(cast) = self.cast.take() else { return };
        if let Some(player) = &mut self.player {
            player.set_muted(self.settings.muted);
            if player.status.loaded() && player.status.location == cast.sent {
                if cast.report.position > 1.0 && player.status.duration > 0.0 {
                    player.seek(cast.report.position);
                }
                if resume_here {
                    player.set_paused(false);
                }
            }
        }
    }

    /// Call every frame: hears from the TV and keeps it playing what's up in the queue.
    pub fn run_cast(&mut self) {
        let Some(cast) = &mut self.cast else { return };
        let mut finished = false;
        let mut failed = None;
        while let Some(event) = cast.session.event() {
            match event {
                Event::Status(report) => cast.report = report,
                Event::Finished => finished = true,
                Event::Failed(why) => failed = Some(why),
            }
        }
        if let Some(why) = failed {
            self.notify(why);
            self.stop_cast(false);
            return;
        }
        let Some(player) = &mut self.player else {
            return;
        };
        if finished && self.settings.autoplay_next && player.has_next() {
            player.next();
        }
        let status = &player.status;
        if !status.loaded() && status.queue.is_empty() {
            self.stop_cast(false);
            return;
        }
        if status.loaded() && status.location != cast.sent {
            let live = player.is_tuned() || (media::is_stream(&status.location) && status.duration <= 0.0);
            cast.sent = status.location.clone();
            cast.report = WAITING;
            cast.session.send(Command::Load {
                location: status.location.clone(),
                title: status.heading(),
                start: status.position,
                live,
            });
        }
        if status.loaded() && !status.paused {
            player.set_paused(true);
        }
        // Keep the position moving on screen.
        self.repaint.request_repaint_after(Duration::from_secs(1));
    }
}
