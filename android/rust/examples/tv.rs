//! A pretend TV for trying out casting where there's no real one, such as on the emulator (see
//! tools/pretend-tv.sh). It answers searches as "Living Room", takes the commands a DLNA TV
//! takes, really fetches the file it's given, and keeps time as if it were playing. A second
//! name, "Bedroom Chromecast", can be found but doesn't play.
//!
//! What it's asked for is printed, one line each. Files with "refuse" in their title are refused.
//! Arguments: how long everything it plays lasts, in seconds (90).

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::Instant;

const GROUP: Ipv4Addr = Ipv4Addr::new(239, 255, 255, 250);

#[derive(Default)]
struct Tv {
    url: String,
    state: &'static str,
    at: f64,
    since: Option<Instant>,
    volume: u32,
    lasts: f64,
}

impl Tv {
    fn at(&mut self) -> f64 {
        let at = self.at + self.since.map_or(0.0, |s| s.elapsed().as_secs_f64());
        if at >= self.lasts && self.state == "PLAYING" {
            say("finished");
            self.hold("STOPPED", 0.0);
            return 0.0;
        }
        at
    }
    fn hold(&mut self, state: &'static str, at: f64) {
        self.state = state;
        self.at = at;
        self.since = (state == "PLAYING").then(Instant::now);
    }
}

fn say(what: &str) {
    println!("{what}");
    let _ = std::io::stdout().flush();
}

fn clock(s: f64) -> String {
    let s = s as u64;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

fn my_address() -> Ipv4Addr {
    let s = UdpSocket::bind("0.0.0.0:0").unwrap();
    s.connect("192.0.2.1:9").unwrap();
    match s.local_addr().unwrap().ip() {
        std::net::IpAddr::V4(a) => a,
        _ => Ipv4Addr::LOCALHOST,
    }
}

/// Plays the part of a TV reading a film: the start, then a piece from the middle.
fn fetch(url: &str) -> Result<String, String> {
    let get = |range: &str| -> Result<(u16, String, usize, [u8; 4]), String> {
        let mut r = ureq::get(url).header("Range", range).call().map_err(|e| e.to_string())?;
        let kind = r.headers().get("content-type").map_or("", |v| v.to_str().unwrap_or("")).to_string();
        let mut bytes = Vec::new();
        r.body_mut().as_reader().take(300_000).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        let mut first = [0; 4];
        first.copy_from_slice(bytes.get(4..8).unwrap_or(&[0; 4]));
        Ok((r.status().as_u16(), kind, bytes.len(), first))
    };
    let (status, kind, n, first) = get("bytes=0-")?;
    let (part, _, m, _) = get("bytes=200000-200999")?;
    Ok(format!("{status} {kind} {n} bytes ({}), then {part} {m} bytes", String::from_utf8_lossy(&first).escape_debug()))
}

fn between<'a>(text: &'a str, tag: &str) -> &'a str {
    text.split_once(&format!("<{tag}>")).and_then(|(_, r)| r.split_once(&format!("</{tag}>"))).map_or("", |(v, _)| v)
}

fn serve(stream: TcpStream, tv: &Mutex<Tv>) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut first = String::new();
    if reader.read_line(&mut first).is_err() {
        return;
    }
    let (mut length, mut action) = (0, String::new());
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                length = v.trim().parse().unwrap_or(0);
            } else if k.eq_ignore_ascii_case("soapaction") {
                action = v.trim().trim_matches('"').rsplit('#').next().unwrap_or("").to_string();
            }
        }
    }
    let mut body = vec![0; length];
    let _ = reader.read_exact(&mut body);
    let body = String::from_utf8_lossy(&body).to_string();
    let mut status = "200 OK";
    let answer = if first.starts_with("GET") {
        "<?xml version=\"1.0\"?><root xmlns=\"urn:schemas-upnp-org:device-1-0\"><device><deviceType>urn:schemas-upnp-org:device:MediaRenderer:1</deviceType>\
         <friendlyName>Living Room</friendlyName><serviceList>\
         <service><serviceType>urn:schemas-upnp-org:service:AVTransport:1</serviceType><controlURL>/play</controlURL></service>\
         <service><serviceType>urn:schemas-upnp-org:service:RenderingControl:1</serviceType><controlURL>/sound</controlURL></service>\
         </serviceList></device></root>"
            .to_string()
    } else {
        let mut t = tv.lock().unwrap();
        let mut out: HashMap<&str, String> = HashMap::new();
        match action.as_str() {
            "SetAVTransportURI" => {
                let title = between(&body, "CurrentURIMetaData").split("dc:title&gt;").nth(1).unwrap_or("").split("&lt;").next().unwrap_or("").to_string();
                if title.contains("refuse") {
                    say(&format!("refused {title}"));
                    status = "500 Internal Server Error";
                } else {
                    t.url = between(&body, "CurrentURI").replace("&amp;", "&");
                    t.hold("STOPPED", 0.0);
                    let url = t.url.clone();
                    say(&format!("given {title}"));
                    std::thread::spawn(move || say(&match fetch(&url) {
                        Ok(got) => format!("fetched {got}"),
                        Err(e) => format!("couldn't fetch: {e}"),
                    }));
                }
            }
            "Play" => {
                let at = t.at;
                t.hold("PLAYING", at);
                say("play");
            }
            "Pause" => {
                let at = t.at();
                t.hold("PAUSED_PLAYBACK", at);
                say(&format!("pause at {}", clock(at)));
            }
            "Stop" => {
                t.hold("STOPPED", 0.0);
                say("stop");
            }
            "Seek" => {
                let to = between(&body, "Target").split(':').fold(0.0, |n, p| n * 60.0 + p.parse::<f64>().unwrap_or(0.0));
                let state = t.state;
                t.hold(state, to);
                say(&format!("seek {}", clock(to)));
            }
            "GetTransportInfo" => {
                t.at();
                out.insert("CurrentTransportState", t.state.into());
            }
            "GetPositionInfo" => {
                out.insert("RelTime", clock(t.at()));
                out.insert("TrackDuration", clock(t.lasts));
            }
            "GetVolume" => {
                out.insert("CurrentVolume", t.volume.to_string());
            }
            "SetVolume" => {
                t.volume = between(&body, "DesiredVolume").parse().unwrap_or(0);
                say(&format!("volume {}", t.volume));
            }
            other => say(&format!("? {other}")),
        }
        let inner: String = out.iter().map(|(k, v)| format!("<{k}>{v}</{k}>")).collect();
        format!("<?xml version=\"1.0\"?><s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\"><s:Body><u:{action}Response xmlns:u=\"urn:x\">{inner}</u:{action}Response></s:Body></s:Envelope>")
    };
    let mut out = stream;
    let _ = write!(out, "HTTP/1.1 {status}\r\nContent-Type: text/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}", answer.len());
}

fn main() {
    let lasts = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(90.0);
    let me = my_address();
    let listener = TcpListener::bind((me, 0)).unwrap();
    let location = format!("http://{}/tv.xml", listener.local_addr().unwrap());
    let tv = Arc::new(Mutex::new(Tv { state: "STOPPED", volume: 30, lasts, ..Tv::default() }));

    let there = location.clone();
    std::thread::spawn(move || {
        let socket = UdpSocket::bind("0.0.0.0:1900").expect("port 1900");
        socket.join_multicast_v4(&GROUP, &me).expect("the search group");
        let mut buffer = [0; 2048];
        while let Ok((n, from)) = socket.recv_from(&mut buffer) {
            let asked = String::from_utf8_lossy(&buffer[..n]);
            if asked.starts_with("M-SEARCH") && asked.contains("MediaRenderer:1") {
                let answer = format!("HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age=1800\r\nEXT:\r\nLOCATION: {there}\r\nST: urn:schemas-upnp-org:device:MediaRenderer:1\r\n\r\n");
                let _ = UdpSocket::bind((me, 0)).and_then(|s| s.send_to(answer.as_bytes(), from));
                say("found");
            }
        }
    });

    let daemon = mdns_sd::ServiceDaemon::new().unwrap();
    let service = mdns_sd::ServiceInfo::new("_googlecast._tcp.local.", "pretend", "pretend-tv.local.", me.to_string(), 8009, &[("fn", "Bedroom Chromecast")][..]).unwrap();
    daemon.register(service).unwrap();

    say(&format!("on at {location}"));
    for stream in listener.incoming().flatten() {
        let tv = tv.clone();
        std::thread::spawn(move || serve(stream, &tv));
    }
}
