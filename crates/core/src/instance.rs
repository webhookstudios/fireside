//! Keeping to one window: a second start hands what it was asked to open to the first,
//! over a connection only this computer can make, proved by a secret only this person's
//! files hold.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};

const WAIT: Duration = Duration::from_secs(2);
const MAX_MESSAGE: u64 = 256 * 1024;

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Note {
    port: u16,
    token: String,
}

#[derive(Serialize, Deserialize)]
struct Message {
    token: String,
    open: Vec<String>,
}

type Wake = Arc<Mutex<Option<Box<dyn Fn() + Send>>>>;

/// The first window's ear for later starts.
pub struct Listener {
    file: PathBuf,
    token: String,
    requests: Receiver<Vec<String>>,
    wake: Wake,
}

pub enum Start {
    /// No other window: this is it. `None` when listening couldn't be set up.
    First(Option<Listener>),
    /// A window that was already open took the request.
    HandedOver,
}

fn secret() -> Option<String> {
    let mut bytes = [0_u8; 24];
    getrandom::fill(&mut bytes).ok()?;
    Some(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn hand_over(note: &Note, open: &[String]) -> bool {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, note.port));
    let Ok(mut stream) = TcpStream::connect_timeout(&address, WAIT) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(WAIT));
    let _ = stream.set_write_timeout(Some(WAIT));
    let message = Message {
        token: note.token.clone(),
        open: open.to_vec(),
    };
    let Ok(mut line) = serde_json::to_vec(&message) else {
        return false;
    };
    line.push(b'\n');
    if stream.write_all(&line).is_err() {
        return false;
    }
    let mut answer = String::new();
    BufReader::new(stream).take(64).read_line(&mut answer).is_ok() && answer.trim() == note.token
}

/// Written so that only this person can read it.
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let _ = fs::remove_file(path);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(bytes)
}

fn listen(file: &Path) -> Option<Listener> {
    let socket = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).ok()?;
    let token = secret()?;
    let note = Note {
        port: socket.local_addr().ok()?.port(),
        token: token.clone(),
    };
    write_private(file, &serde_json::to_vec(&note).ok()?).ok()?;
    let (sender, requests) = channel();
    let wake: Wake = Arc::default();
    let (expected, waker) = (token.clone(), wake.clone());
    std::thread::spawn(move || {
        for stream in socket.incoming().flatten() {
            let _ = receive(stream, &expected, &sender, &waker);
        }
    });
    Some(Listener {
        file: file.to_path_buf(),
        token,
        requests,
        wake,
    })
}

fn receive(stream: TcpStream, token: &str, sender: &Sender<Vec<String>>, wake: &Wake) -> Option<()> {
    stream.set_read_timeout(Some(WAIT)).ok()?;
    stream.set_write_timeout(Some(WAIT)).ok()?;
    let mut line = String::new();
    BufReader::new(stream.try_clone().ok()?)
        .take(MAX_MESSAGE)
        .read_line(&mut line)
        .ok()?;
    let message: Message = serde_json::from_str(&line).ok()?;
    if message.token != token {
        return None;
    }
    sender.send(message.open).ok()?;
    if let Some(wake) = wake.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        wake();
    }
    let mut stream = stream;
    writeln!(stream, "{token}").ok()
}

/// Hands `open` to a window already running, or becomes the one that listens. `file` is
/// where the two find each other.
pub fn claim(file: &Path, open: &[String]) -> Start {
    if let Ok(text) = fs::read(file)
        && let Ok(note) = serde_json::from_slice::<Note>(&text)
        && hand_over(&note, open)
    {
        return Start::HandedOver;
    }
    Start::First(listen(file))
}

impl Listener {
    /// `wake` is called when a request arrives.
    pub fn on_request(&self, wake: impl Fn() + Send + 'static) {
        *self.wake.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(wake));
    }

    /// What the next later start asked to open; empty if it only wanted the window.
    pub fn request(&self) -> Option<Vec<String>> {
        self.requests.try_recv().ok()
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        // Only remove the note if it is still ours.
        let ours = fs::read(&self.file)
            .ok()
            .and_then(|t| serde_json::from_slice::<Note>(&t).ok())
            .is_some_and(|n| n.token == self.token);
        if ours {
            let _ = fs::remove_file(&self.file);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_start_hands_over_to_the_first() {
        let root = std::env::temp_dir().join(format!("fireside-instance-{}", std::process::id()));
        let file = root.join("instance.json");
        let Start::First(Some(first)) = claim(&file, &[]) else {
            panic!("nothing was running")
        };
        assert!(matches!(claim(&file, &["/a film.mp4".into()]), Start::HandedOver));
        assert_eq!(first.request(), Some(vec!["/a film.mp4".to_string()]));
        assert_eq!(first.request(), None);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
        }
        // Someone without the secret is ignored.
        let note: Note = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        assert!(!hand_over(
            &Note {
                port: note.port,
                token: "guess".into()
            },
            &["/x".into()]
        ));
        assert_eq!(first.request(), None);
        drop(first);
        assert!(!file.exists());
        // A note left behind by a crash doesn't stop the next start.
        fs::write(&file, br#"{"port":9,"token":"old"}"#).unwrap();
        assert!(matches!(claim(&file, &[]), Start::First(Some(_))));
        fs::remove_dir_all(&root).unwrap();
    }
}
