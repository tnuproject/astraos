//! An app written in Lyra, on a phone. The same stage as on a computer without astraOS (`crates/stage`): the app talks to it, it
//! paints what the app shows; here it paints on a surface of Android, for a small activity (Kotlin, `mobile/android/player`).
//! One thread of the activity owns the card and calls in here.
#![cfg(target_os = "android")]
#[path = "../../sysboard/src/card.rs"]
mod card;
mod film;
#[path = "../../../crates/stage/src/frame.rs"]
mod frame;
#[path = "../../../sysboard/src/menu.rs"]
mod menu;
#[path = "../../../crates/stage/src/stage.rs"]
mod stage;
use card::{eglMakeCurrent, log, ANativeWindow_fromSurface, ANativeWindow_release, Card, P};
use jni::objects::{JClass, JObject, JString};
use jni::sys::{jboolean, jfloat, jint, jstring};
use jni::JNIEnv;
use stage::{Said, Stage, Want};
use std::cell::RefCell;
use std::sync::{mpsc::{channel, Receiver}, Condvar, Mutex};

mod board {
    #[derive(Clone, Copy, PartialEq, Debug)]
    pub enum MenuFor { App, Win(u32) }
    pub const CTRL: &str = "Ctrl";
}
#[allow(dead_code)]
#[path = "../../../sysboard/src/sound.rs"]
mod sound;
#[allow(dead_code)]
#[path = "../../../sysboard/src/places.rs"]
mod places;
mod pane { #[derive(Default)] pub struct Acts; }
mod lang { pub use tongue::t; }
/// What the system around has to do for the app: pairs, fetched by the activity.
mod near {
    use std::sync::Mutex;
    pub static OUT: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
    pub static ASIDE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    pub fn want(what: &str, with: impl Into<String>) { OUT.lock().unwrap().push((what.into(), with.into())); }
    pub fn open(what: &str) -> std::io::Result<()> { want("open", what); Ok(()) }
    /// Into the folder where files are kept until it is emptied, with a word of where they were (as on the computer).
    pub fn trash(p: &str) -> Result<(), String> {
        let at = std::path::Path::new(&lyra::kit::files_at()).join(".local/share/Trash"); let f = std::path::Path::new(p); let (to, info) = (at.join("files"), at.join("info")); for d in [&to, &info] { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; } let _ = std::fs::write(at.join(".nomedia"), "");
        let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or("There is no such file")?; let mut n = name.clone(); let mut i = 1; while to.join(&n).exists() { i += 1; n = match name.rsplit_once('.') { Some((a, b)) if !a.is_empty() => format!("{a} {i}.{b}"), _ => format!("{name} {i}") }; }
        let way: String = p.bytes().map(|b| if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect(); std::fs::rename(f, to.join(&n)).map_err(|e| e.to_string())?; let _ = std::fs::write(info.join(format!("{n}.trashinfo")), format!("[Trash Info]\nPath={way}\n")); want("gone", p); Ok(())
    }
    pub static SAID: Mutex<Option<std::sync::mpsc::Sender<crate::stage::Said>>> = Mutex::new(None);
    fn say(m: crate::stage::Said) { if let Some(t) = &*SAID.lock().unwrap() { let _ = t.send(m); } crate::knock(); }
    /// What an app asks of the system, and the system is here the phone.
    pub fn ask(id: u32, what: &str, w: &serde_json::Value) -> bool {
        if matches!(what, "confirm" | "trash" | "clip" | "look" | "url") { return false; } if what == "buzz" { ui::feel(ui::feel::named(w.as_str().unwrap_or(""))); } let (what, w) = (what.to_string(), w.clone());
        std::thread::spawn(move || { let r = if what == "buzz" { Ok(true.into()) } else if what == "sound" { bell(w.as_str().unwrap_or("note")); Ok(true.into()) } else if what == "zones" { Ok(crate::places::ZONES.iter().map(|z| serde_json::json!({ "id": z.0, "city": z.1, "place": [z.2, z.3] })).collect()) } else if what == "conf" { lyra::bridge::ask("place", w).map(|p| match (p[0].as_f64(), p[1].as_f64()) { (Some(a), Some(b)) => { let far = |z: &(&str, &str, f64, f64)| (z.2 - a).hypot((z.3 - b) * a.to_radians().cos()); let z = crate::places::ZONES.iter().min_by(|x, y| far(x).total_cmp(&far(y))).unwrap(); serde_json::json!({ "city": z.1, "place": [a, b] }) } _ => serde_json::Value::Null }) } else if what == "empty_trash" { let at = std::path::Path::new(&lyra::kit::files_at()).join(".local/share/Trash"); for d in ["files", "info"] { let _ = std::fs::remove_dir_all(at.join(d)); } Ok(true.into()) } else { lyra::bridge::ask(&what, w) }; say(crate::stage::Said::Answer(id, r)); }); true
    }
    /// The small sounds are made here, as on the computer, and kept as files.
    fn bell(what: &str) { let f = std::path::Path::new(&lyra::kit::home()).join(".cache").join(format!("{what}.wav")); if !f.exists() { let _ = std::fs::write(&f, crate::sound::wav(what)); } want("bell", f.display().to_string()); }
    pub fn launch(app: &str, files: &[String]) -> bool { if app.is_empty() { return false; } want("launch", serde_json::json!([app, files]).to_string()); true }
    pub fn live(l: Option<wire::Live>) { want("live", l.map_or(serde_json::Value::Null, |l| serde_json::json!({ "kind": l.kind, "title": l.title, "sub": l.sub, "image": l.image, "on": l.on, "at": l.at, "of": l.of, "act": l.act })).to_string()); }
    /// Who does not see the app is told by the system.
    pub fn note(n: &wire::Note) -> bool { let a = ASIDE.load(std::sync::atomic::Ordering::Relaxed); if a { want("note", serde_json::json!([n.id, n.title, n.text]).to_string()); } a }
    pub fn aloud(_: &str) {}
}
fn canvas(w: i32, h: i32) -> std::sync::Arc<gfx::Image> { gfx::gl::hollow(w, h, false).unwrap_or_else(|| gfx::Image::new(w, h)) }
fn glass(w: f32, h: f32) -> gfx::Rect { gfx::rect(0.0, 0.0, w, h) }

static SAID: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());
fn knock() { *SAID.0.lock().unwrap() = true; SAID.1.notify_one(); }

struct All { s: Stage, rx: Receiver<Said>, card: Option<Card>, w: f32, h: f32, scale: f32, over: Option<Option<String>>, films: film::Films, ground: Option<bool>, pen: Option<ui::Pen>, still: bool, again: bool, edge: bool }
thread_local! { static ALL: RefCell<Option<All>> = const { RefCell::new(None) }; }
static CLIP: Mutex<String> = Mutex::new(String::new());
fn with<R>(f: impl FnOnce(&mut All) -> R) -> Option<R> { ALL.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f))) }
fn text(e: &mut JNIEnv, s: &JString) -> String { e.get_string(s).map(|s| s.into()).unwrap_or_default() }

impl All {
    fn front(&mut self) -> Option<u32> { self.s.front().map(|f| f.n) }
    fn step(&mut self, mut dt: f32) -> i32 {
        while let Ok(m) = self.rx.try_recv() { if let Said::End(e) = m { if let Some(e) = &e { log(e); } self.over = Some(e); } else { self.s.said(m); } }
        if self.still && dt > 0.02 { ui::pass(dt - 0.016); dt = 0.016; } let _ = ui::soon(); let mut go = self.s.tick(dt.min(0.05)); let (w, h, k) = (self.w, self.h, self.scale);
        for x in std::mem::take(&mut self.s.want) { go = true; match x {
            Want::Open(n) => { self.s.size(n, w, h, k); if let Some(f) = self.s.at(n) { f.dirty = true; } self.s.active(n, true); } Want::Raise(n) => self.s.active(n, true), Want::Close(n) if self.s.at(n).is_some() => self.s.closing(n),
            Want::Copy(t) => { *CLIP.lock().unwrap() = t.clone(); near::want("copy", t); } Want::Paste(n) => self.s.paste(n), _ => {}
        } }
        if let Some(c) = &self.card { let again = std::mem::take(&mut self.again); let keys = lyra::phone::keyed(); if let Some(f) = self.s.front() { if f.keys != keys { f.keys = keys; f.dirty = true; } f.see(lyra::phone::clear()); if !c.top[0].is_null() && (f.dirty || again) { f.dirty = true; unsafe { eglMakeCurrent(c.dpy, c.none, c.none, c.ctx); } f.paint(); c.show(0, &f.img); go = true; } } }
        if let Some(k) = ui::felt() { near::want("buzz", k); }
        let g = lyra::phone::ground(); if g != self.ground { self.ground = g; near::want("ground", match g { Some(true) => "dark", Some(false) => "light", _ => "" }); }
        let e = lyra::phone::turns(); if e != self.edge { self.edge = e; near::want("edge", if e { "yes" } else { "no" }); }
        self.still = !go; let writes = self.s.front().is_some_and(|f| f.ui.writes()); let pen = if writes { self.s.front().and_then(|f| f.ui.pen()) } else { None }; if pen != self.pen { if let Some(p) = &pen { near::want("pen", p.json()); } self.pen = pen; } let wait = if go { 0 } else { (ui::soon().min(3600.0) * 1000.0) as i32 }; go as i32 | (writes as i32) << 1 | (self.over.is_some() as i32) << 2 | wait << 3
    }
}

#[no_mangle] pub extern "system" fn Java_it_astraos_player_Engine_begin<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, assets: JString<'a>, app: JString<'a>, home: JString<'a>, files: JString<'a>, lang: JString<'a>, way: JString<'a>, dark: jboolean) -> jstring {
    let _ = card::NAME.set(c"Lyra"); std::panic::set_hook(Box::new(|i| log(&format!("{i}")))); let (assets, app, home, files, lang, way) = (text(&mut e, &assets), text(&mut e, &app), text(&mut e, &home), text(&mut e, &files), text(&mut e, &lang), text(&mut e, &way));
    // (nobody else runs yet: this is the time to say where things are)
    for (k, v) in [("ASTRA_ASSETS", assets.as_str()), ("HOME", &home), ("ASTRA_FILES", &files), ("TMPDIR", &format!("{home}/.cache")), ("ASTRA_LANG", &lang), ("ASTRA_WAY", &way), ("SSL_CERT_DIR", "/apex/com.android.conscrypt/cacerts")] { std::env::set_var(k, v); } let _ = std::fs::create_dir_all(format!("{home}/.cache"));
    ui::kit::for_phones(true); tongue::set(&lang); let card = match Card::new() { Ok(c) => Some(c), Err(x) => { log(&x); None } }; let (tx, rx) = channel(); *near::SAID.lock().unwrap() = Some(tx.clone()); lyra::bridge::set(Box::new(|w, v| { near::want(w, v.to_string()); knock(); })); let name = lyra::run::Files::open(app.as_ref()).map(|(_, m)| m.name).unwrap_or_default();
    let mut s = Stage::new(app.into(), vec![], false, name, ui::Theme { dark: dark != 0, ..Default::default() }, move |m| { let _ = tx.send(m); knock(); }); s.bar = true; s.clip = Box::new(|| CLIP.lock().unwrap().clone());
    let name = card.as_ref().map_or(String::new(), |c| c.name.clone()); ALL.with(|a| *a.borrow_mut() = Some(All { s, rx, card, w: 384.0, h: 832.0, scale: 1.0, over: None, films: Default::default(), ground: None, pen: None, still: false, again: false, edge: false })); e.new_string(name).map_or(std::ptr::null_mut(), |s| s.into_raw())
}
/// Waits until the app has something to say. On a thread of its own.
#[no_mangle] pub extern "system" fn Java_it_astraos_player_Engine_listen<'a>(_: JNIEnv<'a>, _: JClass<'a>) { let mut g = SAID.0.lock().unwrap(); while !*g { g = SAID.1.wait(g).unwrap(); } *g = false; }
#[no_mangle] pub extern "system" fn Java_it_astraos_player_Engine_surface<'a>(e: JNIEnv<'a>, _: JClass<'a>, s: JObject<'a>) { with(|a| { if let Some(c) = &mut a.card { let w = if s.is_null() { std::ptr::null_mut() } else { unsafe { ANativeWindow_fromSurface(e.get_native_interface() as P, s.as_raw() as P) } }; c.surface(0, w); if !w.is_null() { unsafe { ANativeWindow_release(w); } } } a.again = true; }); }
/// The size of the screen and what of it is covered (the clock, the line below, the keyboard), all in dots.
#[no_mangle] pub extern "system" fn Java_it_astraos_player_Engine_size<'a>(_: JNIEnv<'a>, _: JClass<'a>, w: jint, h: jint, scale: jfloat, l: jint, t: jint, r: jint, b: jint) {
    with(|a| { let k = scale.max(0.5); lyra::phone::edges([l, t, r, b].map(|v| v as f32 / k)); (a.w, a.h, a.scale) = (w as f32 / k, h as f32 / k, k); let (w, h) = (a.w, a.h); let l: Vec<u32> = a.s.frames.iter().map(|f| f.n).collect(); for n in l { a.s.size(n, w, h, k); a.s.send(wire::ToApp::Size { win: n, w, h }); } a.again = true; });
}
#[no_mangle] pub extern "system" fn Java_it_astraos_player_Engine_touch<'a>(_: JNIEnv<'a>, _: JClass<'a>, k: jint, x: jfloat, y: jfloat) { with(|a| { let s = a.scale; let (x, y) = (x / s, y / s); if let Some(f) = a.s.front() { match k { 0 => { f.moved(x, y); f.down(0, false); } 1 => f.moved(x, y), 2 => { f.moved(x, y); f.up(); } _ => f.free() } f.dirty = true; } }); }
#[no_mangle] pub extern "system" fn Java_it_astraos_player_Engine_key<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, name: JString<'a>, words: JString<'a>) { let (name, words) = (text(&mut e, &name), text(&mut e, &words)); with(|a| { let Some(n) = a.front() else { return }; if words.is_empty() { a.s.key(n, &ui::Key::plain(&name)); } else { for c in words.chars() { a.s.typed(n, &c.to_string()); } } }); }
/// The gesture back. false: there is nothing behind this page.
#[no_mangle] pub extern "system" fn Java_it_astraos_player_Engine_back<'a>(_: JNIEnv<'a>, _: JClass<'a>) -> jboolean { with(|a| { let Some(f) = a.s.front() else { return false }; let n = f.n; if f.menu.any() { f.menu.close(); f.dirty = true; return true; } if lyra::phone::deep() < 2 { return false; } a.s.closing(n); true }).unwrap_or(false) as jboolean }
/// "dark" (yes), "clip" (words), "aside" (yes), "files" (paths, one in each line), "tap" (the number of what the system has shown)
#[no_mangle] pub extern "system" fn Java_it_astraos_player_Engine_tell<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, what: JString<'a>, v: JString<'a>) {
    let (what, v) = (text(&mut e, &what), text(&mut e, &v)); with(|a| match what.as_str() { "dark" => a.s.dark(v == "yes"), "clip" => *CLIP.lock().unwrap() = v, "files" => a.s.send(wire::ToApp::Files(v.lines().map(Into::into).collect())), "aside" => { near::ASIDE.store(v == "yes", std::sync::atomic::Ordering::Relaxed); if let Some(n) = a.front() { a.s.active(n, v != "yes"); } } "quit" => a.s.said(Said::Quit), "hushed" => if let Some(f) = a.s.front() { f.ui.unfocus(); f.dirty = true; }, "act" => if let Ok(n) = v.parse() { a.s.send(wire::ToApp::Command { act: n }); }, "news" => a.s.send(wire::ToApp::News(v)), _ => {} });
}
/// An answer: [number, good, what]; or what has happened to a player: [number, {…}]. From any thread.
#[no_mangle] pub extern "system" fn Java_it_astraos_player_Engine_answer<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, v: JString<'a>) { let v: serde_json::Value = serde_json::from_str(&text(&mut e, &v)).unwrap_or_default(); let id = v[0].as_u64().unwrap_or(0) as u32; if v.as_array().is_some_and(|a| a.len() == 2) { lyra::bridge::event(id, &v[1]); } else { lyra::bridge::answer(id, if v[1] == true { Ok(v[2].clone()) } else { Err(v[2].as_str().unwrap_or("").into()) }); } }
/// A film under this name: the texture that Android draws into. Without a size it ends.
#[no_mangle] pub extern "system" fn Java_it_astraos_player_Engine_film<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, name: JString<'a>, on: jboolean) -> jint { let n = text(&mut e, &name); with(|a| { if on == 0 { a.films.drop(&n); 0 } else { a.films.make(&n) as jint } }).unwrap_or(0) }
#[no_mangle] pub extern "system" fn Java_it_astraos_player_Engine_shown<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, name: JString<'a>, w: jint, h: jint, m: jni::objects::JFloatArray<'a>) -> jni::sys::jboolean { let n = text(&mut e, &name); let mut v = [0f32; 16]; if e.get_float_array_region(&m, 0, &mut v).is_err() { return 0; } let mut ok = false; with(|a| { ok = a.films.new(&n, w, h, &v); a.again |= ok; }); ok as _ }
/// What a code says that is somewhere in a grey picture.
#[no_mangle] pub extern "system" fn Java_it_astraos_player_Engine_code<'a>(e: JNIEnv<'a>, _: JClass<'a>, grey: jni::objects::JByteArray<'a>, w: jint, h: jint) -> jstring {
    let s = e.convert_byte_array(&grey).ok().map(|v| codes::read(&v, w.max(0) as usize, h.max(0) as usize)).unwrap_or_default(); e.new_string(s).map_or(std::ptr::null_mut(), |s| s.into_raw())
}
/// What the bars in a grey picture say: which code, a blank, what it says.
#[no_mangle] pub extern "system" fn Java_it_astraos_player_Engine_bars<'a>(e: JNIEnv<'a>, _: JClass<'a>, grey: jni::objects::JByteArray<'a>, w: jint, h: jint) -> jstring {
    let s = e.convert_byte_array(&grey).ok().and_then(|v| codes::bars::read(&v, w.max(0) as usize, h.max(0) as usize)).map(|(k, s)| format!("{k} {s}")).unwrap_or_default(); e.new_string(s).map_or(std::ptr::null_mut(), |s| s.into_raw())
}
/// A word in the language of the person.
#[no_mangle] pub extern "system" fn Java_it_astraos_player_Engine_word<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, s: JString<'a>) -> jstring { let s = tongue::t(&text(&mut e, &s)).to_string(); e.new_string(s).map_or(std::ptr::null_mut(), |s| s.into_raw()) }
#[no_mangle] pub extern "system" fn Java_it_astraos_player_Engine_bell<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, name: JString<'a>, to: JString<'a>) { let (n, to) = (text(&mut e, &name), text(&mut e, &to)); let _ = std::fs::write(to, sound::wav(&n)); }

/// A step of time. 1: more is to come, 2: words are written, 4: the app has ended; and above that, in thousandths of a second, when it wants to be asked again.
#[no_mangle] pub extern "system" fn Java_it_astraos_player_Engine_frame<'a>(_: JNIEnv<'a>, _: JClass<'a>, dt: jfloat) -> jint { with(|a| a.step(dt)).unwrap_or(0) }
#[no_mangle] pub extern "system" fn Java_it_astraos_player_Engine_next<'a>(e: JNIEnv<'a>, _: JClass<'a>) -> jstring { let v = std::mem::take(&mut *near::OUT.lock().unwrap()); if v.is_empty() { return std::ptr::null_mut(); } serde_json::to_string(&v).ok().and_then(|s| e.new_string(s).ok()).map_or(std::ptr::null_mut(), |s| s.into_raw()) }
/// Why it could not begin, or stopped; empty if it only came to its end.
#[no_mangle] pub extern "system" fn Java_it_astraos_player_Engine_fault<'a>(e: JNIEnv<'a>, _: JClass<'a>) -> jstring { let s = with(|a| a.over.clone().flatten()).flatten().unwrap_or_default(); e.new_string(s).map_or(std::ptr::null_mut(), |s| s.into_raw()) }
