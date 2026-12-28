//! Serves episodes over HTTP on this computer, for Linux. WebKitGTK's video
//! player (GStreamer) only plays http(s), file and blob URLs, not the app's
//! media:// protocol, so `mediaUrl` in api.ts points videos here instead.
//!
//! It listens on 127.0.0.1 only, on a port the system picks, and answers only
//! paths under a token made when Telly opens, which only Telly's pages know.

use crate::backend::{Backend, Located};
use std::sync::{Arc, OnceLock};

/// The address videos are served from: "http://127.0.0.1:<port>/<token>".
static BASE: OnceLock<String> = OnceLock::new();

pub fn base() -> Option<&'static str> {
    BASE.get().map(String::as_str)
}

pub fn start(backend: Arc<Backend>) {
    let Ok(server) = tiny_http::Server::http("127.0.0.1:0") else { return };
    let Some(port) = server.server_addr().to_ip().map(|a| a.port()) else { return };
    let token = format!("{:016x}{:016x}", crate::phone::random(), crate::phone::random());
    let prefix = format!("/{token}/media");
    let _ = BASE.set(format!("http://127.0.0.1:{port}/{token}"));
    if std::env::var_os("TELLY_SAY_MEDIA").is_some() {
        eprintln!("telly media: {}", BASE.get().map(String::as_str).unwrap_or_default());
    }
    std::thread::spawn(move || {
        for request in server.incoming_requests() {
            let backend = backend.clone();
            let prefix = prefix.clone();
            std::thread::spawn(move || answer(&backend, &prefix, request));
        }
    });
}

fn header(name: &str, value: &str) -> tiny_http::Header {
    tiny_http::Header::from_bytes(name, value).expect("a valid header")
}

fn answer(backend: &Backend, prefix: &str, request: tiny_http::Request) {
    let url = request.url().to_string();
    let Some(path) = url.strip_prefix(prefix) else {
        let _ = request.respond(tiny_http::Response::empty(404));
        return;
    };
    let range = request.headers().iter().find(|h| h.field.equiv("Range")).map(|h| h.value.as_str().to_string());
    let cors = [header("Access-Control-Allow-Origin", "*"), header("Access-Control-Expose-Headers", "Content-Range, Accept-Ranges")];
    match backend.locate(path, range.as_deref()) {
        Ok(Located::File(file)) => stream(request, &file, range.as_deref(), cors),
        Ok(Located::Reply(served)) => {
            let mut r = tiny_http::Response::from_data(served.bytes)
                .with_chunked_threshold(usize::MAX)
                .with_header(header("Content-Type", served.mime))
                .with_header(header("Accept-Ranges", "bytes"));
            for h in cors {
                r = r.with_header(h);
            }
            if let Some((start, end, total)) = served.range {
                r = r.with_status_code(206).with_header(header("Content-Range", &format!("bytes {start}-{end}/{total}")));
            }
            let _ = request.respond(r);
        }
        Err(e) => {
            let _ = request.respond(tiny_http::Response::from_data(format!("{e:#}").into_bytes()).with_status_code(404));
        }
    }
}

/// Streams the whole range asked for (or the whole file) from the disk. The
/// app's media:// answers a range 4 MB at a time, which WebView2 carries on
/// from, but GStreamer takes for the end of the video.
fn stream(request: tiny_http::Request, file: &std::path::Path, range: Option<&str>, cors: [tiny_http::Header; 2]) {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(file) else {
        let _ = request.respond(tiny_http::Response::empty(404));
        return;
    };
    let total = f.metadata().map(|m| m.len()).unwrap_or(0);
    let wanted = range.and_then(|r| r.trim().strip_prefix("bytes=")).and_then(|r| {
        let (a, b) = r.split_once('-')?;
        let start: u64 = a.trim().parse().ok()?;
        let end: Option<u64> = b.trim().parse().ok();
        Some((start, end))
    });
    let mut headers = vec![header("Content-Type", crate::backend::mime_of(file)), header("Accept-Ranges", "bytes")];
    headers.extend(cors);
    let (status, start, length) = match wanted {
        Some((start, _)) if start >= total => {
            headers.push(header("Content-Range", &format!("bytes */{total}")));
            let _ = request.respond(tiny_http::Response::new(416.into(), headers, std::io::empty(), Some(0), None));
            return;
        }
        Some((start, end)) => {
            let end = end.unwrap_or(total - 1).min(total - 1);
            headers.push(header("Content-Range", &format!("bytes {start}-{end}/{total}")));
            (206, start, end - start + 1)
        }
        None => (200, 0, total),
    };
    if f.seek(SeekFrom::Start(start)).is_err() {
        let _ = request.respond(tiny_http::Response::empty(500));
        return;
    }
    let body = std::io::BufReader::with_capacity(1 << 20, f.take(length));
    // With its length said: tiny_http sends anything longer than 32 KB in chunks
    // otherwise, and GStreamer can neither seek in those nor tell how long they are.
    let _ = request.respond(tiny_http::Response::new(status.into(), headers, body, Some(length as usize), None).with_chunked_threshold(usize::MAX));
}
