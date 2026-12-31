//! An app that runs: its windows, what is done to them, what takes time, and
//! what it keeps.
use crate::comp::{compile, Code, Program, Win as Decl};
use crate::parse::Fault;
use crate::kit::Says;
use crate::view::Act;
use crate::vm::{Bind, Fiber, Lib, Res, Stop, Thing, Vm, Wait, A, D, V};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};
use wire::{json, Menu, Note, Spec, ToApp, ToBoard, Value};

pub enum Msg { App(ToApp), /// one of the functions that are kept, and what it gets
    Call(u32, D), Done(u64, Result<D, String>), /// bytes for a thing: a terminal, a socket
    Feed(u32, Vec<u8>), Gone }
/// The app's files: packed, or a folder while it is being written.
pub enum Files { Pack(apkg::Apkg), Dir(PathBuf) }
impl Files {
    pub fn open(p: &Path) -> Result<(Files, apkg::Manifest), String> { if p.is_dir() { let m = std::fs::read(p.join("app.json")).map_err(|e| format!("{}: {e}", p.join("app.json").display()))?; let m = serde_json::from_slice(&m).map_err(|e| format!("app.json: {e}"))?; Ok((Files::Dir(p.into()), m)) } else { let a = apkg::Apkg::open(p).map_err(|e| format!("{}: {e}", p.display()))?; let m = a.manifest.clone(); Ok((Files::Pack(a), m)) } }
    pub fn read(&self, n: &str) -> Option<Vec<u8>> { match self { Files::Pack(a) => a.read(n), Files::Dir(d) => std::fs::read(d.join(n)).ok() } }
    pub fn size(&self, n: &str) -> Option<u64> { match self { Files::Pack(a) => a.sizes().find(|f| f.0 == n).map(|f| f.1), Files::Dir(d) => std::fs::metadata(d.join(n)).ok().map(|m| m.len()) } }
    /// Changes when anything in the app does, also where its version stays.
    pub fn stamp(&self) -> String { match self { Files::Pack(a) => a.stamp(), Files::Dir(_) => String::new() } }
    pub fn names(&self) -> Vec<String> { match self { Files::Pack(a) => a.names().map(Into::into).collect(), Files::Dir(d) => { let mut v = vec![]; list(d, "", &mut v); v } } }
    pub fn code(&self) -> Vec<(String, String)> { let mut n: Vec<String> = self.names().into_iter().filter(|n| n.starts_with("src/") && n.ends_with(".lyra")).collect(); n.sort_by_key(|n| (n != "src/main.lyra", n.clone())); n.into_iter().filter_map(|n| Some((n.clone(), String::from_utf8_lossy(&self.read(&n)?).to_string()))).collect() }
}
pub fn list(d: &Path, at: &str, o: &mut Vec<String>) { let mut e: Vec<_> = std::fs::read_dir(d).into_iter().flatten().flatten().collect(); e.sort_by_key(|e| e.file_name()); for e in e { let n = e.file_name().to_string_lossy().to_string(); if n.starts_with('.') || at.is_empty() && n == "phone" && e.path().join("app.json").exists() || at.is_empty() && n == "build" || n.ends_with(".apkg") { continue; } if e.file_type().is_ok_and(|t| t.is_dir()) { list(&e.path(), &format!("{at}{n}/"), o); } else { o.push(format!("{at}{n}")); } } }

pub struct Win { pub id: u32, decl: usize, args: Vec<V>, acts: VecDeque<(u32, Vec<Act>)>, gen: u32, last: Option<ui::View>, title: String, pub w: f32, pub h: f32, pub active: bool, pub closed: bool, sent: bool, on_close: Option<V>, asked: (f32, f32), /// on a phone: which of the pages of `split` is seen, how many there are, and whether one came back to it
    deep: Option<usize>, levels: usize, back: bool, name: String, /// what the way back does now, and how the page stands on the screen; said anew each time it is drawn
    on_back: Option<V>, page: crate::phone::Stand, /// what takes away the uppermost of the pages of `pages`
    turn: Option<V> }
#[derive(Default)]
pub struct Host {
    pub id: String, pub name: String, pub version: String, /// its picture, as `image` takes it
    pub icon: String, pub data: PathBuf, pub allow: Vec<String>, /// it came with the system
    pub ours: bool, /// what the person has chosen for it
    pub given: std::cell::RefCell<std::collections::HashSet<PathBuf>>, pub kept: HashMap<String, Value>, pub dark: bool, pub accent: String, pub quit: bool, pub stay: bool, pub tx: Tx, out: Option<Sender<Vec<u8>>>, held: Vec<V>, fed: Vec<std::rc::Weak<dyn Thing>>, files: Option<Files>,
    pub wins: Vec<Win>, pub win: u32, decls: Vec<Decl>, next: u64, pub wake: Vec<(u64, V)>, pub alive: bool, pub quiet: bool, saved: String, said: Vec<String>, fetching: std::collections::HashSet<String>, titles: HashMap<u32, (String, f32, f32)>,
}
/// So that a `Host` can be made before there is anyone who listens.
#[derive(Clone)]
pub struct Tx(pub Sender<Msg>);
impl Default for Tx { fn default() -> Tx { Tx(channel().0) } }
impl std::ops::Deref for Tx { type Target = Sender<Msg>; fn deref(&self) -> &Sender<Msg> { &self.0 } }
/// On phones a program of the app lies among the libraries of its .apk: from there, and only there, Android lets it be started.
fn lib(n: &str) -> Option<PathBuf> { if !cfg!(target_os = "android") { return None; } let a = std::env::var("ASTRA_APK").ok()?; Some(format!("{a}!/lib/{}/lib{n}.so", if cfg!(target_arch = "x86_64") { "x86_64" } else { "arm64-v8a" }).into()) }
const HELD: u32 = 1 << 20;
fn sum(s: &str) -> String { let mut h = 0xcbf29ce484222325u64; for b in s.bytes() { h = (h ^ b as u64).wrapping_mul(0x100000001b3); } format!("{h:016x}") }
pub fn cache() -> PathBuf { Path::new(&crate::kit::home()).join(".cache/astra") }
impl Host {
    pub fn may(&self, k: &str) -> bool { self.allow.iter().any(|a| a == k || a == "system" && self.ours) }
    fn hello(&mut self) -> ToBoard { let i = self.icon.clone(); ToBoard::Hello { app: self.id.clone(), pid: std::process::id(), name: self.name.clone(), icon: self.pic(&i) } }
    /// Something that is called later, perhaps often.
    pub fn keep(&mut self, f: V) -> u32 { if self.held.len() < 3 { self.held.resize(3, V::None); /* (these are for "Now playing": app.live) */ } self.held.push(f); HELD + self.held.len() as u32 - 1 }
    pub fn watch(&mut self, t: std::rc::Weak<dyn Thing>) -> u32 { self.fed.push(t); self.fed.len() as u32 - 1 }
    /// What was taken out of the app lies here; what an earlier one left goes.
    fn kept(&self) -> PathBuf {
        let d = cache().join("apps").join(&self.id); let n = format!("{}-{}", self.version, self.files.as_ref().map(|f| f.stamp()).unwrap_or_default()); let p = d.join(&n);
        if !p.exists() { for e in std::fs::read_dir(&d).into_iter().flatten().flatten() { let o = e.file_name().to_string_lossy().to_string(); if o != n && of_version(&o) { let _ = std::fs::remove_dir_all(e.path()); } } } p
    }
    pub fn file(&self, n: &str) -> Option<Vec<u8>> { self.files.as_ref()?.read(n) }
    /// A program that lies in the app, ready to be started: `bin/linux-x86_64/NAME`, or `bin/NAME`.
    pub fn program(&self, n: &str) -> Option<PathBuf> {
        if n.is_empty() || n.contains(['/', '\\']) || n.starts_with('.') { return None; }
        for k in [format!("bin/{}-{}/{n}", std::env::consts::OS, std::env::consts::ARCH), format!("bin/{n}")] {
            let p = match &self.files { Some(Files::Dir(d)) => { let p = d.join(&k); if !p.is_file() { continue; } if k.starts_with("bin/android-") { if let Some(l) = lib(n) { return Some(l); } } p } Some(f) => {
                let Some(len) = f.size(&k) else { continue }; let p = self.kept().join(&k);
                // (as long as it should be: whole; anything else is written anew, beside it and then in one step)
                if std::fs::metadata(&p).map(|m| m.len()).ok() != Some(len) { let b = f.read(&k)?; std::fs::create_dir_all(p.parent()?).ok()?; let t = p.with_extension(format!("part{}", std::process::id())); std::fs::write(&t, b).ok()?; #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(&t, std::fs::Permissions::from_mode(0o755)); } std::fs::rename(&t, &p).ok()?; } p
            } None => return None }; return Some(p);
        }
        None
    }
    pub fn say(&mut self, s: &str) { println!("{s}"); self.said.push(s.into()); }
    pub fn send(&self, m: ToBoard) { if let Some(o) = &self.out { for m in crate::phone::out(m) { let _ = o.send(wire::pack(&m)); } } }
    /// What was said by the phone that is drawn around the app: past it, to the desktop.
    fn past(&self, l: Vec<ToBoard>) { if let Some(o) = &self.out { for m in l { let _ = o.send(wire::pack(&m)); } } }
    pub fn id(&mut self) -> u64 { self.next += 1; self.next }
    /// Where a picture is, for the one who draws it: "app:" is a file of the
    /// app, an address of the web is fetched and kept.
    pub fn pic(&mut self, s: &str) -> String {
        for k in ["plate:", "shape:"] { if let Some(r) = s.strip_prefix(k) { let p = self.pic(r); return if p.is_empty() { p } else { format!("{k}{p}") }; } }
        if let Some(n) = s.strip_prefix("app:") { if let Some(Files::Dir(d)) = &self.files { return d.join(n).says(); } let p = self.kept().join(n); if !p.exists() { let Some(b) = self.file(n) else { return String::new() }; if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); } let _ = std::fs::write(&p, b); } return p.says(); }
        if s.starts_with("https://") || s.starts_with("http://") { if !self.may("network") { return String::new(); } let p = cache().join("web").join(sum(s)); if p.exists() { return p.says(); } if self.fetching.insert(s.to_string()) { let (u, tx) = (s.to_string(), self.tx.clone()); std::thread::spawn(move || { let _ = std::fs::create_dir_all(p.parent().unwrap()); let t = p.with_extension("part"); let ok = if crate::bridge::there() { crate::kit::bring(&u, &t, 30_000_000, 40.0, |_| ()).is_ok() } else { std::process::Command::new("curl").args(["-fsSL", "-m", "40", "--max-filesize", "30000000", "--proto", "=https,http", "-A", "astraOS/27", "-o"]).arg(&t).args(["--", &u]).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success()) }; if ok { let _ = std::fs::rename(&t, &p); } else { let _ = std::fs::remove_file(&t); } let _ = tx.send(Msg::Done(0, Ok(D::J(Value::Null)))); }); } return String::new(); }
        if let Some(r) = s.strip_prefix("~/") { return format!("{}/{r}", crate::kit::home()); } s.into()
    }
    fn find(&mut self, id: u32) -> Option<&mut Win> { self.wins.iter_mut().find(|w| w.id == id) }
    pub fn open(&mut self, name: &str, args: Vec<V>) -> Result<u32, String> { let Some(decl) = self.decls.iter().rposition(|d| d.name == name) else { return Err(format!("there is no window “{name}”")) }; if let Some(w) = self.wins.iter().find(|w| w.decl == decl && !w.closed && w.args.len() == args.len() && w.args.iter().zip(&args).all(|(a, b)| a.same(b))) { let id = w.id; self.send(ToBoard::Raise { win: id }); return Ok(id); } let id = self.id() as u32; self.wins.push(Win { id, decl, args, acts: VecDeque::new(), gen: 0, last: None, title: String::new(), w: 0.0, h: 0.0, active: true, closed: false, sent: false, on_close: None, asked: (0.0, 0.0), deep: None, levels: 0, back: false, name: String::new(), on_back: None, page: Default::default(), turn: None }); Ok(id) }
    /// How the page of this window stands on a phone.
    pub fn stand(&mut self, f: impl FnOnce(&mut crate::phone::Stand, &mut Option<V>)) { let id = self.win; if let Some(w) = self.find(id) { f(&mut w.page, &mut w.on_back); } }
    /// `split` asks: which of so many pages is seen, and did one come back to it?
    pub fn level(&mut self, n: usize, start: usize, name: String) -> (usize, bool) { let id = self.win; let Some(w) = self.find(id) else { return (start, false) }; w.levels = n; w.name = name; let at = w.deep.unwrap_or(start).min(n - 1); w.deep = Some(at); (at, w.back) }
    /// So many pages lie over each other now (`pages`): did one just go away?
    pub fn piled(&mut self, n: usize, turn: Option<V>, name: String) -> bool { let id = self.win; let Some(w) = self.find(id) else { return false }; let (was, at) = (w.deep.unwrap_or(0), n.max(1) - 1); w.levels = n; w.name = name; w.deep = Some(at); w.turn = turn; if at != was { w.back = at < was; } w.back }
    /// To that page of the window (from 0); without a number to the next one.
    pub fn go(&mut self, to: Option<usize>) { let id = self.win; if let Some(w) = self.find(id) { let at = w.deep.unwrap_or(0); let to = to.unwrap_or(at + 1); w.back = to < at; let free = w.levels == 0 || w.turn.is_some(); w.deep = Some(if free { to } else { to.min(w.levels - 1) }); } }
    pub fn close(&mut self, id: u32) { if let Some(w) = self.find(id) { if !w.closed { w.closed = true; let s = w.sent; if s { self.send(ToBoard::Close { win: id }); } } } }
}
/// `1.0` or `1.0-3f9a01bc22`: a folder of ours, and not one that the app made for itself.
fn of_version(n: &str) -> bool { let (v, s) = n.split_once('-').unwrap_or((n, "")); v.contains('.') && v.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())) && (s.is_empty() || s.len() == 10 && s.bytes().all(|b| b.is_ascii_hexdigit())) }
/// A task waits here until somebody has an answer.
/// a place to wait: its number, whether somebody waits there, and what came before anybody did
struct Gate(u64, Cell<bool>, RefCell<Option<V>>);
impl Thing for Gate { fn kind(&self) -> &'static str { "gate" } fn call(&self, vm: &mut Vm, n: &str, a: &mut A) -> Res { match n { "wait" => { if let Some(v) = self.2.take() { return Ok(v); } self.1.set(true); Err(Stop::Wait(Wait::Gate(self.0))) } "open" => { let v = a.at(0); if self.1.replace(false) { vm.host.wake.push((self.0, v)); } else { self.2.replace(Some(v)); } Ok(V::None) } _ => Err(format!("a gate has no “{n}”").into()) } } }

fn natives(l: &mut Lib) {
    l.add(&[
        ("gate", |vm, _| { let i = vm.host.id(); Ok(V::Thing(Rc::new(Gate(i, Cell::new(false), RefCell::new(None))))) }), ("open", |vm, a| { let n = a.s("", 0); let r: Vec<V> = a.pos.drain(..).skip(1).collect(); vm.dirty = true; Ok(vm.host.open(&n, r)?.to_string().into()) }),
        ("win.full", |vm, _| { let id = vm.host.win; vm.host.send(ToBoard::Full { win: id }); Ok(V::None) }),
        ("win.above", |vm, a| { let id = a.take("id", 1).and_then(|v| v.num()).map_or(vm.host.win, |n| n as u32); let on = a.b("", 0, true); vm.host.send(ToBoard::Above { win: id, on }); Ok(V::None) }),
        ("win.little", |vm, a| { let id = vm.host.win; let (w, h) = (a.n("", 0, 0.0) as f32, a.n("", 1, 0.0) as f32); vm.host.send(ToBoard::Little { win: id, w, h }); Ok(V::None) }),
        ("win.raise", |vm, a| { let id = a.n("", 0, vm.host.win as f64) as u32; vm.host.send(ToBoard::Raise { win: id }); Ok(V::None) }),
        ("win.close", |vm, a| { let id = a.take("", 0).and_then(|v| v.num()).map_or(vm.host.win, |n| n as u32); vm.host.close(id); vm.dirty = true; Ok(V::None) }), ("win.resize", |vm, a| { let id = vm.host.win; let (w, h) = (a.n("", 0, 600.0) as f32, a.n("", 1, 400.0) as f32); vm.host.send(ToBoard::Resize { win: id, w, h }); Ok(V::None) }), ("win.focus", |vm, a| { let k = ui::gap().key(a.s("", 0)).m.key; let id = vm.host.win; vm.host.send(ToBoard::Focus { win: id, key: k }); Ok(V::None) }),
        ("notify", |vm, a| { let id = vm.host.id() as u32; let mut n = Note { id, title: a.s("title", 0), text: a.s("text", 1), symbol: a.s("symbol", 2), quiet: a.b("quiet", usize::MAX, false), ..Default::default() }; let p = a.s("image", usize::MAX); n.image = vm.host.pic(&p); if let Some(V::Map(m)) = a.take("buttons", usize::MAX) { for (k, f) in m.m.borrow().iter() { let act = vm.host.keep(f.clone()); n.buttons.push(ui::Item { title: vm.text(k), act, ..Default::default() }); } } if let Some(f) = a.act("onTap") { n.tap = vm.host.keep(f); } vm.host.send(ToBoard::Notify(n)); Ok(V::None) }),
        ("alert", |vm, a| crate::kit::ask("confirm", json!({ "title": a.s("title", 0), "text": a.s("text", 1), "icon": a.take("symbol", usize::MAX).map_or_else(|| { let i = vm.host.icon.clone(); vm.host.pic(&i) }, |v| v.text()), "yes": vm.text("OK"), "only": true }))), ("confirm", |vm, a| crate::kit::ask("confirm", json!({ "title": a.s("title", 0), "text": a.s("text", 1), "yes": a.take("yes", 2).map_or_else(|| vm.text("OK"), |v| v.text()), "red": a.b("red", usize::MAX, false), "no": a.take("no", usize::MAX).map(|v| vm.text(&v.text())), "icon": a.take("symbol", usize::MAX).map_or_else(|| { let i = vm.host.icon.clone(); vm.host.pic(&i) }, |v| v.text()) }))),
        ("app.live", |vm, a| { if a.pos.is_empty() && a.named.is_empty() { vm.host.send(ToBoard::Live(None)); return Ok(V::None); } let mut l = wire::Live { kind: a.s("kind", 0), title: a.s("title", 1), sub: a.s("sub", 2), on: a.b("on", usize::MAX, true), at: a.n("at", usize::MAX, 0.0), of: a.n("of", usize::MAX, 0.0), ..Default::default() }; let p = a.s("image", usize::MAX); l.image = vm.host.pic(&p); let (k, n, p) = (a.take("onToggle", usize::MAX), a.take("onNext", usize::MAX), a.take("onBack", usize::MAX)); if vm.host.held.len() < 3 { vm.host.held.resize(3, V::None); } vm.host.held[0] = k.unwrap_or_default(); vm.host.held[1] = n.unwrap_or_default(); vm.host.held[2] = p.unwrap_or_default(); l.act = HELD; vm.host.send(ToBoard::Live(Some(l))); Ok(V::None) }), ("app.stay", |vm, a| { vm.host.stay = a.b("", 0, true); crate::bridge::tell("stay", vm.host.stay.into()); Ok(V::None) }), ("app.name", |vm, _| Ok(vm.host.name.as_str().into())), ("app.open", |vm, a| { let u = a.s("", 0); vm.host.send(ToBoard::Launch { app: String::new(), files: vec![u] }); Ok(V::None) }),
    ], false);
}

pub struct App { pub vm: Vm, prog: Program, rx: Receiver<Msg>, tasks: HashMap<u64, Fiber>, timers: Vec<(Instant, Timer)>, menus: Vec<Act>, shown: Vec<Menu>, save_at: Option<Instant>, dirt: bool, sys: HashMap<String, String> }
enum Timer { Wake(u64), Every(usize, f64), /// something to show, if what it was started with has shown nothing
    Show }

fn build(files: &[(String, String)], host: Host) -> Result<(Vm, Program), Vec<Fault>> {
    let mut lib = Lib::default(); crate::kit::put(&mut lib); let n = lib.nats.len(); crate::view::lib(&mut lib); for f in &mut lib.nats[n..] { f.shows = !matches!(f.name, "image" | "symbol" | "editor" | "term"); } natives(&mut lib); let mut code = Code::default(); let pre = compile(&mut code, &lib, &[("prelude".into(), crate::kit::PRELUDE.into()), ("pick".into(), include_str!("pick.lyra").into()), ("play".into(), include_str!("play.lyra").into())])?;
    let mut vm = Vm { code, lib: Rc::new(lib), globals: vec![], dirty: true, place: Default::default(), words: HashMap::new(), acts: vec![], ready: vec![], host, written: Default::default(), waited: Default::default() }; vm.globals.resize(vm.code.globals.len(), V::None);
    for k in &pre.start { let f = vm.clo(*k); if let Err(e) = vm.now(&f, A::default()) { return Err(vec![Fault { file: vm.place.0.clone(), line: vm.place.1.line, col: vm.place.1.col, what: e.text() }]); } }
    let mut lib = Rc::try_unwrap(std::mem::take(&mut vm.lib)).ok().unwrap(); for (n, i) in &pre.names { let v = vm.globals[*i as usize].clone(); if let Some(k) = n.strip_prefix("list_") { lib.ext.insert(("list", k.into()), v); } else if let Some(k) = n.strip_prefix("map_") { lib.ext.insert(("map", k.into()), v); } else if !n.starts_with('_') { if let Some((a, b)) = n.split_once('_') { if let Some(V::Map(t)) = lib.get(a) { t.m.borrow_mut().insert(b.into(), v); } } else { lib.put(n, v); } } }
    lib.hide("_disk"); vm.host.decls = pre.wins; vm.words = Default::default(); let mut p = compile(&mut vm.code, &lib, files)?; vm.host.decls.append(&mut p.wins); vm.lib = Rc::new(lib); vm.globals.resize(vm.code.globals.len(), V::None); Ok((vm, p))
}
/// Only reads the code: the faults, or none.
/// The names that every app finds, with those of the tables ("files.read").
pub fn names() -> Vec<String> { let mut lib = Lib::default(); crate::kit::put(&mut lib); let n = lib.nats.len(); crate::view::lib(&mut lib); for f in &mut lib.nats[n..] { f.shows = !matches!(f.name, "image" | "symbol" | "editor" | "term"); } natives(&mut lib); let mut v: Vec<String> = lib.nats.iter().map(|n| n.name.to_string()).collect(); v.sort(); v.dedup(); v }
/// The words of an app that people read, for its `lang/` files; and other strings that look like words.
pub fn words(files: &[(String, String)]) -> Result<(Vec<String>, Vec<String>), Vec<Fault>> {
    let v = build(files, Host::default())?.0; let c = &v.code; let mut on = vec![false; c.consts.len()]; for p in &c.protos { for o in &p.code { if let crate::comp::Op::T(i) | crate::comp::Op::Join(_, i) = o { on[*i as usize] = true; } } }
    let (mut a, mut b) = (vec![], vec![]); for (i, k) in c.consts.iter().enumerate() { if let V::Str(s) = k { if s.replace("{}", "").chars().any(char::is_alphabetic) { if on[i] { a.push(s.to_string()) } else { b.push(s.to_string()) } } } } Ok((a, b))
}
/// What the file of a language still lacks: what is shown for sure, and what stands in tables and may be.
pub fn untold(f: &Files, lang: &str) -> Result<(Vec<String>, Vec<String>), Vec<Fault>> {
    let ours: std::collections::HashSet<String> = words(&[])?.0.into_iter().collect(); let mut have = tongue::table(lang); if let Some(t) = f.read(&format!("lang/{lang}.txt")) { for l in String::from_utf8_lossy(&t).lines() { if let Some((a, b)) = l.split_once(" = ") { have.insert(a.trim().replace("\\n", "\n"), b.into()); } } }
    let code = |s: &str| gfx::symbol::exists(s) || s == "any" || !s.contains(' ') && s.contains(['+', '.', '_', '/', ':']) && !s.ends_with([':', '.']) || s.chars().all(|c| "dMyEHhmsa ,./:".contains(c)) && s.contains(['d', 'M', 'H']); let open = |s: &String| !ours.contains(s) && !have.contains_key(s) && !code(s);
    let (a, b) = words(&f.code())?; let a: Vec<String> = a.into_iter().filter(open).collect(); let b = b.into_iter().filter(|s| open(s) && !a.contains(s) && s.chars().next().is_some_and(|c| c.is_uppercase() || c == '{') && s.chars().count() > 2 && !s.contains(['<', '='])).collect(); Ok((a, b))
}
pub fn check(files: &[(String, String)]) -> Vec<Fault> { build(files, Host::default()).err().unwrap_or_default() }

/// Where there is no desktop of ours, the program that runs the app is one:
/// what the app says goes to `out`, what it is to hear comes from `hear`.
pub struct Inside { pub out: Sender<Vec<u8>>, pub hear: Receiver<ToApp>, /// it belongs to that program
    pub ours: bool }
static INSIDE: std::sync::Mutex<Option<Inside>> = std::sync::Mutex::new(None);
static STAGE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The next app that starts finds its desktop here.
pub fn inside(i: Inside) { STAGE.store(true, std::sync::atomic::Ordering::Relaxed); *INSIDE.lock().unwrap() = Some(i); }
/// Where this runs: "astraos", unless it is a guest somewhere else.
pub fn system() -> &'static str { if STAGE.load(std::sync::atomic::Ordering::Relaxed) { std::env::consts::OS } else { "astraos" } }
fn connect(tx: &Sender<Msg>) -> Option<Sender<Vec<u8>>> {
    if let Some(i) = INSIDE.lock().unwrap().take() { let tx = tx.clone(); std::thread::spawn(move || { while let Ok(m) = i.hear.recv() { if tx.send(Msg::App(m)).is_err() { return; } } let _ = tx.send(Msg::Gone); }); return Some(i.out); }
    #[cfg(unix)] { socket(tx) } #[cfg(not(unix))] { None }
}
#[cfg(unix)]
fn socket(tx: &Sender<Msg>) -> Option<Sender<Vec<u8>>> { let mut s = std::os::unix::net::UnixStream::connect(wire::socket()).ok()?; let mut w = s.try_clone().ok()?; let (o, from) = channel::<Vec<u8>>(); let tx = tx.clone(); std::thread::spawn(move || { use std::io::Write; while let Ok(b) = from.recv() { if w.write_all(&b).is_err() { return; } } let _ = w.shutdown(std::net::Shutdown::Both); }); std::thread::spawn(move || { while let Some(m) = wire::recv::<ToApp>(&mut s) { if tx.send(Msg::App(m)).is_err() { return; } } let _ = tx.send(Msg::Gone); }); Some(o) }

/// Two have changed the same thing since `base`: what only one of them changed
/// is taken from that one. Lists of things with an `id` are compared one by one.
fn merge(base: &Value, mine: &Value, other: &Value) -> Value {
    if mine == base || mine == other { return other.clone(); } if other == base { return mine.clone(); }
    match (mine, other) {
        (Value::Object(m), Value::Object(o)) => { let mut r = o.clone(); for (k, v) in m { r.insert(k.clone(), merge(&base[k], v, &other[k])); } for k in o.keys() { if !m.contains_key(k) && base.get(k) == o.get(k) { r.remove(k); } } Value::Object(r) }
        (Value::Array(m), Value::Array(o)) if m.iter().chain(o).all(|x| x["id"].is_string()) => {
            let find = |l: &[Value], id: &Value| l.iter().find(|x| x["id"] == *id).cloned(); let b = base.as_array().cloned().unwrap_or_default(); let mut r = vec![];
            for x in o { match (find(m, &x["id"]), find(&b, &x["id"])) { (Some(y), Some(z)) => r.push(merge(&z, &y, x)), (Some(y), None) => r.push(y), (None, Some(z)) if z == *x => {} (None, _) => r.push(x.clone()) } }
            for y in m { if find(o, &y["id"]).is_none() && find(&b, &y["id"]).is_none_or(|z| z != *y) { r.push(y.clone()); } } Value::Array(r) }
        _ => mine.clone(),
    }
}
/// `pages`: deeper, at the same depth, and back; and `app.go` opens the first one from a list that lies alone.
#[test]
fn pages_know_the_way() {
    let mut h = Host { win: 1, ..Default::default() }; h.wins.push(Win { id: 1, decl: 0, args: vec![], acts: VecDeque::new(), gen: 0, last: None, title: String::new(), w: 0.0, h: 0.0, active: true, closed: false, sent: false, on_close: None, asked: (0.0, 0.0), deep: None, levels: 0, back: false, name: String::new(), on_back: None, page: Default::default(), turn: None });
    let turn = || Some(V::from("back")); let deep = |h: &Host| h.wins[0].deep;
    assert!(!h.piled(1, turn(), "A".into())); h.go(None); assert_eq!(deep(&h), Some(1)); assert!(!h.piled(2, turn(), "B".into())); assert!(!h.piled(4, turn(), "C".into())); assert_eq!((deep(&h), h.wins[0].name.as_str()), (Some(3), "C"));
    assert!(h.piled(3, turn(), "B".into())); assert!(h.piled(3, turn(), "B".into()), "drawn once more on the way back"); assert!(!h.piled(4, turn(), "C".into())); h.go(Some(0)); assert!(h.piled(1, turn(), "A".into())); assert_eq!(deep(&h), Some(0));
}
#[test]
fn both_have_changed() {
    let i = |id: &str, t: &str, d: u8| json!({ "id": id, "text": t, "done": d }); let base = json!({ "items": [i("a", "Pane", 0), i("b", "Latte", 0), i("c", "Uova", 0), i("d", "Sale", 0)], "show": false });
    let mine = json!({ "items": [i("a", "Pane", 1), i("b", "Latte", 0), i("e", "Mie", 0), i("d", "Sale", 0)], "show": true }); let other = json!({ "items": [i("a", "Pane nero", 0), i("c", "Uova", 0), i("d", "Sale", 0), i("f", "Loro", 0)], "show": false });
    let r = merge(&base, &mine, &other); assert_eq!(r, json!({ "items": [i("a", "Pane nero", 1), i("d", "Sale", 0), i("f", "Loro", 0), i("e", "Mie", 0)], "show": true })); assert_eq!(merge(&base, &base, &other), other); assert_eq!(merge(&base, &mine, &base), mine);
}

impl App {
    pub fn start(path: &Path, args: Vec<String>) -> Result<App, String> {
        let (files, m) = Files::open(path)?; if m.phone() { crate::phone::dye(crate::maker::picture(&files, &m.icon)); } let (tx, rx) = channel(); let data = Path::new(&crate::kit::home()).join(".local/share/astra/apps").join(&m.id); let _ = std::fs::create_dir_all(&data); let kept: HashMap<String, Value> = std::fs::read(data.join("store.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let way = std::env::var("ASTRA_WAY").unwrap_or("24".into()); tongue::way(way.starts_with("24"), way.ends_with("us")); let lang = std::env::var("ASTRA_LANG").unwrap_or("en".into()); let name = m.names.get(&lang).or(m.names.get(lang.split('-').next().unwrap_or(""))).unwrap_or(&m.name).clone(); let code = files.code(); let ours = INSIDE.lock().unwrap().as_ref().is_some_and(|i| i.ours) || path.canonicalize().is_ok_and(|p| p.starts_with("/System/Applications") || !cfg!(target_os = "linux") && std::env::var_os("ASTRA_APPS").and_then(|d| PathBuf::from(d).canonicalize().ok()).is_some_and(|d| p.starts_with(d))); let host = Host { ours, id: m.id.clone(), name, version: m.version.clone(), icon: if m.icon.contains('.') { format!("app:{}", m.icon) } else if m.icon.is_empty() { "app".into() } else { m.icon.clone() }, data, allow: m.allow.clone(), kept, dark: true, accent: "#ff0084".into(), tx: Tx(tx.clone()), files: Some(files), alive: true, next: 100, ..Default::default() };
        let (mut vm, prog) = build(&code, host).map_err(|f| f.iter().map(|f| format!("{}:{}:{}: {}", f.file, f.line, f.col, f.what)).collect::<Vec<_>>().join("\n"))?;
        let mut out = None; for _ in 0..50 { out = connect(&tx); if out.is_some() { break; } std::thread::sleep(Duration::from_millis(60)); } if out.is_none() { return Err("the desktop does not answer".into()); } vm.host.out = out;
        let mut a = App { vm, prog, rx, tasks: HashMap::new(), timers: vec![], menus: vec![], shown: vec![], save_at: None, dirt: false, sys: HashMap::new() }; a.lang(&lang); let h = a.vm.host.hello(); a.vm.host.send(h);
        // (how the system looks comes first, so that nothing flashes)
        if m.phone() { crate::phone::begin(system() != "android", &a.vm.host.name.clone()); } if let Ok(m) = a.rx.recv_timeout(Duration::from_millis(400)) { a.msg(m); }
        for k in a.prog.start.clone() { let f = a.vm.clo(k); if let Err(e) = a.vm.now(&f, A::default()) { let p = &a.vm.place; return Err(format!("{}:{}:{}: {}", p.0, p.1.line, p.1.col, e.text())); } }
        a.vm.host.saved = a.store().to_string(); a.on("start", vec![]); // (only to say what is due, without showing itself)
        if args.first().is_some_and(|x| x == "quiet:") { let id = a.vm.host.id.clone(); a.on("news", vec![id.into()]); a.settle(); a.vm.host.quit = true; return Ok(a); }
        let first = a.vm.host.decls.iter().any(|d| d.name == "main"); if !args.is_empty() { let v = a.paths(args); a.on("open", vec![v]); } a.settle(); if first && a.vm.host.wins.is_empty() { let _ = a.vm.host.open("main", vec![]); }
        // (who has shown nothing yet does what it does when its icon is clicked)
        if !first && a.vm.host.wins.is_empty() && !a.vm.host.stay { if a.tasks.is_empty() { a.on("reopen", vec![]); a.settle(); } else { a.timers.push((Instant::now() + Duration::from_millis(1500), Timer::Show)); } }
        for (i, (t, _)) in a.prog.every.iter().enumerate() { let f = a.vm.clo(*t); let s = a.vm.now(&f, A::default()).ok().and_then(|v| v.num()).unwrap_or(1.0).max(0.01); a.timers.push((Instant::now() + Duration::from_secs_f64(s), Timer::Every(i, s))); } Ok(a)
    }
    fn paths(&self, f: Vec<String>) -> V { f.into_iter().map(|s| { let s = s.strip_prefix("file://").map_or(s.clone(), crate::kit::unpercent); crate::kit::give(&self.vm, &s); V::from(s) }).collect::<Vec<_>>().into() }
    fn lang(&mut self, l: &str) { tongue::set(l); self.sys = tongue::table(l); let mut w = self.sys.clone(); if let Some(t) = self.vm.host.file(&format!("lang/{l}.txt")) { for x in String::from_utf8_lossy(&t).lines() { if let Some((a, b)) = x.split_once(" = ") { w.insert(a.trim().into(), b.trim().replace("\\n", "\n")); } } } self.vm.words = w; self.vm.dirty = true; }
    fn on(&mut self, what: &str, v: Vec<V>) -> bool { let Some(k) = self.prog.on.get(what).copied() else { return false }; let f = self.vm.clo(k); self.call(f, v, self.vm.host.win); true }
    /// Starts a task; what it is given too much is left out.
    fn call(&mut self, f: V, mut v: Vec<V>, win: u32) { if let V::Fun(c) = &f { v.truncate(c.p.params.len()); } if matches!(f, V::None) { return; } self.vm.host.win = win; match self.vm.fiber(&f, A { pos: v, ..Default::default() }) { Ok(mut b) => { b.win = win; self.vm.ready.push((b, Ok(V::Miss))); } Err(e) => self.fault(e) } }
    fn fault(&mut self, e: V) { let p = &self.vm.place; let s = e.text(); eprintln!("{}:{}:{}: {s}", p.0, p.1.line, p.1.col); let t = self.vm.text(&s); let n = Note { id: 1, title: self.vm.host.name.clone(), text: t, symbol: "warning.fill".into(), ..Default::default() }; self.vm.host.send(ToBoard::Notify(n)); }
    /// Everything that can go on goes on until it waits.
    fn settle(&mut self) {
        for _ in 0..10000 {
            for (g, v) in std::mem::take(&mut self.vm.host.wake) { if let Some(b) = self.tasks.remove(&g) { self.vm.ready.push((b, Ok(v))); } } if self.vm.ready.is_empty() { return; }
            for (mut b, v) in std::mem::take(&mut self.vm.ready) { self.vm.host.win = b.win; let r = match v { Ok(V::Miss) => self.vm.run(&mut b), v => self.vm.resume(&mut b, v) }; self.dirt = true; match r { Ok(Ok(_)) => {} Err(e) => self.fault(e), Ok(Err(w)) => { let id = if let Wait::Gate(g) = w { g } else { self.vm.host.id() }; self.tasks.insert(id, b); match w { Wait::Job(f) => { let tx = self.vm.host.tx.clone(); std::thread::spawn(move || { let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| Err("this went wrong inside the system".into())); let _ = tx.send(Msg::Done(id, r)); }); } Wait::Ask(what, with) => self.vm.host.send(ToBoard::Ask { id: id as u32, what, with }), Wait::Sleep(s) => self.timers.push((Instant::now() + Duration::from_secs_f64(s.clamp(0.0, 1e7)), Timer::Wake(id))), Wait::Gate(_) => {} } } } }
        }
    }
    fn fire(&mut self, a: Act, v: ui::Val, win: u32) { if a.go { self.vm.host.win = win; self.vm.host.go(None); self.vm.dirty = true; } let none = v == ui::Val::None; let fixed = matches!(a.map, crate::view::Map::Fixed(_)); if let ui::Val::Drop(s) = &v { for l in s.lines().filter(|l| crate::kit::rooted(l)) { crate::kit::give(&self.vm, l); } } let v = a.value(v); if let Some(b) = &a.bind { if let Err(Stop::Err(e)) = self.vm.write(b, v.clone()) { self.fault(e); } } if let Some(f) = a.f { self.call(f, if none && !fixed { vec![] } else { vec![v] }, win); } }
    fn from_board(&mut self, m: ToApp) {
        match m {
            ToApp::Event { win, ev, gen, mods } => { if let Some(V::Map(m)) = self.vm.lib.get("win") { let mut m = m.m.borrow_mut(); for (i, k) in ["cmd", "shift", "alt"].into_iter().enumerate() { m.insert(k.into(), V::Bool(mods >> i & 1 == 1)); } } let a = self.vm.host.find(win).and_then(|w| w.acts.iter().rev().find(|a| a.0 == gen).and_then(|a| a.1.get((ev.act as usize).wrapping_sub(1)).cloned())); if let Some(a) = a { self.fire(a, ev.val, win); } }
            ToApp::Command { act } => if act >= HELD { let f = self.vm.host.held.get((act - HELD) as usize).cloned(); if let Some(f) = f { self.call(f, vec![], self.vm.host.win); } } else if let Some(a) = self.menus.get((act as usize).wrapping_sub(1)).cloned() { let w = self.vm.host.wins.iter().find(|w| w.active).map_or(self.vm.host.win, |w| w.id); self.fire(a, ui::Val::None, w); },
            ToApp::Size { win, w, h } => { if let Some(x) = self.vm.host.find(win) { x.w = w; x.h = h; } self.vm.dirty = true; } ToApp::Active { win, on } => { let mut was = on; if let Some(x) = self.vm.host.find(win) { was = x.active; x.active = on; } if on { self.vm.host.win = win; } if was != on { self.vm.dirty = true; if on { self.on("active", vec![]); } } }
            ToApp::Closing { win } if self.vm.host.find(win).is_some_and(|w| w.on_back.is_some() || w.turn.is_some() && w.deep.unwrap_or(0) > 0) => { let f = self.vm.host.find(win).and_then(|w| w.on_back.clone().or(w.turn.clone())); if let Some(f) = f { self.call(f, vec![], win); self.vm.dirty = true; } } ToApp::Closing { win } if self.vm.host.find(win).is_some_and(|w| w.levels > 1 && w.deep.unwrap_or(0) > 0) => { self.vm.host.win = win; let at = self.vm.host.find(win).and_then(|w| w.deep).unwrap_or(1); self.vm.host.go(Some(at - 1)); self.vm.dirty = true; } ToApp::Closing { win } => { let f = self.vm.host.find(win).and_then(|w| w.on_close.clone()); if let Some(f) = f { self.call(f, vec![], win); } else { self.vm.host.close(win); } }
            ToApp::Look { dark, accent, lang, h24, us } => { tongue::way(h24, us); self.vm.host.dark = dark; self.vm.host.accent = accent; if lang != tongue::which() || self.sys.is_empty() { self.lang(&lang); } self.vm.dirty = true; }
            ToApp::Answer { id, ok, with } => if let Some(b) = self.tasks.remove(&(id as u64)) { let v = self.vm.of(&with); self.vm.ready.push((b, if ok { Ok(v) } else { Err(v) })); }, ToApp::Files(f) => { let v = self.paths(f); self.on("open", vec![v]); } ToApp::Reopen => { if !self.on("reopen", vec![]) && self.vm.host.wins.iter().all(|w| w.closed) { let _ = self.vm.host.open("main", vec![]); self.vm.dirty = true; } }
            ToApp::Quit => self.vm.host.quit = true, ToApp::News(k) => { if k == self.vm.host.id { self.fresh(); } self.on("news", vec![k.into()]); }
        }
    }
    fn msg(&mut self, m: Msg) {
        match m { Msg::App(m) => { let (l, o) = crate::phone::back(m); self.vm.host.past(o); for m in l { self.from_board(m); } } Msg::Call(f, d) => { let f = self.vm.host.held.get((f - HELD) as usize).cloned(); if let Some(f) = f { let v = self.vm.data(d); self.call(f, vec![v], self.vm.host.win); } } Msg::Done(0, _) => self.vm.dirty = true, Msg::Done(id, r) => if let Some(b) = self.tasks.remove(&id) { let r = r.map(|d| self.vm.data(d)).map_err(V::from); self.vm.ready.push((b, r)); }, Msg::Feed(i, b) => { let t = self.vm.host.fed.get(i as usize).and_then(|t| t.upgrade()); if let Some(t) = t { t.eat(&mut self.vm, &b); } } Msg::Gone => self.again() }
    }
    /// The desktop has gone; perhaps it comes back.
    fn again(&mut self) { self.save(); if system() != "astraos" { self.vm.host.quit = true; return; } for _ in 0..100 { std::thread::sleep(Duration::from_millis(100)); let tx = self.vm.host.tx.0.clone(); if let Some(o) = connect(&tx) { self.vm.host.out = Some(o); let h = self.vm.host.hello(); self.vm.host.send(h); for w in &mut self.vm.host.wins { w.sent = false; w.last = None; } self.shown.clear(); self.vm.dirty = true; return; } } self.vm.host.quit = true; }

    fn draw(&mut self) {
        self.vm.dirty = false; let here = self.vm.host.win; for i in 0..self.vm.host.wins.len() {
            let w = &self.vm.host.wins[i]; if w.closed { continue; } let (id, decl, args) = (w.id, w.decl, w.args.clone()); let (a, b) = { let d = &self.vm.host.decls[decl]; (d.args, d.body) }; self.vm.host.win = id;
            if let Some(V::Map(m)) = self.vm.lib.get("win") { m.m.borrow_mut().insert("id".into(), V::from(id as usize)); } let f = self.vm.clo(a); let t = match self.vm.now(&f, A { pos: args.clone(), ..Default::default() }) { Ok(t) => t, Err(e) => { self.fault(e); V::None } }; let g = |k: &str| if let V::Map(m) = &t { m.m.borrow().get(k).cloned().filter(|v| !matches!(v, V::None)) } else { None }; let n = |k: &str, d: f32| g(k).and_then(|v| v.num()).map_or(d, |v| v as f32);
            let title = g("title").map_or(self.vm.host.name.clone(), |t| t.text()); let fixed = g("fixed").is_some_and(|v| v.yes()); let (dw, dh) = (n("width", 720.0), n("height", 480.0)); let spec = Spec { title: title.clone(), w: dw, h: dh, min_w: n("minWidth", if fixed { dw } else { 320.0 }), min_h: n("minHeight", if fixed { dh } else { 220.0 }), fixed, bare: g("frame").is_some_and(|v| !v.yes()), remember: g("remember").is_none_or(|v| v.yes()), key: { let d = self.vm.host.decls[decl].name.clone(); match g("keep") { Some(k) => format!("{d}.{}", k.text()), None if g("remember").is_none_or(|v| v.yes()) => d, None => String::new() } } };
            { let w = &mut self.vm.host.wins[i]; w.on_close = g("onClose"); if w.w == 0.0 { w.w = dw; w.h = dh; } }
            let (ww, wh, act) = { let w = &self.vm.host.wins[i]; (w.w, w.h, w.active) }; if let Some(V::Map(m)) = self.vm.lib.get("win") { let mut m = m.m.borrow_mut(); for (k, v) in [("id", V::from(id as usize)), ("width", (ww as f64).into()), ("height", (wh as f64).into()), ("active", act.into())] { m.insert(k.into(), v); } }
            { let w = &mut self.vm.host.wins[i]; w.levels = 0; w.on_back = None; w.turn = None; w.page = crate::phone::Stand { level: w.deep.unwrap_or(0), ..Default::default() }; } self.vm.acts.clear(); let f = self.vm.clo(b); let r = self.vm.now(&f, A { pos: args, ..Default::default() }); let v = match r { Ok(v) => crate::view::whole(&mut self.vm, v, spec.bare), Err(e) => { let p = self.vm.place.clone(); eprintln!("{}:{}:{}: {}", p.0, p.1.line, p.1.col, e.text()); ui::kit::nothing("warning.fill", &self.vm.text("Something went wrong"), &e.text()).bg(ui::Tone::Window) } }; let acts = std::mem::take(&mut self.vm.acts);
            let w = &mut self.vm.host.wins[i]; let (bare, whole) = crate::view::bare(&v, 5); (w.page.bare, w.page.whole, w.page.back, w.page.fall) = (bare, whole, w.on_back.is_some(), crate::phone::fallen(&v, 4)); crate::phone::level(id, crate::phone::Stand { level: if w.levels > 0 { w.deep.unwrap_or(0) } else { 0 }, levels: w.levels, name: w.name.clone(), each: w.turn.is_some(), ..w.page.clone() }); let mut say = vec![]; if !w.sent { w.sent = true; w.title = title.clone(); say.push(ToBoard::Open { win: id, spec }); } else if w.title != title { w.title = title.clone(); say.push(ToBoard::Title { win: id, title }); } if fixed { if w.asked != (0.0, 0.0) && w.asked != (dw, dh) { say.push(ToBoard::Resize { win: id, w: dw, h: dh }); } w.asked = (dw, dh); }
            if w.last.as_ref() == Some(&v) { if let Some(a) = w.acts.back_mut() { a.1 = acts; } } else { w.gen += 1; w.acts.push_back((w.gen, acts)); if w.acts.len() > 48 { w.acts.pop_front(); } say.push(ToBoard::Show { win: id, view: v.clone(), gen: w.gen }); w.last = Some(v); } for m in say { self.vm.host.send(m); }
        }
        self.vm.host.win = here; self.vm.host.wins.retain(|w| !w.closed); self.vm.acts.clear(); let mut m = vec![]; for (t, b) in self.prog.menus.clone() { let (t, b) = (self.vm.clo(t), self.vm.clo(b)); let title = self.vm.now(&t, A::default()).map(|v| v.text()).unwrap_or_default(); match self.vm.now(&b, A::default()) { Ok(v) => { let v = crate::vm::flat(v); m.push(Menu { title, items: crate::view::items(&v) }); } Err(e) => self.fault(e) } } self.menus = std::mem::take(&mut self.vm.acts); if m != self.shown { self.shown = m.clone(); self.vm.host.send(ToBoard::Menus(m)); } self.vm.dirty = false;
    }
    fn store(&self) -> Value { let mut m = json!({}); for i in &self.vm.code.saves { m[&self.vm.code.globals[*i as usize]] = self.vm.globals[*i as usize].json(); } m }
    fn save(&mut self) { self.save_at = None; if self.vm.code.saves.is_empty() { return; } let s = self.store().to_string(); if s != self.vm.host.saved { home::files::soon(self.vm.host.data.join("store.json"), s.clone().into_bytes()); self.vm.host.saved = s; } }

    /// The file with what is saved was changed by somebody else (another device
    /// of the person): take that in, and keep what was changed here since.
    fn fresh(&mut self) {
        if self.vm.code.saves.is_empty() { return; } let Some(file) = std::fs::read(self.vm.host.data.join("store.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { return }; let base = serde_json::from_str(&self.vm.host.saved).unwrap_or(Value::Null); let all = merge(&base, &self.store(), &file);
        for i in self.vm.code.saves.clone() { if let Some(v) = all.get(&self.vm.code.globals[i as usize]) { let v = self.vm.of(v); self.vm.globals[i as usize] = v; } } self.vm.host.saved = file.to_string(); self.vm.dirty = true; self.dirt = true;
    }

    pub fn run(&mut self) {
        loop {
            self.settle(); if self.vm.dirty { self.draw(); } for m in crate::phone::told() { self.from_board(m); } if self.vm.dirty { self.draw(); } if std::mem::take(&mut self.dirt) && self.save_at.is_none() { self.save_at = Some(Instant::now() + Duration::from_millis(500)); }
            if self.vm.host.quit || self.vm.host.wins.is_empty() && !self.vm.host.stay && self.tasks.is_empty() && self.vm.ready.is_empty() && !self.timers.iter().any(|t| matches!(t.1, Timer::Show)) { if !self.vm.host.quit { self.vm.host.quit = true; } self.on("quit", vec![]); self.settle(); let end = Instant::now() + Duration::from_secs(2); while !self.tasks.is_empty() && Instant::now() < end && self.prog.on.contains_key("quit") { if let Ok(m) = self.rx.recv_timeout(Duration::from_millis(50)) { if matches!(m, Msg::Gone) { break; } self.msg(m); self.settle(); } } self.save(); home::files::wait(); self.vm.host.send(ToBoard::Bye); std::thread::sleep(Duration::from_millis(30)); return; }
            let now = Instant::now(); let next = self.timers.iter().map(|t| t.0).chain(self.save_at).min(); let m = match next { Some(t) if t <= now => None, Some(t) => self.rx.recv_timeout(t - now).ok(), None => self.rx.recv().ok() };
            if let Some(m) = m { self.msg(m); for _ in 0..200 { match self.rx.try_recv() { Ok(m) => { self.settle(); self.msg(m); } Err(_) => break } } }
            let now = Instant::now(); if self.save_at.is_some_and(|t| t <= now) { self.save(); } let mut i = 0; while i < self.timers.len() { if self.timers[i].0 > now { i += 1; continue; } match self.timers[i].1 { Timer::Show => { self.timers.swap_remove(i); if self.vm.host.wins.is_empty() && !self.vm.host.stay { self.on("reopen", vec![]); } } Timer::Wake(id) => { self.timers.swap_remove(i); if let Some(b) = self.tasks.remove(&id) { self.vm.ready.push((b, Ok(V::None))); } } Timer::Every(k, s) => { let t = &mut self.timers[i].0; *t += Duration::from_secs_f64(s); if *t < now { *t = now + Duration::from_secs_f64(s); } i += 1; let f = self.vm.clo(self.prog.every[k].1); self.call(f, vec![], self.vm.host.win); } } }
        }
    }
}
#[allow(unused)]
fn unused(_: &Bind) {}
