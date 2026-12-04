//! DLNA / UPnP media renderers: found with SSDP, driven with SOAP.

use std::collections::{BTreeSet, HashMap};
use std::net::UdpSocket;
use std::time::{Duration, Instant};

use super::{Device, Kind, Media, Remote, Report, State};
use crate::net;

const SSDP: &str = "239.255.255.250:1900";
const RENDERER: &str = "urn:schemas-upnp-org:device:MediaRenderer:1";
const TRANSPORT: &str = "urn:schemas-upnp-org:service:AVTransport:1";
const RENDERING: &str = "urn:schemas-upnp-org:service:RenderingControl:1";
const WAIT: Duration = Duration::from_secs(6);
const MAX_ANSWER: u64 = 512 * 1024;

pub(super) fn discover(for_how_long: Duration) -> Vec<Device> {
    let Ok(socket) = UdpSocket::bind("0.0.0.0:0") else {
        return Vec::new();
    };
    let _ = socket.set_multicast_ttl_v4(2);
    let _ = socket.set_read_timeout(Some(Duration::from_millis(300)));
    let search = format!(
        "M-SEARCH * HTTP/1.1\r\nHOST: {SSDP}\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\nST: {RENDERER}\r\n\r\n"
    );
    for _ in 0..2 {
        let _ = socket.send_to(search.as_bytes(), SSDP);
    }
    let began = Instant::now();
    let mut locations = BTreeSet::new();
    let mut buffer = [0_u8; 4096];
    while began.elapsed() < for_how_long && locations.len() < 32 {
        let Ok((length, from)) = socket.recv_from(&mut buffer) else {
            continue;
        };
        if let Some(location) = location(&String::from_utf8_lossy(&buffer[..length]))
            // A device may only point at itself.
            && net::host(&location) == Some(from.ip().to_string())
        {
            locations.insert(location);
        }
    }
    locations.iter().filter_map(|l| describe(l)).collect()
}

fn location(answer: &str) -> Option<String> {
    answer.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("location")
            .then(|| value.trim().to_string())
    })
}

/// Reads a device's description; `None` unless it can play media.
pub(super) fn describe(location: &str) -> Option<Device> {
    let bytes = net::get(location, MAX_ANSWER, WAIT).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let document = roxmltree::Document::parse(&text).ok()?;
    let child = |node: roxmltree::Node<'_, '_>, name: &str| {
        node.children()
            .find(|c| c.tag_name().name() == name)
            .and_then(|c| c.text())
            .map(|t| t.trim().to_string())
    };
    let base = child(document.root_element(), "URLBase").unwrap_or_else(|| location.to_string());
    let host = net::host(location)?;
    let mut name = None;
    let (mut control, mut volume) = (None, None);
    for node in document.descendants() {
        match node.tag_name().name() {
            "device" => name = name.or_else(|| child(node, "friendlyName")),
            "service" => {
                let kind = child(node, "serviceType").unwrap_or_default();
                let address = child(node, "controlURL").map(|u| net::join(&base, &u));
                // Commands only ever go to the device that described itself.
                let address = address.filter(|a| net::host(a).as_ref() == Some(&host));
                if kind.starts_with("urn:schemas-upnp-org:service:AVTransport") {
                    control = control.or(address);
                } else if kind.starts_with("urn:schemas-upnp-org:service:RenderingControl") {
                    volume = volume.or(address);
                }
            }
            _ => {}
        }
    }
    Some(Device {
        name: name.filter(|n| !n.is_empty()).unwrap_or_else(|| host.clone()),
        host,
        kind: Kind::Dlna {
            control: control?,
            volume,
        },
    })
}

fn escape(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

fn seconds(text: &str) -> f64 {
    let mut total = 0.0;
    for part in text.split(':') {
        let Ok(value) = part.trim().parse::<f64>() else {
            return 0.0;
        };
        total = total * 60.0 + value;
    }
    total
}

pub(super) struct Renderer {
    control: String,
    volume: Option<String>,
}

fn call(
    url: &str,
    service: &str,
    action: &str,
    arguments: &[(&str, String)],
) -> Result<HashMap<String, String>, String> {
    let body: String = arguments
        .iter()
        .map(|(k, v)| format!("<{k}>{}</{k}>", escape(v)))
        .collect();
    let envelope = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\
         <s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" \
         s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body>\
         <u:{action} xmlns:u=\"{service}\">{body}</u:{action}></s:Body></s:Envelope>"
    );
    let mut response = net::agent(WAIT, false)
        .post(url)
        .header("Content-Type", "text/xml; charset=\"utf-8\"")
        .header("SOAPAction", &format!("\"{service}#{action}\""))
        .send(envelope.as_str())
        .map_err(|e| format!("{action} failed: {e}"))?;
    let text = response
        .body_mut()
        .with_config()
        .limit(MAX_ANSWER)
        .read_to_string()
        .map_err(|e| format!("{action} failed: {e}"))?;
    let document = roxmltree::Document::parse(&text).map_err(|e| format!("{action}: {e}"))?;
    Ok(document
        .descendants()
        .filter(|n| n.is_element() && !n.children().any(|c| c.is_element()))
        .filter_map(|n| Some((n.tag_name().name().to_string(), n.text()?.to_string())))
        .collect())
}

impl Renderer {
    pub(super) fn new(control: String, volume: Option<String>) -> Renderer {
        Renderer { control, volume }
    }

    fn transport(
        &self,
        action: &str,
        arguments: &[(&str, String)],
    ) -> Result<HashMap<String, String>, String> {
        let mut all = vec![("InstanceID", "0".to_string())];
        all.extend_from_slice(arguments);
        call(&self.control, TRANSPORT, action, &all)
    }

    fn state(&self) -> Result<State, String> {
        let info = self.transport("GetTransportInfo", &[])?;
        Ok(match info.get("CurrentTransportState").map(String::as_str) {
            Some("PLAYING") => State::Playing,
            Some("PAUSED_PLAYBACK") => State::Paused,
            Some("TRANSITIONING") => State::Loading,
            _ => State::Stopped,
        })
    }
}

impl Remote for Renderer {
    fn load(&mut self, media: &Media, start: f64) -> Result<(), String> {
        let class = if media.mime.starts_with("audio") {
            "object.item.audioItem.musicTrack"
        } else {
            "object.item.videoItem"
        };
        let description = format!(
            "<DIDL-Lite xmlns=\"urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/\" \
             xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:upnp=\"urn:schemas-upnp-org:metadata-1-0/upnp/\">\
             <item id=\"1\" parentID=\"0\" restricted=\"1\"><dc:title>{}</dc:title><upnp:class>{class}</upnp:class>\
             <res protocolInfo=\"http-get:*:{}:DLNA.ORG_OP=01;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000\">{}</res>\
             </item></DIDL-Lite>",
            escape(&media.title),
            media.mime,
            escape(&media.url),
        );
        // Some TVs refuse a new item while another plays.
        let _ = self.transport("Stop", &[]);
        self.transport(
            "SetAVTransportURI",
            &[
                ("CurrentURI", media.url.clone()),
                ("CurrentURIMetaData", description),
            ],
        )?;
        self.play()?;
        if start > 1.0 && !media.live {
            // Many TVs only take a seek once playback has begun.
            for _ in 0..10 {
                if self.state() == Ok(State::Playing) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(500));
            }
            let _ = self.seek(start);
        }
        Ok(())
    }

    fn play(&mut self) -> Result<(), String> {
        self.transport("Play", &[("Speed", "1".into())]).map(drop)
    }

    fn pause(&mut self) -> Result<(), String> {
        self.transport("Pause", &[]).map(drop)
    }

    fn seek(&mut self, to: f64) -> Result<(), String> {
        self.transport("Seek", &[("Unit", "REL_TIME".into()), ("Target", clock(to))])
            .map(drop)
    }

    fn volume(&mut self, level: f64) -> Result<(), String> {
        let Some(url) = &self.volume else { return Ok(()) };
        let level = (level.clamp(0.0, 1.0) * 100.0).round() as u32;
        call(
            url,
            RENDERING,
            "SetVolume",
            &[
                ("InstanceID", "0".into()),
                ("Channel", "Master".into()),
                ("DesiredVolume", level.to_string()),
            ],
        )
        .map(drop)
    }

    fn status(&mut self) -> Result<Report, String> {
        let state = self.state()?;
        let where_ = self.transport("GetPositionInfo", &[])?;
        let read = |key: &str| where_.get(key).map_or(0.0, |v| seconds(v));
        Ok(Report {
            state,
            position: read("RelTime"),
            duration: read("TrackDuration"),
            ended: false,
        })
    }

    fn stop(&mut self) {
        let _ = self.transport("Stop", &[]);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::cast::{Command, Event, Session};
    use crate::net::testserver;

    #[test]
    fn clocks_and_answers() {
        assert_eq!(clock(3725.4), "1:02:05");
        assert_eq!(seconds("0:01:30"), 90.0);
        assert_eq!(seconds("NOT_IMPLEMENTED"), 0.0);
        let answer = "HTTP/1.1 200 OK\r\nLocation: http://10.0.0.5:80/d.xml\r\nST: x\r\n";
        assert_eq!(location(answer).as_deref(), Some("http://10.0.0.5:80/d.xml"));
    }

    /// A pretend TV: describes itself, remembers what it's told, and fetches the file.
    fn television(log: Arc<Mutex<Vec<String>>>) -> String {
        let state = Mutex::new("STOPPED");
        testserver::serve(move |path, request| {
            if path == "/device.xml" {
                let xml = "<root xmlns=\"urn:schemas-upnp-org:device-1-0\"><device><friendlyName>Den TV</friendlyName>\
                    <serviceList><service><serviceType>urn:schemas-upnp-org:service:AVTransport:1</serviceType>\
                    <controlURL>/transport</controlURL></service><service>\
                    <serviceType>urn:schemas-upnp-org:service:RenderingControl:1</serviceType>\
                    <controlURL>volume</controlURL></service>\
                    <service><serviceType>urn:schemas-upnp-org:service:AVTransport:1</serviceType>\
                    <controlURL>http://elsewhere.example/x</controlURL></service></serviceList></device></root>";
                return (200, vec![], xml.as_bytes().to_vec());
            }
            let action = request
                .lines()
                .find_map(|l| {
                    l.split_once('#')
                        .filter(|_| l.to_lowercase().starts_with("soapaction"))
                })
                .map_or("", |(_, a)| a.trim_end_matches('"'));
            let mut seen = log.lock().unwrap();
            let mut state = state.lock().unwrap();
            let mut answer = String::new();
            match action {
                "SetAVTransportURI" => {
                    let url = request
                        .split("<CurrentURI>")
                        .nth(1)
                        .unwrap()
                        .split('<')
                        .next()
                        .unwrap();
                    let got = net::get(url, 100, WAIT).unwrap_or_default();
                    seen.push(format!("fetched {}", String::from_utf8_lossy(&got)));
                    assert!(request.contains("Den &amp;amp; Film") || request.contains("Den &amp; Film"));
                }
                "Play" => *state = "PLAYING",
                "Pause" => *state = "PAUSED_PLAYBACK",
                "Stop" => *state = "STOPPED",
                "GetTransportInfo" => {
                    answer = format!("<CurrentTransportState>{}</CurrentTransportState>", *state)
                }
                "GetPositionInfo" => {
                    answer = "<RelTime>0:00:07</RelTime><TrackDuration>0:01:00</TrackDuration>".into()
                }
                "SetVolume" => seen.push(format!(
                    "volume {}",
                    request
                        .split("<DesiredVolume>")
                        .nth(1)
                        .unwrap()
                        .split('<')
                        .next()
                        .unwrap()
                )),
                _ => {}
            }
            if !action.starts_with("Get") {
                seen.push(action.to_string());
            }
            (
                200,
                vec![],
                format!("<s:Envelope xmlns:s=\"x\"><s:Body>{answer}</s:Body></s:Envelope>").into_bytes(),
            )
        })
    }

    #[test]
    fn casts_a_file_to_a_pretend_tv() {
        let log: Arc<Mutex<Vec<String>>> = Arc::default();
        let tv = television(log.clone());
        let device = describe(&format!("{tv}/device.xml")).expect("a renderer");
        assert_eq!(device.name, "Den TV");
        let Kind::Dlna { control, volume } = &device.kind else {
            panic!()
        };
        assert_eq!(
            (control, volume),
            (&format!("{tv}/transport"), &Some(format!("{tv}/volume")))
        );

        let root = std::env::temp_dir().join(format!("fireside-cast-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let film = root.join("film.mp4");
        std::fs::write(&film, b"the film").unwrap();
        let session = Session::start(device, || {});
        session.send(Command::Load {
            location: film.to_string_lossy().into_owned(),
            title: "Den & Film".into(),
            start: 0.0,
            live: false,
        });
        session.send(Command::Volume(0.4));
        let until = |wanted: State| {
            let began = Instant::now();
            loop {
                match session.event() {
                    Some(Event::Status(r)) if r.state == wanted => return r,
                    Some(Event::Failed(why)) => panic!("{why}"),
                    _ => std::thread::sleep(Duration::from_millis(20)),
                }
                assert!(
                    began.elapsed() < Duration::from_secs(15),
                    "{:?}",
                    log.lock().unwrap()
                );
            }
        };
        let playing = until(State::Playing);
        assert_eq!((playing.position, playing.duration), (7.0, 60.0));
        session.send(Command::Pause);
        until(State::Paused);
        session.send(Command::Seek(30.0));
        drop(session);
        std::thread::sleep(Duration::from_millis(1500));
        let seen = log.lock().unwrap().clone();
        for wanted in [
            "fetched the film",
            "SetAVTransportURI",
            "Play",
            "volume 40",
            "Pause",
            "Seek",
        ] {
            assert!(seen.iter().any(|s| s == wanted), "{wanted} in {seen:?}");
        }
        assert_eq!(
            seen.last().map(String::as_str),
            Some("Stop"),
            "stopped when let go"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }
}
