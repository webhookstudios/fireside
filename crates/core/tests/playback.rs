//! Plays real files through libmpv with no picture or sound output.
//!
//! Set `FIRESIDE_TEST_MEDIA` to a folder holding `Sample Clip.webm` (about a minute),
//! a matching `Sample Clip.srt` and two songs, then run `cargo test -- --ignored`.

use std::time::{Duration, Instant};

use fireside_core::history::History;
use fireside_core::player::{Output, Player, Status};
use fireside_core::settings::Settings;

fn until(player: &mut Player, what: &str, done: impl Fn(&Status) -> bool) {
    let start = Instant::now();
    loop {
        player.wait(0.05);
        if done(&player.status) {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(15),
            "timed out waiting for {what}: {:#?}",
            player.status
        );
    }
}

#[test]
#[ignore = "needs libmpv and sample media"]
fn plays_seeks_resumes_and_queues() {
    let folder = std::env::var("FIRESIDE_TEST_MEDIA").expect("set FIRESIDE_TEST_MEDIA");
    let clip = format!("{folder}/Sample Clip.webm");
    let settings = Settings::default();
    let mut player = Player::new(Output::Silent, &settings, History::default()).unwrap();

    assert_eq!(player.open(std::slice::from_ref(&clip), 0), 1);
    until(&mut player, "the clip to load", |s| {
        s.loaded() && s.duration > 50.0 && s.tracks.len() >= 3
    });
    assert_eq!(player.status.title, "Sample Clip");
    assert!(player.status.has_video());
    assert_eq!(
        player.status.tracks_of("sub").count(),
        1,
        "the .srt beside the clip is found"
    );

    player.set_paused(true);
    until(&mut player, "pause", |s| s.paused);
    player.seek(30.0);
    until(&mut player, "the seek", |s| (s.position - 30.0).abs() < 1.0);

    player.set_equalizer(true, &[3.0; 10]);
    player.set_speed(1.5);
    player.set_subtitle_delay(0.3);
    player.select_track("sub", None);
    until(&mut player, "the changes", |s| {
        s.speed == 1.5 && s.tracks_of("sub").all(|t| !t.selected)
    });
    assert_eq!(player.status.error, None);

    // Stopping partway leaves a bookmark, and opening again goes back to it.
    player.stop();
    until(&mut player, "stop", |s| !s.loaded() && s.queue.is_empty());
    let spot = player.history.position(&clip).expect("a resume point");
    assert!((spot - 30.0).abs() < 2.0, "{spot}");
    player.open(std::slice::from_ref(&clip), 0);
    until(&mut player, "resume", |s| s.loaded() && s.position > 28.0);

    // A folder becomes a queue, and next / previous walk it.
    assert_eq!(player.open(std::slice::from_ref(&folder), 0), 3);
    until(&mut player, "the queue", |s| {
        s.queue.len() == 3 && s.queue_index() == Some(0) && s.loaded()
    });
    player.next();
    until(&mut player, "the second item", |s| {
        s.queue_index() == Some(1) && s.title.starts_with("Song")
    });
    assert!(!player.status.has_video());
    player.remove(2);
    until(&mut player, "removal", |s| s.queue.len() == 2);

    // Playing through to the end clears the bookmark.
    player.open(std::slice::from_ref(&clip), 0);
    until(&mut player, "the clip again", |s| s.loaded() && s.duration > 50.0);
    player.seek(player.status.duration - 1.0);
    player.set_speed(2.0);
    player.set_paused(false);
    until(&mut player, "the end", |s| {
        s.paused && s.position > s.duration - 0.5
    });
    player.wait(0.2);
    assert_eq!(player.history.position(&clip), None);
    assert!(player.history.recent.iter().any(|r| r.location == clip));
}

#[test]
#[ignore = "needs libmpv"]
fn a_broken_file_reports_a_problem() {
    let mut player = Player::new(Output::Silent, &Settings::default(), History::default()).unwrap();
    player.open(&["/nonexistent/nothing.mp4".to_string()], 0);
    until(&mut player, "the error", |s| s.error.is_some());
}

#[test]
#[ignore = "needs libmpv and sample media"]
fn makes_a_thumbnail_from_a_video() {
    let folder = std::env::var("FIRESIDE_TEST_MEDIA").expect("set FIRESIDE_TEST_MEDIA");
    let clip = std::path::PathBuf::from(format!("{folder}/Sample Clip.webm"));
    let cache = std::env::temp_dir().join(format!("fireside-thumb-{}", std::process::id()));
    let kept = fireside_core::art::picture(&clip, &cache).expect("a frame from the clip");
    let (width, height, rgba) = fireside_core::art::pixels(&kept).unwrap();
    assert_eq!((width, height), (384, 216));
    // The sample is color bars, so the frame is far from blank.
    let reds: std::collections::HashSet<u8> = rgba.chunks(4).map(|p| p[0] / 32).collect();
    assert!(reds.len() > 2, "{reds:?}");
    // Only the picture is left behind: the working folder is cleared.
    assert_eq!(std::fs::read_dir(&cache).unwrap().count(), 1);

    // A video that can't be read has none, and isn't tried again.
    let broken = cache.join("broken.mp4");
    std::fs::write(&broken, b"not a video").unwrap();
    assert_eq!(fireside_core::art::picture(&broken, &cache), None);
    assert!(
        std::fs::read_dir(&cache)
            .unwrap()
            .flatten()
            .any(|e| e.path().extension().is_some_and(|x| x == "none"))
    );
    std::fs::remove_dir_all(&cache).unwrap();
}

#[test]
#[ignore = "needs libmpv and sample media"]
fn flips_channels_and_stays_put_when_one_is_dead() {
    let mut player = Player::new(Output::Silent, &Settings::default(), History::default()).unwrap();
    // Nothing listens on these local ports, so the first two fail at once.
    let lineup: Vec<String> = [
        "http://127.0.0.1:9/a",
        "http://127.0.0.1:9/b",
        "http://127.0.0.1:9/c",
    ]
    .map(String::from)
    .into();
    player.set_names([(lineup[0].clone(), "Camp TV".to_string())].into());
    player.tune(lineup.clone(), 0);
    assert!(player.is_tuned() && player.has_next());
    until(&mut player, "the dead channel", |s| s.failed);
    assert!(player.status.error.as_deref().unwrap().contains("Camp TV"));
    // It hasn't moved on by itself.
    player.wait(0.5);
    assert_eq!(player.status.queue.len(), 1);
    assert_eq!(player.status.queue[0].location, lineup[0]);
    // Play tries the same channel again.
    player.toggle_pause();
    assert!(!player.status.failed);
    until(&mut player, "the retry to fail too", |s| s.failed);
    assert_eq!(player.status.queue[0].location, lineup[0]);
    // Next and previous flip, wrapping around.
    player.next();
    assert_eq!(player.status.queue[0].location, lineup[1]);
    player.previous();
    player.previous();
    assert_eq!(player.status.queue[0].location, lineup[2]);
    player.stop();
    assert!(!player.is_tuned());
    assert!(player.history.resume.is_empty());
}

#[test]
#[ignore = "needs libmpv"]
fn the_installed_check_passes() {
    let report = fireside_core::check::playback().expect("playback");
    assert!(report.contains("mpv"), "{report}");
}

#[test]
#[ignore = "needs libmpv"]
fn viewing_choices_reach_mpv() {
    let settings = Settings {
        fit: "cover".into(),
        brightness: 0.2,
        contrast: 1.5,
        sub_font: "Public Sans Bold".into(),
        sub_size: 30.0,
        sub_auto: false,
        ..Settings::default()
    };
    let player = Player::new(Output::Silent, &settings, History::default()).unwrap();
    let get = |name: &str| player.mpv().get(name).unwrap_or_default();
    assert_eq!(player.status.error, None);
    let number = |name: &str| get(name).parse::<f64>().unwrap_or(f64::NAN);
    assert_eq!((number("brightness"), number("contrast")), (20.0, 50.0));
    assert!(get("panscan").starts_with('1'));
    assert_eq!(
        (get("sub-font"), get("sub-bold"), get("sub-auto")),
        ("Public Sans".into(), "yes".into(), "no".into())
    );
    assert!(get("sub-font-size").starts_with("48"));
}
