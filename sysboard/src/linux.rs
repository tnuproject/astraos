//! On the machine itself: the screen through KMS, the hands through evdev.
use crate::board::{Board, In, Mode};
use crate::{conf::Conf, input::*, keymap::Keymap};
use gfx::{irect, IRect, Image, Region};
use std::ffi::CString;
use crate::way::Done;
use std::rc::Rc;
use std::sync::Arc;

// ---- system calls
fn ioc(dir: u64, ty: u8, nr: u64, size: usize) -> u64 { dir << 30 | (size as u64) << 16 | (ty as u64) << 8 | nr }
fn ctl<T>(fd: i32, nr: u64, v: &mut T) -> bool { loop { let r = unsafe { libc::ioctl(fd, ioc(3, b'd', nr, size_of::<T>()) as _, v as *mut T) }; if r == 0 { return true; } let e = std::io::Error::last_os_error().raw_os_error().unwrap_or(0); if e != libc::EINTR && e != libc::EAGAIN { return false; } } }
fn open(p: &str, f: i32) -> i32 { let c = CString::new(p).unwrap(); unsafe { libc::open(c.as_ptr(), f | libc::O_CLOEXEC) } }
pub fn now() -> f64 { clock(libc::CLOCK_MONOTONIC) }
fn clock(c: i32) -> f64 { let mut t: libc::timespec = unsafe { std::mem::zeroed() }; unsafe { libc::clock_gettime(c, &mut t); } t.tv_sec as f64 + t.tv_nsec as f64 * 1e-9 }

#[repr(C)] #[derive(Clone, Copy)] pub struct Info { clock: u32, hd: u16, hs: u16, he: u16, ht: u16, hk: u16, vd: u16, vs: u16, ve: u16, vt: u16, vk: u16, hz: u32, flags: u32, ty: u32, name: [u8; 32] }
#[repr(C)] #[derive(Clone, Copy)] struct Res { fbs: u64, crtcs: u64, conns: u64, encs: u64, nf: u32, nc: u32, nn: u32, ne: u32, sizes: [u32; 4] }
#[repr(C)] #[derive(Clone, Copy)] struct Crtc { conns: u64, n: u32, id: u32, fb: u32, x: u32, y: u32, gamma: u32, valid: u32, mode: Info }
#[repr(C)] #[derive(Clone, Copy)] struct Conn { encs: u64, modes: u64, props: u64, vals: u64, nm: u32, np: u32, ne: u32, enc: u32, id: u32, ty: u32, tyid: u32, on: u32, mmw: u32, mmh: u32, sub: u32, pad: u32 }
#[repr(C)] #[derive(Default)] struct Enc { id: u32, ty: u32, crtc: u32, can: u32, clones: u32 }
#[repr(C)] #[derive(Default)] struct Fb { id: u32, w: u32, h: u32, pitch: u32, bpp: u32, depth: u32, handle: u32 }
#[repr(C)] #[derive(Default)] struct Dumb { h: u32, w: u32, bpp: u32, flags: u32, handle: u32, pitch: u32, size: u64 }
#[repr(C)] #[derive(Default)] struct Map { handle: u32, pad: u32, off: u64 }
#[repr(C)] #[derive(Default)] struct Fb2 { id: u32, w: u32, h: u32, four: u32, flags: u32, handles: [u32; 4], pitches: [u32; 4], offsets: [u32; 4], order: [u64; 4] }
#[repr(C)] #[derive(Default)] struct Flip { crtc: u32, fb: u32, flags: u32, res: u32, data: u64 }
#[repr(C)] #[derive(Default)] struct Cur { flags: u32, crtc: u32, x: i32, y: i32, w: u32, h: u32, handle: u32 }
#[repr(C)] #[derive(Default)] struct Dirty { fb: u32, flags: u32, color: u32, n: u32, clips: u64 }
#[repr(C)] struct Prop { vals: u64, enums: u64, id: u32, flags: u32, name: [u8; 32], nv: u32, ne: u32 }
#[repr(C)] struct SetProp { val: u64, prop: u32, conn: u32 }

#[path = "beside.rs"] mod beside;
use beside::Beside;
#[path = "tint.rs"] mod tint;
/// Memory the screen reads from.
pub struct Buf { fb: u32, handle: u32, pitch: usize, size: usize, at: *mut u8, pend: Region, w: u32, h: u32, /// the same memory, for the graphics card
    far: Option<Arc<Image>>, /// the card's driver made it: the processor cannot reach it
    bo: Option<crate::egl::Bo>, /// a screen with HDR reads from it: how bright our white is there
    light: f32, /// ten bits for each colour
    ten: bool }
impl Buf {
    fn own(fd: i32, w: u32, h: u32, four: u32) -> Option<Buf> {
        let b = crate::egl::own_screen(fd, w, h, four)?; let mut f = Fb2 { w, h, four, handles: [b.handle, 0, 0, 0], pitches: [b.pitch, 0, 0, 0], offsets: [b.offset, 0, 0, 0], ..Default::default() };
        if b.order != crate::egl::NONE { f.order[0] = b.order; f.flags = 2; } if !ctl(fd, 0xb8, &mut f) { (f.flags, f.order[0]) = (0, 0); if !ctl(fd, 0xb8, &mut f) { crate::egl::end_screen(fd, &b); return None; } }
        let mut c = gfx::Rec::new(w as i32, h as i32, 1.0); c.fill(gfx::rect(0.0, 0.0, w as f32, h as f32), 0.0, gfx::hex(0)); gfx::gl::paint(&b.far, &c.list, &Region(vec![irect(0, 0, w as i32, h as i32)])); gfx::gl::done(true);
        Some(Buf { fb: f.id, handle: b.handle, pitch: b.pitch as usize, size: 0, at: std::ptr::null_mut(), pend: Region::default(), w, h, far: Some(b.far.clone()), bo: Some(b), light: 0.0, ten: four == crate::egl::XR30 })
    }
    fn new(fd: i32, w: u32, h: u32, show: bool, four: u32) -> Option<Buf> {
        let mut d = Dumb { h, w, bpp: 32, ..Default::default() }; if !ctl(fd, 0xb2, &mut d) { return None; } let mut f = Fb { w, h, pitch: d.pitch, bpp: 32, depth: if four == crate::egl::XR30 { 30 } else { 24 }, handle: d.handle, ..Default::default() }; if show && !ctl(fd, 0xae, &mut f) { let mut h = d.handle; ctl(fd, 0xb4, &mut h); return None; }
        let mut m = Map { handle: d.handle, ..Default::default() }; if !ctl(fd, 0xb3, &mut m) { return None; } let at = unsafe { libc::mmap(std::ptr::null_mut(), d.size as usize, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd, m.off as _) }; if at == libc::MAP_FAILED { return None; }
        unsafe { std::ptr::write_bytes(at as *mut u8, 0, d.size as usize); } Some(Buf { fb: f.id, handle: d.handle, pitch: d.pitch as usize, size: d.size as usize, at: at as *mut u8, pend: Region::default(), w, h, far: if show { crate::egl::of_screen(fd, d.handle, w, h, d.pitch, four) } else { None }, bo: None, light: 0.0, ten: four == crate::egl::XR30 })
    }
    fn free(self, fd: i32) { if let Some(b) = &self.bo { let mut f = self.fb; ctl(fd, 0xaf, &mut f); crate::egl::end_screen(fd, b); return; } unsafe { libc::munmap(self.at as _, self.size); } let mut f = self.fb; if f != 0 { ctl(fd, 0xaf, &mut f); } let mut h = self.handle; ctl(fd, 0xb4, &mut h); }
    fn put(&self, i: &Image, r: &IRect) { if self.at.is_null() { return; } copy(self.at, self.pitch, i, r); }
    /// The card copies the picture here, as large as it fits, and puts the pointer on it.
    fn paint(&self, i: &Arc<Image>, r: &Region, soft: Option<(&Arc<Image>, i32, i32)>) -> bool {
        let Some(far) = &self.far else { return false }; let (w, h) = (self.w as f32, self.h as f32); let mut c = gfx::Rec::new(self.w as i32, self.h as i32, 1.0); let k = (w / i.w as f32).min(h / i.h as f32); let to = gfx::rect(((w - i.w as f32 * k) / 2.0).floor(), ((h - i.h as f32 * k) / 2.0).floor(), (i.w as f32 * k).floor(), (i.h as f32 * k).floor()); let same = (i.w, i.h) == (self.w as i32, self.h as i32);
        if self.light > 0.0 { let up = gfx::gl::Light::Up(self.light); let r = if same { r.clone() } else { Region(vec![irect(0, 0, self.w as i32, self.h as i32)]) }; return gfx::gl::light(far, i, to, &r, up, false) && soft.is_none_or(|(p, x, y)| gfx::gl::light(far, p, gfx::rect(x as f32, y as f32, p.w as f32, p.h as f32), &r, up, true)); }
        c.image(i, None, to, 0.0, None);
        if let Some((p, x, y)) = soft { c.image(p, None, gfx::rect(x as f32, y as f32, p.w as f32, p.h as f32), 0.0, None); } gfx::gl::paint(far, &c.list, &if same { r.clone() } else { Region(vec![irect(0, 0, self.w as i32, self.h as i32)]) })
    }
    /// What has changed since it was last its turn, and the pointer if it is drawn by hand; true: the card did it.
    fn fill(&mut self, i: &Arc<Image>, soft: Option<(&Arc<Image>, i32, i32)>) -> bool {
        let p = std::mem::take(&mut self.pend); let mut all = p.clone(); if let Some((c, x, y)) = soft { all.add(irect(x, y, x + c.w, y + c.h).and(&i.rect())); } let far = (self.light > 0.0 || i.place() != gfx::image::HERE) && self.paint(i, &all, soft); if far { gfx::gl::done(false); } else if self.at.is_null() || self.light > 0.0 { self.pend = p; return false; } else { for x in &p.0 { self.put(i, x); } }
        if let Some((c, x, y)) = soft { let r = irect(x, y, x + c.w, y + c.h).and(&i.rect()); if !far { for yy in r.y0..r.y1 { for xx in r.x0..r.x1 { let s = c.px()[((yy - y) * c.w + xx - x) as usize]; let a = s >> 24; if a == 0 { continue; } let q = unsafe { (self.at.add(yy as usize * self.pitch) as *mut u32).add(xx as usize) }; let d = i.px()[(yy * i.w + xx) as usize]; let m = |sh: u32| ((s >> sh & 255) + (d >> sh & 255) * (255 - a) / 255).min(255) << sh; unsafe { q.write_volatile(m(16) | m(8) | m(0)); } } } } self.pend.add(r); } far
    }
    /// The picture as large as it fits here, by hand.
    fn fit(&self, i: &Arc<Image>, r: &Region, m: &Info) {
        let b = self; if b.at.is_null() { return; } let (w, h) = (m.hd as i32, m.vd as i32); if (w, h) == (i.w, i.h) { for x in &r.0 { b.put(i, x); } return; }
        let k = (w as f32 / i.w as f32).min(h as f32 / i.h as f32); let (tw, th) = ((i.w as f32 * k) as i32, (i.h as f32 * k) as i32); let (ox, oy) = ((w - tw) / 2, (h - th) / 2); let l = i.level(k); let (lw, lh, l) = (l.w, l.h, l.px()); struct P(*mut u8); unsafe impl Sync for P {} let at = P(b.at); let pitch = b.pitch; gfx::pool::pool().run(th as usize, &|y| { let at = &at; let sy = (y as f32 + 0.5) / th as f32 * lh as f32; let q = unsafe { (at.0.add((y as i32 + oy) as usize * pitch) as *mut u32).add(ox as usize) }; for x in 0..tw { let s = gfx::image::sample(l, lw, lh, (x as f32 + 0.5) / tw as f32 * lw as f32, sy); unsafe { q.add(x as usize).write(s); } } });
    }
}
/// Rows of the picture to where the screen looks; several hands for a lot.
fn copy(at: *mut u8, pitch: usize, i: &Image, r: &IRect) {
    let r = r.and(&i.rect()); if r.is_empty() { return; } struct P(*mut u8); unsafe impl Sync for P {} let p = P(at); let px = i.px(); let w = i.w as usize; let n = (r.x1 - r.x0) as usize; let row = |y: i32| { let p = &p; unsafe { std::ptr::copy_nonoverlapping(px.as_ptr().add(y as usize * w + r.x0 as usize) as *const u8, p.0.add(y as usize * pitch + r.x0 as usize * 4), n * 4); } };
    let h = r.y1 - r.y0; if n * (h as usize) < 200_000 { for y in r.y0..r.y1 { row(y); } } else { let k = 32; gfx::pool::pool().run((h as usize).div_ceil(k), &|j| for y in r.y0 + (j * k) as i32..(r.y0 + ((j + 1) * k) as i32).min(r.y1) { row(y); }); }
}
/// What the settings say of several screens; `lid`: the laptop is shut, so its own is of no use.
#[derive(Clone, Default, PartialEq)] pub struct How { pub how: String, pub first: String, pub modes: std::collections::BTreeMap<String, String>, pub lid: bool }
fn how(b: &Board) -> How { How { how: b.conf.screens.clone(), first: b.conf.screen_main.clone(), modes: b.conf.screen_modes.clone(), lid: b.rest.lid } }
/// The desktop hears of the screens beside the first one.
fn tell_beside(scr: &mut Screen, b: &mut Board, way: &mut crate::way::Server, force: bool) { scr.tint(&b.conf.screen_tint); let l = scr.found(); b.plugs = scr.say(); b.outer = scr.all.iter().any(|p| !p.inner); if force || b.sides.iter().map(|s| &s.found).ne(l.iter()) { b.sides_are(l); way.screen(b); } b.show_all(); }
/// A screen that is plugged in, as it was found.
#[derive(Clone)] pub struct Plug { /// the card, and what the screen is called (beside.rs)
    fd: i32, id: String, name: String, conn: u32, crtc: u32, modes: Vec<Info>, mm: (u32, u32), inner: bool, dpms: u32, glow: Option<Glow> }
/// The words for HDR of one socket, and the light of the screen there: the word about the picture, the colours (word, usual, BT.2020), how many bits at most.
#[derive(Clone, Copy, PartialEq)] pub struct Glow { lamp: crate::hdr::Lamp, meta: u32, wide: Option<(u32, u64, u64)>, bits: Option<(u32, u64)>, /// somebody left it on
    left: bool }
/// Memory of a program that the screen shows as it is: it does not get it back before the screen has something else.
struct Guest(Rc<Done>);
impl Guest { fn new(d: &Rc<Done>) -> Guest { d.on.set(d.on.get() + 1); Guest(d.clone()) } }
impl Drop for Guest { fn drop(&mut self) { self.0.on.set(self.0.on.get() - 1); } }
/// The card forgets its name for this memory.
pub fn unframe(f: (u32, i32)) { let mut id = f.0; if id > 1 { ctl(f.1, 0xaf, &mut id); } }
/// ... and here it gets one. It is said to have no transparent dots (the programs said so), which is what our own has too.
fn frame(fd: i32, d: &Done) -> u32 {
    let four = { use crate::egl::*; match d.four { XR30 | AR30 => XR30, XB30 | AB30 => XB30, _ => XR24 } }; let mut f = Fb2 { w: d.w as u32, h: d.h as u32, four, ..Default::default() }; let mut got = vec![]; let mut ok = d.planes.len() <= 4;
    for (i, p) in d.planes.iter().enumerate().take(4) { let mut h = [0u32, 0, p.0 as u32]; if !ctl(fd, 0x2e, &mut h) { ok = false; break; } if !got.contains(&h[0]) { got.push(h[0]); } f.handles[i] = h[0]; f.offsets[i] = p.1; f.pitches[i] = p.2; if p.3 != crate::egl::NONE { f.order[i] = p.3; f.flags = 2; } }
    // (a driver that knows no orders refuses the word itself: rows one after the other are what it takes it for anyway)
    ok = ok && (ctl(fd, 0xb8, &mut f) || f.flags != 0 && d.planes.iter().all(|p| p.3 == 0) && { f.flags = 0; ctl(fd, 0xb8, &mut f) }); for h in got { let mut c = [h, 0]; ctl(fd, 0x09, &mut c); } if ok { f.id } else { 1 }
}
pub struct Screen { /// what is shown of others, and what is on its way
    guest: Option<Guest>, coming: Option<Guest>, /// orders of memory that the card does not show; not before this time again
    never: Vec<u64>, later: f64, /// so many pictures have appeared sooner than a panel could show them: such a card (a virtual one) paces nobody
    quick: u8, /// the plain memory is of no use to the card: its driver makes ours
    own: bool, fd: i32, plug: Plug, mode: Info, bufs: Vec<Buf>, front: usize, /// the one that is seen while the next is under way, one that is drawn and waits for that
    seen: usize, ready: Option<usize>, /// until when pictures are drawn ahead, for how long the next time, and how long that has helped
    ahead: f64, spell: f64, /// number of the last picture, as the card counts
    pub seq: u32, pub flying: bool, flips: bool, hw: bool, /// what lies in the memory of the pointer
    drew: u64, cur: Option<Buf>, cw: u32, shown: Option<(u64, i32, i32)>, saved: Option<Crtc>, pub flip_at: f64, off: bool, others: Vec<(Plug, Buf, Info)>, /// screens with a picture of their own; other cards; everything that is plugged in; what the settings say of it
    beside: Vec<Beside>, more: Vec<i32>, all: Vec<Plug>, how: How, /// the colours of each screen: what its driver can do, and what it was told last
    tints: Vec<(i32, u32, u32, tint::Knobs, Option<crate::conf::Tint>, bool)>, /// pictures that have appeared, and when the one under way was handed over
    pub came: u32, flew: f64, /// the card does not say that a picture has appeared: whatever is asked of it may take many seconds
    pub blind: bool, stuck: u8, /// neither a picture nor its mode was taken; until `soft` that is no reason to ask the card for nothing any more: it has only just woken up
    pub lost: bool, pub soft: f64, /// for tests (astra.flip=lost): nothing is heard of it
    deaf: bool, /// there is no driver for the card, only the memory the firmware shows; `odd`: it wants its dots in another way
    pub bare: bool, odd: Option<Odd>, /// the screen gets HDR, with our white so bright; the socket where that did not work
    pub glow: Option<f32>, dull: u32, /// the desktop itself (bar, dock) is on this one of `beside`, which hangs on another card; ours shows what lies beside it, or nothing, and paces us
    seat: Option<usize>, dim: bool, mine: Option<(Arc<Image>, Region, Hand)>, /// what the settings want of the first screen's resolution
    want: String }
/// The pointer, where it is drawn by hand.
type Hand = Option<(Arc<Image>, i32, i32)>;
/// Where the screen's own memory is, how long its rows are, how many bytes a dot has and where in it red, green and blue are.
struct Odd { at: *mut u8, line: usize, bytes: usize, of: [(u32, u32); 3] }
impl Odd {
    fn dot(&self, p: u32) -> u32 { (0..3).fold(0, |v, k| v | ((p >> (16 - 8 * k as u32) & 255) >> (8 - self.of[k].1.min(8))) << self.of[k].0) }
    fn show(&self, b: &Buf, r: &Region) { for r in &r.0 { let r = r.and(&irect(0, 0, b.w as i32, b.h as i32)); for y in r.y0..r.y1 { for x in r.x0..r.x1 { unsafe { let p = (b.at.add(y as usize * b.pitch) as *const u32).add(x as usize).read(); let v = self.dot(p).to_le_bytes(); let q = self.at.add(y as usize * self.line + x as usize * self.bytes); for (k, c) in v.iter().take(self.bytes).enumerate() { q.add(k).write_volatile(*c); } } } } } }
}
#[repr(C)] #[derive(Clone, Copy, Default)] struct Field { off: u32, len: u32, msb: u32 }
#[repr(C)] #[derive(Clone, Copy)] struct Var { xres: u32, yres: u32, xv: u32, yv: u32, xo: u32, yo: u32, bpp: u32, gray: u32, rgbt: [Field; 4], rest: [u32; 24] }
/// So long may a picture take to appear, in seconds: the first one, and one after others that did (a game may keep the card busy).
const PATIENCE: [f64; 2] = [2.5, 5.0];
/// The card has kept us waiting for something that takes no time; twice in a row, and it is not asked again.
const STUCK: f64 = 5.0;
/// The desktop fell again and again, or the card hung: no card, no second picture, no pointer of its own.
pub fn safe() -> bool { std::env::var_os("ASTRA_SAFE").is_some() }
/// Bytes that a word of the card stands for.
fn blob(fd: i32, id: u32) -> Vec<u8> { let mut b = [id, 0, 0, 0]; if id == 0 || !ctl(fd, 0xac, &mut b) || b[1] > 65536 { return vec![]; } let mut v = vec![0u8; b[1] as usize]; let at = v.as_mut_ptr() as u64; b[2] = at as u32; b[3] = (at >> 32) as u32; if ctl(fd, 0xac, &mut b) { v } else { vec![] } }
/// What a socket has for HDR; none: the screen there has none, or the driver.
fn glow(fd: i32, props: &[u32], vals: &[u64]) -> Option<Glow> {
    let mut g = Glow { lamp: crate::hdr::Lamp { most: 600.0, mean: 400.0, least: 0.05 }, meta: 0, wide: None, bits: None, left: false }; let mut edid = 0; let mut lit = 0;
    for (q, v) in props.iter().zip(vals) { let mut x: Prop = unsafe { std::mem::zeroed() }; x.id = *q; if !ctl(fd, 0xaa, &mut x) { continue; } let n = &x.name[..x.name.iter().position(|c| *c == 0).unwrap_or(32)]; match n {
        b"EDID" => edid = *v as u32, b"HDR_OUTPUT_METADATA" => { g.meta = *q; lit = *v; }
        b"max bpc" if x.nv >= 2 => { let mut l = vec![0u64; x.nv as usize]; let mut y: Prop = unsafe { std::mem::zeroed() }; y.id = *q; y.nv = x.nv; y.vals = l.as_mut_ptr() as u64; if ctl(fd, 0xaa, &mut y) { g.bits = Some((*q, l[1].min(12))); } }
        b"Colorspace" if x.ne > 0 => { let mut l = vec![0u8; x.ne as usize * 40]; let mut y: Prop = unsafe { std::mem::zeroed() }; y.id = *q; y.ne = x.ne; y.enums = l.as_mut_ptr() as u64; if ctl(fd, 0xaa, &mut y) { let of = |w: &[u8]| l.chunks_exact(40).find(|e| e[8..].starts_with(w) && e[8 + w.len()] == 0).map(|e| u64::from_ne_bytes(e[..8].try_into().unwrap())); if let (Some(a), Some(b)) = (of(b"Default"), of(b"BT2020_RGB")) { g.wide = Some((*q, a, b)); } } } _ => {} } }
    if crate::hdr::feigned() { return Some(g); } if g.meta == 0 { return None; } g.lamp = crate::hdr::lamp(&blob(fd, edid))?; g.left = lit != 0; Some(g)
}
/// `probe`: every socket is asked anew who is there. That takes tens of milliseconds for each, in which nothing is drawn:
/// only when something was plugged in or out. Otherwise the card says what it knows.
fn plugs(fd: i32, probe: bool) -> Vec<Plug> {
    let mut r: Res = unsafe { std::mem::zeroed() }; if !ctl(fd, 0xa0, &mut r) { return vec![]; } let (mut c, mut n, mut e, mut f) = (vec![0u32; r.nc as usize], vec![0u32; r.nn as usize], vec![0u32; r.ne as usize], vec![0u32; r.nf as usize]); r.crtcs = c.as_mut_ptr() as u64; r.conns = n.as_mut_ptr() as u64; r.encs = e.as_mut_ptr() as u64; r.fbs = f.as_mut_ptr() as u64; if !ctl(fd, 0xa0, &mut r) { return vec![]; }
    let mut out: Vec<Plug> = vec![]; for id in n { let mut one: Info = unsafe { std::mem::zeroed() }; let mut k: Conn = unsafe { std::mem::zeroed() }; k.id = id; if !probe { k.nm = 1; k.modes = &mut one as *mut Info as u64; } if !ctl(fd, 0xa7, &mut k) || k.on != 1 || k.nm == 0 { continue; }
        let zero: Info = unsafe { std::mem::zeroed() }; let (mut m, mut p, mut v, mut es) = (vec![zero; k.nm as usize], vec![0u32; k.np as usize], vec![0u64; k.np as usize], vec![0u32; k.ne as usize]); k.modes = m.as_mut_ptr() as u64; k.props = p.as_mut_ptr() as u64; k.vals = v.as_mut_ptr() as u64; k.encs = es.as_mut_ptr() as u64; if !ctl(fd, 0xa7, &mut k) { continue; } m.truncate(k.nm as usize); if m.is_empty() { continue; }
        let mut dpms = 0; for q in &p { let mut x: Prop = unsafe { std::mem::zeroed() }; x.id = *q; if ctl(fd, 0xaa, &mut x) && x.name.starts_with(b"DPMS\0") { dpms = *q; } }
        let mut crtc = 0; let mut first = vec![k.enc]; first.extend(&es); for q in first { let mut x = Enc { id: q, ..Default::default() }; if q == 0 || !ctl(fd, 0xa6, &mut x) { continue; } let free = |c: u32| !out.iter().any(|o| o.crtc == c); if x.crtc != 0 && free(x.crtc) { crtc = x.crtc; break; } if let Some((_, c)) = c.iter().enumerate().find(|(i, c)| x.can >> i & 1 != 0 && free(**c)) { crtc = *c; break; } }
        if crtc == 0 { continue; } let mut edid = vec![]; for (q, v) in p.iter().zip(&v) { let mut x: Prop = unsafe { std::mem::zeroed() }; x.id = *q; if ctl(fd, 0xaa, &mut x) && x.name.starts_with(b"EDID\0") { edid = blob(fd, *v as u32); } } let (id_, name) = beside::who(k.ty, k.tyid, &edid); out.push(Plug { fd, id: id_, name, conn: id, crtc, modes: m, mm: (k.mmw, k.mmh), inner: matches!(k.ty, 7 | 14 | 16), dpms, glow: glow(fd, &p, &v) });
    } if out.iter().any(|p| p.inner) && crate::twocards::number_of(fd).is_some_and(crate::twocards::phantom) { out.retain(|p| !p.inner); } out.sort_by_key(|p| !p.inner); out
}
/// The resolution the screen is made for, as fast as it goes.
fn best(l: &[Info]) -> Info { let mut b = *l.iter().find(|m| m.ty & 8 != 0).unwrap_or(&l[0]); for m in l { if (m.hd, m.vd) == (b.hd, b.vd) && m.hz > b.hz && m.flags & 0x10 == 0 { b = *m; } } b }
/// The mode of this screen that is called so, or its best.
fn named(s: &str, p: &Plug) -> Info { asked(s).and_then(|(w, h, hz)| p.modes.iter().find(|m| (m.hd as u32, m.vd as u32, m.hz) == (w, h, hz)).copied()).unwrap_or_else(|| best(&p.modes)) }
fn asked(s: &str) -> Option<(u32, u32, u32)> { let (z, hz) = s.split_once('@')?; let (w, h) = z.split_once('x')?; Some((w.parse().ok()?, h.parse().ok()?, hz.parse().ok()?)) }
impl Screen {
    /// `late`: whatever shows a picture is good. Before that, the card of the firmware is waited for.
    pub fn open(late: bool) -> Option<Screen> {
        if !late && crate::twocards::due() { return None; }
        for i in crate::twocards::order() { let fd = open(&format!("/dev/dri/card{i}"), libc::O_RDWR | libc::O_NONBLOCK); if fd < 0 { continue; } unsafe { libc::ioctl(fd, ioc(0, b'd', 0x1e, 0) as _); }
            let mut cap = [1u64, 0]; let dumb = loop { let r = unsafe { libc::ioctl(fd, ioc(3, b'd', 0x0c, 16) as _, cap.as_mut_ptr()) }; break r == 0 && cap[1] != 0 }; let v = plugs(fd, true); if !dumb || v.is_empty() { unsafe { libc::close(fd); } continue; }
            let plug = v[0].clone(); let mode = best(&plug.modes);
            let mut old: Crtc = unsafe { std::mem::zeroed() }; old.id = plug.crtc; let saved = ctl(fd, 0xa1, &mut old).then_some(old); cap = [8, 0]; unsafe { libc::ioctl(fd, ioc(3, b'd', 0x0c, 16) as _, cap.as_mut_ptr()); } let cw = (cap[1] as u32).clamp(64, 256);
            let mut s = Screen { guest: None, coming: None, never: vec![], later: 0.0, quick: 0, lost: false, soft: 0.0, own: false, fd, plug, mode, bufs: vec![], front: 0, seen: 0, ready: None, ahead: 0.0, spell: 1.0, seq: 0, flying: false, flips: true, hw: false, drew: 0, cur: None, cw, shown: None, saved, flip_at: 0.0, off: false, others: vec![], beside: vec![], more: vec![], all: vec![], how: How::default(), tints: vec![], came: 0, flew: 0.0, blind: false, stuck: 0, deaf: std::fs::read_to_string("/proc/cmdline").unwrap_or_default().split_whitespace().any(|w| w == "astra.flip=lost"), bare: false, odd: None, glow: None, dull: 0, seat: None, dim: false, mine: None, want: String::new() }; if !s.set(mode) { crate::log(&format!("card{i}: the mode cannot be set")); unsafe { libc::close(fd); } continue; }
            s.cur = if safe() { None } else { Buf::new(fd, cw, cw, false, crate::egl::XR24) }; if s.plug.glow.is_some_and(|g| g.left) { s.words(false); } s.hw = s.cur.is_some(); crate::cast::CARD.store(fd, std::sync::atomic::Ordering::Relaxed); return Some(s); } None
    }
    /// Is there a card now that shows pictures?
    pub fn card() -> bool { (0..8).any(|i| { let fd = open(&format!("/dev/dri/card{i}"), libc::O_RDWR | libc::O_NONBLOCK); if fd < 0 { return false; } let y = !plugs(fd, false).is_empty(); unsafe { libc::close(fd); } y }) }
    /// No driver knows the card (or it was left out): the firmware's picture is ours, as the kernel hands it to everybody. The processor draws, and nobody is asked for anything.
    pub fn bare() -> Option<Screen> {
        let fd = open("/dev/fb0", libc::O_RDWR); if fd < 0 { return None; } let mut v: Var = unsafe { std::mem::zeroed() }; let mut fix = [0u64; 10]; let ok = unsafe { libc::ioctl(fd, 0x4600 as _, &mut v) == 0 && libc::ioctl(fd, 0x4602 as _, fix.as_mut_ptr()) == 0 }; let (w, h, bytes) = (v.xres, v.yres, v.bpp as usize / 8);
        // (struct fb_fix_screeninfo: 16 letters, an address, how much there is; line_length is at 48)
        let line = ((fix[6] & 0xffff_ffff) as usize).max(w as usize * bytes); let need = line * (h + v.yo) as usize; if !ok || w < 320 || h < 200 || !(2..=4).contains(&bytes) || need > (fix[3] & 0xffff_ffff) as usize { unsafe { libc::close(fd); } return None; }
        let real = unsafe { libc::mmap(std::ptr::null_mut(), need, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd, 0) }; unsafe { libc::close(fd); } if real == libc::MAP_FAILED { return None; } let real = unsafe { (real as *mut u8).add(v.yo as usize * line + v.xo as usize * bytes) }; let of = [0, 1, 2].map(|i| (v.rgbt[i].off, v.rgbt[i].len)); let same = bytes == 4 && of == [(16, 8), (8, 8), (0, 8)];
        let (at, pitch) = if same { (real, line) } else { let n = w as usize * 4 * h as usize; let m = unsafe { libc::mmap(std::ptr::null_mut(), n, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, -1, 0) }; if m == libc::MAP_FAILED { return None; } (m as *mut u8, w as usize * 4) };
        let mut mode: Info = unsafe { std::mem::zeroed() }; (mode.hd, mode.vd, mode.hz, mode.ty) = (w as u16, h as u16, 60, 8); let plug = Plug { fd: -1, id: "firmware".into(), name: "Display".into(), conn: 0, crtc: 0, modes: vec![mode], mm: (0, 0), inner: false, dpms: 0, glow: None }; let mut b = Buf { fb: 0, handle: 0, pitch, size: 0, at, pend: Region::default(), w, h, far: None, bo: None, light: 0.0, ten: false }; b.pend.add(irect(0, 0, w as i32, h as i32)); crate::egl::LAME.store(true, std::sync::atomic::Ordering::Relaxed);
        Some(Screen { guest: None, coming: None, never: vec![], later: 0.0, quick: 0, lost: false, soft: 0.0, own: false, fd: -1, plug, mode, bufs: vec![b], front: 0, seen: 0, ready: None, ahead: 0.0, spell: 1.0, seq: 0, flying: false, flips: false, hw: false, drew: 0, cur: None, cw: 64, shown: None, saved: None, flip_at: 0.0, off: false, others: vec![], beside: vec![], more: vec![], all: vec![], how: How::default(), tints: vec![], came: 0, flew: 0.0, blind: true, stuck: 0, deaf: false, bare: true, odd: (!same).then_some(Odd { at: real, line, bytes, of }), glow: None, dull: 0, seat: None, dim: false, mine: None, want: String::new() })
    }
    fn make(&self, w: u32, h: u32) -> Option<Buf> {
        // (with ten bits for each colour if there are such; the card has to be able to paint there)
        if let Some(l) = self.glow { use crate::egl::{XR24, XR30}; for b in [XR30, XR24].into_iter().flat_map(|f| [true, false].map(|own| (f, own))) { let Some(mut b) = (if b.1 { Buf::own(self.fd, w, h, b.0) } else { Buf::new(self.fd, w, h, true, b.0) }) else { continue }; if b.far.is_none() { b.free(self.fd); continue; } b.light = l; return Some(b); } return None; }
        self.plain(w, h)
    }
    fn plain(&self, w: u32, h: u32) -> Option<Buf> { if self.own && crate::egl::on() { if let Some(b) = Buf::own(self.fd, w, h, crate::egl::XR24) { return Some(b); } } Buf::new(self.fd, w, h, true, crate::egl::XR24) }
    /// The light of the screen, if it has HDR and it can be used: the card has to draw.
    pub fn lamp(&self) -> Option<crate::hdr::Lamp> { if self.blind || self.bare || safe() || !crate::egl::on() || self.dull == self.plug.conn || self.seat.is_some() { return None; } self.plug.glow.map(|g| g.lamp) }
    /// HDR with our white so bright, or no longer. The picture may be gone for a moment.
    pub fn shine(&mut self, want: Option<f32>) {
        if self.blind || want == self.glow { return; } let all = irect(0, 0, self.mode.hd as i32, self.mode.vd as i32);
        if let (Some(l), Some(_)) = (want, self.glow) { self.glow = want; for b in &mut self.bufs { b.light = l; b.pend.add(all); } self.shown = None; return; }
        let m = self.mode; self.glow = want; let ok = self.words(want.is_some()) && self.set(m) || want.is_none(); if ok && want.is_some() { let g = self.plug.glow.unwrap(); crate::log(&format!("screen: HDR, {:.0} candelas at most, {} bits", g.lamp.most, if self.bufs[0].ten { 10 } else { 8 })); return; }
        if want.is_some() { crate::log(&format!("screen: HDR does not work here: {}", std::io::Error::last_os_error())); self.dull = self.plug.conn; self.glow = None; self.words(false); } else { crate::log("screen: HDR off"); } if !self.set(m) { self.lost = true; }
    }
    /// The words that go to the screen beside the picture. false: the driver takes the most important one not.
    fn words(&self, on: bool) -> bool {
        let Some(g) = self.plug.glow else { return false }; let say = |prop: u32, val: u64| { let mut s = SetProp { val, prop, conn: self.plug.conn }; ctl(self.fd, 0xab, &mut s) }; if g.meta == 0 { return crate::hdr::feigned(); }
        let mut id = 0u32; let mut w = crate::hdr::word(&g.lamp); if on { let at = w.as_mut_ptr() as u64; let mut b = [at as u32, (at >> 32) as u32, 32, 0]; if !ctl(self.fd, 0xbd, &mut b) { return false; } id = b[3]; if let Some((p, most)) = g.bits { say(p, most); } }
        if let Some((p, usual, wide)) = g.wide { say(p, if on { wide } else { usual }); } let ok = say(g.meta, id as u64); if id != 0 { ctl(self.fd, 0xbe, &mut id); } ok
    }
    fn set(&mut self, m: Info) -> bool { let (w, h) = (m.hd as u32, m.vd as u32); let Some(a) = self.make(w, h) else { return false }; let b = if safe() { None } else { self.make(w, h) }; let mut c = self.plug.conn; let mut k: Crtc = unsafe { std::mem::zeroed() }; k.conns = &mut c as *mut u32 as u64; k.n = 1; k.id = self.plug.crtc; k.fb = a.fb; k.valid = 1; k.mode = m; if !ctl(self.fd, 0xa2, &mut k) { a.free(self.fd); if let Some(b) = b { b.free(self.fd); } return false; } for o in std::mem::take(&mut self.bufs) { o.free(self.fd); } self.flips = b.is_some(); self.bufs = std::iter::once(a).chain(b).collect(); self.front = 0; self.seen = 0; self.ready = None; self.flying = false; (self.guest, self.coming) = (None, None); self.mode = m; self.third(); let all = irect(0, 0, w as i32, h as i32); for b in &mut self.bufs { b.pend.add(all); } self.shown = None; true }
    /// Where the card draws, a picture may take longer than the screen shows one: with a third memory the next is begun
    /// meanwhile, and such pictures come late but one after the other, not each second time.
    fn third(&mut self) { if self.bufs.len() == 2 && crate::egl::on() { if let Some(mut b) = self.make(self.mode.hd as u32, self.mode.vd as u32) { b.pend.add(irect(0, 0, self.mode.hd as i32, self.mode.vd as i32)); self.bufs.push(b); } } }
    /// Other screens show the same, as large as it fits.
    fn mirror(&mut self, v: Vec<Plug>) { for (p, b, _) in std::mem::take(&mut self.others) { b.free(p.fd); } for p in v { let m = *p.modes.iter().find(|m| m.hd == self.mode.hd && m.vd == self.mode.vd).or(p.modes.iter().find(|m| m.ty & 8 != 0)).unwrap_or(&p.modes[0]); let Some(b) = (if p.fd == self.fd { self.plain(m.hd as u32, m.vd as u32) } else { Buf::new(p.fd, m.hd as u32, m.vd as u32, true, crate::egl::XR24).map(|mut b| { b.far = None; b }) }) else { continue }; let mut c = p.conn; let mut k: Crtc = unsafe { std::mem::zeroed() }; k.conns = &mut c as *mut u32 as u64; k.n = 1; k.id = p.crtc; k.fb = b.fb; k.valid = 1; k.mode = m; if ctl(p.fd, 0xa2, &mut k) { self.others.push((p, b, m)); } else { b.free(p.fd); } } }
    /// The graphics card draws from now on, if there is one that can.
    pub fn light(&mut self) { if self.bare { crate::log("graphics: no driver shows pictures; the processor draws into the memory of the firmware's screen"); return; } if safe() { crate::log("graphics: safe start, the processor draws"); return; } if !crate::egl::start(self.fd) { return; } self.third(); for b in self.bufs.iter_mut().chain(self.others.iter_mut().filter(|o| o.0.fd == self.fd).map(|o| &mut o.1)) { b.far = crate::egl::of_screen(self.fd, b.handle, b.w, b.h, b.pitch as u32, crate::egl::XR24); } if crate::egl::plain_blind() || self.bufs.iter().any(|b| b.far.is_none()) { self.own = true; let m = self.mode; let ok = self.set(m) && self.bufs.iter().all(|b| b.bo.is_some()); if ok { crate::log("graphics: the card's driver makes the memory of the screen"); self.rest(); } else { self.own = false; self.set(m); } } if self.bufs.iter().any(|b| b.far.is_none()) { crate::log("graphics: the card cannot paint on the screen, pictures are copied"); } }
    pub fn dark(&mut self) { self.shine(None); if self.own { self.own = false; let m = self.mode; self.set(m); self.rest(); } for s in &mut self.beside { s.dull(); } for b in self.bufs.iter_mut().chain(self.others.iter_mut().map(|o| &mut o.1)) { b.far = None; } }
    /// The screen with the desktop itself, and its mode.
    fn head(&self) -> (&Plug, &Info) { self.seat.and_then(|k| self.beside.get(k)).map_or((&self.plug, &self.mode), |s| (&s.plug, &s.mode)) }
    /// Where the pictures beside the first go, in the order in which the desktop has them; none: to our own socket.
    fn sinks(&self) -> Vec<Option<usize>> { (0..self.beside.len()).filter(|k| Some(*k) != self.seat || !self.dim).map(|k| Some(k).filter(|k| Some(*k) != self.seat)).collect() }
    pub fn size(&self) -> (i32, i32) { let m = self.head().1; (m.hd as i32, m.vd as i32) }
    /// How many dots make one of ours, for this panel.
    pub fn scale(&self) -> f32 { let (w, h) = self.size(); let p = self.head().0; let mm = p.mm.0 as f32; let dpi = if mm > 60.0 { w as f32 / mm * 25.4 } else { 96.0 }; let k = if p.inner { dpi / 106.0 } else { dpi / 98.0 }; let k = k.clamp(1.0, 3.0).min((h as f32 / 720.0).max(0.8)).min((w as f32 / 1180.0).max(0.8)); if k > 0.99 && k < 1.13 { 1.0 } else { (k * 20.0).round() / 20.0 } }
    pub fn modes(&self) -> Vec<Mode> { let (p, at) = self.head(); let mut v: Vec<Mode> = vec![]; for m in &p.modes { if self.blind && self.seat.is_none() && (m.hd, m.vd, m.hz) != (at.hd, at.vd, at.hz) ||  m.flags & 0x10 != 0 || m.vd < 700 { continue; } let n = Mode { w: m.hd as i32, h: m.vd as i32, hz: m.hz, on: m.hd == at.hd && m.vd == at.vd && m.hz == at.hz }; if !v.iter().any(|x| (x.w, x.h, x.hz) == (n.w, n.h, n.hz)) { v.push(n); } } let best = p.modes.iter().find(|m| m.ty & 8 != 0).map(|m| (m.hd as i32, m.vd as i32)); v.sort_by_key(|m| (Some((m.w, m.h)) != best, -m.w * m.h, -(m.hz as i32))); v }
    /// What the settings say, as "2560x1440@120"; if they say nothing, or this screen does not have it, the best. true: it is another one now.
    pub fn want(&mut self, s: &str) -> bool { if self.blind && self.seat.is_none() { return false; } self.want = s.into(); let (p, n) = self.head(); let m = named(s, p); (m.hd, m.vd, m.hz) != (n.hd, n.vd, n.hz) && self.turn_to(m) }
    fn turn_to(&mut self, m: Info) -> bool {
        let Some(k) = self.seat else { return self.set(m) }; let old = self.beside.remove(k); let (p, no) = (old.plug.clone(), old.no()); old.free(); let s = Beside::new(self.fd, p, Some((m.hd as u32, m.vd as u32, m.hz)), no, self.cw, &|w, h| self.plain(w, h)); match s { Some(s) => self.beside.insert(k, s), None => self.rest() } true
    }
    pub fn choose(&mut self, w: i32, h: i32, hz: u32) -> bool { if self.blind && self.seat.is_none() { return false; } let Some(m) = self.head().0.modes.iter().find(|m| m.hd as i32 == w && m.vd as i32 == h && (hz == 0 || m.hz == hz)).copied() else { return false }; self.turn_to(m) }
    pub fn period(&self) -> f64 { let m = &self.mode; if m.ht == 0 || m.vt == 0 || m.clock == 0 { 1.0 / 60.0 } else { (m.ht as f64 * m.vt as f64 / (m.clock as f64 * 1000.0)).clamp(1.0 / 360.0, 1.0 / 23.0) } }
    pub fn fd(&self) -> i32 { self.fd }
    /// Something was plugged in or out.
    /// true: the picture has another size now (another screen was connected in the place of the first one).
    pub fn look(&mut self, want: &str, probe: bool, how: How) -> bool {
        if self.blind { return false; } let mut v = plugs(self.fd, probe); if probe { self.cards(); } for fd in &self.more { v.extend(plugs(*fd, probe)); } let list = |p: &Plug| p.modes.iter().map(|m| (m.hd, m.vd, m.hz)).collect::<Vec<_>>(); let mut new = false; let same = |a: &Plug, b: &Plug| (a.fd, a.conn, a.crtc) == (b.fd, b.conn, b.crtc) && list(a) == list(b);
        let changed = how != self.how || v.len() != self.all.len() || v.iter().zip(&self.all).any(|(a, b)| !same(a, b)); self.how = how; if v.is_empty() || !changed { return false; } self.all = v;
        // (the card that draws always has one of its own screens, be it dark: that one paces us. The first one may hang on another card)
        let (l, copy) = beside::used(self.all.clone(), &self.how.how, &self.how.first, self.how.lid); let here = |p: &&Plug| p.fd == self.fd; let Some(p) = l.iter().find(here).or(self.all.iter().find(|p| (p.fd, p.conn) == (self.fd, self.plug.conn))).or(self.all.iter().find(here)).cloned() else { return false };
        let far = !copy && l.first().is_some_and(|p| p.fd != self.fd); let want_ = if far { self.how.modes.get(&p.id).cloned().unwrap_or_default() } else { want.to_string() }; let was = (self.size(), { let p = self.head().0; (p.fd, p.conn) }); self.want = want.into();
        if (p.conn, p.crtc) != (self.plug.conn, self.plug.crtc) || list(&p) != list(&self.plug) || p.glow.map(|g| g.lamp) != self.plug.glow.map(|g| g.lamp) {
            let old = self.plug.clone(); let other = p.conn != self.plug.conn; self.clear(); if other { self.hide(); } /* (another screen begins without HDR; the desktop turns it on again) */ if self.glow.is_some() { self.shine(None); } self.dull = 0; self.plug = p; let m = named(&want_, &self.plug); let same = !other && (m.hd, m.vd, m.hz) == (self.mode.hd, self.mode.vd, self.mode.hz);
            if same || self.set(m) { crate::log(&format!("another screen: {} x {}, {} Hz", m.hd, m.vd, m.hz)); } else { self.plug = old; }
        } else if far || self.seat.is_some() { let m = named(&want_, &self.plug); if (m.hd, m.vd, m.hz) != (self.mode.hd, self.mode.vd, self.mode.hz) { self.clear(); self.set(m); } }
        self.rest(); for b in &mut self.bufs { b.pend.add(irect(0, 0, self.mode.hd as i32, self.mode.vd as i32)); } if self.dim { self.black(); } new |= was != (self.size(), { let p = self.head().0; (p.fd, p.conn) }); new
    }
    /// Cards that were not there before, or had nobody plugged in.
    fn cards(&mut self) {
        let id = |fd: i32| unsafe { let mut s: libc::stat = std::mem::zeroed(); libc::fstat(fd, &mut s); s.st_rdev }; let mut have: Vec<_> = std::iter::once(self.fd).chain(self.more.iter().copied()).map(id).collect();
        for i in 0..8 { let p = format!("/dev/dri/card{i}"); if !std::path::Path::new(&p).exists() { continue; } let fd = open(&p, libc::O_RDWR | libc::O_NONBLOCK); if fd < 0 { continue; } let mut cap = [1u64, 0]; if have.contains(&id(fd)) || unsafe { libc::ioctl(fd, ioc(3, b'd', 0x0c, 16) as _, cap.as_mut_ptr()) } != 0 || cap[1] == 0 || plugs(fd, true).is_empty() { unsafe { libc::close(fd); } continue; } unsafe { libc::ioctl(fd, ioc(0, b'd', 0x1e, 0) as _); } have.push(id(fd)); self.more.push(fd); }
    }
    fn clear(&mut self) { for (p, b, _) in std::mem::take(&mut self.others) { b.free(p.fd); } for s in std::mem::take(&mut self.beside) { s.free(); } (self.seat, self.mine) = (None, None); }
    /// Nothing is to be seen on ours.
    fn black(&mut self) { for b in &mut self.bufs { let all = irect(0, 0, b.w as i32, b.h as i32); if let Some(far) = &b.far { let mut c = gfx::Rec::new(all.x1, all.y1, 1.0); c.fill(gfx::rect(0.0, 0.0, b.w as f32, b.h as f32), 0.0, gfx::hex(0)); gfx::gl::paint(far, &c.list, &Region(vec![all])); gfx::gl::done(true); } else if !b.at.is_null() { unsafe { std::ptr::write_bytes(b.at, 0, b.pitch * b.h as usize); } } b.pend = Region::default(); } if let Some(b) = self.bufs.get(self.front) { self.tell(b.fb); } }
    /// All others that are used: a copy of the first, or a picture of their own. The rest is dark.
    fn rest(&mut self) {
        if self.bare || self.blind || self.all.is_empty() { return; } self.clear(); let here = (self.fd, self.plug.conn); let (l, copy) = beside::used(self.all.clone(), &self.how.how, &self.how.first, self.how.lid); let first = l.first().map(|p| (p.fd, p.conn)); let alone = !copy && !l.iter().any(|p| (p.fd, p.conn) == here); let l: Vec<Plug> = l.into_iter().filter(|p| (p.fd, p.conn) != here).collect();
        for p in &self.all { if (p.fd, p.conn) != here && !l.iter().any(|q| (q.fd, q.conn) == (p.fd, p.conn)) { beside::off(p); } } if copy { self.dim = false; return self.mirror(l); }
        for p in l { let first = first == Some((p.fd, p.conn)); let want = Some(&self.want).filter(|w| first && !w.is_empty()).or(self.how.modes.get(&p.id)).and_then(|m| asked(m)); let no = 100 + self.beside.len() as u64; let s = Beside::new(self.fd, p, want, no, self.cw, &|w, h| self.plain(w, h)); self.beside.extend(s); }
        self.seat = first.filter(|f| *f != here).and_then(|f| self.beside.iter().position(|s| (s.plug.fd, s.plug.conn) == f)); let was = self.dim; self.dim = alone && self.seat.is_some(); if let Some(s) = self.seat { crate::log(&format!("screen: the desktop is on {}{}", self.beside[s].plug.name, if self.dim { ", ours is dark" } else { "" })); } if self.dim { self.black(); } else if was { let all = irect(0, 0, self.mode.hd as i32, self.mode.vd as i32); for b in &mut self.bufs { b.pend.add(all); } }
    }
    /// The colours of all screens as the settings want them. Sockets that are used for the first time are asked what they can do.
    pub fn tint(&mut self, want: &std::collections::BTreeMap<String, crate::conf::Tint>) {
        if self.blind || self.bare || safe() { return; } let l: Vec<(Plug, bool)> = std::iter::once((self.plug.clone(), self.glow.is_some())).chain(self.others.iter().map(|o| (o.0.clone(), false))).chain(self.beside.iter().map(|s| (s.plug.clone(), false))).collect(); self.tints.retain(|t| l.iter().any(|p| (p.0.fd, p.0.conn, p.0.crtc) == (t.0, t.1, t.2)));
        for (p, hdr) in l { let i = self.tints.iter().position(|t| (t.0, t.1, t.2) == (p.fd, p.conn, p.crtc)).unwrap_or_else(|| { let k = tint::Knobs::of(&p); self.tints.push((p.fd, p.conn, p.crtc, k, None, hdr)); self.tints.len() - 1 }); let t = &mut self.tints[i]; let w = want.get(&p.id).cloned().unwrap_or_default(); if t.4.as_ref() == Some(&w) && t.5 == hdr { continue; } let old = if t.5 == hdr { t.4.as_ref() } else { None }; t.3.apply(&p, &w, old, hdr); (t.4, t.5) = (Some(w), hdr); }
    }
    pub fn found(&self) -> Vec<crate::heads::Found> { self.sinks().into_iter().map(|k| k.map_or_else(|| beside::found(&self.plug, &self.mode), |k| self.beside[k].found())).collect() }
    pub fn fds(&self) -> &[i32] { &self.more }
    /// For the settings: everything that is plugged in.
    pub fn say(&self) -> serde_json::Value {
        let head = { let p = self.head().0; (p.fd, p.conn) }; serde_json::json!(self.all.iter().map(|p| { let main = (p.fd, p.conn) == head; let m = if (p.fd, p.conn) == (self.fd, self.plug.conn) { Some(self.mode).filter(|_| !self.dim) } else { self.beside.iter().find(|s| (s.plug.fd, s.plug.conn) == (p.fd, p.conn)).map(|s| s.mode).or(self.others.iter().find(|o| (o.0.fd, o.0.conn) == (p.fd, p.conn)).map(|o| o.2)) }; let mut l: Vec<[u32; 3]> = vec![]; for m in p.modes.iter().filter(|m| m.flags & 0x10 == 0 && m.vd >= 600) { let x = [m.hd as u32, m.vd as u32, m.hz]; if !l.contains(&x) { l.push(x); } } l.sort_by_key(|m| std::cmp::Reverse((m[0] * m[1], m[2]))); serde_json::json!({ "id": p.id, "name": p.name, "inner": p.inner, "main": main, "tint": self.tints.iter().find(|t| (t.0, t.1) == (p.fd, p.conn)).map(|t| t.3.say()), "far": p.fd != self.fd, "on": m.is_some(), "w": m.map_or(0, |m| m.hd), "h": m.map_or(0, |m| m.vd), "hz": m.map_or(0, |m| m.hz), "modes": l }) }).collect::<Vec<_>>())
    }
    pub fn show_beside(&mut self, n: usize, i: &Arc<Image>, r: &Region, soft: Option<(&Arc<Image>, i32, i32)>) {
        match self.sinks().get(n) { Some(Some(k)) => self.beside[*k].show(i, r, soft), /* (shown together with the first one, by which we are paced) */ Some(None) => { let mut all = self.mine.take().map_or_else(Region::default, |m| m.1); for x in &r.0 { all.add(*x); } self.mine = Some((i.clone(), all, soft.map(|s| (s.0.clone(), s.1, s.2)))); } None => {} }
    }
    /// Another card says that its pictures have appeared.
    pub fn events_of(&mut self, fd: i32) { let mut b = [0u8; 1024]; loop { let n = unsafe { libc::read(fd, b.as_mut_ptr() as _, 1024) }; if n < 8 { return; } let mut i = 0; while i + 16 <= n as usize { let w = |a: usize| u32::from_ne_bytes(b[a..a + 4].try_into().unwrap()); let (ty, l, who) = (w(i), w(i + 4) as usize, w(i + 8) as usize); if ty == 2 && who >= 100 { if let Some(s) = self.beside.get_mut(who - 100) { s.landed(); } } i += l.max(8); } } }
    pub fn sleep(&mut self, off: bool) { if off == self.off || self.blind { return; } self.off = off; for p in std::iter::once(&self.plug).chain(self.others.iter().map(|o| &o.0)).chain(self.beside.iter().map(|s| &s.plug)) { if p.dpms != 0 { let mut s = SetProp { val: if off { 3 } else { 0 }, prop: p.dpms, conn: p.conn }; ctl(p.fd, 0xab, &mut s); } } }
    /// After the machine slept the mode may be gone, and what lay in the memory of the card. false: the card is not ready for it yet.
    pub fn again(&mut self) -> bool { if self.blind { return true; } self.lost = false; let m = self.mode; if !self.set(m) { self.lost = true; self.flying = false; return false; } self.rest(); true }
    /// Is the picture under way overdue? true: from now on nothing is asked of the card any more. The picture goes
    /// into all of its memory, so that it is seen whichever part the card shows.
    pub fn late(&mut self) -> bool { if self.blind || !self.flying || now() - self.flew < PATIENCE[(self.came > 0) as usize] { return false; } if now() < self.soft { self.lost = true; self.flying = false; self.ready = None; return true; } self.give_up(&format!("a picture has not appeared for {:.1} s ({} have)", now() - self.flew, self.came)); true }
    fn give_up(&mut self, why: &str) { if self.blind { return; } crate::log(&format!("screen: {why}; pictures go straight into its memory")); self.blind = true; self.flying = false; self.ready = None; self.shown = None; let all = irect(0, 0, self.mode.hd as i32, self.mode.vd as i32); for b in &mut self.bufs { b.pend.add(all); } }
    /// Nothing is asked of the card: each of its parts gets the same picture.
    fn show_blind(&mut self, i: &Arc<Image>, r: &Region, soft: Option<(&Arc<Image>, i32, i32)>) {
        if let (Some(o), Some(b)) = (&self.odd, self.bufs.first_mut()) { for x in &r.0 { b.pend.add(*x); } let mut p = b.pend.clone(); if let Some((c, x, y)) = soft { p.add(irect(x, y, x + c.w, y + c.h)); } b.fill(i, soft); o.show(b, &p); self.flip_at = now(); return; }
        for b in &mut self.bufs { for x in &r.0 { b.pend.add(*x); } b.fill(i, soft); } for (_, b, m) in &self.others { b.fit(i, r, m); } self.flip_at = now();
        // (the card of a virtual machine shows a copy, and has to be told)
        if self.deaf { self.tell(self.bufs[self.front].fb); }
    }
    pub fn show(&mut self, i: &Arc<Image>, r: &Region, soft: Option<(&Arc<Image>, i32, i32)>) {
        let Some(k) = self.seat else { return self.hand_over(i, r, soft) }; self.beside[k].show(i, r, soft); let at = (self.mode.hd as i32, self.mode.vd as i32);
        // (ours gets one each time, so that it says when the next is due)
        match self.mine.take().filter(|m| !self.dim && (m.0.w, m.0.h) == at) { Some((i, mut r, soft)) => { if r.0.is_empty() { r.add(irect(0, 0, 1, 1)); } self.hand_over(&i, &r, soft.as_ref().map(|s| (&s.0, s.1, s.2))); self.mine = Some((i, Region::default(), soft)); } None => self.beat() }
    }
    /// The card is to say once more that a picture has appeared, although there is no new one.
    fn beat(&mut self) { if self.blind || !self.flips || self.bufs.len() < 2 { self.flip_at = now(); return; } if self.flying { return; } let k = (0..self.bufs.len()).find(|k| *k != self.front && *k != self.seen).unwrap_or(0); self.flip(k); }
    fn hand_over(&mut self, i: &Arc<Image>, r: &Region, soft: Option<(&Arc<Image>, i32, i32)>) {
        if self.blind { return self.show_blind(i, r, soft); } let from = now(); self.offer(i, r, soft); let t = now() - from; self.stuck = if t > STUCK && now() > self.soft { self.stuck + 1 } else { 0 }; if self.stuck > 1 { self.give_up(&format!("the card took {t:.1} s for a picture")); }
    }
    /// There is something new in this memory. A driver that keeps a copy and does not know the request for it
    /// makes one when it is to show the same memory again. false: it is still busy with the last one.
    fn tell(&self, fb: u32) -> bool {
        let mut d = Dirty { fb, ..Default::default() }; if ctl(self.fd, 0xb1, &mut d) { return true; } for _ in 0..50 { let mut f = Flip { crtc: self.plug.crtc, fb, ..Default::default() }; if ctl(self.fd, 0xb0, &mut f) { return true; } if std::io::Error::last_os_error().raw_os_error() != Some(libc::EBUSY) { return true; } std::thread::sleep(std::time::Duration::from_millis(2)); } false
    }
    fn offer(&mut self, i: &Arc<Image>, r: &Region, soft: Option<(&Arc<Image>, i32, i32)>) {
        for b in &mut self.bufs { for x in &r.0 { b.pend.add(*x); } } let k = (0..self.bufs.len()).find(|k| *k != self.front && *k != self.seen && self.ready != Some(*k)).unwrap_or(0); let far = self.bufs[k].fill(i, soft);
        if self.bufs.len() > 1 && self.flips { if self.flying { self.ready = Some(k); } else { self.flip(k); } }
        else { if !self.tell(self.bufs[0].fb) { self.give_up("the card does not take the picture"); } self.flip_at = now(); }
        for (p, b, m) in &self.others { if far && b.paint(i, r, None) { continue; } b.fit(i, r, m); let mut d = Dirty { fb: b.fb, ..Default::default() }; ctl(p.fd, 0xb1, &mut d); }
    }
    fn flip(&mut self, k: usize) {
        let mut f = Flip { crtc: self.plug.crtc, fb: self.bufs[k].fb, flags: 1, data: 1, ..Default::default() }; if ctl(self.fd, 0xb0, &mut f) { self.coming = None; self.front = k; self.flying = true; self.flew = now(); return; }
        let mut c = self.plug.conn; let mut q: Crtc = unsafe { std::mem::zeroed() }; q.conns = &mut c as *mut u32 as u64; q.n = 1; q.id = self.plug.crtc; q.fb = self.bufs[k].fb; q.valid = 1; q.mode = self.mode; if ctl(self.fd, 0xa2, &mut q) { self.front = k; self.seen = k; self.quick = 0; (self.guest, self.coming) = (None, None); } else { self.lost = true; } self.flip_at = now();
    }
    /// The whole screen is one program's: the card shows what that one drew, and nobody copies it. false: it is to be drawn.
    pub fn lend(&mut self, d: &Rc<Done>, pq: bool) -> bool {
        use crate::egl::*; if pq != self.glow.is_some() { return false; } let mark = d.planes[0].3 ^ if pq { d.four as u64 } else { 0 };
        if !self.paced() || self.deaf || self.flying || self.off || !self.others.is_empty() || !self.beside.is_empty() || !self.hw || (d.w, d.h) != self.size() || !(if pq { matches!(d.four, XR30 | AR30 | XB30 | AB30) } else { matches!(d.four, XR24 | AR24) }) || self.never.contains(&mark) || now() < self.later { return false; }
        if d.fb.get().0 == 0 { d.fb.set((frame(self.fd, d), self.fd)); } let id = d.fb.get().0; let mut f = Flip { crtc: self.plug.crtc, fb: id, flags: 1, data: 1, ..Default::default() };
        if id < 2 || !ctl(self.fd, 0xb0, &mut f) { crate::log(&format!("screen: a program's picture cannot be shown as it is (order {:#x}): {}", d.planes[0].3, std::io::Error::last_os_error())); self.never.push(mark); self.later = now() + 2.0; return false; }
        if self.guest.is_none() && self.coming.is_none() { crate::log("screen: one program has all of it"); } self.coming = Some(Guest::new(d)); self.flying = true; self.flew = now(); true
    }
    /// A film with HDR has the whole screen, but the card does not show its memory as it is: it is copied, and its light stays.
    pub fn straight(&mut self, i: &Arc<Image>) -> bool {
        if self.glow.is_none() || !self.paced() || self.flying || self.off || (i.w, i.h) != self.size() { return false; } let all = irect(0, 0, i.w, i.h); let Some(k) = (0..self.bufs.len()).find(|k| *k != self.front && *k != self.seen && self.ready != Some(*k)) else { return false }; let b = &mut self.bufs[k];
        let Some(far) = &b.far else { return false }; if !gfx::gl::light(far, i, gfx::rect(0.0, 0.0, i.w as f32, i.h as f32), &Region(vec![all]), gfx::gl::Light::Same, false) { return false; } gfx::gl::done(false); b.pend = Region(vec![all]); self.flip(k); true
    }
    /// Pictures appear by themselves, one for each time the panel shows one: that is what paces us.
    pub fn paced(&self) -> bool { self.bufs.len() > 1 && self.flips && !self.blind }
    /// The number of the picture that was handed over last, if it will be said when it appears.
    pub fn turn(&self) -> Option<u32> { (self.paced() && self.flying && !self.deaf).then(|| self.came.saturating_add(1 + self.ready.is_some() as u32)) }
    /// Is there a place for another picture although one is under way?
    pub fn room(&self) -> bool { !self.blind && self.guest.is_none() && self.coming.is_none() && !self.off && self.bufs.len() > 2 && self.ready.is_none() && { let t = now(); t < self.ahead || t - self.flew > self.period() * 1.1 } }
    /// How long until there may be, if nothing appears before.
    pub fn next_room(&self, t: f64) -> f64 { if self.bufs.len() > 2 && self.ready.is_none() && self.guest.is_none() && self.coming.is_none() { (self.flew + self.period() * 1.1 - t).clamp(0.001, 0.25) } else { 0.25 } }
    /// It appeared; a picture that took longer than the panel shows one means that the card has a lot to do.
    fn landed(&mut self) {
        let per = self.period(); let t = now(); if self.came > 2 && self.flip_at - self.flew > per * 1.08 { if t > self.ahead { self.spell = if t - self.ahead < 3.0 { (self.spell * 2.0).min(30.0) } else { 1.0 }; } self.ahead = self.ahead.max(t + self.spell); }
        self.flying = false; self.seen = self.front; self.guest = self.coming.as_ref().map(|g| Guest::new(&g.0)); if let Some(k) = self.ready.take() { if self.blind { return; } self.flip(k); }
    }
    /// What the card says about itself: has the new picture appeared?
    pub fn events(&mut self) { let mut b = [0u8; 1024]; loop { let n = unsafe { libc::read(self.fd, b.as_mut_ptr() as _, 1024) }; if n < 8 { break; } let mut i = 0; while i + 8 <= n as usize { let ty = u32::from_ne_bytes(b[i..i + 4].try_into().unwrap()); let l = u32::from_ne_bytes(b[i + 4..i + 8].try_into().unwrap()) as usize; let who = u64::from_ne_bytes(b[i + 8..i + 16].try_into().unwrap()); if ty == 2 && who >= 100 { if let Some(s) = self.beside.get_mut(who as usize - 100) { s.landed(); } } else if ty == 2 && l >= 24 && !self.deaf { self.came = self.came.saturating_add(1); if self.blind { crate::log("screen: pictures appear again"); self.blind = false; let all = irect(0, 0, self.mode.hd as i32, self.mode.vd as i32); for b in &mut self.bufs { b.pend.add(all); } } let s = u32::from_ne_bytes(b[i + 16..i + 20].try_into().unwrap()) as f64; let u = u32::from_ne_bytes(b[i + 20..i + 24].try_into().unwrap()) as f64; let t = s + u * 1e-6; let was = self.flip_at; self.flip_at = if (now() - t).abs() < 0.2 { t } else { now() }; if self.quick < 12 { self.quick = if self.flip_at - was < self.period() * 0.6 { self.quick + 1 } else { self.quick.saturating_sub(1) }; if self.quick == 12 { crate::log("screen: this card does not wait for the panel; the clock paces the pictures"); } } if l >= 28 && i + 28 <= n as usize { self.seq = u32::from_ne_bytes(b[i + 24..i + 28].try_into().unwrap()); } self.landed(); } i += l.max(8); } } }
    /// The pointer; false: it has to be drawn by hand.
    pub fn pointer(&mut self, i: &Arc<Image>, hot: (i32, i32), x: i32, y: i32, on: usize) -> bool {
        let to = if on == 0 { self.seat } else { let Some(k) = self.sinks().get(on - 1).copied() else { return true }; k }; for (k, s) in self.beside.iter_mut().enumerate() { if Some(k) != to { s.unpoint(); } } if !self.hw || self.blind { return false; }
        if let Some(to) = to { if i.w > self.cw as i32 || i.h > self.cw as i32 { self.hide(); return false; } if self.shown.take().is_some() { let mut c = Cur { flags: 1, crtc: self.plug.crtc, ..Default::default() }; ctl(self.fd, 0xa3, &mut c); } let Some(b) = &self.cur else { return false }; let Some(s) = self.beside.get_mut(to) else { return true }; if self.drew != i.id { beside::draw_cursor(b, i, self.cw, None); self.drew = i.id; } return s.pointer(b, i, x - hot.0, y - hot.1, self.cw); } if i.w > self.cw as i32 || i.h > self.cw as i32 { self.hide(); return false; } let Some(b) = &self.cur else { return false }; let (px, py) = (x - hot.0, y - hot.1); let old = self.shown;
        if old.is_none_or(|o| o.0 != i.id) { beside::draw_cursor(b, i, self.cw, self.glow); let mut c = Cur { flags: 3, crtc: self.plug.crtc, x: px, y: py, w: self.cw, h: self.cw, handle: b.handle }; if !ctl(self.fd, 0xa3, &mut c) { self.hw = false; let mut c = Cur { flags: 1, crtc: self.plug.crtc, ..Default::default() }; ctl(self.fd, 0xa3, &mut c); return false; } }
        else if old != Some((i.id, px, py)) { let mut c = Cur { flags: 2, crtc: self.plug.crtc, x: px, y: py, ..Default::default() }; ctl(self.fd, 0xa3, &mut c); } self.drew = if self.glow.is_none() { i.id } else { 0 }; self.shown = Some((i.id, px, py)); true
    }
    pub fn hide(&mut self) { for s in &mut self.beside { s.unpoint(); } if self.shown.take().is_some() && !self.blind { let mut c = Cur { flags: 1, crtc: self.plug.crtc, ..Default::default() }; ctl(self.fd, 0xa3, &mut c); } }
}
impl Drop for Screen { fn drop(&mut self) { self.tint(&Default::default()); self.hide(); if self.glow.is_some() && !self.blind { self.words(false); } if let Some(mut c) = self.saved.take().filter(|_| !self.blind) { let mut n = self.plug.conn; c.conns = &mut n as *mut u32 as u64; c.n = 1; ctl(self.fd, 0xa2, &mut c); } unsafe { libc::ioctl(self.fd, ioc(0, b'd', 0x1f, 0) as _); } } }

// ---- hands
struct Hands { devs: Devs, names: Vec<(i32, String)>, watch: i32 }
/// The keys and buttons of a device that are down now (EVIOCGKEY).
fn down(fd: i32) -> Option<[u8; 96]> { let mut b = [0u8; 96]; (unsafe { libc::ioctl(fd, ioc(2, b'E', 0x18, 96) as _, b.as_mut_ptr()) } >= 0).then_some(b) }
fn bits(fd: i32, ty: u8, n: usize) -> Vec<u8> { let mut b = vec![0u8; n]; unsafe { libc::ioctl(fd, ioc(2, b'E', 0x20 + ty as u64, n) as _, b.as_mut_ptr()); } b }
fn has(b: &[u8], n: usize) -> bool { b.get(n / 8).is_some_and(|x| x >> (n % 8) & 1 != 0) }
fn axis(fd: i32, a: u64) -> Axis { let mut v = [0i32; 6]; unsafe { libc::ioctl(fd, ioc(2, b'E', 0x40 + a, 24) as _, v.as_mut_ptr()); } Axis { min: v[1] as f32, max: v[2] as f32, res: v[5] as f32, now: v[0] as f32 } }
impl Hands {
    fn new() -> Hands { let watch = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) }; let p = CString::new("/dev/input").unwrap(); unsafe { libc::inotify_add_watch(watch, p.as_ptr(), libc::IN_CREATE | libc::IN_ATTRIB | libc::IN_DELETE); } let mut h = Hands { devs: Devs::new(), names: vec![], watch }; h.scan(); h }
    fn scan(&mut self) {
        for e in std::fs::read_dir("/dev/input").into_iter().flatten().flatten() { let n = e.file_name().to_string_lossy().into_owned(); if !n.starts_with("event") || self.names.iter().any(|x| x.1 == n) { continue; } let mut fd = open(&format!("/dev/input/{n}"), libc::O_RDWR | libc::O_NONBLOCK); if fd < 0 { fd = open(&format!("/dev/input/{n}"), libc::O_RDONLY | libc::O_NONBLOCK); } if fd < 0 { fd = lent(&n); } if fd < 0 { continue; }
            let (ev, key, rel, abs) = (bits(fd, 0, 4), bits(fd, 1, 96), bits(fd, 2, 2), bits(fd, 3, 8)); let mut prop = [0u8; 4]; unsafe { libc::ioctl(fd, ioc(2, b'E', 0x09, 4) as _, prop.as_mut_ptr()); }
            let mt = has(&abs, 0x35) && has(&abs, 0x36); let kind = if has(&ev, 3) && mt && !has(&prop, 1) && (has(&key, 0x145) || has(&prop, 0)) { Kind::Pad } else if has(&ev, 3) && (mt || has(&abs, 0) && has(&abs, 1)) && (has(&key, 0x14a) || has(&key, 0x110)) && !has(&key, 0x130) { if has(&prop, 1) || mt { Kind::Screen } else { Kind::Tablet } } else if has(&ev, 2) && has(&rel, 0) && has(&rel, 1) { Kind::Mouse } else if has(&ev, 1) || has(&ev, 5) { Kind::Keys } else { unsafe { libc::close(fd); } continue };
            let (x, y) = if mt { (axis(fd, 0x35), axis(fd, 0x36)) } else if has(&ev, 3) { (axis(fd, 0), axis(fd, 1)) } else { Default::default() }; let mut c = libc::CLOCK_MONOTONIC; unsafe { libc::ioctl(fd, ioc(1, b'E', 0xa0, 4) as _, &mut c); } crate::log(&format!("{n}: {kind:?}")); self.devs.insert(fd, Dev::new(kind, x, y)); self.names.push((fd, n)); }
    }
    /// Is the lid open, as the switch says now? (What it said while the machine slept does not always arrive.)
    fn open(&self) -> bool { let mut any = false; for (fd, d) in &self.devs { if d.kind != Kind::Keys || !has(&bits(*fd, 5, 8), 0) { continue; } let mut b = [0u8; 8]; if unsafe { libc::ioctl(*fd, ioc(2, b'E', 0x1b, 8) as _, b.as_mut_ptr()) } < 0 { continue; } if b[0] & 1 != 0 { return false; } any = true; } any }
    fn drop(&mut self, fd: i32) { unsafe { libc::close(fd); } self.devs.remove(&fd); self.names.retain(|n| n.0 != fd); }
    fn lights(&self, caps: bool, num: bool) { for (fd, d) in &self.devs { if d.kind != Kind::Keys { continue; } let mut b = [0u8; 72]; for (i, (c, v)) in [(1u16, caps), (0, num)].iter().enumerate() { let o = i * 24; b[o + 16..o + 18].copy_from_slice(&17u16.to_ne_bytes()); b[o + 18..o + 20].copy_from_slice(&c.to_ne_bytes()); b[o + 20..o + 24].copy_from_slice(&(*v as i32).to_ne_bytes()); } unsafe { libc::write(*fd, b.as_ptr() as _, 72); } } }
}

/// Only the helper may open the keyboard; it hands it to the desktop.
fn lent(n: &str) -> i32 {
    use std::io::Write; use std::os::fd::AsRawFd; let Ok(mut s) = std::os::unix::net::UnixStream::connect("/run/astrad.sock") else { return -1 }; let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(2))); if writeln!(s, "{{\"do\":\"hand\",\"with\":\"{n}\"}}").is_err() { return -1; }
    let mut b = [0u8; 1]; let mut iov = libc::iovec { iov_base: b.as_mut_ptr() as _, iov_len: 1 }; let mut c = [0u64; 4]; unsafe { let mut m: libc::msghdr = std::mem::zeroed(); m.msg_iov = &mut iov; m.msg_iovlen = 1; m.msg_control = c.as_mut_ptr() as _; m.msg_controllen = 32; if libc::recvmsg(s.as_raw_fd(), &mut m, libc::MSG_CMSG_CLOEXEC) != 1 || b[0] != b'y' { return -1; } let h = libc::CMSG_FIRSTHDR(&m); if h.is_null() || (*h).cmsg_type != libc::SCM_RIGHTS { return -1; } *(libc::CMSG_DATA(h) as *const i32) }
}
/// The pointer as a picture, and where in it the tip is.

/// The programs and threads that we start from now on are ordinary ones (SCHED_RESET_ON_FORK).
pub fn plain_heirs() { unsafe { let p = libc::syscall(libc::SYS_sched_getscheduler, 0); let mut n = 0i32; if p > 0 && libc::syscall(libc::SYS_sched_getparam, 0, &mut n as *mut i32) == 0 && libc::syscall(libc::SYS_sched_setscheduler, 0, p as i32 | 0x4000_0000, &n as *const i32) != 0 { crate::log(&format!("priority: {}", std::io::Error::last_os_error())); } } }
/// How long the parts of a pass took, the longest of each: when pictures come late the log says why, once in
/// ten seconds at most. `late`: we were to be woken and were not; `serve`: what programs sent; `tick`, `draw`:
/// our own work; `show`: the card. With ASTRA_PACE it says so always.
#[derive(Default)]
struct Pace { from: f64, n: u32, gaps: u32, worst: f64, part: [(f64, f64); 5], always: bool }
const PARTS: [&str; 5] = ["late", "serve", "tick", "draw", "show"];
impl Pace {
    fn add(&mut self, k: usize, s: f64) { let p = &mut self.part[k]; p.0 = p.0.max(s); p.1 += s; }
    /// A picture was shown; `gap`: since the one before, if it was to follow at once.
    fn shown(&mut self, gap: Option<f64>, per: f64, now: f64) {
        self.n += 1; if let Some(g) = gap { if g > per * 1.75 { self.gaps += 1; } self.worst = self.worst.max(g); } if self.from == 0.0 { self.from = now; } if now - self.from < 10.0 { return; }
        if self.always || self.gaps * 12 > self.n && self.gaps > 8 { let l: Vec<String> = PARTS.iter().zip(&self.part).map(|(n, p)| format!("{n} {:.1}/{:.0}", p.0 * 1000.0, p.1 * 1000.0)).collect(); crate::log(&format!("pace: {} pictures in {:.0} s, {} late, the worst {:.0} ms; most/all (ms): {}", self.n, now - self.from, self.gaps, self.worst * 1000.0, l.join(", "))); }
        *self = Pace { from: now, always: self.always, ..Default::default() };
    }
}

/// The kernel says here when a screen was plugged in or out.
fn plug_bell() -> i32 { unsafe { let fd = libc::socket(libc::AF_NETLINK, libc::SOCK_DGRAM | libc::SOCK_NONBLOCK | libc::SOCK_CLOEXEC, 15); if fd < 0 { return -1; } let mut a: libc::sockaddr_nl = std::mem::zeroed(); a.nl_family = libc::AF_NETLINK as _; a.nl_groups = 1; if libc::bind(fd, &a as *const _ as _, std::mem::size_of_val(&a) as _) != 0 { libc::close(fd); return -1; } fd } }
fn rung(fd: i32) -> bool { let mut hit = false; let mut b = [0u8; 4096]; loop { let n = unsafe { libc::recv(fd, b.as_mut_ptr() as _, b.len(), 0) }; if n <= 0 { return hit; } hit |= b[..n as usize].split(|c| *c == 0).any(|w| w == b"SUBSYSTEM=drm"); } }

pub fn run() -> i32 {
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_IGN); } let wake = crate::waker(); gfx::assets::bell(crate::wake); let conf = Conf::load();
    let mut scr = { let t = now(); loop { /* (udev has nothing left to do, so no driver is on its way) */ let late = now() - t > if std::path::Path::new("/run/udev/queue").exists() { 8.0 } else { 1.5 }; if let Some(s) = Screen::open(late) { break s; } if late { if let Some(s) = Screen::bare() { break s; } } if now() - t > 9.0 { crate::log("no screen"); return 3; } std::thread::sleep(std::time::Duration::from_millis(120)); } };
    if !conf.mode.is_empty() { scr.want(&conf.mode); } scr.light(); let grow = |c: &Conf| if c.scale < 0.1 { 1.0 } else { c.scale }; let (w, h) = scr.size(); let mut factor = grow(&conf); let locked = std::env::args().any(|a| a == "--locked"); let mut b = Board::new(w, h, scr.scale() * factor, conf, false); scr.look(&b.conf.mode, true, how(&b)); { let (w, h) = scr.size(); if (w, h) != (b.screen.w, b.screen.h) { b.resize(w, h, scr.scale() * factor); } } b.modes = scr.modes(); if locked && b.setup.is_none() { b.lock_at_start(); } if b.setup.is_none() { crate::models::resume(&b.conf.lang, b.conf.miria, b.conf.miria_voice); }
    if let Err(e) = b.clients.listen() { crate::log(&format!("socket: {e}")); } crate::music::start(); crate::portal::start(); crate::rights::start(); let mut way = crate::way::Server::new(); let mut hands = Hands::new(); let mut sure = 0.0; let mut keys = Keymap::load(&b.conf.keys); let mut layout = b.conf.keys.clone(); let mut rep = Repeat::default(); way.keymap(&keys); tell_beside(&mut scr, &mut b, &mut way, true);
    let mut cur = (ui::Cursor::Wait, crate::cursor::picture(ui::Cursor::Arrow, b.scale, 512)); let mut size = 1.0; let mut turned = 0; let mut last = now(); let mut next = last; let mut again: Option<f64> = None; let mut woke = clock(libc::CLOCK_BOOTTIME) - last; let mut naps = crate::host::naps_had(); let (mut woken, mut mend, mut owes) = (-99.0f64, None::<f64>, None::<(bool, u32, u32)>); let mut napped = last; let mut soft_at: Option<(usize, IRect)> = None; let mut lamps = (false, true); let mut looked = 0.0; let mut slow = 0; let mut moving = true; /* the last pass had nothing to show */ let mut still = false; let mut pace = Pace { always: std::env::var_os("ASTRA_PACE").is_some(), ..Default::default() }; let mut laid = b.conf.screen_lay.clone(); let mut flowing = false; let mut shown = 0.0; let mut lit = crate::egl::on(); let mut most = 96;
    // what the system hears of the screen: `presses`, `typed` and `opened` (the locked screen) mean that somebody sees it
    let (mut told, mut presses, mut typed, mut opened, mut shut) = (scr.bare, 0, 0, false, false);
    crate::log(&format!("{w} x {h}, {} Hz, scale {}", scr.modes().iter().find(|m| m.on).map_or(0, |m| m.hz), b.scale)); say_ready(); b.clients.look(&b.conf, b.theme.dark);
    let bell = plug_bell(); let (mut probe, mut probed, mut hand_at) = (false, now(), now());
    loop {
        // how long there is nothing to do (where the screen does not pace us, the clock does)
        let t = now(); let brake = !scr.paced() || scr.quick > 11; let mut wait = if scr.flying && moving && scr.room() { 0.0 } else if (moving || brake && (b.dirty || b.wet)) && !scr.flying { if still || brake { (last + scr.period() - t).max(0.0) } else { 0.0 } } else if scr.flying { if moving && scr.paced() { scr.next_room(t) } else { 0.25 } } else { 1.0 - (t - last).min(1.0) + 0.001 }; for d in hands.devs.values().filter_map(|d| d.due()).chain(rep.due()).chain(again).chain(mend) { wait = wait.min((d - t).max(0.0)); }
        let mut p: Vec<libc::pollfd> = vec![scr.fd(), wake, hands.watch, bell].into_iter().chain(hands.names.iter().map(|n| n.0)).chain(way.fds()).chain(scr.fds().iter().copied()).map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 }).collect(); let ms = (wait * 1000.0).ceil(); if unsafe { libc::poll(p.as_mut_ptr(), p.len() as _, ms as i32) } == 0 { pace.add(0, (now() - t - ms / 1000.0).max(0.0)); }
        if p[0].revents != 0 { scr.events(); } for q in &p[4..] { if q.revents != 0 && scr.fds().contains(&q.fd) { scr.events_of(q.fd); } } if p[1].revents != 0 { let mut x = [0u8; 256]; while unsafe { libc::read(wake, x.as_mut_ptr() as _, 256) } > 0 {} moving = true; }
        if p[2].revents != 0 { let mut x = [0u8; 4096]; while unsafe { libc::read(hands.watch, x.as_mut_ptr() as _, 4096) } > 0 {} hands.scan(); }
        if p[3].revents != 0 && rung(bell) { probe = true; }
        // hands
        let taste = Taste { speed: b.conf.mouse_speed, flat: b.conf.mouse_flat || way.locked(), tap: b.conf.tap_click, natural: b.conf.natural, corner: b.conf.right_corner }; let mut acts = vec![]; let t = now();
        for q in &p[3..] { if q.revents == 0 || !hands.devs.contains_key(&q.fd) { continue; } let mut x = [0u8; 24 * 64]; loop { let n = unsafe { libc::read(q.fd, x.as_mut_ptr() as _, x.len()) }; if n <= 0 { if n < 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ENODEV) || q.revents & (libc::POLLERR | libc::POLLHUP) != 0 { hands.drop(q.fd); } break; } let Some(d) = hands.devs.get_mut(&q.fd) else { break }; for e in x[..n as usize].chunks_exact(24) { let g = |a: usize| u16::from_ne_bytes([e[a], e[a + 1]]); let v = i32::from_ne_bytes(e[20..24].try_into().unwrap()); let l = |a: usize| i64::from_ne_bytes(e[a..a + 8].try_into().unwrap()) as f64; /* (when it happened, not when we came to read it) */ let at = l(0) + l(8) * 1e-6; let at = if (0.0..1.0).contains(&(t - at)) { at } else { t }; acts.extend(d.event(g(16), g(18), v, at, &taste)); } } }
        // (a key that was let go while nobody read would stay down for ever: whoever holds one is asked about it)
        let ask = t - sure > 0.4; if ask { sure = t; } for (fd, d) in &mut hands.devs { if !(d.lost || ask && !d.held.is_empty()) { continue; } match down(*fd) { Some(k) => { let l = d.settle(&k, t, &taste); if !l.is_empty() { crate::log("hands: a key was let go unseen"); } acts.extend(l); } None => d.lost = false } }
        for d in hands.devs.values_mut() { acts.extend(d.late(t)); } acts.extend(b.hand_acts()); if let Some(c) = rep.take(t) { let k = keys.press(c, true, true); if b.key_for_way().is_none() { b.input(In::Key(k, true)); } else if b.pen.on() { b.pen_key(&k, true); } }
        keys.stick(b.conf.sticky); let lid = acts.iter().rev().find_map(|a| if let Act::Lid(s) = a { Some(*s) } else { None });
        if !acts.is_empty() { hand_at = t; } if !way.locked() { acts = one_way(acts); }
        for a in acts { moving = true; match a {
            Act::Move(x, y) => { let m = b.mouse; let (x, y) = (m[0] + x, m[1] + y); if !way.locks(x - m[0], y - m[1]) { let (x, y) = way.fence().map_or((x, y), |f| (x.clamp(f.x, f.right()), y.clamp(f.y, f.bottom()))); b.input(In::Move(x, y)); } } Act::At(x, y) => { let (x, y) = (x * b.w, y * b.h); b.input(In::Move(x, y)); } Act::In(i) => { let i: In = i.into(); let up = matches!(i, In::Button(_, false)); presses += matches!(i, In::Button(_, true)) as u32; b.input(i); if up { keys.used(); } }
            Act::Key(c, d) => { let k = keys.press(c, d, false); typed += (d && k.text != "") as u32; if d && b.rest.on { b.input(In::Key(k, true)); continue; } rep.press(c, d, keys.repeat_ok(c), t); if d && !matches!(k.name.as_str(), "shift" | "ctrl" | "alt" | "super" | "altgr") && k.text != "" { for x in hands.devs.values_mut() { x.typing(t); } } let grabbed = b.key_for_way().is_some() && !ours(&k) && !(b.dict.on && d && k.name == "escape") && (d || way.holds(c)); let mine = !grabbed; if grabbed && d { if !matches!(k.name.as_str(), "alt" | "shift") { b.pen.other(); } if b.pen_key(&k, true) { continue; } for o in std::mem::take(&mut b.ways) { way.tell(&b, o); } } if mine || matches!(k.name.as_str(), "super" | "alt" | "ctrl" | "shift") { b.input(In::Key(k, d)); } if grabbed { way.key(c, d); } way.mods(&keys); let l = (keys.caps(), keys.num()); if l != lamps { lamps = l; hands.lights(l.0, l.1); b.lock.caps(l.0); } }
            Act::Lid(_) => {}
        } }
        if let Some((x, y)) = way.warp.take() { b.input(In::Move(x, y)); moving = true; }
        opened |= shut && !b.lock.on; shut = b.lock.on;
        // (as it is now: a lid that was shut and opened while the machine slept is open)
        if let Some(shut) = lid { b.lid(shut); } let s = keys.stuck(); if b.eyes.stuck != s { b.eyes.stuck = s; b.dirty = true; moving = true; }
        if b.conf.keys != layout { layout = b.conf.keys.clone(); let n = Keymap::load(&layout); keys = { let mut n = n; n.carry(&keys); n }; way.keymap(&keys); }
        // the machine slept
        // (seen by the clock that went on meanwhile, or, where all clocks did, by the kernel's count)
        let ahead = clock(libc::CLOCK_BOOTTIME) - now(); let mut slept = ahead - woke > 1.0; if slept { woke = ahead; } if t - napped > 0.4 || slept { napped = t; let n = crate::host::naps_had(); if n != naps { naps = n; slept |= t - woken > 2.0; } }
        if slept { crate::log("awake again"); woken = now(); scr.soft = woken + 25.0; mend = Some(woken); probe = true; keys.clear(); rep.stop(); if hands.open() { b.lid(false); } b.woken(); b.link_wake(); b.host.look(); owes = Some((b.lock.on, presses, typed)); moving = true; }
        // the card may need a while until it takes pictures again, and NVIDIA's driver forgets the first
        if mend.is_none() && scr.lost && t < scr.soft { mend = Some(t + 0.3); } if mend.is_some_and(|m| t >= m) { mend = if !scr.again() { (t < scr.soft).then_some(t + 0.4) } else if t - woken < 1.0 && std::path::Path::new("/proc/driver/nvidia").exists() { Some(woken + 2.5) } else { None }; b.dirty = true; moving = true; }
        // somebody works at it: it did wake up (astrad/src/sleep.rs)
        if owes.is_some_and(|(shut, p, k)| !b.lock.on && (shut || presses - p >= 3 || typed - k >= 6)) { owes = None; std::thread::spawn(|| { let _ = crate::host::root("woken", serde_json::Value::Null); }); }
        if std::mem::take(&mut b.plugs_new) { looked = -9.0; } if probe || t - looked > 3.0 { looked = t; if b.rest.shut() && hands.open() { b.lid(false); moving = true; } way.rest(); let m = resident(); if m > most + most / 4 { most = m; let (n, z) = gfx::gl::held(); crate::log(&format!("memory: {m} MB, {} windows; on the card {n} pictures, {} MB, the largest {:?}", b.wins.len(), z >> 20, gfx::gl::largest(6))); } /* (a card whose sockets do not say when something is plugged in is asked while nobody is there to see that it takes a moment) */ if bell < 0 || t - hand_at > 20.0 && !flowing && t - probed > 60.0 { probe = true; } if probe { probed = t; } /* (a driver has come after all: it has the screen now, and the desktop starts anew on it) */ if scr.bare && Screen::card() { crate::log("a graphics card shows pictures now"); return 3; } let how = how(&b); let other = how != scr.how; let lay = b.conf.screen_lay != laid; if lay { laid = b.conf.screen_lay.clone(); } let n = scr.all.len(); if scr.look(&b.conf.mode, std::mem::take(&mut probe), how) { let (w, h) = scr.size(); b.resize(w, h, scr.scale() * factor); b.modes = scr.modes(); cur.0 = ui::Cursor::Wait; way.screen(&b); moving = true; } if other || lay || n != scr.all.len() || b.sides.len() != scr.beside.len() || scr.found().iter().ne(b.sides.iter().map(|s| &s.found)) { tell_beside(&mut scr, &mut b, &mut way, lay); cur.0 = ui::Cursor::Wait; b.dirty = true; moving = true; } }
        let lamp = scr.lamp(); if b.lamp != lamp { b.lamp = lamp; crate::egl::DEEP.store(lamp.is_some(), std::sync::atomic::Ordering::Relaxed); } if std::mem::take(&mut b.tint_new) || scr.tints.first().is_some_and(|t| t.5 != scr.glow.is_some()) { scr.tint(&b.conf.screen_tint); } let light = b.hdr.then(|| crate::hdr::white(b.conf.hdr_white)).filter(|_| lamp.is_some()); if light != scr.glow && !scr.flying { scr.shine(light); cur.0 = ui::Cursor::Wait; b.dirty = true; b.stale = true; way.light(scr.glow.and(lamp)); crate::hdr::ON.store(scr.glow.is_some(), std::sync::atomic::Ordering::Relaxed); moving = true; }
        if way.per != scr.period() { way.per = scr.period(); way.screen(&b); } way.appeared(scr.came, scr.flying, scr.flip_at, scr.seq); way.pen(b.pen.on()); b.pen.way = way.pen_spot();
        let t0 = now(); moving |= way.serve(&mut b); for o in std::mem::take(&mut b.ways) { way.tell(&b, o); } pace.add(1, now() - t0);
        if let Some(d) = b.display.take() { let g = |k: &str| d[k].as_i64().unwrap_or(0) as i32; if match d["mode"].as_str() { Some(m) => scr.want(m), None => scr.choose(g("w"), g("h"), g("hz") as u32) } { let (w, h) = scr.size(); b.resize(w, h, scr.scale() * factor); b.modes = scr.modes(); cur.0 = ui::Cursor::Wait; way.screen(&b); } } if (grow(&b.conf) - factor).abs() > 0.01 { factor = grow(&b.conf); let (w, h) = scr.size(); b.resize(w, h, scr.scale() * factor); cur.0 = ui::Cursor::Wait; way.screen(&b); }
        // the pointer follows the hand at once, whatever else is being drawn
        let dark = b.rest.dark() && !scr.flying; scr.sleep(dark); if dark { if t - last > 0.9 { b.pass((t - last) as f32); b.tick(0.001); last = t; } /* (the dark is counted here: counted once more with the first picture after it, it would be a reason to go dark again at once. And nothing that was to come soon keeps us awake) */ (next, again, moving) = (last, None, false); continue; }
        let pic = if b.saver.on || b.rest.on { Some((Image::new(0, 0), (0, 0))) } else { way.cursor(&b) }; let kind = b.cursor; let z = b.pointer_size(); let turn = crate::cursor::TURN.load(std::sync::atomic::Ordering::Relaxed); if (cur.0 != kind || size != z || turned != turn) && pic.is_none() { turned = turn; size = z; cur = (kind, crate::cursor::picture(kind, b.scale * z, 512)); } let (img, hot) = pic.unwrap_or_else(|| cur.1.clone()); let on = b.heads().iter().position(|h| h.has(b.mouse[0], b.mouse[1])).unwrap_or(0); let o = b.heads()[on]; let (mx, my) = (((b.mouse[0] - o.x) * b.scale) as i32, ((b.mouse[1] - o.y) * b.scale) as i32); if (b.reel_on() || b.casts()) && b.shot.hand.as_ref().is_none_or(|h| h.0.id != img.id) { b.shot.hand = Some((img.clone(), hot)); } let hidden = img.w == 0; if hidden { scr.hide(); } let hw = hidden || scr.pointer(&img, hot, mx, my, on); let mut region = Region::default(); let mut need = false;
        if !hw { let r = irect(mx - hot.0, my - hot.1, mx - hot.0 + img.w, my - hot.1 + img.h); if soft_at != Some((on, r)) { let old = soft_at.replace((on, r)); for (h, q) in old.into_iter().chain([(on, r)]) { if h == 0 { region.add(q); } else if let Some(s) = b.sides.get_mut(h - 1) { s.news.add(q); } } need = true; } } else if let Some((h, o)) = soft_at.take() { if h == 0 { region.add(o); } else if let Some(s) = b.sides.get_mut(h - 1) { s.news.add(o); } need = true; }
        if scr.flying && !scr.late() && !(scr.room() && (moving || need || b.dirty || b.wet)) { continue; }
        // (a card that has never shown a picture of ours is not to draw one either, and at the next start its driver stays away)
        if scr.blind && !told { told = true; b.modes = scr.modes(); /* (nor is it to try HDR again) */ if b.conf.hdr { b.conf.hdr = false; b.hdr = false; b.conf.save(); } if scr.came == 0 { crate::egl::LAME.store(true, std::sync::atomic::Ordering::Relaxed); if lit { crate::egl::stop(); } tell_screen("bad"); } }
        if !told && scr.came >= 60 && (presses >= 5 || typed >= 12 || opened) { told = true; tell_screen("good"); } if lit && !crate::egl::on() { lit = false; unlit(&mut scr, &mut b, &mut way); }
        // light: one picture for each time the panel shows one
        let t = now(); let news = b.dirty || b.wet; if (still && !news || brake) && t < last + scr.period() - 0.0005 && !need { continue; } if !moving && !need && !news && t - last < 1.0 && again.is_none_or(|a| t < a) { continue; } let per = scr.period(); let when = (scr.flip_at + if scr.flying { 2.0 * per } else { per }).max(t); let mut dt = when - next; next = when; if dt > 0.05 || dt <= 0.0 { let rest = (dt - per).max(0.0); b.pass(rest as f32); dt = per; } last = t;
        still = true; let asked = moving; ui::soon(); let t0 = now(); moving = b.tick(dt as f32); pace.add(2, now() - t0); let lent = !need && lit && b.sole().and_then(|t| way.memory(t)).is_some_and(|(d, p)| scr.lend(&d, p.is_some()) || p.is_some_and(|p| scr.straight(&p))); again = Some(ui::soon()).filter(|s| *s < 1.0).map(|s| t + s as f64); for o in std::mem::take(&mut b.ways) { way.tell(&b, o); } if lent { b.passed(); still = false; let e = now(); pace.shown(flowing.then(|| e - shown), per, e); shown = e; way.drawn(&b, scr.turn()); } else if b.dirty || b.wet || need { crate::egl::hold(); if b.dirty || b.wet { let t0 = now(); for r in b.frame().0 { region.add(r); } let ms = (now() - t0) * 1000.0; pace.add(3, ms / 1000.0); if ms > per * 1000.0 { slow += 1; if slow % 240 == 1 { crate::log(&format!("slow picture: {ms:.1} ms")); } } } let hand = (!hw).then_some((&img, mx - hot.0, my - hot.1)); let soft = hand.filter(|_| on == 0); for n in 0..b.sides.len() { let r = std::mem::take(&mut b.sides[n].news); if r.0.is_empty() { continue; } scr.show_beside(n, &b.sides[n].img, &r, hand.filter(|_| on == n + 1)); /* (the first one paces us, also when nothing on it is new) */ if region.0.is_empty() { region.add(irect(0, 0, 1, 1)); } } if !region.0.is_empty() { let t0 = now(); scr.show(&b.screen, &region, soft); still = false; let e = now(); pace.add(4, e - t0); pace.shown(flowing.then(|| e - shown), per, e); shown = e; } crate::egl::free(); way.drawn(&b, scr.turn().filter(|_| !still)); } else if moving || asked { /* (a program may wait to be told when to draw its next picture without a new one now) */ way.drawn(&b, None); } if lit && !crate::egl::on() { lit = false; unlit(&mut scr, &mut b, &mut way); } flowing = moving && !still;
        if b.quit { break; }
    }
    0
}
/// The card draws no more: what lies in its memory is made anew.
fn unlit(scr: &mut Screen, b: &mut Board, way: &mut crate::way::Server) { scr.dark(); b.anew(); way.lost(); }
/// "good": somebody works at this screen; "bad": it never said that it shows our pictures. The system
/// remembers it for the driver that was started for this card.
fn tell_screen(how: &'static str) { crate::log(&format!("screen: {how}")); std::thread::spawn(move || if let Err(e) = crate::host::root("screen", how.into()) { crate::log(&format!("screen: {e}")); }); }
/// How many megabytes of us are in memory.
fn resident() -> usize { std::fs::read_to_string("/proc/self/statm").ok().and_then(|s| s.split_whitespace().nth(1)?.parse::<usize>().ok()).map_or(0, |n| n / 256) }
/// Keys the system keeps for itself, even while another program has the rest.
fn ours(k: &ui::Key) -> bool { let sup = k.cmd && !k.ctrl; sup || k.name == "super" || k.alt && matches!(k.name.as_str(), "tab" | "f4" | "space") || matches!(k.name.as_str(), "volup" | "voldown" | "mute" | "micmute" | "lightup" | "lightdown" | "kbdup" | "kbddown" | "kbdlight" | "playpause" | "next" | "prev" | "power" | "sleep" | "print" | "airplane" | "display" | "touchpad" | "dictate" | "assistant" | "lock") || k.cmd && k.shift && matches!(k.name.as_str(), "3" | "4" | "5") }
/// Whoever started us may take the splash away now.
fn say_ready() { if let Ok(p) = std::env::var("ASTRA_READY") { let _ = std::fs::write(p, b"1"); } }

/// `sysboard --card`: what the graphics card can do for the desktop. It draws a
/// desktop that opens its apps into memory of the kind a screen has, next to
/// what the processor makes of the same, and says how long both take.
pub fn card() -> i32 {
    use gfx::{rect, Image, Look, Lay, Paint, Rec, Region, Renderer, Style};
    let (w, h) = (2560, 1600); let c = gfx::hex;
    let icons: Vec<Arc<Image>> = (0..35u32).map(|k| Image::from(256, 256, (0..65536u32).map(|i| 0xff000000 | (i % 256) << 16 | (i / 256 * k * 7 % 256) << 8 | 255 - i % 256).collect())).collect();
    let back = Image::from(w, h, (0..(w * h) as u32).map(|i| 0xff000000 | (i % 2560 / 20) << 16 | (i / 2560 / 13)).collect());
    let names: Vec<_> = (0..35).map(|k| gfx::text(&format!("App number {k}"), &Style::new(13.0, 500), &Lay { width: 200.0, align: gfx::Align::Center, lines: 1 })).collect();
    let scene = |t: f32, fast: bool| { let mut r = if fast { Rec::fast(w, h, 1.6) } else { Rec::new(w, h, 1.6) }; r.image(&back, None, rect(0.0, 0.0, 1600.0, 1000.0), 0.0, None); for k in 0..3 { let b = rect(200.0 + 260.0 * k as f32, 140.0 + 90.0 * k as f32, 620.0, 420.0); r.shadow(b, 14.0, 60.0, 24.0, c(0x000000).with_a(0.45), true); r.glass(b, [14.0; 4], Look { blur: 34.0, sat: 1.7, gain: 1.0, tint: c(0x1a1a1a).with_a(0.6) }); r.ring(b, 14.0, 1.0, c(0xffffff).with_a(0.12)); }
        r.with(|r| { r.fade(t); r.fluid = true; r.glass(rect(0.0, 0.0, 1600.0, 1000.0), [0.0; 4], Look { blur: 40.0, sat: 1.6, gain: 1.0, tint: c(0x101010).with_a(0.4) }); r.zoom(1.3 - 0.3 * t, 800.0, 500.0); for (k, i) in icons.iter().enumerate() { let (x, y) = (190.0 + (k % 7) as f32 * 190.0, 90.0 + (k / 7) as f32 * 165.0); r.image(i, None, rect(x, y, 92.0, 92.0), 21.0, None); r.text(&names[k], x - 54.0, y + 100.0, c(0xffffff)); } r.fill(rect(620.0, 30.0, 360.0, 40.0), 20.0, Paint::down(c(0xff0084), c(0x660040))); }); r };
    let time = |fast: bool, r: &mut Renderer, to: &Arc<Image>, each: &mut dyn FnMut(&Region)| { let mut v = vec![]; for k in 0..40 { let l = scene(0.05 + k as f32 / 42.0, fast).list; let t = now(); let d = r.draw(&l, to, &[], true); each(&d); v.push((now() - t) * 1000.0); } v.sort_by(|a, b| a.total_cmp(b)); (v[20], v[38], v[39]) };
    for i in 0..4 {
        let fd = open(&format!("/dev/dri/card{i}"), libc::O_RDWR | libc::O_NONBLOCK); if fd < 0 { continue; } let Some(b) = Buf::new(fd, w as u32, h as u32, false, crate::egl::XR24) else { println!("card{i}: no memory for a screen"); continue }; if !crate::egl::start(fd) { println!("card{i}: the processor draws (see the log)"); continue; }
        let far = crate::egl::of_screen(fd, b.handle, b.w, b.h, b.pitch as u32, crate::egl::XR24); println!("card{i}: it paints on the screen's memory: {}; orders of memory it reads: {}", if far.is_some() { "yes" } else { "no" }, crate::egl::orders().len()); let whole = Region(vec![irect(0, 0, w, h)]);
        let a = Image::new(w, h); let mut r = Renderer::fast(); let show = |a: &Arc<Image>, d: &Region| { if let Some(f) = &far { let mut c = Rec::new(w, h, 1.0); c.image(a, None, rect(0.0, 0.0, w as f32, h as f32), 0.0, None); gfx::gl::paint(f, &c.list, d); } };
        for (n, wait) in [("until it is done", true), ("the processor's part", false)] { crate::egl::hold(); r.forget(); let (m, q, x) = time(true, &mut r, &a, &mut |d| { show(&a, d); gfx::gl::done(wait); }); gfx::gl::done(true); crate::egl::free(); println!("card{i}: {n}: median {m:.2} ms, 95% {q:.2} ms, worst {x:.2} ms"); }
        if let Some(e) = gfx::gl::fault() { println!("card{i}: an error of OpenGL: {e:#x}"); } crate::egl::hold(); show(&a, &whole); gfx::gl::done(true); crate::egl::free();
        let p = Image::new(w, h); let (m, q, x) = time(false, &mut Renderer::default(), &p, &mut |_| ()); println!("processor: median {m:.2} ms, 95% {q:.2} ms, worst {x:.2} ms");
        let near = |g: &dyn Fn(i32, i32) -> u32| { let (mut far, mut most) = (0u32, 0); for y in 0..h { for x in 0..w { let (a, b) = (g(x, y), p.px()[(y * w + x) as usize]); let d = (0..3).map(|k| ((a >> (8 * k) & 255) as i32 - (b >> (8 * k) & 255) as i32).abs()).max().unwrap(); most = most.max(d); far += (d > 12) as u32; } } (most, far) };
        let (m, n) = near(&|x, y| a.px()[(y * w + x) as usize]); println!("the card's picture and the processor's: at most {m} apart, {n} dots by more than 12"); if far.is_some() { let (m, n) = near(&|x, y| unsafe { *(b.at.add(y as usize * b.pitch + x as usize * 4) as *const u32) }); println!("on the screen's memory: at most {m} apart, {n} dots by more than 12"); } crate::egl::good(); return 0;
    }
    1
}
