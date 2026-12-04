//! A minimal HTTP/1.1 client over [`std::net::TcpStream`].
//!
//! Used for webhook delivery and by the `valkyr review` CLI. It speaks plain
//! `http://` only, one request per connection (`Connection: close`), with
//! connect, read and write timeouts. There is no TLS: to reach an `https://`
//! receiver, run a local relay or reverse proxy and point the URL at it.

use std::fmt;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

/// Largest response body read.
pub const MAX_RESPONSE_BYTES: usize = 16 * 1024 * 1024;

/// A parsed `http://` URL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HttpUrl {
    /// Host name or address (IPv6 without brackets).
    pub host: String,
    /// Port, 80 when absent.
    pub port: u16,
    /// Path and query, starting with `/`.
    pub path: String,
    /// Value of the `Host` header.
    pub host_header: String,
}

/// Client errors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HttpError {
    /// The URL is not a supported `http://` URL.
    BadUrl(String),
    /// Connection, read or write failure (including timeouts).
    Io(String),
    /// The response could not be parsed.
    BadResponse(String),
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HttpError::BadUrl(m) => write!(f, "bad url: {m}"),
            HttpError::Io(m) => write!(f, "network error: {m}"),
            HttpError::BadResponse(m) => write!(f, "bad response: {m}"),
        }
    }
}

impl std::error::Error for HttpError {}

/// Parses an `http://host[:port][/path]` URL.
///
/// # Errors
/// Other schemes (including `https://`), user info, empty hosts, bad ports.
pub fn parse_http_url(url: &str) -> Result<HttpUrl, HttpError> {
    let rest = url.strip_prefix("http://").ok_or_else(|| {
        if url.starts_with("https://") {
            HttpError::BadUrl(
                "https is not supported natively; use an http:// relay or reverse proxy".into(),
            )
        } else {
            HttpError::BadUrl(format!("'{url}' is not an http:// URL"))
        }
    })?;
    let (authority, path) = match rest.find(['/', '?']) {
        Some(i) if rest.as_bytes()[i] == b'/' => (&rest[..i], rest[i..].to_string()),
        Some(i) => (&rest[..i], format!("/{}", &rest[i..])),
        None => (rest, "/".to_string()),
    };
    if authority.contains('@') {
        return Err(HttpError::BadUrl(
            "user info in URLs is not supported".into(),
        ));
    }
    if path.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(HttpError::BadUrl("path contains whitespace".into()));
    }
    let (host, port) = if let Some(v6) = authority.strip_prefix('[') {
        let end = v6
            .find(']')
            .ok_or_else(|| HttpError::BadUrl("unclosed [".into()))?;
        let host = &v6[..end];
        let after = &v6[end + 1..];
        let port = match after.strip_prefix(':') {
            Some(p) => p
                .parse()
                .map_err(|_| HttpError::BadUrl("bad port".into()))?,
            None if after.is_empty() => 80,
            None => return Err(HttpError::BadUrl("bad authority".into())),
        };
        (host.to_string(), port)
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) => (
                h.to_string(),
                p.parse()
                    .map_err(|_| HttpError::BadUrl("bad port".into()))?,
            ),
            None => (authority.to_string(), 80),
        }
    };
    if host.is_empty() {
        return Err(HttpError::BadUrl("empty host".into()));
    }
    if port == 0 {
        return Err(HttpError::BadUrl("port 0".into()));
    }
    Ok(HttpUrl {
        host,
        port,
        path,
        host_header: authority.to_string(),
    })
}

/// A response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HttpResponse {
    /// Status code.
    pub status: u16,
    /// Headers in received order, names lowercased.
    pub headers: Vec<(String, String)>,
    /// Body (chunked encoding removed).
    pub body: Vec<u8>,
}

impl HttpResponse {
    /// Body as UTF-8 text (lossy).
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

fn io(e: std::io::Error) -> HttpError {
    HttpError::Io(e.to_string())
}

/// Sends one request and reads the whole response.
///
/// # Errors
/// Bad URL, network failures and timeouts, unparsable responses.
pub fn request(
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: &[u8],
    timeout: Duration,
) -> Result<HttpResponse, HttpError> {
    let u = parse_http_url(url)?;
    let addrs: Vec<_> = (u.host.as_str(), u.port)
        .to_socket_addrs()
        .map_err(io)?
        .collect();
    let mut last = HttpError::Io(format!("{} did not resolve", u.host));
    let mut stream = None;
    for a in addrs {
        match TcpStream::connect_timeout(&a, timeout) {
            Ok(s) => {
                stream = Some(s);
                break;
            }
            Err(e) => last = io(e),
        }
    }
    let mut stream = stream.ok_or(last)?;
    stream.set_read_timeout(Some(timeout)).map_err(io)?;
    stream.set_write_timeout(Some(timeout)).map_err(io)?;
    let _ = stream.set_nodelay(true);

    let mut head = format!(
        "{method} {} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nUser-Agent: valkyr/{}\r\n",
        u.path,
        u.host_header,
        crate::VERSION
    );
    for (k, v) in headers {
        if k.contains(['\r', '\n', ':']) || v.contains(['\r', '\n']) {
            return Err(HttpError::BadUrl("header contains a line break".into()));
        }
        head.push_str(k);
        head.push_str(": ");
        head.push_str(v);
        head.push_str("\r\n");
    }
    if !body.is_empty() || method != "GET" {
        head.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes()).map_err(io)?;
    stream.write_all(body).map_err(io)?;
    stream.flush().map_err(io)?;
    read_response(BufReader::new(stream), method == "HEAD")
}

fn read_line<R: BufRead>(r: &mut R) -> Result<String, HttpError> {
    let mut buf = Vec::new();
    let n = r
        .by_ref()
        .take(16 * 1024)
        .read_until(b'\n', &mut buf)
        .map_err(io)?;
    if n == 0 {
        return Err(HttpError::BadResponse("connection closed early".into()));
    }
    while buf.last().is_some_and(|b| *b == b'\n' || *b == b'\r') {
        buf.pop();
    }
    String::from_utf8(buf).map_err(|_| HttpError::BadResponse("non UTF-8 header".into()))
}

fn read_response<R: BufRead>(mut r: R, head_only: bool) -> Result<HttpResponse, HttpError> {
    let status_line = read_line(&mut r)?;
    let mut parts = status_line.split_whitespace();
    let version = parts.next().unwrap_or("");
    if !version.starts_with("HTTP/1.") {
        return Err(HttpError::BadResponse(format!(
            "unexpected status line '{status_line}'"
        )));
    }
    let status: u16 = parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| HttpError::BadResponse("bad status code".into()))?;
    let mut headers = Vec::new();
    loop {
        let line = read_line(&mut r)?;
        if line.is_empty() {
            break;
        }
        if headers.len() > 200 {
            return Err(HttpError::BadResponse("too many headers".into()));
        }
        if let Some((k, v)) = line.split_once(':') {
            headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
        }
    }
    let get = |name: &str| {
        headers
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    };
    let mut body = Vec::new();
    if head_only || status == 204 || status == 304 || (100..200).contains(&status) {
        return Ok(HttpResponse {
            status,
            headers,
            body,
        });
    }
    if get("transfer-encoding").is_some_and(|v| v.to_ascii_lowercase().contains("chunked")) {
        loop {
            let line = read_line(&mut r)?;
            let size_str = line.split(';').next().unwrap_or("").trim();
            let size = usize::from_str_radix(size_str, 16)
                .map_err(|_| HttpError::BadResponse("bad chunk size".into()))?;
            if size == 0 {
                // Trailers until the empty line.
                while !read_line(&mut r).unwrap_or_default().is_empty() {}
                break;
            }
            if body.len() + size > MAX_RESPONSE_BYTES {
                return Err(HttpError::BadResponse("response too large".into()));
            }
            let start = body.len();
            body.resize(start + size, 0);
            r.read_exact(&mut body[start..]).map_err(io)?;
            let _ = read_line(&mut r)?;
        }
    } else if let Some(len) = get("content-length") {
        let len: usize = len
            .parse()
            .map_err(|_| HttpError::BadResponse("bad content-length".into()))?;
        if len > MAX_RESPONSE_BYTES {
            return Err(HttpError::BadResponse("response too large".into()));
        }
        body.resize(len, 0);
        r.read_exact(&mut body).map_err(io)?;
    } else {
        r.take(MAX_RESPONSE_BYTES as u64 + 1)
            .read_to_end(&mut body)
            .map_err(io)?;
        if body.len() > MAX_RESPONSE_BYTES {
            return Err(HttpError::BadResponse("response too large".into()));
        }
    }
    Ok(HttpResponse {
        status,
        headers,
        body,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_urls() {
        let u = parse_http_url("http://127.0.0.1:9000/hook?x=1").unwrap();
        assert_eq!(
            (u.host.as_str(), u.port, u.path.as_str()),
            ("127.0.0.1", 9000, "/hook?x=1")
        );
        let u = parse_http_url("http://example.com").unwrap();
        assert_eq!(
            (u.port, u.path.as_str(), u.host_header.as_str()),
            (80, "/", "example.com")
        );
        let u = parse_http_url("http://[::1]:81/a").unwrap();
        assert_eq!((u.host.as_str(), u.port), ("::1", 81));
        let u = parse_http_url("http://h?q").unwrap();
        assert_eq!(u.path, "/?q");
        for bad in [
            "https://example.com/",
            "ftp://x",
            "http://",
            "http://:80/",
            "http://h:x/",
            "http://u@h/",
            "http://h:0/",
            "http://h/a b",
        ] {
            assert!(parse_http_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn reads_bodies() {
        let raw = b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nX-A: b\r\n\r\nhelloEXTRA";
        let r = read_response(&raw[..], false).unwrap();
        assert_eq!((r.status, r.text().as_str()), (200, "hello"));
        assert_eq!(r.headers[1], ("x-a".to_string(), "b".to_string()));
        let raw = b"HTTP/1.1 500 X\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n2;x\r\nde\r\n0\r\n\r\n";
        let r = read_response(&raw[..], false).unwrap();
        assert_eq!((r.status, r.text().as_str()), (500, "abcde"));
        let raw = b"HTTP/1.0 404 Not Found\r\n\r\nrest of body";
        let r = read_response(&raw[..], false).unwrap();
        assert_eq!((r.status, r.text().as_str()), (404, "rest of body"));
        assert!(read_response(&b"SSH-2.0\r\n\r\n"[..], false).is_err());
        assert!(read_response(&b""[..], false).is_err());
    }
}
