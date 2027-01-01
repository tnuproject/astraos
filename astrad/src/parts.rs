//! What this computer shows of its own parts, in lines short enough for a photo:
//! for a computer whose keyboard, mouse or network does nothing, so that nobody
//! can look for the reason in it. No address of a network card is among them.
use ground::parts;
use serde_json::{json, Value};

fn read(p: &str) -> String { std::fs::read_to_string(p).unwrap_or_default().trim().to_string() }
/// Is this the address of a network card (52:54:00:12:34:56)?
fn address(w: &str) -> bool { let w = w.trim_matches(|c: char| !c.is_ascii_hexdigit()); w.len() == 17 && w.split([':', '-']).count() == 6 && w.split([':', '-']).all(|x| x.len() == 2 && x.bytes().all(|c| c.is_ascii_hexdigit())) }
/// Without what does not belong on a photo.
fn plain(l: &str) -> String { l.chars().filter(|c| !c.is_control()).collect::<String>().split_whitespace().map(|w| if address(w) { "…" } else { w }).collect::<Vec<_>>().join(" ") }
/// What went wrong with parts whose drivers are called like this, the last `n` lines of it.
pub fn said(n: usize, about: &[&str]) -> Vec<String> { let log = std::process::Command::new("dmesg").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default(); let mut v = told(&log, about); v.drain(..v.len().saturating_sub(n)); v }
/// The lines of the kernel's log that say what went wrong with a part, and those about USB and the network.
fn kernel(log: &str) -> Vec<String> { told(log, &["usb ", "xhci_hcd", "hid-generic", "iwlwifi", "ath1", "ath9", "rtw", "rtl", "mt76", "mt79", "brcm", "b43", "wl ", "r8169", "e1000", "igc", "tg3", "bnx", "alx", "atlantic", "i915", "xe ", "amdgpu", "radeon", "nouveau", "nvidia", "NVRM", "i2c_hid", "pcieport", "nvme", "vmd ", "ahci ", "ata", "ufshcd", "snd_"]) }
fn told(log: &str, about: &[&str]) -> Vec<String> {
    let bad = ["failed", "error", "timeout", "timed out", "not accepting", "disabled", "unable", "cannot", "missing", "reset ", "Direct firmware load", "Unknown Bus Offset", "not ready", "remapped", "link down"];
    // (what is said again and again is said once: how often is what matters)
    let mut v: Vec<(String, String, u32)> = vec![]; for l in log.lines().map(|l| plain(l.split_once("] ").map_or(l, |x| x.1))).filter(|l| about.iter().any(|k| l.starts_with(k)) && bad.iter().any(|k| l.contains(k))) { let k = same(&l); match v.iter_mut().find(|x| x.0 == k) { Some(x) => x.2 += 1, None => v.push((k, l, 1)) } }
    let n = v.len(); v.into_iter().skip(n.saturating_sub(24)).map(|(_, l, n)| if n > 1 { format!("{l} ({n} times)") } else { l }).collect()
}
/// A line without what differs each time the same thing happens.
fn same(l: &str) -> String { l.split_whitespace().filter(|w| !w.bytes().any(|c| c.is_ascii_digit())).collect::<Vec<_>>().join(" ") + l.split_whitespace().nth(1).unwrap_or("") }
/// "3 h 12 min": since the start.
fn since(up: &str) -> String { let m = up.split(['.', ' ']).next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0) / 60; if m < 60 { format!("{m} min") } else { format!("{} h {} min", m / 60, m % 60) } }
pub fn look() -> Value {
    let log = std::process::Command::new("dmesg").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default(); let id = |k: &str| read(&format!("/sys/class/dmi/id/{k}")); let ids = parts::names();
    let mut v = vec![format!("astraOS {}, {}", read("/etc/os-release").lines().find_map(|l| l.strip_prefix("VERSION_ID=")).unwrap_or("").trim_matches('"'), ground::about::Base::now(std::path::Path::new("/")).name()), ["board_vendor", "board_name", "bios_version", "bios_date"].iter().map(|k| id(k)).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" "), read("/proc/cpuinfo").lines().find_map(|l| l.strip_prefix("model name")).map_or(String::new(), |l| l.trim_start_matches([' ', '\t', ':']).to_string())];
    // graphics, networks, sound, and what USB hangs on
    v.extend(parts::bus().iter().filter(|d| matches!(d.class >> 8, 2 | 3) || matches!(d.class, 0x401 | 0x403 | 0x480 | 0xc03)).map(|d| format!("{} {} {}: {}", d.at.trim_start_matches("0000:"), d.number(), parts::called(&ids, d.maker, d.id).unwrap_or_default(), if d.by.is_empty() { "no driver" } else { &d.by })));
    v.extend(crate::storage::lines(&ids));
    v.extend(parts::usb().iter().filter(|u| !u.0.starts_with("usb")).map(|u| plain(&format!("usb {} {} {}: {}", u.0, u.1, u.2, if u.3.is_empty() { "no driver".into() } else { u.3.join(", ") }))));
    let net: Vec<String> = parts::nets().iter().map(|n| format!("{} {}", if n.air { "Wi-Fi" } else { "Ethernet" }, read(&format!("/sys/class/net/{}/operstate", n.name)))).collect(); v.push(format!("network: {}", if net.is_empty() { "no card is used".into() } else { net.join(", ") })); v.push(format!("running for {}", since(&read("/proc/uptime"))));
    v.extend(kernel(&log)); v.retain(|l| !l.trim().is_empty()); v.dedup(); let battery = std::fs::read_dir("/sys/class/power_supply").into_iter().flatten().flatten().any(|e| read(&e.path().join("type").display().to_string()) == "Battery" && read(&e.path().join("scope").display().to_string()) != "Device");
    // (a computer with a battery has a keyboard of its own, on whatever it is)
    json!({ "hands": battery || parts::hands(&read("/proc/bus/input/devices")), "lines": v })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn the_log() {
        let l = "[    1.46] usb 1-5: device descriptor read/64, error -71\n[    1.5] usb 1-5: device descriptor read/64, error -71\n[    1.6] r8169 0000:03:00.0 eth0: RTL8168h, 52:54:00:12:34:56, XID 541\n[    1.7] iwlwifi 0000:02:00.0: Direct firmware load for iwlwifi-ty-a0.ucode failed with error -2\n[ 2.0] EXT4-fs error (device sda1)\n";
        let k = kernel(l); assert_eq!(k.len(), 2, "{k:?}"); assert!(k[0] == "usb 1-5: device descriptor read/64, error -71 (2 times)" && k[1].starts_with("iwlwifi")); assert_eq!(plain("eth0: 52:54:00:12:34:56, up"), "eth0: … up");
        assert_eq!(since("11530.22 1.0"), "3 h 12 min"); assert_eq!(since("59.9"), "0 min");
    }
}
