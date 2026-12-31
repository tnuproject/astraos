//! A program shows the screen to others (a call, a stream): it asks through the
//! portal, the person chooses what is seen, and the pictures go to it through
//! PipeWire. A sign in the bar says so for as long as it lasts, and ends it.
use crate::board::*;
use crate::lang::{t, tf};
use crate::pane::Acts;
use bus::V;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use ui::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What { Screen, Win(u32) }
#[derive(Clone, Debug, PartialEq)]
pub enum C { Pick(What), Go, Stop }
/// A question that is on the screen.
pub struct Ask { pub id: u32, pub session: String, pub app: String, pub wins: bool, pub screen: bool, pub hand: bool, pub what: What }
pub struct Cast { pub id: u32, pub session: String, what: What, size: (i32, i32), hand: bool, pub fresh: bool, mouse: [f32; 2], last: Instant, spare: Vec<u32>, wire: wire::Wire }
const EACH: f32 = 1.0 / 30.0;

/// `r` of a picture, made to fit into `size` with black around it.
fn fit(px: &[u32], w: i32, r: gfx::IRect, size: (i32, i32), to: &mut Vec<u32>) {
    to.clear(); let (sw, sh) = (r.w(), r.h()); if (sw, sh) == size { to.reserve((sw * sh) as usize); for y in r.y0..r.y1 { let o = (y * w) as usize; to.extend_from_slice(&px[o + r.x0 as usize..o + r.x1 as usize]); } return; }
    to.resize((size.0 * size.1) as usize, 0xff000000); if sw < 1 || sh < 1 { return; } let k = (size.0 as f32 / sw as f32).min(size.1 as f32 / sh as f32).min(1.0); let (dw, dh) = (((sw as f32 * k) as i32).max(1), ((sh as f32 * k) as i32).max(1)); let (ox, oy) = ((size.0 - dw) / 2, (size.1 - dh) / 2);
    for y in 0..dh { let sy = r.y0 + y * sh / dh; for x in 0..dw { to[((y + oy) * size.0 + x + ox) as usize] = px[(sy * w + r.x0 + x * sw / dw) as usize]; } }
}

impl Board {
    pub fn casts(&self) -> bool { !self.cast.0.is_empty() }
    /// Somebody wants to show the screen: what?
    pub fn cast_ask(&mut self, a: Ask) { self.no(); if let Some(o) = self.cast.1.take() { crate::portal::done(o.id, 1, vec![]); } let mut a = a; if !a.screen { let Some(w) = self.cast_wins().first().map(|w| w.0) else { crate::portal::done(a.id, 1, vec![]); return }; a.what = What::Win(w); }
        self.close_panels(); let name = if a.app.is_empty() { t("A program") } else { let i = self.apps.by_wm(&a.app); self.apps.name(&i) }; self.dialog = Some(crate::control::Dialog { icon: "screencast.fill".into(), title: tf("“{}” wants to share your screen", &name), text: t("Choose what others can see."), yes: t("Share"), red: false, go: Some(Box::new(Msg::Cast(C::Go))), or: None, only: false }); self.cast.1 = Some(a); self.about.show(true); self.stale = true; }
    fn cast_wins(&self) -> Vec<(u32, String, String)> { self.wins.iter().rev().filter(|w| w.seen() && !w.title.is_empty()).map(|w| (w.id, w.title.trim_end_matches("Mozilla Firefox").trim_end_matches([' ', '—', '-']).to_string(), self.apps.icon(&w.app))).take(8).collect() }
    /// What there is to choose from, in the window that asks.
    pub fn cast_rows(&self, a: &mut Acts) -> Option<View> {
        let q = self.cast.1.as_ref()?; let line = |on: bool, pic: View, name: String, x: u32| row().gap(11.0).fill_w().pad4(10.0, 8.0, 12.0, 8.0).round(13.0).bg(if on { Tone::Accent } else { Tone::Field }).press(0.98).tap(x).add(pic).add(text(name, 13.0).weight(500).lines(1).col(if on { Tone::OnAccent } else { Tone::Text }).fill_w()).add_if(on, || symbol("check.bold", 15.0).col(Tone::OnAccent));
        let mut c = column().gap(6.0).fill_w(); if q.screen { let on = q.what == What::Screen; c = c.add(line(on, symbol("monitor.fill", 22.0).col(if on { Tone::OnAccent } else { Tone::Text2 }), t("Entire screen"), a.on(Msg::Cast(C::Pick(What::Screen))))); }
        if q.wins { for (id, title, icon) in self.cast_wins() { let w = What::Win(id); c = c.add(line(q.what == w, app_icon(&icon, 24.0), title, a.on(Msg::Cast(C::Pick(w))))); } } Some(c)
    }
    pub fn cast_no(&mut self) { if let Some(a) = self.cast.1.take() { crate::portal::done(a.id, 1, vec![]); } }
    pub fn cast_do(&mut self, c: C) { self.stale = true; self.dirty = true; match c {
        C::Pick(w) => if let Some(a) = &mut self.cast.1 { a.what = w; },
        C::Stop => for c in std::mem::take(&mut self.cast.0) { crate::portal::ended(&c.session); },
        C::Go => { let Some(a) = self.cast.1.take() else { return }; self.dialog = None; self.about.show(false); let Some(r) = self.cast_place(a.what) else { crate::portal::done(a.id, 2, vec![]); return }; let size = ((r.w() / 2 * 2).max(2), (r.h() / 2 * 2).max(2));
            let (id, kind) = (a.id, if a.what == What::Screen { 1u32 } else { 2 }); let ready = move |node: Result<u32, String>| match node {
                Ok(n) => { let z = V::R(vec![V::I(size.0), V::I(size.1)]); let s = V::R(vec![V::U(n), bus::dict(vec![("size", z), ("source_type", V::U(kind)), ("position", V::R(vec![V::I(0), V::I(0)]))])]); crate::portal::done(id, 0, vec![("streams", V::A("(ua{sv})".into(), vec![s]))]); }
                Err(e) => { crate::log(&format!("cast: {e}")); crate::portal::done(id, 2, vec![]); } };
            match wire::Wire::new(size, Box::new(ready)) { Ok(wire) => { let now = Instant::now(); self.cast.0.push(Cast { id, session: a.session, what: a.what, size, hand: a.hand, fresh: true, mouse: [-1.0; 2], last: now, spare: vec![], wire }); } Err(e) => { crate::log(&format!("cast: {e}")); crate::portal::done(id, 2, vec![]); self.notify_own("warning.fill", &t("The screen could not be shared"), ""); } } }
    } }
    pub fn cast_off(&mut self, session: &str) { let n = self.cast.0.len(); self.cast.0.retain(|c| c.session != session); if self.cast.1.as_ref().is_some_and(|a| a.session == session) { self.cast.1 = None; self.dialog = None; self.about.show(false); } if n != self.cast.0.len() { self.stale = true; self.dirty = true; } }
    /// Where on the screen it lies, in its dots.
    fn cast_place(&self, w: What) -> Option<gfx::IRect> { let all = self.screen.rect(); let What::Win(id) = w else { return Some(all) }; let r = self.wins.iter().find(|w| w.id == id && !w.dying)?.r; let k = self.scale; Some(gfx::irect((r.x * k).round() as i32, (r.y * k).round() as i32, (r.right() * k).round() as i32, (r.bottom() * k).round() as i32).and(&all)) }
    /// A window alone is only shown while nothing else lies over it: others are not to see what was not chosen.
    fn cast_clear(&self, id: u32) -> bool { let Some(i) = self.wins.iter().position(|w| w.id == id) else { return false }; let w = &self.wins[i]; w.seen() && !w.little_at.on() && !self.mission_on && (w.space == self.space || w.above) && !self.wins[i + 1..].iter().any(|o| o.seen() && !o.little_at.on() && (o.space == self.space || o.above) && { let (a, b) = (w.now(), o.now()); a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom() }) }
    pub fn cast_tick(&mut self) {
        if self.cast.0.is_empty() { return; } ui::later(EACH); let mut l = std::mem::take(&mut self.cast.0); let dark = self.lock.on; let mut end = vec![];
        for c in &mut l {
            if let What::Win(w) = c.what { if !self.wins.iter().any(|x| x.id == w && !x.dying) { end.push(c.session.clone()); continue; } } if c.wire.dead() { end.push(c.session.clone()); continue; } if !c.wire.runs() { c.fresh = true; continue; }
            // (somebody who joins later gets a picture too, when nothing moves)
            let old = c.last.elapsed().as_secs_f32(); if old < EACH * 0.9 || !(c.fresh || c.hand && c.mouse != self.mouse || old > 1.0) { continue; } let Some(r) = self.cast_place(c.what) else { continue }; c.last = Instant::now(); c.fresh = false; c.mouse = self.mouse; let clear = match c.what { What::Win(w) => self.cast_clear(w), _ => true };
            // (what is behind the lock is nobody's business)
            if dark { c.spare.clear(); c.spare.resize((c.size.0 * c.size.1) as usize, 0xff000000); } else if clear || c.spare.is_empty() { fit(self.screen.px(), self.screen.w, r, c.size, &mut c.spare); if !clear { c.spare.fill(0xff000000); } else if let (true, Some((p, hot))) = (c.hand && (r.w(), r.h()) == c.size, &self.shot.hand) { let [x, y] = self.mouse; crate::reel::blend(&mut c.spare, c.size.0, c.size.1, p, (x * self.scale) as i32 - hot.0 - r.x0, (y * self.scale) as i32 - hot.1 - r.y0); } }
            c.wire.push(&c.spare);
        }
        self.cast.0 = l; for s in end { crate::portal::ended(&s); self.cast_off(&s); }
    }
}

/// The part that speaks with PipeWire. Its library is loaded when it is needed.
#[cfg(target_os = "linux")]
mod wire {
    use super::{Arc, Mutex};
    use std::ffi::{c_char, c_int, c_void, CStr};
    use std::sync::OnceLock;
    type P = *mut c_void;
    /// How PipeWire writes values down: a length and a kind, then the value, always up to eight.
    pub fn pod(kind: u32, body: &[u8]) -> Vec<u8> { let mut o = (body.len() as u32).to_ne_bytes().to_vec(); o.extend(kind.to_ne_bytes()); o.extend(body); while o.len() % 8 != 0 { o.push(0); } o }
    fn n(v: &[u32]) -> Vec<u8> { v.iter().flat_map(|x| x.to_ne_bytes()).collect() }
    fn object(kind: u32, id: u32, l: &[(u32, Vec<u8>)]) -> Vec<u8> { let mut b = n(&[kind, id]); for (k, v) in l { b.extend(n(&[*k, if *k == ORDER { 1 << 3 } else { 0 }])); b.extend(v); /* (who does not know modifiers must not take this one) */ } pod(15, &b) }
    fn choice(how: u32, kind: u32, size: u32, v: &[u32]) -> Vec<u8> { let mut b = n(&[how, 0, size, kind]); b.extend(n(v)); pod(19, &b) }
    /// `order`: how the dots lie in memory of the graphics card (a modifier of DRM); without it, memory everybody can read.
    pub fn format(w: u32, h: u32, order: Option<u64>) -> Vec<u8> { let mut l = vec![(1, pod(3, &n(&[2]))), (2, pod(3, &n(&[1]))), (0x20001, pod(3, &n(&[8])))]; if let Some(o) = order { l.push((ORDER, pod(5, &o.to_ne_bytes()))); } l.extend([(0x20003, pod(10, &n(&[w, h]))), (0x20004, pod(11, &n(&[0, 1]))), (0x20005, choice(1, 11, 8, &[30, 1, 1, 1, 60, 1]))]); object(0x40003, 3, &l) }
    const ORDER: u32 = 0x20002;
    /// Is there a modifier in the format both have agreed on? Then the pictures go in memory of the card.
    unsafe fn ordered(p: *const u8) -> bool { let u = |at: usize| unsafe { (p.add(at) as *const u32).read_unaligned() } as usize; let end = 8 + u(0); let mut at = 16; while at + 16 <= end { if u(at) == ORDER as usize { return true; } at += 16 + u(at + 8).next_multiple_of(8); } false }
    /// (memory that is shared by its file, 1 << 2, or that of the card, 1 << 3: its rows are as long as its driver wants)
    pub fn buffers(w: u32, h: u32, card: bool) -> Vec<u8> { let mut l = vec![(1, choice(1, 4, 4, &[4, 2, 8])), (2, pod(4, &n(&[1])))]; if !card { l.extend([(3, pod(4, &n(&[w * h * 4]))), (4, pod(4, &n(&[w * 4])))]); } l.push((6, choice(4, 4, 4, &[if card { 8 } else { 4 }]))); object(0x40004, 5, &l) }

    /// The graphics card the desktop is on (what linux.rs has opened): some
    /// programs only take pictures that lie in memory of a card.
    pub static CARD: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
    /// Memory for one picture.
    struct Mem { at: *mut u8, size: usize, pitch: usize, fd: c_int }
    impl Mem {
        fn new(w: usize, h: usize, card: bool) -> Option<Mem> { unsafe {
            if !card { let fd = libc::memfd_create(c"astra-cast".as_ptr(), 1); if fd < 0 { return None; } let size = w * h * 4; if libc::ftruncate(fd, size as _) < 0 { libc::close(fd); return None; } return Mem::map(fd, fd, 0, size, w * 4); }
            let c = CARD.load(std::sync::atomic::Ordering::Relaxed); if c < 0 { return None; }
            // (made, mapped and handed out as a file; that holds it, its number is not needed any more)
            let mut d = [h as u32, w as u32, 32, 0, 0, 0, 0, 0]; if libc::ioctl(c, 0xc020_64b2_u32 as _, d.as_mut_ptr()) < 0 { return None; } let (handle, pitch, size) = (d[4], d[5] as usize, (d[6] as u64 | (d[7] as u64) << 32) as usize);
            let mut m = [handle as u64, 0]; let mut out = [handle as i32, libc::O_CLOEXEC | libc::O_RDWR, -1]; let r = if libc::ioctl(c, 0xc010_64b3_u32 as _, m.as_mut_ptr()) >= 0 && libc::ioctl(c, 0xc00c_642d_u32 as _, out.as_mut_ptr()) >= 0 { Mem::map(c, out[2], m[1], size, pitch) } else { None };
            let mut e = handle; libc::ioctl(c, 0xc004_64b4_u32 as _, &mut e); r
        } }
        unsafe fn map(of: c_int, fd: c_int, off: u64, size: usize, pitch: usize) -> Option<Mem> { unsafe { let at = libc::mmap(std::ptr::null_mut(), size, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, of, off as _); if at == libc::MAP_FAILED { libc::close(fd); return None; } Some(Mem { at: at as *mut u8, size, pitch, fd }) } }
    }
    impl Drop for Mem { fn drop(&mut self) { unsafe { libc::munmap(self.at as _, self.size); libc::close(self.fd); } } }

    #[repr(C)] struct Events { version: u32, destroy: P, state: Option<extern "C" fn(P, c_int, c_int, *const c_char)>, control: P, io: P, param: Option<extern "C" fn(P, u32, *const c_void)>, add: Option<extern "C" fn(P, *mut Buffer)>, remove: Option<extern "C" fn(P, *mut Buffer)>, process: Option<extern "C" fn(P)>, drained: P, command: P, trigger: P }
    unsafe impl Sync for Events {}
    #[repr(C)] struct Chunk { offset: u32, size: u32, stride: i32, flags: i32 }
    #[repr(C)] struct Data { kind: u32, flags: u32, fd: i64, at: u32, most: u32, data: P, chunk: *mut Chunk }
    #[repr(C)] struct Buf { metas: u32, datas: u32, meta: P, data: *mut Data }
    #[repr(C)] struct Buffer { buffer: *mut Buf }
    struct Lib { loop_new: extern "C" fn(*const c_char, P) -> P, loop_get: extern "C" fn(P) -> P, start: extern "C" fn(P) -> c_int, stop: extern "C" fn(P), free: extern "C" fn(P), lock: extern "C" fn(P), unlock: extern "C" fn(P), props: extern "C" fn(*const c_char) -> P, context: extern "C" fn(P, P, usize) -> P, core: extern "C" fn(P, P, usize) -> P, gone: extern "C" fn(P), stream: extern "C" fn(P, *const c_char, P) -> P, hear: extern "C" fn(P, P, *const Events, P), connect: extern "C" fn(P, c_int, u32, c_int, *const *const c_void, u32) -> c_int, node: extern "C" fn(P) -> u32, params: extern "C" fn(P, *const *const c_void, u32) -> c_int, take: extern "C" fn(P) -> *mut Buffer, give: extern "C" fn(P, *mut Buffer) -> c_int, trigger: extern "C" fn(P) -> c_int, end: extern "C" fn(P) }
    static LIB: OnceLock<Option<Lib>> = OnceLock::new();
    fn lib() -> Option<&'static Lib> { LIB.get_or_init(|| unsafe {
        let l = libc::dlopen(c"libpipewire-0.3.so.0".as_ptr(), libc::RTLD_NOW); if l.is_null() { return None; }
        macro_rules! f { ($n:literal) => {{ let p = libc::dlsym(l, $n.as_ptr()); if p.is_null() { return None; } std::mem::transmute(p) }}; }
        let init: extern "C" fn(P, P) = f!(c"pw_init"); init(std::ptr::null_mut(), std::ptr::null_mut());
        Some(Lib { loop_new: f!(c"pw_thread_loop_new"), loop_get: f!(c"pw_thread_loop_get_loop"), start: f!(c"pw_thread_loop_start"), stop: f!(c"pw_thread_loop_stop"), free: f!(c"pw_thread_loop_destroy"), lock: f!(c"pw_thread_loop_lock"), unlock: f!(c"pw_thread_loop_unlock"), props: f!(c"pw_properties_new_string"), context: f!(c"pw_context_new"), core: f!(c"pw_context_connect"), gone: f!(c"pw_context_destroy"), stream: f!(c"pw_stream_new"), hear: f!(c"pw_stream_add_listener"), connect: f!(c"pw_stream_connect"), node: f!(c"pw_stream_get_node_id"), params: f!(c"pw_stream_update_params"), take: f!(c"pw_stream_dequeue_buffer"), give: f!(c"pw_stream_queue_buffer"), trigger: f!(c"pw_stream_trigger_process"), end: f!(c"pw_stream_destroy") })
    }).as_ref() }

    type Ready = Box<dyn FnOnce(Result<u32, String>) + Send>;
    struct Own { stream: P, size: (i32, i32), state: c_int, ready: Option<Ready>, card: bool, mem: Vec<(usize, Mem)> }
    pub struct Wire { thread: P, context: P, stream: P, _hook: Box<[P; 8]>, own: *mut Mutex<Own>, size: (i32, i32) }
    // (its thread is stopped before anything of it is let go, and the lock of its loop is held for all calls)
    unsafe impl Send for Wire {}
    static EVENTS: Events = Events { version: 2, destroy: std::ptr::null_mut(), state: Some(state), control: std::ptr::null_mut(), io: std::ptr::null_mut(), param: Some(param), add: Some(add), remove: Some(remove), process: None, drained: std::ptr::null_mut(), command: std::ptr::null_mut(), trigger: std::ptr::null_mut() };
    extern "C" fn state(d: P, _: c_int, new: c_int, why: *const c_char) {
        let o = unsafe { &*(d as *const Mutex<Own>) }; let mut g = o.lock().unwrap(); g.state = new; let s = g.stream; let r = if new == -1 || new >= 2 && !s.is_null() { g.ready.take() } else { None }; drop(g);
        if let Some(r) = r { if new == -1 { r(Err(if why.is_null() { "PipeWire".into() } else { unsafe { CStr::from_ptr(why) }.to_string_lossy().into_owned() })) } else { r(Ok((lib().unwrap().node)(s))) } } crate::wake();
    }
    extern "C" fn param(d: P, id: u32, p: *const c_void) { if id != 4 || p.is_null() { return; } let o = unsafe { &*(d as *const Mutex<Own>) }; let (s, z, card) = { let mut g = o.lock().unwrap(); g.card = unsafe { ordered(p as *const u8) }; (g.stream, g.size, g.card) }; let b = whole(&buffers(z.0 as u32, z.1 as u32, card)); let l = [b.as_ptr() as *const c_void]; (lib().unwrap().params)(s, l.as_ptr(), 1); }
    /// The stream wants one more picture's worth of memory: we bring it.
    extern "C" fn add(d: P, b: *mut Buffer) { let o = unsafe { &*(d as *const Mutex<Own>) }; let mut g = o.lock().unwrap(); let Some(m) = Mem::new(g.size.0 as usize, g.size.1 as usize, g.card) else { return }; unsafe { let q = (*b).buffer; if (*q).datas == 0 { return; } let d = &mut *(*q).data; (d.kind, d.flags, d.fd, d.at, d.most, d.data) = (if g.card { 3 } else { 2 }, if g.card { 3 } else { 1 | 2 | 8 }, m.fd as i64, 0, m.size as u32, m.at as P); if !d.chunk.is_null() { *d.chunk = Chunk { offset: 0, size: 0, stride: m.pitch as i32, flags: 0 }; } } g.mem.push((b as usize, m)); }
    extern "C" fn remove(d: P, b: *mut Buffer) { let o = unsafe { &*(d as *const Mutex<Own>) }; o.lock().unwrap().mem.retain(|m| m.0 != b as usize); }
    /// (they are read as numbers of eight bytes)
    fn whole(b: &[u8]) -> Vec<u64> { b.chunks_exact(8).map(|c| u64::from_ne_bytes(c.try_into().unwrap())).collect() }
    impl Wire {
        pub fn new(size: (i32, i32), ready: Ready) -> Result<Wire, String> {
            let l = lib().ok_or("no PipeWire")?; let thread = (l.loop_new)(c"astra-cast".as_ptr(), std::ptr::null_mut()); if thread.is_null() { return Err("no loop".into()); }
            let own = Box::into_raw(Box::new(Mutex::new(Own { stream: std::ptr::null_mut(), size, state: 0, ready: Some(ready), card: false, mem: vec![] })));
            // (its module for real time would put a limit of 200 ms on the whole process, and the desktop, which runs in real time itself, would be killed by it)
            let mut w = Wire { thread, context: (l.context)((l.loop_get)(thread), (l.props)(c"module.rt=false".as_ptr()), 0), stream: std::ptr::null_mut(), _hook: Box::new([std::ptr::null_mut(); 8]), own, size }; if w.context.is_null() { return Err("no context".into()); } let core = (l.core)(w.context, std::ptr::null_mut(), 0); if core.is_null() { return Err("PipeWire does not answer".into()); }
            let p = (l.props)(c"media.type=Video media.category=Capture media.role=Screen media.class=Video/Source node.name=astra-screen node.description=astraOS".as_ptr()); let stream = (l.stream)(core, c"astra-screen".as_ptr(), p); if stream.is_null() { return Err("no stream".into()); }
            w.stream = stream; unsafe { (*own).lock().unwrap().stream = stream; } (l.hear)(stream, w._hook.as_mut_ptr() as P, &EVENTS, own as P);
            // (memory of the card, row after row: with that name, 0, or with none, for those who go by their driver)
            let card = Mem::new(size.0 as usize, size.1 as usize, true).is_some(); let f: Vec<Vec<u64>> = [None, Some(0), Some(0xff_ffff_ffff_ffff)][..if card { 3 } else { 1 }].iter().map(|o| whole(&format(size.0 as u32, size.1 as u32, *o))).collect(); let v: Vec<*const c_void> = f.iter().map(|f| f.as_ptr() as _).collect();
            // towards others; we say when there is a picture (1 << 3), and bring the memory (1 << 8)
            let r = (l.connect)(stream, 1, u32::MAX, 1 << 3 | 1 << 8, v.as_ptr(), v.len() as u32); if r < 0 { return Err(format!("connect: {r}")); } if (l.start)(thread) < 0 { return Err("the thread does not start".into()); } Ok(w)
        }
        fn state(&self) -> c_int { unsafe { (*self.own).lock().unwrap().state } }
        pub fn runs(&self) -> bool { self.state() == 3 }
        pub fn dead(&self) -> bool { self.state() == -1 }
        pub fn push(&self, px: &[u32]) { let Some(l) = lib() else { return }; (l.lock)(self.thread); unsafe {
            let b = (l.take)(self.stream); if !b.is_null() { let q = (*b).buffer; let d = (*q).data; let (w, h) = (self.size.0 as usize, self.size.1 as usize); let g = (*self.own).lock().unwrap(); if let Some((_, m)) = g.mem.iter().find(|m| m.0 == b as usize) { if !(*d).chunk.is_null() && m.pitch >= w * 4 && m.size >= m.pitch * h && px.len() >= w * h { for y in 0..h { std::ptr::copy_nonoverlapping(px.as_ptr().add(y * w) as *const u8, m.at.add(y * m.pitch), w * 4); } *(*d).chunk = Chunk { offset: 0, size: (m.pitch * h) as u32, stride: m.pitch as i32, flags: 0 }; } } drop(g); (l.give)(self.stream, b); (l.trigger)(self.stream); }
        } (l.unlock)(self.thread); }
    }
    impl Drop for Wire { fn drop(&mut self) { if let Some(l) = lib() { (l.stop)(self.thread); if !self.stream.is_null() { (l.end)(self.stream); } if !self.context.is_null() { (l.gone)(self.context); } (l.free)(self.thread); } let o = unsafe { Box::from_raw(self.own) }; if let Some(r) = o.into_inner().unwrap_or_else(|e| e.into_inner()).ready { r(Err("ended".into())); } } }
    #[allow(dead_code)] fn _uses(_: Arc<()>) {}

    #[test] fn values() {
        assert_eq!(pod(4, &7u32.to_ne_bytes()), n(&[4, 4, 7, 0])); let f = format(640, 480, None); let c = whole(&format(640, 480, Some(0))); assert!(unsafe { ordered(c.as_ptr() as _) && !ordered(whole(&f).as_ptr() as _) }); let g = |i: usize| u32::from_ne_bytes(f[i..i + 4].try_into().unwrap()); assert_eq!((g(0) as usize, g(4), g(8), g(12)), (f.len() - 8, 15, 0x40003, 3)); assert_eq!((g(16), g(20), g(24), g(28), g(32)), (1, 0, 4, 3, 2)); assert_eq!(f.len() % 8, 0); assert_eq!(buffers(2, 2, false).len() % 8, 0); assert_eq!(buffers(2, 2, true).len() % 8, 0);
    }
}
#[cfg(target_os = "linux")]
pub use wire::CARD;
#[cfg(not(target_os = "linux"))]
mod wire { pub struct Wire; impl Wire { pub fn new(_: (i32, i32), r: Box<dyn FnOnce(Result<u32, String>) + Send>) -> Result<Wire, String> { r(Ok(0)); Ok(Wire) } pub fn runs(&self) -> bool { true } pub fn dead(&self) -> bool { false } pub fn push(&self, _: &[u32]) {} } #[allow(dead_code)] fn _u(_: super::Arc<super::Mutex<()>>) {} }

#[cfg(test)]
mod tests {
    #[test] fn into_its_place() {
        let px: Vec<u32> = (0..16).collect(); let mut o = vec![]; super::fit(&px, 4, gfx::irect(1, 1, 3, 3), (2, 2), &mut o); assert_eq!(o, [5, 6, 9, 10]);
        super::fit(&px, 4, gfx::irect(0, 0, 4, 2), (2, 2), &mut o); assert_eq!((o[0], o[1], o[2]), (0, 2, 0xff000000)); super::fit(&px, 4, gfx::irect(0, 0, 1, 1), (3, 3), &mut o); assert_eq!((o[4], o[0]), (0, 0xff000000));
    }
}
