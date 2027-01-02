//! Several screens. The first one is the desktop as it always was: the bar, the
//! dock, and (0, 0) in its corner. Each other one shows the part of the same
//! plane that lies beside it, with a picture of its own: the background, the
//! windows that are there and what belongs to them. It has as many dots and
//! pictures a second as it can, whatever the first one has.
use crate::board::*;
use crate::win::Fit;
use gfx::{black, hex, rect, Image, List, Rect, Rec, Region, Renderer};
use serde_json::{json, Value};
use std::sync::Arc;

/// A screen beside the first one, as the card found it: who it is, its size in dots.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Found { pub id: String, pub name: String, pub w: i32, pub h: i32, pub hz: u32 }
pub struct Side { pub found: Found, /// where it lies, in points; the first screen begins at (0, 0)
    pub r: Rect, pub img: Arc<Image>, wall: Arc<Image>, wall_name: String, coming: Option<std::sync::mpsc::Receiver<Arc<Image>>>, rend: Renderer, last: List, /// what of it is new
    pub news: Region }

/// Where the others lie: right of the first one, one after the other, unless somebody says otherwise. In the middle of its height.
pub fn lay(main: (f32, f32), l: &[(f32, f32, &str)]) -> Vec<Rect> {
    let (mut right, mut left, mut up, mut down) = (main.0, 0.0, 0.0, main.1); l.iter().map(|(w, h, how)| { let (x, y) = (((main.0 - w) / 2.0).round(), ((main.1 - h) / 2.0).round()); match *how { "left" => { left -= w; rect(left, y, *w, *h) } "above" => { up -= h; rect(x, up, *w, *h) } "below" => { down += h; rect(x, down - h, *w, *h) } _ => { right += w; rect(right - w, y, *w, *h) } } }).collect()
}
/// The nearest point that is on one of them.
pub fn onto(l: &[Rect], x: f32, y: f32) -> (f32, f32) {
    let near = |r: &Rect| (x.clamp(r.x, r.right() - 1.0), y.clamp(r.y, r.bottom() - 1.0)); l.iter().map(near).min_by(|a, b| (a.0 - x).hypot(a.1 - y).total_cmp(&(b.0 - x).hypot(b.1 - y))).unwrap_or((x, y))
}
impl Board {
    pub fn main_r(&self) -> Rect { rect(0.0, 0.0, self.w, self.h) }
    pub fn heads(&self) -> Vec<Rect> { std::iter::once(self.main_r()).chain(self.sides.iter().map(|s| s.r)).collect() }
    /// The screen on which most of this lies (0: the first).
    pub fn head_no(&self, r: Rect) -> usize { if self.sides.is_empty() { return 0; } let on = |q: &Rect| (r.right().min(q.right()) - r.x.max(q.x)).max(0.0) * (r.bottom().min(q.bottom()) - r.y.max(q.y)).max(0.0); let l = self.heads(); let mut best = 0; for (i, q) in l.iter().enumerate() { if on(q) > on(&l[best]) { best = i; } } best }
    pub fn head_of(&self, r: Rect) -> Rect { self.heads()[self.head_no(r)] }
    pub fn head_at(&self, x: f32, y: f32) -> Rect { self.heads().into_iter().find(|h| h.has(x, y)).unwrap_or(self.main_r()) }
    /// A window has the whole first screen: no bar and no dock. (On another screen it takes nothing away from this one.)
    pub fn full_here(&self) -> bool { if self.sides.is_empty() { return self.active().is_some_and(|w| w.fit == Fit::Full); } !self.desk.on && self.wins.iter().filter(|w| w.seen() && w.space == self.space && self.head_no(w.r) == 0).max_by_key(|w| w.turn).is_some_and(|w| w.fit == Fit::Full) }
    /// Shown once more as a whole: another screen has nothing of it yet.
    pub fn show_all(&mut self) { self.missed.add(gfx::irect(0, 0, self.screen.w, self.screen.h)); self.dirty = true; }
    pub fn on_main(&self, x: f32, y: f32) -> bool { self.sides.is_empty() || self.main_r().has(x, y) }
    /// The room for windows there: without the bar and the dock, where these are.
    pub fn work_in(&self, head: Rect) -> Rect { if head.x == 0.0 && head.y == 0.0 && head.w == self.w { self.work() } else { head } }
    /// The screens beside the first one. Windows of one that is gone come to the first.
    pub fn sides_are(&mut self, l: Vec<Found>) {
        let k = self.scale; let how: Vec<(f32, f32, &str)> = l.iter().map(|f| (f.w as f32 / k, f.h as f32 / k, self.conf.screen_lay.get(&f.id).map_or("right", String::as_str))).collect(); let at = lay((self.w, self.h), &how); let old = std::mem::take(&mut self.sides); let was: Vec<(String, Rect)> = old.iter().map(|s| (s.found.id.clone(), s.r)).collect();
        self.sides = l.into_iter().zip(at).map(|(f, r)| { let (w, h) = (f.w, f.h); Side { found: f, r, img: Image::bare(w, h), wall: Image::new(1, 1), wall_name: String::new(), coming: None, rend: Renderer::fast(), last: Default::default(), news: Region::default() } }).collect(); self.sides_wall(); let heads = self.heads(); let mut told = vec![];
        for i in 0..self.wins.len() { let w = &self.wins[i]; if w.dying { continue; } let r = w.r;
            // (the same screen in another place takes its windows along)
            let r = was.iter().find(|q| q.1.has(r.cx(), r.y + 10.0)).map_or(r, |q| match self.sides.iter().find(|s| s.found.id == q.0) { Some(s) => r.shift(s.r.x - q.1.x, s.r.y - q.1.y), None => r.shift(-q.1.x, -q.1.y) }); let there = heads.iter().any(|h| h.has(r.cx().clamp(h.x, h.right() - 1.0), r.y + 10.0) && r.x + 60.0 < h.right() && r.right() - 60.0 > h.x);
            let q = if there { r } else { let a = self.work(); let (w, h) = (r.w.min(a.w - 16.0), r.h.min(a.h - 16.0)); rect(r.x.clamp(8.0, (a.w - w - 8.0).max(8.0)), r.y.clamp(a.y + 6.0, (a.bottom() - h - 6.0).max(a.y + 6.0)), w, h) }; if q != self.wins[i].r { let w = &mut self.wins[i]; let new = (q.w, q.h) != (w.r.w, w.r.h); w.put(q); if w.fit != Fit::Free || new { told.push((w.id, w.fit)); } } }
        for (id, f) in told { if f == Fit::Free { self.resized(id); } else { self.fit(id, f); } } let (x, y) = onto(&heads, self.mouse[0], self.mouse[1]); self.mouse = [x, y]; self.stale = true; self.dirty = true;
    }
    fn sides_wall(&mut self) {
        let n = wall_of(&self.conf.wallpaper, self.theme.dark); let dark = self.theme.dark; for s in &mut self.sides { if s.wall_name == n { continue; } s.wall_name = n.clone(); let (tx, rx) = std::sync::mpsc::channel(); s.coming = Some(rx); let (n, w, h) = (n.clone(), s.found.w, s.found.h); let _ = std::thread::Builder::new().name("ground".into()).spawn(move || { let (i, fine) = wall_get(&n, w, h, dark); let _ = tx.send(if fine { i.ground(w, h) } else { i.cover(w, h) }); crate::wake(); }); }
    }
    pub fn sides_tick(&mut self) { if self.sides.is_empty() { return; } self.sides_wall(); let mut new = false; for s in &mut self.sides { if let Some(i) = s.coming.as_ref().and_then(|c| c.try_recv().ok()) { s.wall = i; s.coming = None; new = true; } } if new { self.dirty = true; self.stale = true; } }
    /// What the card held is gone.
    pub fn sides_anew(&mut self) { for s in &mut self.sides { s.rend = Renderer::fast(); s.last = Default::default(); s.img = Image::bare(s.found.w, s.found.h); s.wall_name.clear(); s.wall = Image::new(1, 1); } }
    /// Their pictures. `also`: what programs have drawn since.
    pub fn sides_draw(&mut self, also: &[(u64, Region)]) {
        let theme = self.theme; for n in 0..self.sides.len() {
            let s = &self.sides[n]; let r = s.r; let wall = s.wall.clone(); let mut c = Rec::fast(s.found.w, s.found.h, self.scale); c.save(); c.shift(-r.x, -r.y); c.fill(r, 0.0, hex(0)); if wall.w > 1 { c.image(&wall, None, r, 0.0, None); }
            let shut = self.lock.cover().clamp(0.0, 1.0); let alone = self.setup.is_some() || self.saver.covers();
            if shut < 0.999 && !alone {
                let m = self.mission.val(); if m > 0.004 { let k = m.clamp(0.0, 1.0); c.fill(r, 0.0, if theme.dark { black(0.34 * k) } else { gfx::white(0.40 * k) }); } self.ghost_draw(&mut c);
                let slots = self.mission_slots(); for i in 0..self.wins.len() { if !self.wins[i].ready { continue; } let slot = slots.iter().find(|s| s.0 == self.wins[i].id).map(|s| s.1); self.draw_win(&mut c, i, slot, n + 1); if m < 0.01 && self.top() != Some(i) { self.pops_draw(&mut c, i); } } if m < 0.01 { if let Some(i) = self.top() { self.pops_draw(&mut c, i); } }
                self.menu.draw(&mut c); self.carried_draw(&mut c); self.tip_draw(&mut c);
            }
            // (who locks the desk locks all of it)
            if shut > 0.001 && !alone { c.with(|c| { c.fade(shut); if wall.w > 1 { c.image(&wall, None, r, 0.0, None); } c.fill(r, 0.0, black(0.45)); }); } if self.saver.covers() { c.fill(r, 0.0, hex(0)); }
            let v = self.veils(); if v.0 > 0.004 { c.fill(r, 0.0, hex(0xff8a1f).with_a(v.0)); } if v.1 > 0.002 { c.fill(r, 0.0, black(v.1)); } c.restore();
            let s = &mut self.sides[n]; for q in s.rend.draw(&c.list, &s.img, also, false).0 { s.news.add(q); } s.last = c.list;
        }
    }
    /// Programs have drawn, and nothing else is another than before.
    pub fn sides_wetted(&mut self, also: &[(u64, Region)], new: &[Arc<Image>]) { for s in &mut self.sides { swap(&mut s.last, new); for q in s.rend.draw(&s.last, &s.img, also, false).0 { s.news.add(q); } } }
    /// Settings > Display
    pub fn screens_say(&self) -> Value { json!({ "how": self.conf.screens, "all": self.plugs, "at": self.sides.iter().map(|s| json!({ "id": s.found.id, "x": s.r.x, "y": s.r.y, "w": s.r.w, "h": s.r.h })).collect::<Vec<_>>(), "w": self.w, "h": self.h }) }
    /// Another screen gets the bar and the dock. The resolution that was chosen for the first one stays with the screen it
    /// was chosen for, and the one that was the first stands on the other side of the new one: they lie as they did.
    pub fn main_goes(&mut self) {
        let id = self.conf.screen_main.clone(); let Some(old) = self.plugs.as_array().and_then(|l| l.iter().find(|p| p["main"] == true)).and_then(|p| p["id"].as_str()).map(String::from) else { return }; if id.is_empty() || old == id { return; }
        let m = std::mem::take(&mut self.conf.mode); if !m.is_empty() { self.conf.screen_modes.insert(old.clone(), m); } if let Some(m) = self.conf.screen_modes.remove(&id) { self.conf.mode = m; }
        let lay = match self.conf.screen_lay.remove(&id).as_deref() { Some("left") => "right", Some("above") => "below", Some("below") => "above", _ => "left" }; self.conf.screen_lay.insert(old, lay.into()); self.conf.save();
    }
    /// The key with the two screens on it: the next way to use them.
    pub fn screens_next(&mut self) {
        if self.plugs.as_array().is_none_or(|l| l.len() < 2) { self.osd.show("monitor.fill", 1.0); self.dirty = true; return; } let l = ["", "mirror", "outer", "inner"]; let i = l.iter().position(|x| *x == self.conf.screens).unwrap_or(0); self.conf.screens = l[(i + 1) % l.len()].into(); let name = crate::lang::t(match self.conf.screens.as_str() { "mirror" => "Same picture on all", "outer" => "Only the external screen", "inner" => "Only the first screen", _ => "Extended desktop" }); self.apply("screens"); self.notify_own("monitor.fill", &crate::lang::t("Displays"), &name);
    }
}
/// Programs that draw with the card show another of their pictures each time.
pub fn swap(l: &mut List, new: &[Arc<Image>]) { for i in &mut l.items { if let gfx::list::Op::Pic { i, .. } = &mut i.op { if let Some(n) = new.iter().find(|n| n.tag() == i.tag()) { if !Arc::ptr_eq(n, i) { *i = n.clone(); } } } } }

#[cfg(test)]
mod tests { use super::*; use crate::conf::Conf;
    fn two(how: &str) -> Board { let mut c = Conf { done: true, ..Default::default() }; c.screen_lay.insert("b".into(), how.into()); let mut b = Board::new(1440, 900, 1.0, c, true); b.sides_are(vec![Found { id: "b".into(), name: "B".into(), w: 1920, h: 1080, hz: 60 }]); b }
    #[test] fn where_they_lie() {
        let l = lay((1440.0, 900.0), &[(1920.0, 1080.0, "right"), (1000.0, 900.0, "right"), (800.0, 600.0, "left"), (1440.0, 900.0, "above")]); assert_eq!((l[0].x, l[0].y), (1440.0, -90.0)); assert_eq!(l[1].x, 3360.0); assert_eq!((l[2].x, l[2].y), (-800.0, 150.0)); assert_eq!((l[3].x, l[3].y), (0.0, -900.0));
        let l = [rect(0.0, 0.0, 100.0, 100.0), rect(100.0, 20.0, 50.0, 50.0)]; assert_eq!(onto(&l, 120.0, 30.0), (120.0, 30.0)); assert_eq!(onto(&l, 500.0, 40.0), (149.0, 40.0)); assert_eq!(onto(&l, 101.0, 5.0), (99.0, 5.0)); assert_eq!(onto(&l, 50.0, -9.0), (50.0, 0.0));
    }
    #[test] fn windows_go_over_and_come_back() {
        let mut b = two("right"); let id = b.new_win(crate::win::Owner::Own(1), "x", wire::Spec { title: "x".into(), w: 600.0, h: 400.0, ..Default::default() }); b.win(id).unwrap().ready = true; b.input(In::Move(2000.0, 300.0)); assert_eq!(b.mouse, [2000.0, 300.0]); b.input(In::Move(9999.0, 300.0)); assert_eq!(b.mouse[0], 3359.0);
        let w = b.win(id).unwrap(); let r = rect(1800.0, 200.0, 600.0, 400.0); w.put(r); assert_eq!(b.head_no(r), 1); b.fit(id, Fit::Full); assert_eq!(b.win(id).unwrap().r, rect(1440.0, -90.0, 1920.0, 1080.0)); b.fit(id, Fit::All); let r = b.win(id).unwrap().r; assert!(r.x > 1440.0 && r.right() < 3360.0 && r.y < 0.0, "{r:?}"); b.fit(id, Fit::Free); assert_eq!(b.win(id).unwrap().r, rect(1800.0, 200.0, 600.0, 400.0));
        for _ in 0..60 { b.tick(1.0 / 60.0); } b.frame(); assert!(!b.sides[0].news.is_empty()); b.sides_are(vec![]); let r = b.win(id).unwrap().r; assert!(r.x >= 8.0 && r.right() <= 1440.0 && r.y >= 0.0, "{r:?}"); assert!(b.mouse[0] < 1440.0);
    }
    #[test] fn a_window_is_carried_over() {
        let mut b = two("right"); let id = b.new_win(crate::win::Owner::Own(1), "x", wire::Spec { title: "x".into(), w: 600.0, h: 400.0, ..Default::default() }); b.win(id).unwrap().ready = true; let go = |b: &mut Board, n: usize| for _ in 0..n { b.tick(1.0 / 60.0); b.frame(); }; go(&mut b, 40); let r = b.win(id).unwrap().r;
        b.input(In::Move(r.x + 300.0, r.y + 14.0)); b.input(In::Button(0, true)); for i in 0..=20 { b.input(In::Move(r.x + 300.0 + (1700.0 - r.x) * i as f32 / 20.0, r.y + 14.0)); go(&mut b, 1); } b.input(In::Button(0, false)); go(&mut b, 60); let q = b.win(id).unwrap().r; assert_eq!((q.x, q.y), (1700.0, r.y));
        // and to the far edge, where it takes half of that screen
        b.input(In::Button(0, true)); for x in [2100.0, 3000.0, 3355.0] { b.input(In::Move(x, 300.0)); go(&mut b, 3); } b.input(In::Button(0, false)); go(&mut b, 30); let q = b.win(id).unwrap(); assert_eq!(q.fit, Fit::Right); assert!(q.r.x > 2300.0 && q.r.right() < 3360.0, "{:?}", q.r);
    }
    #[test] fn another_one_is_the_first() {
        let mut b = two("right"); b.plugs = json!([{ "id": "a", "main": true }, { "id": "b", "main": false }]); b.conf.mode = "1440x900@60".into(); b.conf.screen_modes.insert("b".into(), "1920x1080@180".into());
        b.conf.screen_main = "b".into(); b.main_goes(); assert_eq!(b.conf.mode, "1920x1080@180"); assert_eq!(b.conf.screen_modes.get("a").map(String::as_str), Some("1440x900@60")); assert!(!b.conf.screen_modes.contains_key("b")); assert_eq!(b.conf.screen_lay.get("a").map(String::as_str), Some("left"));
        b.plugs = json!([{ "id": "a", "main": false }, { "id": "b", "main": true }]); b.main_goes(); assert_eq!(b.conf.screen_lay.len(), 1); b.conf.screen_main = "a".into(); b.main_goes(); assert_eq!(b.conf.screen_lay.get("b").map(String::as_str), Some("right")); assert_eq!(b.conf.mode, "1440x900@60");
    }
    #[test] fn on_the_left() { let mut b = two("left"); assert_eq!(b.sides[0].r.x, -1920.0); b.input(In::Move(-500.0, 10.0)); assert_eq!(b.mouse, [-500.0, 10.0]); assert!(!b.on_main(-500.0, 10.0)); }
}
