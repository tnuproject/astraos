//! The screens beside the first one, as the graphics card has them (heads.rs is
//! what is on them). Each has memory of its own and turns its pictures at its
//! own pace. One may hang on another card, as in laptops whose HDMI socket
//! belongs to the second one: then the processor carries the pictures over.
use super::*;

pub struct Beside { pub plug: Plug, pub mode: Info, bufs: Vec<Buf>, front: usize, seen: usize, ready: Option<usize>, flying: bool, flew: f64, no: u64, /// the pointer, when the other card has to have it for itself
    cur: Option<Buf>, shown: Option<(u64, i32, i32)> }
/// What a socket is called, and the screen on it: from the 128 bytes with which it describes itself.
pub fn who(kind: u32, no: u32, e: &[u8]) -> (String, String) {
    let plug = format!("{}-{no}", match kind { 1 => "VGA", 2..=4 => "DVI", 7 => "LVDS", 10 => "DisplayPort", 11 | 12 => "HDMI", 14 => "eDP", 15 => "Virtual", 16 => "DSI", 20 => "USB", _ => "Display" }); if e.len() < 128 || e[..2] != [0, 255] { return (plug.clone(), plug); }
    let m = u16::from_be_bytes([e[8], e[9]]); let maker: String = [10, 5, 0].iter().map(|s| (b'@' + (m >> s & 31) as u8) as char).collect(); let id = format!("{plug}/{maker}{:04x}", u16::from_le_bytes([e[10], e[11]]));
    let name = [54, 72, 90, 108].iter().map(|o| &e[*o..o + 18]).find(|d| d[..4] == [0, 0, 0, 0xfc]).map(|d| d[5..].iter().take_while(|c| **c != 10).filter(|c| (32..127).contains(*c)).map(|c| *c as char).collect::<String>().trim().to_string()).filter(|n| !n.is_empty()); (id, name.unwrap_or(plug))
}
/// Which screens are used, the first one first, and whether they all show the same.
pub fn used(v: Vec<Plug>, how: &str, first: &str, lid: bool) -> (Vec<Plug>, bool) {
    let mut v = v; let (inner, outer) = (v.iter().any(|p| p.inner), v.iter().any(|p| !p.inner)); if inner && outer && (how == "outer" || lid) { v.retain(|p| !p.inner); } if how == "inner" { v.truncate(1); } /* (a screen that does not say who it is, as happens behind some cables, is known by its socket) */ let mute = first.split('/').next().unwrap_or(""); if let Some(i) = v.iter().position(|p| p.id == first).or(v.iter().position(|p| !mute.is_empty() && p.id == mute)) { let p = v.remove(i); v.insert(0, p); } (v, how == "mirror")
}
/// Modes in the order in which they are tried: what somebody chose, the best, then smaller and slower ones, for a card or a cable that cannot carry it.
pub fn tries(l: &[Info], want: Option<(u32, u32, u32)>) -> Vec<Info> {
    let b = best(l); let mut v: Vec<Info> = want.and_then(|w| l.iter().find(|m| (m.hd as u32, m.vd as u32, m.hz) == w).copied()).into_iter().chain([b]).collect(); let mut rest: Vec<Info> = l.iter().filter(|m| m.flags & 0x10 == 0 && m.clock < b.clock && m.vd >= 600).copied().collect(); rest.sort_by_key(|m| ((m.hd, m.vd) != (b.hd, b.vd), std::cmp::Reverse(m.clock))); v.extend(rest.into_iter().take(6)); v
}
impl Beside {
    /// `make`: memory on the first card; another card gets plain memory.
    pub fn new(fd: i32, plug: Plug, want: Option<(u32, u32, u32)>, no: u64, cw: u32, make: &dyn Fn(u32, u32) -> Option<Buf>) -> Option<Beside> {
        let same = plug.fd == fd; for m in tries(&plug.modes, want) {
            let (w, h) = (m.hd as u32, m.vd as u32); let one = || if same { make(w, h) } else { Buf::new(plug.fd, w, h, true, crate::egl::XR24).map(|mut b| { b.far = None; b }) }; let mut bufs: Vec<Buf> = (0..3).map_while(|_| one()).collect(); if bufs.is_empty() { continue; } if !on(plug.fd, &plug, bufs[0].fb, m) { for b in bufs { b.free(plug.fd); } continue; } for b in &mut bufs { b.pend.add(irect(0, 0, w as i32, h as i32)); }
            crate::log(&format!("screen beside: {} on {}, {w} x {h}, {} Hz{}", plug.name, plug.id, m.hz, if same { "" } else { ", on another card" })); let cur = if same { None } else { Buf::new(plug.fd, cw, cw, false, crate::egl::XR24) }; return Some(Beside { plug, mode: m, bufs, front: 0, seen: 0, ready: None, flying: false, flew: 0.0, no, cur, shown: None });
        } crate::log(&format!("screen beside: {} takes no picture: {}", plug.name, std::io::Error::last_os_error())); None
    }
    pub fn free(self) { self.hide(); for b in self.bufs { b.free(self.plug.fd); } if let Some(c) = self.cur { c.free(self.plug.fd); } }
    pub fn found(&self) -> crate::heads::Found { found(&self.plug, &self.mode) }
    pub fn no(&self) -> u64 { self.no }
    pub fn dull(&mut self) { for b in &mut self.bufs { b.far = None; } }
    pub fn show(&mut self, i: &Arc<Image>, r: &Region, soft: Option<(&Arc<Image>, i32, i32)>) {
        if (i.w, i.h) != (self.mode.hd as i32, self.mode.vd as i32) { return; } for b in &mut self.bufs { for x in &r.0 { b.pend.add(*x); } } if self.flying && now() - self.flew > 1.0 { self.flying = false; self.seen = self.front; }
        // (one that is drawn but was not shown yet is drawn over: this screen is slower than the first one)
        let k = self.ready.or((0..self.bufs.len()).find(|k| *k != self.front && *k != self.seen)).unwrap_or(0); self.bufs[k].fill(i, soft); if self.bufs.len() < 3 { let mut d = Dirty { fb: self.bufs[0].fb, ..Default::default() }; ctl(self.plug.fd, 0xb1, &mut d); return; } if self.flying { self.ready = Some(k); } else { self.flip(k); }
    }
    fn flip(&mut self, k: usize) { let mut f = Flip { crtc: self.plug.crtc, fb: self.bufs[k].fb, flags: 1, data: self.no, ..Default::default() }; if ctl(self.plug.fd, 0xb0, &mut f) { self.front = k; self.flying = true; self.flew = now(); } else if on(self.plug.fd, &self.plug, self.bufs[k].fb, self.mode) { self.front = k; self.seen = k; } }
    pub fn landed(&mut self) { if !self.flying { return; } self.flying = false; self.seen = self.front; if let Some(k) = self.ready.take() { self.flip(k); } }
    /// The pointer is here; `mine`: the memory it has on the first card.
    pub fn pointer(&mut self, mine: &Buf, i: &Arc<Image>, px: i32, py: i32, cw: u32) -> bool {
        let b = self.cur.as_ref().unwrap_or(mine); let old = self.shown; if self.cur.is_some() && old.is_none_or(|o| o.0 != i.id) { draw_cursor(b, i, cw, None); }
        let new = old.is_none_or(|o| o.0 != i.id); if new || old != Some((i.id, px, py)) { let mut c = Cur { flags: if new { 3 } else { 2 }, crtc: self.plug.crtc, x: px, y: py, w: cw, h: cw, handle: b.handle }; if !ctl(self.plug.fd, 0xa3, &mut c) { return false; } } self.shown = Some((i.id, px, py)); true
    }
    pub fn unpoint(&mut self) { if self.shown.take().is_some() { self.hide(); } }
    fn hide(&self) { let mut c = Cur { flags: 1, crtc: self.plug.crtc, ..Default::default() }; ctl(self.plug.fd, 0xa3, &mut c); }
}
pub fn found(p: &Plug, m: &Info) -> crate::heads::Found { crate::heads::Found { id: p.id.clone(), name: p.name.clone(), w: m.hd as i32, h: m.vd as i32, hz: m.hz } }
/// This socket shows this memory in this mode.
fn on(fd: i32, p: &Plug, fb: u32, m: Info) -> bool { let mut c = p.conn; let mut k: Crtc = unsafe { std::mem::zeroed() }; (k.conns, k.n, k.id, k.fb, k.valid, k.mode) = (&mut c as *mut u32 as u64, 1, p.crtc, fb, 1, m); ctl(fd, 0xa2, &mut k) }
/// This one is not used.
pub fn off(p: &Plug) { let mut k: Crtc = unsafe { std::mem::zeroed() }; k.id = p.crtc; ctl(p.fd, 0xa2, &mut k); }
pub fn draw_cursor(b: &Buf, i: &Arc<Image>, n: u32, glow: Option<f32>) { let n = n as i32; for yy in 0..n { for xx in 0..n { let v = if xx < i.w && yy < i.h { let p = i.px()[(yy * i.w + xx) as usize]; glow.map_or(p, |l| crate::hdr::up(p, l)) } else { 0 }; unsafe { (b.at.add(yy as usize * b.pitch) as *mut u32).add(xx as usize).write_volatile(v); } } } }

#[cfg(test)]
mod tests { use super::*;
    fn plug(id: &str, inner: bool) -> Plug { Plug { conn: 1, crtc: 1, modes: vec![], mm: (0, 0), inner, dpms: 0, glow: None, fd: 3, id: id.into(), name: id.into() } }
    #[test] fn which_ones() {
        let v = || vec![plug("eDP", true), plug("HDMI", false), plug("DP", false)]; let ids = |l: Vec<Plug>| l.into_iter().map(|p| p.id).collect::<Vec<_>>().join(" "); assert_eq!(ids(used(v(), "", "", false).0), "eDP HDMI DP"); assert_eq!(ids(used(v(), "", "DP", false).0), "DP eDP HDMI"); assert_eq!(ids(used(v(), "outer", "", false).0), "HDMI DP"); assert_eq!(ids(used(v(), "", "", true).0), "HDMI DP"); assert_eq!(ids(used(v(), "inner", "", false).0), "eDP"); assert!(used(v(), "mirror", "", false).1); assert_eq!(ids(used(vec![plug("eDP", true)], "outer", "", true).0), "eDP");
    }
    #[test] fn one_that_does_not_say_who_it_is() {
        let first = |v: Vec<Plug>, f: &str| used(v, "", f, false).0[0].id.clone(); let v = || vec![plug("eDP-1/AUO1", true), plug("HDMI-1", false)]; assert_eq!(first(v(), "HDMI-1/DEL1234"), "HDMI-1"); assert_eq!(first(v(), "DP-3/DEL1234"), "eDP-1/AUO1"); assert_eq!(first(v(), ""), "eDP-1/AUO1");
        // (another monitor in that socket is another one)
        assert_eq!(first(vec![plug("eDP-1/AUO1", true), plug("HDMI-1/SAM9", false)], "HDMI-1/DEL1234"), "eDP-1/AUO1");
    }
    #[test] fn names() { let mut e = vec![0u8; 128]; e[1] = 255; e[8] = 0x10; e[9] = 0xac; e[10] = 0x34; e[11] = 0x12; e[72 + 3] = 0xfc; e[72 + 5..72 + 13].copy_from_slice(b"U2720Q\n "); assert_eq!(who(11, 1, &e), ("HDMI-1/DEL1234".into(), "U2720Q".into())); assert_eq!(who(1, 2, &[]).1, "VGA-2"); }
}
