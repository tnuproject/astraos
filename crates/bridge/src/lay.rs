//! Laying astraOS on a phone: what it is, whether it can be done, and then the steps, one after the other.
use crate::{phone::Phone, shelf::{self, Build}, Res};
use drivers::{Chosen, Fit, Report, Source};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// OneOS's name on the phone, and where its own files may lie that come from a computer.
const APP: &str = "com.fahadali.oneos";
fn sd() -> String { format!("/sdcard/Android/data/{APP}/files") }
/// Drivers that came by hand lie here, for root alone (mobile/oneos/astraos_oem.sh looks there first).
const OURS: &str = "/data/adb/astraos";

/// What people should know of a phone before anything is done to it.
pub struct Looked { pub report: Report, pub chosen: Chosen, pub battery: u32, pub plugged: bool, pub free: u64, pub root: bool, pub known: Value }
pub fn look(p: &mut Phone, all: &[Source], devices: &BTreeMap<String, Value>) -> Res<Looked> {
    let report = p.look()?; let b = p.say("dumpsys battery").unwrap_or_default(); let g = |k: &str| b.lines().find_map(|l| l.trim().strip_prefix(k)).map(|s| s.trim().to_string()).unwrap_or_default();
    let free = p.say("df -k /data | tail -1").ok().and_then(|l| l.split_whitespace().rev().nth(2).and_then(|x| x.parse::<u64>().ok())).unwrap_or(0) * 1024; let root = p.root();
    Ok(make(report, all, devices, g("level:").parse().unwrap_or(0), ["AC powered:", "USB powered:", "Wireless powered:"].iter().any(|k| g(k) == "true"), free, root))
}
pub fn make(report: Report, all: &[Source], devices: &BTreeMap<String, Value>, battery: u32, plugged: bool, free: u64, root: bool) -> Looked {
    let known = report.all("device").iter().find_map(|d| devices.get(d)).cloned().unwrap_or(Value::Null); let chosen = drivers::choose(all, &report).unwrap_or(Chosen { lay: Default::default(), parts: vec![] }); Looked { report, chosen, battery, plugged, free, root, known }
}
impl Looked {
    pub fn device(&self) -> &str { self.report.one("device") }
    pub fn name(&self) -> String { self.known["name"].as_str().map(|n| format!("{} {n}", self.known["maker"].as_str().unwrap_or("")).trim().to_string()).unwrap_or_else(|| format!("{} {}", self.report.one("maker"), self.report.one("model")).trim().to_string()) }
    /// What is in the way of this version. Each: a word for the program, and whether it can be done all the same.
    pub fn against(&self, b: &Build) -> Vec<(&'static str, bool)> {
        let mut v = vec![]; if !self.report.all("device").iter().any(|d| b.phones.contains(d)) { v.push(("phone", false)); } if let (Some(s), Ok(n)) = (b.sdk, self.report.one("sdk").parse::<u32>()) { if n < s { v.push(("old", false)); } else if n > s { v.push(("new", true)); } }
        if !self.root { v.push(("root", false)); } if self.battery < 40 { v.push(("battery", self.battery >= 20 && self.plugged)); } if self.free < b.image.size.max(b.app.size) + b.raw + b.raw / 4 + (3 << 30) { v.push(("room", false)); } v
    }
    pub fn json(&self, b: Option<&Build>) -> Value {
        json!({ "device": self.device(), "name": self.name(), "model": self.report.one("model"), "chip": self.known["chip"].as_str().unwrap_or(self.report.one("soc")), "sdk": self.report.one("sdk").parse::<u32>().unwrap_or(0), "known": !self.known.is_null(), "battery": self.battery, "plugged": self.plugged, "free": self.free, "root": self.root,
            "parts": self.chosen.parts.iter().map(|(c, f)| json!({ "name": c.name, "words": c.words, "version": c.version, "gives": c.gives, "is": match f { Fit::No => "none", Fit::Yes(_) => "yes", Fit::Lacks(_) if !c.missing.is_empty() => "soon", Fit::Lacks(_) => "lacks" }, "lacks": match f { Fit::Lacks(l) => l.clone(), _ => vec![] } })).collect::<Vec<_>>(),
            "against": b.map(|b| self.against(b).into_iter().map(|(w, can)| json!({ "what": w, "can": can })).collect::<Vec<_>>()).unwrap_or_default() })
    }
}
/// The drivers as one file (ustar): what is laid at /oem.
pub fn bundle(lay: &BTreeMap<String, Vec<u8>>) -> Res<Vec<u8>> {
    let mut o = vec![]; let mut dirs: Vec<String> = vec![]; let one = |n: &str, b: Option<&[u8]>, o: &mut Vec<u8>| -> Res<()> {
        let (pre, name) = if n.len() <= 100 { ("", n) } else { let i = n.bytes().enumerate().filter(|(i, c)| *c == b'/' && *i <= 155 && n.len() - i - 1 <= 100).map(|(i, _)| i).next().ok_or_else(|| format!("{n}: too long a name"))?; (&n[..i], &n[i + 1..]) };
        let mut h = [0u8; 512]; let mut w = |at: usize, s: &[u8]| h[at..at + s.len()].copy_from_slice(s); w(0, name.as_bytes()); w(100, if b.is_some() { b"0000644\0" } else { b"0000755\0" }); w(108, b"0000000\0"); w(116, b"0000000\0"); w(124, format!("{:011o}\0", b.map_or(0, |b| b.len())).as_bytes()); w(136, b"00000000000\0"); w(148, b"        "); w(156, if b.is_some() { b"0" } else { b"5" }); w(257, b"ustar\x0000"); w(265, b"root"); w(297, b"root"); w(345, pre.as_bytes());
        let s: u32 = h.iter().map(|b| *b as u32).sum(); h[148..156].copy_from_slice(format!("{s:06o}\0 ").as_bytes()); o.extend(h); if let Some(b) = b { o.extend(b); o.resize(o.len().next_multiple_of(512), 0); } Ok(()) };
    for (n, b) in lay { for (i, _) in n.match_indices('/') { let d = format!("{}/", &n[..i]); if !dirs.contains(&d) { one(&d, None, &mut o)?; dirs.push(d); } } one(n, Some(b), &mut o)?; } o.resize(o.len() + 1024, 0); Ok(o)
}
/// All the steps. `tell` hears the step and how far it is (0..=1); if it says no, it stops there.
pub fn lay(p: &mut Phone, l: &Looked, b: &Build, tell: &mut dyn FnMut(&str, f32) -> bool) -> Res<()> {
    if let Some((w, _)) = l.against(b).into_iter().find(|x| !x.1) { return Err(format!("not on this phone: {w}")); } let part = |a: u64, n: u64| (a as f32 / n.max(1) as f32).min(1.0); let stop = || "stopped".to_string(); let q = |s: &str| format!("'{}'", s.replace('\'', "'\\''"));
    if !tell("fetch", 0.0) { return Err(stop()); } let app = shelf::bring(b, &b.app, &mut |n| tell("fetch", part(n, b.size())))?; let whole = b.image.file.is_empty(); let img = if whole { Default::default() } else { shelf::bring(b, &b.image, &mut |n| tell("fetch", part(b.app.size + n, b.size())))? };
    // the drivers first: they are small, and if root says no nothing else has been done yet
    if !tell("drivers", 0.0) { return Err(stop()); } let t = bundle(&l.chosen.lay)?; let tmp = "/data/local/tmp/astra-oem.tar"; p.put(&mut &t[..], tmp, 0o600, &mut |_| {})?; let r = p.say(&format!("su -c {}", q(&format!("mkdir -p {OURS} && chmod 700 {OURS} && cp {tmp} {OURS}/oem.new && chown 0:0 {OURS}/oem.new && chmod 600 {OURS}/oem.new && mv -f {OURS}/oem.new {OURS}/oem.tar && echo laid")))); let _ = p.run(&format!("rm -f {tmp}")); if !r?.contains("laid") { return Err("the drivers could not be laid down".into()); }
    if !tell("app", 0.0) { return Err(stop()); } let mut f = std::fs::File::open(&app).map_err(crate::e)?; p.install(&mut f, &mut |n| { tell("app", part(n, b.app.size)); })?;
    let start = format!("am start -n {APP}/.ui.MainActivity"); if whole { tell("open", 0.0); p.say(&start)?; tell("done", 1.0); return Ok(()); }
    if !tell("image", 0.0) { return Err(stop()); } let d = sd();
    // (the app makes its folder itself when it is started, and then it is its own; made from here it could not read it)
    p.say(&start)?; for _ in 0..20 { if p.say(&format!("ls -d {d} 2>/dev/null")).is_ok_and(|s| s.contains(APP)) { break; } std::thread::sleep(std::time::Duration::from_millis(500)); } p.say(&format!("mkdir -p {d}"))?; let (half, there) = (format!("{d}/coming"), format!("{d}/astraos.img.gz")); let mut f = Halt { f: std::fs::File::open(&img).map_err(crate::e)?, n: 0, all: b.image.size, tell }; let r = p.put(&mut f, &half, 0o644, &mut |_| {}); let tell = f.tell; if r.is_err() { let _ = p.run(&format!("rm -f {half}")); } r?;
    if !tell("check", 0.0) { let _ = p.run(&format!("rm -f {half}")); return Err(stop()); } let s = p.say(&format!("sha256sum {half}"))?; if s.split_whitespace().next() != Some(b.image.sha256.to_lowercase().as_str()) { let _ = p.run(&format!("rm -f {half}")); return Err("what is on the phone is not what was sent: try another cable".into()); } p.say(&format!("mv -f {half} {there}"))?;
    // what the cable brought belongs to the app now (where the phone lets root do so; elsewhere it can be read as it is)
    let low = format!("/data/media/0/Android/data/{APP}/files"); let _ = p.run(&format!("su -c {}", q(&format!("chown $(stat -c %u:%g {low}) {low}/astraos.img.gz && chmod 660 {low}/astraos.img.gz"))));
    tell("open", 0.0); p.say(&format!("am force-stop {APP}"))?; p.say(&start)?; tell("done", 1.0); Ok(())
}
/// Root in astraOS: off, unless the owner puts it on from here, over the cable. The other system of the phone (the maker's) has to
/// be running, with its own root, which asks on the screen; astraOS itself has nothing that could give it, and no app can ask for
/// it to be put on. It holds from the next start of astraOS.
pub fn root(p: &mut Phone, to: Option<bool>) -> Res<bool> {
    let at = "/data/local/tmp/oneos"; let f = format!("{at}/data/oneos_root/enabled"); let ours = p.say("getprop ro.astraos.version")?; if !ours.trim().is_empty() { return Err("astraOS is running on the phone: go back to the maker's system first, root is put on and off from there".into()); }
    if !p.root() { return Err("the maker's system has no root for this computer: allow \"Shell\" in its root app, then once more".into()); } let q = |s: &str| format!("su -c '{s}'");
    let make = match to { None => String::new(), Some(false) => format!("rm -f {f}; "), Some(true) => format!("for d in {at}/data {at}/data/oneos_root; do [ ! -L $d ] || exit 4; [ -d $d ] || mkdir $d; done; grep -q \" {at}/data\" /proc/mounts && exit 5; printf \"\" > {f}; ") };
    let (s, c) = p.run(&q(&format!("[ -f {at}/.oneos_stage ] || exit 3; {make}if [ -f {f} ]; then echo root-on; else echo root-off; fi")))?; match c { 3 => return Err("astraOS is not on this phone yet".into()), 4 => return Err("what lies there is not as astraOS makes it: nothing was changed".into()), 5 => return Err("astraOS is still open: start the phone once more, then again".into()), _ => {} }
    if s.contains("root-on") { Ok(true) } else if s.contains("root-off") { Ok(false) } else { Err(format!("the phone did not answer: {}", s.trim())) }
}
/// A file that stops being read when somebody says stop.
struct Halt<'a> { f: std::fs::File, n: u64, all: u64, tell: &'a mut dyn FnMut(&str, f32) -> bool }
impl std::io::Read for Halt<'_> { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { if !(self.tell)("image", (self.n as f32 / self.all.max(1) as f32).min(1.0)) { return Err(std::io::Error::other("stopped")); } let k = self.f.read(b)?; self.n += k as u64; Ok(k) } }
#[cfg(test)]
mod tests { use super::*;
    pub const S24: &str = include_str!("../../drivers/s24-ultra.txt");
    fn looked(bat: u32, root: bool) -> Looked { let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mobile/drivers"); make(Report::parse(S24), &crate::drivers(&d).unwrap().0, &crate::drivers(&d).unwrap().1, bat, false, 200 << 30, root) }
    #[test] fn what_is_in_the_way() { let d = shelf::tests::folder("b"); let b = shelf::here(&d).unwrap(); let l = looked(80, true); assert_eq!(l.name(), "Samsung Galaxy S24 Ultra"); assert!(l.against(&b).is_empty()); assert_eq!(looked(10, false).against(&b), [("root", false), ("battery", false)]); let mut c = b.clone(); c.phones = vec!["husky".into()]; c.sdk = Some(38); assert_eq!(l.against(&c), [("phone", false), ("old", false)]); let j = l.json(Some(&b)); assert_eq!(j["parts"].as_array().unwrap().len(), 15); assert!(j["parts"].as_array().unwrap().iter().any(|p| p["is"] == "soon")); std::fs::remove_dir_all(d).unwrap(); }
    #[test] fn the_drivers_as_one_file() { let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mobile/drivers"); let mut m = BTreeMap::new(); crate::gather(&d, &d, &mut m); let f = std::env::temp_dir().join(format!("astra-drivers-{}", std::process::id())); std::fs::write(&f, bundle(&m).unwrap()).unwrap(); let (a, b) = (crate::drivers(&d).unwrap(), crate::drivers(&f).unwrap()); assert_eq!(a.0.len(), 15); assert_eq!(a.1, b.1); for (x, y) in a.0.iter().zip(&b.0) { assert_eq!(x.files, y.files); } std::fs::remove_file(f).unwrap(); }
    #[cfg(unix)] #[test] fn the_drivers_unpack() { let l = looked(80, true); let t = bundle(&l.chosen.lay).unwrap(); let d = std::env::temp_dir().join(format!("astra-tar-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); std::fs::write(d.join("t"), t).unwrap(); let o = std::process::Command::new("tar").args(["-xf", "t"]).current_dir(&d).output().unwrap(); assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr)); for (n, b) in &l.chosen.lay { assert_eq!(&std::fs::read(d.join(n)).unwrap(), b, "{n}"); } std::fs::remove_dir_all(d).unwrap(); }
}
