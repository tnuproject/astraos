//! One app at a time: its windows have the desk for themselves, those of the
//! others wait as small pictures at its side, where a press brings them back.
use crate::board::Board;
use crate::win::Win;
use gfx::{rect, Lay, Rec, Rect, Style};
use std::collections::HashMap;
use sysanim::{Motion, Spring};
use ui::Tone;

/// How much of the desk the small pictures take, and how large one may be.
pub const ROOM: f32 = 176.0; const WIDE: f32 = 142.0; const TALL: f32 = 98.0; const EACH: f32 = 138.0;
/// For each desktop: whose turn it is, and the others in the order they stand in.
pub struct Aside { of: HashMap<i32, (String, Vec<String>)>, pub over: Option<String>, /// 1: gone over the edge, for a window stands where they are
    pub tuck: sysanim::Anim, covered: bool, /// called back by the pointer at the edge, over that window
    peek: bool, pub top: bool }
impl Default for Aside { fn default() -> Self { Aside { of: HashMap::new(), over: None, tuck: sysanim::Anim::at(0.0).with(Spring::new(0.4, 0.88)), covered: false, peek: false, top: false } } }
/// The place that a window has at the side, and how much of it is there already.
pub struct Little { pub k: sysanim::Anim, pub at: Motion<4>, pub hidden: bool }
impl Default for Little { fn default() -> Self { Little { k: sysanim::Anim::at(0.0).with(Spring::new(0.46, 0.8)), at: Motion::new([0.0; 4]).with(Spring::new(0.42, 0.8)), hidden: false } } }
impl Little { pub fn on(&self) -> bool { self.k.goal() > 0.5 } pub fn tick(&mut self, dt: f32) -> bool { self.k.tick(dt) | self.at.tick(dt) } }

impl Board {
    pub fn aside_on(&self) -> bool { self.conf.aside && self.setup.is_none() }
    fn aside_home(&self) -> Rect { let [l, r, d] = self.dock.gaps(&self.conf); let y = crate::bar::H + 8.0; let h = self.h - y - d - 8.0; if self.conf.dock_side == "left" { rect(self.w - r - ROOM, y, ROOM, h) } else { rect(l, y, ROOM, h) } }
    fn stands(&self, w: &Win) -> bool { w.seen() && !w.above && (self.sides.is_empty() || self.head_no(w.r) == 0) }
    /// The groups that are to be seen, each with its place.
    fn aside_groups(&self, space: i32) -> Vec<(String, Rect)> {
        let Some((_, l)) = self.aside.of.get(&space) else { return vec![] }; let a = self.aside_home(); let n = l.len().min((a.h / EACH).floor().max(1.0) as usize); let y = a.y + (a.h - n as f32 * EACH) / 2.0;
        l.iter().take(n).enumerate().map(|(i, x)| (x.clone(), rect(a.x + (a.w - WIDE) / 2.0, y + i as f32 * EACH, WIDE, EACH))).collect()
    }
    /// Who stands where: looked at before each picture, it only changes when the windows do.
    pub fn aside_look(&mut self) {
        let on = self.aside_on(); if !on && self.aside.of.is_empty() { return; }
        if !on { self.aside.of.clear(); self.aside.over = None; for w in &mut self.wins { w.little_at.k.set(0.0); } self.dirty = true; return; }
        for s in 0..self.spaces {
            let mut v: Vec<(u64, String)> = self.wins.iter().filter(|w| w.space == s && self.stands(w)).map(|w| (w.turn, w.app.clone())).collect(); v.sort_by(|a, b| b.0.cmp(&a.0)); let mut apps: Vec<String> = vec![]; for (_, a) in v { if !apps.contains(&a) { apps.push(a); } }
            let Some(front) = apps.first().cloned() else { self.aside.of.remove(&s); continue }; let (was, l) = self.aside.of.entry(s).or_default();
            // (who comes to the front changes places with who was there)
            if *was != front { let old = std::mem::replace(was, front.clone()); let there = l.contains(&old); if let Some(i) = l.iter().position(|a| *a == front) { if !there && apps.contains(&old) { l[i] = old; } else { l.remove(i); } } else if !there && apps.contains(&old) { l.insert(0, old); } }
            l.retain(|a| *a != front && apps.contains(a)); for a in &apps[1..] { if !l.contains(a) { l.push(a.clone()); } }
        }
        let all: Vec<(i32, Vec<(String, Rect)>)> = (0..self.spaces).map(|s| (s, self.aside_groups(s))).collect(); let home = self.aside_home(); let mut put = vec![];
        for (s, g) in &all { let front = self.aside.of.get(s).map(|x| x.0.clone()).unwrap_or_default();
            let mut mine: Vec<&Win> = self.wins.iter().filter(|w| w.space == *s).collect(); mine.sort_by(|a, b| b.turn.cmp(&a.turn)); let mut n: HashMap<&str, u32> = HashMap::new();
            for w in mine { if !self.stands(w) || w.app == front { put.push((w.id, None)); continue; } let k = n.entry(&w.app).or_default(); let i = *k; *k += 1; let r = g.iter().find(|g| g.0 == w.app).map(|g| g.1); let hidden = r.is_none() || i > 2; let r = r.unwrap_or(rect(home.x, home.cy(), home.w, 10.0));
                let q = ((WIDE - 14.0) / w.r.w).min((TALL - 10.0) / w.r.h).min(0.5); let (x, y) = (r.cx() + 6.0 * i.min(2) as f32, r.y + 6.0 + (TALL - 10.0) / 2.0 - 5.0 * i.min(2) as f32); put.push((w.id, Some((rect(x - w.r.w * q / 2.0, y - w.r.h * q / 2.0, w.r.w * q, w.r.h * q), hidden)))); } }
        self.aside_cover(); for (id, p) in put { let Some(w) = self.win(id) else { continue }; let l = &mut w.little_at; match p { None => if l.on() { l.k.set(0.0); }, Some((r, h)) => { l.hidden = h; if !l.on() { if l.k.val() < 0.01 { l.at.jump(r.arr()); } l.k.set(1.0); } l.at.go(r.arr()); } } }
    }
    /// Whether a window stands over the small pictures: then they go over the edge, and the pointer there brings them back.
    fn aside_cover(&mut self) {
        let g = self.aside_groups(self.space); let all = g.iter().map(|g| g.1).reduce(|a, b| { let (y, d) = (a.y.min(b.y), a.bottom().max(b.bottom())); rect(a.x, y, a.w, d - y) }).map(|r| r.inset(8.0));
        let c = all.is_some_and(|a| self.wins.iter().any(|w| w.space == self.space && self.stands(w) && !w.little_at.on() && { let r = w.r; r.x < a.right() && a.x < r.right() && r.y < a.bottom() && a.y < r.bottom() }));
        let q = &mut self.aside; q.covered = c; if !c { q.peek = false; q.top = false; } let to = (c && !q.peek) as u8 as f32; if q.tuck.goal() != to { q.tuck.set(to); self.dirty = true; } else if to > 0.5 && q.top && !q.tuck.moving { q.top = false; self.dirty = true; }
    }
    /// How far they are from their place at this moment.
    pub fn aside_off(&self) -> f32 { let d = (ROOM + 24.0) * self.aside.tuck.val(); if self.conf.dock_side == "left" { d } else { -d } }
    fn aside_at(&self, x: f32, y: f32) -> Option<String> { if self.aside.tuck.goal() > 0.5 || self.aside.of.is_empty() || self.full_here() || self.space_x.moving { return None; } self.aside_groups(self.space).into_iter().find(|g| g.1.has(x, y)).map(|g| g.0) }
    pub fn aside_moved(&mut self, x: f32, y: f32) {
        if self.aside.covered && !self.full_here() { let d = if self.conf.dock_side == "left" { self.w - 1.0 - x } else { x }; if !self.aside.peek && d <= 1.0 && y > crate::bar::H { self.aside.peek = true; self.aside.top = true; self.dirty = true; } else if self.aside.peek && d > ROOM + 14.0 { self.aside.peek = false; self.dirty = true; } }
        let o = if self.aside.top || self.under(x, y).is_none() { self.aside_at(x, y) } else { None }; if o != self.aside.over { self.aside.over = o; self.dirty = true; } }
    /// A press at the side. true: it was for one of them.
    pub fn aside_down(&mut self, x: f32, y: f32) -> bool {
        let Some(a) = self.aside_at(x, y) else { return false }; let mut v: Vec<(u64, u32)> = self.wins.iter().filter(|w| w.app == a && w.space == self.space && self.stands(w)).map(|w| (w.turn, w.id)).collect(); v.sort_unstable(); for (_, id) in v { self.raise(id); } self.aside.over = None; self.aside.peek = false; true
    }
    /// Whose they are, under the little pictures.
    pub fn aside_draw(&mut self, c: &mut Rec) {
        if self.aside.of.is_empty() || self.full_here() { return; } let m = 1.0 - self.mission.val().clamp(0.0, 1.0); if m < 0.01 { return; } let off = (self.space as f32 - self.space_x.val()).abs().min(1.0); let th = self.theme;
        for (a, r) in self.aside_groups(self.space) { let hot = self.aside.over.as_ref() == Some(&a); let r = r.shift(self.aside_off(), 0.0); let k = self.wins.iter().filter(|w| w.app == a && w.space == self.space).map(|w| w.little_at.k.val()).fold(0.0, f32::max).clamp(0.0, 1.0);
            c.with(|c| { c.fade(k * m * (1.0 - off)); let i = rect(r.cx() - 15.0, r.y + TALL - 14.0, 30.0, 30.0).zoom(if hot { 1.12 } else { 1.0 }); crate::dock::draw_icon(c, &self.apps.icon(&a), i); if hot { let t = gfx::text(&self.apps.name(&a), &Style::new(12.0, 600), &Lay { width: r.w, align: gfx::Align::Center, lines: 1 }); c.text(&t, r.x, i.bottom() + 2.0, th.tone(Tone::Text)); } }); }
    }
}

#[cfg(test)]
mod tests {
    use super::*; use crate::{conf::Conf, win::Owner};
    fn board() -> Board { let mut b = Board::new(1440, 900, 1.0, Conf { done: true, aside: true, ..Default::default() }, true); b.setup = None; b }
    fn open(b: &mut Board, app: &str) -> u32 { let id = b.new_win(Owner::Client(1, b.ids + 1), app, wire::Spec { title: app.into(), w: 700.0, h: 500.0, min_w: 200.0, min_h: 100.0, ..Default::default() }); b.win(id).unwrap().appear(); b.aside_look(); id }
    #[test] fn one_app_at_a_time() {
        let mut b = board(); let (n, m, k) = (open(&mut b, "notes"), open(&mut b, "mail"), open(&mut b, "mail")); let aside = |b: &mut Board, id: u32| b.win(id).unwrap().little_at.on();
        assert!(aside(&mut b, n) && !aside(&mut b, m) && !aside(&mut b, k)); assert!(b.work().x >= ROOM);
        let r = b.aside_groups(0)[0].1; assert!(b.under(r.cx(), r.y + 50.0).is_none()); assert!(b.aside_down(r.cx(), r.y + 50.0)); b.aside_look();
        assert!(!aside(&mut b, n) && aside(&mut b, m) && aside(&mut b, k)); assert_eq!(b.aside_groups(0)[0].0, "mail"); assert_eq!(b.active().unwrap().id, n);
        // both of the other app come back, the one that was in front in front
        assert!(b.aside_down(r.cx(), r.y + 50.0)); b.aside_look(); assert!(aside(&mut b, n) && !aside(&mut b, m) && !aside(&mut b, k)); assert_eq!(b.active().unwrap().id, k);
        b.conf.aside = false; b.aside_look(); assert!(![n, m, k].into_iter().any(|i| aside(&mut b, i))); assert!(b.work().x < 1.0);
    }
    #[test] fn a_window_over_them_sends_them_away() {
        let mut b = board(); let (n, m) = (open(&mut b, "notes"), open(&mut b, "mail")); assert_eq!(b.aside.tuck.goal(), 0.0); let y = b.aside_groups(0)[0].1.cy();
        b.win(m).unwrap().r = rect(20.0, 100.0, 900.0, 700.0); b.aside_look(); assert_eq!(b.aside.tuck.goal(), 1.0); assert!(!b.aside_down(80.0, y));
        // (the edge brings them back over the window, further in they go again)
        b.aside_moved(400.0, y); b.aside_look(); assert_eq!(b.aside.tuck.goal(), 1.0); b.aside_moved(0.0, y); b.aside_look(); assert!(b.aside.tuck.goal() == 0.0 && b.aside.top); b.aside_moved(90.0, y); b.aside_look(); assert_eq!(b.aside.tuck.goal(), 0.0);
        b.aside_moved(400.0, y); b.aside_look(); assert_eq!(b.aside.tuck.goal(), 1.0); b.aside_moved(0.0, y); b.aside_look(); assert!(b.aside_down(80.0, y)); b.aside_look(); assert_eq!(b.active().unwrap().id, n);
        b.win(n).unwrap().r = rect(300.0, 100.0, 900.0, 700.0); b.aside_look(); assert!(b.aside.tuck.goal() == 0.0 && !b.aside.top);
    }
    #[test] fn who_waits_keeps_the_place() {
        let mut b = board(); for a in ["a", "b", "c", "d"] { open(&mut b, a); } let l = |b: &Board| b.aside_groups(0).into_iter().map(|g| g.0).collect::<Vec<_>>(); let was = l(&b); assert_eq!(was, ["c", "b", "a"]);
        let r = b.aside_groups(0)[1].1; b.aside_down(r.cx(), r.cy()); b.aside_look(); assert_eq!(l(&b), ["c", "d", "a"]);
        for i in 0..12 { open(&mut b, &format!("x{i}")); } let g = b.aside_groups(0); assert!(g.last().unwrap().1.bottom() < 900.0 && g[0].1.y > crate::bar::H);
    }
}
