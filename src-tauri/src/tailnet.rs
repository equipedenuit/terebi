//! Whether a device that asks something of this PC is its owner's own, by
//! Tailscale: it's signed in to the same account. Such a device needs no code.
//!
//! Who a device belongs to is asked of Tailscale on this PC (`tailscale
//! whois`), by the address the request came from, which no one outside the
//! tailnet can answer from. A device shared by someone else, or a tagged one,
//! isn't yours.

use serde_json::Value;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long an answer is kept.
const KEPT: Duration = Duration::from_secs(60);

/// Whether `ip` is one of Tailscale's addresses (100.64.0.0/10).
fn tailnet(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    a == 100 && (64..128).contains(&b)
}

/// This PC's address on the tailnet, while Tailscale is connected.
pub fn address() -> Option<Ipv4Addr> {
    #[cfg(not(target_os = "android"))]
    {
        use network_interface::{NetworkInterface, NetworkInterfaceConfig};
        NetworkInterface::show().ok()?.into_iter().filter(|i| i.name.to_lowercase().starts_with("tailscale")).flat_map(|i| i.addr).find_map(|a| match a.ip() {
            IpAddr::V4(ip) if tailnet(ip) => Some(ip),
            _ => None,
        })
    }
    #[cfg(target_os = "android")]
    None
}

/// Whether a request's Host names this PC: an address, or a name on the
/// tailnet. A website's own name that leads here doesn't, so a page open in a
/// browser on one of your devices can't ask for anything.
pub fn own_host(host: &str) -> bool {
    let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
    name.parse::<Ipv4Addr>().is_ok() || name.ends_with(".ts.net") || (!name.is_empty() && !name.contains(['.', ':', '[']))
}

fn ask(args: &[&str]) -> Option<Value> {
    let out = Command::new("tailscale").args(args).output().ok()?;
    out.status.success().then(|| serde_json::from_slice(&out.stdout).ok()).flatten()
}

/// Whether what `tailscale whois` said of a device makes it the same owner's as this PC (`status`).
fn same_owner(status: &Value, whois: &Value) -> bool {
    let untagged = |node: &Value| node["Tags"].as_array().is_none_or(Vec::is_empty);
    let (mine, theirs) = (status["Self"]["UserID"].as_i64(), whois["UserProfile"]["ID"].as_i64());
    mine.is_some_and(|id| id > 0) && mine == theirs && untagged(&status["Self"]) && untagged(&whois["Node"])
}

/// Whether the device at `from` is signed in to the same Tailscale account as this PC.
pub fn own_device(from: IpAddr) -> bool {
    static KNOWN: Mutex<Option<HashMap<IpAddr, (bool, Instant)>>> = Mutex::new(None);
    if !matches!(from, IpAddr::V4(ip) if tailnet(ip)) {
        return false;
    }
    let known = |m: &Option<HashMap<IpAddr, (bool, Instant)>>| m.as_ref()?.get(&from).filter(|(_, at)| at.elapsed() < KEPT).map(|(own, _)| *own);
    if let Some(own) = known(&KNOWN.lock().unwrap_or_else(|e| e.into_inner())) {
        return own;
    }
    let own = match (ask(&["status", "--json", "--peers=false"]), ask(&["whois", "--json", &from.to_string()])) {
        (Some(status), Some(whois)) => same_owner(&status, &whois),
        // Tailscale didn't answer: not kept, as it may in a moment.
        _ => return false,
    };
    KNOWN.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(from, (own, Instant::now()));
    own
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_the_same_account_s_own_devices_are_let_in() {
        let me = json!({ "Self": { "UserID": 7 } });
        let device = |id: i64, tags: Value| json!({ "Node": { "Tags": tags }, "UserProfile": { "ID": id } });
        assert!(same_owner(&me, &device(7, Value::Null)));
        assert!(!same_owner(&me, &device(8, Value::Null)), "someone else's, shared into the tailnet");
        assert!(!same_owner(&me, &device(7, json!(["tag:server"]))));
        assert!(!same_owner(&json!({ "Self": { "UserID": 7, "Tags": ["tag:server"] } }), &device(7, Value::Null)));
        assert!(!same_owner(&json!({}), &json!({})), "Tailscale said nothing");
        assert!(!own_device("192.168.1.4".parse().unwrap()) && !own_device("127.0.0.1".parse().unwrap()));
    }

    #[test]
    fn a_website_s_name_isnt_this_pc_s() {
        for host in ["100.100.1.2:8775", "192.168.1.4:8775", "pc:8775", "pc.tail1234.ts.net:8775"] {
            assert!(own_host(host), "{host}");
        }
        for host in ["", "evil.example:8775", "evil.example", "100.100.1.2.evil.example:8775"] {
            assert!(!own_host(host), "{host}");
        }
    }
}
