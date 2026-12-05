//! Fireside: a media player for Linux, macOS and Windows.

// No console window beside the app on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod awake;
mod install;
#[cfg(target_os = "macos")]
mod mac_open;
mod media_keys;
mod selftest;
mod thumbs;
mod transport;
mod ui;
mod video;

use eframe::egui;
use fireside_core::check;
use fireside_core::instance::{self, Start};
use fireside_core::paths::Paths;

const APP_ID: &str = "io.github.webhookstudios.Fireside";

const HELP: &str = "Fireside — a media player

Usage: fireside [FILES, FOLDERS, PLAYLISTS OR ADDRESSES...]

  --help         show this help
  --version      show the version
  --new-window   open another window instead of using the one already open
  --self-check [FILE]
                 check that playback works, and write the result to FILE

Environment:
  FIRESIDE_PROFILE_DIR   keep settings, history and playlists in this folder
  FIRESIDE_LIBMPV        use this libmpv library file";

fn main() -> eframe::Result {
    let mut inputs = Vec::new();
    let mut options = true;
    let mut new_window = false;
    for arg in std::env::args_os().skip(1) {
        let arg = arg.to_string_lossy().into_owned();
        match arg.as_str() {
            "--help" | "-h" if options => {
                println!("{HELP}");
                return Ok(());
            }
            "--version" | "-V" if options => {
                println!("Fireside {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "--new-window" if options => new_window = true,
            "--self-check" if options => std::process::exit(self_check()),
            "--" if options => options = false,
            // macOS adds this when an app is opened from Finder.
            a if options && a.starts_with("-psn_") => {}
            _ => inputs.push(absolute(arg)),
        }
    }
    let mut instance = None;
    if !new_window && std::env::var_os("FIRESIDE_SELFTEST").is_none() {
        match instance::claim(&Paths::find().instance, &inputs) {
            Start::HandedOver => {
                println!("Opened in the Fireside window that was already running.");
                return Ok(());
            }
            Start::First(listener) => instance = listener,
        }
    }
    #[allow(unused_mut)]
    let mut viewport = egui::ViewportBuilder::default();
    // Linux takes the window's icon from the desktop file.
    #[cfg(not(target_os = "linux"))]
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../../data/icon-256.png")) {
        viewport = viewport.with_icon(icon);
    }
    let native = eframe::NativeOptions {
        viewport: viewport
            .with_title("Fireside")
            .with_app_id(APP_ID)
            .with_inner_size([1100.0, 680.0])
            .with_min_inner_size(app::SMALLEST),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    run(
        native,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, inputs, instance)))),
    )
}

#[cfg(not(target_os = "macos"))]
fn run(options: eframe::NativeOptions, app: eframe::AppCreator<'_>) -> eframe::Result {
    eframe::run_native("Fireside", options, app)
}

/// On a Mac the event loop is made here, so that files opened from the Finder can be
/// listened for before it starts.
#[cfg(target_os = "macos")]
fn run(options: eframe::NativeOptions, app: eframe::AppCreator<'_>) -> eframe::Result {
    let event_loop = winit::event_loop::EventLoop::<eframe::UserEvent>::with_user_event().build()?;
    if !mac_open::install() {
        eprintln!("fireside: opening files from the Finder isn't available");
    }
    let mut window = eframe::create_native("Fireside", options, app, &event_loop);
    event_loop.run_app(&mut window)?;
    Ok(())
}

/// Plays a short silent sound without a window, to prove an installed copy is whole.
fn self_check() -> i32 {
    let (code, report) = match check::playback() {
        Ok(report) => (0, report),
        Err(why) => (1, format!("playback doesn't work: {why}")),
    };
    println!("Fireside {}: {report}", env!("CARGO_PKG_VERSION"));
    if let Some(file) = std::env::args_os().nth(2) {
        let _ = std::fs::write(file, report + "\n");
    }
    code
}

/// Relative paths are taken from where the command was run.
fn absolute(input: String) -> String {
    if fireside_core::media::scheme(&input).is_none()
        && std::path::Path::new(&input).exists()
        && let Ok(path) = std::path::absolute(&input)
    {
        return path.to_string_lossy().into_owned();
    }
    input
}
