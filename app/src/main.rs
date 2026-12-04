//! Fireside: a media player for Linux, macOS and Windows.

// No console window beside the app on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod install;
mod media_keys;
mod selftest;
mod thumbs;
mod transport;
mod ui;
mod video;

use eframe::egui;

const APP_ID: &str = "io.github.webhookstudios.Fireside";

const HELP: &str = "Fireside — a media player

Usage: fireside [FILES, FOLDERS, PLAYLISTS OR ADDRESSES...]

  --help       show this help
  --version    show the version

Environment:
  FIRESIDE_PROFILE_DIR   keep settings, history and playlists in this folder
  FIRESIDE_LIBMPV        use this libmpv library file";

fn main() -> eframe::Result {
    let mut inputs = Vec::new();
    let mut options = true;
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
            "--" if options => options = false,
            // macOS adds this when an app is opened from Finder.
            a if options && a.starts_with("-psn_") => {}
            _ => inputs.push(absolute(arg)),
        }
    }
    let native = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Fireside")
            .with_app_id(APP_ID)
            .with_inner_size([1100.0, 680.0])
            .with_min_inner_size(app::SMALLEST),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "Fireside",
        native,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, inputs)))),
    )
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
