//! SysBoard inside Android: one thread of the shell (Kotlin, `mobile/android`) owns the card and calls in here; the windows are
//! its surfaces: the large one over everything, and the two strips that stay while an app is in front.
use crate::card::{eglGetError, eglGetProcAddress, eglMakeCurrent, log, ANativeWindow_fromSurface, ANativeWindow_getHeight, ANativeWindow_release, Card, P};
use crate::{host::Host, phone::STRIP, real::Shared, Button, Phone, Touch};
use gfx::{rect, Image, Rec, Renderer};
use jni::objects::{JByteArray, JClass, JIntArray, JObject, JString, JValue};
use jni::sys::{jboolean, jfloat, jint, jstring};
use jni::JNIEnv;
use std::cell::RefCell;
use std::ffi::CStr;

type Make = unsafe extern "C" fn(P, P, u32, P, *const i32) -> P; type Drop = unsafe extern "C" fn(P, P) -> u32; type Native = unsafe extern "C" fn(P) -> P;
#[repr(C)] #[derive(Default)] struct Desc { w: u32, h: u32, layers: u32, format: u32, usage: u64, stride: u32, r0: u32, r1: u64 }
#[link(name = "android")] extern "C" { fn AHardwareBuffer_fromHardwareBuffer(e: P, b: P) -> P; fn AHardwareBuffer_describe(b: P, d: *mut Desc); }

struct All { p: Phone, host: Shared, card: Option<Card>, r: Renderer, thin: [Renderer; 2], /// how high the two strips are on the screen now
    high: [i32; 2], w: i32, h: i32, scale: f32, dirty: bool, strips: u8, popped: bool, /// the line lies still over an app
    lies: bool, /// the home screen is being arranged, and the clock is away
    edits: (bool, bool), /// the large picture is another one than before
    wide: bool, due: bool, moves: bool, place: Option<crate::me::Place>, /// the keyboard, its own surface, and what the microphone heard for it
    keys: Option<crate::keys::Keys>, board: Renderer, keyed: bool, pen: Option<ui::Pen>, ear: Option<std::sync::mpsc::Receiver<String>> }
thread_local! { static ALL: RefCell<Option<All>> = const { RefCell::new(None) }; }
fn with<R>(f: impl FnOnce(&mut All) -> R) -> Option<R> { ALL.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f))) }
fn text(e: &mut JNIEnv, s: &JString) -> String { e.get_string(s).map(|s| s.into()).unwrap_or_default() }

impl All {
    fn typing(&self) -> bool { self.card.as_ref().is_some_and(|c| !c.top[3].is_null()) }
    /// The keyboard lies over a picture of ours: what is behind its glass we can blur ourselves, and do not have to hope for the system.
    fn under_keys(&self, c: &mut Rec) { if !self.typing() || !self.p.writes() { return; } if let Some(q) = self.keys.as_ref().filter(|q| !q.flat) { let (w, h, n) = (self.p.w, self.p.h, q.high()); c.with(|c| { c.fade(q.there()); c.glass(rect(0.0, h - n, w, n), [30.0, 30.0, 0.0, 0.0], gfx::Look { blur: 30.0, sat: 1.6, gain: 1.0, tint: gfx::white(0.0) }); }); } }
    fn paint(&mut self) {
        // (everything goes straight onto its surface: nothing is kept in between, and nothing copied)
        if self.keyed && self.typing() { if let (Some(card), Some(keys)) = (&self.card, &mut self.keys) { let (w, h) = ((keys.w * self.scale).round() as i32, (keys.high() * self.scale).round() as i32); let mut c = Rec::fast(w, h, self.scale); c.fluid = true; keys.draw(&mut c); if card.paint(3, &mut self.board, &c.list, w, h) { self.keyed = false; } } }
        let Some(card) = &self.card else { return }; let k = self.scale;
        // (a key that moves is no reason to draw everything else again)
        if self.wide && !card.top[0].is_null() && !self.p.quiet() { self.wide = false; let mut c = Rec::fast(self.w, self.h, k); c.fluid = self.moves; self.p.draw(&mut c); self.under_keys(&mut c); card.paint(0, &mut self.r, &c.list, self.w, self.h); }
        let sw = if self.p.turned.is_some() { self.h } else { self.w }; for t in 0..2 { if self.strips & (1 << t) == 0 || card.top[t + 1].is_null() { continue; } let h = if self.high[t] > 0 { self.high[t] } else { (STRIP[t] * k).round() as i32 }; let mut c = Rec::fast(sw, h, k); self.p.strip(&mut c, t == 0); if card.paint(t + 1, &mut self.thin[t], &c.list, sw, h) { self.strips &= !(1 << t); } }
    }
}

#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_begin<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, dir: JString<'a>, lang: JString<'a>, w: jint, h: jint, scale: jfloat, layout: JString<'a>) -> jstring {
    let (dir, lang, layout) = (text(&mut e, &dir), text(&mut e, &lang), text(&mut e, &layout)); std::panic::set_hook(Box::new(|i| log(&format!("{i}")))); std::env::set_var("ASTRA_ASSETS", dir); tongue::set(&lang); let host = Shared::new(); let mut p = Phone::new(w as f32 / scale, h as f32 / scale, scale, Box::new(host.clone())); if !layout.is_empty() { p.home.load(&layout); p.home.settle(); }
    let card = match Card::new() { Ok(c) => Some(c), Err(x) => { log(&x); None } }; let name = card.as_ref().map_or(String::new(), |c| c.name.clone()); log(&format!("begins: {w}x{h} at {scale}, {name}")); ALL.with(|a| *a.borrow_mut() = Some(All { p, host, card, r: Renderer::fast(), thin: [Renderer::fast(), Renderer::fast()], high: [0; 2], w, h, scale, dirty: true, strips: 3, popped: false, lies: false, edits: (false, false), wide: true, due: false, moves: false, place: None, keys: None, board: Renderer::fast(), keyed: true, pen: None, ear: None })); e.new_string(name).map_or(std::ptr::null_mut(), |s| s.into_raw())
}
/// 0: the large window, 1: the status bar, 2: the line below. Without a surface: it is gone.
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_surface<'a>(e: JNIEnv<'a>, _: JClass<'a>, i: jint, s: JObject<'a>) { with(|a| { if let Some(c) = &mut a.card { let w = if s.is_null() { std::ptr::null_mut() } else { unsafe { ANativeWindow_fromSurface(e.get_native_interface() as P, s.as_raw() as P) } }; c.surface(i.clamp(0, 3) as usize, w); match i { 1 | 2 => a.thin[i as usize - 1].forget(), 3 => a.board.forget(), _ => a.r.forget() } if !w.is_null() { unsafe { if i > 0 && i < 3 { a.high[i.min(2) as usize - 1] = ANativeWindow_getHeight(w); } ANativeWindow_release(w); } } } if i == 3 { a.keyed = true; } else { a.dirty = true; a.strips = 3; } }); }
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_tell<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, what: JString<'a>, v: JString<'a>) {
    let (what, v) = (text(&mut e, &what), text(&mut e, &v)); with(|a| { let v: serde_json::Value = serde_json::from_str(&v).unwrap_or_default(); a.dirty = true; a.strips = 3; match what.as_str() { "answer" => a.p.answer(v == true), "shot" => a.p.shot.taken(), "bye" => a.p.bye(v == true), "loud" => a.p.volume_shown(v[0].as_u64().map(|n| (n as u32, v[1].as_f64().unwrap_or(0.0) as f32))), "known" => a.p.known(), "flat" => a.p.flat = v == true, "turned" => a.p.turned = (v == true).then(|| a.h as f32 / a.scale), "bared" => a.p.bared = v == true, "pack" => a.p.pack(), "unpack" => a.p.show(crate::phone::Over::Pack, false), "unlock" => if a.p.locked { let f = a.p.opened_by_face(); a.p.greeted(f); }, "lock" => a.p.lock(), "sleep" => a.p.slept(v == true), "ambient" => a.p.ambient = v == true, "came" => a.p.came(v.as_str().unwrap_or("")), "over" => match v[1].as_str() { Some(n) => a.p.stranger(v[0].as_str().unwrap_or(""), n), None => a.p.visited(v[0].as_str().unwrap_or("")) }, "unhelped" => a.p.unhelped(), "quick" => { let l: Vec<(String, String, String)> = serde_json::from_value(v[1].clone()).unwrap_or_default(); a.p.offers(v[0].as_str().unwrap_or(""), &l) } "hushed" => a.p.hushed(), "home" => a.p.home_now(), "hold" => a.p.hold(v == "power"), "launch" => a.p.launch(v.as_str().unwrap_or("")), "page" => a.p.page(v.as_str().unwrap_or("settings")), "show" => if let Some(o) = v.as_str().and_then(|s| Some(match s { "search" => crate::phone::Over::Search, "notes" => crate::phone::Over::Notes, "control" => crate::phone::Over::Control, "drawer" => crate::phone::Over::Drawer, _ => return None })) { a.p.show(o, true); }, "lang" => { tongue::set(v.as_str().unwrap_or("en")); if let Some(s) = &mut a.p.setup { s.stale = true; } }
        // whose phone it is, and where that is kept
        "place" => if let Some(p) = crate::me::Place::read(&v) { if a.place.is_none() { p.begin(); } { let s = a.host.real().sys_mut(); if let Some(m) = p.me() { s.who = m.name; s.mail = m.mail; } s.active = p.active(); } a.p.at_home = Some(p.clone()); if let Some(s) = &mut a.p.setup { s.door.at = Some(p.clone()); } a.place = Some(p); }
        "leave" => { if let Some(p) = a.place.clone() { std::thread::spawn(move || { let _ = p.leave(); }); } let s = a.host.real().sys_mut(); s.who.clear(); s.mail.clear(); s.pic.clear(); }
        "heard" => a.p.heard(v.as_str().unwrap_or("")), "looked" => a.p.looked(v.as_str().unwrap_or("").to_string()), "says" => a.p.says(v[0].as_str().unwrap_or(""), v[1].as_str().unwrap_or("")), "mic" => a.p.does(crate::acts::Msg::Go("miria".into(), "hear".into())),
        // the Market: what the server said, what is installed, how far something is; or a page of it that somebody opened
        "shop" => { a.p.shop.tell(v[0].as_str().unwrap_or(""), &v[1]); a.p.renew(); } "market" => a.p.market(v.as_str().unwrap_or("home")),
        "guest" => a.p.guest(v[0].as_str().unwrap_or(""), v[1].as_str().unwrap_or("")),
        "first" => a.p.begin(&tongue::which(), a.place.clone()),
        _ => { let was = a.host.sys().online; if a.host.real().tell(&what, v).is_none() { log(&format!("not understood: {what}")); } if !was && a.host.sys().online && a.p.setup.is_none() { if let Some(p) = &a.place { p.catch_up(); } } } } });
}
/// A picture under a name: "wall", "face:APP", or an icon. The dots as Android has them (ARGB, not multiplied).
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_picture<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, name: JString<'a>, px: JIntArray<'a>, w: jint, h: jint) {
    let name = text(&mut e, &name); let n = e.get_array_length(&px).unwrap_or(0); if w < 1 || h < 1 || n != w * h { return; } let mut v = vec![0i32; n as usize]; if e.get_int_array_region(&px, 0, &mut v).is_err() { return; }
    let v = v.into_iter().map(|p| { let p = p as u32; let a = p >> 24; if a == 255 { return p; } let m = |s: u32| ((p >> s & 255) * a + 127) / 255; a << 24 | m(16) << 16 | m(8) << 8 | m(0) }).collect(); let i = Image::from(w, h, v); with(|a| { if name == "wall" { a.p.paper(Some(i)); } else if let Some(id) = name.strip_prefix("face:") { a.p.face_of(id, i); } else { gfx::assets::put(&name, i); if name.starts_with("shop") { a.p.shop.drawn(&name); a.p.renew(); } } a.dirty = true; });
}
/// Memory of the card as a picture, without a copy.
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_buffer<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, name: JString<'a>, b: JObject<'a>) {
    let name = text(&mut e, &name); with(|a| unsafe { let Some(c) = &a.card else { return }; let h = AHardwareBuffer_fromHardwareBuffer(e.get_native_interface() as P, b.as_raw() as P); if h.is_null() { return; } let mut d = Desc::default(); AHardwareBuffer_describe(h, &mut d); let f = |n: &CStr| eglGetProcAddress(n.as_ptr()); let (n, m, x) = (f(c"eglGetNativeClientBufferANDROID"), f(c"eglCreateImageKHR"), f(c"eglDestroyImageKHR")); if n.is_null() || m.is_null() || x.is_null() { return; }
        let (n, m, x): (Native, Make, Drop) = (std::mem::transmute(n), std::mem::transmute(m), std::mem::transmute(x)); eglMakeCurrent(c.dpy, c.none, c.none, c.ctx); let i = m(c.dpy, std::ptr::null_mut(), 0x3140, n(h), [0x30D2, 1, 0x3038].as_ptr()); if i.is_null() { log(&format!("no picture of {name}: {:#x}", eglGetError())); return; }
        if let Some(p) = gfx::gl::outside(i, d.w as i32, d.h as i32, true) { if let Some(id) = name.strip_prefix("face:") { a.p.face_of(id, p); } a.dirty = true; } x(c.dpy, i); });
}
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_touch<'a>(_: JNIEnv<'a>, _: JClass<'a>, k: jint, x: jfloat, y: jfloat) { with(|a| { let s = a.scale; a.p.touch([Touch::Down, Touch::Move, Touch::Up, Touch::Cancel][k.clamp(0, 3) as usize], x / s, y / s); a.dirty = true; }); }
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_button<'a>(_: JNIEnv<'a>, _: JClass<'a>, b: jint, down: jboolean) { with(|a| { a.p.button([Button::Power, Button::Up, Button::Down][b.clamp(0, 2) as usize], down != 0); a.dirty = true; }); }
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_key<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, name: JString<'a>, words: JString<'a>) { let (name, words) = (text(&mut e, &name), text(&mut e, &words)); with(|a| { if words.is_empty() { a.p.key(&ui::Key::plain(&name)); } else { for c in words.chars() { a.p.key(&ui::Key { name: c.to_string(), text: c.to_string(), ..Default::default() }); } } a.dirty = true; }); }
/// One step of time, and a picture if something is different. 1: more is to come, 2: the large window is not needed, 4: words are written, 8: it takes the finger only in some places (`spots`).
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_frame<'a>(_: JNIEnv<'a>, _: JClass<'a>, dt: jfloat, rest: jfloat) -> jint { with(|a| { /* (while it rested nothing moved, but the text cursor has a clock of its own) */ ui::pass(rest.max(0.0) + (dt - 0.05).max(0.0)); let m = a.p.tick(dt.clamp(0.0, 0.05)); if a.p.pop.on() || a.popped { a.strips |= 1; } a.popped = a.p.pop.on(); { let l = a.p.lies(); if l != a.lies { a.lies = l; a.strips |= 2; } } { let l = (a.p.edits(), a.p.hangs()); if l != a.edits { a.edits = l; a.strips |= 1; } } let dark = a.host.sys().dark; let typing = a.typing(); if let Some(r) = &a.ear { if let (Ok(s), Some(k)) = (r.try_recv(), &mut a.keys) { k.heard(&s); a.ear = None; } } let mut keys = a.ear.is_some(); if let Some(k) = &mut a.keys { if typing { if k.dark != dark || k.flat != a.p.flat { k.dark = dark; k.flat = a.p.flat; k.dirty = true; } let d = k.tick(dt.clamp(0.0, 0.05)); a.keyed |= d; keys |= d; a.wide |= k.rising(); } } a.wide |= m || a.moves || a.dirty; a.due = m || a.moves || a.dirty || a.strips != 0 || a.keyed; a.dirty = false; a.moves = m; let pen = a.p.pen(); if pen != a.pen { if let Some(p) = &pen { a.host.real().out.borrow_mut().push(["pen".into(), p.json()]); } a.pen = pen; } (m || keys) as jint | (a.p.quiet() as jint) << 1 | (a.p.writes() as jint) << 2 | (!a.p.spots().is_empty() as jint) << 3 | ((a.p.brow() * a.scale).round() as jint) << 8 }).unwrap_or(0) }
/// In how many thousandths of a second it wants to be asked again although nothing moves (the text cursor); 0: not at all.
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_soon<'a>(_: JNIEnv<'a>, _: JClass<'a>) -> jint { let s = ui::soon(); if s < 3000.0 { (s * 1000.0).ceil() as jint } else { 0 } }
/// What keeps it from resting (for the log).
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_why<'a>(e: JNIEnv<'a>, _: JClass<'a>) -> jstring { let s = with(|a| { let mut s = a.p.why(); if a.ear.is_some() || a.keys.as_mut().is_some_and(|k| k.tick(0.0)) { s += " keys"; } s }).unwrap_or_default(); e.new_string(s).map_or(std::ptr::null_mut(), |s| s.into_raw()) }
/// While it rests: a panel that was not seen yet is drawn where nobody sees it. true: there are more of them.
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_ahead<'a>(_: JNIEnv<'a>, _: JClass<'a>) -> jboolean { with(|a| { if a.due || a.moves || !a.p.cold() { return false; } let Some(card) = &a.card else { return false }; card.alone(); let Some(i) = gfx::gl::hollow(a.w, a.h, true) else { return false }; let mut c = Rec::fast(a.w, a.h, a.scale); c.fluid = true; let t = std::time::Instant::now(); let did = a.p.ahead(&mut c); if did { Renderer::fast().draw(&c.list, &i, &[], true); gfx::gl::done(true); log(&format!("ahead: {:.0} ms", t.elapsed().as_secs_f32() * 1000.0)); } did && a.p.cold() }).unwrap_or(false) as jboolean }
/// Draws what `frame` has moved.
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_paint<'a>(_: JNIEnv<'a>, _: JClass<'a>) { with(|a| if std::mem::take(&mut a.due) { a.paint(); }); }
/// The glass that lies over an app now, eleven numbers for each: the surface, and what the system needs to blur behind it (SurfaceControl, setBlurRegions).
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_glass<'a>(e: JNIEnv<'a>, _: JClass<'a>) -> jni::sys::jfloatArray { let v = with(|a| { let k = a.scale; let board = a.keys.as_ref().filter(|q| a.typing() && !q.flat).map(|q| { let (w, h, r) = (q.w * k, q.high() * k, 30.0 * k); [3.0, 38.0 * k, 1.0, 0.0, 0.0, w, h, r, r, 0.0, 0.0] }); let mut v = a.p.panes().iter().flat_map(|(n, r, rad, on)| [*n as f32, 30.0 * k * on, *on, r.x * k, r.y * k, r.right() * k, r.bottom() * k, rad * k, rad * k, rad * k, rad * k]).collect::<Vec<f32>>(); v.extend(board.into_iter().flatten()); v }).unwrap_or_default(); if v.is_empty() { return std::ptr::null_mut(); } let Ok(o) = e.new_float_array(v.len() as i32) else { return std::ptr::null_mut() }; let _ = e.set_float_array_region(&o, 0, &v); o.into_raw() }
/// Where it does: left, top, right, bottom of each, in dots.
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_spots<'a>(e: JNIEnv<'a>, _: JClass<'a>) -> jni::sys::jintArray { let v = with(|a| { let k = a.scale; a.p.spots().iter().flat_map(|r| [r.x * k, r.y * k, r.right() * k, r.bottom() * k]).map(|x| x.round() as i32).collect::<Vec<_>>() }).unwrap_or_default(); let Ok(o) = e.new_int_array(v.len() as i32) else { return std::ptr::null_mut() }; let _ = e.set_int_array_region(&o, 0, &v); o.into_raw() }
/// What is to be done by the system: one pair after the other, null when there is none.
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_next<'a>(e: JNIEnv<'a>, _: JClass<'a>) -> jstring { let s = with(|a| { let mut v = std::mem::take(&mut *a.host.real().out.borrow_mut()); if let Some(k) = &mut a.keys { v.extend(std::mem::take(&mut k.out).into_iter().map(|o| ["keys".to_string(), o.to_string()])); } if v.is_empty() { None } else { serde_json::to_string(&v).ok() } }).flatten(); s.and_then(|s| e.new_string(s).ok()).map_or(std::ptr::null_mut(), |s| s.into_raw()) }

// ---- the keyboard (Keys.kt)
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_keys<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, what: JString<'a>, v: JString<'a>) {
    use crate::keys::*; let (what, v) = (text(&mut e, &what), text(&mut e, &v)); let v: serde_json::Value = serde_json::from_str(&v).unwrap_or_default(); let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    with(|a| { if what == "start" { let mut k = Keys::new(a.w.min(a.h) as f32 / a.scale, a.scale); if let Ok(c) = serde_json::from_value::<Conf>(v["conf"].clone()) { if !c.langs.is_empty() { k.set(c); } else { let l = k.conf.langs.clone(); k.set(Conf { langs: l, ..c }); } } k.aside(); a.keys = Some(k); return; }
        if what == "said" { let m = a.host.sys().mind.clone(); let w = v.as_str().unwrap_or("").to_string(); let Some(k) = &mut a.keys else { return }; if w.is_empty() { k.heard(""); return; } k.ear = Ear::Thinks; let l = k.lang().to_string(); let (tx, rx) = std::sync::mpsc::channel(); a.ear = Some(rx); std::thread::spawn(move || { let _ = tx.send(crate::miria::ear(&m, &w, &l).unwrap_or_default()); }); return; }
        let scale = a.scale; let Some(k) = &mut a.keys else { return }; match what.as_str() {
            "begin" => { if let Some(w) = v["w"].as_f64().filter(|w| *w > 0.0) { k.size(w as f32 / scale, scale); } let kind = match v["kind"].as_str().unwrap_or("") { "mail" => Kind::Mail, "web" => Kind::Web, "secret" => Kind::Secret, "number" => Kind::Number, "phone" => Kind::Phone, _ => Kind::Text }; let on = |x: &str| v[x] == true; k.begin(Field { kind, enter: s("enter"), caps: v["caps"].as_u64().unwrap_or(0) as u8, lines: on("lines"), guess: on("guess"), learn: on("learn") }, v["before"].as_str().unwrap_or("")); }
            "text" => k.text(v.as_str().unwrap_or(""), false), "end" => k.end(), "offers" => k.offers = serde_json::from_value(v.clone()).unwrap_or_default(), "keep" => k.keep(v.as_str().unwrap_or("")), "copy" => k.copy(v.as_str().unwrap_or("")), "conf" => if let Ok(c) = serde_json::from_value::<Conf>(v.clone()) { k.set(c); }, "forget" => k.forget(),
            "loud" => k.ear = Ear::Hears(v.as_f64().unwrap_or(0.0) as f32), _ => {} } k.dirty = true; });
}
/// A finger on the keyboard: which one, and where in dots of its window. 0: down, 1: moved, 2: up, 3: taken away.
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_keysTouch<'a>(_: JNIEnv<'a>, _: JClass<'a>, k: jint, id: jint, x: jfloat, y: jfloat) { with(|a| { let s = a.scale; if let Some(q) = &mut a.keys { let (x, y) = (x / s, y / s); match k { 0 => q.down(id, x, y), 1 => q.moved(id, x, y), 2 => q.up(id, x, y), _ => q.cancel() } } }); }
/// How high the keyboard is, in dots, on a screen of this width.
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_keysHigh<'a>(_: JNIEnv<'a>, _: JClass<'a>, w: jint) -> jint { with(|a| { let s = a.scale; a.keys.as_mut().map(|k| { k.size(w as f32 / s, s); (k.high() * s).round() as jint }) }).flatten().unwrap_or(0) }

/// The app "Translate" (MindDoor in Mind.kt), on whatever thread it comes: "do" with the words and where the mind is, "look", "stop".
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_turn<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, what: JString<'a>, v: JString<'a>) -> jstring {
    let (what, v) = (text(&mut e, &what), text(&mut e, &v)); let v: serde_json::Value = serde_json::from_str(&v).unwrap_or_default(); let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let r = match what.as_str() { "do" => match serde_json::from_value::<crate::host::Mind>(v["mind"].clone()) { Ok(m) => serde_json::json!({ "n": crate::miria::turn(m, s("text"), &s("from"), &s("to")) }), Err(x) => serde_json::json!({ "wrong": x.to_string() }) }, "look" => { let (t, end) = crate::miria::turned(v["n"].as_u64().unwrap_or(0) as u32); serde_json::json!({ "text": t, "done": end.is_some(), "wrong": match end { Some(Err(x)) => tongue::t(&x), _ => String::new() } }) } _ => { crate::miria::no_turn(); serde_json::json!({}) } }; back(&e, r.to_string())
}

// ---- new versions of the system (Update.kt): none of these touches what is drawn, and they are called on a thread of their own
fn back<'a>(e: &JNIEnv<'a>, s: String) -> jstring { e.new_string(s).map_or(std::ptr::null_mut(), |s| s.into_raw()) }
/// The list, if it is ours and newer than what runs: a signed list of an older version is not a way back.
fn list(e: &mut JNIEnv, l: &JByteArray, sig: &JString, here: &JString) -> Result<(rom::News, bool), String> { let l = e.convert_byte_array(l).map_err(|e| e.to_string())?; let (sig, here) = (text(e, sig), text(e, here)); let n = rom::news(&l, &sig, rom::KEY)?; let new = rom::newer(&n.version, &here); Ok((n, new)) }
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Rom_news<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, l: JByteArray<'a>, sig: JString<'a>, here: JString<'a>) -> jstring {
    let j = match list(&mut e, &l, &sig, &here) { Ok((n, new)) => serde_json::json!({ "new": new, "places": rom::places(&n), "version": n.version, "notes": n.notes, "size": n.size, "image": n.image, "released": n.released }), Err(x) => serde_json::json!({ "fault": x }) }; back(&e, j.to_string())
}
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Rom_lay<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, bundle: JString<'a>, l: JByteArray<'a>, sig: JString<'a>, here: JString<'a>, at: JString<'a>, far: JObject<'a>) -> jstring {
    let (bundle, at) = (text(&mut e, &bundle), text(&mut e, &at)); let r = match list(&mut e, &l, &sig, &here) { Err(x) => Err(x), Ok((_, false)) => Err("this version is not newer".into()), Ok((n, true)) => rom::Rooms::new(at).lay(bundle.as_ref(), &n, &mut |f| e.call_method(&far, "far", "(F)Z", &[JValue::Float(f)]).and_then(|v| v.z()).unwrap_or(false)) }; back(&e, r.err().unwrap_or_default())
}
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Rom_waits<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, at: JString<'a>) -> jstring { let at = text(&mut e, &at); back(&e, rom::Rooms::new(at).waits().unwrap_or_default()) }
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Rom_up<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, at: JString<'a>, here: JString<'a>) { let (at, here) = (text(&mut e, &at), text(&mut e, &here)); rom::Rooms::new(at).up(&here); }
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Rom_old<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, at: JString<'a>) -> jstring { let at = text(&mut e, &at); back(&e, rom::Rooms::new(at).old().unwrap_or_default()) }
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Rom_back<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, at: JString<'a>) -> jstring { let at = text(&mut e, &at); back(&e, rom::Rooms::new(at).back().err().unwrap_or_default()) }
/// A drawing (SVG: what most icons in the Market are), which Android has no reader for: how wide, how high, and its dots.
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Rom_drawing<'a>(e: JNIEnv<'a>, _: JClass<'a>, b: JByteArray<'a>) -> jni::sys::jintArray {
    let none = std::ptr::null_mut(); let Ok(b) = e.convert_byte_array(&b) else { return none }; let Ok(Some(i)) = std::panic::catch_unwind(|| Image::decode(&b)) else { return none };
    let mut v = vec![i.w, i.h]; v.extend(plain(i.px())); let Ok(o) = e.new_int_array(v.len() as i32) else { return none }; if e.set_int_array_region(&o, 0, &v).is_err() { return none; } o.into_raw()
}
/// As Android wants them: the colour for itself, and not darkened by what shines through.
fn plain(px: &[u32]) -> impl Iterator<Item = i32> + '_ { px.iter().map(|&p| { let a = p >> 24; if a == 0 || a == 255 { return p as i32; } let m = |s: u32| (((p >> s & 255) * 255 + a / 2) / a).min(255); (a << 24 | m(16) << 16 | m(8) << 8 | m(0)) as i32 }) }
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Rom_art<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, s: JString<'a>, dark: jboolean, w: jint, h: jint) -> jni::sys::jintArray {
    let s = text(&mut e, &s); let none = std::ptr::null_mut(); let Some(i) = gfx::art::Art::read(&s, dark != 0).map(|a| a.paint(w, h)) else { return none }; let v: Vec<i32> = i.px().iter().map(|p| *p as i32).collect(); let Ok(o) = e.new_int_array(v.len() as i32) else { return none }; if e.set_int_array_region(&o, 0, &v).is_err() { return none; } o.into_raw()
}
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Rom_word<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, s: JString<'a>) -> jstring { let s = text(&mut e, &s); back(&e, tongue::t(&s)) }

#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Rom_asks<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, dir: JString<'a>, how: JString<'a>, path: JString<'a>, with: JString<'a>) -> jstring {
    let (dir, how, path, with) = (text(&mut e, &dir), text(&mut e, &how), text(&mut e, &path), text(&mut e, &with)); let r = std::fs::read(std::path::Path::new(&dir).join("astraid.json")).ok().and_then(|b| serde_json::from_slice::<link::site::Me>(&b).ok()).ok_or("Nobody is signed in".to_string()).and_then(|m| m.call(&how, &path, serde_json::from_str(&with).ok().as_ref()));
    back(&e, match r { Ok(v) if v.is_object() => v, Ok(_) => serde_json::json!({}), Err(x) => serde_json::json!({ "wrong": x }) }.to_string())
}

// ---- apps of astraOS (Packs.kt)
/// What an .apkg says of itself, if nobody has changed it, and what Android takes of it, laid down at `to`.
fn unpack(path: &std::path::Path, to: &std::path::Path) -> serde_json::Value {
    let Ok(p) = apkg::Apkg::open(path) else { return serde_json::json!({ "wrong": "This app is damaged." }) }; let m = &p.manifest; let l = tongue::which(); let name = m.names.get(&l).or(m.names.get(l.split('-').next().unwrap_or(""))).unwrap_or(&m.name);
    let mut v = serde_json::json!({ "id": m.id, "name": name, "by": m.author, "version": m.version, "about": m.about }); let Some(key) = p.check() else { v["wrong"] = "This app was modified after it was signed and will not be opened.".into(); return v }; v["key"] = key.into();
    let wrong = if !m.phone() { "This app is for computers with astraOS." } else if !apkg::fits(&m.system) { "This app needs a newer astraOS. Update the system first." } else { match p.read(apkg::ANDROID).map(|b| std::fs::write(to, b)) { Some(Ok(())) => "", _ => "The app could not be installed." } }; v["wrong"] = wrong.into(); v
}
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Rom_pack<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, path: JString<'a>, to: JString<'a>) -> jstring { let (path, to) = (text(&mut e, &path), text(&mut e, &to)); back(&e, unpack(path.as_ref(), to.as_ref()).to_string()) }
