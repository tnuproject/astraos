//! From what the devices report to what the hand meant. No system calls
//! here, so that the touchpad can be tried without one.
use crate::board::In;
use std::collections::HashMap;

/// What a device is, from the things it says it can report.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Keys, Mouse, Pad, Tablet, Screen }
#[derive(Clone, Copy, Default, Debug)]
pub struct Axis { pub min: f32, pub max: f32, pub res: f32, /// where it is before anything is said: only what changes is reported
    pub now: f32 }
impl Axis { fn mm(&self, whole: f32) -> f32 { if self.res > 0.0 { 1.0 / self.res } else { whole / (self.max - self.min).max(1.0) } } }
/// The owner's wishes.
#[derive(Clone, Copy, Debug)]
pub struct Taste { pub speed: f32, /// the pointer goes as far as the mouse, however quick; a game wants to know only that
    pub flat: bool, pub tap: bool, pub natural: bool, /// the lower right corner of a touchpad is the right button
    pub corner: bool }
/// To the board, or a key for the keymap.
#[derive(Clone, Debug, PartialEq)]
pub enum Act { In(InB), Move(f32, f32), At(f32, f32), Key(u32, bool), Lid(bool) }
/// (In without the parts that cannot be compared.)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InB { Button(u8, bool), Wheel(f32, f32, bool), WheelEnd, Swipe(u8, f32, f32, bool) }
impl InB { pub fn into(self) -> In { match self { InB::Button(b, d) => In::Button(b, d), InB::Wheel(x, y, s) => In::Wheel(x, y, s), InB::WheelEnd => In::WheelEnd, InB::Swipe(n, x, y, e) => In::Swipe(n, x, y, e) } } }

#[derive(Clone, Copy, Default, Debug)]
struct Finger { on: bool, new: bool, x: f32, y: f32, was: (f32, f32), from: (f32, f32), t: f64, palm: bool }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Doing { Nothing, Point, Scroll, Swipe(u8) }
pub struct Dev {
    pub kind: Kind, pub x: Axis, pub y: Axis, rel: [f32; 2], wheel: [f32; 2], fine: bool, out: Vec<Act>, at: (f32, f32), at_new: bool, last: f64,
    f: [Finger; 10], slot: usize, doing: Doing, most: usize, start: f64, path: f32, down: Option<u8>, up_at: Option<f64>, drag: bool, tapped: bool, quiet: f64, touch: bool, speed: f32, vel: (f32, f32),
    /// Keys and buttons that are down as far as we know; and: reports have been lost, so that may be wrong.
    pub held: Vec<u16>, pub lost: bool,
}
impl Dev {
    pub fn new(kind: Kind, x: Axis, y: Axis) -> Dev { let k = |a: &Axis| ((a.now - a.min) / (a.max - a.min).max(1.0)).clamp(0.0, 1.0); let first = if kind == Kind::Tablet { vec![Act::At(k(&x), k(&y))] } else { vec![] }; Dev { kind, x, y, rel: [0.0; 2], wheel: [0.0; 2], fine: false, out: first, at: (x.now, y.now), at_new: false, last: 0.0, f: Default::default(), slot: 0, doing: Doing::Nothing, most: 0, start: 0.0, path: 0.0, down: None, up_at: None, drag: false, tapped: false, quiet: -9.0, touch: false, speed: 0.0, vel: (0.0, 0.0), held: vec![], lost: false } }
    /// Somebody writes: what now touches the pad is the ball of a thumb.
    pub fn typing(&mut self, now: f64) { self.quiet = now; }
    /// When something is to be done without a report.
    pub fn due(&self) -> Option<f64> { self.up_at }
    pub fn late(&mut self, now: f64) -> Vec<Act> { if self.up_at.is_some_and(|t| now >= t) { self.up_at = None; if !self.drag { self.out.push(Act::In(InB::Button(0, false))); } } std::mem::take(&mut self.out) }

    /// One event; at the end of a report, what it comes to.
    pub fn event(&mut self, ty: u16, code: u16, v: i32, now: f64, t: &Taste) -> Vec<Act> {
        if ty == 1 && v != 2 { self.held.retain(|c| *c != code); if v != 0 { self.held.push(code); } }
        match (ty, code) {
            // (we did not read for so long that the kernel has thrown reports away)
            (0, 3) => self.lost = true,
            (0, 0) => { match self.kind { Kind::Pad => self.pad(now, t), _ => self.plain(now, t) } return std::mem::take(&mut self.out); }
            (1, 0x110..=0x117) if self.kind == Kind::Pad => { let b = match self.f.iter().filter(|f| f.on && !f.palm).count() { 2 => 1, 3 => 2, _ => match code { 0x111 => 1, 0x112 => 2, _ if t.corner && self.cornered() => 1, _ => 0 } }; if v == 1 { if self.up_at.take().is_some() { self.out.push(Act::In(InB::Button(0, false))); } self.down = Some(b); self.out.push(Act::In(InB::Button(b, true))); self.tapped = false; self.most = 9; } else if let Some(b) = self.down.take() { self.out.push(Act::In(InB::Button(b, false))); } }
            (1, 0x110..=0x117) => { let b = match code { 0x110 => 0, 0x111 => 1, 0x112 => 2, 0x113 | 0x116 => 3, _ => 4 }; self.flush(now, t); self.out.push(Act::In(InB::Button(b, v != 0))); }
            (1, 0x14a) if matches!(self.kind, Kind::Screen | Kind::Tablet) => { self.touch = v != 0; self.at_new = true; self.rel[0] = 1.0; }
            (1, 0x100..=0x15f) => {} (1, c) => if v != 2 { self.out.push(Act::Key(c as u32, v != 0)); },
            (2, 0) => self.rel[0] += v as f32, (2, 1) => self.rel[1] += v as f32,
            // (devices that turn in small steps say both; the fine one is enough)
            (2, 11) => { self.fine = true; self.wheel[1] -= v as f32 / 120.0; } (2, 12) => { self.fine = true; self.wheel[0] += v as f32 / 120.0; } (2, 8) if !self.fine => self.wheel[1] -= v as f32, (2, 6) if !self.fine => self.wheel[0] += v as f32,
            (3, 0x2f) => self.slot = (v.max(0) as usize).min(9),
            (3, 0x39) => { let f = &mut self.f[self.slot]; if v < 0 { f.on = false; } else { *f = Finger { on: true, new: true, t: now, x: f.x, y: f.y, ..Default::default() }; } }
            (3, 0x35) => { self.f[self.slot].x = v as f32; if self.kind != Kind::Pad && self.slot == 0 { self.at.0 = v as f32; self.at_new = true; } } (3, 0x36) => { self.f[self.slot].y = v as f32; if self.kind != Kind::Pad && self.slot == 0 { self.at.1 = v as f32; self.at_new = true; } }
            (3, 0) if self.kind != Kind::Pad => { self.at.0 = v as f32; self.at_new = true; } (3, 1) if self.kind != Kind::Pad => { self.at.1 = v as f32; self.at_new = true; }
            (5, 0) => self.out.push(Act::Lid(v != 0)), _ => {}
        }
        std::mem::take(&mut self.out)
    }
    /// `down`: what the kernel says is down now, a bit each. What we still take for held was let go meanwhile.
    pub fn settle(&mut self, down: &[u8], now: f64, t: &Taste) -> Vec<Act> {
        self.lost = false; let gone: Vec<u16> = self.held.iter().copied().filter(|c| down.get(*c as usize / 8).is_some_and(|b| b >> (c % 8) & 1 == 0)).collect();
        gone.into_iter().flat_map(|c| self.event(1, c, 0, now, t)).collect()
    }
    /// Does the finger that presses lie where touchpads have their right button?
    fn cornered(&self) -> bool { let v: Vec<&Finger> = self.f.iter().filter(|f| f.on).collect(); v.len() == 1 && { let k = |a: &Axis, v: f32| (v - a.min) / (a.max - a.min).max(1.0); k(&self.x, v[0].x) > 0.68 && k(&self.y, v[0].y) > 0.80 } }
    fn flush(&mut self, now: f64, t: &Taste) {
        if self.at_new { self.at_new = false; let k = |a: &Axis, v: f32| ((v - a.min) / (a.max - a.min).max(1.0)).clamp(0.0, 1.0); self.out.push(Act::At(k(&self.x, self.at.0), k(&self.y, self.at.1))); if self.rel[0] != 0.0 && matches!(self.kind, Kind::Screen | Kind::Tablet) { self.rel[0] = 0.0; let d = self.touch; self.out.push(Act::In(InB::Button(0, d))); } }
        if self.kind == Kind::Mouse && self.rel != [0.0; 2] { let dt = (now - self.last).clamp(0.0005, 0.05) as f32; self.last = now; let v = self.rel[0].hypot(self.rel[1]) / dt; self.speed += (v - self.speed) * 0.35; let k = 2f32.powf((t.speed - 0.5) * 3.0) * if t.flat { 1.0 } else { 0.72 + 0.9 * (self.speed / 2200.0).min(1.2) }; self.out.push(Act::Move(self.rel[0] * k, self.rel[1] * k)); self.rel = [0.0; 2]; }
    }
    fn plain(&mut self, now: f64, t: &Taste) { self.flush(now, t); if self.wheel != [0.0; 2] { let s = if t.natural { 1.0 } else { -1.0 }; self.out.push(Act::In(InB::Wheel(self.wheel[0] * 56.0 * s, self.wheel[1] * 56.0 * s, true))); self.wheel = [0.0; 2]; } }

    fn pad(&mut self, now: f64, t: &Taste) {
        let (mx, my) = (self.x.mm(105.0), self.y.mm(65.0)); let (w, x0) = ((self.x.max - self.x.min).max(1.0), self.x.min); let (h, y0) = ((self.y.max - self.y.min).max(1.0), self.y.min); let quiet = now - self.quiet < 0.35;
        let mut changed = false; for f in &mut self.f { if f.new { f.new = false; f.was = (f.x, f.y); f.from = f.was; changed = true; let (a, b) = ((f.x - x0) / w, (f.y - y0) / h); f.palm = quiet || (!(0.035..0.965).contains(&a)) && b > 0.08; } }
        // a thumb at the edge that then clearly moves meant it after all
        for f in &mut self.f { if f.on && f.palm && !quiet && ((f.x - f.from.0) * mx).hypot((f.y - f.from.1) * my) > 9.0 { f.palm = false; f.was = (f.x, f.y); changed = true; } }
        let on: Vec<usize> = (0..10).filter(|i| self.f[*i].on && !self.f[*i].palm).collect(); let n = on.len(); let idle = self.most == 0;
        if n > 0 && idle { self.start = now; self.path = 0.0; self.vel = (0.0, 0.0); self.last = now; if self.up_at.take().is_some() { self.drag = true; } }
        if n > self.most { self.most = n; changed = true; } let held = self.down.is_some();
        let (mut dx, mut dy) = (0.0, 0.0); for i in &on { let f = &mut self.f[*i]; dx += (f.x - f.was.0) * mx; dy += (f.y - f.was.1) * my; f.was = (f.x, f.y); } if n > 0 { dx /= n as f32; dy /= n as f32; } if held && n > 1 { let k = on.iter().map(|i| { let f = &self.f[*i]; (f.x - f.from.0).hypot(f.y - f.from.1) }).fold(0.0, f32::max); let _ = k; dx *= n as f32; dy *= n as f32; }
        let dt = (now - self.last).clamp(0.002, 0.05) as f32; self.last = now; self.path += dx.hypot(dy); let still = self.path < 0.35 && now - self.start < 0.35 && !held;
        let want = if held || self.drag { if n > 0 { Doing::Point } else { Doing::Nothing } } else { match n { 0 => Doing::Nothing, 1 => if matches!(self.doing, Doing::Scroll | Doing::Swipe(_)) { self.doing } else { Doing::Point }, 2 => if let Doing::Swipe(_) = self.doing { self.doing } else { Doing::Scroll }, n => Doing::Swipe(n as u8) } };
        if want != self.doing { match self.doing { Doing::Scroll => self.out.push(Act::In(InB::WheelEnd)), Doing::Swipe(k) => self.out.push(Act::In(InB::Swipe(k, 0.0, 0.0, true))), _ => {} } self.doing = want; self.speed = 0.0; changed = true; }
        if n > 0 && !changed && !still && (dx != 0.0 || dy != 0.0) {
            let v = dx.hypot(dy) / dt; self.speed += (v - self.speed) * 0.4;
            match self.doing {
                Doing::Point => { let k = 2f32.powf((t.speed - 0.5) * 2.4) * 8.6 * (0.55 + 1.55 * (self.speed / 190.0).min(1.25)); self.out.push(Act::Move(dx * k, dy * k)); }
                Doing::Scroll if n == 2 => { let (ax, ay) = (dx.abs(), dy.abs()); let k = 9.0 * (0.85 + 0.9 * (self.speed / 160.0).min(1.6)); let (a, b) = if ay > ax * 1.6 { (0.0, dy) } else if ax > ay * 1.6 { (dx, 0.0) } else { (dx, dy) }; self.out.push(Act::In(InB::Wheel(-a * k, -b * k, false))); }
                Doing::Swipe(m) => self.out.push(Act::In(InB::Swipe(m, dx * 11.0, dy * 11.0, false))), _ => {}
            }
        }
        if self.f.iter().all(|f| !f.on || f.palm) && !idle {
            /* (two fingers never leave at the same moment) */ let quick = now - self.start < if self.most == 2 { 0.28 } else { 0.21 } && self.path < if self.most == 2 { 2.4 } else { 1.8 } && self.most < 4 && !held; let was_drag = std::mem::take(&mut self.drag);
            if quick && t.tap && self.f.iter().all(|f| !f.on) {
                if was_drag { self.out.push(Act::In(InB::Button(0, false))); }
                if self.most == 1 { self.out.push(Act::In(InB::Button(0, true))); self.up_at = Some(now + 0.13); } else { let b = if self.most == 2 { 1 } else { 2 }; self.out.push(Act::In(InB::Button(b, true))); self.out.push(Act::In(InB::Button(b, false))); }
            } else if was_drag { self.out.push(Act::In(InB::Button(0, false))); }
            self.most = 0; self.doing = Doing::Nothing;
        }
    }
}
/// Held keys come again and again.
#[derive(Default)]
pub struct Repeat { key: Option<(u32, f64)> }
impl Repeat {
    pub fn press(&mut self, c: u32, down: bool, ok: bool, now: f64) { if down { self.key = ok.then_some((c, now + 0.36)); } else if self.key.is_some_and(|k| k.0 == c) { self.key = None; } }
    pub fn stop(&mut self) { self.key = None; }
    pub fn due(&self) -> Option<f64> { self.key.map(|k| k.1) }
    pub fn take(&mut self, now: f64) -> Option<u32> { let k = self.key.as_mut()?; if now < k.1 { return None; } k.1 = (k.1 + 0.031).max(now); Some(k.0) }
}
/// Many small ways of the hand between two pictures become four: a mouse that reports a thousand times a second does not
/// make everything under it be looked at a thousand times, and a line that somebody draws stays round.
pub fn one_way(acts: Vec<Act>) -> Vec<Act> {
    let mut v: Vec<Act> = Vec::with_capacity(acts.len()); let mut it = acts.into_iter().peekable();
    while let Some(a) = it.next() {
        let of = |a: &Act| match a { Act::Move(..) => 1, Act::At(..) => 2, _ => 0 }; let k = of(&a); if k == 0 { v.push(a); continue; } let mut run = vec![a]; while let Some(b) = it.next_if(|b| of(b) == k) { run.push(b); }
        let n = run.len().div_ceil(4); for g in run.chunks(n) { v.push(match g[g.len() - 1] { Act::Move(..) => g.iter().fold(Act::Move(0.0, 0.0), |s, m| match (s, m) { (Act::Move(x, y), Act::Move(p, q)) => Act::Move(x + p, y + q), (s, _) => s }), Act::At(x, y) => Act::At(x, y), _ => continue }); }
    } v
}
/// One device among several of the same sort.
pub type Devs = HashMap<i32, Dev>;

#[cfg(test)]
mod tests {
    use super::*; use InB::*;
    const T: Taste = Taste { speed: 0.5, flat: false, tap: true, natural: true, corner: true };
    fn pad() -> Dev { let a = |m| Axis { min: 0.0, max: m, res: 12.0, now: 0.0 }; Dev::new(Kind::Pad, a(1260.0), a(780.0)) }
    fn put(d: &mut Dev, t: f64, f: &[(u16, i32, i32, i32)]) -> Vec<Act> { let mut o = vec![]; for (s, id, x, y) in f { o.extend(d.event(3, 0x2f, *s as i32, t, &T)); if *id != 0 { o.extend(d.event(3, 0x39, *id, t, &T)); } if *id >= 0 { o.extend(d.event(3, 0x35, *x, t, &T)); o.extend(d.event(3, 0x36, *y, t, &T)); } } o.extend(d.event(0, 0, 0, t, &T)); o }
    fn b(v: &[Act]) -> Vec<InB> { v.iter().filter_map(|a| if let Act::In(i) = a { Some(*i) } else { None }).collect() }
    #[test]
    fn ways() {
        // the same way of the hand comes to the same, whether we read it at once or late
        let go = |step: usize| { let mut d = Dev::new(Kind::Mouse, Default::default(), Default::default()); let mut x = 0.0; let mut v = vec![]; for i in 0..64 { let t = i as f64 * 0.008; v.extend(d.event(2, 0, 9, t, &T)); v.extend(d.event(0, 0, 0, t, &T)); if v.len() >= step { for a in one_way(std::mem::take(&mut v)) { if let Act::Move(a, _) = a { x += a; } } } } for a in one_way(v) { if let Act::Move(a, _) = a { x += a; } } x };
        assert!((go(1) - go(12)).abs() < 0.01);
        let v = one_way(vec![Act::Move(1.0, 0.0); 16]); assert_eq!(v, vec![Act::Move(4.0, 0.0); 4]);
        let v = one_way(vec![Act::At(0.1, 0.1), Act::At(0.2, 0.2), Act::In(InB::Button(0, true)), Act::At(0.3, 0.3)]); assert_eq!(v.len(), 4);
    }
    /// Reports were lost: a key that is no longer down is let go, one that is stays, and a button goes up too.
    #[test]
    fn let_go_unseen() {
        let mut d = Dev::new(Kind::Keys, Default::default(), Default::default()); for c in [15, 42, 0x110] { d.event(1, c, 1, 0.0, &T); } d.event(1, 30, 1, 0.1, &T); d.event(1, 30, 0, 0.2, &T); d.event(0, 3, 0, 0.3, &T); assert!(d.lost); assert_eq!(d.held, [15, 42, 0x110]);
        let mut k = [0u8; 96]; k[42 / 8] |= 1 << (42 % 8); let o = d.settle(&k, 1.0, &T); assert!(o.contains(&Act::Key(15, false)) && !o.contains(&Act::Key(42, false)) && b(&o) == [Button(0, false)], "{o:?}"); assert!(!d.lost && d.held == [42]); assert!(d.settle(&k, 2.0, &T).is_empty());
    }
    #[test]
    fn touchpad() {
        let mut d = pad(); let mut o = put(&mut d, 0.0, &[(0, 5, 600, 400)]); o.extend(put(&mut d, 0.08, &[(0, -1, 0, 0)])); assert_eq!(b(&o), [Button(0, true)]); assert_eq!(b(&d.late(0.3)), [Button(0, false)]);
        // two fingers: the other button; and no movement of the pointer
        let mut o = put(&mut d, 1.0, &[(0, 6, 500, 400), (1, 7, 700, 400)]); o.extend(put(&mut d, 1.05, &[(0, 0, 502, 401)])); o.extend(put(&mut d, 1.1, &[(0, -1, 0, 0), (1, -1, 0, 0)])); assert_eq!(b(&o), [WheelEnd, Button(1, true), Button(1, false)]); assert!(!o.iter().any(|a| matches!(a, Act::Move(..))));
        // pointing: right is right
        let mut o = put(&mut d, 2.0, &[(0, 8, 300, 400)]); for i in 1..20 { o.extend(put(&mut d, 2.0 + 0.01 * i as f64, &[(0, 0, 300 + i * 10, 400)])); } o.extend(put(&mut d, 2.4, &[(0, -1, 0, 0)])); let x: f32 = o.iter().map(|a| if let Act::Move(x, y) = a { assert!(y.abs() < 0.01); *x } else { 0.0 }).sum(); assert!((100.0..500.0).contains(&x), "{x}"); assert!(b(&o).is_empty());
        // scrolling, then it glides on
        let mut o = put(&mut d, 3.0, &[(0, 9, 500, 600), (1, 10, 700, 600)]); for i in 1..15 { o.extend(put(&mut d, 3.0 + 0.01 * i as f64, &[(0, 0, 500, 600 - i * 12), (1, 0, 700, 600 - i * 12)])); } o.extend(put(&mut d, 3.2, &[(0, -1, 0, 0), (1, -1, 0, 0)])); let v = b(&o); let y: f32 = v.iter().map(|a| if let Wheel(x, y, false) = a { assert_eq!(*x, 0.0); *y } else { 0.0 }).sum(); assert!(y > 80.0, "{y}"); assert_eq!(v.last(), Some(&WheelEnd));
        // three fingers up
        let mut o = put(&mut d, 4.0, &[(0, 11, 400, 600), (1, 12, 600, 600), (2, 13, 800, 600)]); for i in 1..15 { let y = 600 - i * 12; o.extend(put(&mut d, 4.0 + 0.01 * i as f64, &[(0, 0, 400, y), (1, 0, 600, y), (2, 0, 800, y)])); } o.extend(put(&mut d, 4.3, &[(0, -1, 0, 0), (1, -1, 0, 0), (2, -1, 0, 0)])); let v = b(&o); assert!(v.iter().any(|a| matches!(a, Swipe(3, _, y, false) if *y < -5.0))); assert_eq!(v.last(), Some(&Swipe(3, 0.0, 0.0, true)));
        // the lower right corner is the right button, the rest of the lower edge is not
        for (x, k) in [(900, 1), (300, 0)] { let mut o = put(&mut d, 4.6, &[(0, 30, x, 760)]); o.extend(d.event(1, 0x110, 1, 4.65, &T)); o.extend(d.event(1, 0x110, 0, 4.7, &T)); o.extend(put(&mut d, 4.75, &[(0, -1, 0, 0)])); assert_eq!(b(&o), [Button(k, true), Button(k, false)]); }
        // tap, then hold and move: something is dragged
        let mut o = put(&mut d, 5.0, &[(0, 14, 600, 400)]); o.extend(put(&mut d, 5.06, &[(0, -1, 0, 0)])); o.extend(put(&mut d, 5.12, &[(0, 15, 600, 400)])); o.extend(d.late(5.3)); for i in 1..15 { o.extend(put(&mut d, 5.3 + 0.01 * i as f64, &[(0, 0, 600 + i * 12, 400)])); } o.extend(put(&mut d, 5.8, &[(0, -1, 0, 0)])); assert_eq!(b(&o), [Button(0, true), Button(0, false)]); assert!(o.iter().filter(|a| matches!(a, Act::Move(..))).count() > 8);
        // two quick taps are two clicks
        let mut o = put(&mut d, 6.0, &[(0, 16, 600, 400)]); o.extend(put(&mut d, 6.05, &[(0, -1, 0, 0)])); o.extend(put(&mut d, 6.13, &[(0, 17, 600, 400)])); o.extend(put(&mut d, 6.18, &[(0, -1, 0, 0)])); o.extend(d.late(6.4)); assert_eq!(b(&o), [Button(0, true), Button(0, false), Button(0, true), Button(0, false)]);
        // writing: the hand on the pad does nothing
        d.typing(7.0); let mut o = put(&mut d, 7.1, &[(0, 18, 600, 700)]); for i in 1..10 { o.extend(put(&mut d, 7.1 + 0.01 * i as f64, &[(0, 0, 600 + i, 700)])); } o.extend(put(&mut d, 7.25, &[(0, -1, 0, 0)])); assert!(o.is_empty(), "{o:?}");
        // pressed with two fingers on it
        let mut o = put(&mut d, 8.0, &[(0, 19, 500, 400), (1, 20, 700, 400)]); o.extend(d.event(1, 0x110, 1, 8.1, &T)); o.extend(d.event(0, 0, 0, 8.1, &T)); o.extend(d.event(1, 0x110, 0, 8.2, &T)); o.extend(d.event(0, 0, 0, 8.2, &T)); o.extend(put(&mut d, 8.3, &[(0, -1, 0, 0), (1, -1, 0, 0)])); assert_eq!(b(&o).iter().filter(|a| matches!(a, Button(..))).copied().collect::<Vec<_>>(), [Button(1, true), Button(1, false)]);
    }
}
