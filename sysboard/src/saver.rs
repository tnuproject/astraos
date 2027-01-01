//! What moves over the screen while nobody is there: slow waves and lights, or
//! the user's own pictures, and the time.
use crate::board::*;
use crate::lang;
use gfx::{art::Art, black, rect, white, Image, Lay, Rec, Rect, Style};
use std::path::PathBuf;
use std::sync::Arc;
use sysanim::{Anim, Spring};

const RATE: f32 = 1.0 / 30.0;
/// One picture is seen for this long.
const EACH: f32 = 11.0;
/// The waves are painted so wide and are then made larger: they are soft.
const WIDE: f32 = 900.0;
/// How wide the next picture is, after one of `wide` took `took` seconds: nobody is there, so the processor is to rest.
fn wide(wide: f32, took: f32) -> f32 { if took > RATE * 0.4 { (wide * (RATE * 0.3 / took).sqrt().max(0.5)).max(240.0) } else if took < RATE * 0.1 { (wide * 1.2).min(WIDE) } else { wide } }
pub struct Saver { pub on: bool, a: Anim, t: f32, next: f32, wide: f32, art: Option<Art>, img: Option<Arc<Image>>, all: Vec<PathBuf>, at: usize, since: f32, now: Option<(Arc<Image>, usize)>, old: Option<(Arc<Image>, usize)> }
impl Saver {
    pub fn pass(&mut self, dt: f32) { if self.on { self.t += dt; self.next -= dt; self.since += dt; } }
    pub fn new() -> Saver { Saver { on: false, a: Anim::at(0.0).with(Spring::new(1.4, 1.0)), t: 0.0, next: 0.0, wide: WIDE, art: None, img: None, all: vec![], at: 0, since: 0.0, now: None, old: None } }
    pub fn there(&self) -> bool { self.on || self.a.moving || self.a.val() > 0.0 }
    pub fn covers(&self) -> bool { self.a.val() >= 0.999 }
}
fn pictures() -> Vec<PathBuf> {
    fn walk(d: &std::path::Path, deep: u8, o: &mut Vec<PathBuf>) { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); let n = e.file_name(); let n = n.to_string_lossy(); if n.starts_with('.') || o.len() > 2000 { continue; } if p.is_dir() { if deep > 0 { walk(&p, deep - 1, o); } } else if matches!(n.rsplit('.').next().unwrap_or("").to_lowercase().as_str(), "jpg" | "jpeg" | "png" | "webp") && e.metadata().is_ok_and(|m| m.len() > 60_000) { o.push(p); } } }
    let mut v = vec![]; walk(&crate::conf::pictures(), 2, &mut v); let mut z = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u64) | 1; for i in (1..v.len()).rev() { z ^= z << 13; z ^= z >> 7; z ^= z << 17; v.swap(i, (z % (i as u64 + 1)) as usize); } v
}
impl Board {
    pub fn saver_start(&mut self) {
        if self.saver.on || self.setup.is_some() { return; } let s = &mut self.saver; s.on = true; s.t = 0.0; s.next = 0.0; s.a.set_with(1.0, Spring::new(1.4, 1.0)); s.now = None; s.old = None; s.at = 0; s.since = EACH;
        s.all = if self.conf.saver == "photos" { pictures() } else { vec![] }; s.art = if s.all.is_empty() { gfx::art::find(&self.conf.wallpaper, true).or_else(|| gfx::art::find("bloom", true)) } else { None }; self.close_panels(); self.dirty = true;
    }
    pub fn saver_end(&mut self) { if !self.saver.on { return; } self.saver.on = false; self.saver.a.set_with(0.0, Spring::new(0.34, 1.0)); self.dirty = true; }
    pub fn saver_tick(&mut self, dt: f32) -> bool {
        let c = &self.conf; if !self.saver.on && !c.saver.is_empty() && c.saver_after > 0 && self.idle > c.saver_after as f32 && !self.host.sys.awake && !self.host.busy && !crate::portal::held() && !self.lock.on && self.power.is_none() { self.saver_start(); }
        let (w, h) = (self.screen.w, self.screen.h); let s = &mut self.saver; if !s.there() { if s.img.is_some() || s.now.is_some() { *s = Saver::new(); } return false; } let go = s.a.tick(dt); s.t += dt; s.next -= dt; s.since += dt; let mut due = false;
        if s.next <= 0.0 { s.next = RATE; due = true; if let Some(a) = &s.art {
            let t0 = std::time::Instant::now(); let k = (s.wide / w.max(1) as f32).min(1.0); s.img = Some(a.later(s.t).paint_with((w as f32 * k) as i32, (h as f32 * k) as i32, true)); let took = t0.elapsed().as_secs_f32(); s.wide = wide(s.wide, took); s.next = s.next.max(took * 2.0);
        } }
        if s.since >= EACH && !s.all.is_empty() { let p = s.all[s.at % s.all.len()].to_string_lossy().into_owned(); match gfx::assets::fetch(&p, w.max(h) as f32) { Ok(i) => { s.old = s.now.take(); s.now = Some((i, s.at)); s.at += 1; s.since = 0.0; } Err(true) => {} Err(false) => { s.all.remove(s.at % s.all.len()); if s.all.is_empty() { s.art = gfx::art::find("bloom", true); } } } }
        ui::later(s.next); go || due
    }
    pub fn saver_draw(&mut self, c: &mut Rec) {
        let s = &self.saver; let k = s.a.val().clamp(0.0, 1.0); if k < 0.003 { return; } let full = rect(0.0, 0.0, self.w, self.h); let f = c.fluid; c.fluid = true;
        c.with(|c| {
            c.fade(k); if s.art.is_none() { c.fill(full, 0.0, black(1.0)); } if let Some(i) = &s.img { c.image(i, None, full, 0.0, None); }
            // (each picture comes slowly nearer, or goes slowly away)
            let show = |c: &mut Rec, (i, n): &(Arc<Image>, usize), t: f32, a: f32| { let q = (t / (EACH + 2.0)).clamp(0.0, 1.0); let z = if n % 2 == 0 { 1.0 + 0.10 * q } else { 1.10 - 0.10 * q }; let (iw, ih) = i.size(); let r = (self.w / iw).max(self.h / ih); let side = if n % 3 == 0 { 0.02 } else { -0.02 } * q; let o: Rect = full.mid(iw * r * z, ih * r * z).shift(side * self.w, 0.0); c.with(|c| { c.fade(a); c.image(i, None, o, 0.0, None); }); };
            let a = sysanim::curve::both((s.since / 1.8).clamp(0.0, 1.0)); if let Some(o) = &s.old { if a < 1.0 { show(c, o, s.since + EACH, 1.0); } } if let Some(n) = &s.now { show(c, n, s.since, a); }
            let tm = self.time; let big = (self.h * 0.16).clamp(90.0, 210.0); let (x, y) = (self.w * 0.055, self.h * 0.93); let t = gfx::text(&lang::face(&tm, self.conf.h24), &Style { face: gfx::clock_face(self.conf.clock().0), ..Style::new(big, self.conf.clock().1) }, &Lay::default()); let d = gfx::text(&lang::long_day(&tm), &Style::new(big * 0.17, 600), &Lay::default()); if s.art.is_none() { c.shadow(rect(x, y - t.h * 0.8, t.w, t.h * 0.6), t.h * 0.3, t.h * 0.7, 0.0, black(0.42), true); } c.text(&t, x - big * 0.03, y - t.h, white(0.95)); c.text(&d, x, y - t.h - d.h * 0.7, white(0.82));
        }); c.fluid = f;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// What a picture costs goes with its surface; `all`: a second for one as wide as WIDE.
    fn settles(all: f32) -> (f32, f32) { let mut w = WIDE; for _ in 0..40 { w = wide(w, all * (w / WIDE).powi(2)); } (w, all * (w / WIDE).powi(2)) }
    #[test] fn nobody_is_there() {
        assert_eq!(settles(0.002).0, WIDE); let (w, t) = settles(0.03); assert!(w > 500.0 && t < RATE * 0.45, "{w} {t}"); let (w, t) = settles(0.16); assert!((240.0..400.0).contains(&w) && t < RATE * 0.45, "{w} {t}"); assert_eq!(settles(5.0).0, 240.0);
    }
}
