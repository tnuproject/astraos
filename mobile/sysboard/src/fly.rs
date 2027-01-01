//! How a window flies. Where it is and how large it is follow springs of their own: thrown up it goes on for a while and turns
//! into its icon in a curve, while it gets small at once. And it is soft: each of its corners hangs on that by a spring of its own.
//! On the way out the far ones run ahead and those at the icon stay behind, on the way home it is the other way round, so that it
//! is drawn out of its icon and back into it. Nothing of that is a film: caught halfway it goes on from the shape it has.
use gfx::{rect, Rect};
use sysanim::{Motion, Spring};

pub struct Fly { pub c: Motion<2>, pub s: Motion<2>, /// the corners as they are seen (upper left, upper right, lower right, lower left), and how long the spring of each is
    e: [Motion<2>; 4], hang: [f32; 4] }
/// From its icon to the whole screen; home; behind the finger; into the switcher and out of it; to the app beside it.
pub const OPEN: [Spring; 2] = [Spring::new(0.47, 0.96), Spring::new(0.48, 0.90)];
pub const SHUT: [Spring; 2] = [Spring::new(0.52, 0.76), Spring::new(0.38, 0.95)];
pub const HAND: [Spring; 2] = [Spring::new(0.11, 1.0), Spring::new(0.13, 1.0)];
pub const DEAL: [Spring; 2] = [Spring::new(0.42, 0.78), Spring::new(0.42, 0.86)];
pub const SIDE: [Spring; 2] = [Spring::new(0.40, 0.92), Spring::new(0.40, 0.92)];
/// The springs of the corner that leads and of the one that comes last.
const SOON: f32 = 0.05; const LATE: f32 = 0.30;
fn corners(r: Rect) -> [[f32; 2]; 4] { [[r.x, r.y], [r.right(), r.y], [r.right(), r.bottom()], [r.x, r.bottom()]] }
impl Fly {
    pub fn at(r: Rect) -> Fly { Fly { c: Motion::new([r.cx(), r.cy()]).eps(0.15), s: Motion::new([r.w, r.h]).eps(0.15), e: corners(r).map(|p| Motion::new(p).eps(0.15)), hang: [0.0; 4] } }
    pub fn rect(&self) -> Rect { let (w, h) = (self.s.x[0].max(1.0), self.s.x[1].max(1.0)); rect(self.c.x[0] - w / 2.0, self.c.x[1] - h / 2.0, w, h) }
    pub fn go(&mut self, r: Rect, how: [Spring; 2]) { self.c.spring = how[0]; self.s.spring = how[1]; self.aim(r); }
    /// It is soft from now on: the corners near `p` come first, or last. `k`: how soft (0: a board).
    pub fn soft(&mut self, p: [f32; 2], first: bool, room: Rect, k: f32) { let d = corners(room).map(|q| (q[0] - p[0]).hypot(q[1] - p[1])); let (lo, hi) = (d.iter().cloned().fold(f32::MAX, f32::min), d.iter().cloned().fold(0.0, f32::max)); self.hang = d.map(|d| { let n = (d - lo) / (hi - lo).max(1.0); (SOON + (LATE - SOON) * if first { n } else { 1.0 - n }) * k }); }
    pub fn stiff(&mut self) { self.hang = [0.0; 4]; }
    /// The goal has moved: the way there stays what it is.
    pub fn aim(&mut self, r: Rect) { self.c.go([r.cx(), r.cy()]); self.s.go([r.w, r.h]); }
    pub fn goal(&self) -> Rect { let (c, s) = (self.c.to, self.s.to); rect(c[0] - s[0] / 2.0, c[1] - s[1] / 2.0, s[0], s[1]) }
    pub fn jump(&mut self, r: Rect) { self.c.jump([r.cx(), r.cy()]); self.s.jump([r.w, r.h]); for (e, p) in self.e.iter_mut().zip(corners(r)) { e.jump(p); } }
    /// The finger lets go while it moves.
    pub fn toss(&mut self, v: [f32; 2]) { self.c.v = [v[0].clamp(-3600.0, 3600.0), v[1].clamp(-3600.0, 3600.0)]; self.c.moving = true; }
    /// It is there but for what no eye sees: the last hair's breadth of a spring takes as long as all of the way before.
    pub fn near(&self, r: Rect, d: f32) -> bool { let q = self.rect(); (q.x - r.x).abs() < d && (q.y - r.y).abs() < d && (q.right() - r.right()).abs() < d && (q.bottom() - r.bottom()).abs() < d && self.c.v[0].hypot(self.c.v[1]) < 90.0 && self.s.v[0].hypot(self.s.v[1]) < 120.0 && self.e.iter().zip(corners(r)).all(|(e, p)| (e.x[0] - p[0]).abs() < d && (e.x[1] - p[1]).abs() < d) }
    /// What it lies on has moved: it goes along, and its own way there stays.
    pub fn along(&mut self, was: Rect, now: Rect) { let a = corners(self.rect()); self.c.shift([now.cx() - was.cx(), now.cy() - was.cy()]); self.s.shift([now.w - was.w, now.h - was.h]); let b = corners(self.rect()); for ((e, a), b) in self.e.iter_mut().zip(a).zip(b) { e.shift([b[0] - a[0], b[1] - a[1]]); } }
    pub fn moving(&self) -> bool { self.c.moving || self.s.moving || self.e.iter().any(|e| e.moving) }
    pub fn tick(&mut self, dt: f32) -> bool {
        let m = self.c.tick(dt) | self.s.tick(dt); let calm = sysanim::reduce_motion(); let mut soft = false; let at = corners(self.rect());
        for ((e, p), h) in self.e.iter_mut().zip(at).zip(self.hang) { if calm || h <= 0.001 && !e.moving { e.jump(p); continue; } e.spring = Spring::new(h.max(0.06), 0.86); e.go(p); if m { e.moving = true; } soft |= e.tick(dt); } m | soft
    }
    /// Its corners as they are seen, and the upright rectangle that is nearest to them.
    pub fn shape(&self) -> (Rect, [[f32; 2]; 4]) {
        let (b, r) = (corners(self.rect()), self.rect()); let (mx, my) = (r.w * 0.40, r.h * 0.40); let lim = |d: f32, m: f32| if m > 0.0 { m * (d / m).tanh() } else { 0.0 };
        let mut q = b; for i in 0..4 { q[i] = [b[i][0] + lim(self.e[i].x[0] - b[i][0], mx), b[i][1] + lim(self.e[i].x[1] - b[i][1], my)]; }
        let (x0, x1, y0, y1) = ((q[0][0] + q[3][0]) / 2.0, (q[1][0] + q[2][0]) / 2.0, (q[0][1] + q[1][1]) / 2.0, (q[2][1] + q[3][1]) / 2.0); (rect(x0, y0, (x1 - x0).max(1.0), (y1 - y0).max(1.0)), q)
    }
}
/// The cards of the open apps lie on one another: `d` is how many places one is away from the middle (to the left: opened before).
/// How far aside it lies, in widths of a card, and how much smaller it is.
pub fn deck(d: f32) -> (f32, f32) { if d >= 0.0 { (d * 0.94 + d * d * 0.1, 1.0) } else { let k = (1.0 - (d * 0.8).exp()) / (1.0 - (-0.8f32).exp()); (-0.83 * k, 1.0 - 0.055 * (-d).min(3.0)) } }
#[cfg(test)]
mod tests { use super::*;
    /// Thrown up it first goes higher, and lies in its icon in the end, small long before it is there.
    #[test] fn thrown() { let mut f = Fly::at(rect(60.0, 200.0, 260.0, 560.0)); f.go(rect(300.0, 700.0, 60.0, 60.0), SHUT); f.toss([0.0, -2400.0]); let (mut top, mut small) = (f32::MAX, 0.0); for i in 0..400 { f.tick(1.0 / 120.0); top = top.min(f.c.x[1]); if small == 0.0 && f.s.x[0] < 80.0 { small = i as f32; } } assert!(top < 440.0, "{top}"); assert!(small > 5.0 && small < 45.0, "{small}"); assert!(!f.moving()); let r = f.rect(); assert!((r.x - 300.0).abs() < 0.2 && (r.w - 60.0).abs() < 0.2); }
    /// Out of an icon at the lower right edge: the far corner runs ahead, the one at the icon stays behind, the upper edge is wider than
    /// the lower one; it never folds over, also when it is called back halfway; and in the end it is as straight as it ever was.
    #[test] fn soft() {
        let (full, icon) = (rect(0.0, 0.0, 384.0, 832.0), rect(300.0, 740.0, 60.0, 60.0)); let mut f = Fly::at(icon); f.go(full, OPEN); f.soft([330.0, 770.0], false, full, 1.0); let mut lean = 0.0f32;
        let good = |f: &Fly| { let (_, q) = f.shape(); let t = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]); [t(q[0], q[1], q[2]), t(q[1], q[2], q[3]), t(q[2], q[3], q[0]), t(q[3], q[0], q[1])].iter().all(|v| *v > 0.0) };
        for _ in 0..14 { f.tick(1.0 / 120.0); let (_, q) = f.shape(); lean = lean.max((q[1][0] - q[0][0]) - (q[2][0] - q[3][0])); assert!(good(&f)); } assert!(lean > 25.0, "{lean}"); f.go(icon, SHUT); f.soft([330.0, 770.0], true, full, 1.0); for _ in 0..10 { f.tick(1.0 / 120.0); assert!(good(&f)); } f.go(full, OPEN); f.soft([330.0, 770.0], false, full, 1.0);
        for _ in 0..400 { f.tick(1.0 / 120.0); assert!(good(&f)); } assert!(!f.moving()); assert_eq!(f.shape().0, full);
    }
    /// Further left is further away, but never by much more; and nothing jumps in the middle.
    #[test] fn dealt() { let mut was = f32::MIN; for i in -60..30 { let (x, z) = deck(i as f32 / 10.0); assert!(x > was && z <= 1.0 && z > 0.8); was = x; } assert!((deck(-1.0).0 + 0.83).abs() < 0.001 && deck(-6.0).0 > -1.6); }
}
