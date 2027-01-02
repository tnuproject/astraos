//! Accounts.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Person { pub user: String, pub name: String, pub face: String, /// no password is asked for at the start
    pub auto: bool, /// has taken the rights of the administrator (sudo), with the password
    pub root: bool, /// the account name this one gets when the computer starts the next time
    #[serde(skip_serializing_if = "String::is_empty")] pub then: String }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct People { pub all: Vec<Person>, pub last: String, pub developer: bool }
const FILE: &str = "/etc/astra/people.json";
/// A broken file does not make the computer a new one: the last good one is
/// taken, or else whoever has a home here.
pub fn load() -> People {
    let last = format!("{FILE}.last"); let read = |f: &str| std::fs::read(f).ok().and_then(|b| Some((serde_json::from_slice::<People>(&b).ok()?, b))); if !Path::new(FILE).exists() { return People::default(); } match read(FILE) {
        Some((p, b)) => { if !p.all.is_empty() && std::fs::read(&last).ok().as_ref() != Some(&b) { let _ = home::files::keep(Path::new(&last), &b); } p }
        None => { crate::log("the list of people cannot be read"); let p = read(&last).map(|(p, _)| p).unwrap_or_else(|| here(&std::fs::read_to_string("/etc/passwd").unwrap_or_default())); save(&p); p } }
}
fn here(t: &str) -> People { let all: Vec<Person> = t.lines().filter_map(|l| { let f: Vec<&str> = l.split(':').collect(); (f.len() > 6 && f[2].parse::<u32>().is_ok_and(|u| (1000..60000).contains(&u)) && f[5].starts_with("/home/")).then(|| Person { user: f[0].into(), name: f[4].split(',').next().filter(|n| !n.is_empty()).unwrap_or(f[0]).into(), ..Default::default() }) }).collect(); People { last: all.first().map(|p| p.user.clone()).unwrap_or_default(), all, developer: false } }
#[test] fn who_has_a_home() { let p = here("root:x:0:0:root:/root:/bin/sh\nada:x:1000:1000:Ada Rossi,,,:/home/ada:/bin/sh\nbob:x:1001:1001::/home/bob:/bin/sh\nnobody:x:65534:65534::/:/bin/false\nxpra:x:990:990::/home/x:/bin/sh\n"); assert_eq!(p.all.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["Ada Rossi", "bob"]); assert_eq!(p.last, "ada"); }
pub fn save(p: &People) { let _ = home::files::keep(Path::new(FILE), &serde_json::to_vec_pretty(p).unwrap()); }

pub struct Pw { pub name: String, pub uid: u32, pub gid: u32, pub home: String, pub shell: String }
pub fn pw(n: &str) -> Option<Pw> { let t = std::fs::read_to_string("/etc/passwd").ok()?; t.lines().find_map(|l| { let f: Vec<&str> = l.split(':').collect(); if f.len() < 7 || f[0] != n { return None; } Some(Pw { name: n.into(), uid: f[2].parse().ok()?, gid: f[3].parse().ok()?, home: f[5].into(), shell: f[6].into() }) }) }
/// May this person use sudo?
pub fn wheel(user: &str) -> bool { std::fs::read_to_string("/etc/group").unwrap_or_default().lines().any(|l| { let f: Vec<&str> = l.split(':').collect(); f.len() == 4 && f[0] == "wheel" && f[3].split(',').any(|u| u == user) }) }
/// Whose password it takes to become an administrator: of whoever has set the computer up. Another account does not get there by itself.
pub fn owner(a: &People, user: &str) -> String { a.all.first().filter(|_| !wheel(user)).map_or(user.into(), |p| p.user.clone()) }
/// The groups of a person; the raw keyboard and disks are not for programs.
pub fn groups(p: &Pw) -> Vec<u32> { let t = std::fs::read_to_string("/etc/group").unwrap_or_default(); let mut v = vec![p.gid]; for l in t.lines() { let f: Vec<&str> = l.split(':').collect(); if f.len() == 4 && !matches!(f[0], "input" | "disk" | "tty" | "kmem") && f[3].split(',').any(|u| u == p.name) { if let Ok(g) = f[2].parse() { v.push(g); } } } v }
fn good(u: &str) -> bool { !u.is_empty() && u.len() < 32 && u.bytes().next().is_some_and(|c| c.is_ascii_lowercase()) && u.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-') }
fn feed(cmd: &str, args: &[&str], text: &str) -> bool { let Ok(mut c) = Command::new(cmd).args(args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { return false }; if let Some(mut i) = c.stdin.take() { let _ = i.write_all(text.as_bytes()); } c.wait().is_ok_and(|s| s.success()) }
/// Is this the person's password?
pub fn check(user: &str, word: &str) -> bool { if !good(user) || word.contains('\n') || word.contains('\0') { return false; } let h = hash(user); if h.is_empty() || h.starts_with(['!', '*']) { return false; }
    if let Some(ok) = older(&h, word) { if ok { self::word(user, word); } return ok; } let ok = feed("/usr/sbin/unix_chkpwd", &[user, "nonull"], &format!("{word}\0")); if ok && foreign(&h) && crate::apt::free() { self::word(user, word); } ok
}
/// Written by Debian (yescrypt): sudo, su and passwd of FreeTNU up to 1.0.1 know only $6$ and would refuse the right password. Debian knows that one too.
fn foreign(h: &str) -> bool { h.starts_with('$') && !h.starts_with("$6$") }
fn hash(user: &str) -> String { std::fs::read_to_string("/etc/shadow").unwrap_or_default().lines().find_map(|l| { let mut f = l.split(':'); (f.next() == Some(user)).then(|| f.next().unwrap_or("").to_string()) }).unwrap_or_default() }
/// Before the base becomes FreeTNU: the password that was just typed is written so that both know it, for those who come in without typing it. (Many rounds: as hard to guess as before.)
pub fn both(user: &str, word: &str) { if good(user) && foreign(&hash(user)) && check(user, word) && !feed("chpasswd", &["-c", "SHA512", "-s", "300000"], &format!("{user}:{word}\n")) { crate::log(&format!("{user}: the password stays as Debian writes it")); } }
#[test] fn whose_password() { assert!(foreign("$y$j9T$ab$cd") && foreign("$2b$05$ab")); assert!(!foreign("$6$ab$cd") && !foreign("!") && !foreign("")); }
/// As the first versions of astraOS wrote them: $tnu$SALT$sum of salt and password. The right one is written anew.
fn older(h: &str, word: &str) -> Option<bool> { use sha2::Digest; let (salt, sum) = h.strip_prefix("$tnu$")?.split_once('$')?; let d = sha2::Sha256::digest(format!("{salt}{word}").as_bytes()); Some(d.iter().map(|x| format!("{x:02x}")).collect::<String>() == sum) }
#[test] fn an_older_password() { let h = "$tnu$ab$fb8e20fc2e4c3f248c60c39bd652f3c1347298bb977b8b4d5903b85055620603"; assert_eq!(older(h, "x"), Some(false)); assert_eq!(older(h, "c"), Some(false)); assert_eq!(older("$6$a$b", "x"), None); let s = { use sha2::Digest; sha2::Sha256::digest(b"abhello").iter().map(|x| format!("{x:02x}")).collect::<String>() }; assert_eq!(older(&format!("$tnu$ab${s}"), "hello"), Some(true)); }
pub fn word(user: &str, word: &str) -> bool { good(user) && !word.is_empty() && !word.contains(['\n', '\0', ':']) && feed("chpasswd", &[], &format!("{user}:{word}\n")) }

/// Another account name: only while nobody is in can it change, so at the next start.
pub fn rename(user: &str, to: &str) -> Result<Value, String> {
    if !good(to) { return Err("This account name cannot be used".into()); } let mut a = load(); if to != user && (pw(to).is_some() || Path::new("/home").join(to).symlink_metadata().is_ok() || a.all.iter().any(|x| x.then == to && x.user != user)) { return Err("This account name is taken".into()); }
    for x in &mut a.all { if x.user == user { x.then = if to == user { String::new() } else { to.into() }; } } save(&a); Ok(Value::Null)
}
/// Before anybody is let in: those who asked for another account name get it. The
/// old folder stays as a way to the new one, for what programs have written down.
pub fn renames() {
    let mut a = load(); if a.all.iter().all(|x| x.then.is_empty()) { return; }
    for x in &mut a.all { let to = std::mem::take(&mut x.then); if to.is_empty() || pw(&to).is_some() { continue; } let Some(p) = pw(&x.user) else { continue }; let home = format!("/home/{to}"); let run = |c: &str, v: &[&str]| Command::new(c).args(v).status().is_ok_and(|s| s.success());
        if Path::new(&home).symlink_metadata().is_ok() || !run("usermod", &["-l", &to, &x.user]) { crate::log(&format!("the account {} could not be renamed", x.user)); continue; } let _ = run("groupmod", &["-n", &to, &x.user]);
        if p.home == format!("/home/{}", x.user) && std::fs::rename(&p.home, &home).is_ok() { if run("usermod", &["-d", &home, &to]) { let _ = std::os::unix::fs::symlink(&home, &p.home); } else { let _ = std::fs::rename(&home, &p.home); } }
        for f in ["/etc/subuid", "/etc/subgid"] { if let Ok(t) = std::fs::read_to_string(f) { let _ = home::files::keep(Path::new(f), t.lines().map(|l| match l.split_once(':') { Some((u, r)) if u == x.user => format!("{to}:{r}\n"), _ => format!("{l}\n") }).collect::<String>().as_bytes()); } }
        let _ = std::fs::rename(format!("/var/lib/astra/faces/{}", x.user), format!("/var/lib/astra/faces/{to}")); if a.last == x.user { a.last = to.clone(); } x.user = to; }
    save(&a);
}

/// What somebody with an account here may use.
const GROUPS: [&str; 12] = ["audio", "video", "render", "users", "netdev", "bluetooth", "plugdev", "dialout", "cdrom", "scanner", "lpadmin", "kvm"];
/// A new account with its folders and settings.
pub fn make(w: &Value) -> Result<Value, String> {
    let g = |k: &str| w[k].as_str().unwrap_or("").to_string(); let (user, name) = (g("user"), g("name").replace([':', ',', '\n'], " "));
    if !good(&user) { return Err("This account name cannot be used".into()); } if pw(&user).is_some() { return Err("This account name is taken".into()); } if g("word").is_empty() || g("word").contains(['\n', '\0', ':']) { return Err("This password cannot be used".into()); }
    let _ = std::fs::create_dir_all("/home"); let all = std::fs::read_to_string("/etc/group").unwrap_or_default(); let o = Command::new("useradd").args(["-m", "-c", &name, "-s", "/bin/bash", "-G", &GROUPS.iter().copied().filter(|g| all.lines().any(|l| l.split(':').next() == Some(g))).collect::<Vec<_>>().join(","), &user]).output().map_err(|e| e.to_string())?; if !o.status.success() { return Err(String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("useradd").into()); }
    let p = pw(&user).ok_or("the account was not made")?; if !word(&user, &g("word")) { let _ = Command::new("userdel").args(["-r", &user]).status(); return Err("This password cannot be used".into()); }
    for d in ["Applications", "Desktop", "Documents", "Downloads", "Music", "Pictures", "Videos", ".config/astra", ".local/share/astra"] { let _ = std::fs::create_dir_all(format!("{}/{d}", p.home)); }
    if w["settings"].is_object() { let _ = std::fs::write(format!("{}/.config/astra/settings.json", p.home), serde_json::to_vec_pretty(&w["settings"]).unwrap()); } if !g("model").is_empty() { let _ = std::fs::write(format!("{}/.config/astra/first.json", p.home), json!({ "model": g("model") }).to_string()); }
    // (who came in with their astraID while the computer was set up is in on the desktop too; only they may read this: crates/link)
    if w["id"].is_object() { use std::os::unix::fs::OpenOptionsExt; let _ = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(format!("{}/.config/astra/id.json", p.home)).and_then(|mut f| f.write_all(w["id"].to_string().as_bytes())); }
    own(&p.home, p.uid, p.gid); unsafe { let h = std::ffi::CString::new(p.home.clone()).unwrap(); libc::chmod(h.as_ptr(), 0o700); }
    let mut all = load(); all.all.retain(|x| x.user != user); /* (whoever sets the computer up may use sudo, with their password and nothing else) */ let first = all.all.is_empty(); all.all.push(Person { user: user.clone(), name, face: g("face"), auto: w["auto"] == true, ..Default::default() }); all.last = user.clone(); save(&all); face(&p, &g("face")); if first { if let Err(e) = crate::device::admin(&user, true) { crate::log(&format!("sudo: {user}: {e}")); } } Ok(Value::Null)
}
/// The picture of a person: one of ours by its name, or a file of theirs. A
/// copy lies where everybody can read it, for the screens before the desktop.
pub fn face(p: &Pw, f: &str) {
    let from = if f.starts_with('/') { std::path::PathBuf::from(f) } else { std::path::Path::new("/System/Library/Astra/faces").join(format!("{}.jpg", f.trim_start_matches("faces/").trim_end_matches(".jpg"))) }; let dir = std::path::Path::new("/var/lib/astra/faces"); let _ = std::fs::create_dir_all(dir); let to = dir.join(&p.name);
    // read with the rights of the person, never through a link
    if f.starts_with('/') && !std::fs::symlink_metadata(&from).is_ok_and(|m| { use std::os::unix::fs::MetadataExt; m.is_file() && m.uid() == p.uid && m.len() < 40 << 20 }) { return; }
    if let Ok(b) = std::fs::read(&from) { let _ = std::fs::write(&to, b); let mut a = load(); for x in &mut a.all { if x.user == p.name { x.face = to.display().to_string(); } } save(&a); }
}
fn own(p: &str, u: u32, g: u32) { let c = std::ffi::CString::new(p).unwrap(); unsafe { libc::lchown(c.as_ptr(), u, g); } if std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir()) { for e in std::fs::read_dir(p).into_iter().flatten().flatten() { own(&e.path().display().to_string(), u, g); } } }
pub fn remove(user: &str) -> Result<Value, String> { let mut a = load(); if a.all.len() < 2 { return Err("This is the only account".into()); } if !a.all.iter().any(|x| x.user == user) { return Err("There is no such account".into()); } if pw(user).is_some_and(|p| p.uid == crate::now().uid.load(std::sync::atomic::Ordering::SeqCst)) { return Err("This account is in use".into()); } crate::finger::gone(user); let ok = Command::new("userdel").args(["-r", user]).status().is_ok_and(|s| s.success()); if !ok { return Err("The account could not be removed".into()); } a.all.retain(|x| x.user != user); if a.last == user { a.last = a.all[0].user.clone(); } save(&a); Ok(Value::Null) }
