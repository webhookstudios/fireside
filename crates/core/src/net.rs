//! The little Fireside fetches over the network: channel lists someone gives the address
//! of, channel logos, and what TVs say about themselves.

use std::net::IpAddr;
use std::time::Duration;

use crate::media;

pub(crate) fn agent(timeout: Duration, follow: bool) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .user_agent("Fireside")
        .max_redirects(if follow { 5 } else { 0 })
        .max_redirects_will_error(follow)
        .build()
        .into()
}

pub fn is_web(url: &str) -> bool {
    media::scheme(url).is_some_and(|s| s.eq_ignore_ascii_case("http") || s.eq_ignore_ascii_case("https"))
}

/// The machine a web address points at, without user, port or brackets.
pub fn host(url: &str) -> Option<String> {
    let (_, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#', '\\']).next()?;
    let authority = authority.rsplit('@').next()?;
    let host = match authority.strip_prefix('[') {
        Some(inside) => inside.split(']').next()?,
        None => authority.split(':').next()?,
    };
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

/// This computer or something on its own network, going by the name or number alone.
pub fn is_private(host: &str) -> bool {
    if host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || !host.contains(['.', ':'])
    {
        return true;
    }
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => {
            ip.is_loopback() || ip.is_private() || ip.is_link_local() || ip.is_unspecified()
        }
        Ok(IpAddr::V6(ip)) => {
            let first = ip.segments()[0];
            ip.is_loopback()
                || ip.is_unspecified()
                || first & 0xfe00 == 0xfc00
                || first & 0xffc0 == 0xfe80
                || ip.to_ipv4_mapped().is_some()
        }
        Err(_) => false,
    }
}

/// `to` as seen from the page at `base`.
pub fn join(base: &str, to: &str) -> String {
    if media::scheme(to).is_some() {
        return to.to_string();
    }
    let Some((scheme, rest)) = base.split_once("://") else {
        return to.to_string();
    };
    if let Some(far) = to.strip_prefix("//") {
        return format!("{scheme}://{far}");
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    if to.starts_with('/') {
        return format!("{scheme}://{authority}{to}");
    }
    let path = rest[authority.len()..]
        .split(['?', '#'])
        .next()
        .unwrap_or_default();
    let folder = path.rfind('/').map_or("/", |i| &path[..=i]);
    format!("{scheme}://{authority}{folder}{to}")
}

fn explain(error: ureq::Error) -> String {
    match error {
        ureq::Error::StatusCode(code) => format!("the server answered with error {code}"),
        ureq::Error::BodyExceedsLimit(_) => "it's too large".into(),
        ureq::Error::Timeout(_) => "the server took too long".into(),
        ureq::Error::HostNotFound => "that server couldn't be found".into(),
        other => other.to_string(),
    }
}

/// Fetches a web address, up to `limit` bytes.
pub fn get(url: &str, limit: u64, timeout: Duration) -> Result<Vec<u8>, String> {
    if !is_web(url) {
        return Err("the address has to start with http:// or https://".into());
    }
    let mut response = agent(timeout, true).get(url).call().map_err(explain)?;
    response
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(explain)
}

/// Like [`get`], but every address along the way, redirects included, has to pass
/// `allowed`.
pub fn get_checked(
    url: &str,
    limit: u64,
    timeout: Duration,
    allowed: impl Fn(&str) -> bool,
) -> Result<Vec<u8>, String> {
    let agent = agent(timeout, false);
    let mut url = url.to_string();
    for _ in 0..4 {
        if !is_web(&url) || !allowed(&url) {
            return Err("that address isn't fetched".into());
        }
        let mut response = agent.get(&url).call().map_err(explain)?;
        if response.status().is_redirection() {
            let to = response.headers().get("location").and_then(|v| v.to_str().ok());
            url = join(&url, to.ok_or("a redirect led nowhere")?);
            continue;
        }
        return response
            .body_mut()
            .with_config()
            .limit(limit)
            .read_to_vec()
            .map_err(explain);
    }
    Err("too many redirects".into())
}

/// A pretend web server for tests: answers each request with what `reply` returns.
#[cfg(test)]
pub(crate) mod testserver {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;

    /// Returns the server's address, such as `http://127.0.0.1:1234`.
    pub fn serve(
        reply: impl Fn(&str, &str) -> (u16, Vec<(String, String)>, Vec<u8>) + Send + 'static,
    ) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(stream);
                let mut first = String::new();
                let mut length = 0;
                let mut headers = String::new();
                let _ = reader.read_line(&mut first);
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    if let Some((k, v)) = line.split_once(':')
                        && k.eq_ignore_ascii_case("content-length")
                    {
                        length = v.trim().parse().unwrap_or(0);
                    }
                    headers.push_str(&line);
                }
                let mut body = vec![0; length];
                let _ = reader.read_exact(&mut body);
                let request = format!("{first}{headers}\r\n{}", String::from_utf8_lossy(&body));
                let path = first.split_whitespace().nth(1).unwrap_or("/");
                let (status, extra, content) = reply(path, &request);
                let mut head = format!(
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n",
                    content.len()
                );
                for (k, v) in extra {
                    head.push_str(&format!("{k}: {v}\r\n"));
                }
                let mut stream = reader.into_inner();
                let _ = stream.write_all(format!("{head}\r\n").as_bytes());
                let _ = stream.write_all(&content);
            }
        });
        address
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_hosts_and_knows_private_ones() {
        assert_eq!(
            host("http://user:pw@TV.Example.org:80/x").as_deref(),
            Some("tv.example.org")
        );
        assert_eq!(host("http://[::1]:9/").as_deref(), Some("::1"));
        for private in [
            "localhost",
            "127.0.0.1",
            "192.168.1.4",
            "10.0.0.2",
            "::1",
            "fd00::2",
            "printer.local",
            "router",
        ] {
            assert!(is_private(private), "{private}");
        }
        for public in ["example.org", "93.184.216.34", "2606:4700::1"] {
            assert!(!is_private(public), "{public}");
        }
    }

    #[test]
    fn joins_addresses() {
        let base = "http://tv:80/desc/device.xml?x=1";
        assert_eq!(join(base, "/ctl"), "http://tv:80/ctl");
        assert_eq!(join(base, "ctl/a"), "http://tv:80/desc/ctl/a");
        assert_eq!(join("http://tv", "ctl"), "http://tv/ctl");
        assert_eq!(join(base, "https://b/c"), "https://b/c");
        assert_eq!(join(base, "//b/c"), "http://b/c");
    }

    #[test]
    fn fetches_with_limits_and_checks_redirects() {
        let server = testserver::serve(|path, _| match path {
            "/hello" => (200, vec![], b"hello".to_vec()),
            "/moved" => (302, vec![("Location".into(), "/hello".into())], vec![]),
            "/away" => (
                302,
                vec![("Location".into(), "http://example.invalid/x".into())],
                vec![],
            ),
            _ => (404, vec![], vec![]),
        });
        let wait = Duration::from_secs(5);
        assert_eq!(get(&format!("{server}/moved"), 100, wait).unwrap(), b"hello");
        assert!(get(&format!("{server}/hello"), 3, wait).is_err());
        assert!(
            get(&format!("{server}/nothing"), 100, wait)
                .unwrap_err()
                .contains("404")
        );
        let here = |u: &str| host(u).as_deref() == Some("127.0.0.1");
        assert_eq!(
            get_checked(&format!("{server}/moved"), 100, wait, here).unwrap(),
            b"hello"
        );
        assert!(get_checked(&format!("{server}/away"), 100, wait, here).is_err());
        assert!(get("file:///etc/hostname", 100, wait).is_err());
    }
}
