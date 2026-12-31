//! The picture of the screen that was just taken: a flash, and it gets small in the lower corner. A tap opens it, up shares it,
//! to the side puts it away; after a moment it goes by itself. The app behind it can be used all the while.
use gfx::{geom::rect, white, black, Rect, Rec};
use sysanim::{Anim, Spring};

pub struct Shot { grow: Anim, side: Anim, flash: Anim, left: f32, pub held: bool }
impl Default for Shot { fn default() -> Shot { let a = |r, d| Anim::at(1.0).with(Spring::new(r, d)).eps(0.001); Shot { grow: a(0.5, 0.78), side: a(0.4, 0.86), flash: Anim::at(0.0).with(Spring::new(0.34, 1.0)).eps(0.002), left: 0.0, held: false } } }
impl Shot {
    pub fn taken(&mut self) { self.grow.snap(0.0); self.grow.set(1.0); self.side.snap(0.0); self.flash.snap(1.0); self.flash.set(0.0); self.left = 3.8; self.held = false; }
    pub fn on(&self) -> bool { self.side.val() < 0.995 }
    pub fn tick(&mut self, dt: f32) -> bool { if !self.on() { return false; } if !self.held { self.left -= dt; if self.left <= 0.0 && self.side.goal() < 0.5 { self.side.set(1.0); } } self.grow.tick(dt); self.side.tick(dt); self.flash.tick(dt); true }
    /// Where it lies on a screen of this size.
    pub fn at(&self, w: f32, h: f32) -> Rect { let k = self.grow.val(); let (sw, sh) = (w * 0.27, h * 0.27); let m = |a: f32, b: f32| a + (b - a) * k; let r = rect(m(0.0, 18.0), m(0.0, h - sh - 40.0), m(w, sw), m(h, sh)); r.shift(-self.side.val() * (sw + 60.0), 0.0) }
    pub fn hit(&self, x: f32, y: f32, w: f32, h: f32) -> bool { self.on() && self.side.goal() < 0.5 && self.at(w, h).inset(-6.0).has(x, y) }
    /// Under the finger.
    pub fn moved(&mut self, dx: f32, w: f32) { self.side.snap((-dx / (w * 0.27 + 60.0)).clamp(-0.12, 1.0)); }
    /// Let go of. What is wanted with it: "open", "share", or nothing.
    pub fn free(&mut self, dx: f32, dy: f32, vx: f32) -> &'static str { self.held = false; let tap = dx.hypot(dy) < 9.0; if tap || dy < -40.0 { self.side.set(1.0); return if tap { "open" } else { "share" }; } self.side.set(if vx < -160.0 || self.side.val() > 0.4 { 1.0 } else { self.left = 2.0; 0.0 }); "" }
    pub fn draw(&self, c: &mut Rec, w: f32, h: f32) {
        if !self.on() { return; } let r = self.at(w, h); let k = self.grow.val().clamp(0.0, 1.0); let rad = 44.0 + (15.0 - 44.0) * k;
        if let Some(i) = gfx::assets::picture("shot") { c.shadow(r, rad, 26.0, 8.0, black(0.4 * k), true); let e = 3.0 * k; c.fill(r.inset(-e), rad + e, white(0.92)); c.image(&i, None, r, rad, None); }
        let f = self.flash.val(); if f > 0.004 { c.fill(rect(0.0, 0.0, w, h), 0.0, white(f.clamp(0.0, 1.0) * 0.8)); }
    }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn it_goes_by_itself_and_with_the_finger() {
        let mut s = Shot::default(); assert!(!s.on()); s.taken(); assert!(s.on()); for _ in 0..200 { s.tick(0.01); } let r = s.at(384.0, 832.0); assert!((r.w - 103.68).abs() < 0.5 && s.hit(r.cx(), r.cy(), 384.0, 832.0)); assert!(!s.hit(300.0, 100.0, 384.0, 832.0)); for _ in 0..400 { s.tick(0.01); } assert!(!s.on());
        s.taken(); for _ in 0..80 { s.tick(0.01); } assert_eq!(s.free(1.0, 2.0, 0.0), "open"); s.taken(); s.held = true; s.moved(-120.0, 384.0); assert_eq!(s.free(-120.0, 4.0, -300.0), ""); for _ in 0..80 { s.tick(0.01); } assert!(!s.on()); s.taken(); assert_eq!(s.free(3.0, -60.0, 0.0), "share");
    }
}
