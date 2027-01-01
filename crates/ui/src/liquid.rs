//! A menu that is a drop of glass: the button it belongs to lets go of it, it flies to its place while it grows, is a little too large
//! for a moment and comes to rest; on the way back it runs into the button again. What is written on it is seen through its bent edge.
//! (`gfx::Pour` cuts the drop; where the card cannot do that, `pour` says so and the menu grows in the plain way.)
use gfx::{rect, Look, Pour, Rec, Rect};
use sysanim::{curve::ramp, Anim, Motion, Spring};

pub struct Liquid { from: Rect, to: Rect, rad: f32, at: Motion<2>, size: Motion<2>, /// how molten it still is; how much of what is written on it is there
    heat: Anim, ink: Anim, back: bool, t: f32 }
const fn mix(a: f32, b: f32, k: f32) -> f32 { a + (b - a) * k }
impl Liquid {
    /// `from`: the button (or the spot under the finger); `to`: where it comes to rest, with corners of `rad`.
    pub fn new(from: Rect, to: Rect, rad: f32) -> Liquid {
        let mut at = Motion::new([from.cx(), from.cy()]).with(Spring::new(0.34, 0.80)).eps(0.05); let mut size = Motion::new([from.w * 0.72, from.h * 0.72]).with(Spring::new(0.35, 0.66)).eps(0.05); at.go([to.cx(), to.cy()]); size.go([to.w, to.h]);
        let mut heat = Anim::at(1.0).with(Spring::new(0.52, 1.0)).eps(0.004); heat.set(0.0); let mut ink = Anim::at(0.0).with(Spring::new(0.24, 1.0)).eps(0.004); ink.later([1.0], 0.03); Liquid { from, to, rad, at, size, heat, ink, back: false, t: 0.0 }
    }
    /// It has become longer, or has to lie elsewhere.
    pub fn aim(&mut self, to: Rect) { if self.to != to { self.to = to; if !self.back { self.at.go([to.cx(), to.cy()]); self.size.go([to.w, to.h]); } } }
    pub fn shut(&mut self) { if self.back { return; } self.back = true; self.t = 0.0; self.ink.set_with(0.0, Spring::new(0.13, 1.0)); self.heat.set_with(1.0, Spring::new(0.18, 1.0)); self.at.spring = Spring::new(0.34, 0.92); self.at.later([self.from.cx(), self.from.cy()], 0.025); self.size.go_with([self.from.w * 0.86, self.from.h * 0.86], Spring::new(0.27, 0.94)); }
    pub fn tick(&mut self, dt: f32) -> bool { self.t += dt; self.at.tick(dt) | self.size.tick(dt) | self.heat.tick(dt) | self.ink.tick(dt) }
    pub fn moving(&self) -> bool { self.at.moving || self.size.moving || self.heat.moving || self.ink.moving }
    /// It is back where it came from.
    pub fn over(&self) -> bool { self.back && self.far() < 0.02 }
    /// 0: in the button, 1: out.
    fn far(&self) -> f32 { let (f, t) = (&self.from, &self.to); let p = |x: f32, a: f32, b: f32| if (b - a).abs() > 8.0 { ((x - a) / (b - a)).clamp(0.0, 1.0) } else { 0.0 }; p(self.size.x[0], f.w * 0.86, t.w).max(p(self.size.x[1], f.h * 0.86, t.h)).max((self.at.x[0] - f.cx()).hypot(self.at.x[1] - f.cy()) / (t.cx() - f.cx()).hypot(t.cy() - f.cy()).max(8.0)).min(1.0) }
    /// How much of the button is missing because it is the drop now.
    pub fn lent(&self) -> f32 { if self.back { ramp(self.far(), 0.03, 0.30) } else { ramp(self.t, 0.0, 0.05) } }
    /// Draw it while it moves. `shade`: how dark the shadow is, how wide, how far below. False: it lies still (or this cannot be done here);
    /// then it is drawn like anything else.
    pub fn pour(&self, c: &mut Rec, look: Look, shade: [f32; 3], rim: f32, inside: &mut dyn FnMut(&mut Rec)) -> bool {
        if !self.moving() || sysanim::reduce_motion() || !c.sheet() { return false; } let (f, to) = (self.from, self.to); let far = self.far();
        let sheet = { let b = f.or(&to); rect(b.x - 30.0, b.y - 30.0, b.w + 60.0, b.h + 60.0) }; c.with(|c| c.glass(sheet, [0.0; 4], look));
        let [x, y] = self.at.x; let heat = self.heat.val().clamp(0.0, 1.0); let ink = self.ink.val().clamp(0.0, 1.0); if ink > 0.004 { c.with(|c| { c.fade(ink); c.shift(x - to.cx(), y - to.cy()); inside(c); }); }
        // stretched along its way, and held along it
        let [vx, vy] = self.at.v; let v = vx.hypot(vy); let (mut w, mut h) = (self.size.x[0].max(8.0), self.size.x[1].max(8.0)); let small = 1.0 - ramp(w.min(h) / to.w.min(to.h).max(1.0), 0.35, 0.95); let run = ramp(v, 120.0, 1500.0) * small; let up = vy.abs() > vx.abs(); let long = 1.0 + 0.24 * run;
        if up { h *= long; w /= long; } else { w *= long; h /= long; } let turn = if v < 1.0 { 0.0 } else if up { (-vx * vy.signum()).atan2(vy.abs()) } else { (vy * vx.signum()).atan2(vx.abs()) }; let half = w.min(h) / 2.0; let round = mix(self.rad.min(half), half, small);
        let even = |k: f32| (round * (1.0 - k * run)).max(4.0); let neck = if self.back { 1.0 - ramp(far, 0.10, 0.42) } else { 1.0 - ramp(self.t, 0.0, 0.09) };
        let with = if neck > 0.01 { let k = 0.35 + 0.65 * neck; rect(f.cx() - f.w * k / 2.0, f.cy() - f.h * k / 2.0, f.w * k, f.h * k) } else { Rect::default() }; let hot = ramp(heat, 0.0, 1.0);
        c.pour(Pour { body: rect(x - w / 2.0, y - h / 2.0, w, h), rad: [even(0.0), even(0.30), even(0.08), even(0.22)], turn: turn.clamp(-0.45, 0.45) * run * (150.0 / w.max(h)).min(1.0), wobble: half * 0.07 * run, with, with_rad: f.h.min(f.w) / 2.0 * (0.35 + 0.65 * neck), melt: 30.0, lens: 30.0 * hot, edge: 30.0, blur: 8.0 * ramp(heat, 0.35, 1.0), rim, shade, a: if self.back { ramp(far, 0.0, 0.12) } else { 1.0 }, sheet }); true
    }
}
#[cfg(test)]
mod tests { use super::*;
    /// It reaches its place, is larger than that for a moment, and runs back into the button.
    #[test] fn there_and_back() {
        let (from, to) = (rect(320.0, 50.0, 40.0, 40.0), rect(140.0, 96.0, 220.0, 300.0)); let mut l = Liquid::new(from, to, 20.0); let mut most = 0.0f32; let mut n = 0; while l.tick(1.0 / 120.0) { most = most.max(l.size.x[1]); n += 1; assert!(n < 240, "never rests"); }
        assert!(most > 306.0 && most < 345.0, "{most}"); assert!((l.size.x[0] - 220.0).abs() < 0.2 && (l.at.x[1] - to.cy()).abs() < 0.2 && !l.over() && l.lent() == 1.0); l.shut(); let mut n = 0; while !l.over() { l.tick(1.0 / 120.0); n += 1; assert!(n < 90, "never back"); } assert!(l.lent() < 0.01);
    }
}
