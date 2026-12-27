//! Playing on a TV or speaker, with the desktop app's own code for finding and steering them.
//! Kotlin starts one cast at a time and waits in `cast_wait` for what the TV has to say.

use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::Duration;

use fireside_core::cast::{self, Command, Device, Event, Kind, Session, State};
use serde_json::{Value, json};

struct Now {
    session: Session,
    number: u64,
}

static FOUND: Mutex<Vec<Device>> = Mutex::new(Vec::new());
static NOW: Mutex<Option<Now>> = Mutex::new(None);
/// Rung whenever a TV has said something, or a cast began or ended.
static BELL: (Mutex<u64>, Condvar) = (Mutex::new(0), Condvar::new());

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn ring() {
    *lock(&BELL.0) += 1;
    BELL.1.notify_all();
}

fn id(d: &Device) -> String {
    match &d.kind {
        Kind::Dlna { control, .. } => format!("dlna {control}"),
        Kind::Chromecast { port } => format!("cast {}:{port}", d.host),
    }
}

/// The same trouble in words that fit a phone, without the technical cause.
fn plain(words: &str, name: &str) -> String {
    let about_the_file = ["couldn't play that", "SetAVTransportURI failed: http status", "Play failed: http status"];
    if about_the_file.iter().any(|w| words.contains(w)) {
        format!("{name} couldn't play that kind of file.")
    } else if words.contains("couldn't be reached") {
        format!("{name} stopped answering. Check that it's on and on the same Wi-Fi as this phone.")
    } else {
        words.replace("This computer", "This phone")
    }
}

fn told(event: Event, name: &str) -> Value {
    match event {
        Event::Status(r) => json!({
            "what": match r.state {
                State::Loading => "loading",
                State::Playing => "playing",
                State::Paused => "paused",
                State::Stopped => "stopped",
            },
            "at": r.position,
            "of": r.duration,
        }),
        Event::Finished => json!({ "what": "finished" }),
        Event::Failed(why) => json!({ "what": "failed", "why": plain(&why, name) }),
    }
}

/// How loud a TV is set, 0 to 100. Only this kind of TV can be asked.
fn loudness(d: &Device) -> Option<u32> {
    let Kind::Dlna { volume: Some(url), .. } = &d.kind else { return None };
    let ask = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\
        <s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body>\
        <u:GetVolume xmlns:u=\"urn:schemas-upnp-org:service:RenderingControl:1\"><InstanceID>0</InstanceID><Channel>Master</Channel></u:GetVolume>\
        </s:Body></s:Envelope>";
    let mut answer = ureq::post(url)
        .config()
        .timeout_global(Some(Duration::from_secs(3)))
        .max_redirects(0)
        .build()
        .header("Content-Type", "text/xml; charset=\"utf-8\"")
        .header("SOAPAction", "\"urn:schemas-upnp-org:service:RenderingControl:1#GetVolume\"")
        .send(ask)
        .ok()?;
    let text = answer.body_mut().with_config().limit(64 * 1024).read_to_string().ok()?;
    let after = text.split_once("CurrentVolume>")?.1;
    after.split('<').next()?.trim().parse().ok().filter(|v| *v <= 100)
}

fn send(command: Command) {
    if let Some(now) = &*lock(&NOW) {
        now.session.send(command);
    }
}

/// `None` when the method isn't about casting.
pub fn run(method: &str, a: &Value) -> Option<Result<Value, String>> {
    let text = |key: &str| a[key].as_str().unwrap_or_default().to_string();
    let number = |key: &str| a[key].as_f64().unwrap_or(0.0);
    Some(Ok(match method {
        // Takes a few seconds.
        "cast_find" => {
            let devices = cast::discover();
            let list = devices
                .iter()
                .map(|d| {
                    let about = if matches!(d.kind, Kind::Dlna { .. }) { "TV or speaker" } else { d.describe() };
                    json!({ "id": id(d), "name": d.name, "about": about })
                })
                .collect();
            *lock(&FOUND) = devices;
            Value::Array(list)
        }
        "cast_volume_now" => json!(lock(&FOUND).iter().find(|d| id(d) == text("id")).cloned().and_then(|d| loudness(&d))),
        "cast_start" => {
            let Some(device) = lock(&FOUND).iter().find(|d| id(d) == text("id")).cloned() else {
                return Some(Err("That TV isn't there any more. Search again.".into()));
            };
            let before = lock(&NOW).take();
            if let Some(before) = before {
                before.session.finish();
            }
            let mut now = lock(&NOW);
            let number = *lock(&BELL.0) + 1;
            *now = Some(Now { session: Session::start(device, ring), number });
            drop(now);
            ring();
            json!(number)
        }
        "cast_load" => {
            send(Command::Load { location: text("loc"), title: text("title"), start: number("at"), live: a["live"].as_bool().unwrap_or(false) });
            Value::Null
        }
        "cast_play" => {
            send(Command::Play);
            Value::Null
        }
        "cast_pause" => {
            send(Command::Pause);
            Value::Null
        }
        "cast_seek" => {
            send(Command::Seek(number("at")));
            Value::Null
        }
        "cast_volume" => {
            send(Command::Volume(number("level")));
            Value::Null
        }
        // Waits for news, up to half a minute. Null once that cast is over.
        "cast_wait" => {
            let mine = a["number"].as_u64().unwrap_or(0);
            let mut heard = *lock(&BELL.0);
            for last in [false, true] {
                {
                    let now = lock(&NOW);
                    let Some(now) = now.as_ref().filter(|n| n.number == mine) else { return Some(Ok(Value::Null)) };
                    let news: Vec<Value> = std::iter::from_fn(|| now.session.event()).map(|e| told(e, &now.session.device.name)).collect();
                    if !news.is_empty() || last {
                        return Some(Ok(Value::Array(news)));
                    }
                }
                let bell = lock(&BELL.0);
                let (bell, _) = BELL.1.wait_timeout_while(bell, Duration::from_secs(30), |n| *n == heard).unwrap_or_else(|e| e.into_inner());
                heard = *bell;
            }
            Value::Null
        }
        "cast_stop" => {
            let now = lock(&NOW).take();
            if let Some(now) = now {
                ring();
                now.session.finish();
            }
            Value::Null
        }
        _ => return None,
    }))
}

#[cfg(test)]
mod tests {
    use super::plain;

    #[test]
    fn trouble_in_plain_words() {
        assert_eq!(plain("Den couldn't be reached: the TV couldn't play that", "Den"), "Den couldn't play that kind of file.");
        assert_eq!(plain("Den couldn't be reached: SetAVTransportURI failed: http status: 500", "Den"), "Den couldn't play that kind of file.");
        assert!(plain("Den couldn't be reached: Play failed: timeout: global", "Den").starts_with("Den stopped answering."));
        assert_eq!(plain("This computer isn't on the TV's network.", "Den"), "This phone isn't on the TV's network.");
        assert_eq!(plain("That file isn't there anymore.", "Den"), "That file isn't there anymore.");
    }
}
