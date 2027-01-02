//! What can be asked for.
use crate::people::{self, Person};
use crate::session::Next;
use crate::sock::Peer;
use crate::{log, now};
use serde_json::{json, Value};
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering::SeqCst;

type Out = Result<Value, String>;
/// An update waits for the restart (gone with it, as all in /run).
const FRESH: &str = "/run/astra-updated";
/// One at a time works on the packages.
pub static PACKS: std::sync::Mutex<()> = std::sync::Mutex::new(());
pub fn packs() -> std::sync::MutexGuard<'static, ()> { PACKS.lock().unwrap_or_else(|e| e.into_inner()) }
fn text(p: &str) -> String { std::fs::read_to_string(p).unwrap_or_default().trim().to_string() }
fn sh(p: &str, a: &[&str]) -> Out { let o = Command::new(p).args(a).env("LC_ALL", "C").stdin(Stdio::null()).output().map_err(|e| format!("{p}: {e}"))?; if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).trim().into()) } else { let e = String::from_utf8_lossy(&o.stderr); let e = if e.trim().is_empty() { String::from_utf8_lossy(&o.stdout) } else { e }; Err(e.trim().lines().last().unwrap_or("it did not work").into()) } }
/// The person at the keyboard says that it is really them.
fn sure(p: &Peer, w: &Value) -> Result<String, String> { if p.uid == 0 { return Ok("root".into()); } let u = person(p)?; if people::check(&u, w["word"].as_str().unwrap_or("")) { Ok(u) } else { Err("Incorrect password".into()) } }
fn person(p: &Peer) -> Result<String, String> { std::fs::read_to_string("/etc/passwd").unwrap_or_default().lines().find_map(|l| { let f: Vec<&str> = l.split(':').collect(); (f.len() > 3 && f[2] == p.uid.to_string()).then(|| f[0].to_string()) }).ok_or("who?".into()) }

pub fn work(what: &str, w: &Value, p: &Peer, say: &mut dyn FnMut(Value)) -> Out {
    let s = |k: &str| w[k].as_str().unwrap_or("").to_string(); let setup = now().setup.load(SeqCst); let rescue = now().rescue.load(SeqCst);
    match what {
        "keylight" => { let v = w.as_f64().unwrap_or(0.0).clamp(0.0, 1.0); for e in std::fs::read_dir("/sys/class/leds").into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().contains("kbd_backlight")) { let d = e.path(); let m: f64 = text(&d.join("max_brightness").display().to_string()).parse().unwrap_or(1.0); let _ = std::fs::write(d.join("brightness"), format!("{}", (v * m).ceil())); } Ok(Value::Null) }
        "light" => { let v = w.as_f64().unwrap_or(1.0).clamp(0.01, 1.0); for e in std::fs::read_dir("/sys/class/backlight").into_iter().flatten().flatten() { let d = e.path(); let m: f64 = text(&d.join("max_brightness").display().to_string()).parse().unwrap_or(100.0); let _ = std::fs::write(d.join("brightness"), format!("{}", (v * m).round().max(1.0))); } let _ = std::fs::create_dir_all("/var/lib/astra"); let _ = std::fs::write("/var/lib/astra/light", v.to_string()); Ok(Value::Null) }
        // the desktop says whether pictures appear on the screen; what can be known and chosen of a driver that starts on request
        "screen" => { if p.pid != now().board.load(SeqCst) && p.uid != 0 { return Err("not you".into()); } if w == "seen" { crate::card::seen(); return Ok(Value::Null); } crate::card::said(crate::card::STATE.as_ref(), w == "good") } "card" => Ok(crate::card::look()), "card.want" => crate::card::want(w["on"] == true),
        "check" => { let u = s("user"); if p.uid != 0 && person(p)? != u { return Err("not yours".into()); } if people::check(&u, &s("word")) { crate::card::seen(); crate::sleep::seen(); Ok(true.into()) } else { Err("wrong".into()) } }
        "unblock" => Ok(crate::unblock::state()), "unblock.set" => crate::unblock::set(w),
        "woken" => { crate::sleep::seen(); Ok(Value::Null) } "sleep.word" => Ok(crate::sleep::word()), "sleep.look" => Ok(crate::sleep::look()), "sleep.want" => crate::sleep::want(w["on"] == true),
        "power" => { let k = w.as_str().unwrap_or(""); log(&format!("power: {k}")); if k != "sleep" { crate::sleep::seen(); } match k {
            "sleep" => crate::sleep::go(),
            "restart" => { sync(); sh("/usr/sbin/reboot", &[]) } "off" => { sync(); sh("/usr/sbin/poweroff", &[]) }
            // (it is forgotten that nobody was seen at the screen, and nothing is left out)
            "normal" => { crate::card::want(true)?; sync(); sh("/usr/sbin/reboot", &[]) }
            "recovery" => { crate::rescue::ask()?; sync(); sh("/usr/sbin/reboot", &[]) }
            "logout" => { end_board(Next { user: person(p)?, open: false }); Ok(Value::Null) } _ => Err("which?".into()) } }
        "zone" => { let z = w.as_str().unwrap_or(""); let f = format!("/usr/share/zoneinfo/{z}"); if z.contains("..") || !std::path::Path::new(&f).is_file() { return Err("There is no such time zone".into()); } let t = "/etc/localtime.new"; let _ = std::fs::remove_file(t); std::os::unix::fs::symlink(&f, t).map_err(|e| e.to_string())?; std::fs::rename(t, "/etc/localtime").map_err(|e| e.to_string())?; let _ = std::fs::write("/etc/timezone", format!("{z}\n")); let _ = sh("hwclock", &["-w"]); Ok(Value::Null) }
        "time" => { sure(p, w)?; sh("date", &["-s", &format!("@{}", w["at"].as_i64().ok_or("when?")?)])?; let _ = sh("hwclock", &["-w"]); Ok(Value::Null) }
        "host" => { let n: String = w.as_str().unwrap_or("").to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect(); let n = n.trim_matches('-').to_string(); if n.is_empty() || n.len() > 40 { return Err("This name cannot be used".into()); } std::fs::write("/etc/hostname", format!("{n}\n")).map_err(|e| e.to_string())?; let c = std::ffi::CString::new(n.clone()).unwrap(); unsafe { libc::sethostname(c.as_ptr(), n.len() as _); } let h = std::fs::read_to_string("/etc/hosts").unwrap_or_default(); let mut l: Vec<String> = h.lines().filter(|l| !l.starts_with("127.0.1.1")).map(String::from).collect(); l.insert(l.len().min(1), format!("127.0.1.1\t{n}")); let _ = std::fs::write("/etc/hosts", l.join("\n") + "\n"); Ok(n.into()) }
        "saver" => { let v = match w { Value::Bool(true) => "power-saver", Value::Bool(false) => "balanced", x => x.as_str().unwrap_or("balanced") }; sh("dbus-send", &["--system", "--print-reply", "--dest=net.hadess.PowerProfiles", "/net/hadess/PowerProfiles", "org.freedesktop.DBus.Properties.Set", "string:net.hadess.PowerProfiles", "string:ActiveProfile", &format!("variant:string:{v}")])?; Ok(Value::Null) }
        // accounts
        "user.first" => { if !setup && p.uid != 0 { return Err("An account already exists".into()); } let r = people::make(w)?; crate::card::seen(); if let Some(z) = w["zone"].as_str() { let _ = work("zone", &z.into(), p, say); } if let Some(l) = w["lang"].as_str() { let _ = std::fs::write("/etc/locale.conf", format!("LANG={l}_{}.UTF-8\n", s("region"))); } let h = format!("{}-astra", s("user")); let _ = work("host", &h.into(), p, say); /* (the base: Debian, or FreeTNU from the next start on) */ if s("base") == "freetnu" { if let Err(e) = crate::base::want(&json!({ "to": "freetnu", "keep": w["keep"] != false })) { log(&format!("first setup: base: {e}")); } else { people::both(&s("user"), &s("word")); } } Ok(r) }
        "user.done" => { if !setup { return Err("nothing to do".into()); } let a = people::load(); let u = a.all.first().ok_or("nobody yet")?; crate::card::seen(); end_board(Next { user: u.user.clone(), open: true }); Ok(Value::Null) }
        "user.all" => { let a = people::load(); let me = person(p).unwrap_or_default(); Ok(a.all.iter().map(|x| json!({ "user": x.user, "name": x.name, "face": x.face, "then": x.then, "auto": x.auto, "me": x.user == me })).collect::<Vec<_>>().into()) }
        "user.add" => { sure(p, &json!({ "word": s("mine") }))?; let last = people::load().last; let r = people::make(w)?; let mut a = people::load(); a.last = last; people::save(&a); Ok(r) }
        "user.remove" => { sure(p, w)?; people::remove(&s("user")) }
        "user.word" => { let u = sure(p, w)?; if people::word(&u, &s("new")) { Ok(Value::Null) } else { Err("This password cannot be used".into()) } }
        "user.name" => { let u = person(p)?; let n = s("name").replace([':', ',', '\n'], " "); if n.trim().is_empty() { return Err("Enter a name".into()); } sh("usermod", &["-c", &n, &u])?; edit(&u, |x| x.name = n.clone()); Ok(Value::Null) }
        "user.login" => { let u = sure(p, w)?; people::rename(&u, s("name").trim()) }
        "user.face" => { let u = person(p)?; let f = s("face"); people::face(&people::pw(&u).ok_or("no such person")?, &f); Ok(Value::Null) }
        "user.auto" => { let u = sure(p, w)?; let on = w["on"] == true; edit(&u, |x| x.auto = on); Ok(Value::Null) }
        // fingerprints: whoever adds or removes one shows first who they are
        "finger.state" | "finger.stop" | "finger.wait" | "finger.add" | "finger.remove" => { if setup || rescue { return Err("not now".into()); } let k = &what[7..]; let u = if matches!(k, "add" | "remove") { sure(p, w)? } else { person(p)? }; let u = if p.uid == 0 { s("user") } else { u }; crate::finger::work(k, w, &u, say) }
        "user.switch" => { let u = s("user"); if !people::load().all.iter().any(|x| x.user == u) || !people::check(&u, &s("word")) { return Err("wrong".into()); } let mut a = people::load(); a.last = u.clone(); people::save(&a); end_board(Next { user: u, open: true }); Ok(Value::Null) }
        // is this computer activated? (the server says so)
        // (whoever sets a computer up sees what it is made of; so does the system itself)
        "parts" => { if !setup && !rescue && !crate::device::live() && p.uid != 0 { return Err("not now".into()); } Ok(crate::parts::look()) }
        "device" => Ok(crate::device::look()), "device.check" => { crate::device::check()?; Ok(crate::device::look()) }
        // the rights of the administrator. What is asked for is the password of whoever has set the computer up
        "admin" | "admin.look" => {
            if setup || rescue { return Err("not now".into()); } let u = person(p)?; let a = people::load(); let owner = people::owner(&a, &u); if what == "admin.look" { return Ok(json!({ "on": people::wheel(&u), "ask": if owner == u { Value::Null } else { a.all[0].name.clone().into() } })); }
            let on = w["on"] == true; let who = if on { &owner } else { &u }; if !people::check(who, &s("word")) { return Err("Incorrect password".into()); } log(&format!("rights of the administrator: {u}: {on}")); crate::device::admin(&u, on)?; Ok(Value::Null)
        }
        "developer" => { let u = sure(p, w)?; if w["on"] != true { crate::device::open(None)?; return Ok(Value::Null); } if crate::device::check()?.dev.is_empty() { return Err("Your astraID does not have developer access".into()); } log(&format!("developer options: {u}")); crate::device::open(Some(&u))?; Ok(Value::Null) }
        // what the Market has from the system itself: only what its list names, so
        // nobody has to be an administrator for it
        "app.get" => fetch(&s("name"), say),
        "app.drop" => { let n = s("name"); known(&n)?; let _one = PACKS.lock().unwrap_or_else(|e| e.into_inner()); log(&format!("{what}: {n}")); let k = known(&n)?; if n == crate::drivers::NVIDIA { return crate::nvidia::drop(); } let l = names(&k); if l.is_empty() || k["fixed"] == true { return Err("This is part of astraOS".into()); } crate::apt::remove(&l.iter().map(|s| s.as_str()).collect::<Vec<_>>(), say)?; Ok(Value::Null) }
        // the parts of this computer and their drivers; which of them to fetch
        "drivers" => Ok(crate::drivers::look()), "drivers.state" => { let mut v = crate::drivers::state(); v["base"] = crate::base::state(); Ok(v) }, "drivers.want" => if crate::device::live() { Err("not now".into()) } else { crate::drivers::want(w) }, "drivers.seen" => crate::drivers::seen(),
        // which of the two kernels starts (crates/init/src/other.rs)
        "kernel" => Ok(format!("{}{}", ground::other::tell(), ground::base::tell(std::path::Path::new("/"))).lines().filter_map(|l| l.split_once(' ')).map(|(k, v)| (k.to_string(), Value::from(v.trim()))).collect::<serde_json::Map<_, _>>().into()),
        "kernel.want" => { let u = sure(p, w)?; let to = s("to"); if !matches!(to.as_str(), "auto" | "linux" | "freetnu") { return Err("?".into()); } log(&format!("{u}: kernel: {to}")); run("/System/Core/astra-init", &["other", &to], say) }
        // (FreeTNU runs on trial, and somebody has looked)
        "kernel.keep" | "kernel.back" => { log(what); run("/System/Core/astra-init", &["other", &what[7..]], say) }
        // the whole base (base.rs): what the other one has, and the change to it
        "base.look" => crate::base::look(),
        "base.state" => Ok(crate::base::state()), "base.change" => { let u = sure(p, w)?; log(&format!("{u}: base: {}", w["to"])); let r = crate::base::want(w)?; if w["to"] == ground::base::FREETNU && u != "root" { people::both(&u, w["word"].as_str().unwrap_or("")); } Ok(r) } "base.drop" => { let u = sure(p, w)?; log(&format!("{u}: base: the other one goes")); crate::base::drop() } "base.stop" => { person(p)?; crate::base::stop() }
        // programs of the system, for people who develop
        "pkg" => { sure(p, w)?; let op = s("op"); let n = s("name"); if !people::load().developer { return Err("Turn on the developer options first".into()); } if !matches!(op.as_str(), "install" | "remove" | "update") || n.starts_with('-') || n.contains(char::is_whitespace) { return Err("what?".into()); } let _one = PACKS.lock().unwrap_or_else(|e| e.into_inner()); log(&format!("pkg: {op} {n}")); match op.as_str() { "update" => crate::apt::update()?, "install" => crate::apt::install(&[&n], say)?, _ => crate::apt::remove(&[&n], say)? } Ok(Value::Null) }
        "update.look" => look(), "update.state" => { let mut v = crate::update::state(); v["ready"] = std::path::Path::new(FRESH).exists().into(); Ok(v) } "update.hold" => crate::update::hold(w["on"] == true), "update.all" => crate::update::versions(),
        // (an older one is a step back: not for everybody who has a window open)
        "update.go" => { let one = w["version"].as_str(); if one.is_some() && !rescue { sure(p, w)?; } crate::update::go(w["again"] == true || one.is_some(), one, &look, &mut |file, say| { let _one = PACKS.lock().unwrap_or_else(|e| e.into_inner()); let mut a = vec!["apply", "-y", "--progress"]; if let Some(f) = file { a.push(f); } run("astra-update", &a, say) }, &mut |say| {
            // (what comes in packages is not part of it; the new system starts without them too)
            let _one = PACKS.lock().unwrap_or_else(|e| e.into_inner()); if let Err(e) = crate::apt::update().and_then(|_| crate::apt::get(&["dist-upgrade"], say)) { log(&format!("packages: {e}")); } let _ = std::fs::write(FRESH, one.map(String::from).or_else(|| look().ok().and_then(|v| v["version"].as_str().map(String::from))).unwrap_or_default());
        }, say) }
        x if x.starts_with("rescue.") => { if !rescue && p.uid != 0 { return Err("This is for the Recovery Tool".into()); } crate::rescue::work(what, w, say) }
        "update.back" => { if !rescue { sure(p, w)?; } run("astra-update", &["rollback", "-y", "--last"], say) }
        // (a disk inside the computer is only touched by who knows the password)
        "disk.all" => crate::disk::work(what, w, p, say),
        // none is there: everything is asked once more, and what comes of it told
        "disk.wake" => { if !setup && !rescue && p.uid != 0 && !std::path::Path::new("/run/astra-live").exists() { return Err("Only the setup asks for this".into()); } let why = crate::storage::wake(); Ok(json!({ "all": crate::disk::all(), "why": why["why"], "lines": why["lines"] })) }
        // from the stick: what is there, and putting the system on a disk
        "disk.inside" => { if !setup && !rescue && p.uid != 0 && !std::path::Path::new("/run/astra-live").exists() { return Err("Only the setup asks for this".into()); } Ok(crate::start::inside()) }
        "disk.found" => Ok(if crate::device::live() { crate::install::found() } else { vec![] }.into()), "disk.install" => { crate::start::calm(); crate::install::run(w, say) }
        x if x.starts_with("disk.") => { let live = setup || std::path::Path::new("/run/astra-live").exists(); let d = s("disk"); let part = s("part"); let out = crate::disk::all().iter().any(|k| k["out"] == true && (k["dev"] == d.as_str() || k["parts"].as_array().is_some_and(|l| l.iter().any(|q| q["dev"] == part.as_str())))); /* (opening one is not changing it: who may administer the computer is not asked; another one gives the word of somebody who may) */ let may = |u: &str| crate::people::wheel(u); if matches!(x, "disk.open" | "disk.shut") && !live && !out { let me = person(p)?; if p.uid != 0 && !may(&me) && !crate::people::load().all.iter().any(|q| may(&q.user) && crate::people::check(&q.user, &s("word"))) { return Err("Incorrect password".into()); } } else if !live && !out && !(rescue && x == "disk.check") { sure(p, w)?; } log(&format!("{x}: {d}{part}")); crate::start::calm(); crate::disk::work(what, w, p, say) }
        _ => Err(format!("{what}: unknown")),
    }
}
/// What the server of the updates has for this computer.
fn look() -> Out { let t = sh("astra-update", &["check", "--porcelain"]).map(|v| v.as_str().unwrap_or("").to_string())?; let mut o = serde_json::Map::new(); for l in t.lines() { if let Some((k, v)) = l.split_once('=') { o.insert(k.into(), v.trim_matches('"').into()); } } if let Ok(v) = std::fs::read_to_string(FRESH) { o.insert("ready".into(), v.trim().into()); } Ok(Value::Object(o)) }
/// How far, in "@progress 42 text" or "42%".
fn far(l: &str) -> Option<f64> { l.strip_prefix("@progress ").and_then(|r| r.split(' ').next()?.parse::<f64>().ok()).or_else(|| l.split(|c: char| !c.is_ascii_digit() && c != '%' && c != '.').find_map(|w| w.strip_suffix('%')?.parse().ok())).map(|p| (p / 100.0).clamp(0.0, 1.0)) }
fn sync() { unsafe { libc::sync(); } }
fn edit(u: &str, f: impl Fn(&mut Person)) { let mut a = people::load(); for x in &mut a.all { if x.user == u { f(x); } } people::save(&a); }
/// The desktop ends and comes back for `n`.
fn end_board(n: Next) { *now().next.lock().unwrap() = Some(n); let p = now().board.load(SeqCst); if p > 0 { unsafe { libc::kill(p, libc::SIGTERM); } } }
/// Does the Market have it, from Debian or from who makes it?
pub fn market(n: &str) -> bool { known(n).is_ok() }
fn known(n: &str) -> Out { let l: Vec<Value> = serde_json::from_str(&text("/System/Library/Astra/linux/packs.json")).unwrap_or_default(); l.into_iter().find(|x| x["pack"] == n).ok_or("Not available in the Market".into()) }
/// The packages of Debian that belong to it.
fn names(k: &Value) -> Vec<String> { k["apt"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect() }
pub fn fetch(n: &str, say: &mut dyn FnMut(Value)) -> Out {
    let k = known(n)?; let _one = PACKS.lock().unwrap_or_else(|e| e.into_inner()); log(&format!("app.get: {n}")); say(json!({ "text": "", "part": 0.0 })); if n == crate::drivers::NVIDIA { return crate::nvidia::get(say); }
    if k["both"] == true { crate::apt::both()?; } let l = names(&k); if !l.is_empty() { crate::apt::install(&l.iter().map(|s| s.as_str()).collect::<Vec<_>>(), say)?; } Ok(Value::Null)
}
/// Something that takes a while: what it says is passed on.
pub fn run(p: &str, a: &[&str], say: &mut dyn FnMut(Value)) -> Out {
    use std::io::Read; let mut c = Command::new(p).args(a).env("LC_ALL", "C").env("TERM", "dumb").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("{p}: {e}"))?; let mut er = c.stderr.take().unwrap(); let t = std::thread::spawn(move || { let mut s = String::new(); let _ = er.read_to_string(&mut s); s }); let mut o = c.stdout.take().unwrap(); let mut last = String::new(); let mut line = vec![]; let mut b = [0u8; 4096];
    while let Ok(n) = o.read(&mut b) { if n == 0 { break; } for &x in &b[..n] { if x == b'\n' || x == b'\r' { let l = String::from_utf8_lossy(&line).trim().to_string(); line.clear(); if l.is_empty() { continue; } say(json!({ "text": l, "part": far(&l) })); last = l; } else { line.push(x); } } }
    let ok = c.wait().is_ok_and(|s| s.success()); let e = t.join().unwrap_or_default(); if ok { Ok(last.into()) } else { Err(e.trim().lines().last().unwrap_or(&last).into()) }
}
#[cfg(test)]
#[test] fn how_far() { assert_eq!(far("@progress 42 Writing files"), Some(0.42)); assert_eq!(far("#### 7.5%"), Some(0.075)); assert_eq!(far("Unpacking 12 files"), None); }
