//! The programs that are running, and what they say.
use crate::apps::App;
use crate::board::*;
use crate::conf::{Conf, Shade};
use crate::pane::Acts;
use crate::win::{Owner, Win};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use wire::{ToApp, ToBoard};

pub struct Client { id: u32, file: PathBuf, app: String, pid: u32, tx: Sender<Vec<u8>>, menus: Vec<wire::Menu>, badge: String, live: Option<wire::Live>, since: std::time::Instant, seen: bool }
enum In { New(u32, PathBuf, u32, Sender<Vec<u8>>), Said(u32, ToBoard), Gone(u32) }
/// A program that is not ours, started from here: it is in the Dock for as
/// long as it runs, and hops there until its first window is.
struct Proc { id: String, at: std::time::Instant, pid: i32, code: std::sync::Arc<std::sync::atomic::AtomicI32>, landed: bool }
const RUNS: i32 = i32::MIN;
impl Proc { fn runs(&self) -> bool { self.code.load(std::sync::atomic::Ordering::Relaxed) == RUNS } }
#[derive(Default)]
pub struct Clients { procs: Vec<Proc>, quits: Vec<(String, std::time::Instant)>, all: Vec<Client>, rx: Option<Receiver<In>>, look: Option<ToApp>, starting: Vec<(String, std::time::Instant)>, pub way: Option<String>, pub x11: Option<String>, pub scale: f32 }

/// The app the program at the other end runs. A name can be said by anybody; this
/// is looked up in the system, and is empty for one that is not our `astra-run`.
#[cfg(target_os = "linux")]
fn runs(s: &UnixStream) -> PathBuf {
    let p = format!("/proc/{}", crate::way::peer(std::os::fd::AsRawFd::as_raw_fd(s))); if !std::fs::read_link(format!("{p}/exe")).is_ok_and(|e| e == std::path::Path::new("/System/Core/astra-run")) { return PathBuf::new(); }
    std::fs::read(format!("{p}/cmdline")).ok().and_then(|c| Some(String::from_utf8(c.split(|b| *b == 0).nth(1)?.to_vec()).ok()?.into())).unwrap_or_default()
}
/// The process at the other end, as the system knows it.
#[cfg(target_os = "linux")]
fn peer(s: &UnixStream) -> u32 { crate::way::peer(std::os::fd::AsRawFd::as_raw_fd(s)).max(0) as u32 }
#[cfg(not(target_os = "linux"))]
fn peer(_: &UnixStream) -> u32 { 0 }
#[cfg(not(target_os = "linux"))]
fn runs(_: &UnixStream) -> PathBuf { PathBuf::new() }
fn serve(l: UnixListener, tx: Sender<In>) { let mut n = 0; for s in l.incoming().flatten() { n += 1; let id = n; let (out, from) = channel::<Vec<u8>>(); let Ok(mut w) = s.try_clone() else { continue }; let _ = tx.send(In::New(id, runs(&s), peer(&s), out)); std::thread::spawn(move || { use std::io::Write; while let Ok(b) = from.recv() { if w.write_all(&b).is_err() { break; } } let _ = w.shutdown(std::net::Shutdown::Both); }); let tx = tx.clone(); let mut s: UnixStream = s; std::thread::spawn(move || { while let Some(m) = wire::recv::<ToBoard>(&mut s) { let bye = m == ToBoard::Bye; let _ = tx.send(In::Said(id, m)); crate::wake(); if bye { break; } } let _ = tx.send(In::Gone(id)); crate::wake(); }); } }
impl Clients {
    pub fn listen(&mut self) -> std::io::Result<()> { let p = wire::socket(); let _ = std::fs::remove_file(&p); let l = UnixListener::bind(&p)?; use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)); let (tx, rx) = channel(); self.rx = Some(rx); std::thread::spawn(move || serve(l, tx)); Ok(()) }
    pub fn look(&mut self, c: &Conf, dark: bool) { crate::cursor::wear(c); let m = ToApp::Look { dark, accent: c.accent.clone(), lang: c.lang.clone(), h24: c.h24, us: c.us() }; if self.look.as_ref() != Some(&m) { let b = wire::pack(&m); for x in &self.all { let _ = x.tx.send(b.clone()); } self.look = Some(m); crate::kin::look(c, dark);
        let mut env = vec![("ASTRA_SOCKET".to_string(), wire::socket().display().to_string()), ("ASTRA_LANG".into(), c.lang.clone()), ("ASTRA_WAY".into(), format!("{}{}", if c.h24 { "24" } else { "12" }, if c.us() { "us" } else { "" })), ("ASTRA_SCALE".into(), format!("{}", self.scale.max(1.0))), ("ASTRA_APP".into(), "choose".into())]; if crate::hdr::on() { env.push(("ASTRA_HDR".into(), "on".into())); } if let Some(w) = &self.way { env.push(("WAYLAND_DISPLAY".into(), w.clone())); } crate::portal::look(dark, &c.accent, env); } }
    pub fn send(&self, c: u32, m: &ToApp) { if let Some(x) = self.all.iter().find(|x| x.id == c) { let _ = x.tx.send(wire::pack(m)); } }
    /// Is this really the app of the system that lies there?
    pub fn is(&self, c: u32, file: &std::path::Path) -> bool { self.all.iter().any(|x| x.id == c && !x.file.as_os_str().is_empty() && x.file == file) }
    pub fn by_app(&self, a: &str) -> Option<u32> { self.all.iter().find(|x| x.app == a).map(|x| x.id) }
    pub fn apps(&self) -> Vec<String> { self.all.iter().filter(|x| x.seen).map(|x| x.app.clone()).collect() }
    pub fn badge(&self, a: &str) -> String { self.all.iter().find(|x| x.app == a).map_or(String::new(), |x| x.badge.clone()) }
    /// The app at the other end.
    pub fn app(&self, c: u32) -> String { self.all.iter().find(|x| x.id == c).map_or(String::new(), |x| x.app.clone()) }
    pub fn menus(&self, c: u32) -> &[wire::Menu] { self.all.iter().find(|x| x.id == c).map_or(&[], |x| &x.menus) }
    /// What plays, in our programs and in the others: it gets the player and the
    /// media keys. Of two it is the one that was started last.
    pub fn live(&self) -> Option<Now> {
        let mine = self.all.iter().filter_map(|x| x.live.as_ref().filter(|l| plays(l)).map(|l| (x.since, Now { who: Who::App(x.id), app: x.app.clone(), live: l.clone() })));
        mine.chain(crate::music::all().into_iter().map(|p| (p.since, Now { live: p.now(), app: p.app, who: Who::Bus(p.name) })).filter(|p| !p.1.live.title.is_empty())).max_by_key(|(t, n)| (n.live.on, *t)).map(|n| n.1)
    }
    /// What is being done beside that: downloads, timers. The app, and how far it is.
    pub fn doing(&self) -> Vec<(String, wire::Live)> { self.all.iter().filter_map(|x| x.live.as_ref().map(|l| (x.app.clone(), l.clone()))).filter(|l| !plays(&l.1)).collect() }
    pub fn quit_all(&self) { for x in &self.all { let _ = x.tx.send(wire::pack(&ToApp::Quit)); } }
    /// The first window of a program that does not talk to us.
    pub fn landed(&mut self, a: &str) { self.starting.retain(|s| s.0 != a); for p in &mut self.procs { if p.id == a { p.landed = true; } } }
    /// The ones that run, and of these the ones without a window so far.
    pub fn strangers(&self) -> Vec<String> { self.procs.iter().filter(|p| p.runs()).map(|p| p.id.clone()).collect() }
    pub fn coming(&self) -> Vec<String> { self.procs.iter().filter(|p| p.runs() && !p.landed && p.at.elapsed().as_secs() < 900).map(|p| p.id.clone()).collect() }
    /// Whose window is this, when its own name says nothing? The program that
    /// was started with this process; a window without any name also belongs to
    /// the only one that is still on its way.
    pub fn whose(&self, pid: i32, named: bool) -> Option<String> {
        let g = if pid > 0 { unsafe { libc::getpgid(pid) } } else { -1 }; if let Some(p) = self.procs.iter().find(|p| g > 0 && p.pid == g && (!named || !p.landed)) { return Some(p.id.clone()); }
        if named { return None; } let mut l = self.procs.iter().filter(|p| p.runs() && !p.landed); match (l.next(), l.next()) { (Some(p), None) => Some(p.id.clone()), _ => None }
    }
    /// Those that have ended since: true for one that failed before anything was seen of it.
    pub fn ended(&mut self) -> Vec<(String, bool)> { let mut v = vec![]; self.procs.retain(|p| p.runs() || { v.push((p.id.clone(), p.code.load(std::sync::atomic::Ordering::Relaxed) != 0 && !p.landed)); false }); v }
    /// Asked to end: when its last window has closed (it may ask to save first), it does.
    pub fn quit(&mut self, a: &str) { if self.procs.iter().any(|p| p.id == a && p.runs()) { self.quits.push((a.into(), std::time::Instant::now())); } }
    pub fn quits(&mut self) -> Vec<String> { self.quits.retain(|q| q.1.elapsed().as_secs() < 30); self.quits.iter().map(|q| q.0.clone()).collect() }
    pub fn end(&mut self, a: &str) { for p in self.procs.iter().filter(|p| p.id == a && p.runs()) { unsafe { libc::kill(-p.pid, libc::SIGTERM); } } self.quits.retain(|q| q.0 != a); }
    /// It ends at once, whatever it is doing.
    pub fn kill(&mut self, a: &str) { let me = std::process::id() as i32; for p in self.procs.iter().filter(|p| p.id == a && p.runs()) { unsafe { libc::kill(-p.pid, libc::SIGKILL); } } for x in self.all.iter().filter(|x| x.app == a) { let p = x.pid as i32; if p > 1 && p != me { unsafe { libc::kill(p, libc::SIGKILL); } } } self.quits.retain(|q| q.0 != a); }
    pub fn starting(&mut self, a: &str) -> bool { self.starting.retain(|s| s.1.elapsed().as_secs() < 12); self.starting.iter().any(|s| s.0 == a) }
    /// It was started and has no window yet, or is making itself ready: a second one would only be in its way (two Steams that unpack the same runtime break it).
    fn at_it(&self, a: &str) -> bool { self.procs.iter().any(|p| p.id == a && p.runs() && (!p.landed && p.at.elapsed().as_secs() < 45 || a == "steam" && crate::conf::home().join(".steam/steam/ubuntu12_32/steam-runtime.tmp").exists())) }
    /// Start a program. Ours are read by `astra-run`; others are commands.
    pub fn launch(&mut self, a: &App, files: &[String], c: &Conf) {
        if files.is_empty() && (self.starting(&a.id) || self.at_it(&a.id)) { return; } let own = a.system && files.first().is_some_and(|f| f == "--window"); // (the window of ours, beside the program that it stands for)
        if !own && files.first().is_none_or(|f| f != "quiet:") { self.starting.push((a.id.clone(), std::time::Instant::now())); } let mut cmd;
        if own || a.exec.is_empty() || a.system && !there(&a.exec) { let run = std::env::var("ASTRA_RUN").ok().or_else(|| std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("astra-run"))).filter(|p| p.exists()).map(|p| p.display().to_string())).unwrap_or("/System/Core/astra-run".into()); cmd = std::process::Command::new(run); cmd.arg(&a.path).args(files); }
        else { let mut w = line(a, files); if a.term { w.splice(0..0, ["/System/Core/astra-run", "/System/Applications/Terminal.apkg", "--"].map(String::from)); } if w.is_empty() { return; } if a.id == "steam" && w[0].ends_with("/steam") { w.splice(0..1, ["/System/Core/astra-guest", "steam"].map(String::from)); } cmd = std::process::Command::new(&w[0]); cmd.args(&w[1..]).envs(if a.cat == "games" || a.strong { stronger() } else { vec![] }).env("GTK_USE_PORTAL", "1").env("QT_QPA_PLATFORMTHEME", "xdgdesktopportal").env("QT_STYLE_OVERRIDE", "astra").env("MOZ_ENABLE_WAYLAND", "1").env("QT_QPA_PLATFORM", "wayland;xcb").env("GDK_BACKEND", "wayland,x11").env("SDL_VIDEODRIVER", "wayland,x11").env("XDG_SESSION_TYPE", "wayland").env("ELECTRON_OZONE_PLATFORM_HINT", "auto").env("XDG_CURRENT_DESKTOP", "astraOS").env("XCURSOR_SIZE", "24"); }
        if let Some(w) = &self.way { cmd.env("WAYLAND_DISPLAY", w); } if crate::hdr::on() { cmd.env("ASTRA_HDR", "on"); } if let Some(x) = &self.x11 { cmd.env("DISPLAY", x); } #[cfg(target_os = "linux")] if crate::egl::LAME.load(std::sync::atomic::Ordering::Relaxed) { cmd.env("LIBGL_ALWAYS_SOFTWARE", "1"); } cmd.env("ASTRA_SCALE", format!("{}", self.scale.max(1.0)));
        cmd.env("ASTRA_SOCKET", wire::socket()).env("ASTRA_LANG", &c.lang).env("ASTRA_WAY", format!("{}{}", if c.h24 { "24" } else { "12" }, if c.us() { "us" } else { "" })).env("ASTRA_APP", &a.id).env("ASTRA_LIGHTS", "1").current_dir(crate::conf::home()).stdin(std::process::Stdio::null()); use std::os::unix::process::CommandExt; cmd.process_group(0); let log = std::env::var_os("ASTRA_LOG").is_some(); if !log { cmd.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()); }
        match cmd.spawn() { Ok(mut k) => { let code = std::sync::Arc::new(std::sync::atomic::AtomicI32::new(RUNS)); if !own && !a.exec.is_empty() && !a.term && (!a.system || there(&a.exec)) { self.procs.push(Proc { id: a.id.clone(), at: std::time::Instant::now(), pid: k.id() as i32, code: code.clone(), landed: false }); } std::thread::spawn(move || { let c = k.wait().ok().and_then(|s| s.code()).unwrap_or(0); code.store(c, std::sync::atomic::Ordering::Relaxed); crate::wake(); }); } Err(e) => eprintln!("sysboard: {}: {e}", a.id) }
    }
    pub fn poll(&mut self) -> Vec<(u32, ToBoard)> {
        let mut out = vec![]; let Some(rx) = &self.rx else { return out }; let v: Vec<In> = rx.try_iter().collect(); for i in v { match i { In::New(id, file, pid, tx) => { if let Some(l) = &self.look { let _ = tx.send(wire::pack(l)); } self.all.push(Client { id, file, app: String::new(), pid, tx, menus: vec![], badge: String::new(), live: None, since: std::time::Instant::now(), seen: false }); } In::Gone(id) => { self.all.retain(|x| x.id != id); out.push((id, ToBoard::Bye)); } In::Said(id, m) => { if m != ToBoard::Bye { out.push((id, m)); } } } } out
    }
}
/// Terminal is part of the system (in 27.0.8 it came from the Market): a copy of one's own is not needed any more.
pub fn one_terminal() { let own = crate::conf::home().join("Applications/Terminal.apkg"); if own.exists() && std::path::Path::new("/System/Applications/Terminal.apkg").exists() { let _ = std::fs::remove_file(own); } }
/// Who plays, and what.
pub struct Now { pub who: Who, pub app: String, pub live: wire::Live }
pub enum Who { App(u32), Bus(String) }
fn plays(l: &wire::Live) -> bool { matches!(l.kind.as_str(), "music" | "video") }
/// Whether the program an app of ours stands for is here. Without it the app's
/// own window opens, which can fetch it.
fn there(exec: &str) -> bool { let n = exec.split(' ').next().unwrap_or(""); if n.starts_with('/') { return std::path::Path::new(n).exists(); } std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(n).is_file())) }
/// Where a computer has two graphics cards, games run on the stronger one: the one that
/// does not belong to the processor. What NVIDIA's own driver and Mesa want to hear for it.
fn stronger() -> Vec<(String, String)> {
    let rd = |p: std::path::PathBuf| std::fs::read_to_string(p).unwrap_or_default().trim().to_string(); let mut l = vec![];
    for e in std::fs::read_dir("/sys/class/drm").into_iter().flatten().flatten() { let n = e.file_name().to_string_lossy().into_owned(); if !n.strip_prefix("card").is_some_and(|r| r.bytes().all(|b| b.is_ascii_digit())) { continue; } let d = e.path().join("device"); let at = std::fs::canonicalize(&d).ok().and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned())).unwrap_or_default(); let driver = std::fs::read_link(d.join("driver")).ok().and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned())).unwrap_or_default(); l.push(Card { at, maker: rd(d.join("vendor")), driver, first: rd(d.join("boot_vga")) == "1", memory: rd(d.join("mem_info_vram_total")).parse().unwrap_or(0) }); }
    offload(&l)
}
struct Card { at: String, maker: String, driver: String, first: bool, memory: u64 }
fn offload(l: &[Card]) -> Vec<(String, String)> {
    let s = |a: &str, b: &str| (a.to_string(), b.to_string()); let Some(first) = l.iter().find(|c| c.first) else { return vec![] }; if first.maker == "0x10de" { return vec![]; }
    // (an AMD card beside an AMD processor: the one with more memory of its own)
    let Some(c) = l.iter().filter(|c| !c.first).find(|c| c.maker == "0x10de" || c.maker == "0x1002" && (first.maker != "0x1002" || c.memory > first.memory * 2) || c.maker == "0x8086" && !c.at.ends_with(":00:02.0") && !first.at.ends_with(":01:00.0")) else { return vec![] };
    if c.driver == "nvidia" { return vec![s("__NV_PRIME_RENDER_OFFLOAD", "1"), s("__GLX_VENDOR_LIBRARY_NAME", "nvidia"), s("__VK_LAYER_NV_optimus", "NVIDIA_only")]; } if c.driver.is_empty() || c.maker == "0x10de" && c.driver != "nouveau" { return vec![]; } vec![s("DRI_PRIME", &format!("pci-{}", c.at.replace([':', '.'], "_")))]
}
#[test] fn games_go_to_the_stronger_card() {
    let c = |at: &str, maker: &str, driver: &str, first: bool, memory: u64| Card { at: at.into(), maker: maker.into(), driver: driver.into(), first, memory }; let i = || c("0000:00:02.0", "0x8086", "i915", true, 0);
    assert_eq!(offload(&[i(), c("0000:01:00.0", "0x10de", "nvidia", false, 0)])[0].0, "__NV_PRIME_RENDER_OFFLOAD"); assert_eq!(offload(&[i(), c("0000:01:00.0", "0x10de", "nouveau", false, 0)]), [("DRI_PRIME".to_string(), "pci-0000_01_00_0".to_string())]); assert!(offload(&[i()]).is_empty());
    assert!(offload(&[c("0000:01:00.0", "0x10de", "nvidia", true, 0), c("0000:00:02.0", "0x8086", "i915", false, 0)]).is_empty()); assert!(offload(&[c("0000:03:00.0", "0x1002", "amdgpu", true, 8 << 30), c("0000:0c:00.0", "0x1002", "amdgpu", false, 512 << 20)]).is_empty()); assert_eq!(offload(&[c("0000:0c:00.0", "0x1002", "amdgpu", true, 512 << 20), c("0000:03:00.0", "0x1002", "amdgpu", false, 8 << 30)])[0].0, "DRI_PRIME");
}
/// What is typed, as it were, to start a program with these files.
fn line(a: &App, files: &[String]) -> Vec<String> {
    let mut w: Vec<String> = vec![]; let all = words(&a.exec); let told = all.iter().any(|x| matches!(x.as_str(), "%f" | "%u" | "%F" | "%U"));
    for x in all { match x.as_str() { "%f" | "%u" => w.extend(files.first().cloned()), "%F" | "%U" => w.extend(files.iter().cloned()), "%i" | "%c" | "%k" => {} _ => w.push(x.replace("%%", "%")) } }
    // (a program that one of our apps stands for is told what to open as well)
    if a.system && !told { w.extend(files.iter().filter(|f| *f != "quiet:").cloned()); } w
}
#[test] fn the_browser_is_told_the_address() {
    let a = |exec: &str, system| App { id: "x".into(), exec: exec.into(), system, ..Default::default() }; let u = ["https://astraos.it/a b".to_string()];
    assert_eq!(line(&a("firefox", true), &u), ["firefox", "https://astraos.it/a b"]); assert_eq!(line(&a("firefox", true), &["quiet:".into()]), ["firefox"]); assert_eq!(line(&a("gimp %U", false), &u), ["gimp", "https://astraos.it/a b"]); assert_eq!(line(&a("steam %u --x", false), &[]), ["steam", "--x"]); assert_eq!(line(&a("htop", false), &u), ["htop"]);
}
fn words(s: &str) -> Vec<String> { let mut v = vec![]; let mut w = String::new(); let (mut q, mut any) = (false, false); let mut it = s.chars(); while let Some(c) = it.next() { match c { '"' => { q = !q; any = true; } '\\' => if let Some(c) = it.next() { w.push(c); }, ' ' if !q => { if any || !w.is_empty() { v.push(std::mem::take(&mut w)); any = false; } } c => w.push(c) } } if any || !w.is_empty() { v.push(w); } v }

impl Board {
    /// Something a program said.
    pub fn client(&mut self, c: u32, m: ToBoard) {
        self.dirty = true; let find = |b: &Board, n: u32| b.wins.iter().position(|w| w.owner == Owner::Client(c, n) && !w.dying); let app = self.clients.app(c);
        match m {
            ToBoard::Hello { app, pid, name, icon } => { if self.apps.get(&app).is_none() || self.apps.guests.iter().any(|g| g.id == app) { self.apps.guest(&app, name, icon); } self.clients.starting.retain(|s| s.0 != app); if let Some(x) = self.clients.all.iter_mut().find(|x| x.id == c) { x.app = app; if x.pid == 0 { x.pid = pid; } } self.stale = true; }
            ToBoard::Open { win, spec } => { let id = self.new_win(Owner::Client(c, win), &app, spec); if let Some(x) = self.clients.all.iter_mut().find(|x| x.id == c) { x.seen = true; } let w = self.win(id).unwrap(); let (rw, rh, sp) = (w.r.w, w.r.h, w.spec.clone()); if (rw, rh) != (sp.w, sp.h) { self.clients.send(c, &ToApp::Size { win, w: rw, h: rh }); } }
            ToBoard::Show { win, view, gen } => { let Some(i) = find(self, win) else { return }; let w = &mut self.wins[i]; let first = !w.ready; w.gen = gen; w.show(view); if first { let id = w.id; self.dock.landed(&app); self.close_panels(); self.raise(id); self.refocus(); } }
            ToBoard::Title { win, title } => if let Some(i) = find(self, win) { self.wins[i].title = title; }, ToBoard::Resize { win, w, h } => if let Some(i) = find(self, win) { let a = self.work(); let q = &mut self.wins[i]; if q.spec.fixed { q.spec.min_w = w; q.spec.min_h = h; } let mut r = q.r; r.x = (r.x - (w - r.w) / 2.0).clamp(4.0, (self.w - w - 4.0).max(4.0)); r.w = w.min(a.w); r.h = h.min(a.h); r.y = r.y.min((a.bottom() - r.h - 6.0).max(a.y)); q.go(r); },
            ToBoard::Close { win } => if let Some(i) = find(self, win) { let id = self.wins[i].id; self.gone(id); self.stale = true; }, ToBoard::Full { win } => if let Some(i) = find(self, win) { let id = self.wins[i].id; self.handle(crate::board::Msg::Win(id, crate::board::W::Full)); }, ToBoard::Above { win, on } => if let Some(i) = find(self, win) { let id = self.wins[i].id; self.above(id, on); }, ToBoard::Little { win, w, h } => if let Some(i) = find(self, win) { let id = self.wins[i].id; self.little(id, w, h); }, ToBoard::Raise { win } => if let Some(i) = find(self, win) { let id = self.wins[i].id; self.raise(id); self.refocus(); }, ToBoard::Focus { win, key } => if let Some(i) = find(self, win) { self.wins[i].ui.focus_key(key); }, ToBoard::Type { win, text } => if let Some(i) = find(self, win) { self.wins[i].ui.paste(&text); },
            ToBoard::Menus(m) => { if let Some(x) = self.clients.all.iter_mut().find(|x| x.id == c) { x.menus = m; } } ToBoard::Badge(b) => { if let Some(x) = self.clients.all.iter_mut().find(|x| x.id == c) { x.badge = b; } self.stale = true; } ToBoard::Live(l) => { if let Some(x) = self.clients.all.iter_mut().find(|x| x.id == c) { if l.as_ref().is_some_and(|l| l.on) && !x.live.as_ref().is_some_and(|l| l.on) { x.since = std::time::Instant::now(); } x.live = l; } self.stale = true; }
            ToBoard::Notify(n) => self.add_note(Some(c), &app, n), ToBoard::Copy(s) => self.copy(s), ToBoard::Launch { app: to, files } => {
                // (our window for a program of the machine asks for the program itself)
                if to == app && files.is_empty() { if let Some(a) = self.apps.get(&to).filter(|a| !a.exec.is_empty()).cloned() { self.dock.bounce(&to); self.clients.launch(&a, &[], &self.conf); return; } }
                let from = app; let app = to; if app == "petal" { self.petal_open(files); return; } if files.is_empty() { self.open_app(&app); } else if app.is_empty() { for f in files { self.open_from(&from, &f); } } else if let Some(x) = self.clients.by_app(&app) { self.clients.send(x, &ToApp::Files(files)); self.open_app(&app); } else if let Some(a) = self.apps.get(&app).cloned() { if files[0] != "--window" { self.dock.bounce(&app); } self.clients.launch(&a, &files, &self.conf); } }
            ToBoard::Ask { id, what, with } => self.ask(c, id, &what, with), ToBoard::Bye => { for w in &mut self.wins { if matches!(w.owner, Owner::Client(x, _) if x == c) { w.close(); } } self.refocus(); self.stale = true; }
        }
    }
    /// Something was copied in a program that draws itself.
    pub fn keep(&mut self, s: String) { if s.is_empty() { return; } self.clips.retain(|c| *c != s); self.clips.insert(0, s.clone()); self.clips.truncate(40); self.clip = s; self.clip_out(); }
    /// What was copied goes to one's other devices, if so wanted: a second later, and only what is then still there.
    fn clip_out(&mut self) { if self.conf.clip_share && crate::goods::files(&self.clip).is_empty() && self.link.state["me"].is_object() && self.clip != self.near.clip { self.near.clip_at = self.now + 0.4; } }
    pub fn clip_tick(&mut self) { if self.near.clip_at > 0.0 && self.now >= self.near.clip_at { self.near.clip_at = 0.0; if self.clip != self.near.clip { self.near.clip = self.clip.clone(); let t = self.clip.clone(); self.link_do("phone.clip", serde_json::json!({ "text": t })); } } }
    pub fn clip_in(&mut self, s: &str) { if !self.conf.clip_share || self.clip == s { return; } self.near.clip = s.into(); self.near.clip_at = 0.0; self.copy(s.into()); }
    pub fn copy(&mut self, s: String) { if s.is_empty() { return; } self.clips.retain(|c| *c != s); self.clips.insert(0, s.clone()); self.clips.truncate(40); self.ways.push(WayOut::Clip(s.clone())); self.clip = s; self.clip_out(); }
    #[allow(dead_code)]
    pub fn own_win(&mut self, app: &str, kind: u8, spec: wire::Spec, v: impl FnOnce(&mut Acts) -> ui::View) -> u32 { let id = self.new_win(Owner::Own(kind), app, spec); let mut a = Acts::default(); let v = v(&mut a); if let Some(w) = self.win(id) { w.acts = a; w.show(v); } self.raise(id); self.refocus(); id }
}
#[allow(unused)]
fn t(_: &Win, s: Shade) -> Shade { s }
