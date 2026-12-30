//! SysBoard inside Android: one thread of the shell (Kotlin, `mobile/android`) owns the card and calls in here; the windows are
//! its surfaces: the large one over everything, and the two strips that stay while an app is in front.
use crate::{host::Host, phone::STRIP, real::Shared, Button, Phone, Touch};
use gfx::{Image, Rec, Renderer};
use jni::objects::{JByteArray, JClass, JIntArray, JObject, JString, JValue};
use jni::sys::{jboolean, jfloat, jint, jstring};
use jni::JNIEnv;
use std::cell::RefCell;
use std::ffi::{c_char, c_void, CStr};
use std::sync::Arc;

type P = *mut c_void;
#[link(name = "EGL")] extern "C" { fn eglGetDisplay(d: P) -> P; fn eglInitialize(d: P, a: *mut i32, b: *mut i32) -> u32; fn eglChooseConfig(d: P, a: *const i32, c: *mut P, n: i32, m: *mut i32) -> u32; fn eglCreateContext(d: P, c: P, s: P, a: *const i32) -> P; fn eglCreateWindowSurface(d: P, c: P, w: P, a: *const i32) -> P; fn eglCreatePbufferSurface(d: P, c: P, a: *const i32) -> P; fn eglDestroySurface(d: P, s: P) -> u32; fn eglMakeCurrent(d: P, a: P, b: P, c: P) -> u32; fn eglSwapBuffers(d: P, s: P) -> u32; fn eglGetProcAddress(n: *const c_char) -> P; fn eglGetError() -> i32; }
type Make = unsafe extern "C" fn(P, P, u32, P, *const i32) -> P; type Drop = unsafe extern "C" fn(P, P) -> u32; type Native = unsafe extern "C" fn(P) -> P;
#[repr(C)] #[derive(Default)] struct Desc { w: u32, h: u32, layers: u32, format: u32, usage: u64, stride: u32, r0: u32, r1: u64 }
#[link(name = "android")] extern "C" { fn ANativeWindow_fromSurface(e: P, s: P) -> P; fn ANativeWindow_release(w: P); fn AHardwareBuffer_fromHardwareBuffer(e: P, b: P) -> P; fn AHardwareBuffer_describe(b: P, d: *mut Desc); }
#[link(name = "log")] extern "C" { fn __android_log_write(p: i32, t: *const c_char, s: *const c_char) -> i32; }
pub fn log(s: &str) { if let Ok(s) = std::ffi::CString::new(s) { unsafe { __android_log_write(4, c"SysBoard".as_ptr(), s.as_ptr()); } } }

struct Card { dpy: P, conf: P, ctx: P, none: P, top: [P; 3], name: String }
struct All { p: Phone, host: Shared, card: Option<Card>, r: Renderer, thin: [Renderer; 2], img: Option<Arc<Image>>, small: [Option<Arc<Image>>; 2], w: i32, h: i32, scale: f32, dirty: bool, strips: u8, moves: bool, place: Option<crate::me::Place> }
thread_local! { static ALL: RefCell<Option<All>> = const { RefCell::new(None) }; }
fn with<R>(f: impl FnOnce(&mut All) -> R) -> Option<R> { ALL.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f))) }
fn text(e: &mut JNIEnv, s: &JString) -> String { e.get_string(s).map(|s| s.into()).unwrap_or_default() }

impl Card {
    fn new() -> Result<Card, String> { unsafe {
        let no = std::ptr::null_mut(); let dpy = eglGetDisplay(no); let (mut a, mut b) = (0, 0); if eglInitialize(dpy, &mut a, &mut b) == 0 { return Err("EGL does not start".into()); }
        let at = [0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, 0x3040, 0x40, 0x3033, 5, 0x3038]; let (mut conf, mut n) = (no, 0); if eglChooseConfig(dpy, at.as_ptr(), &mut conf, 1, &mut n) == 0 || n == 0 { return Err("no pixels of 32 bits".into()); }
        let mut ctx = no; for l in [&[0x3098, 3, 0x3100, 0x3101, 0x3038][..], &[0x3098, 3, 0x3038]] { ctx = eglCreateContext(dpy, conf, no, l.as_ptr()); if !ctx.is_null() { break; } } if ctx.is_null() { return Err(format!("no context ({:#x})", eglGetError())); }
        let none = eglCreatePbufferSurface(dpy, conf, [0x3057, 1, 0x3056, 1, 0x3038].as_ptr()); if eglMakeCurrent(dpy, none, none, ctx) == 0 { return Err("the context cannot be used".into()); } let name = gfx::gl::start(&|n: &CStr| eglGetProcAddress(n.as_ptr()) as _, true)?; Ok(Card { dpy, conf, ctx, none, top: [no; 3], name })
    } }
    fn surface(&mut self, i: usize, win: P) { unsafe { if !self.top[i].is_null() { eglMakeCurrent(self.dpy, self.none, self.none, self.ctx); eglDestroySurface(self.dpy, self.top[i]); self.top[i] = std::ptr::null_mut(); } if !win.is_null() { self.top[i] = eglCreateWindowSurface(self.dpy, self.conf, win, [0x3038].as_ptr()); log(&format!("surface {i}: {:#x}", eglGetError())); } } }
    fn show(&self, i: usize, img: &Image) -> bool { let s = self.top[i]; if s.is_null() { return false; } unsafe { eglMakeCurrent(self.dpy, s, s, self.ctx); let y = gfx::gl::present(img, 0, img.w, img.h); let z = eglSwapBuffers(self.dpy, s) != 0; if !(y && z) { static SAID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); if SAID.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 5 { log(&format!("not shown on {i}: drawn {y}, handed over {z}, {:#x}, card {:?}", eglGetError(), gfx::gl::fault())); } } y && z } }
}
impl All {
    fn paint(&mut self) {
        let Some(card) = &self.card else { return }; let k = self.scale; let big = !card.top[0].is_null() && !self.p.quiet(); unsafe { eglMakeCurrent(card.dpy, card.none, card.none, card.ctx); }
        if big && self.img.is_none() { self.img = gfx::gl::hollow(self.w, self.h, false); self.r.forget(); } if big { if let Some(i) = &self.img { let mut c = Rec::fast(self.w, self.h, k); c.fluid = self.moves; self.p.draw(&mut c); self.r.draw(&c.list, i, &[], true); card.show(0, i); } }
        for t in 0..2 { if self.strips & (1 << t) == 0 || card.top[t + 1].is_null() { continue; } let h = (STRIP[t] * k).round() as i32; if self.small[t].is_none() { self.small[t] = gfx::gl::hollow(self.w, h, false); self.thin[t].forget(); } if let Some(i) = &self.small[t] { let mut c = Rec::fast(self.w, h, k); self.p.strip(&mut c, t == 0); self.thin[t].draw(&c.list, i, &[], true); if card.show(t + 1, i) { self.strips &= !(1 << t); } } }
    }
}

#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_begin<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, dir: JString<'a>, lang: JString<'a>, w: jint, h: jint, scale: jfloat, layout: JString<'a>) -> jstring {
    let (dir, lang, layout) = (text(&mut e, &dir), text(&mut e, &lang), text(&mut e, &layout)); std::panic::set_hook(Box::new(|i| log(&format!("{i}")))); std::env::set_var("ASTRA_ASSETS", dir); tongue::set(&lang); let host = Shared::new(); let mut p = Phone::new(w as f32 / scale, h as f32 / scale, scale, Box::new(host.clone())); if !layout.is_empty() { p.home.load(&layout); p.home.settle(); }
    let card = match Card::new() { Ok(c) => Some(c), Err(x) => { log(&x); None } }; let name = card.as_ref().map_or(String::new(), |c| c.name.clone()); log(&format!("begins: {w}x{h} at {scale}, {name}")); ALL.with(|a| *a.borrow_mut() = Some(All { p, host, card, r: Renderer::fast(), thin: [Renderer::fast(), Renderer::fast()], img: None, small: [None, None], w, h, scale, dirty: true, strips: 3, moves: false, place: None })); e.new_string(name).map_or(std::ptr::null_mut(), |s| s.into_raw())
}
/// 0: the large window, 1: the status bar, 2: the line below. Without a surface: it is gone.
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_surface<'a>(e: JNIEnv<'a>, _: JClass<'a>, i: jint, s: JObject<'a>) { with(|a| { if let Some(c) = &mut a.card { let w = if s.is_null() { std::ptr::null_mut() } else { unsafe { ANativeWindow_fromSurface(e.get_native_interface() as P, s.as_raw() as P) } }; c.surface(i.clamp(0, 2) as usize, w); if !w.is_null() { unsafe { ANativeWindow_release(w); } } } a.dirty = true; a.strips = 3; }); }
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_tell<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, what: JString<'a>, v: JString<'a>) {
    let (what, v) = (text(&mut e, &what), text(&mut e, &v)); with(|a| { let v: serde_json::Value = serde_json::from_str(&v).unwrap_or_default(); a.dirty = true; a.strips = 3; match what.as_str() { "answer" => a.p.answer(v == true), "known" => a.p.known(), "pack" => a.p.pack(), "unlock" => if a.p.locked { a.p.unlock(); }, "lock" => a.p.lock(), "sleep" => a.p.sleep(v == true), "came" => a.p.came(v.as_str().unwrap_or("")), "home" => a.p.home_now(), "hold" => a.p.hold(v == "power"), "page" => a.p.page(v.as_str().unwrap_or("settings")), "show" => if let Some(o) = v.as_str().and_then(|s| Some(match s { "search" => crate::phone::Over::Search, "notes" => crate::phone::Over::Notes, "control" => crate::phone::Over::Control, "drawer" => crate::phone::Over::Drawer, _ => return None })) { a.p.show(o, true); }, "lang" => { tongue::set(v.as_str().unwrap_or("en")); if let Some(s) = &mut a.p.setup { s.stale = true; } }
        // whose phone it is, and where that is kept
        "place" => if let Some(p) = crate::me::Place::read(&v) { if a.place.is_none() { p.begin(); } { let s = a.host.real().sys_mut(); if let Some(m) = p.me() { s.who = m.name; s.mail = m.mail; } s.active = p.active(); } a.p.at_home = Some(p.clone()); if let Some(s) = &mut a.p.setup { s.door.at = Some(p.clone()); } a.place = Some(p); }
        "leave" => { if let Some(p) = a.place.clone() { std::thread::spawn(move || { let _ = p.leave(); }); } let s = a.host.real().sys_mut(); s.who.clear(); s.mail.clear(); }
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
    let v = v.into_iter().map(|p| { let p = p as u32; let a = p >> 24; if a == 255 { return p; } let m = |s: u32| ((p >> s & 255) * a + 127) / 255; a << 24 | m(16) << 16 | m(8) << 8 | m(0) }).collect(); let i = Image::from(w, h, v); with(|a| { if name == "wall" { a.p.wall = Some(i); } else if let Some(id) = name.strip_prefix("face:") { a.p.faces.insert(id.into(), i); } else { gfx::assets::put(&name, i); if name.starts_with("shop") { a.p.shop.drawn(&name); a.p.renew(); } } a.dirty = true; });
}
/// Memory of the card as a picture, without a copy.
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_buffer<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, name: JString<'a>, b: JObject<'a>) {
    let name = text(&mut e, &name); with(|a| unsafe { let Some(c) = &a.card else { return }; let h = AHardwareBuffer_fromHardwareBuffer(e.get_native_interface() as P, b.as_raw() as P); if h.is_null() { return; } let mut d = Desc::default(); AHardwareBuffer_describe(h, &mut d); let f = |n: &CStr| eglGetProcAddress(n.as_ptr()); let (n, m, x) = (f(c"eglGetNativeClientBufferANDROID"), f(c"eglCreateImageKHR"), f(c"eglDestroyImageKHR")); if n.is_null() || m.is_null() || x.is_null() { return; }
        let (n, m, x): (Native, Make, Drop) = (std::mem::transmute(n), std::mem::transmute(m), std::mem::transmute(x)); eglMakeCurrent(c.dpy, c.none, c.none, c.ctx); let i = m(c.dpy, std::ptr::null_mut(), 0x3140, n(h), [0x30D2, 1, 0x3038].as_ptr()); if i.is_null() { log(&format!("no picture of {name}: {:#x}", eglGetError())); return; }
        if let Some(p) = gfx::gl::outside(i, d.w as i32, d.h as i32, true) { if let Some(id) = name.strip_prefix("face:") { a.p.faces.insert(id.into(), p); } a.dirty = true; } x(c.dpy, i); });
}
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_touch<'a>(_: JNIEnv<'a>, _: JClass<'a>, k: jint, x: jfloat, y: jfloat) { with(|a| { let s = a.scale; a.p.touch([Touch::Down, Touch::Move, Touch::Up, Touch::Cancel][k.clamp(0, 3) as usize], x / s, y / s); a.dirty = true; }); }
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_button<'a>(_: JNIEnv<'a>, _: JClass<'a>, b: jint, down: jboolean) { with(|a| { a.p.button([Button::Power, Button::Up, Button::Down][b.clamp(0, 2) as usize], down != 0); a.dirty = true; }); }
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_key<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, name: JString<'a>, words: JString<'a>) { let (name, words) = (text(&mut e, &name), text(&mut e, &words)); with(|a| { if words.is_empty() { a.p.key(&ui::Key::plain(&name)); } else { for c in words.chars() { a.p.key(&ui::Key { name: c.to_string(), text: c.to_string(), ..Default::default() }); } } a.dirty = true; }); }
/// One step of time, and a picture if something is different. 1: more is to come, 2: the large window is not needed, 4: words are written.
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_frame<'a>(_: JNIEnv<'a>, _: JClass<'a>, dt: jfloat) -> jint { with(|a| { let m = a.p.tick(dt.clamp(0.0, 0.05)); if m || a.moves || a.dirty || a.strips != 0 { a.dirty = false; a.moves = m; a.paint(); } m as jint | (a.p.quiet() as jint) << 1 | (a.p.writes() as jint) << 2 }).unwrap_or(0) }
/// What is to be done by the system: one pair after the other, null when there is none.
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Engine_next<'a>(e: JNIEnv<'a>, _: JClass<'a>) -> jstring { let s = with(|a| { let v = std::mem::take(&mut *a.host.real().out.borrow_mut()); if v.is_empty() { None } else { serde_json::to_string(&v).ok() } }).flatten(); s.and_then(|s| e.new_string(s).ok()).map_or(std::ptr::null_mut(), |s| s.into_raw()) }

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
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Rom_word<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, s: JString<'a>) -> jstring { let s = text(&mut e, &s); back(&e, tongue::t(&s)) }

// ---- apps of astraOS (Packs.kt)
/// What an .apkg says of itself, if nobody has changed it, and what Android takes of it, laid down at `to`.
fn unpack(path: &std::path::Path, to: &std::path::Path) -> serde_json::Value {
    let Ok(p) = apkg::Apkg::open(path) else { return serde_json::json!({ "wrong": "This app is damaged." }) }; let m = &p.manifest; let l = tongue::which(); let name = m.names.get(&l).or(m.names.get(l.split('-').next().unwrap_or(""))).unwrap_or(&m.name);
    let mut v = serde_json::json!({ "id": m.id, "name": name, "by": m.author, "version": m.version, "about": m.about }); let Some(key) = p.check() else { v["wrong"] = "This app was modified after it was signed and will not be opened.".into(); return v }; v["key"] = key.into();
    let wrong = if !m.phone() { "This app is for computers with astraOS." } else if !apkg::fits(&m.system) { "This app needs a newer astraOS. Update the system first." } else { match p.read(apkg::ANDROID).map(|b| std::fs::write(to, b)) { Some(Ok(())) => "", _ => "The app could not be installed." } }; v["wrong"] = wrong.into(); v
}
#[no_mangle] pub extern "system" fn Java_it_astraos_sysboard_Rom_pack<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, path: JString<'a>, to: JString<'a>) -> jstring { let (path, to) = (text(&mut e, &path), text(&mut e, &to)); back(&e, unpack(path.as_ref(), to.as_ref()).to_string()) }
