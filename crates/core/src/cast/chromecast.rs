//! Chromecast devices: found with mDNS, driven over their TLS channel. Messages are a
//! four-byte length and a small protobuf record carrying JSON.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, verify_tls12_signature, verify_tls13_signature};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, ClientConnection, DigitallySignedStruct, SignatureScheme, StreamOwned};
use serde_json::{Value, json};

use super::{Device, Kind, Media, Remote, Report, State};

const SERVICE: &str = "_googlecast._tcp.local.";
/// The standard media receiver every device offers.
const APP: &str = "CC1AD845";
const CONNECTION: &str = "urn:x-cast:com.google.cast.tp.connection";
const HEARTBEAT: &str = "urn:x-cast:com.google.cast.tp.heartbeat";
const RECEIVER: &str = "urn:x-cast:com.google.cast.receiver";
const MEDIA: &str = "urn:x-cast:com.google.cast.media";
const PLATFORM: &str = "receiver-0";
const SENDER: &str = "sender-0";
const MAX_MESSAGE: usize = 256 * 1024;
const WAIT: Duration = Duration::from_secs(10);

pub(super) fn discover(for_how_long: Duration) -> Vec<Device> {
    let Ok(daemon) = mdns_sd::ServiceDaemon::new() else {
        return Vec::new();
    };
    let Ok(events) = daemon.browse(SERVICE) else {
        return Vec::new();
    };
    let began = Instant::now();
    let mut found: Vec<Device> = Vec::new();
    while let Some(left) = for_how_long.checked_sub(began.elapsed()) {
        let Ok(event) = events.recv_timeout(left) else {
            break;
        };
        let mdns_sd::ServiceEvent::ServiceResolved(info) = event else {
            continue;
        };
        let Some(address) = info.get_addresses_v4().into_iter().next() else {
            continue;
        };
        let host = address.to_string();
        let name = info
            .get_property_val_str("fn")
            .filter(|n| !n.is_empty())
            .unwrap_or("Chromecast");
        let device = Device {
            name: name.to_string(),
            host,
            kind: Kind::Chromecast {
                port: info.get_port(),
            },
        };
        if !found.contains(&device) {
            found.push(device);
        }
    }
    let _ = daemon.shutdown();
    found
}

/// These devices sign their own certificates, so there is no authority to check them
/// against; the handshake's signatures are still verified.
#[derive(Debug)]
struct DeviceCertificate(Arc<CryptoProvider>);

impl ServerCertVerifier for DeviceCertificate {
    fn verify_server_cert(
        &self,
        _: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(
            message,
            cert,
            signature,
            &self.0.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(
            message,
            cert,
            signature,
            &self.0.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

// The newer default provider is a second, much larger C library, which a TV on the home
// network doesn't call for.
#[allow(deprecated)]
pub(super) fn connect(
    host: &str,
    port: u16,
) -> Result<Cast<StreamOwned<ClientConnection, TcpStream>>, String> {
    let say = |e: &dyn std::fmt::Display| e.to_string();
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .map_err(|e| say(&e))?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(DeviceCertificate(provider)))
        .with_no_client_auth();
    let address = (host, port)
        .to_socket_addrs()
        .map_err(|e| say(&e))?
        .next()
        .ok_or("no address")?;
    let socket = TcpStream::connect_timeout(&address, WAIT).map_err(|e| say(&e))?;
    socket
        .set_read_timeout(Some(Duration::from_millis(250)))
        .map_err(|e| say(&e))?;
    socket.set_write_timeout(Some(WAIT)).map_err(|e| say(&e))?;
    let name = ServerName::from(address.ip());
    let session = ClientConnection::new(Arc::new(config), name).map_err(|e| say(&e))?;
    Cast::new(StreamOwned::new(session, socket))
}

fn varint(out: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        out.push(value as u8 | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

fn read_varint(bytes: &[u8], at: &mut usize) -> Option<u64> {
    let mut value = 0;
    for shift in (0..64).step_by(7) {
        let byte = *bytes.get(*at)?;
        *at += 1;
        value |= u64::from(byte & 0x7f) << shift;
        if byte < 0x80 {
            return Some(value);
        }
    }
    None
}

#[derive(Debug, PartialEq)]
struct Message {
    source: String,
    destination: String,
    namespace: String,
    payload: String,
}

/// A framed `CastMessage`: protocol version 0 and a text payload.
fn encode(message: &Message) -> Vec<u8> {
    let mut body = vec![0x08, 0x00];
    for (tag, text) in [
        (0x12, &message.source),
        (0x1a, &message.destination),
        (0x22, &message.namespace),
    ] {
        body.push(tag);
        varint(&mut body, text.len() as u64);
        body.extend_from_slice(text.as_bytes());
    }
    body.extend_from_slice(&[0x28, 0x00, 0x32]);
    varint(&mut body, message.payload.len() as u64);
    body.extend_from_slice(message.payload.as_bytes());
    let mut framed = (body.len() as u32).to_be_bytes().to_vec();
    framed.extend(body);
    framed
}

fn decode(body: &[u8]) -> Option<Message> {
    let mut message = Message {
        source: String::new(),
        destination: String::new(),
        namespace: String::new(),
        payload: String::new(),
    };
    let mut at = 0;
    while at < body.len() {
        let key = read_varint(body, &mut at)?;
        match key & 7 {
            0 => {
                read_varint(body, &mut at)?;
            }
            2 => {
                let length = usize::try_from(read_varint(body, &mut at)?).ok()?;
                let end = at.checked_add(length)?;
                let text = String::from_utf8_lossy(body.get(at..end)?).into_owned();
                at = end;
                match key >> 3 {
                    2 => message.source = text,
                    3 => message.destination = text,
                    4 => message.namespace = text,
                    6 => message.payload = text,
                    _ => {}
                }
            }
            _ => return None,
        }
    }
    Some(message)
}

/// The app running on a device, and what it's playing.
pub(super) struct Cast<S> {
    stream: S,
    waiting: Vec<u8>,
    request: u32,
    /// Where media commands go, and the app's session there.
    app: Option<(String, String)>,
    item: Option<i64>,
    last: Report,
    pinged: Instant,
}

const IDLE: Report = Report {
    state: State::Stopped,
    position: 0.0,
    duration: 0.0,
    ended: false,
};

impl<S: Read + Write + Send> Cast<S> {
    fn new(stream: S) -> Result<Cast<S>, String> {
        let mut cast = Cast {
            stream,
            waiting: Vec::new(),
            request: 0,
            app: None,
            item: None,
            last: IDLE,
            pinged: Instant::now(),
        };
        cast.send(PLATFORM, CONNECTION, json!({"type": "CONNECT"}))?;
        Ok(cast)
    }

    fn send(&mut self, to: &str, namespace: &str, payload: Value) -> Result<(), String> {
        let message = Message {
            source: SENDER.into(),
            destination: to.into(),
            namespace: namespace.into(),
            payload: payload.to_string(),
        };
        self.stream
            .write_all(&encode(&message))
            .and_then(|()| self.stream.flush())
            .map_err(|e| e.to_string())
    }

    /// Sends a request and returns its number.
    fn ask(&mut self, to: &str, namespace: &str, mut payload: Value) -> Result<u32, String> {
        self.request += 1;
        payload["requestId"] = self.request.into();
        self.send(to, namespace, payload)?;
        Ok(self.request)
    }

    /// The next whole message, if one arrives before the socket's read times out.
    fn receive(&mut self) -> Result<Option<Message>, String> {
        loop {
            if let Some(header) = self.waiting.first_chunk::<4>() {
                let length = u32::from_be_bytes(*header) as usize;
                if length > MAX_MESSAGE {
                    return Err("the device sent something too large".into());
                }
                if self.waiting.len() >= 4 + length {
                    let message = decode(&self.waiting[4..4 + length]);
                    self.waiting.drain(..4 + length);
                    return Ok(message);
                }
            }
            let mut buffer = [0_u8; 4096];
            match self.stream.read(&mut buffer) {
                Ok(0) => return Err("the device closed the connection".into()),
                Ok(n) => self.waiting.extend_from_slice(&buffer[..n]),
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    return Ok(None);
                }
                Err(e) => return Err(e.to_string()),
            }
        }
    }

    /// Reads messages, answering pings and keeping track of what plays, until `done`
    /// says one is what was waited for or `patience` runs out.
    fn listen(
        &mut self,
        patience: Duration,
        mut done: impl FnMut(&str, &Value) -> bool,
    ) -> Result<Option<Value>, String> {
        let began = Instant::now();
        loop {
            if let Some(message) = self.receive()? {
                let Ok(payload) = serde_json::from_str::<Value>(&message.payload) else {
                    continue;
                };
                match (message.namespace.as_str(), payload["type"].as_str()) {
                    (HEARTBEAT, Some("PING")) => {
                        self.send(&message.source, HEARTBEAT, json!({"type": "PONG"}))?
                    }
                    (CONNECTION, Some("CLOSE"))
                        if self.app.as_ref().is_some_and(|a| a.0 == message.source) =>
                    {
                        return Err("the TV closed the player".into());
                    }
                    (MEDIA, Some("MEDIA_STATUS")) => self.note(&payload),
                    _ => {}
                }
                if done(&message.namespace, &payload) {
                    return Ok(Some(payload));
                }
            }
            if began.elapsed() >= patience {
                return Ok(None);
            }
        }
    }

    fn note(&mut self, payload: &Value) {
        let Some(status) = payload["status"].get(0) else {
            return;
        };
        if let Some(id) = status["mediaSessionId"].as_i64() {
            self.item = Some(id);
        }
        let state = match status["playerState"].as_str() {
            Some("PLAYING") => State::Playing,
            Some("PAUSED") => State::Paused,
            Some("BUFFERING") => State::Loading,
            _ => State::Stopped,
        };
        self.last = Report {
            state,
            position: status["currentTime"].as_f64().unwrap_or(self.last.position),
            duration: status["media"]["duration"].as_f64().unwrap_or(self.last.duration),
            ended: state == State::Stopped && status["idleReason"].as_str() == Some("FINISHED"),
        };
    }

    fn launch(&mut self) -> Result<(String, String), String> {
        if let Some(app) = &self.app {
            return Ok(app.clone());
        }
        self.ask(PLATFORM, RECEIVER, json!({"type": "LAUNCH", "appId": APP}))?;
        let mut found = None;
        self.listen(WAIT, |namespace, payload| {
            if namespace != RECEIVER {
                return false;
            }
            if payload["type"] == "LAUNCH_ERROR" {
                return true;
            }
            let apps = payload["status"]["applications"].as_array();
            found = apps
                .into_iter()
                .flatten()
                .find(|a| a["appId"] == APP)
                .and_then(|a| {
                    Some((
                        a["transportId"].as_str()?.to_string(),
                        a["sessionId"].as_str()?.to_string(),
                    ))
                });
            found.is_some()
        })?;
        let app = found.ok_or("the TV didn't start its player")?;
        self.send(&app.0, CONNECTION, json!({"type": "CONNECT"}))?;
        self.app = Some(app.clone());
        Ok(app)
    }

    fn control(&mut self, mut payload: Value) -> Result<(), String> {
        let (Some((transport, _)), Some(item)) = (self.app.clone(), self.item) else {
            return Ok(());
        };
        payload["mediaSessionId"] = item.into();
        self.ask(&transport, MEDIA, payload).map(drop)
    }
}

impl<S: Read + Write + Send> Remote for Cast<S> {
    fn load(&mut self, media: &Media, start: f64) -> Result<(), String> {
        let (transport, session) = self.launch()?;
        self.item = None;
        self.last = IDLE;
        let number = self.ask(
            &transport,
            MEDIA,
            json!({
                "type": "LOAD",
                "sessionId": session,
                "autoplay": true,
                "currentTime": if media.live { 0.0 } else { start.max(0.0) },
                "media": {
                    "contentId": media.url,
                    "contentType": media.mime,
                    "streamType": if media.live { "LIVE" } else { "BUFFERED" },
                    "metadata": {"metadataType": 0, "title": media.title},
                },
            }),
        )?;
        let answer = self.listen(WAIT, |namespace, payload| {
            namespace == MEDIA && payload["requestId"].as_u64() == Some(u64::from(number))
        })?;
        match answer {
            Some(a) if a["type"] == "MEDIA_STATUS" => Ok(()),
            Some(_) => Err("the TV couldn't play that".into()),
            None => Err("the TV didn't answer".into()),
        }
    }

    fn play(&mut self) -> Result<(), String> {
        self.control(json!({"type": "PLAY"}))
    }

    fn pause(&mut self) -> Result<(), String> {
        self.control(json!({"type": "PAUSE"}))
    }

    fn seek(&mut self, to: f64) -> Result<(), String> {
        self.control(json!({"type": "SEEK", "currentTime": to.max(0.0)}))
    }

    fn volume(&mut self, level: f64) -> Result<(), String> {
        self.ask(
            PLATFORM,
            RECEIVER,
            json!({"type": "SET_VOLUME", "volume": {"level": level.clamp(0.0, 1.0)}}),
        )
        .map(drop)
    }

    fn status(&mut self) -> Result<Report, String> {
        if self.pinged.elapsed() > Duration::from_secs(5) {
            self.pinged = Instant::now();
            self.send(PLATFORM, HEARTBEAT, json!({"type": "PING"}))?;
        }
        let Some((transport, _)) = self.app.clone() else {
            self.listen(Duration::from_millis(50), |_, _| false)?;
            return Ok(self.last);
        };
        let number = self.ask(&transport, MEDIA, json!({"type": "GET_STATUS"}))?;
        let answer = self.listen(Duration::from_secs(2), |namespace, payload| {
            namespace == MEDIA && payload["requestId"].as_u64() == Some(u64::from(number))
        })?;
        match answer {
            Some(_) => Ok(self.last),
            None => Err("the TV stopped answering".into()),
        }
    }

    fn stop(&mut self) {
        if let Some((_, session)) = self.app.take() {
            let _ = self.ask(PLATFORM, RECEIVER, json!({"type": "STOP", "sessionId": session}));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;
    use std::sync::Mutex;

    use super::*;

    #[test]
    fn messages_survive_the_wire() {
        let message = Message {
            source: SENDER.into(),
            destination: PLATFORM.into(),
            namespace: RECEIVER.into(),
            payload: "x".repeat(300),
        };
        let framed = encode(&message);
        let length = u32::from_be_bytes(framed[..4].try_into().unwrap()) as usize;
        assert_eq!(length, framed.len() - 4);
        assert_eq!(decode(&framed[4..]), Some(message));
        assert_eq!(decode(&[0x32, 0xff, 0xff, 0xff, 0xff, 0x0f]), None);
    }

    /// A pretend device speaking the same protocol, without the encryption.
    fn device(log: Arc<Mutex<Vec<String>>>) -> std::net::SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut device = Cast {
                stream,
                waiting: Vec::new(),
                request: 0,
                app: None,
                item: None,
                last: IDLE,
                pinged: Instant::now(),
            };
            let mut state = "PLAYING";
            while let Ok(message) = device.receive() {
                let Some(message) = message else { continue };
                let payload: Value = serde_json::from_str(&message.payload).unwrap();
                let kind = payload["type"].as_str().unwrap().to_string();
                if kind != "GET_STATUS" {
                    log.lock().unwrap().push(kind.clone());
                }
                if kind == "PAUSE" {
                    state = "PAUSED";
                }
                let id = payload["requestId"].clone();
                let reply = match (message.namespace.as_str(), kind.as_str()) {
                    (RECEIVER, "LAUNCH") => json!({"type": "RECEIVER_STATUS", "requestId": id, "status":
                        {"applications": [{"appId": APP, "transportId": "app-1", "sessionId": "s-1"}]}}),
                    (MEDIA, _) => json!({"type": "MEDIA_STATUS", "requestId": id, "status": [
                        {"mediaSessionId": 7, "playerState": state, "currentTime": 12.5, "media": {"duration": 90.0}}]}),
                    _ => continue,
                };
                device.send(SENDER, &message.namespace, reply).unwrap();
            }
        });
        address
    }

    #[test]
    fn plays_on_a_pretend_device() {
        let log: Arc<Mutex<Vec<String>>> = Arc::default();
        let address = device(log.clone());
        let socket = TcpStream::connect(address).unwrap();
        socket.set_read_timeout(Some(Duration::from_millis(100))).unwrap();
        let mut cast = Cast::new(socket).unwrap();
        let media = Media {
            url: "http://x/y.mp4".into(),
            mime: "video/mp4",
            title: "Y".into(),
            live: false,
        };
        cast.load(&media, 3.0).unwrap();
        let now = cast.status().unwrap();
        assert_eq!(
            (now.state, now.position, now.duration),
            (State::Playing, 12.5, 90.0)
        );
        cast.pause().unwrap();
        assert_eq!(cast.status().unwrap().state, State::Paused);
        cast.seek(40.0).unwrap();
        cast.volume(0.5).unwrap();
        cast.stop();
        std::thread::sleep(Duration::from_millis(300));
        let seen = log.lock().unwrap().clone();
        assert_eq!(
            seen,
            [
                "CONNECT",
                "LAUNCH",
                "CONNECT",
                "LOAD",
                "PAUSE",
                "SEEK",
                "SET_VOLUME",
                "STOP"
            ]
        );
    }
}
