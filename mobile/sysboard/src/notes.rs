//! Notices, as cards one below the other. They hang on springs: a finger pulls one aside, and the others close up.
use crate::host::{App, Note};
use crate::pic::*;
use gfx::{rect, white, Align, Rec, Rect};
use sysanim::{Anim, Gel, Spring};
use tongue::t;

pub struct Card { pub note: Note, y: Anim, pub dx: Anim, there: Anim, pub gel: Gel, press: Anim, gone: bool }
#[derive(Default)]
pub struct Notes { pub cards: Vec<Card>, pub icons: Vec<(String, String, String)>, pub top: f32 }
const H: f32 = 74.0; const GAP: f32 = 9.0; const SIDE: f32 = 14.0;
impl Notes {
    pub fn set(&mut self, v: Vec<Note>, apps: &[App]) {
        for c in &mut self.cards { if !c.gone && !v.iter().any(|n| n.id == c.note.id) { c.gone = true; c.there.set_with(0.0, Spring::new(0.26, 1.0)); } }
        let mut out = vec![]; for n in v { match self.cards.iter().position(|c| c.note.id == n.id && !c.gone) { Some(i) => { let mut c = self.cards.remove(i); c.note = n; out.push(c); } None => { let mut there = Anim::at(0.0).with(Spring::new(0.46, 0.68)); there.set(1.0); out.push(Card { note: n, y: Anim::at(f32::NAN).with(Spring::new(0.42, 0.74)), dx: Anim::at(0.0).with(Spring::new(0.4, 0.72)), there, gel: Gel::default(), press: Anim::at(0.0), gone: false }); } } }
        out.append(&mut self.cards); self.cards = out; self.icons = apps.iter().map(|a| (a.id.clone(), a.name.clone(), a.icon.clone())).collect(); self.lay();
    }
    fn lay(&mut self) { let mut y = 0.0; for c in self.cards.iter_mut().filter(|c| !c.gone) { if c.y.val().is_nan() { c.y.snap(y); } else { c.y.set(y); } y += H + GAP; } }
    pub fn high(&self) -> f32 { self.cards.iter().filter(|c| !c.gone).count() as f32 * (H + GAP) }
    pub fn rect(&self, i: usize, w: f32) -> Rect { let c = &self.cards[i]; rect(SIDE, self.top + c.y.val(), w - 2.0 * SIDE, H) }
    pub fn hit(&self, x: f32, y: f32, w: f32) -> Option<usize> { (0..self.cards.len()).find(|i| !self.cards[*i].gone && self.rect(*i, w).has(x, y)) }
    pub fn press(&mut self, i: usize, on: bool) { if let Some(c) = self.cards.get_mut(i) { if on { c.press.down() } else { c.press.up() } } }
    pub fn pull(&mut self, i: usize, dx: f32, dy: f32, w: f32) { if let Some(c) = self.cards.get_mut(i) { c.dx.snap(if dx.abs() < w { dx } else { w * dx.signum() }); c.gel.pull(dx * 0.4, dy, w, H); } }
    /// Let go: thrown far enough it leaves, and its number is returned.
    pub fn release(&mut self, i: usize, v: f32, w: f32) -> Option<u32> { let c = self.cards.get_mut(i)?; c.gel.free(); let x = c.dx.val(); if (x + v * 0.12).abs() > w * 0.45 { c.dx.set_with((w * 1.1).copysign(x), Spring::new(0.3, 1.0)); c.dx.v[0] = v; c.gone = true; c.there.set_with(0.0, Spring::new(0.34, 1.0)); let id = c.note.id; self.lay(); return Some(id); } c.dx.set_with(0.0, Spring::new(0.42, 0.66)); c.dx.v[0] = v; None }
    pub fn tick(&mut self, dt: f32) -> bool { let mut m = false; for c in &mut self.cards { m |= c.y.tick(dt) | c.dx.tick(dt) | c.there.tick(dt) | c.gel.tick(dt) | c.press.tick(dt); } self.cards.retain(|c| !(c.gone && c.there.val() < 0.01)); m }
    /// On the lock there is no word about there being none.
    pub fn draw_if(&self, c: &mut Rec, w: f32, dark: bool) { if !self.cards.is_empty() { self.draw(c, w, dark); } }
    pub fn draw(&self, c: &mut Rec, w: f32, dark: bool) {
        for (i, n) in self.cards.iter().enumerate().rev() { let r = self.rect(i, w); let k = n.there.val(); if k < 0.01 { continue; } c.with(|c| {
            c.fade(k.clamp(0.0, 1.0) * (1.0 - ramp(n.dx.val().abs(), w * 0.45, w * 1.0))); c.shift(n.dx.val(), 0.0); let z = (0.86 + 0.14 * k) * (1.0 - 0.03 * n.press.val()); c.zoom(z, r.cx(), r.cy()); let g = n.gel.shape(r.w, r.h); let q = rect(r.x + g[0], r.y + g[1], g[2], g[3]);
            glass(c, q, 25.0, dark); let (name, ic) = self.icons.iter().find(|a| a.0 == n.note.app).map_or(("", "app"), |a| (a.1.as_str(), a.2.as_str())); icon(c, ic, name, rect(q.x + 12.0, q.cy() - 21.0, 42.0, 42.0)); let x = q.x + 65.0; let wide = q.right() - 14.0 - x;
            let end = word_w(&n.note.when, 12.0); word(c, &n.note.title, 14.5, 600, Align::Start, rect(x, q.y + 13.0, wide - end - 8.0, 20.0), white(1.0)); word(c, &n.note.when, 12.0, 500, Align::End, rect(q.right() - 14.0 - end - 4.0, q.y + 15.0, end + 4.0, 18.0), white(0.6)); words(c, &n.note.text, 13.5, 400, Align::Start, rect(x, q.y + 33.5, wide, 34.0), 1, white(0.86));
        }); }
        if self.cards.is_empty() { word(c, &t("No notifications"), 14.0, 500, Align::Center, rect(0.0, self.top + 20.0, w, 20.0), white(0.55)); }
    }
}
