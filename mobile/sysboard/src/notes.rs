//! Notices, as cards. On the lock they lie one on the other at the lower end, until a tap spreads them out; then they can be
//! scrolled. They hang on springs: a finger pulls one aside, and the others close up.
use crate::host::{App, Note};
use crate::pic::*;
use gfx::{rect, white, Align, Rec, Rect};
use sysanim::{Anim, Gel, Scroller, Speed, Spring};
use tongue::t;

pub struct Card { pub note: Note, y: Anim, /// which one it is, from the newest; it glides from one place to the next
    n: Anim, pub dx: Anim, there: Anim, pub gel: Gel, press: Anim, gone: bool, /// how high it is alone, with as many lines as its words need
    pub h: f32 }
pub struct Notes { pub cards: Vec<Card>, pub icons: Vec<(String, String, String)>, /// where they are seen
    pub area: Rect, /// at the lower end (on the lock), or from above (in the panel)
    pub low: bool, /// 0: one on the other, 1: one below the other
    pub spread: Anim, pub scroll: Scroller, pub sp: Speed, /// the one whose buttons are seen
    pub wide: Option<u32>, /// how much is missing until their panel is open (0: it is; less: it is pulled further than that)
    pub back: f32 }
impl Default for Notes { fn default() -> Self { Notes { cards: vec![], icons: vec![], area: Rect::default(), low: true, back: 0.0, spread: Anim::at(0.0).with(Spring::new(0.44, 0.78)).eps(0.001), scroll: Scroller::default(), sp: Speed::default(), wide: None } } }
const H: f32 = 92.0; const GAP: f32 = 10.0; const SIDE: f32 = 12.0; const ICON: f32 = 50.0; const TEXT: f32 = 16.0; const LINES: u16 = 3;
/// Where the words begin, and how wide they are in a card.
const LEFT: f32 = ICON + 28.0; const RIGHT: f32 = 16.0;
/// So high is a card with these words.
fn tall(n: &Note, w: f32, knobs: bool) -> f32 { let r = (w - 2.0 * SIDE - LEFT - RIGHT).max(80.0); let t = gfx::text(&n.text, &gfx::Style::new(TEXT, 400), &gfx::Lay { width: r, align: Align::Start, lines: LINES }); (t.h + 55.0).max(H) + if knobs { KNOB } else { 0.0 } }
/// So much more with buttons, and where they are.
const KNOB: f32 = 48.0;
fn knobs(n: &Note, q: Rect) -> Vec<Rect> { let k = n.acts.len().clamp(1, 3) as f32; let z = (q.w - 28.0 - (k - 1.0) * 8.0) / k; (0..n.acts.len().min(3)).map(|i| rect(q.x + 14.0 + i as f32 * (z + 8.0), q.bottom() - 50.0, z, 38.0)).collect() }
/// On a phone that is shut: from whom it is, or not even that.
pub fn shut(n: &mut Vec<Note>, apps: &[App]) { n.retain(|x| x.hide < 2 || x.rings); for x in n.iter_mut().filter(|x| x.hide == 1 && !x.rings) { x.title = apps.iter().find(|a| a.id == x.app).map_or_else(|| t("Notification"), |a| t(&a.name)); x.text = t("Unlock to read it"); } }
impl Notes {
    pub fn set(&mut self, v: Vec<Note>, apps: &[App]) {
        for c in &mut self.cards { if !c.gone && !v.iter().any(|n| n.id == c.note.id) { c.gone = true; c.there.set_with(0.0, Spring::new(0.26, 1.0)); } }
        let mut out = vec![]; for n in v { match self.cards.iter().position(|c| c.note.id == n.id && !c.gone) { Some(i) => { let mut c = self.cards.remove(i); c.note = n; out.push(c); } None => { let mut there = Anim::at(0.0).with(Spring::new(0.46, 0.68)); there.set(1.0); out.push(Card { note: n, y: Anim::at(f32::NAN).with(Spring::new(0.42, 0.74)), n: Anim::at(f32::NAN).with(Spring::new(0.4, 0.82)), dx: Anim::at(0.0).with(Spring::new(0.4, 0.72)), there, gel: Gel::default(), press: Anim::at(0.0), gone: false, h: H }); } } }
        out.append(&mut self.cards); self.cards = out; if !self.wide.is_some_and(|w| self.cards.iter().any(|c| !c.gone && c.note.id == w)) { self.wide = self.cards.iter().find(|c| !c.gone).filter(|c| !c.note.acts.is_empty()).map(|c| c.note.id); } self.icons = apps.iter().map(|a| (a.id.clone(), a.name.clone(), a.icon.clone())).collect(); self.lay();
    }
    /// Its buttons are seen: always when somebody calls, else on the newest one, or the one that was held.
    fn shows(&self, n: &Note) -> bool { !n.acts.is_empty() && (n.rings || self.wide == Some(n.id)) }
    pub fn widen(&mut self, i: usize) -> bool { let Some(n) = self.cards.get(i).map(|c| &c.note).filter(|n| !n.acts.is_empty() && !n.rings) else { return false }; self.wide = if self.wide == Some(n.id) { None } else { Some(n.id) }; self.lay(); true }
    /// The button of a card that the finger is on.
    pub fn act(&self, i: usize, x: f32, y: f32, w: f32) -> Option<usize> { let n = &self.cards.get(i)?.note; if !self.shows(n) || !self.open() && self.cards.iter().position(|c| !c.gone) != Some(i) { return None; } knobs(n, self.rect(i, w)).iter().position(|r| r.has(x, y)) }
    fn lay(&mut self) { let wide = self.wide; let w = if self.area.w > 0.0 { self.area.w } else { 384.0 }; let (mut k, mut y) = (0.0, 0.0); for c in self.cards.iter_mut().filter(|c| !c.gone) { c.h = tall(&c.note, w, !c.note.acts.is_empty() && (c.note.rings || wide == Some(c.note.id))); if c.y.val().is_nan() { c.y.snap(y); c.n.snap(k); } else { c.y.set(y); c.n.set(k); } k += 1.0; y += c.h + GAP; } if k < 2.0 && self.low { self.spread.set(0.0); } }
    pub fn many(&self) -> usize { self.cards.iter().filter(|c| !c.gone).count() }
    fn high(&self) -> f32 { (self.cards.iter().filter(|c| !c.gone).map(|c| c.h + GAP).sum::<f32>() - GAP).max(0.0) }
    /// Where they are now: in the panel all of them below each other, on the lock in a pile at the lower end.
    pub fn stand(&mut self, area: Rect, low: bool) { if low != self.low || self.area.h == 0.0 { self.low = low; self.spread.snap(if low { 0.0 } else { 1.0 }); self.scroll.jump(0.0); } let anew = area.w != self.area.w; self.area = area; if anew { self.lay(); } }
    pub fn open(&self) -> bool { self.spread.goal() > 0.5 }
    pub fn part(&mut self, on: bool) { if on { self.scroll.jump(0.0); } else { self.scroll.to(0.0); } self.spread.set(on as u8 as f32); }
    /// Its place, and how large it is.
    fn seat(&self, i: usize, w: f32) -> (Rect, f32) {
        let c = &self.cards[i]; let a = self.area; let n = c.n.val().max(0.0); let k = self.spread.val(); let first = if self.low { (a.bottom() - self.high()).max(a.y) } else { a.y }; let list = first + c.y.val() - self.scroll.at;
        let front = self.cards.iter().find(|c| !c.gone).map_or(H, |c| c.h); let h = mix(front, c.h, k); let peek = (self.many().clamp(1, 3) - 1) as f32; let pile = a.bottom() - front - peek * 12.0 + n.min(2.0) * 12.0 + n.min(2.0) * front * 0.035; (rect(SIDE, mix(pile, list, k), w - 2.0 * SIDE, h), mix(1.0 - 0.07 * n.min(3.0), 1.0, k))
    }
    pub fn rect(&self, i: usize, w: f32) -> Rect { self.seat(i, w).0 }
    /// The upper edge of the first one, if there is any.
    pub fn top(&self, w: f32) -> Option<f32> { (0..self.cards.len()).filter(|i| !self.cards[*i].gone).map(|i| self.rect(i, w).y).reduce(f32::min) }
    pub fn hit(&self, x: f32, y: f32, w: f32) -> Option<usize> { if !self.area.inset2(0.0, -12.0).has(x, y) { return None; } (0..self.cards.len()).find(|i| !self.cards[*i].gone && self.rect(*i, w).has(x, y)) }
    /// Can they be moved up and down under the finger?
    pub fn glides(&self) -> bool { self.open() && self.scroll.max > 0.5 }
    pub fn press(&mut self, i: usize, on: bool) { if let Some(c) = self.cards.get_mut(i) { if on { c.press.down() } else { c.press.up() } } }
    pub fn pull(&mut self, i: usize, dx: f32, dy: f32, w: f32) { if let Some(c) = self.cards.get_mut(i) { c.dx.snap(if dx.abs() < w { dx } else { w * dx.signum() }); c.gel.pull(dx * 0.4, dy, w, H); } }
    /// Let go: thrown far enough it leaves, and its number is returned.
    pub fn release(&mut self, i: usize, v: f32, w: f32) -> Option<u32> { let c = self.cards.get_mut(i)?; c.gel.free(); let x = c.dx.val(); if (x + v * 0.12).abs() > w * 0.45 { c.dx.set_with((w * 1.1).copysign(x), Spring::new(0.3, 1.0)); c.dx.v[0] = v; c.gone = true; c.there.set_with(0.0, Spring::new(0.34, 1.0)); let id = c.note.id; self.lay(); return Some(id); } c.dx.set_with(0.0, Spring::new(0.42, 0.66)); c.dx.v[0] = v; None }
    pub fn tick(&mut self, dt: f32) -> bool { let page = self.area.h; let high = self.high(); self.scroll.bounds(if self.open() { high } else { 0.0 }, page); let mut m = self.spread.tick(dt) | self.scroll.tick(dt) & self.scroll.moving; for c in &mut self.cards { m |= c.y.tick(dt) | c.n.tick(dt) | c.dx.tick(dt) | c.there.tick(dt) | c.gel.tick(dt) | c.press.tick(dt); } self.cards.retain(|c| !(c.gone && c.there.val() < 0.01)); m }
    /// On the lock there is no word about there being none.
    pub fn draw_if(&self, c: &mut Rec, w: f32, dark: bool) { if !self.cards.is_empty() { self.draw(c, w, dark); } }
    pub fn draw(&self, c: &mut Rec, w: f32, dark: bool) {
        let a = self.area; let sp = self.spread.val().clamp(0.0, 1.0); for (i, n) in self.cards.iter().enumerate().rev() { let (r, big) = self.seat(i, w); let deep = n.n.val(); let k = n.there.val() * mix(1.0 - ramp(deep, 2.2, 3.0), 1.0, sp); if k < 0.01 || r.bottom() < a.y - 30.0 || r.y > a.bottom() + 30.0 { continue; } c.with(|c| {
            // what goes over an end of the list fades away there
            let edge = if sp > 0.5 { ramp(r.bottom() - a.y, 6.0, H * 0.7) * ramp(a.bottom() + 6.0 - r.y, 6.0, H * 0.7) } else { 1.0 }; /* (in the panel they come one after the other, the upper ones first, and give a little when it is pulled too far) */ if self.back != 0.0 { let come = 1.0 - self.back; let d = ((r.y - a.y) / a.h.max(1.0)).clamp(0.0, 1.1); let q = (come.min(1.0) * 1.7 - d * 0.7).clamp(0.0, 1.0); let q = 1.0 - (1.0 - q) * (1.0 - q); let far = (come - 1.0).max(0.0); c.fade((q * 2.2).min(1.0)); c.shift(0.0, (q - 1.0) * (90.0 + 130.0 * d) + far * (40.0 + 170.0 * d)); c.zoom(0.8 + 0.2 * q, r.cx(), r.y); }
            c.fade(k.clamp(0.0, 1.0) * edge * (1.0 - ramp(n.dx.val().abs(), w * 0.45, w * 1.0))); c.shift(n.dx.val(), 0.0); let z = big * (0.86 + 0.14 * n.there.val()) * (1.0 - 0.03 * n.press.val()) * mix(0.94, 1.0, edge); c.zoom(z, r.cx(), r.cy()); let g = n.gel.shape(r.w, r.h); let q = rect(r.x + g[0], r.y + g[1], g[2], g[3]);
            glass(c, q, 28.0, dark); ui::draw::glow(c, q, [28.0; 4], [q.cx(), q.cy()], 210.0, 0.17 * n.press.val().clamp(0.0, 1.0)); let words_in = mix(1.0 - ramp(deep, 0.1, 0.9), 1.0, ramp(sp, 0.15, 0.7)); if words_in < 0.01 { return; } c.fade(words_in); let on = self.shows(&n.note); face(c, rect(q.x, q.y, q.w, q.h - if on { KNOB } else { 0.0 }), &n.note, &self.icons, white(1.0), white(0.62)); if on { buttons(c, &n.note, q, white(1.0)); }
        }); }
        if self.cards.is_empty() { word(c, &t("No notifications"), 16.5, 500, Align::Center, rect(0.0, a.y + 20.0, w, 24.0), white(0.55)); }
    }
}

/// What can be done from it.
fn buttons(c: &mut Rec, n: &Note, q: Rect, ink: gfx::Color) { for (r, (s, k)) in knobs(n, q).iter().zip(&n.acts) { c.fill(*r, 19.0, match k { 1 => gfx::hex(0xff3b30), 2 => gfx::hex(0x30b350), _ => ink.fade(0.13) }); word(c, s, 15.0, 600, Align::Center, rect(r.x + 8.0, r.cy() - 10.5, r.w - 16.0, 21.0), if matches!(k, 1 | 2) { white(1.0) } else { ink }); } }
/// What is written on a card.
fn face(c: &mut Rec, q: Rect, n: &Note, icons: &[(String, String, String)], ink: gfx::Color, soft: gfx::Color) {
    let (name, ic) = icons.iter().find(|a| a.0 == n.app).map_or(("", "app"), |a| (a.1.as_str(), a.2.as_str())); let up = if q.h > 100.0 { q.y + 18.0 } else { q.cy() - ICON / 2.0 }; let at = rect(q.x + 14.0, up, ICON, ICON); match gfx::assets::picture(&n.pic).filter(|_| !n.pic.is_empty()) { Some(p) => { c.image(&p, None, at, ICON / 2.0, None); icon(c, ic, name, rect(at.right() - 19.0, at.bottom() - 19.0, 22.0, 22.0)); } None => icon(c, ic, name, at) } let x = q.x + LEFT; let wide = q.right() - RIGHT - x;
    let one = words_h(&n.text, TEXT, wide, LINES); let y = q.y + (q.h - 25.0 - one) / 2.0; let end = word_w(&n.when, 13.5); word(c, &n.title, 17.0, 650, Align::Start, rect(x, y, wide - end - 10.0, 24.0), ink); word(c, &n.when, 13.5, 500, Align::End, rect(q.right() - RIGHT - end - 4.0, y + 3.0, end + 4.0, 20.0), soft); words(c, &n.text, TEXT, 400, Align::Start, rect(x, y + 25.0, wide, 80.0), LINES, ink.fade(0.9));
}

/// A notice that has just come, at the upper edge over whatever is in front: for a few seconds, or until a finger decides.
pub struct Pop { pub note: Option<Note>, y: Anim, pub dy: Anim, left: f32, seen: f64, h: f32, pub held: bool }
impl Default for Pop { fn default() -> Self { Pop { note: None, y: Anim::at(0.0).with(Spring::new(0.5, 0.74)).eps(0.001), dy: Anim::at(0.0).with(Spring::new(0.36, 0.76)), left: 0.0, seen: 0.0, h: H, held: false } } }
const TOP: f32 = 42.0; pub const RAD: f32 = 28.0;
impl Pop {
    /// The newest one that wants to be seen.
    pub fn see(&mut self, v: &[Note], show: bool, w: f32) {
        if self.note.as_ref().is_some_and(|n| !v.iter().any(|x| x.id == n.id)) { self.hide(); }
        let Some(n) = v.iter().filter(|n| n.pop > self.seen).max_by(|a, b| a.pop.total_cmp(&b.pop)) else { return }; self.seen = n.pop; if !show { return; }
        self.h = tall(n, w, !n.acts.is_empty()); if self.note.is_none() { self.y.snap(0.0); } self.note = Some(n.clone()); self.dy.set(0.0); self.y.set_with(1.0, Spring::new(0.5, 0.74)); self.left = if n.rings { 1e6 } else if n.acts.is_empty() { 5.5 } else { 7.5 };
    }
    pub fn hide(&mut self) { self.y.set_with(0.0, Spring::new(0.34, 1.0)); self.left = 0.0; self.held = false; }
    pub fn on(&self) -> bool { self.note.is_some() }
    pub fn rect(&self, w: f32) -> Rect { let t = self.y.val(); rect(SIDE, mix(-self.h - 10.0, TOP, t) + self.dy.val(), w - 2.0 * SIDE, self.h) }
    pub fn act(&self, x: f32, y: f32, w: f32) -> Option<usize> { knobs(self.note.as_ref()?, self.rect(w)).iter().position(|r| r.has(x, y)) }
    pub fn hit(&self, x: f32, y: f32, w: f32) -> bool { self.on() && self.y.goal() > 0.5 && self.rect(w).has(x, y) }
    /// How much of the upper edge it needs.
    pub fn high(&self) -> f32 { if self.on() { TOP + self.h + 26.0 } else { 0.0 } }
    pub fn tick(&mut self, dt: f32) -> bool { if self.note.is_none() { return false; } if !self.held && self.left > 0.0 { self.left -= dt; if self.left <= 0.0 { self.hide(); } } let m = self.y.tick(dt) | self.dy.tick(dt); if self.y.goal() < 0.5 && self.y.val() < 0.004 { self.note = None; self.dy.snap(0.0); } let _ = m; true }
    /// Where it is just now, and how much of it is there: under it the system blurs what an app shows.
    pub fn pane(&self, w: f32) -> Option<(Rect, f32)> { self.note.as_ref()?; let r = self.rect(w); let t = self.y.val(); let z = 0.9 + 0.1 * t; Some((rect(r.cx() - r.w * z / 2.0, r.y, r.w * z, r.h * z), ramp(t, 0.0, 0.35))) }
    /// Glass as the notices of the computer have it.
    pub fn draw(&self, c: &mut Rec, w: f32, th: &ui::Theme, icons: &[(String, String, String)]) { let Some(n) = &self.note else { return }; let r = self.rect(w); let t = self.y.val(); let f = c.fluid; c.fluid = self.y.moving || self.dy.moving || self.held; c.with(|c| { c.fade(ramp(t, 0.0, 0.35)); c.zoom(0.9 + 0.1 * t, r.cx(), r.y); c.shadow(r, RAD, 30.0, 11.0, gfx::black(0.3), true); c.glass(r, [RAD; 4], th.look(ui::Glass::Panel)); c.ring(r, RAD, 1.0, th.rim()); let on = !n.acts.is_empty(); face(c, rect(r.x, r.y, r.w, r.h - if on { KNOB } else { 0.0 }), n, icons, th.tone(ui::Tone::Text), th.tone(ui::Tone::Text2)); if on { buttons(c, n, r, th.tone(ui::Tone::Text)); } }); c.fluid = f; }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn some(n: u32) -> Notes { let mut a = Notes::default(); a.stand(rect(0.0, 300.0, 384.0, 400.0), true); a.set((0..n).map(|i| Note { id: i, app: "a".into(), title: "t".into(), text: "x".into(), when: "".into(), pop: 0.0, hide: 0, ..Default::default() }).collect(), &[]); for _ in 0..200 { a.tick(0.01); } a }
    #[test] fn a_shut_phone_does_not_say_what_was_written() { let n = |id: u32, hide: u8| Note { id, app: "x".into(), title: "Anna".into(), text: "Il codice e 1234".into(), when: "".into(), pop: 0.0, hide, ..Default::default() }; let mut v = vec![n(1, 0), n(2, 1), n(3, 2)]; shut(&mut v, &[]); assert_eq!(v.iter().map(|x| x.id).collect::<Vec<_>>(), [1, 2]); assert_eq!(v[0].title, "Anna"); assert!(!v[1].title.contains("Anna") && !v[1].text.contains("1234")); }
    #[test] fn a_pile_at_the_lower_end_until_it_is_touched() { let mut a = some(9); let y = a.rect(0, 384.0).bottom(); assert!(y > 660.0 && y <= 700.0, "{y}"); assert!(a.rect(8, 384.0).y - a.rect(0, 384.0).y < 40.0 && !a.glides()); a.part(true); for _ in 0..300 { a.tick(0.01); } assert_eq!(a.rect(0, 384.0).y.round(), 300.0); assert!(a.glides() && a.rect(8, 384.0).y > 900.0); }
    #[test] fn a_few_that_are_spread_out_still_stand_at_the_lower_end() { let mut a = some(2); a.part(true); for _ in 0..300 { a.tick(0.01); } assert_eq!(a.rect(1, 384.0).bottom().round(), 700.0); assert!(!a.glides()); }
    #[test] fn what_has_just_come_is_shown_once_for_a_few_seconds() {
        let n = |id: u32, pop: f64| Note { id, app: "a".into(), title: "t".into(), text: "x".into(), when: "".into(), pop, hide: 0, ..Default::default() }; let mut p = Pop::default(); p.see(&[n(1, 50.0)], false, 384.0); assert!(!p.on()); p.see(&[n(2, 60.0), n(1, 50.0)], true, 384.0); assert!(p.on()); for _ in 0..200 { p.tick(0.01); } assert!(p.hit(190.0, 80.0, 384.0));
        for _ in 0..600 { p.tick(0.01); } assert!(!p.on()); p.see(&[n(2, 60.0)], true, 384.0); assert!(!p.on()); p.see(&[n(2, 61.0)], false, 384.0); assert!(!p.on()); p.see(&[n(2, 62.0)], true, 384.0); assert!(p.on()); p.see(&[], true, 384.0); for _ in 0..100 { p.tick(0.01); } assert!(!p.on());
    }
    #[test] fn the_last_one_needs_no_pile() { let mut a = some(2); a.part(true); a.release(0, 9000.0, 384.0); assert!(!a.open()); assert_eq!(a.many(), 1); }
}
