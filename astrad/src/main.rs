//! astrad: the first program of astraOS that people never see. It starts the
//! desktop as the person who uses it, starts it again should it ever stop,
//! and does for it what only an administrator may: accounts, light of the
//! screen, clock, power, updates.
mod apt;
mod base;
mod card;
mod device;
mod disk;
mod drivers;
mod finger;
mod install;
mod login;
mod nvidia;
mod parts;
mod people;
mod rescue;
mod session;
mod sleep;
mod start;
mod storage;
mod unblock;
mod update;
mod sock;
mod work;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering::SeqCst};
use std::sync::{Mutex, OnceLock};

/// What is running now.
pub struct Now { pub board: AtomicI32, pub uid: AtomicU32, pub setup: AtomicBool, /// the Recovery Tool runs instead of a desktop
    pub rescue: AtomicBool, pub next: Mutex<Option<session::Next>>, pub ends: AtomicBool }
pub fn now() -> &'static Now { static N: OnceLock<Now> = OnceLock::new(); N.get_or_init(|| Now { board: AtomicI32::new(0), uid: AtomicU32::new(u32::MAX), setup: AtomicBool::new(false), rescue: AtomicBool::new(false), next: Mutex::new(None), ends: AtomicBool::new(false) }) }
/// A line for whoever looks for a fault; never on the screen.
pub fn log(s: &str) { use std::io::Write; let _ = std::fs::create_dir_all("/var/log/astra"); if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("/var/log/astra/astrad.log") { let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()); let _ = writeln!(f, "{t} {s}"); } }
extern "C" fn stop(_: i32) { now().ends.store(true, SeqCst); let p = now().board.load(SeqCst); if p > 0 { unsafe { libc::kill(p, libc::SIGTERM); } } }

/// Flatpak opens no app, not even one of the person's own, where the store of the
/// whole computer is missing: it is made, and stays empty.
fn hub(root: &std::path::Path) -> std::io::Result<()> {
    let r = root.join("repo"); if r.join("config").exists() { return Ok(()); }
    for d in ["extensions", "objects", "refs/heads", "refs/mirror", "refs/remotes", "state", "tmp/cache"] { std::fs::create_dir_all(r.join(d))?; }
    std::fs::write(r.join("config"), "[core]\nrepo_version=1\nmode=bare-user-only\nmin-free-space-size=500MB\n")
}
fn v_is(a: &str, b: &str) -> bool { std::env::args().skip(1).eq([a, b]) }
fn main() {
    if std::env::args().nth(1).as_deref() == Some("hold") { login::hold(); }
    if unsafe { libc::geteuid() } != 0 { eprintln!("astrad: only for the system itself"); std::process::exit(1); }
    if v_is("sleep", "test") { std::process::exit(sleep::test()); }
    // `astrad do WHAT JSON`: one thing, by hand
    let v: Vec<String> = std::env::args().collect();
    if v.len() > 2 && v[1] == "do" { let w = v.get(3).and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default(); match work::work(&v[2], &w, &sock::Peer { pid: std::process::id() as i32, uid: 0, gid: 0 }, &mut |x| eprintln!("{x}")) { Ok(x) => println!("{x}"), Err(e) => { eprintln!("astrad: {e}"); std::process::exit(1); } } return; }
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_IGN); libc::signal(libc::SIGTERM, stop as extern "C" fn(i32) as usize); libc::signal(libc::SIGINT, stop as extern "C" fn(i32) as usize); }
    if let Err(e) = sock::listen() { log(&format!("socket: {e}")); } if let Err(e) = hub("/var/lib/flatpak".as_ref()) { log(&format!("flatpak: {e}")); } device::watch(); std::thread::spawn(unblock::start); sleep::begin(); if !device::live() { std::thread::spawn(|| { apt::mend(); let _ = std::fs::remove_dir_all("/var/lib/astra/web"); std::thread::sleep(std::time::Duration::from_secs(900)); rescue::forget(); }); drivers::begin(); base::begin(); } install::later(); session::run();
}
