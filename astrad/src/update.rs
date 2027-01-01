//! A new version of the system: brought in a part at a time, so that it can be
//! paused and goes on where it was (also after a restart, or when the network
//! has been away), and then installed by astra-update, which looks at its
//! signature. How far it is can be asked at any time, by any window.
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{atomic::{AtomicBool, Ordering::SeqCst}, Mutex};
use std::time::{Duration, Instant};

type Out = Result<Value, String>;
const DIR: &str = "/var/astra-update/incoming";
/// The lists for other processors have their name at the end (as astra-update knows).
#[cfg(target_arch = "x86_64")] const SUFFIX: &str = "";
#[cfg(not(target_arch = "x86_64"))] const SUFFIX: &str = "-aarch64";
/// So long without a byte, and it is given up.
const GONE: Duration = Duration::from_secs(600);
static ON: AtomicBool = AtomicBool::new(false);
static HOLD: AtomicBool = AtomicBool::new(false);
/// Nobody wants it any more.
static DROP: AtomicBool = AtomicBool::new(false);
pub fn busy() -> bool { ON.load(SeqCst) }
pub fn stop() { if ON.load(SeqCst) && AT.lock().unwrap()["step"] == "bring" { DROP.store(true, SeqCst); } }
static AT: Mutex<Value> = Mutex::new(Value::Null);
/// The bundle that was brought last.
static FILE: Mutex<Option<String>> = Mutex::new(None);

/// {on, held, step: bring | install | parts, part, got, size, version, error}
pub fn state() -> Value { let mut v = AT.lock().unwrap().clone(); if !v.is_object() { v = json!({}); } v["on"] = ON.load(SeqCst).into(); v["held"] = HOLD.load(SeqCst).into(); v }
fn at(v: Value, say: &mut dyn FnMut(Value)) { { let mut a = AT.lock().unwrap(); if !a.is_object() { *a = json!({}); } for (k, x) in v.as_object().unwrap() { a[k] = x.clone(); } } say(state()); }
/// Only while it is brought: what is being installed is not stopped half-way.
pub fn hold(on: bool) -> Out { if on && AT.lock().unwrap()["step"] != "bring" { return Err("It is being installed already".into()); } HOLD.store(on, SeqCst); Ok(state()) }

pub fn curl(a: &[&str]) -> Result<Vec<u8>, String> { let o = Command::new("curl").args(["-fsSL", "--connect-timeout", "10", "--max-time", "40"]).args(a).stdin(Stdio::null()).output().map_err(|e| format!("curl: {e}"))?; if o.status.success() { Ok(o.stdout) } else { Err("The update server cannot be reached.".into()) } }
fn nums(v: &str) -> Vec<u32> { v.split('.').map(|x| x.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0)).collect() }
fn here() -> String { std::fs::read_to_string("/etc/os-release").unwrap_or_default().lines().find_map(|l| l.strip_prefix("VERSION_ID=")).map(|v| v.trim_matches('"').to_string()).unwrap_or_default() }
fn size(p: &Path) -> u64 { std::fs::metadata(p).map_or(0, |m| m.len()) }

/// A mirror (Mirror= in astra-update.conf) may have a copy of the bundle, and be faster than the server. It is only
/// asked how long its copy is (a question for a part of a file that is still on its way to it would end it). What is new is said by the server alone.
fn copy(mirror: &str, name: &str, all: u64) -> Option<String> {
    let u = format!("{}/{name}", mirror.trim_end_matches('/')); if !mirror.starts_with("http") { return None; } let o = Command::new("curl").args(["-fsSL", "--connect-timeout", "6", "--max-time", "12", "-I", &u]).stdin(Stdio::null()).output().ok()?; let h = String::from_utf8_lossy(&o.stdout).to_lowercase();
    (o.status.success() && h.lines().filter_map(|l| l.strip_prefix("content-length:")?.trim().parse::<u64>().ok()).next_back() == Some(all)).then_some(u)
}
/// The room on the disk at this place, in bytes.
pub fn free(at: &str) -> u64 { let c = std::ffi::CString::new(at).unwrap_or_default(); let mut s: libc::statvfs = unsafe { std::mem::zeroed() }; if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 { return u64::MAX; } s.f_bavail as u64 * s.f_frsize as u64 }
pub fn sum(p: &Path) -> std::io::Result<String> { use sha2::Digest; use std::io::Read; let mut f = std::fs::File::open(p)?; let mut h = sha2::Sha256::new(); let mut b = vec![0u8; 1 << 20]; loop { let n = f.read(&mut b)?; if n == 0 { break; } h.update(&b[..n]); } Ok(h.finalize().iter().map(|x| format!("{x:02x}")).collect()) }
/// Slower than this for a while (bytes in a second), and the copy is left for the server.
const LAZY: &str = "60000";
/// The first of `urls` into `to`, from where it was. The others are for when it fails: it is taken off the list then,
/// and the next one goes on at the same place.
fn bring(urls: &mut Vec<String>, to: &Path, all: u64, gone: Duration, held: &dyn Fn() -> bool, now: &mut dyn FnMut(u64)) -> Result<(), String> {
    let mut last = (size(to), Instant::now()); if last.0 > all { let _ = std::fs::remove_file(to); last.0 = 0; } let mut wait = 1;
    loop {
        now(size(to)); if size(to) == all { return Ok(()); } if DROP.swap(false, SeqCst) { let _ = std::fs::remove_file(to); return Err("stopped".into()); } if held() { std::thread::sleep(Duration::from_millis(200)); last.1 = Instant::now(); continue; }
        let spare = urls.len() > 1; let mut c = Command::new("curl").args(["-fsSL", "--connect-timeout", "10", "--speed-time", if spare { "15" } else { "30" }, "--speed-limit", if spare { LAZY } else { "1" }, "-C", "-", "-o"]).arg(to).arg(&urls[0]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| format!("curl: {e}"))?;
        let done = loop { if let Ok(Some(s)) = c.try_wait() { break s.code(); } let n = size(to); if n != last.0 { last = (n, Instant::now()); wait = 1; } now(n); if held() || DROP.load(SeqCst) { let _ = c.kill(); let _ = c.wait(); break None; } std::thread::sleep(Duration::from_millis(250)); };
        if held() { continue; } if size(to) == all { continue; }
        if spare && size(to) < all { crate::log(&format!("update: the copy at {} stopped at {} of {all} (curl: {done:?}), the server goes on", urls[0], size(to))); urls.remove(0); continue; }
        // (more than there should be, or a server that begins at the front)
        if size(to) > all || matches!(done, Some(33 | 36)) { let _ = std::fs::remove_file(to); }
        if done == Some(22) || last.1.elapsed() > gone { return Err(if done == Some(22) { "The server does not have this version any more".into() } else { "The update server cannot be reached.".into() }); }
        for _ in 0..wait * 5 { if held() { break; } std::thread::sleep(Duration::from_millis(200)); } wait = (wait * 2).min(20);
    }
}
fn conf(k: &str) -> String { std::fs::read_to_string("/etc/astra-update.conf").unwrap_or_default().lines().find_map(|l| l.strip_prefix(&format!("{k}=")).map(|v| v.trim().to_string())).unwrap_or_default() }
fn field(t: &str, k: &str) -> String { t.lines().find_map(|l| l.strip_prefix(&format!("{k}:")).map(|v| v.trim().to_string())).unwrap_or_default() }

/// Where one version is, when the server is the page of a project at GitHub (which has the newest under "latest"):
/// the front of its address, and the same with a tag.
fn places(server: &str) -> Option<(String, String)> {
    let p = server.trim_end_matches('/').strip_prefix("https://github.com/")?.strip_suffix("/releases/latest/download")?; if p.split('/').count() != 2 { return None; }
    Some((format!("https://api.github.com/repos/{p}/releases?per_page=100"), format!("https://github.com/{p}/releases/download/")))
}
fn numbered(v: &str) -> bool { !v.is_empty() && v.len() < 20 && v.split('.').all(|x| !x.is_empty() && x.bytes().all(|c| c.is_ascii_digit())) }
/// The version that a tag is for: v27.0.8, or v27.0.8-2 when it was built once more before it came out.
fn of_tag(t: &str) -> Option<&str> { let n = t.strip_prefix('v')?; let (n, more) = n.split_once('-').unwrap_or((n, "1")); (numbered(n) && !more.is_empty() && more.bytes().all(|c| c.is_ascii_digit())).then_some(n) }
/// The versions among what the project has published that this kind of computer can be given, newest first.
fn given(all: &Value, list: &str, end: &str, here: &str) -> Vec<Value> {
    let mut v: Vec<Value> = all.as_array().into_iter().flatten().filter(|r| r["draft"] != true && r["prerelease"] != true).filter_map(|r| {
        let n = of_tag(r["tag_name"].as_str()?)?; let files = r["assets"].as_array()?; let has = |x: &str| files.iter().find(|a| a["name"] == x); has(list)?; has(&format!("{list}.sig"))?; let b = has(&format!("astraOS-{n}{end}.astraup"))?;
        Some(json!({ "version": n, "tag": r["tag_name"], "date": r["published_at"].as_str().map(|d| d.chars().take(10).collect::<String>()), "size": b["size"], "here": n == here }))
    }).collect(); v.sort_by_key(|x| std::cmp::Reverse(nums(x["version"].as_str().unwrap_or("")))); v
}
/// Every version there is. Which one is believed is decided by its signature, not by this list.
pub fn versions() -> Out {
    let (all, _) = places(&conf("Server")).ok_or("The list of versions cannot be loaded.")?; let b = curl(&["-A", "astraOS", "-H", "Accept: application/vnd.github+json", &all]).map_err(|_| "The list of versions cannot be loaded.")?;
    Ok(given(&serde_json::from_slice(&b).unwrap_or_default(), &format!("linux{SUFFIX}.manifest"), SUFFIX, &here()).into())
}

/// The bundle that `news` names, next to its signed list, where astra-update looks for it.
/// `one`: this version, whichever is the newest. `kind`: the whole system of one of the bases.
fn fetch(news: &Value, again: bool, one: Option<&str>, kind: Option<&str>, say: &mut dyn FnMut(Value)) -> Result<(), String> {
    *FILE.lock().unwrap() = None;
    let base = match one { Some(v) => { let (_, at) = places(&conf("Server")).filter(|_| numbered(v)).ok_or("The server does not have this version any more")?; let l = versions().unwrap_or_default(); let tag = l.as_array().and_then(|l| l.iter().find(|x| x["version"] == v)?["tag"].as_str()).map_or(format!("v{v}"), String::from); format!("{at}{tag}") }, None => conf("Server").trim_end_matches('/').to_string() }; let ch = kind.map(String::from).or(Some(conf("Channel"))).filter(|c| !c.is_empty()).unwrap_or("linux".into()); if base.is_empty() { return Ok(()); }
    let ch = format!("{ch}{SUFFIX}"); let man = curl(&[&format!("{base}/{ch}.manifest")])?; let sig = curl(&[&format!("{base}/{ch}.manifest.sig")])?; let t = String::from_utf8_lossy(&man).to_string(); let name = field(&t, "Bundle"); let all: u64 = field(&t, "Size").parse().unwrap_or(0);
    // (anything else: astra-update knows what to do)
    if all == 0 || name.contains('/') || ![".astraup", ".iso"].iter().any(|e| name.ends_with(e)) || !again && news["version"].as_str() != Some(&field(&t, "Version")) { return Ok(()); }
    if one.is_some_and(|v| v != field(&t, "Version")) { return Err("The server does not have this version any more".into()); }
    if again && one.is_none() && nums(&field(&t, "Version")) < nums(&here()) { return Err("The server has an older version than the one installed".into()); }
    let dir = PathBuf::from(DIR); std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?; let to = dir.join(&name); let part = dir.join(format!("{name}.part")); *FILE.lock().unwrap() = Some(to.display().to_string()); if size(&to) == all && dir.join(format!("{name}.manifest")).exists() { return Ok(()); }
    for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() { let n = e.file_name().to_string_lossy().to_string(); if (n.ends_with(".astraup.part") || n.ends_with(".iso.part")) && e.path() != part { let _ = std::fs::remove_file(e.path()); } }
    let mut last = u64::MAX; let t0 = Instant::now(); let mut told = Instant::now(); let from = size(&part);
    let here = format!("{base}/{name}"); let mut from_ = copy(&conf("Mirror"), &name, all).map_or(vec![here.clone()], |c| vec![c, here.clone()]); if from_.len() > 1 { crate::log(&format!("update: from {}", from_[0])); } let want = field(&t, "SHA256").to_lowercase();
    let mut now = |n: u64| { if n == last && told.elapsed().as_secs() < 2 { return; } last = n; told = Instant::now(); let v = (n.saturating_sub(from)) as f64 / t0.elapsed().as_secs_f64().max(0.5); at(json!({ "step": "bring", "got": n, "size": all, "part": n as f64 / all as f64, "left": if v > 1000.0 { json!((all - n) as f64 / v) } else { Value::Null } }), say); };
    let mirrored = from_.len() > 1; bring(&mut from_, &part, all, GONE, &|| HOLD.load(SeqCst), &mut now)?;
    // (a copy that is not one: once more, all of it from the server)
    if mirrored && want.len() == 64 && sum(&part).is_ok_and(|s| s != want) { crate::log("update: the copy is not the bundle that was signed, it comes from the server"); let _ = std::fs::remove_file(&part); bring(&mut vec![here], &part, all, GONE, &|| HOLD.load(SeqCst), &mut now)?; }
    // the list first: without it nobody would look at the signature
    for (x, d) in [("manifest", &man), ("manifest.sig", &sig)] { std::fs::write(dir.join(format!("{name}.{x}")), d).map_err(|e| e.to_string())?; } std::fs::rename(&part, &to).map_err(|e| e.to_string())
}
/// The newest whole system of a base: its version, its size, and the room that it takes.
pub fn whole(kind: &str) -> Result<(String, u64, u64), String> { let t = curl(&[&format!("{}/{kind}{SUFFIX}.manifest", conf("Server").trim_end_matches('/'))])?; let t = String::from_utf8_lossy(&t).to_string(); let n = |k: &str| field(&t, k).parse().unwrap_or(0); if n("Size") == 0 { return Err("The server does not have this base yet".into()); } Ok((field(&t, "Version"), n("Size"), n("Room"))) }
/// It is fetched and laid out, as an update is: whoever asks how far it is gets the same answers.
pub fn whole_go(kind: &str, install: &mut dyn FnMut(Option<&str>, &mut dyn FnMut(Value)) -> Out, say: &mut dyn FnMut(Value)) -> Out { all_of(true, None, Some(kind), &|| Ok(json!({ "version": whole(kind)?.0 })), install, &mut |_| {}, say) }
/// All of it. `look`: what the server has, `install` and `parts` do the rest.
/// `again`: also when this version is the one that is here; `one`: exactly this version, older ones too.
pub fn go(again: bool, one: Option<&str>, look: &dyn Fn() -> Out, install: &mut dyn FnMut(Option<&str>, &mut dyn FnMut(Value)) -> Out, parts: &mut dyn FnMut(&mut dyn FnMut(Value)), say: &mut dyn FnMut(Value)) -> Out { all_of(again, one, None, look, install, parts, say) }
fn all_of(again: bool, one: Option<&str>, kind: Option<&str>, look: &dyn Fn() -> Out, install: &mut dyn FnMut(Option<&str>, &mut dyn FnMut(Value)) -> Out, parts: &mut dyn FnMut(&mut dyn FnMut(Value)), say: &mut dyn FnMut(Value)) -> Out {
    // somebody has begun already: this window looks on
    if ON.swap(true, SeqCst) { while ON.load(SeqCst) { say(state()); std::thread::sleep(Duration::from_millis(500)); } return match AT.lock().unwrap()["error"].as_str() { Some(e) => Err(e.into()), None => Ok(Value::Null) }; }
    HOLD.store(false, SeqCst); DROP.store(false, SeqCst); *AT.lock().unwrap() = json!({ "step": "bring" });
    let r = (|| -> Out { let news = match one { Some(v) => json!({ "version": v }), None => look()? }; at(json!({ "version": news["version"], "size": news["size"].as_str().and_then(|x| x.parse::<u64>().ok()) }), say); fetch(&news, again, one, kind, say)?;
        at(json!({ "step": "install", "part": 0.0, "left": null }), say); HOLD.store(false, SeqCst); let file = if again { Some(FILE.lock().unwrap().clone().ok_or("The server does not have this version any more")?) } else { None }; let r = install(file.as_deref(), &mut |v| if let Some(k) = v["part"].as_f64() { at(json!({ "part": k }), say) })?;
        at(json!({ "step": "parts", "part": 0.0 }), say); parts(&mut |v| if let Some(k) = v["part"].as_f64() { at(json!({ "part": k }), say) }); Ok(r) })();
    if let Err(e) = &r { AT.lock().unwrap()["error"] = e.clone().into(); } HOLD.store(false, SeqCst); ON.store(false, SeqCst); r
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn one_of_them() {
        let (a, b) = places("https://github.com/some/thing/releases/latest/download/").unwrap(); assert_eq!((a.as_str(), b.as_str()), ("https://api.github.com/repos/some/thing/releases?per_page=100", "https://github.com/some/thing/releases/download/")); assert!(places("https://example.org/up").is_none() && places("https://github.com/some/releases/latest/download").is_none());
        assert_eq!((of_tag("v27.0.8-2"), of_tag("v27.0.8"), of_tag("v27.0.8-beta"), of_tag("v27.0.8-"), of_tag("words-1")), (Some("27.0.8"), Some("27.0.8"), None, None, None)); assert!(numbered("27.0.6") && !numbered("27.0.6/../x") && !numbered("") && !numbered("27..1"));
        let f = |n: &str| json!({ "name": n, "size": 7 }); let rel = |v: &str, l: Vec<Value>| json!({ "tag_name": v, "published_at": "2026-12-27T11:22:35Z", "assets": l });
        let all = json!([rel("v27.0.3", vec![f("astraOS-27.0.3.astraup"), f("linux.manifest"), f("linux.manifest.sig")]), rel("v27.0.10", vec![f("astraOS-27.0.10.astraup"), f("astraOS-27.0.10-aarch64.astraup"), f("linux.manifest"), f("linux.manifest.sig"), f("linux-aarch64.manifest"), f("linux-aarch64.manifest.sig")]), rel("words-1", vec![]), rel("v27.0.2", vec![f("astraOS-27.0.2.astraup"), f("linux.manifest")])]);
        let v = given(&all, "linux.manifest", "", "27.0.3"); assert_eq!(v.iter().map(|x| x["version"].as_str().unwrap()).collect::<Vec<_>>(), ["27.0.10", "27.0.3"]); assert!(v[1]["here"] == true && v[0]["date"] == "2026-12-27"); assert_eq!(given(&all, "linux-aarch64.manifest", "-aarch64", "").len(), 1);
    }
    #[test] fn older() { assert!(nums("27.2.1") < nums("27.3") && nums("27.9") < nums("27.10") && nums("27.3") == nums("27.3-beta")); }
    use std::io::{Read, Write};
    /// A server that sends slowly, breaks off, and knows where to go on.
    fn server(d: Vec<u8>, breaks: usize) -> (u16, std::sync::Arc<Mutex<Vec<u64>>>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); let p = l.local_addr().unwrap().port(); let seen = std::sync::Arc::new(Mutex::new(vec![])); let s2 = seen.clone();
        std::thread::spawn(move || for (i, c) in l.incoming().flatten().enumerate() { let mut c = c; let mut b = [0u8; 4096]; let n = c.read(&mut b).unwrap_or(0); let q = String::from_utf8_lossy(&b[..n]).to_string(); let from: usize = q.lines().find_map(|l| l.strip_prefix("Range: bytes=")?.split('-').next()?.parse().ok()).unwrap_or(0); if q.starts_with("HEAD ") { let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", d.len()); continue; } s2.lock().unwrap().push(from as u64);
            let _ = write!(c, "HTTP/1.1 {}\r\nContent-Length: {}\r\nContent-Range: bytes {from}-{}/{}\r\nConnection: close\r\n\r\n", if from > 0 { "206 Partial Content" } else { "200 OK" }, d.len() - from, d.len() - 1, d.len()); let end = if i < breaks { (from + d.len() / 3).min(d.len()) } else { d.len() }; for x in d[from..end].chunks(20_000) { if c.write_all(x).is_err() { break; } std::thread::sleep(Duration::from_millis(12)); } });
        (p, seen)
    }
    fn file(n: &str) -> PathBuf { let p = std::env::temp_dir().join(format!("astrad-{}-{n}", std::process::id())); let _ = std::fs::remove_file(&p); p }
    #[test] fn goes_on_where_it_was() { let d: Vec<u8> = (0..900_000u32).map(|x| (x * 7 % 251) as u8).collect(); let (p, seen) = server(d.clone(), 2); let f = file("a"); let mut l = vec![]; bring(&mut vec![format!("http://127.0.0.1:{p}/x")], &f, d.len() as u64, GONE, &|| false, &mut |n| l.push(n)).unwrap(); assert!(std::fs::read(&f).unwrap() == d); let s = seen.lock().unwrap().clone(); assert!(s.len() >= 3 && s[0] == 0 && s[1] > 0 && s[2] > s[1], "{s:?}"); assert!(l.windows(2).all(|w| w[1] >= w[0])); let _ = std::fs::remove_file(f); }
    #[test] fn paused() { let d: Vec<u8> = (0..2_000_000u32).map(|x| (x * 13 % 251) as u8).collect(); let (p, seen) = server(d.clone(), 0); let f = file("b"); let h = std::sync::Arc::new(AtomicBool::new(false)); let (h2, f2, n) = (h.clone(), f.clone(), d.len() as u64); let t = std::thread::spawn(move || bring(&mut vec![format!("http://127.0.0.1:{p}/x")], &f2, n, GONE, &|| h2.load(SeqCst), &mut |_| {})); std::thread::sleep(Duration::from_millis(700)); h.store(true, SeqCst); std::thread::sleep(Duration::from_millis(500)); let a = size(&f); std::thread::sleep(Duration::from_millis(700)); assert_eq!(a, size(&f)); assert!(a > 0 && a < n, "{a}"); h.store(false, SeqCst); t.join().unwrap().unwrap(); assert!(std::fs::read(&f).unwrap() == d); assert_eq!(seen.lock().unwrap().len(), 2); let _ = std::fs::remove_file(f); }
    /// A mirror that breaks off, one that has nothing, and one with something else.
    #[test] fn the_server_goes_on_where_the_mirror_stopped() {
        let d: Vec<u8> = (0..900_000u32).map(|x| (x * 11 % 251) as u8).collect(); let n = d.len() as u64; let (m, s1) = server(d.clone(), 9); let (p, s2) = server(d.clone(), 0); let f = file("d"); let u = |p: u16| format!("http://127.0.0.1:{p}/x");
        assert_eq!(copy(&format!("http://127.0.0.1:{m}/"), "x", n), Some(u(m))); assert_eq!(copy(&format!("http://127.0.0.1:{m}"), "x", n + 1), None); assert_eq!(copy("http://127.0.0.1:9", "x", n), None); assert_eq!(copy("", "x", n), None);
        let mut l = vec![u(m), u(p)]; bring(&mut l, &f, n, GONE, &|| false, &mut |_| {}).unwrap(); assert!(std::fs::read(&f).unwrap() == d); assert_eq!(l, [u(p)]); let (a, b) = (s1.lock().unwrap().clone(), s2.lock().unwrap().clone()); assert_eq!(a.last(), Some(&0)); assert!(b.len() == 1 && b[0] > 0, "{b:?}");
        assert_eq!(sum(&f).unwrap().len(), 64); let _ = std::fs::remove_file(&f); let mut l = vec!["http://127.0.0.1:9/x".to_string(), u(p)]; bring(&mut l, &f, n, GONE, &|| false, &mut |_| {}).unwrap(); assert!(std::fs::read(&f).unwrap() == d); let _ = std::fs::remove_file(f);
    }
    #[test] fn gives_up() { let f = file("c"); let e = bring(&mut vec!["http://127.0.0.1:9/x".into()], &f, 10, Duration::from_secs(1), &|| false, &mut |_| {}); assert!(e.is_err()); }
}
