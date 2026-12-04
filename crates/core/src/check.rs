//! A quick check that playback works where Fireside has been installed: loads libmpv
//! and plays a short silent sound, without a window or speakers.

use std::time::{Duration, Instant};

use crate::history::History;
use crate::player::{Output, Player};
use crate::settings::Settings;

/// A second of silence as a WAV file.
pub(crate) fn silence() -> Vec<u8> {
    let samples = 8000_u32;
    let mut out = b"RIFF".to_vec();
    out.extend((36 + samples * 2).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16_u32.to_le_bytes());
    for v in [1_u16, 1] {
        out.extend(v.to_le_bytes());
    }
    out.extend(8000_u32.to_le_bytes());
    out.extend(16000_u32.to_le_bytes());
    for v in [2_u16, 16] {
        out.extend(v.to_le_bytes());
    }
    out.extend(b"data");
    out.extend((samples * 2).to_le_bytes());
    out.resize(out.len() + samples as usize * 2, 0);
    out
}

/// Returns a line saying what worked, or what didn't.
pub fn playback() -> Result<String, String> {
    let mut player =
        Player::new(Output::Silent, &Settings::default(), History::default()).map_err(|e| e.to_string())?;
    let path = std::env::temp_dir().join(format!("fireside-check-{}.wav", std::process::id()));
    std::fs::write(&path, silence()).map_err(|e| e.to_string())?;
    player.open(&[path.to_string_lossy().into_owned()], 0);
    let began = Instant::now();
    let result = loop {
        player.wait(0.1);
        if player.status.loaded() && player.status.duration > 0.5 {
            let version = player.mpv().get("mpv-version").unwrap_or_default();
            break Ok(format!("playback works with {version}"));
        }
        if let Some(error) = &player.status.error {
            break Err(error.clone());
        }
        if began.elapsed() > Duration::from_secs(20) {
            break Err("the test sound never started".to_string());
        }
    };
    let _ = std::fs::remove_file(path);
    result
}
