//! The desktop, and everything it needs beside it.
use crate::people::{self, Pw};
use crate::{log, now};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

/// Who comes next, and whether the door is open.
#[derive(Clone, Debug)]
pub struct Next { pub user: String, pub open: bool }
const SETUP: &str = "astra-setup";

/// The text console keeps quiet: neither its letters nor its keyboard.
pub struct Vt(i32);
impl Vt {
    pub fn take() -> Vt { let f = unsafe { libc::open(c"/dev/tty0".as_ptr(), libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC) }; if f >= 0 { unsafe { libc::ioctl(f, 0x4B3A as _, 1); libc::ioctl(f, 0x4B45 as _, 4); } } Vt(f) }
}
impl Drop for Vt { fn drop(&mut self) { if self.0 >= 0 { unsafe { libc::ioctl(self.0, 0x4B45 as _, 3); libc::ioctl(self.0, 0x4B3A as _, 0); libc::close(self.0); } } } }

fn path() -> &'static str { "/System/Core:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin:/usr/local/games:/usr/games:/var/tpkg/bin" }
/// The language and country for programs, as the C library calls them: only what it has. One that Debian knows
/// but that is not made yet is made meanwhile, for the next start.
fn tongue(lang: &str, reg: &str) -> String {
    static HAVE: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new(); let have = HAVE.get_or_init(|| Command::new("locale").arg("-a").output().map(|o| String::from_utf8_lossy(&o.stdout).lines().map(|l| l.to_lowercase().replace("utf-8", "utf8")).collect()).unwrap_or_default());
    let (n, main) = (format!("{}_{reg}", lang.split('-').next().unwrap_or("en")), match lang { "en" => "en_US", "it" => "it_IT", "es" => "es_ES", "fr" => "fr_FR", "de" => "de_DE", "pt" => "pt_PT", "es-419" => "es_MX", "pl" => "pl_PL", "tr" => "tr_TR", "ru" => "ru_RU", "uk" => "uk_UA", "ja" => "ja_JP", "ko" => "ko_KR", "zh" => "zh_CN", _ => "en_US" }); let has = |n: &str| have.contains(&format!("{}.utf8", n.to_lowercase())); if has(&n) { return format!("{n}.UTF-8"); }
    if std::path::Path::new("/usr/share/i18n/locales").join(&n).exists() { static ONCE: std::sync::Once = std::sync::Once::new(); let n = n.clone(); ONCE.call_once(|| { std::thread::spawn(move || { let f = "/etc/locale.gen"; let t = std::fs::read_to_string(f).unwrap_or_default(); let l = format!("{n}.UTF-8 UTF-8"); if !t.lines().any(|x| x == l) { let _ = std::fs::write(f, format!("{}\n{l}\n", t.trim_end())); } let ok = Command::new("locale-gen").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()); log(&format!("language: {l}: {ok}")); }); }); }
    if has(main) { format!("{main}.UTF-8") } else { "C.UTF-8".into() }
}
/// A program with the rights of this person, and no more; before all ordinary programs: from the start (`now`: SCHED_RR), or as soon as it asks (`may`). The
/// desktop does very little at a time but often; if it had to queue behind every busy program (Steam alone has
/// dozens), pictures would come late. The kernel sees to it that the others get some time in any case.
fn command_at(p: &Pw, prog: &str, now: i32, may: u64) -> Command {
    let mut c = Command::new(prog); let (uid, gid, g) = (p.uid, p.gid, people::groups(p)); let room = crate::login::room(uid); let run = format!("/run/user/{uid}"); let conf: serde_json::Value = std::fs::read(format!("{}/.config/astra/settings.json", p.home)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default(); let lang = conf["lang"].as_str().unwrap_or("en").to_string(); let reg = conf["region"].as_str().unwrap_or("US").to_string();
    c.env_clear().env("HOME", &p.home).env("USER", &p.name).env("LOGNAME", &p.name).env("SHELL", &p.shell).env("PATH", path()).env("XDG_RUNTIME_DIR", &run).env("DBUS_SESSION_BUS_ADDRESS", format!("unix:path={run}/bus")).env("XDG_SESSION_TYPE", "wayland").env("XDG_CURRENT_DESKTOP", "astraOS").env("GTK_USE_PORTAL", "1").env("QT_QPA_PLATFORMTHEME", "xdgdesktopportal").env("QT_STYLE_OVERRIDE", "astra").env("XCURSOR_THEME", "astra").env("XCURSOR_SIZE", "24").env("XDG_SESSION_DESKTOP", "astraOS").env("XDG_SEAT", "seat0").env("XDG_VTNR", "1").env("LANG", tongue(&lang, &reg)).env("LANGUAGE", &lang).env("XDG_DATA_DIRS", format!("{}/.local/share/flatpak/exports/share:/var/lib/flatpak/exports/share:/usr/local/share:/usr/share:/var/tpkg/share", p.home)).env("XDG_CONFIG_DIRS", "/etc/xdg").env("GTK_THEME_VARIANT", if conf["shade"] == "light" { "light" } else { "dark" });
    if let Some((id, _)) = &room { c.env("XDG_SESSION_ID", id).env("XDG_SESSION_CLASS", "user"); }
    for (k, v) in std::fs::read_to_string("/etc/astra/environment").unwrap_or_default().lines().filter_map(|l| l.split_once('=')) { c.env(k.trim(), v.trim()); }
    let d = if std::path::Path::new(&p.home).is_dir() { p.home.clone() } else { "/".into() }; c.current_dir(d).stdin(Stdio::null());
    unsafe { c.pre_exec(move || { libc::setsid(); if let Some((_, at)) = &room { let f = libc::open(at.as_ptr(), libc::O_WRONLY | libc::O_CLOEXEC); if f >= 0 { libc::write(f, c"0".as_ptr() as _, 1); libc::close(f); } } if may > 0 { let l = libc::rlimit { rlim_cur: may, rlim_max: may }; libc::setrlimit(libc::RLIMIT_RTPRIO, &l); let l = libc::rlimit { rlim_cur: 31, rlim_max: 31 }; libc::setrlimit(libc::RLIMIT_NICE, &l); } if now > 0 { let n = now; libc::syscall(libc::SYS_sched_setscheduler, 0, libc::SCHED_RR, &n as *const i32); } if libc::setgroups(g.len() as _, g.as_ptr()) != 0 || libc::setgid(gid) != 0 || libc::setuid(uid) != 0 { return Err(std::io::Error::last_os_error()); } libc::umask(0o022); libc::signal(libc::SIGPIPE, libc::SIG_DFL); Ok(()) }); } c
}
fn out(name: &str) -> Stdio { let _ = std::fs::create_dir_all("/var/log/astra"); let p = format!("/var/log/astra/{name}.log"); if std::fs::metadata(&p).is_ok_and(|m| m.len() > 2 << 20) { let _ = std::fs::rename(&p, format!("{p}.1")); } std::fs::OpenOptions::new().create(true).append(true).open(p).map_or(Stdio::null(), Stdio::from) }
fn there(p: &str) -> bool { path().split(':').any(|d| std::path::Path::new(d).join(p).exists()) }
fn mkdir(d: &str, uid: u32, gid: u32) { let _ = std::fs::create_dir_all(d); let c = std::ffi::CString::new(d).unwrap(); unsafe { libc::chown(c.as_ptr(), uid, gid); libc::chmod(c.as_ptr(), 0o700); } }
/// The one who is there only until there is somebody.
fn setup_user() -> Pw { let home = "/run/astra-setup".to_string(); mkdir(&home, 970, 970); if people::pw(SETUP).is_none() { for (f, l) in [("/etc/group", format!("{SETUP}:x:970:\n")), ("/etc/passwd", format!("{SETUP}:x:970:970:Setup:{home}:/bin/false\n"))] { let t = std::fs::read_to_string(f).unwrap_or_default(); if !t.lines().any(|x| x.starts_with(SETUP)) { let nl = if t.ends_with('\n') || t.is_empty() { "" } else { "\n" }; let _ = std::fs::write(f, format!("{t}{nl}{l}")); } } }
    // it joins networks and pairs keyboards, as people do
    let t = std::fs::read_to_string("/etc/group").unwrap_or_default(); let n: String = t.lines().map(|l| { let f: Vec<&str> = l.split(':').collect(); if f.len() == 4 && ["netdev", "bluetooth", "audio", "video", "render"].contains(&f[0]) && !f[3].split(',').any(|u| u == SETUP) { format!("{l}{}{SETUP}\n", if f[3].is_empty() { "" } else { "," }) } else { format!("{l}\n") } }).collect(); if n != t { let _ = std::fs::write("/etc/group", n); }
    people::pw(SETUP).unwrap_or(Pw { name: SETUP.into(), uid: 970, gid: 970, home, shell: "/bin/false".into() }) }
fn helpers(p: &Pw) -> Vec<Child> {
    let mut v = vec![]; let run = format!("/run/user/{}", p.uid); let _ = std::fs::remove_file(format!("{run}/bus")); let mut go = |n: &str, a: &[&str]| { if !there(n) { return; } match command_at(p, n, 0, if n.starts_with("pipewire") || n == "wireplumber" { 20 } else { 0 }).args(a).stdout(out("session")).stderr(out("session")).spawn() { Ok(c) => v.push(c), Err(e) => log(&format!("{n}: {e}")) } };
    go("dbus-daemon", &["--session", "--nofork", "--nopidfile", &format!("--address=unix:path={run}/bus")]); let t = Instant::now(); while !std::path::Path::new(&format!("{run}/bus")).exists() && t.elapsed().as_millis() < 600 { std::thread::sleep(Duration::from_millis(5)); }
    go("pipewire", &[]); go("wireplumber", &[]); go("pipewire-pulse", &[]); v
}
/// Who is at the computer, and what runs for them beside the desktop.
struct Here { name: String, kids: Vec<Child>, _in: Option<crate::login::Session> }
impl Here {
    fn come(p: &Pw, nobody: bool) -> Here {
        // (first the session: elogind makes the folder below /run/user when somebody comes)
        let hold = command_at(p, "/System/Core/astrad", 0, 0).arg("hold").stdout(Stdio::null()).stderr(Stdio::null()).spawn(); let s = hold.as_ref().ok().and_then(|h| crate::login::open(p, if nobody { "greeter" } else { "user" }, h));
        mkdir(&format!("/run/user/{}", p.uid), p.uid, p.gid); let mut kids = helpers(p); kids.extend(hold.ok()); Here { name: p.name.clone(), kids, _in: s }
    }
    fn leave(self) { if let Some(o) = people::pw(&self.name) { sweep(o.uid); } for mut k in self.kids { let _ = k.kill(); let _ = k.wait(); } }
}
/// The first picture of the desktop is there: the one of the start goes, and what can wait begins (crates/init/src/one.rs).
fn shown(ready: String) { let _ = std::fs::remove_file(&ready); std::thread::spawn(move || { let t = Instant::now(); while !std::path::Path::new(&ready).exists() { if t.elapsed().as_secs() > 120 || now().ends.load(SeqCst) { return; } std::thread::sleep(Duration::from_millis(30)); } ground::splash::tell("end"); let _ = std::fs::write("/run/astra-desktop", ""); }); }
/// Whatever this person still has running ends.
fn sweep(uid: u32) { for sig in [libc::SIGTERM, libc::SIGKILL] { let mut n = 0; for e in std::fs::read_dir("/proc").into_iter().flatten().flatten() { let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<i32>().ok()) else { continue }; use std::os::unix::fs::MetadataExt; if e.metadata().is_ok_and(|m| m.uid() == uid) && pid > 1 { n += 1; unsafe { libc::kill(pid, sig); } } } if n == 0 { return; } for _ in 0..if sig == libc::SIGTERM { 15 } else { 5 } { std::thread::sleep(Duration::from_millis(40)); let left = std::fs::read_dir("/proc").into_iter().flatten().flatten().any(|e| { use std::os::unix::fs::MetadataExt; e.file_name().to_str().is_some_and(|s| s.parse::<i32>().is_ok()) && e.metadata().is_ok_and(|m| m.uid() == uid) }); if !left { return; } } } }

pub fn run() {
    let live = std::fs::read_to_string("/proc/cmdline").unwrap_or_default().split_whitespace().any(|w| w == "astra.live"); if !live { people::renames(); } let vt = Vt::take(); if !live && !people::load().all.is_empty() && crate::rescue::wanted() { now().rescue.store(true, SeqCst); } let mut falls = Falls::default(); let mut same: Option<Here> = None; let mut open = false; let mut lost = None;
    while !now().ends.load(SeqCst) {
        let who = people::load(); let next = now().next.lock().unwrap().take(); if let Some(n) = &next { open = n.open; }
        let name = next.map(|n| n.user).or_else(|| who.all.iter().find(|p| p.user == who.last).or(who.all.first()).map(|p| p.user.clone())); let (p, setup) = match name.as_deref().and_then(people::pw) { Some(p) => (p, false), None => (setup_user(), true) }; let rescue = now().rescue.load(SeqCst); let (p, setup) = if rescue { (setup_user(), false) } else { (p, setup) };
        if !open { open = who.all.iter().any(|x| x.user == p.name && x.auto) && falls.at.is_empty(); }
        if same.as_ref().is_some_and(|s| s.name != p.name) { same.take().unwrap().leave(); }
        if same.is_none() { same = Some(Here::come(&p, setup || rescue)); }
        now().uid.store(p.uid, SeqCst); now().setup.store(setup, SeqCst); shown(format!("/run/user/{}/ready", p.uid)); let mut c = command_at(&p, "/System/Core/sysboard", 10, 0); c.env("ASTRA_LOG", format!("/run/user/{}/sysboard.log", p.uid)).env("ASTRA_READY", format!("/run/user/{}/ready", p.uid)).env("RUST_BACKTRACE", "1").stdout(out("sysboard")).stderr(out("sysboard")); if rescue { c.env("ASTRA_RESCUE", crate::rescue::last().to_string()); } else if setup { c.env("ASTRA_SETUP", "1"); } else if !open { c.arg("--locked"); } if live { c.env("ASTRA_LIVE", "1"); } if falls.safe() { log("the desktop starts without the graphics card"); c.env("ASTRA_SAFE", "1"); }
        let t = Instant::now(); match c.spawn() {
            Ok(mut k) => { now().board.store(k.id() as i32, SeqCst); let s = k.wait(); now().board.store(0, SeqCst); let ok = s.as_ref().is_ok_and(|s| s.success()); open = false; if now().ends.load(SeqCst) { break; } if !ok { log(&format!("sysboard ended after {:.1} s: {s:?}", t.elapsed().as_secs_f32())); falls.one(Instant::now(), s.as_ref().ok().and_then(|s| s.code())); } if setup && now().next.lock().unwrap().is_none() { let w = people::load(); if let Some(f) = w.all.first() { *now().next.lock().unwrap() = Some(Next { user: f.user.clone(), open: true }); } } }
            Err(e) => { log(&format!("sysboard: {e}")); falls.one(Instant::now(), None); }
        }
        if falls.at.len() > 4 && !rescue && !setup && !live { log("the desktop does not start: the Recovery Tool comes"); now().rescue.store(true, SeqCst); falls.at.clear(); }
        if falls.at.len() > 6 { log("the desktop does not start: the text console is given back"); lost = Some(p.uid); break; } if falls.at.len() > 1 { std::thread::sleep(Duration::from_millis(300 * falls.at.len() as u64)); }
    }
    if let Some(h) = same { h.leave(); } drop(vt); if let Some(u) = lost {
        // (it stays there: whoever ends here is started again, and with it the desktop, for ever)
        ground::splash::tell("end"); std::thread::sleep(Duration::from_millis(300)); let _ = std::fs::write("/dev/tty0", last_words(&std::fs::read_to_string(format!("/run/user/{u}/sysboard.log")).unwrap_or_default(), &ground::parts::bus().iter().filter(|d| d.graphics()).map(|d| format!("graphics {} {}\n", d.number(), if d.by.is_empty() { "no driver" } else { &d.by })).collect::<String>())); while !now().ends.load(SeqCst) { std::thread::sleep(Duration::from_secs(1)); } }
}
/// How often the desktop has fallen of late.
#[derive(Default)]
struct Falls { at: Vec<Instant>, hung: bool }
impl Falls {
    /// (One that hangs falls every 15 seconds or later: what is counted must reach far enough back, or it goes on for ever.)
    fn one(&mut self, t: Instant, code: Option<i32>) { self.at.retain(|f| t.duration_since(*f).as_secs() < 300); self.at.push(t); self.hung |= code == Some(70); }
    /// The graphics card did not answer once, or it fell three times: next it starts without the card.
    fn safe(&self) -> bool { self.hung || self.at.len() > 2 }
}
/// For the text screen when nothing helps: what can be done, and what a photo of it should show.
fn last_words(log: &str, gpu: &str) -> String {
    let l: Vec<String> = log.lines().rev().filter(|l| !l.trim().is_empty()).take(12).map(|l| l.chars().filter(|c| c.is_ascii() && !c.is_ascii_control()).take(110).collect()).collect(); let mut s = String::from("\x1b[2J\x1b[H\r\n  astraOS: the desktop does not start on this computer.\r\n\r\n  Please send us a photo of this screen: https://github.com/tnuproject/astraos/issues\r\n  Hold the power button to turn the computer off.\r\n\r\n");
    for l in gpu.lines().take(10) { s += &format!("  {l}\r\n"); } s += "\r\n"; for l in l.iter().rev() { s += &format!("  {l}\r\n"); } s
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn a_desktop_that_hangs_does_not_start_over_for_ever() {
        let t = Instant::now(); let at = |s: u64| t + Duration::from_secs(s); let mut f = Falls::default(); f.one(at(0), Some(70)); assert!(f.safe());
        // falls 16 seconds apart, as a card that does not answer makes them
        let mut f = Falls::default(); for i in 0..7 { f.one(at(16 * i), Some(1)); assert_eq!(f.safe(), i >= 2); } assert!(f.at.len() > 6);
        // one now and then is forgotten
        let mut f = Falls::default(); for i in 0..9 { f.one(at(400 * i), None); assert_eq!(f.at.len(), 1); assert!(!f.safe()); }
    }
    #[test] fn the_last_words_fit_on_a_screen() { let log: String = (0..99).map(|i| format!("line {i} \u{1b}[2J{}\n", "x".repeat(200))).collect(); let s = last_words(&log, "gpu 1002:15d8\ndrivers: simpledrm\n"); assert!(s.lines().count() < 25 && s.contains("line 98") && !s.contains("line 86 ") && s.contains("1002:15d8") && s.matches('\u{1b}').count() == 2 && s.lines().all(|l| l.len() < 130)); }
}
