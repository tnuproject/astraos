//! The computer: network, sound, light, battery. What is asked of it takes a
//! while and is done on other threads; what is known of it is here at once.
use serde_json::{json, Value};
use std::process::Command;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, PartialEq, Debug, Default, serde::Serialize)]
pub struct Net { pub name: String, pub signal: u8, pub locked: bool, pub saved: bool, pub on: bool }
#[derive(Clone, PartialEq, Debug, Default, serde::Serialize)]
pub struct Dev { pub name: String, pub mac: String, pub kind: String, pub paired: bool, pub on: bool, pub battery: Option<u8> }
#[derive(Clone, PartialEq, Debug, Default, serde::Serialize)]
pub struct Sys {
    pub wifi: bool, pub wifi_there: bool, pub net: String, pub signal: u8, pub nets: Vec<Net>, pub joining: String, pub cable: bool, /// there is a network port (a cable may be missing); something is plugged in that has not given an address yet
    pub port: bool, pub plug: bool, /// the drivers of the graphics cards were left out, for nobody has seen a picture with them (crates/init)
    pub careful: u8,
    pub bt: bool, pub bt_there: bool, pub devs: Vec<Dev>, pub volume: f32, pub mute: bool, pub mic: f32, pub outs: Vec<(String, String, bool)>, pub ins: Vec<(String, String, bool)>, pub light: f32, pub light_there: bool,
    pub battery: Option<f32>, pub charging: bool, pub left: String, pub saver: bool, pub name: String, pub user: String, pub full_name: String, pub version: String, pub cpu: String, pub gpu: String, pub ram: f32, pub disk: [f64; 2], pub awake: bool, /// what the maker calls the computer; whether there is a network at all
    pub model: String, pub online: bool,
}
pub type Reply = (u64, u32, Result<Value, String>);
impl Sys {
    /// What was found out about the computer. That it is to stay awake is said here and nowhere else, so that stays.
    fn news(&mut self, g: &Sys) -> bool { let n = Sys { awake: self.awake, ..g.clone() }; let ch = n != *self; if ch { *self = n; } ch }
}
pub struct Host { pub sys: Sys, shared: Arc<Mutex<Sys>>, back: Receiver<Reply>, pub tx: Sender<Reply>, pub demo: bool, poke: Sender<()>, /// a program shows something: the screen stays on
    pub busy: bool }

/// How often the computer slept, or tried to.
pub fn naps_had() -> u64 { ["success", "fail"].iter().map(|k| std::fs::read_to_string(format!("/sys/power/suspend_stats/{k}")).ok().and_then(|t| t.trim().parse::<u64>().ok()).unwrap_or(0)).sum() }
/// The request to sleep that counts, by its number; 0: none, or somebody is there again.
static SLEEPY: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub fn stay_awake() { SLEEPY.store(0, std::sync::atomic::Ordering::SeqCst); }
/// To sleep in a moment, and once: whoever chooses Sleep and then shuts the lid does not want it to sleep again as soon as it
/// is awake. None: that was asked for already.
pub fn to_sleep() -> Option<impl FnOnce() + Send + 'static> {
    use std::sync::atomic::{AtomicU64, Ordering::SeqCst}; static N: AtomicU64 = AtomicU64::new(0); let n = N.fetch_add(1, SeqCst) + 1; if SLEEPY.compare_exchange(0, n, SeqCst, SeqCst).is_err() { return None; } let had = naps_had();
    Some(move || {
        std::thread::sleep(Duration::from_millis(700)); if SLEEPY.load(SeqCst) != n || naps_had() != had { return; } let r = root("power", "sleep".into()); let _ = SLEEPY.compare_exchange(n, 0, SeqCst, SeqCst);
        match r { Err(e) if e == "dark" => { DARK.store(true, std::sync::atomic::Ordering::Relaxed); crate::wake(); } Err(e) => crate::log(&format!("sleep: {e}")), _ => {} }
    })
}
/// Is something under way that an app has asked the administrator for? Then the computer does not go to sleep by itself.
pub fn working() -> bool { WORK.load(std::sync::atomic::Ordering::Relaxed) > 0 && NOW.lock().unwrap()["held"] != true }
pub static WORK: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// Output of a program; empty if it is not there.
pub fn run(p: &str, a: &[&str]) -> String { Command::new(p).args(a).env("LC_ALL", "C").stderr(std::process::Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default() }
pub fn ok(p: &str, a: &[&str]) -> bool { Command::new(p).args(a).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success()) }
/// While trying things out: what the server would say (ASTRA_DEMO_DEVICE: "lost", or why it refuses).
pub fn demo_device() -> Result<Value, String> { let k = std::env::var("ASTRA_DEMO_DEVICE").unwrap_or_default(); let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()); match k.as_str() { "" | "dev" => Ok(json!({ "state": "active", "until": t + 30 * 86400, "id": "3f9a0c5d71e24b86", "checked": t, "may": k == "dev", "developer": k == "dev" })), "lost" => Err("The server is not responding".into()), "new" => Ok(json!({ "state": "", "why": "", "until": 0, "ban": "", "id": "", "checked": 0, "may": false, "developer": false })), _ => Ok(json!({ "state": "refused", "why": k, "until": t + 30 * 86400, "ban": "5a1c09e2b7d4f630", "id": "3f9a0c5d71e24b86", "checked": t, "may": false, "developer": false })) } }
/// While trying things out: the password is "right".
pub fn demo_admin(d: &str, w: &Value) -> Option<Result<Value, String>> { static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false); use std::sync::atomic::Ordering::Relaxed; if !d.starts_with("admin") { return None; } if d == "admin.look" { return Some(Ok(json!({ "on": ON.load(Relaxed), "ask": std::env::var("ASTRA_DEMO_OWNER").ok() }))); } if w["word"] != "right" { return Some(Err("Incorrect password".into())); } if d == "admin" { ON.store(w["on"] == true, Relaxed); } Some(Ok(Value::Null)) }
/// The helper that may do what only an administrator may.
/// While trying things out: an update that comes in (ASTRA_DEMO_UPDATE: how far it is, "held" or "ready").
pub fn demo_update(d: &str) -> Option<Value> { let k = std::env::var("ASTRA_DEMO_UPDATE").ok()?; Some(match d { "update.look" => json!({ "version": "27.3", "size": "1690000000", "notes": "Updates can be paused.\\nThe screen goes dark when you want it to." }), "update.state" => json!({ "on": k != "" && k != "ready", "held": k == "held", "ready": k == "ready", "step": "bring", "part": k.parse().unwrap_or(0.4), "got": 676000000, "size": 1690000000, "left": 200, "version": "27.3" }), _ => return None }) }
/// A pretended reader, to look at the pages (tools: ASTRA_DEMO_FINGER = none, old, yes, no).
pub fn demo_finger(d: &str) -> Option<Value> {
    static HAS: Mutex<Vec<&str>> = Mutex::new(vec![]); let k = std::env::var("ASTRA_DEMO_FINGER").ok()?; Some(match d {
        "finger.state" => json!({ "reader": match k.as_str() { "none" => Value::Null, "old" => json!({ "name": "ELAN ELAN:ARM-M4", "id": "04f3:0c90", "works": false }), _ => json!({ "name": "Elan MOC Sensors", "id": "04f3:0c7e", "works": true }) }, "fingers": *HAS.lock().unwrap() }),
        "finger.add" => { for i in 0..=8 { *NOW.lock().unwrap() = json!({ "finger": "right-index-finger", "at": i, "of": 8, "again": if i == 3 { "Lift the finger and try again".into() } else { Value::Null } }); std::thread::sleep(Duration::from_millis(500)); } HAS.lock().unwrap().push("right-index-finger"); Value::Null }
        "finger.remove" => { HAS.lock().unwrap().clear(); Value::Null } _ => return None })
}
/// A graphics card whose driver starts on request (ASTRA_DEMO_CARD: "off", "on" or "failed").
pub fn demo_card(d: &str) -> Option<Value> { let k = std::env::var("ASTRA_DEMO_CARD").ok()?; matches!(d, "card" | "card.want").then(|| json!({ "name": "amdgpu", "on": k != "off", "runs": k == "on", "failed": k == "failed" })) }
/// The last thing astrad said while it is at a long work.
pub static NOW: Mutex<Value> = Mutex::new(Value::Null);
/// This computer does not wake up again: instead of sleeping it only turns the screen off.
pub static DARK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn root(what: &str, with: Value) -> Result<Value, String> { root_with(what, with, &mut |_| {}) }
/// The same for what takes a while: `now` hears how far it is.
pub fn root_with(what: &str, with: Value, now: &mut dyn FnMut(Value)) -> Result<Value, String> {
    use std::io::{BufRead, Write}; let mut s = std::os::unix::net::UnixStream::connect("/run/astrad.sock").map_err(|_| "no astrad".to_string())?; let _ = s.set_read_timeout(Some(Duration::from_secs(1800)));
    writeln!(s, "{}", json!({ "do": what, "with": with })).map_err(|e| e.to_string())?;
    for l in std::io::BufReader::new(s).lines() { let l = l.map_err(|e| e.to_string())?; let v: Value = serde_json::from_str(&l).map_err(|e| e.to_string())?; if let Some(n) = v.get("now") { now(n.clone()); continue; } return if v["ok"] == true { Ok(v["with"].clone()) } else { Err(v["with"].as_str().unwrap_or("error").into()) }; } Err("no answer".into())
}

impl Host {
    pub fn new(demo: bool) -> Host {
        let (tx, back) = channel(); let (poke, poked) = channel();
        if !demo { crate::bt::tell(tx.clone()); } let sys = if demo { demo_sys() } else { first() }; let shared = Arc::new(Mutex::new(sys.clone()));
        if !demo { let s = shared.clone(); std::thread::spawn(move || { let mut n = 0u32; loop { let mut v = s.lock().unwrap().clone(); look(&mut v, n % 4 == 0); v.full_name = whole(&v.user); if n == 0 { v.gpu = cards(); } { let mut g = s.lock().unwrap(); v.joining = g.joining.clone(); *g = v; } n += 1; let _ = poked.recv_timeout(Duration::from_millis(2500)); while poked.try_recv().is_ok() {} } }); }
        Host { sys, shared, back, tx, demo, poke, busy: false }
    }
    /// Look now, not only in a while.
    pub fn look(&self) { let _ = self.poke.send(()); }
    /// Has anything changed since? And the answers that have come.
    pub fn poll(&mut self) -> (bool, Vec<Reply>) { let v: Vec<Reply> = self.back.try_iter().collect(); if self.demo { return (false, v); } let g = self.shared.lock().unwrap(); let ch = self.sys.news(&g); (ch, v) }
    /// Aside, each by itself: with a few hands for all of them the password waited for the weather, for as long as the network did not answer.
    pub fn job(&self, f: impl FnOnce() + Send + 'static) { if let Err(e) = std::thread::Builder::new().name("job".into()).spawn(f) { crate::log(&format!("no thread: {e}")); } }
    /// Change what is shown at once, then do it.
    pub fn change(&mut self, now: impl Fn(&mut Sys), then: impl FnOnce() + Send + 'static) { now(&mut self.sys); now(&mut self.shared.lock().unwrap()); if !self.demo { let p = self.poke.clone(); self.job(move || { then(); let _ = p.send(()); }); } }
    /// A slider gives a new value at every step of the finger, and the program that sets it
    /// takes longer than that: only the newest value counts, one program at a time.
    fn slide(&mut self, which: usize, v: f32, now: impl Fn(&mut Sys), then: fn(f32)) {
        static WANT: [Mutex<(Option<f32>, bool)>; 3] = [const { Mutex::new((None, false)) }; 3];
        now(&mut self.sys); now(&mut self.shared.lock().unwrap()); if self.demo { return; }
        { let mut w = WANT[which].lock().unwrap(); w.0 = Some(v); if w.1 { return; } w.1 = true; }
        let p = self.poke.clone();
        std::thread::spawn(move || { loop { let v = { let mut w = WANT[which].lock().unwrap(); match w.0.take() { Some(v) => v, None => { w.1 = false; break } } }; then(v); std::thread::sleep(std::time::Duration::from_millis(30)); } let _ = p.send(()); });
    }
    pub fn volume(&mut self, v: f32) { if self.sys.mute && !self.demo { std::thread::spawn(|| ok("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "0"])); } self.slide(0, v, |s| { s.volume = v; s.mute = false; }, |v| { ok("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{v:.2}")]); }); }
    pub fn clone_poke(&self) -> Sender<()> { self.poke.clone() }
    pub fn mic(&mut self, v: f32) { self.slide(1, v, |s| s.mic = v, |v| { ok("wpctl", &["set-volume", "@DEFAULT_AUDIO_SOURCE@", &format!("{v:.2}")]); }); }
    pub fn mute(&mut self) { let m = !self.sys.mute; self.change(|s| s.mute = m, move || { ok("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", if m { "1" } else { "0" }]); }); }
    /// The microphone is deaf or hears again.
    pub fn mic_mute(&mut self) -> bool { static OFF: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false); let m = !OFF.fetch_xor(true, std::sync::atomic::Ordering::Relaxed); if !self.demo { std::thread::spawn(move || ok("wpctl", &["set-mute", "@DEFAULT_AUDIO_SOURCE@", if m { "1" } else { "0" }])); } m }
    /// The light under the keys: a step up or down; 0 turns it on or off. Says how much there is then.
    pub fn key_light(&mut self, by: f32) -> f32 { static NOW: std::sync::Mutex<f32> = std::sync::Mutex::new(0.0); let mut g = NOW.lock().unwrap(); *g = if by == 0.0 { if *g > 0.0 { 0.0 } else { 1.0 } } else { (*g + by).clamp(0.0, 1.0) }; let v = *g; if !self.demo { std::thread::spawn(move || { let _ = root("keylight", json!(v)); }); } v }
    pub fn light(&mut self, v: f32) { self.slide(2, v, |s| s.light = v, |v| { let _ = root("light", json!(v)); }); }
    pub fn wifi(&mut self, on: bool) { self.change(|s| { s.wifi = on; if !on { s.net.clear(); s.nets.clear(); } }, move || { ok("nmcli", &["radio", "wifi", if on { "on" } else { "off" }]); }); }
    pub fn bluetooth(&mut self, on: bool) { self.change(|s| s.bt = on, move || { crate::bt::power(on); }); }
    pub fn saver(&mut self, on: bool) { self.change(|s| s.saver = on, move || { let _ = root("saver", json!(on)); }); }
    pub fn join(&mut self, net: String, pass: Option<String>, to: (u64, u32)) {
        self.sys.joining = net.clone(); self.shared.lock().unwrap().joining = net.clone(); let (tx, sh, p, demo) = (self.tx.clone(), self.shared.clone(), self.poke.clone(), self.demo);
        self.job(move || {
            let r = if demo { std::thread::sleep(Duration::from_millis(1400)); if pass.as_deref() == Some("no") { Err("password".into()) } else { let mut g = sh.lock().unwrap(); for n in &mut g.nets { n.on = n.name == net; } g.net = net.clone(); Ok(json!(true)) } } else {
                // (a new password does not reach what is kept of the network already: it goes first)
                if pass.is_some() { forget(&net); } let mut a = vec!["--wait", "30", "dev", "wifi", "connect", &net]; if let Some(p) = &pass { a.extend(["password", p]); } let o = Command::new("nmcli").args(&a).env("LC_ALL", "C").output(); match o { Ok(o) if o.status.success() => Ok(json!(true)), Ok(o) => Err(String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("").into()), Err(e) => Err(e.to_string()) } };
            // (a wrong password is not kept, or the network would seem to be known)
            if !demo && pass.is_some() && r.is_err() { forget(&net); }
            sh.lock().unwrap().joining.clear(); let _ = p.send(()); let _ = tx.send((to.0, to.1, r));
        });
    }
    pub fn sync_demo(&mut self) { if self.demo { self.sys = self.shared.lock().unwrap().clone(); } }
}

/// Everything that is kept of a wireless network. It goes by what the network is called itself: the
/// name it is kept under may be another ("Aurora 1", when there was one before).
pub fn forget(net: &str) { for u in of_net(&run("nmcli", &["-t", "-f", "UUID,TYPE", "con", "show"]), net, |u| run("nmcli", &["-e", "no", "-g", "802-11-wireless.ssid", "con", "show", u])) { ok("nmcli", &["con", "delete", &u]); } }
fn of_net(l: &str, net: &str, ssid: impl Fn(&str) -> String) -> Vec<String> { l.lines().filter_map(|l| l.split_once(':')).filter(|(u, t)| t.contains("wireless") && ssid(u).trim_end_matches('\n') == net).map(|(u, _)| u.to_string()).collect() }
/// Is it one of the names networks are kept under?
fn kept(saved: &str, net: &str) -> bool { saved.lines().any(|s| s.replace("\\:", ":").strip_prefix(net).is_some_and(|r| r.is_empty() || r.strip_prefix(' ').is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit())))) }
fn read(p: &str) -> String { std::fs::read_to_string(p).unwrap_or_default().trim().to_string() }
/// What a person is called (they can change it at any time).
fn whole(user: &str) -> String { read("/etc/passwd").lines().find(|l| l.starts_with(&format!("{}:", user))).and_then(|l| l.split(':').nth(4)).map(|g| g.split(',').next().unwrap_or("").to_string()).filter(|n| !n.is_empty()).unwrap_or(user.into()) }
fn first() -> Sys {
    let mut s = Sys { volume: 0.5, light: 0.8, ..Default::default() }; s.careful = careful(); s.name = read("/etc/hostname"); s.user = std::env::var("USER").unwrap_or_default();
    s.full_name = whole(&s.user);
    s.model = { let rd = |f: &str| read(&format!("/sys/class/dmi/id/{f}")).trim().to_string(); let (a, b) = (rd("sys_vendor"), rd("product_name")); let a = a.trim_end_matches('.').trim_end_matches(" Inc").trim_end_matches(" COMPUTER").trim_end_matches(',').to_string(); if b.is_empty() || b.contains("System Product Name") || b.contains("To Be Filled") { String::new() } else if b.to_lowercase().starts_with(&a.to_lowercase()) { b } else { format!("{a} {b}").trim().into() } };
    s.version = read("/etc/os-release").lines().find_map(|l| l.strip_prefix("VERSION_ID=")).unwrap_or("").trim_matches('"').to_string(); let c = read("/proc/cpuinfo"); s.cpu = c.lines().find(|l| l.starts_with("model name")).and_then(|l| l.split(':').nth(1)).unwrap_or("").trim().replace("(R)", "").replace("(TM)", "").split(" @").next().unwrap_or("").to_string(); if s.cpu.is_empty() { s.cpu = arm(&c); }
    s.ram = read("/proc/meminfo").lines().next().and_then(|l| l.split_whitespace().nth(1)).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0) / 1048576.0; look(&mut s, true); s
}
/// Processors for ARM do not say their name, only who made them.
fn arm(cpuinfo: &str) -> String { let by = cpuinfo.lines().find_map(|l| l.strip_prefix("CPU implementer")).and_then(|l| u32::from_str_radix(l.trim_start_matches([' ', '\t', ':']).trim_start_matches("0x"), 16).ok()); match by { Some(0x61) => "Apple ARM64".into(), Some(0x51) => "Qualcomm ARM64".into(), Some(0x4e) => "NVIDIA ARM64".into(), Some(0xc0) => "Ampere ARM64".into(), Some(_) => "ARM64".into(), None => String::new() } }
/// The graphics cards as people know them: "NVIDIA GeForce GTX 860M, Intel HD Graphics 4600".
fn cards() -> String {
    let mut l: Vec<(String, String, String)> = std::fs::read_dir("/sys/bus/pci/devices").into_iter().flatten().flatten().filter_map(|e| { let g = |k: &str| read(&e.path().join(k).to_string_lossy()).trim_start_matches("0x").to_string(); g("class").starts_with("03").then(|| (g("boot_vga"), g("vendor"), g("device"))) }).collect(); if l.is_empty() { return String::new(); }
    l.sort(); l.reverse(); let ids = std::fs::read("/usr/share/misc/pci.ids").map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default(); l.iter().map(|(_, m, d)| card(&ids, m, d)).filter(|n| !n.is_empty()).collect::<Vec<_>>().join(", ")
}
fn card(ids: &str, maker: &str, id: &str) -> String {
    let mut it = ids.lines().skip_while(|l| !l.strip_prefix(maker).is_some_and(|r| r.starts_with(' '))); let who = it.next().map(|l| l[maker.len()..].trim()).unwrap_or(""); let n = it.take_while(|l| l.starts_with('\t') || l.starts_with('#') || l.is_empty()).find_map(|l| l.strip_prefix('\t')?.strip_prefix(id)).map(str::trim).unwrap_or("");
    let n = n.split_once('[').and_then(|(_, r)| r.rsplit_once(']')).map_or(n, |x| x.0); let who = match maker { "10de" => "NVIDIA", "1002" => "AMD", "8086" => "Intel", _ if n.is_empty() => who, _ => "" }; if n.to_lowercase().starts_with(&who.to_lowercase()) { n.into() } else { format!("{who} {n}").trim().into() }
}
#[test] fn cards_by_their_names() { let ids = "8086  Intel Corporation\n\t0416  4th Gen Core Processor Integrated Graphics Controller\n10de  NVIDIA Corporation\n\t1392  GM107M [GeForce GTX 860M]\n\t\t1025 0987  x\n1af4  Red Hat, Inc.\n\t1050  Virtio 1.0 GPU\n"; assert_eq!(card(ids, "10de", "1392"), "NVIDIA GeForce GTX 860M"); assert_eq!(card(ids, "8086", "0416"), "Intel 4th Gen Core Processor Integrated Graphics Controller"); assert_eq!(card(ids, "1af4", "1050"), "Virtio 1.0 GPU"); assert_eq!(card(ids, "10de", "ffff"), "NVIDIA"); assert_eq!(arm("processor\t: 0\nCPU implementer\t: 0x61\n"), "Apple ARM64"); }
/// 1: this start goes without the drivers of the graphics cards, by itself.
pub fn careful() -> u8 { (std::path::Path::new("/run/astra-graphics-basic").exists() && !read("/proc/cmdline").contains("astra.graphics=basic")) as u8 }
const NET: &str = "/sys/class/net";
fn names(d: &str) -> Vec<String> { std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect() }
fn air(n: &str) -> bool { n.starts_with("wl") }
/// The networks that come over a cable: is there a port, does one have an address, does one wait for it?
/// They have all kinds of names (enp3s0, eth0, and usb0 for a phone that shares its connection): so
/// everything counts that is neither Wi-Fi nor made by a program.
fn wires(net: &std::path::Path, addressed: impl Fn(&str) -> bool) -> (bool, bool, bool) {
    let mut r = (false, false, false); for n in names(&net.to_string_lossy()) {
        let d = net.join(&n); let is = |k: &str| read(&d.join(k).to_string_lossy()); if air(&n) || n.starts_with("lo") || n.contains(':') || is("type") != "1" || std::fs::canonicalize(&d).is_ok_and(|p| p.components().any(|c| c.as_os_str() == "virtual")) { continue; }
        r.0 = true; if is("operstate") == "up" { if addressed(&n) { r.1 = true; } else { r.2 = true; } }
    } r
}
/// Has the interface an address from a network (none that it gave itself)?
fn addressed(n: &str) -> bool {
    if read("/proc/net/if_inet6").lines().any(|l| { let p: Vec<&str> = l.split_whitespace().collect(); p.len() > 5 && p[5] == n && p[3] == "00" }) { return true; }
    unsafe {
        let mut all: *mut libc::ifaddrs = std::ptr::null_mut(); if libc::getifaddrs(&mut all) != 0 { return false; } let (mut a, mut yes) = (all, false);
        while let Some(x) = a.as_ref() { if !x.ifa_addr.is_null() && (*x.ifa_addr).sa_family as i32 == libc::AF_INET && std::ffi::CStr::from_ptr(x.ifa_name).to_bytes() == n.as_bytes() { let ip = u32::from_be((*(x.ifa_addr as *const libc::sockaddr_in)).sin_addr.s_addr); yes |= ip != 0 && ip >> 16 != 0xa9fe; } a = x.ifa_next; }
        libc::freeifaddrs(all); yes
    }
}
/// Look at everything that can change by itself.
/// Is someone looking at the networks? 1: at the list, 2: in the setup, where one is needed.
pub static SEEK: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
/// Somebody looks at the networks in Settings (which says so every few seconds).
static LOOKS: Mutex<Option<std::time::Instant>> = Mutex::new(None);
pub fn looks() { *LOOKS.lock().unwrap() = Some(std::time::Instant::now()); }
pub fn looked() -> bool { LOOKS.lock().unwrap().is_some_and(|l| l.elapsed().as_secs() < 10) }
fn look(s: &mut Sys, slow: bool) {
    let num = |p: String| read(&p).parse::<f64>().ok();
    let (mut bat, mut chg) = (None, false);
    for e in std::fs::read_dir("/sys/class/power_supply").into_iter().flatten().flatten() { let p = e.path().display().to_string(); match read(&format!("{p}/type")).as_str() { "Battery" if read(&format!("{p}/scope")) != "Device" => { if let Some(c) = num(format!("{p}/capacity")) { bat = Some(c as f32 / 100.0); let st = read(&format!("{p}/status")); chg |= st == "Charging" || st == "Full"; let (e, w) = (num(format!("{p}/energy_now")).or(num(format!("{p}/charge_now"))), num(format!("{p}/power_now")).or(num(format!("{p}/current_now")))); if let (Some(e), Some(w), Some(f)) = (e, w, num(format!("{p}/energy_full")).or(num(format!("{p}/charge_full")))) { let h = if st == "Charging" { (f - e) / w.max(1.0) } else { e / w.max(1.0) }; s.left = if w > 1000.0 && h < 48.0 { format!("{}:{:02}", h as u32, (h.fract() * 60.0) as u32) } else { String::new() }; } } } "Mains" => chg |= read(&format!("{p}/online")) == "1", _ => {} } }
    s.battery = bat; s.charging = chg;
    let v = run("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]); if let Some(q) = v.split_whitespace().nth(1).and_then(|q| q.parse().ok()) { s.volume = q; s.mute = v.contains("MUTED"); }
    s.light_there = false; for e in std::fs::read_dir("/sys/class/backlight").into_iter().flatten().flatten() { let p = e.path().display().to_string(); if let (Some(a), Some(m)) = (num(format!("{p}/brightness")), num(format!("{p}/max_brightness"))) { s.light = (a / m.max(1.0)) as f32; s.light_there = true; } }
    s.wifi_there |= names(NET).iter().any(|n| air(n)); (s.port, s.cable, s.plug) = wires(NET.as_ref(), addressed);
    if slow || crate::bt::news() { (s.bt_there, s.bt, s.devs) = crate::bt::look(); }
    s.online = s.cable || !s.net.is_empty(); if !slow { return; } { let (mut o, i, m) = crate::speak::look(); if let Some(id) = crate::speak::put_in(&s.outs, &o) { crate::speak::take(&id); for w in &mut o { w.2 = w.0 == id; } } (s.outs, s.ins) = (o, i); if let Some(m) = m { s.mic = m; } }
    if s.wifi_there { s.wifi = run("nmcli", &["-t", "radio", "wifi"]).trim() == "enabled"; let k = SEEK.load(std::sync::atomic::Ordering::Relaxed); if k == 2 && !s.wifi { ok("nmcli", &["radio", "wifi", "on"]); }
        // (a card that is on a network, or on its way to one, is left alone: some lose it while they look for others)
        let (at, busy) = air_now(&run("nmcli", &["-t", "-f", "TYPE,STATE,CONNECTION", "dev"]));
        { static LAST: Mutex<Option<std::time::Instant>> = Mutex::new(None); let mut l = LAST.lock().unwrap(); if s.wifi && !busy && s.joining.is_empty() && l.is_none_or(|l| l.elapsed().as_secs() >= if at.is_some() { if k == 1 { 40 } else { 300 } } else if s.nets.is_empty() || k > 0 { 9 } else { 120 }) { ok("nmcli", &["dev", "wifi", "rescan"]); *l = Some(std::time::Instant::now()); } } let saved = run("nmcli", &["-t", "-f", "NAME", "con", "show"]); let l = run("nmcli", &["-t", "-f", "IN-USE,SIGNAL,SECURITY,SSID", "dev", "wifi", "list", "--rescan", "no"]);
        let mut v: Vec<Net> = vec![]; for l in l.lines() { let p: Vec<&str> = l.splitn(4, ':').collect(); if p.len() < 4 || p[3].is_empty() { continue; } let n = Net { name: p[3].replace("\\:", ":"), signal: p[1].parse().unwrap_or(0), locked: !p[2].is_empty() && p[2] != "--", saved: kept(&saved, &p[3].replace("\\:", ":")), on: p[0] == "*" }; match v.iter_mut().find(|o| o.name == n.name) { Some(o) => { o.on |= n.on; o.signal = o.signal.max(n.signal); } None => v.push(n) } } v.sort_by_key(|n| (!n.on, !n.saved, 100 - n.signal.min(100))); match v.iter().find(|n| n.on) { Some(n) => (s.net, s.signal) = (n.name.clone(), n.signal),
            // (a search that did not hear it just now does not mean that it is gone)
            None => match at { Some(n) => { if s.net.is_empty() { s.net = n; s.signal = 50; } } None => { s.net.clear(); s.signal = 0; } } } s.nets = v; }
    unsafe { let mut f: libc::statvfs = std::mem::zeroed(); if libc::statvfs(c"/".as_ptr(), &mut f) == 0 { let k = f.f_frsize as f64; s.disk = [(f.f_blocks as f64 - f.f_bavail as f64) * k, f.f_blocks as f64 * k]; } }
}
/// The network the Wi-Fi card is on, and whether it is on its way to one.
fn air_now(t: &str) -> (Option<String>, bool) { let l: Vec<Vec<&str>> = t.lines().map(|l| l.splitn(3, ':').collect()).filter(|p: &Vec<&str>| p.len() == 3 && p[0] == "wifi").collect(); (l.iter().find(|p| p[1].starts_with("connected")).map(|p| p[2].replace("\\:", ":")), l.iter().any(|p| p[1].starts_with("connecting"))) }
fn demo_sys() -> Sys {
    let n = |name: &str, signal, locked, on| Net { name: name.into(), signal, locked, saved: on, on };
    // (ASTRA_DEMO_NET: a computer without Wi-Fi, "cable" when at least a port is there, "plug" with something in it)
    if let Ok(k) = std::env::var("ASTRA_DEMO_NET") { return Sys { port: k == "cable", plug: k == "plug", name: "astra".into(), user: "sole".into(), full_name: "Sole".into(), ram: 16.0, ..Default::default() }; }
    Sys { wifi: true, wifi_there: true, net: "Aurora".into(), signal: 82, nets: vec![n("Aurora", 82, true, true), n("Astra Guests", 70, false, false), n("Central Café", 55, false, false), n("FASTWEB-7F21", 40, true, false), n("TIM-19283746", 28, true, false)], bt: true, bt_there: true,
        devs: vec![Dev { name: "Aurora Buds".into(), kind: "headphones".into(), paired: true, on: true, battery: Some(86), mac: "1".into() }, Dev { name: "Tastiera".into(), kind: "keyboard".into(), paired: true, mac: "2".into(), ..Default::default() }],
        volume: 0.62, light: 0.74, light_there: true, mic: 0.7, battery: Some(0.82), left: "5:10".into(), name: "astra".into(), model: "A laptop".into(), online: true, user: "sole".into(), full_name: std::env::var("ASTRA_DEMO_NAME").unwrap_or("Sole".into()), version: "27.0".into(), cpu: "11th Gen Intel Core i7-11370H".into(), gpu: "Intel Iris Xe".into(), ram: 16.0, disk: [126e9, 512e9], outs: vec![("1".into(), "Altoparlanti".into(), true), ("2".into(), "Aurora Buds".into(), false)], ..Default::default() }
}
impl Sys {
    /// Why no network is shown: still searching, no cable, or no card at all.
    pub fn no_net(&self) -> String {
        crate::lang::t(if self.plug { "The cable or the phone is connected. Waiting for its network to give this computer an address…" } else if self.wifi_there { "Searching for networks…" } else if self.port { "The network port of this computer has no connection. Check the cable." } else { "No Wi-Fi was found in this computer. Connect a cable or a USB network adapter." })
    }
}
/// Where the things in the Trash are.
pub fn bin() -> std::path::PathBuf { crate::conf::home().join(".local/share/Trash/files") }
/// Into the bin, the way of the desktop standard: it can come back.
pub fn trash(f: &str) -> bool {
    let p = std::path::Path::new(f); let Some(n) = p.file_name().map(|n| n.to_string_lossy().into_owned()) else { return false }; if !p.exists() { return false; } let d = crate::conf::home().join(".local/share/Trash"); if p.starts_with(&d) { return false; } let _ = std::fs::create_dir_all(d.join("files")); let _ = std::fs::create_dir_all(d.join("info"));
    let mut m = n.clone(); let mut k = 2; while d.join("files").join(&m).exists() { m = match n.rsplit_once('.') { Some((a, b)) if !a.is_empty() => format!("{a} {k}.{b}"), _ => format!("{n} {k}") }; k += 1; }
    let tm = crate::lang::time(); let enc: String = f.bytes().map(|b| if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect(); let info = d.join("info").join(format!("{m}.trashinfo"));
    if std::fs::write(&info, format!("[Trash Info]\nPath={enc}\nDeletionDate={:04}-{:02}-{:02}T{:02}:{:02}:{:02}\n", tm.y, tm.mon + 1, tm.day, tm.h, tm.m, tm.s)).is_err() { return false; } let to = d.join("files").join(m); let ok = std::fs::rename(p, &to).is_ok() || ok("mv", &[f, &to.display().to_string()]); if !ok { let _ = std::fs::remove_file(info); } ok
}
#[cfg(test)]
mod tests {
    #[test] fn what_keeps_it_awake_stays() {
        let mut s = Sys { awake: true, ..Default::default() }; let g = Sys { ram: 8.0, ..Default::default() }; assert!(s.news(&g) && s.awake && s.ram == 8.0); assert!(!s.news(&g)); s.awake = false; assert!(!s.news(&g));
    }
    #[test] fn a_network_by_its_own_name() {
        let l = "u1:802-11-wireless\nu2:802-3-ethernet\nu3:802-11-wireless\nu4:802-11-wireless\n"; let ssid = |u: &str| match u { "u1" => "Aurora\n", "u3" => "Aurora\n", _ => "Other\n" }.to_string();
        assert_eq!(super::of_net(l, "Aurora", ssid), ["u1", "u3"]); let k = |n: &str| super::kept("Aurora 1\nCaf\\:e\nAstra Guests\n", n); assert!(k("Aurora") && k("Caf:e") && k("Astra Guests") && !k("Astra") && !k("Aur"));
    }
    #[test] fn the_card_is_on() { use super::air_now; assert_eq!(air_now("ethernet:unavailable:\nwifi:connected:My\\:Net\nwifi-p2p:disconnected:"), (Some("My:Net".into()), false)); assert_eq!(air_now("wifi:connecting (getting IP configuration):Casa"), (None, true)); assert_eq!(air_now("wifi:disconnected:"), (None, false)); }
    use super::*;
    #[test] fn every_cable_counts() {
        let d = std::env::temp_dir().join(format!("wires{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); let c = d.join("class"); std::fs::create_dir_all(&c).unwrap();
        let put = |at: &str, n: &str, up: &str, kind: &str| { let p = d.join("devices").join(at).join("net").join(n); std::fs::create_dir_all(&p).unwrap(); std::fs::write(p.join("operstate"), format!("{up}\n")).unwrap(); std::fs::write(p.join("type"), format!("{kind}\n")).unwrap(); let _ = std::fs::remove_file(c.join(n)); std::os::unix::fs::symlink(&p, c.join(n)).unwrap(); };
        put("virtual", "lo", "unknown", "772"); put("virtual", "veth0", "up", "1"); put("platform", "tun0", "up", "65534"); put("pci", "wlan0", "up", "1"); assert_eq!(wires(&c, |_| true), (false, false, false));
        put("pci", "re0", "down", "1"); assert_eq!(wires(&c, |_| true), (true, false, false));
        for n in ["em0", "re0", "bge0", "alc0", "rge0"] { put("pci", n, "up", "1"); assert_eq!(wires(&c, |x| x == n), (true, true, false), "{n}"); assert_eq!(wires(&c, |_| false), (true, false, true), "{n}"); put("pci", n, "down", "1"); }
        for n in ["urndis0", "ipheth0", "cdce0"] { put("platform", n, "up", "1"); assert_eq!(wires(&c, |x| x == n), (true, true, false), "{n}"); put("platform", n, "down", "1"); }
        let _ = std::fs::remove_dir_all(&d);
    }
}
