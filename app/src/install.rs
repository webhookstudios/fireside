//! Getting libmpv without a terminal. The packages pull it in by themselves; this is for
//! a copy that was run some other way on a Debian-style Linux, where the system can
//! install it after asking for the password in its own window.

use std::path::Path;
use std::process::Command;

/// Fixed full paths: nothing found along someone's `PATH` is ever run as the administrator.
const PKEXEC: &str = "/usr/bin/pkexec";
const APT: &str = "/usr/bin/apt-get";
const PACKAGE: &str = "libmpv2";

/// Whether this computer can install it for the person.
pub fn possible() -> bool {
    cfg!(target_os = "linux") && Path::new(PKEXEC).exists() && Path::new(APT).exists()
}

/// The package's own installer. Blocks until it's done, so call it off the interface
/// thread.
pub fn libmpv() -> Result<(), String> {
    run(PKEXEC, &[APT, "install", "-y", PACKAGE])
}

fn run(program: &str, args: &[&str]) -> Result<(), String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| format!("The installer couldn't be started: {e}"))?;
    if output.status.success() {
        return Ok(());
    }
    // pkexec's own codes for "not allowed".
    if matches!(output.status.code(), Some(126 | 127)) {
        return Err("Nothing was installed: permission wasn't given.".into());
    }
    let errors = String::from_utf8_lossy(&output.stderr);
    let last = errors
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or_default();
    Err(format!("The installation didn't finish. {last}")
        .trim()
        .to_string())
}

/// Starts Fireside again, so it picks up what was just installed.
pub fn restart() -> std::io::Result<()> {
    Command::new(std::env::current_exe()?)
        .args(std::env::args_os().skip(1))
        .spawn()
        .map(drop)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn reports_how_it_went() {
        assert_eq!(run("/bin/sh", &["-c", "exit 0"]), Ok(()));
        assert!(
            run("/bin/sh", &["-c", "exit 126"])
                .unwrap_err()
                .contains("permission")
        );
        let failed = run("/bin/sh", &["-c", "echo 'E: no such package' >&2; exit 100"]).unwrap_err();
        assert!(failed.ends_with("E: no such package"), "{failed}");
        assert!(run("/nonexistent", &[]).is_err());
    }
}
