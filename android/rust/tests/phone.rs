//! A first evening with Fireside, through the same door Kotlin uses.

use fireside_mobile::call;
use serde_json::{Value, json};

fn answer(method: &str, args: Value) -> Value {
    serde_json::from_str(&call(method, &args.to_string())).unwrap()
}
fn ok(method: &str, args: Value) -> Value {
    let a = answer(method, args);
    assert!(a.get("err").is_none(), "{method}: {a}");
    a["ok"].clone()
}
fn err(method: &str, args: Value) -> String {
    answer(method, args)["err"].as_str().unwrap_or_default().to_string()
}

const LIST: &str = "#EXTM3U\n\
    #EXTINF:-1 group-title=\"News\",One\nhttps://x.test/one.m3u8\n\
    #EXTINF:-1 group-title=\"News\",Two\nhttps://x.test/two.m3u8\n\
    #EXTINF:-1 group-title=\"Kids\",Three\nhttps://x.test/three.m3u8\n\
    #EXTINF:-1,Sneaky\nfile:///data/data/secret\n";

#[test]
fn an_evening_with_fireside() {
    let dir = std::env::temp_dir().join(format!("fireside-mobile-{}", std::process::id()));
    ok("start", json!({ "data": dir }));

    // Settings: desktop ones and phone ones live in one file, and stay in range.
    assert_eq!(ok("settings", json!({}))["leaving"], "window");
    let set = ok("set", json!({ "leaving": "sound", "skip_seconds": 900, "theme": "midnight" }));
    assert_eq!((&set["leaving"], &set["skip_seconds"], &set["theme"]), (&json!("sound"), &json!(120.0), &json!("midnight")));
    assert!(!err("set", json!({ "resume": "maybe" })).is_empty());
    assert_eq!(ok("choose_preset", json!({ "id": "bass" }))["eq_on"], true);
    assert_eq!(ok("presets", json!({}))["frequencies"].as_array().unwrap().len(), 10);
    assert!(ok("themes", json!({}))["themes"]["sedge"].is_object());

    // Folders: starred, hidden and added, each once and in order.
    assert_eq!((&set["new_videos"], &set["starred"]), (&json!(true), &json!([])));
    let shows = "/storage/emulated/0/Movies/Shows";
    ok("folder", json!({ "list": "starred", "folder": shows, "on": true }));
    ok("folder", json!({ "list": "starred", "folder": "/storage/emulated/0/DCIM/Camera", "on": true }));
    assert_eq!(ok("folder", json!({ "list": "starred", "folder": format!("{shows}/"), "on": true }))["starred"], json!([shows, "/storage/emulated/0/DCIM/Camera"]));
    assert_eq!(ok("folder", json!({ "list": "starred", "folder": shows, "on": false }))["starred"], json!(["/storage/emulated/0/DCIM/Camera"]));
    let set = ok("folder", json!({ "list": "hidden_music", "folder": shows, "on": true }));
    assert_eq!((&set["hidden_music"], &set["hidden_videos"]), (&json!([shows]), &json!([])));
    assert!(!err("folder", json!({ "list": "theme", "folder": "x", "on": true })).is_empty());
    assert_eq!(ok("set", json!({ "new_videos": false }))["hidden_music"], json!([shows]));
    // Home: every row is there until it's turned off, and each list of tiles has a size that fits.
    assert_eq!((&set["home_channels"], &set["home_grids"]), (&json!(true), &json!({})));
    let set = ok("set", json!({ "home_channels": false }));
    assert_eq!((&set["home_channels"], &set["home_going"]), (&json!(false), &json!(true)));
    ok("grid", json!({ "list": "home_playlists", "columns": 3, "rows": 1 }));
    assert_eq!(ok("grid", json!({ "list": "starred", "columns": 9, "rows": 0 }))["home_grids"], json!({ "home_playlists": [3, 1], "starred": [5, 1] }));
    assert!(!err("grid", json!({ "list": "theme", "columns": 1, "rows": 1 })).is_empty());

    ok("cover", json!({ "folder": shows, "cover": "file:a.jpg" }));
    let set = ok("cover", json!({ "folder": format!("{shows}/"), "cover": "item:/x/One.mp4" }));
    assert_eq!((&set["folder_covers"], &set["home_folders"]), (&json!({ shows: "item:/x/One.mp4" }), &json!("folders")));
    assert_eq!(ok("cover", json!({ "folder": shows, "cover": "" }))["folder_covers"], json!({}));

    // Resume points.
    let film = "/storage/emulated/0/Movies/Camp Night.mkv";
    ok("place", json!({ "loc": film, "pos": 100.0, "dur": 600.0 }));
    assert_eq!(ok("position", json!({ "loc": film })), 100.0);
    ok("place", json!({ "loc": film, "pos": 595.0, "dur": 600.0 }));
    assert_eq!(ok("position", json!({ "loc": film })), 0.0, "finished, so it starts over");
    ok("started", json!({ "loc": film, "title": "Camp Night" }));
    assert_eq!(ok("history", json!({}))["recent"][0]["title"], "Camp Night");
    ok("clear_history", json!({}));
    assert!(ok("history", json!({}))["recent"].as_array().unwrap().is_empty());

    // Playlists.
    assert_eq!(ok("playlist_add", json!({ "name": "Road trip", "items": ["/m/a.mp3", "/m/b.mp3"] })), 2);
    assert_eq!(ok("playlist_add", json!({ "name": "Road trip", "items": ["/m/c.mp3"] })), 3);
    ok("folder", json!({ "list": "home_playlists", "folder": "Road trip", "on": true }));
    ok("cover", json!({ "folder": "playlist:Road trip", "cover": "item:/m/a.mp3" }));
    let set = ok("playlist_rename", json!({ "name": "Road trip", "to": "Long drive" }));
    assert_eq!((&set["home_playlists"], &set["folder_covers"]), (&json!(["Long drive"]), &json!({ "playlist:Long drive": "item:/m/a.mp3" })), "its tile on Home comes along");
    assert_eq!(ok("playlists", json!({}))[0]["name"], "Long drive");
    assert_eq!(ok("playlist_delete", json!({ "name": "Long drive" })), json!(["/m/a.mp3", "/m/b.mp3", "/m/c.mp3"]));
    assert!(err("playlist_save", json!({ "name": " / ", "items": [] })).contains("name"));

    // Live TV starts blank, and only takes streams.
    assert_eq!(ok("tv", json!({}))["total"], 0);
    assert_eq!(ok("tv_file", json!({ "name": "My TV.m3u", "text": LIST })), json!({ "added": 3, "known": 0, "removed": 0 }));
    let tv = ok("tv", json!({}));
    assert_eq!((&tv["lists"][0]["name"], &tv["groups"]), (&json!("My TV"), &json!(["Kids", "News"])));
    assert_eq!(ok("neighbor", json!({ "url": "https://x.test/one.m3u8", "step": 1 }))["name"], "Two");
    assert_eq!(ok("neighbor", json!({ "url": "https://x.test/three.m3u8", "step": 1 })), Value::Null);
    ok("tv_on", json!({ "group": "News", "on": false }));
    assert_eq!(ok("channels", json!({}))["found"], 1);
    assert_eq!(ok("channels", json!({ "every": true, "q": "tw" }))["found"], 1);
    ok("tv_favorite", json!({ "url": "https://x.test/three.m3u8", "on": true }));
    assert_eq!(ok("tv", json!({}))["favorites"], 1);
    ok("tv_add", json!({ "name": "Mine", "url": "https://x.test/mine", "group": "" }));
    assert!(err("tv_add", json!({ "name": "Bad", "url": "content://x", "group": "" })).contains("stream address"));
    ok("tv_remove", json!({ "list": "My TV" }));
    assert_eq!(ok("tv", json!({}))["total"], 1);

    assert_eq!(ok("address", json!({ "text": " https://x.test/film.mp4 " })), "https://x.test/film.mp4");
    assert!(err("address", json!({ "text": "film" })).contains("https://"));
    assert!(err("nonsense", json!({})).contains("nonsense"));
    std::fs::remove_dir_all(&dir).unwrap();
}
