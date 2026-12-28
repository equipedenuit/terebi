//! A page for your phone's browser that finds anime and has Telly on this PC
//! download it (torrents.rs), for Linux. Telly for Android only copies what
//! the PC has, so this is how you start a download away from it.
//!
//! It listens on this PC's Tailscale address alone, and answers only your
//! tailnet's devices. It passes on the few requests in `ALLOWED`, and only
//! from its own page.

use crate::backend::Backend;
use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use std::io::Read;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;
use std::time::Duration;

const PORT: u16 = 8797;
/// What the page may ask Telly for.
const ALLOWED: [&str; 8] = ["searchAnilist", "searchNyaa", "everyEpisode", "placeDownload", "download", "downloads", "pauseDownload", "removeDownload"];
/// The most a request may hold, in bytes.
const MOST: u64 = 64 * 1024;

const PAGE: &str = include_str!("remote/page.html");
const SCRIPT: &str = include_str!("remote/page.js");
const ICON: &str = include_str!("../app-icon.svg");
const POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'unsafe-inline'; img-src 'self' https://*.anilist.co; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

/// Whether `ip` is one of Tailscale's addresses (100.64.0.0/10).
fn tailnet(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    a == 100 && (64..128).contains(&b)
}

/// This PC's address on your tailnet, while Tailscale is up.
fn address() -> Option<Ipv4Addr> {
    use network_interface::{NetworkInterface, NetworkInterfaceConfig};
    NetworkInterface::show().ok()?.into_iter().filter(|i| i.name.starts_with("tailscale")).flat_map(|i| i.addr).find_map(|a| match a.ip() {
        IpAddr::V4(ip) if tailnet(ip) => Some(ip),
        _ => None,
    })
}

/// Whether `host` (a request's Host) is this PC: its address, or its name on the tailnet. Another
/// site's name that leads here isn't.
fn ours(host: &str, ip: Ipv4Addr) -> bool {
    let name = host.strip_suffix(&format!(":{PORT}")).unwrap_or(host);
    name == ip.to_string() || name.ends_with(".ts.net")
}

/// Keeps the page up while Telly is open, whenever Tailscale is.
pub fn start(backend: Arc<Backend>) {
    let run = move || loop {
        if let Some(ip) = address() {
            if let Err(e) = serve(&backend, ip) {
                eprintln!("remote: {e:#}");
            }
        }
        std::thread::sleep(Duration::from_secs(15));
    };
    std::thread::Builder::new().name("telly-remote".into()).spawn(run).ok();
}

/// Answers until this PC's address on the tailnet is another, or none.
fn serve(backend: &Arc<Backend>, ip: Ipv4Addr) -> Result<()> {
    let server = tiny_http::Server::http((ip, PORT)).map_err(|e| anyhow!("listening on {ip}:{PORT}: {e}"))?;
    loop {
        match server.recv_timeout(Duration::from_secs(30))? {
            Some(request) => {
                let backend = backend.clone();
                std::thread::spawn(move || answer(&backend, ip, request));
            }
            None if address() != Some(ip) => return Ok(()),
            None => {}
        }
    }
}

fn header(name: &str, value: &str) -> tiny_http::Header {
    tiny_http::Header::from_bytes(name, value).expect("a valid header")
}

fn answer(backend: &Arc<Backend>, ip: Ipv4Addr, mut request: tiny_http::Request) {
    let from_tailnet = matches!(request.remote_addr().map(|a| a.ip()), Some(IpAddr::V4(from)) if tailnet(from));
    let said = |name: &str| request.headers().iter().find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name)).map(|h| h.value.as_str().to_string());
    let (host, own_page) = (said("Host").unwrap_or_default(), said("X-Telly").is_some());
    let (status, mime, body) = if !from_tailnet || !ours(&host, ip) {
        (403, "text/plain", "Only your tailnet’s devices may ask.".to_string())
    } else {
        match (request.method(), request.url()) {
            (tiny_http::Method::Get, "/") => (200, "text/html; charset=utf-8", PAGE.to_string()),
            (tiny_http::Method::Get, "/page.js") => (200, "text/javascript; charset=utf-8", SCRIPT.to_string()),
            (tiny_http::Method::Get, "/icon.svg") => (200, "image/svg+xml", ICON.to_string()),
            // A browser lets another site's page send no header of its own without asking first, and that's never allowed here.
            (tiny_http::Method::Post, "/call") if own_page => {
                let mut body = Vec::new();
                let _ = request.as_reader().take(MOST).read_to_end(&mut body);
                match call(backend, &body) {
                    Ok(value) => (200, "application/json", value.to_string()),
                    Err(e) => (500, "application/json", json!({ "error": format!("{e:#}") }).to_string()),
                }
            }
            _ => (404, "text/plain", "Nothing here.".to_string()),
        }
    };
    let response = tiny_http::Response::from_data(body.into_bytes())
        .with_status_code(status)
        .with_header(header("Content-Type", mime))
        .with_header(header("Cache-Control", "no-store"))
        .with_header(header("Content-Security-Policy", POLICY))
        .with_header(header("X-Content-Type-Options", "nosniff"));
    let _ = request.respond(response);
}

fn call(backend: &Arc<Backend>, body: &[u8]) -> Result<Value> {
    let mut asked: Value = serde_json::from_slice(body)?;
    let cmd = asked["cmd"].as_str().unwrap_or_default().to_string();
    if !ALLOWED.contains(&cmd.as_str()) {
        return Err(anyhow!("This page can’t ask Telly for \"{cmd}\""));
    }
    backend.call(&cmd, asked["args"].take())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_only_the_tailnet_and_its_own_names() {
        let ip = Ipv4Addr::new(100, 100, 1, 2);
        assert!(tailnet(ip) && tailnet(Ipv4Addr::new(100, 64, 0, 1)) && tailnet(Ipv4Addr::new(100, 127, 255, 254)));
        assert!(!tailnet(Ipv4Addr::new(192, 168, 1, 2)) && !tailnet(Ipv4Addr::new(100, 128, 0, 1)) && !tailnet(Ipv4Addr::LOCALHOST));
        assert!(ours("100.100.1.2:8797", ip) && ours("pc.tail1234.ts.net:8797", ip));
        assert!(!ours("evil.example:8797", ip) && !ours("evil.example", ip) && !ours("", ip));
    }
}
