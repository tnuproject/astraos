//! The graphics card of a phone, for whoever draws on surfaces of Android: SysBoard, and the apps written in Lyra (`mobile/player`).
use gfx::Image;
use std::ffi::{c_char, c_void, CStr};

pub type P = *mut c_void;
#[link(name = "EGL")] extern "C" { pub fn eglGetDisplay(d: P) -> P; pub fn eglInitialize(d: P, a: *mut i32, b: *mut i32) -> u32; pub fn eglChooseConfig(d: P, a: *const i32, c: *mut P, n: i32, m: *mut i32) -> u32; pub fn eglCreateContext(d: P, c: P, s: P, a: *const i32) -> P; pub fn eglCreateWindowSurface(d: P, c: P, w: P, a: *const i32) -> P; pub fn eglCreatePbufferSurface(d: P, c: P, a: *const i32) -> P; pub fn eglDestroySurface(d: P, s: P) -> u32; pub fn eglMakeCurrent(d: P, a: P, b: P, c: P) -> u32; pub fn eglSwapBuffers(d: P, s: P) -> u32; pub fn eglGetProcAddress(n: *const c_char) -> P; pub fn eglGetError() -> i32; }
#[link(name = "android")] extern "C" { pub fn ANativeWindow_fromSurface(e: P, s: P) -> P; pub fn ANativeWindow_release(w: P); pub fn ANativeWindow_getHeight(w: P) -> i32; }
#[link(name = "log")] extern "C" { fn __android_log_write(p: i32, t: *const c_char, s: *const c_char) -> i32; }
/// For the log of Android, under this name.
pub static NAME: std::sync::OnceLock<&CStr> = std::sync::OnceLock::new();
pub fn log(s: &str) { if let Ok(s) = std::ffi::CString::new(s) { unsafe { __android_log_write(4, NAME.get().unwrap_or(&c"SysBoard").as_ptr(), s.as_ptr()); } } }

pub struct Card { pub dpy: P, pub conf: P, pub ctx: P, pub none: P, pub top: [P; 4], pub name: String }
impl Card {
    pub fn new() -> Result<Card, String> { unsafe {
        let no = std::ptr::null_mut(); let dpy = eglGetDisplay(no); let (mut a, mut b) = (0, 0); if eglInitialize(dpy, &mut a, &mut b) == 0 { return Err("EGL does not start".into()); }
        let at = [0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, 0x3040, 0x40, 0x3033, 5, 0x3038]; let (mut conf, mut n) = (no, 0); if eglChooseConfig(dpy, at.as_ptr(), &mut conf, 1, &mut n) == 0 || n == 0 { return Err("no pixels of 32 bits".into()); }
        let mut ctx = no; for l in [&[0x3098, 3, 0x3100, 0x3101, 0x3038][..], &[0x3098, 3, 0x3038]] { ctx = eglCreateContext(dpy, conf, no, l.as_ptr()); if !ctx.is_null() { break; } } if ctx.is_null() { return Err(format!("no context ({:#x})", eglGetError())); }
        let none = eglCreatePbufferSurface(dpy, conf, [0x3057, 1, 0x3056, 1, 0x3038].as_ptr()); if eglMakeCurrent(dpy, none, none, ctx) == 0 { return Err("the context cannot be used".into()); } let name = gfx::gl::start(&|n: &CStr| eglGetProcAddress(n.as_ptr()) as _, true)?; gfx::gl::tiles(true); Ok(Card { dpy, conf, ctx, none, top: [no; 4], name })
    } }
    pub fn surface(&mut self, i: usize, win: P) { unsafe { if !self.top[i].is_null() { eglMakeCurrent(self.dpy, self.none, self.none, self.ctx); eglDestroySurface(self.dpy, self.top[i]); self.top[i] = std::ptr::null_mut(); } if !win.is_null() { self.top[i] = eglCreateWindowSurface(self.dpy, self.conf, win, [0x3038].as_ptr()); log(&format!("surface {i}: {:#x}", eglGetError())); } } }
    /// Everything on this surface is drawn anew, straight onto it, unless nothing has changed. False: it does not show it.
    /// For what is drawn into a picture, not onto a surface.
    pub fn alone(&self) { unsafe { eglMakeCurrent(self.dpy, self.none, self.none, self.ctx); } }
    pub fn paint(&self, i: usize, r: &mut gfx::Renderer, l: &gfx::List, w: i32, h: i32) -> bool { let s = self.top[i]; if s.is_null() { return false; } unsafe { eglMakeCurrent(self.dpy, s, s, self.ctx); if !r.show(l, w, h) { return true; } let z = eglSwapBuffers(self.dpy, s) != 0; if !z { static SAID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); if SAID.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 5 { log(&format!("not shown on {i}: {:#x}, card {:?}", eglGetError(), gfx::gl::fault())); } } z } }
    pub fn show(&self, i: usize, img: &Image) -> bool { let s = self.top[i]; if s.is_null() { return false; } unsafe { eglMakeCurrent(self.dpy, s, s, self.ctx); let y = gfx::gl::present(img, 0, img.w, img.h); let z = eglSwapBuffers(self.dpy, s) != 0; if !(y && z) { static SAID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); if SAID.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 5 { log(&format!("not shown on {i}: drawn {y}, handed over {z}, {:#x}, card {:?}", eglGetError(), gfx::gl::fault())); } } y && z } }
}
