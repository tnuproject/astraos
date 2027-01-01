//! What an app takes for the desktop: its windows, its menus, the answers to
//! its questions. How the windows get onto a screen is another's business.
use crate::board::MenuFor;
use crate::frame::{Frame, Sheet, Toast};
use lyra::run::{App, Inside};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};
use ui::{Out, Theme, Val};
use wire::{json, Menu, ToApp, ToBoard, Value};

/// What has to be done around the windows.
#[derive(Debug, Clone, PartialEq)]
pub enum Want { Open(u32), Show(u32), Title(u32), Size(u32, f32, f32), Close(u32), Raise(u32), Full(u32), Above(u32, bool), Min(u32), Zoom(u32), Move(u32), Edge(u32, u8), Copy(String), Paste(u32), Bar }
/// From the app, or from work that was done aside.
pub enum Said { App(ToBoard), /// an answer to one of its questions
    Answer(u32, Result<Value, String>), /// a line of the menu bar of the system
    Menu(u32), Quit, /// it has ended; with this it could not begin
    End(Option<String>) }

pub struct Stage { pub frames: Vec<Frame>, pub menus: Vec<Menu>, pub theme: Theme, pub name: String, pub icon: String, pub want: Vec<Want>, to: Sender<ToApp>, tell: Box<dyn Fn(Said) + Send + Sync>, pub clip: Box<dyn FnMut() -> String>, /// 1 cmd, 2 shift, 4 alt
    pub mods: u8, front: u32, pub bar: bool }

/// An app for phones may have a colour of its own. (Read by hand: the player of the phone is built without the crate of the packages.)
fn tint(path: &std::path::Path) -> Option<gfx::Color> { let m: serde_json::Value = serde_json::from_slice(&std::fs::read(path.join("app.json")).ok()?).ok()?; let s = m["tint"].as_str()?.strip_prefix('#').filter(|s| m["device"] == "phone" && s.len() == 6)?; u32::from_str_radix(s, 16).ok().map(gfx::hex) }

impl Stage {
    /// Starts the app; what it says comes through `tell`.
    pub fn new(path: PathBuf, files: Vec<String>, ours: bool, name: String, mut theme: Theme, tell: impl Fn(Said) + Send + Sync + Clone + 'static) -> Stage {
        if let Some(c) = tint(&path) { theme.accent = c; }
        let (out, said) = channel::<Vec<u8>>(); let (to, hear) = channel::<ToApp>(); let t = tell.clone();
        std::thread::spawn(move || { while let Ok(b) = said.recv() { match serde_json::from_slice::<ToBoard>(&b[4..]) { Ok(m) => t(Said::App(m)), Err(e) => eprintln!("{e}") } } });
        let s = Stage { frames: vec![], menus: vec![], theme, name, icon: String::new(), want: vec![], to, tell: Box::new(tell.clone()), clip: Box::new(String::new), mods: 0, front: 0, bar: !cfg!(target_os = "macos") }; s.look();
        lyra::run::inside(Inside { out, hear, ours });
        std::thread::Builder::new().name("app".into()).stack_size(64 << 20).spawn(move || { let r = App::start(&path, files).map(|mut a| a.run()); tell(Said::End(r.err())); }).expect("a thread"); s
    }
    fn look(&self) { let [r, g, b, _] = self.theme.accent.0; let h = |v: f32| (v * 255.0).round() as u8; self.send(ToApp::Look { dark: self.theme.dark, accent: format!("#{:02x}{:02x}{:02x}", h(r), h(g), h(b)), lang: std::env::var("ASTRA_LANG").unwrap_or("en".into()), h24: std::env::var("ASTRA_WAY").is_ok_and(|w| w.starts_with("24")), us: std::env::var("ASTRA_WAY").is_ok_and(|w| w.ends_with("us")) }); }
    pub fn dark(&mut self, d: bool) { if self.theme.dark != d { self.theme.dark = d; for f in &mut self.frames { f.retheme(self.theme); } self.look(); } }
    pub fn send(&self, m: ToApp) { let _ = self.to.send(m); }
    pub fn at(&mut self, n: u32) -> Option<&mut Frame> { self.frames.iter_mut().find(|f| f.n == n) }
    pub fn front(&mut self) -> Option<&mut Frame> { let n = self.front; let i = self.frames.iter().position(|f| f.n == n && f.ready).or_else(|| self.frames.iter().rposition(|f| f.ready))?; Some(&mut self.frames[i]) }
    pub fn active(&mut self, n: u32, on: bool) { if on { self.front = n; } if let Some(f) = self.at(n) { f.active.set(on as u8 as f32); if !on { f.menu.close(); f.ui.leave(); } f.dirty = true; } self.send(ToApp::Active { win: n, on }); }
    pub fn size(&mut self, n: u32, w: f32, h: f32, scale: f32) { let Some(f) = self.at(n) else { return }; let new = (f.w, f.h) != (w, h); f.size(w, h, scale); if f.glass.is_some() { f.glass = Some(crate::glass(w, h)); } if new { self.send(ToApp::Size { win: n, w, h }); } }
    /// The person wants it closed: the app is asked.
    pub fn closing(&self, n: u32) { self.send(ToApp::Closing { win: n }); }

    pub fn said(&mut self, s: Said) {
        match s { Said::App(m) => self.app(m), Said::Answer(id, r) => { let (ok, with) = match r { Ok(v) => (true, v), Err(e) => (false, e.into()) }; self.send(ToApp::Answer { id, ok, with }); } Said::Menu(act) => self.send(ToApp::Command { act }), Said::Quit => { if self.frames.is_empty() { self.send(ToApp::Quit); } for f in &self.frames { self.closing(f.n); } } Said::End(_) => {} }
    }
    fn app(&mut self, m: ToBoard) {
        match m {
            ToBoard::Hello { name, icon, .. } => { self.name = name; self.icon = icon; }
            ToBoard::Open { win, spec } => { let mut f = Frame::new(win, spec, self.theme, self.bar); if f.spec.key == "phone" { f.glass = Some(crate::glass(f.w, f.h)); } self.frames.push(f); self.want.push(Want::Open(win)); }
            ToBoard::Show { win, view, gen: g } => { let menus = !self.menus.is_empty(); if let Some(f) = self.at(win) { let first = !f.ready; f.show(view, g); f.menus = menus; if first { self.want.push(Want::Show(win)); } } }
            ToBoard::Title { win, title } => { if let Some(f) = self.at(win) { f.spec.title = title; self.want.push(Want::Title(win)); } }
            ToBoard::Resize { win, w, h } => self.want.push(Want::Size(win, w, h)), ToBoard::Raise { win } => self.want.push(Want::Raise(win)), ToBoard::Full { win } => self.want.push(Want::Full(win)),
            ToBoard::Above { win, on } => self.want.push(Want::Above(win, on)), ToBoard::Little { win, w, h } => if w > 0.0 { self.want.push(Want::Size(win, w, h)); },
            ToBoard::Close { win } => { self.frames.retain(|f| f.n != win); self.want.push(Want::Close(win)); }
            ToBoard::Focus { win, key } => { if let Some(f) = self.at(win) { f.ui.focus_key(key); f.dirty = true; } }
            ToBoard::Type { win, text } => { if let Some(f) = self.at(win) { f.ui.paste(&text); f.dirty = true; } }
            ToBoard::Menus(m) => { for f in &mut self.frames { f.menus = !m.is_empty(); f.dirty = true; } self.menus = m; self.want.push(Want::Bar); }
            ToBoard::Copy(s) => self.want.push(Want::Copy(s)), ToBoard::Live(l) => crate::near::live(l), ToBoard::Badge(_) | ToBoard::Bye => {}
            ToBoard::Notify(n) => { if crate::near::note(&n) { return; } let icon = self.icon.clone(); if let Some(f) = self.front() { f.toast(Toast::new(n, icon, f.theme)); } }
            // (other apps of astraOS are not here: files and addresses are for the system)
            // (what goes to the market is sent from the page for developers)
            ToBoard::Launch { app, files } if crate::near::launch(&app, &files) => {}
            ToBoard::Launch { app, files } if app == "market" => { for f in files.iter().filter_map(|f| f.strip_prefix("send:")) { if let Some(d) = std::path::Path::new(f).parent() { let _ = crate::near::open(&d.display().to_string()); } } let _ = crate::near::open(&home::sub("developer")); }
            ToBoard::Launch { app, files } => { if app.is_empty() { for f in files { if let Err(e) = crate::near::open(&f) { eprintln!("{f}: {e}"); } } } }
            ToBoard::Ask { id, what, with } => self.ask(id, &what, with),
        }
    }
    fn ask(&mut self, id: u32, what: &str, w: Value) {
        if crate::near::ask(id, what, &w) { return; }
        let s = |v: &Value| v.as_str().unwrap_or("").to_string(); let r = match what {
            "confirm" => { let front = self.front().map(|f| f.n); match front.and_then(|n| self.at(n)) { Some(f) => { f.ask(Sheet::new(id, &w, f.theme)); return; } None => Ok(json!(false)) } }
            "trash" => { let p = s(&w); let tell = &self.tell; tell(Said::Answer(id, crate::near::trash(&p).map(|_| json!(true)))); return; }
            "open" | "url" => crate::near::open(&s(&w)).map(|_| json!(true)).map_err(|e| e.to_string()), "clip" => Ok((self.clip)().into()),
            "look" => Ok(json!({ "dark": self.theme.dark, "accent": "#ff0084" })), "refresh" | "sound" => Ok(json!(true)), "apps" => Ok(json!([])), "sign" => Ok(Value::Null), "notes" => Ok(json!(0)), "conf" => Ok(Value::Null),
            _ => Err("This is only on astraOS".into()),
        }; self.said(Said::Answer(id, r));
    }

    /// Lets time pass. true: something moves.
    pub fn tick(&mut self, dt: f32) -> bool {
        let mut go = false; let (mods, bar) = (self.mods, self.bar); let mut say = vec![]; let mut want = vec![];
        for f in &mut self.frames {
            go |= f.tick(dt); let (n, g) = (f.n, f.gen_); say.extend(std::mem::take(&mut f.early).into_iter().map(|(ev, gen)| ToApp::Event { win: n, ev, gen, mods }));
            for o in std::mem::take(&mut f.ui.out) { match o { Out::Event(ev) => say.push(ToApp::Event { win: n, ev, gen: g, mods }), Out::Menu(mut i, r, at) => { for i in &mut i { if ui::is_text(i.act) { i.title = tongue::t(&i.title); } } let (t, w, h) = (f.theme, f.glass.map_or(f.w, |g| g.right()), f.h); f.menu.touch = f.spec.key == "phone"; f.menu.open(i, r, at, MenuFor::Win(g), t, w, h); go = true; } Out::Copy(s) => want.push(Want::Copy(s)), Out::Paste => want.push(Want::Paste(n)), Out::Say(s) => crate::near::aloud(&s), Out::Drag(..) | Out::Drop(_) => {} } }
            for (act, who, val) in std::mem::take(&mut f.menu.done) { f.menu.close(); go = true; if ui::is_text(act) { f.ui.text_do(act); continue; } match who { MenuFor::App => say.push(ToApp::Command { act }), MenuFor::Win(g) => say.push(ToApp::Event { win: n, ev: ui::Event { act, val }, gen: g, mods }) } }
            for (id, v) in std::mem::take(&mut f.answers) { say.push(ToApp::Answer { id, ok: true, with: v }); } for act in std::mem::take(&mut f.commands) { say.push(ToApp::Command { act }); } want.append(&mut f.want);
        }
        let _ = bar; for m in say { self.send(m); } self.want.append(&mut want); go
    }
    /// The menu behind the button in the window, where there is no bar for it.
    pub fn list(&mut self, n: u32) {
        let items: Vec<ui::Item> = self.menus.iter().filter(|m| !m.items.is_empty()).map(|m| ui::Item { title: tongue::t(&m.title), kids: m.items.clone(), ..Default::default() }).collect(); if let Some(f) = self.at(n) { let (t, w, h, r) = (f.theme, f.w, f.h, f.burger()); f.menu.open(items, r, false, MenuFor::App, t, w, h); f.dirty = true; }
    }
    pub fn key(&mut self, n: u32, k: &ui::Key) {
        let name = k.name.clone(); let Some(f) = self.at(n) else { return }; if f.key(k) { return; }
        if matches!(name.as_str(), "f10" | "alt") && self.bar && !self.menus.is_empty() { return self.list(n); }
        if k.name == "f11" { self.want.push(Want::Full(n)); return; }
        let c = k.combo(); fn find(v: &[ui::Item], c: &str) -> Option<u32> { v.iter().find_map(|i| if !i.keys.is_empty() && !i.off && same(&i.keys, c) { Some(i.act) } else { find(&i.kids, c) }) }
        if let Some(act) = self.menus.iter().find_map(|m| find(&m.items, &c)) { self.send(ToApp::Command { act }); return; }
        if k.cmd && name == "w" && !k.shift { self.closing(n); } else if k.cmd && name == "q" { self.said(Said::Quit); }
    }
    pub fn paste(&mut self, n: u32) { let s = (self.clip)(); if let Some(f) = self.at(n) { f.paste(&s); } }
    pub fn typed(&mut self, n: u32, s: &str) { let _ = Val::None; let k = ui::Key { name: s.into(), text: s.into(), ..Default::default() }; self.key(n, &k); }
}
/// "cmd+shift+n" and "shift+cmd+n" are the same keys.
fn same(a: &str, b: &str) -> bool { let p = |s: &str| { let mut v: Vec<String> = if let Some(r) = s.strip_suffix("++") { r.split('+').map(Into::into).chain(["+".into()]).collect() } else { s.split('+').map(Into::into).collect() }; v.sort(); v }; p(a) == p(b) }
