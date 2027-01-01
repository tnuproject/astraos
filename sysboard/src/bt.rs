//! Bluetooth: BlueZ, the service of Linux, over the bus of the system. What is
//! near is looked for only while somebody looks at the list; whether it was
//! switched off is kept, for BlueZ switches it on with every start.
use crate::host::{Dev, Reply};
use bus::{Bus, Msg, CALL, SIGNAL, V};
use serde_json::json;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const BLUEZ: &str = "org.bluez";
const RADIO: &str = "org.bluez.Adapter1";
const DEVICE: &str = "org.bluez.Device1";
const PROPS: &str = "org.freedesktop.DBus.Properties";
/// Where we answer what BlueZ asks while two devices get to know each other.
const AGENT: &str = "/it/astraos/bluetooth";

/// Something has changed since it was last looked at.
static NEWS: AtomicBool = AtomicBool::new(true);
/// Until when somebody looks at the list (seconds since 1970).
static LOOKED: AtomicU64 = AtomicU64::new(0);
static LINE: Mutex<Option<Line>> = Mutex::new(None);
/// Where a number goes that a person has to see; and who waits for their word.
static TELL: Mutex<Option<Sender<Reply>>> = Mutex::new(None);
static WAITS: Mutex<Option<Sender<bool>>> = Mutex::new(None);
/// The device that we have asked to know us.
static OURS: Mutex<String> = Mutex::new(String::new());
struct Line { bus: Bus, open: std::sync::Arc<AtomicBool>, seeks: bool }

fn hold<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
pub fn tell(tx: Sender<Reply>) { *hold(&TELL) = Some(tx); }
/// Somebody has the list open: for a while devices are looked for, and we can be seen.
pub fn watch() { if LOOKED.swap(now() + 12, SeqCst) < now() { NEWS.store(true, SeqCst); } }
pub fn news() -> bool { NEWS.load(SeqCst) }
/// What a person said to "is this the number?".
pub fn said(yes: bool) { if let Some(t) = hold(&WAITS).take() { let _ = t.send(yes); } }

fn line() -> Option<Bus> {
    let mut l = hold(&LINE); if let Some(x) = &*l { if x.open.load(SeqCst) { return Some(x.bus.clone()); } } *l = None;
    let (b, rx) = Bus::system().ok()?; let open = std::sync::Arc::new(AtomicBool::new(true)); let (o, me) = (open.clone(), b.clone());
    std::thread::Builder::new().name("bluetooth".into()).spawn(move || { for m in rx { if m.kind == CALL { let b = me.clone(); std::thread::spawn(move || asked(&b, &m)); } else if m.kind == SIGNAL { NEWS.store(true, SeqCst); if m.name == "NameOwnerChanged" && m.arg(0).str() == BLUEZ && !m.arg(2).str().is_empty() { let b = me.clone(); std::thread::spawn(move || agent(&b)); } } } o.store(false, SeqCst); NEWS.store(true, SeqCst); }).ok()?;
    let _ = b.hear("type='signal',sender='org.bluez',interface='org.freedesktop.DBus.ObjectManager'"); let _ = b.hear("type='signal',sender='org.bluez',interface='org.freedesktop.DBus.Properties'"); let _ = b.hear("type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.bluez'");
    agent(&b); *l = Some(Line { bus: b.clone(), open, seeks: false }); Some(b)
}
fn agent(b: &Bus) { if b.owner(BLUEZ).is_none() { return; } let m = "org.bluez.AgentManager1"; let _ = b.call(BLUEZ, "/org/bluez", m, "RegisterAgent", vec![V::O(AGENT.into()), "KeyboardDisplay".into()]); let _ = b.call(BLUEZ, "/org/bluez", m, "RequestDefaultAgent", vec![V::O(AGENT.into())]); }

/// Shows a number, and asks about it where that is wanted.
fn show(name: &str, code: &str, ask: bool) { if let Some(t) = &*hold(&TELL) { let _ = t.send((0, 29, Ok(json!({ "name": name, "code": code, "ask": ask })))); crate::wake(); } }
fn number() -> u32 { let mut b = [0u8; 4]; let _ = std::fs::File::open("/dev/urandom").and_then(|mut f| std::io::Read::read_exact(&mut f, &mut b)); u32::from_le_bytes(b) % 1_000_000 }
/// BlueZ wants to know something of us.
fn asked(b: &Bus, m: &Msg) {
    if m.path != AGENT || m.face != "org.bluez.Agent1" { return b.refuse(m, "org.freedesktop.DBus.Error.UnknownMethod", "there is nothing here"); }
    let at = m.arg(0).str().to_string(); let d = b.all(BLUEZ, &at, DEVICE); let g = |k: &str| d.as_ref().and_then(|d| d.at(k)); let name = g("Alias").map_or(String::new(), |v| v.str().to_string()); let ours = !at.is_empty() && *hold(&OURS) == at; let no = || b.refuse(m, "org.bluez.Error.Rejected", "no");
    match m.name.as_str() {
        "Release" => b.answer(m, vec![]), "Cancel" => { said(false); b.answer(m, vec![]) }
        // (what we know may use what it has; what has asked by itself is asked about)
        "AuthorizeService" => if g("Paired").and_then(|v| v.yes()) == Some(true) { b.answer(m, vec![]) } else { no() },
        "DisplayPinCode" => { show(&name, m.arg(1).str(), false); b.answer(m, vec![]) } "DisplayPasskey" => { if m.arg(2).num() == Some(0.0) { show(&name, &format!("{:06}", m.arg(1).num().unwrap_or(0.0) as u32), false); } b.answer(m, vec![]) }
        // an old device: a keyboard types what we show, all others have a number that never changes
        "RequestPinCode" => if !ours { no() } else if g("Icon").is_some_and(|i| i.str().contains("keyboard")) { let c = format!("{:06}", number()); show(&name, &c, false); b.answer(m, vec![c.as_str().into()]) } else { b.answer(m, vec!["0000".into()]) },
        "RequestConfirmation" | "RequestAuthorization" => {
            // (without a number there is nothing to compare: who has begun it here has said yes already)
            if ours && m.name == "RequestAuthorization" { return b.answer(m, vec![]); } if !ours && LOOKED.load(SeqCst) < now() { return no(); }
            let (tx, rx) = channel(); *hold(&WAITS) = Some(tx); show(&name, &if m.name == "RequestConfirmation" { format!("{:06}", m.arg(1).num().unwrap_or(0.0) as u32) } else { String::new() }, true);
            if rx.recv_timeout(Duration::from_secs(50)) == Ok(true) { b.answer(m, vec![]); set(b, &at, DEVICE, "Trusted", V::B(true)); } else { no() }
        }
        _ => no(),
    }
}
fn set(b: &Bus, at: &str, face: &str, k: &str, v: V) -> bool { b.call_for(BLUEZ, at, PROPS, "Set", vec![face.into(), k.into(), bus::any(v)], 12).is_ok() }
/// All that BlueZ knows, by where it is.
fn things(b: &Bus) -> Vec<(String, V)> { match b.call(BLUEZ, "/", "org.freedesktop.DBus.ObjectManager", "GetManagedObjects", vec![]) { Ok(l) => l.first().map_or(vec![], |l| l.pairs().map(|(k, v)| (k.to_string(), v.clone())).collect()), Err(_) => vec![] } }
fn radio(l: &[(String, V)]) -> Option<(&str, &V)> { let mut r: Vec<(&str, &V)> = l.iter().filter_map(|(p, v)| Some((p.as_str(), v.at(RADIO)?))).collect(); r.sort_by_key(|r| r.0); r.into_iter().next() }
fn kind(i: &str) -> &str { match i { "input-gaming" => "game", i => i } }
fn devices(l: &[(String, V)], of: &str) -> Vec<Dev> {
    let mut v: Vec<Dev> = l.iter().filter(|(p, _)| p.starts_with(of)).filter_map(|(_, v)| { let d = v.at(DEVICE)?; let s = |k: &str| d.at(k).map_or(String::new(), |v| v.str().to_string()); let y = |k: &str| d.at(k).and_then(|v| v.yes()) == Some(true); let paired = y("Paired") || y("Bonded");
        Some(Dev { mac: s("Address"), name: if paired || d.at("Name").is_some() { s("Alias") } else { String::new() }, kind: kind(&s("Icon")).into(), paired, on: y("Connected"), battery: v.at("org.bluez.Battery1").and_then(|b| b.at("Percentage")?.num()).map(|n| n as u8) }) }).filter(|d| d.paired || !d.name.is_empty()).collect();
    v.sort_by(|a, b| (!a.paired, a.name.to_lowercase(), &a.mac).cmp(&(!b.paired, b.name.to_lowercase(), &b.mac))); v
}
fn off() -> std::path::PathBuf { crate::conf::dir().join("bluetooth-off") }
/// (is there a radio, is it on, devices)
pub fn look() -> (bool, bool, Vec<Dev>) {
    let none = (false, false, vec![]); NEWS.store(false, SeqCst); if !["/sys/class/bluetooth", "/run/tnu-btd.ready"].iter().any(|p| std::path::Path::new(p).exists()) { return none; } let Some(b) = line() else { return none }; let l = things(&b); let Some((at, r)) = radio(&l) else { return none };
    let mut on = r.at("Powered").and_then(|v| v.yes()) == Some(true); if on && off().exists() { on = !set(&b, at, RADIO, "Powered", V::B(false)); }
    let want = on && LOOKED.load(SeqCst) > now(); let had = hold(&LINE).as_ref().is_some_and(|l| l.seeks);
    if want != had { if b.call(BLUEZ, at, RADIO, if want { "StartDiscovery" } else { "StopDiscovery" }, vec![]).is_ok() || !want { if let Some(l) = &mut *hold(&LINE) { l.seeks = want; } } if on { set(&b, at, RADIO, "Discoverable", V::B(want)); } }
    (true, on, if on { devices(&l, at) } else { vec![] })
}
pub fn power(on: bool) {
    if on { let _ = std::fs::remove_file(off()); let _ = std::process::Command::new("rfkill").args(["unblock", "bluetooth"]).stderr(std::process::Stdio::null()).status(); } else { let _ = std::fs::create_dir_all(crate::conf::dir()); let _ = std::fs::write(off(), ""); }
    let Some(b) = line() else { return }; let l = things(&b); if let Some((at, _)) = radio(&l) { set(&b, at, RADIO, "Powered", V::B(on)); if on { set(&b, at, RADIO, "Alias", std::fs::read_to_string("/etc/hostname").unwrap_or_default().trim().into()); } }
}
/// Connects a device (and gets to know it first), or lets it go.
pub fn join(mac: &str, on: bool) -> Result<(), String> {
    let b = line().ok_or("no bus")?; let l = things(&b); let (at, d) = l.iter().find_map(|(p, v)| { let d = v.at(DEVICE)?; (d.at("Address")?.str() == mac).then_some((p, d)) }).ok_or("The device is no longer near")?; if !on { return b.call_for(BLUEZ, at, DEVICE, "Disconnect", vec![], 20).map(|_| ()); }
    if d.at("Paired").and_then(|v| v.yes()) != Some(true) { *hold(&OURS) = at.clone(); let r = b.call_for(BLUEZ, at, DEVICE, "Pair", vec![], 75); hold(&OURS).clear(); if let Err(e) = r { if !e.contains("AlreadyExists") { return Err(e); } } }
    set(&b, at, DEVICE, "Trusted", V::B(true)); b.call_for(BLUEZ, at, DEVICE, "Connect", vec![], 40).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn some(v: Vec<(&str, V)>) -> V { V::A("{sa{sv}}".into(), v.into_iter().map(|(k, v)| V::E(Box::new(k.into()), Box::new(v))).collect()) }
    #[test] fn what_bluez_knows() {
        let l = vec![("/org/bluez/hci0".to_string(), some(vec![(RADIO, bus::dict(vec![("Powered", V::B(true))]))])),
            ("/org/bluez/hci0/dev_1".to_string(), some(vec![(DEVICE, bus::dict(vec![("Address", "11:22".into()), ("Alias", "11-22".into()), ("Paired", V::B(false))]))])),
            ("/org/bluez/hci0/dev_2".to_string(), some(vec![(DEVICE, bus::dict(vec![("Address", "33:44".into()), ("Name", "Buds".into()), ("Alias", "Buds".into()), ("Icon", "audio-headphones".into()), ("Paired", V::B(true)), ("Connected", V::B(true))])), ("org.bluez.Battery1", bus::dict(vec![("Percentage", V::Y(80))]))]))];
        let (at, r) = radio(&l).unwrap(); assert_eq!((at, r.at("Powered").and_then(|v| v.yes())), ("/org/bluez/hci0", Some(true))); let d = devices(&l, at);
        assert_eq!(d[0], Dev { name: "Buds".into(), mac: "33:44".into(), kind: "audio-headphones".into(), paired: true, on: true, battery: Some(80) }); assert_eq!(d.len(), 1); assert_eq!(kind("input-gaming"), "game");
    }
}
