//! SysBoard, the desktop of astraOS.
pub use tongue as lang;
mod agenda; mod aside; mod apps; mod ask; mod bar; mod board; mod brain; mod cameras; mod cast; mod nets; mod heads; mod bt; mod chat; mod chores; mod clients; mod conf; mod context; #[cfg_attr(not(target_os = "linux"), allow(dead_code))] mod cursor; mod control; mod desk; mod dock; mod drivers; mod due; mod eyes; mod finger; mod fold; #[cfg_attr(not(target_os = "linux"), allow(dead_code))] mod frame; #[cfg_attr(not(target_os = "linux"), allow(dead_code))] mod goods; mod hand; mod hdr; mod hello; mod host; mod input; mod keymap; mod kin; mod link; mod near; mod petal; mod lock; mod menu; mod miria; mod models; mod music; mod notes; mod off; mod pad; mod pane; mod parts; mod places; mod portal; mod rest; mod rights; mod saver; mod script; mod rescue;
mod setup; mod signin; mod shot; mod talk; mod sky; mod sound; mod stand; mod stay; mod reel; mod pick; mod signs; mod usage; mod dictate; mod spot; mod voice; mod widgets; mod win; mod pen; mod speak; mod writer;
#[cfg(target_os = "linux")] mod egl;
#[cfg(target_os = "linux")] mod linux;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))] mod twocards;
#[cfg(target_os = "linux")] mod way;
#[cfg(target_os = "linux")] mod xw;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

static WAKE: AtomicI32 = AtomicI32::new(-1);
/// Something has happened on another thread: look at it.
pub fn wake() { let f = WAKE.load(Relaxed); if f >= 0 { unsafe { libc::write(f, [1u8].as_ptr() as *const _, 1); } } }
/// The end one waits on.
pub fn waker() -> i32 { let mut p = [0i32; 2]; unsafe { libc::pipe(p.as_mut_ptr()); for f in p { libc::fcntl(f, libc::F_SETFL, libc::O_NONBLOCK); libc::fcntl(f, libc::F_SETFD, libc::FD_CLOEXEC); } } WAKE.store(p[1], Relaxed); p[0] }

/// A line for whoever looks for a fault.
pub fn log(s: &str) { use std::io::Write; static F: std::sync::OnceLock<Option<std::sync::Mutex<std::fs::File>>> = std::sync::OnceLock::new(); match F.get_or_init(|| std::fs::OpenOptions::new().create(true).append(true).open(std::env::var_os("ASTRA_LOG")?).ok().map(std::sync::Mutex::new)) { Some(f) => { let _ = writeln!(f.lock().unwrap(), "{s}"); } None => eprintln!("sysboard: {s}") } }

fn main() {
    let a: Vec<String> = std::env::args().collect(); let opt = |n: &str| a.iter().position(|x| x == n).and_then(|i| a.get(i + 1)).cloned();
    if let Some(s) = opt("--script") { script::run(&s, &opt("--out").unwrap_or(".".into()), &opt("--size").unwrap_or("1440x900".into()), opt("--scale").and_then(|s| s.parse().ok()).unwrap_or(1.0)); return; }
    #[cfg(target_os = "linux")] if let Some(w) = opt("--write") { std::process::exit(writer::serve(&w)); }
    #[cfg(target_os = "linux")] if a.iter().any(|x| x == "--card") { std::process::exit(linux::card()); }
    // it runs before all others (astrad saw to that), with the threads that draw for it; what it starts does not
    #[cfg(target_os = "linux")] { gfx::pool::pool(); linux::plain_heirs(); let r = linux::run(); home::files::wait(); std::process::exit(r); }
    #[cfg(not(target_os = "linux"))] eprintln!("sysboard --script FILE [--out DIR] [--size 1440x900] [--scale 1]"); #[cfg(not(target_os = "linux"))] std::process::exit(2);
}
/// Started from the stick: the tools instead of a desktop (ASTRA_RESCUE: to look at it).
pub fn rescue_here() -> bool { static R: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *R.get_or_init(|| std::env::var_os("ASTRA_RESCUE").is_some() || std::path::Path::new("/run/astra-live").exists()) }
