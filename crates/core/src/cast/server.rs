//! A small web server that hands a TV exactly one file, under a random address, and only
//! while casting.

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::media;

/// The content type for a file or stream, by its ending.
pub fn mime_for(location: &str) -> &'static str {
    let path = location.split(['?', '#']).next().unwrap_or(location);
    let ext = Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase());
    match ext.as_deref().unwrap_or("") {
        "mkv" => "video/x-matroska",
        "webm" => "video/webm",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "avi" => "video/x-msvideo",
        "ts" | "m2ts" | "mts" => "video/mp2t",
        "mpg" | "mpeg" => "video/mpeg",
        "wmv" => "video/x-ms-wmv",
        "flv" => "video/x-flv",
        "m3u8" => "application/x-mpegURL",
        "mpd" => "application/dash+xml",
        "mp3" => "audio/mpeg",
        "m4a" | "m4b" => "audio/mp4",
        "aac" => "audio/aac",
        "flac" => "audio/flac",
        "ogg" | "oga" | "opus" => "audio/ogg",
        "wav" => "audio/wav",
        "wma" => "audio/x-ms-wma",
        _ if media::is_stream(location) => "video/mp4",
        _ => "application/octet-stream",
    }
}

/// The address of this computer on the network `host` is on.
fn local_address_towards(host: &str) -> Option<std::net::IpAddr> {
    // Connecting a UDP socket sends nothing; it only picks the route.
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect((host, 9)).ok()?;
    Some(socket.local_addr().ok()?.ip())
}

type Offered = Arc<Mutex<Option<(String, PathBuf)>>>;

pub struct FileServer {
    port: u16,
    offered: Offered,
    closing: Arc<AtomicBool>,
}

impl FileServer {
    pub fn start() -> std::io::Result<FileServer> {
        let listener = TcpListener::bind("0.0.0.0:0")?;
        let port = listener.local_addr()?.port();
        let offered: Offered = Arc::default();
        let closing = Arc::new(AtomicBool::new(false));
        let (files, closed) = (offered.clone(), closing.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if closed.load(Ordering::SeqCst) {
                    return;
                }
                if let Ok(stream) = stream {
                    let files = files.clone();
                    std::thread::spawn(move || {
                        let _ = answer(stream, &files);
                    });
                }
            }
        });
        Ok(FileServer {
            port,
            offered,
            closing,
        })
    }

    /// Serves just `path` from now on and returns its address as `host` would reach it.
    pub fn offer(&self, path: &Path, host: &str) -> Result<String, String> {
        if !path.is_file() {
            return Err("That file isn't there anymore.".into());
        }
        let mut random = [0_u8; 18];
        getrandom::fill(&mut random).map_err(|e| format!("Couldn't make a private address: {e}"))?;
        let token: String = random.iter().map(|b| format!("{b:02x}")).collect();
        // The name is only for show, but some TVs look at its ending.
        let ending: String = path
            .extension()
            .map(|e| {
                e.to_string_lossy()
                    .chars()
                    .filter(char::is_ascii_alphanumeric)
                    .collect()
            })
            .unwrap_or_default();
        *self.offered.lock().unwrap_or_else(|e| e.into_inner()) = Some((token.clone(), path.to_path_buf()));
        let here = local_address_towards(host).ok_or("This computer isn't on the TV's network.")?;
        let address = SocketAddr::new(here, self.port);
        Ok(format!("http://{address}/{token}/media.{ending}"))
    }
}

impl Drop for FileServer {
    fn drop(&mut self) {
        self.offered.lock().unwrap_or_else(|e| e.into_inner()).take();
        self.closing.store(true, Ordering::SeqCst);
        // Wake the listener so it can see it's time to go.
        let _ = TcpStream::connect(("127.0.0.1", self.port));
    }
}

/// The part of a file a `Range` header asks for, or `None` if it can't be met.
fn range(header: &str, size: u64) -> Option<(u64, u64)> {
    let spec = header.trim().strip_prefix("bytes=")?.split(',').next()?;
    let (from, to) = spec.split_once('-')?;
    let (start, end) = if from.is_empty() {
        (size.saturating_sub(to.trim().parse().ok()?), size.checked_sub(1)?)
    } else {
        let end = if to.trim().is_empty() {
            size.checked_sub(1)?
        } else {
            to.trim().parse().ok()?
        };
        (from.trim().parse().ok()?, end.min(size.checked_sub(1)?))
    };
    (start <= end).then_some((start, end))
}

fn answer(stream: TcpStream, offered: &Offered) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    stream.set_write_timeout(Some(Duration::from_secs(60)))?;
    let mut reader = BufReader::new(stream.try_clone()?).take(16 * 1024);
    let mut first = String::new();
    reader.read_line(&mut first)?;
    let mut wanted = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("range")
        {
            wanted = Some(value.trim().to_string());
        }
    }
    let mut out = stream;
    let mut words = first.split_whitespace();
    let (method, target) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
    let token = target.split('/').nth(1).unwrap_or("");
    let path = offered
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .filter(|(t, _)| t == token)
        .map(|(_, p)| p.clone());
    let refuse = |out: &mut TcpStream, status: &str| {
        write!(
            out,
            "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )
    };
    if method != "GET" && method != "HEAD" {
        return refuse(&mut out, "405 Method Not Allowed");
    }
    let Some(path) = path else {
        return refuse(&mut out, "404 Not Found");
    };
    let Ok(mut file) = File::open(&path) else {
        return refuse(&mut out, "404 Not Found");
    };
    let size = file.metadata()?.len();
    let (status, start, end) = match &wanted {
        None => ("200 OK", 0, size.saturating_sub(1)),
        Some(header) => match range(header, size) {
            Some((start, end)) => ("206 Partial Content", start, end),
            None => {
                return write!(
                    out,
                    "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{size}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
            }
        },
    };
    let length = if size == 0 { 0 } else { end - start + 1 };
    let mut head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {}\r\nContent-Length: {length}\r\nAccept-Ranges: bytes\r\n\
         Connection: close\r\ntransferMode.dlna.org: Streaming\r\n\
         contentFeatures.dlna.org: DLNA.ORG_OP=01;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000\r\n\
         Access-Control-Allow-Origin: *\r\n",
        mime_for(&path.to_string_lossy()),
    );
    if status.starts_with("206") {
        head.push_str(&format!("Content-Range: bytes {start}-{end}/{size}\r\n"));
    }
    out.write_all(format!("{head}\r\n").as_bytes())?;
    if method == "HEAD" {
        return Ok(());
    }
    file.seek(SeekFrom::Start(start))?;
    std::io::copy(&mut file.take(length), &mut out)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges() {
        assert_eq!(range("bytes=2-5", 10), Some((2, 5)));
        assert_eq!(range("bytes=7-", 10), Some((7, 9)));
        assert_eq!(range("bytes=-3", 10), Some((7, 9)));
        assert_eq!(range("bytes=0-99", 10), Some((0, 9)));
        assert_eq!(range("bytes=20-", 10), None);
        assert_eq!(range("bytes=0-", 0), None);
    }

    #[test]
    fn serves_only_the_offered_file() {
        let root = std::env::temp_dir().join(format!("fireside-serve-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("A Film.mp4");
        std::fs::write(&file, b"0123456789").unwrap();
        let server = FileServer::start().unwrap();
        let url = server.offer(&file, "127.0.0.1").unwrap();
        assert!(url.ends_with("/media.mp4") && !url.contains("Film"), "{url}");
        let wait = Duration::from_secs(5);
        assert_eq!(crate::net::get(&url, 100, wait).unwrap(), b"0123456789");
        let part = crate::net::agent(wait, true)
            .get(&url)
            .header("Range", "bytes=3-5")
            .call()
            .unwrap();
        assert_eq!(part.status().as_u16(), 206);
        assert_eq!(part.into_body().read_to_vec().unwrap(), b"345");
        let wrong = url
            .replace("/media.mp4", "")
            .rsplit_once('/')
            .unwrap()
            .0
            .to_string()
            + "/guess/media.mp4";
        assert!(crate::net::get(&wrong, 100, wait).is_err());
        // Offering another file withdraws the first.
        let other = root.join("b.mp3");
        std::fs::write(&other, b"b").unwrap();
        server.offer(&other, "127.0.0.1").unwrap();
        assert!(crate::net::get(&url, 100, wait).is_err());
        drop(server);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
