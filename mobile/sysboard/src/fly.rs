//! How a window flies. Where it is and how large it is follow springs of their own: thrown up it goes on for a while and turns
//! into its icon in a curve, while it gets small at once.
use gfx::{rect, Rect};
use sysanim::{Motion, Spring};

pub struct Fly { pub c: Motion<2>, pub s: Motion<2> }
/// From its icon to the whole screen; home; behind the finger; into the switcher and out of it; to the app beside it.
pub const OPEN: [Spring; 2] = [Spring::new(0.40, 0.90), Spring::new(0.44, 0.84)];
pub const SHUT: [Spring; 2] = [Spring::new(0.50, 0.74), Spring::new(0.36, 0.94)];
pub const HAND: [Spring; 2] = [Spring::new(0.11, 1.0), Spring::new(0.13, 1.0)];
pub const DEAL: [Spring; 2] = [Spring::new(0.42, 0.78), Spring::new(0.42, 0.86)];
pub const SIDE: [Spring; 2] = [Spring::new(0.40, 0.92), Spring::new(0.40, 0.92)];
impl Fly {
    pub fn at(r: Rect) -> Fly { Fly { c: Motion::new([r.cx(), r.cy()]).eps(0.15), s: Motion::new([r.w, r.h]).eps(0.15) } }
    pub fn rect(&self) -> Rect { let (w, h) = (self.s.x[0].max(1.0), self.s.x[1].max(1.0)); rect(self.c.x[0] - w / 2.0, self.c.x[1] - h / 2.0, w, h) }
    pub fn go(&mut self, r: Rect, how: [Spring; 2]) { self.c.spring = how[0]; self.s.spring = how[1]; self.aim(r); }
    /// The goal has moved: the way there stays what it is.
    pub fn aim(&mut self, r: Rect) { self.c.go([r.cx(), r.cy()]); self.s.go([r.w, r.h]); }
    pub fn goal(&self) -> Rect { let (c, s) = (self.c.to, self.s.to); rect(c[0] - s[0] / 2.0, c[1] - s[1] / 2.0, s[0], s[1]) }
    pub fn jump(&mut self, r: Rect) { self.c.jump([r.cx(), r.cy()]); self.s.jump([r.w, r.h]); }
    /// The finger lets go while it moves.
    pub fn toss(&mut self, v: [f32; 2]) { self.c.v = [v[0].clamp(-3600.0, 3600.0), v[1].clamp(-3600.0, 3600.0)]; self.c.moving = true; }
    /// It is there but for what no eye sees: the last hair's breadth of a spring takes as long as all of the way before.
    pub fn near(&self, r: Rect, d: f32) -> bool { let q = self.rect(); (q.x - r.x).abs() < d && (q.y - r.y).abs() < d && (q.right() - r.right()).abs() < d && (q.bottom() - r.bottom()).abs() < d && self.c.v[0].hypot(self.c.v[1]) < 90.0 && self.s.v[0].hypot(self.s.v[1]) < 120.0 }
    /// What it lies on has moved: it goes along, and its own way there stays.
    pub fn along(&mut self, was: Rect, now: Rect) { self.c.shift([now.cx() - was.cx(), now.cy() - was.cy()]); self.s.shift([now.w - was.w, now.h - was.h]); }
    pub fn moving(&self) -> bool { self.c.moving || self.s.moving }
    pub fn tick(&mut self, dt: f32) -> bool { self.c.tick(dt) | self.s.tick(dt) }
}
/// The cards of the open apps lie on one another: `d` is how many places one is away from the middle (to the left: opened before).
/// How far aside it lies, in widths of a card, and how much smaller it is.
pub fn deck(d: f32) -> (f32, f32) { if d >= 0.0 { (d * 0.94 + d * d * 0.1, 1.0) } else { let k = (1.0 - (d * 0.8).exp()) / (1.0 - (-0.8f32).exp()); (-0.83 * k, 1.0 - 0.055 * (-d).min(3.0)) } }
#[cfg(test)]
mod tests { use super::*;
    /// Thrown up it first goes higher, and lies in its icon in the end, small long before it is there.
    #[test] fn thrown() { let mut f = Fly::at(rect(60.0, 200.0, 260.0, 560.0)); f.go(rect(300.0, 700.0, 60.0, 60.0), SHUT); f.toss([0.0, -2400.0]); let (mut top, mut small) = (f32::MAX, 0.0); for i in 0..400 { f.tick(1.0 / 120.0); top = top.min(f.c.x[1]); if small == 0.0 && f.s.x[0] < 80.0 { small = i as f32; } } assert!(top < 440.0, "{top}"); assert!(small > 5.0 && small < 45.0, "{small}"); assert!(!f.moving()); let r = f.rect(); assert!((r.x - 300.0).abs() < 0.2 && (r.w - 60.0).abs() < 0.2); }
    /// Further left is further away, but never by much more; and nothing jumps in the middle.
    #[test] fn dealt() { let mut was = f32::MIN; for i in -60..30 { let (x, z) = deck(i as f32 / 10.0); assert!(x > was && z <= 1.0 && z > 0.8); was = x; } assert!((deck(-1.0).0 + 0.83).abs() < 0.001 && deck(-6.0).0 > -1.6); }
}
