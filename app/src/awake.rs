//! Keeping the screen awake while a video plays, in each system's own way.

#[derive(Default)]
pub struct Awake {
    held: Option<Guard>,
    /// The system said no; don't keep asking until playback stops.
    refused: bool,
}

impl Awake {
    pub fn set(&mut self, on: bool) {
        if !on {
            self.held = None;
            self.refused = false;
        } else if self.held.is_none() && !self.refused {
            self.held = Guard::take();
            self.refused = self.held.is_none();
        }
    }
}

#[cfg(target_os = "linux")]
mod system {
    use zbus::blocking::Connection;

    const REASON: &str = "Playing a video";

    /// Held until dropped; the system also lets go if the connection closes.
    pub struct Guard {
        connection: Connection,
        cookie: u32,
        session_manager: bool,
    }

    impl Guard {
        pub fn take() -> Option<Guard> {
            let connection = Connection::session().ok()?;
            let ask = |reply: zbus::Result<zbus::Message>| reply.ok()?.body().deserialize::<u32>().ok();
            if let Some(cookie) = ask(connection.call_method(
                Some("org.freedesktop.ScreenSaver"),
                "/org/freedesktop/ScreenSaver",
                Some("org.freedesktop.ScreenSaver"),
                "Inhibit",
                &("Fireside", REASON),
            )) {
                return Some(Guard {
                    connection,
                    cookie,
                    session_manager: false,
                });
            }
            // 8 asks that the session not be treated as idle.
            let cookie = ask(connection.call_method(
                Some("org.gnome.SessionManager"),
                "/org/gnome/SessionManager",
                Some("org.gnome.SessionManager"),
                "Inhibit",
                &("io.github.webhookstudios.Fireside", 0_u32, REASON, 8_u32),
            ))?;
            Some(Guard {
                connection,
                cookie,
                session_manager: true,
            })
        }
    }

    impl Drop for Guard {
        fn drop(&mut self) {
            let (service, path, method) = if self.session_manager {
                (
                    "org.gnome.SessionManager",
                    "/org/gnome/SessionManager",
                    "Uninhibit",
                )
            } else {
                (
                    "org.freedesktop.ScreenSaver",
                    "/org/freedesktop/ScreenSaver",
                    "UnInhibit",
                )
            };
            let _ = self
                .connection
                .call_method(Some(service), path, Some(service), method, &self.cookie);
        }
    }
}

#[cfg(target_os = "windows")]
mod system {
    use windows_sys::Win32::System::Power::{
        ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState,
    };

    /// Tied to the thread that took it, which is the interface's.
    pub struct Guard;

    impl Guard {
        pub fn take() -> Option<Guard> {
            // SAFETY: takes flags only.
            let previous =
                unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED) };
            (previous != 0).then_some(Guard)
        }
    }

    impl Drop for Guard {
        fn drop(&mut self) {
            // SAFETY: takes flags only.
            unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
        }
    }
}

#[cfg(target_os = "macos")]
mod system {
    use std::process::{Child, Command};

    /// macOS's own tool for this, which also leaves if Fireside does.
    pub struct Guard(Child);

    impl Guard {
        pub fn take() -> Option<Guard> {
            Command::new("/usr/bin/caffeinate")
                .args(["-d", "-i", "-w", &std::process::id().to_string()])
                .spawn()
                .ok()
                .map(Guard)
        }
    }

    impl Drop for Guard {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
mod system {
    pub struct Guard;

    impl Guard {
        pub fn take() -> Option<Guard> {
            None
        }
    }
}

use system::Guard;
