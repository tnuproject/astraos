//! The home screen: pages of icons, folders (small and large) and widgets, the dock, the page of widgets on the left
//! and the App Gallery on the right.
use crate::host::{App, Sys};
use crate::pic::*;
use gfx::{hex, rect, white, Align, Rec, Rect};
use sysanim::{Anim, Gel, Motion, Scroller, Spring};
use tongue::t;

#[derive(Clone, PartialEq, Debug)]
pub enum Thing { App(String), Folder { name: String, apps: Vec<String>, big: bool }, Widget(String, u8, u8) }
impl Thing {
    pub fn cells(&self) -> (usize, usize) { match self { Thing::App(_) => (1, 1), Thing::Folder { big, .. } => if *big { (2, 2) } else { (1, 1) }, Thing::Widget(_, w, h) => (*w as usize, *h as usize) } }
    pub fn save(&self) -> serde_json::Value { match self { Thing::App(a) => serde_json::json!(a), Thing::Folder { name, apps, big } => serde_json::json!({ "folder": name, "apps": apps, "big": big }), Thing::Widget(k, w, h) => serde_json::json!({ "widget": k, "w": w, "h": h }) } }
    pub fn load(v: &serde_json::Value) -> Option<Thing> { if let Some(s) = v.as_str() { return Some(Thing::App(s.into())); } if let Some(n) = v["folder"].as_str() { return Some(Thing::Folder { name: n.into(), apps: v["apps"].as_array()?.iter().filter_map(|a| a.as_str().map(String::from)).collect(), big: v["big"] == true }); } Some(Thing::Widget(v["widget"].as_str()?.into(), v["w"].as_u64()?.clamp(1, 4) as u8, v["h"].as_u64()?.clamp(1, 6) as u8)) }
}
pub struct Spot { pub what: Thing, pub at: Motion<2>, pub press: Anim, pub gel: Gel, pub small: Anim, /// how far it is pulled up with the line at the lower edge; how much of it has come since the phone was opened
    lag: Anim, come: Anim, set: bool }
impl Spot { pub fn new(what: Thing) -> Spot { Spot { what, at: Motion::new([0.0; 2]).with(Spring::new(0.38, 0.8)), press: Anim::at(0.0), gel: Gel::default(), small: Anim::at(1.0), lag: Anim::at(0.0).eps(0.04), come: Anim::at(1.0).with(COME).eps(0.0008), set: false } } }
const COME: Spring = Spring::new(0.54, 0.80); const RINGED: Spring = Spring::new(0.46, 0.58);
pub const COLS: usize = 4; pub const ROWS: usize = 6;
#[derive(Clone, Copy, Debug, Default)]
pub struct Grid { pub x: f32, pub y: f32, pub cw: f32, pub ch: f32, pub icon: f32, pub dock: f32, pub w: f32, pub h: f32 }
impl Grid {
    pub fn new(w: f32, h: f32) -> Grid { let dock = h - 112.0; let (x, y) = (20.0, 62.0); let cw = (w - 2.0 * x) / COLS as f32; let ch = ((dock - 34.0 - y) / ROWS as f32).min(cw * 1.16); Grid { x, y, cw, ch, icon: (cw * 0.72).min(64.0).round(), dock, w, h } }
    /// The place of so many cells, on a page that begins at 0.
    pub fn cell(&self, c: usize, r: usize, w: usize, h: usize) -> Rect { rect(self.x + c as f32 * self.cw, self.y + r as f32 * self.ch, w as f32 * self.cw, h as f32 * self.ch) }
    /// What is seen in it: an icon, or something large with its name below. As high as it is wide, for as many cells: two by two is
    /// a square, whatever the cells are like; what is left over goes above and below.
    pub fn face(&self, c: Rect, one: bool) -> Rect { if one { rect(c.cx() - self.icon / 2.0, c.y + 4.0, self.icon, self.icon) } else { let m = (self.cw - self.icon) / 2.0; let n = (c.h / self.ch).round(); let hh = n * self.cw - 2.0 * m; let spare = (c.h - (self.ch - self.icon) - hh).max(0.0); rect(c.x + m, c.y + 4.0 + spare / 2.0, c.w - 2.0 * m, hh) } }
    pub fn dock_box(&self) -> Rect { rect(12.0, self.dock, self.w - 24.0, 92.0) }
    pub fn dock_icon(&self, i: usize, n: usize) -> Rect { let b = self.dock_box(); let step = (b.w - 20.0) / n.max(4) as f32; let x = b.cx() - step * n as f32 / 2.0 + step * (i as f32 + 0.5); rect(x - self.icon / 2.0, b.cy() - self.icon / 2.0, self.icon, self.icon) }
}
/// Where everything of a page goes: one after the other, each in the first place that is large enough.
pub fn places(v: &[&Thing]) -> Vec<Option<(usize, usize)>> {
    let mut full = [[false; COLS]; ROWS]; v.iter().map(|t| { let (w, h) = t.cells(); for r in 0..=ROWS.saturating_sub(h) { for c in 0..=COLS.saturating_sub(w) { if (r..r + h).all(|y| (c..c + w).all(|x| !full[y][x])) { for row in full.iter_mut().skip(r).take(h) { for q in row.iter_mut().skip(c).take(w) { *q = true; } } return Some((c, r)); } } } None }).collect()
}
/// What was hit: on which page (`DOCK`: in the dock), and which.
pub type At = (usize, usize);
pub const DOCK: usize = usize::MAX;
pub struct Home { pub pages: Vec<Vec<Spot>>, pub dock: Vec<Spot>, pub at: Anim, pub grid: Grid, pub edit: bool, pub shake: f32, /// this one flies about as a window just now
    pub gone: Vec<String>, /// this widget does; how much of everything is behind milk just now
    pub seed: Vec<String>, pub mist: f32, /// this one is at the finger
    pub held: Option<At>, pub left: Vec<String>, pub glide: Scroller, pub apps: Vec<App>, /// what is in front without having an icon
    pub guests: Vec<App>, /// the apps that were there the last time: what is not among them is new
    known: Vec<String>, /// what waits in an app: the number on its icon
    pub marks: std::collections::HashMap<String, u32>, /// the picture behind is so bright that white cannot be read on it
    pub pale: bool, /// they come from here, as a ring passes them by (`ringed`)
    from: Option<[f32; 2]> }
/// How much waits there: a red drop on the upper right corner.
pub fn mark(c: &mut Rec, r: Rect, n: u32) { let w = if n > 99 { "99+".to_string() } else { n.to_string() }; let wide = 22.0 + (w.len() as f32 - 1.0) * 7.5; let b = rect(r.right() - wide + 7.0, r.y - 7.0, wide, 22.0); c.fill(b, 11.0, hex(0xff3b30)); word(c, &w, 12.5, 600, Align::Center, rect(b.x, b.y + 2.0, b.w, 18.0), white(1.0)); }
/// What is written straight on the picture behind everything.
pub fn ink(pale: bool, a: f32) -> gfx::Color { if pale { hex(0x17161a).with_a((a * 0.94).min(1.0)) } else { white(a) } }
impl Home {
    pub fn new(w: f32, h: f32, apps: Vec<App>) -> Home {
        let a = |s: &str| Spot::new(Thing::App(s.into())); let wd = |k: &str, w: u8, h: u8| Spot::new(Thing::Widget(k.into(), w, h));
        let pages = vec![vec![wd("weather", 2, 2), wd("day", 2, 2), a("photos"), a("camera"), a("clock"), a("calendar"), a("email"), a("notes"), a("files"), a("contacts"), a("market"), a("videos"), a("calculator"), a("settings")], vec![wd("clock", 2, 2), wd("battery", 2, 2), wd("music", 4, 2), a("weather")]];
        Home { from: None, guests: vec![], pages, dock: ["phone", "mechat", "browser", "music"].iter().map(|s| a(s)).collect(), at: Anim::at(1.0).with(Spring::new(0.42, 0.88)).eps(0.0006), grid: Grid::new(w, h), edit: false, shake: 0.0, gone: vec![], seed: vec![], mist: 0.0, held: None, left: ["battery", "steps", "system", "clock", "storage", "play", "calendar", "voice", "notes", "hours"].map(String::from).to_vec(), glide: Scroller::default(), apps, known: vec![], marks: Default::default(), pale: false }
    }
    pub fn save(&self) -> String { let v = |p: &Vec<Spot>| p.iter().map(|s| s.what.save()).collect::<Vec<_>>(); serde_json::json!({ "pages": self.pages.iter().map(v).collect::<Vec<_>>(), "dock": v(&self.dock), "left": self.left, "known": self.known }).to_string() }
    pub fn load(&mut self, s: &str) -> Option<()> { let v: serde_json::Value = serde_json::from_str(s).ok()?; let p = |v: &serde_json::Value| -> Option<Vec<Spot>> { Some(v.as_array()?.iter().filter_map(Thing::load).map(Spot::new).collect()) }; let pages: Vec<_> = v["pages"].as_array()?.iter().filter_map(p).collect(); if pages.is_empty() { return None; } self.dock = p(&v["dock"])?; self.pages = pages; if let Some(l) = v["left"].as_array() { self.left = l.iter().filter_map(|x| x.as_str().map(String::from)).collect(); } self.known = v["known"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect(); Some(()) }
    /// Which apps there are now. What is gone leaves its place, what is new gets one. Whether that has changed anything comes back.
    pub fn news(&mut self, apps: Vec<App>) -> bool {
        self.apps = apps; if self.apps.is_empty() || self.held.is_some() { return false; } let old = self.save(); let ids: Vec<String> = self.apps.iter().map(|a| a.id.clone()).collect(); let there = |id: &String| ids.contains(id);
        for p in self.pages.iter_mut().chain([&mut self.dock]) { p.retain_mut(|s| match &mut s.what { Thing::App(a) => there(a), Thing::Folder { apps, .. } => { let n = apps.len(); apps.retain(there); if apps.len() == 1 && n > 1 { s.what = Thing::App(apps.remove(0)); return true; } !apps.is_empty() } Thing::Widget(k, ..) => there(&crate::widgets::app(k).to_string()) }); }
        // (the first time: what this phone does not have in the dock makes room for something that it has)
        if self.known.is_empty() { for id in ["camera", "photos", "settings", "files"] { if self.dock.len() >= 4 { break; } let is = |s: &Spot| matches!(&s.what, Thing::App(a) if a == id); if ids.iter().any(|i| i == id) && !self.dock.iter().any(is) { for p in &mut self.pages { p.retain(|s| !is(s)); } self.dock.push(Spot::new(Thing::App(id.into()))); } } }
        let n = self.pages.len(); self.pages.retain(|p| !p.is_empty()); if self.pages.is_empty() { self.pages.push(vec![]); } if self.pages.len() < n { let n = self.pages.len() as f32; self.at.set(self.at.goal().min(n)); }
        if !self.known.is_empty() { let new: Vec<String> = ids.iter().filter(|i| !self.known.contains(i)).cloned().collect(); for id in new { self.place(Thing::App(id)); } } self.known = ids; self.settle(); self.save() != old
    }
    /// How many pages there are, with the widgets on the left and the gallery on the right.
    pub fn count(&self) -> usize { self.pages.len() + 2 }
    pub fn app(&self, id: &str) -> Option<&App> { self.apps.iter().chain(&self.guests).find(|a| a.id == id) }
    fn spots(&self, p: usize) -> &[Spot] { if p == DOCK { &self.dock } else { self.pages.get(p).map_or(&[], |v| v) } }
    pub fn spot(&mut self, a: At) -> Option<&mut Spot> { if a.0 == DOCK { self.dock.get_mut(a.1) } else { self.pages.get_mut(a.0)?.get_mut(a.1) } }
    /// Gives everything its place; what is new there stands in it at once, the rest goes to it.
    pub fn settle(&mut self) { let g = self.grid; for p in &mut self.pages { let w: Vec<Thing> = p.iter().map(|s| s.what.clone()).collect(); let l = places(&w.iter().collect::<Vec<_>>()); for (s, l) in p.iter_mut().zip(l) { let (c, r) = l.unwrap_or((0, ROWS + 1)); let (w, h) = s.what.cells(); let r = g.cell(c, r, w, h); if s.set { s.at.go([r.x, r.y]); } else { s.at.jump([r.x, r.y]); s.set = true; } } } let n = self.dock.len(); for (i, s) in self.dock.iter_mut().enumerate() { let r = g.dock_icon(i, n); if s.set { s.at.go([r.x, r.y]); } else { s.at.jump([r.x, r.y]); s.set = true; } } }
    fn seat(&self, p: usize, s: &Spot) -> Rect { let g = self.grid; if p == DOCK { return rect(s.at.x[0], s.at.x[1], g.icon, g.icon); } let (w, h) = s.what.cells(); g.face(rect(s.at.x[0], s.at.x[1], w as f32 * g.cw, h as f32 * g.ch), (w, h) == (1, 1)) }
    /// Where a page lies now, counted from the left edge of the screen.
    fn off(&self, p: usize) -> f32 { if p == DOCK { 0.0 } else { (p as f32 + 1.0 - self.at.val()) * self.grid.w } }
    pub fn face(&self, a: At) -> Option<Rect> { Some(self.seat(a.0, self.spots(a.0).get(a.1)?).shift(self.off(a.0), 0.0)) }
    pub fn now(&self) -> usize { self.at.goal().round() as usize }
    /// The part of the screen that stands for this app now; none if it is not to be seen.
    pub fn of_app(&self, id: &str) -> Option<Rect> { self.app_on(self.now(), id) }
    /// The same for the page `now` (1: the first one), wherever that lies at the moment.
    pub fn app_on(&self, now: usize, id: &str) -> Option<Rect> {
        let is = |s: &Spot| matches!(&s.what, Thing::App(a) if a == id); if let Some(p) = now.checked_sub(1).filter(|p| *p < self.pages.len()) { if let Some(i) = self.pages[p].iter().position(is) { return self.face((p, i)); } for (i, s) in self.pages[p].iter().enumerate() { if let Thing::Folder { apps, big, .. } = &s.what { if let Some(k) = apps.iter().position(|a| a == id) { let r = self.face((p, i))?; return Some(if *big { big_cell(r, k.min(3)) } else { mini(r, k.min(8)) }); } } } }
        self.dock.iter().position(is).and_then(|i| self.face((DOCK, i))).map(|r| r.shift(0.0, self.sunk()))
    }
    /// Where a widget of this kind is seen now.
    pub fn of_widget(&self, kind: &str) -> Option<Rect> { self.widget_on(self.now(), kind) }
    pub fn widget_on(&self, now: usize, kind: &str) -> Option<Rect> { if now == 0 { return self.left_spots().into_iter().find(|s| s.0 == kind).map(|s| s.1.shift(-self.at.val() * self.grid.w, 0.0)); } let p = now - 1; let i = self.pages.get(p)?.iter().position(|s| matches!(&s.what, Thing::Widget(k, ..) if k == kind))?; self.face((p, i)) }
    /// Where it is taken away, while things are being arranged.
    pub fn minus(&self, x: f32, y: f32) -> Option<At> { let p = self.now().checked_sub(1).filter(|p| *p < self.pages.len()); let all = (0..self.dock.len()).map(|i| (DOCK, i)).chain(p.into_iter().flat_map(|p| (0..self.pages[p].len()).map(move |i| (p, i)))); all.into_iter().find(|a| self.face(*a).is_some_and(|r| rect(r.x - 13.0, r.y - 13.0, 32.0, 32.0).has(x, y))) }
    pub fn remove(&mut self, a: At) { if a.0 == DOCK { self.dock.remove(a.1); } else if a.0 < self.pages.len() { self.pages[a.0].remove(a.1); if self.pages[a.0].is_empty() && self.pages.len() > 1 { self.pages.remove(a.0); let n = self.pages.len() as f32; self.at.set(self.at.goal().min(n)); } } self.settle(); }
    /// Something new, on this page if there is room, else on one of the next, else on a new one. Which page it is comes back.
    pub fn add(&mut self, what: Thing) -> usize { let p = self.place(what); self.at.set(p as f32 + 1.0); p }
    fn place(&mut self, what: Thing) -> usize {
        let mut p = self.now().saturating_sub(1); loop { if p >= self.pages.len() { self.pages.push(vec![]); } let v: Vec<Thing> = self.pages[p].iter().map(|s| s.what.clone()).chain([what.clone()]).collect(); if places(&v.iter().collect::<Vec<_>>()).iter().all(Option::is_some) { break; } p += 1; }
        let mut s = Spot::new(what); s.small.snap(0.2); s.small.set(1.0); self.pages[p].push(s); self.settle(); p
    }
    pub fn hit(&self, x: f32, y: f32) -> Option<At> { if let Some(i) = (0..self.dock.len()).find(|i| self.face((DOCK, *i)).is_some_and(|r| r.inset(-9.0).has(x, y))) { return Some((DOCK, i)); } let p = self.now().checked_sub(1).filter(|p| *p < self.pages.len())?; (0..self.pages[p].len()).find(|i| self.face((p, *i)).is_some_and(|r| rect(r.x - 6.0, r.y - 6.0, r.w + 12.0, r.h + 26.0).has(x, y))).map(|i| (p, i)) }
    pub fn tick(&mut self, dt: f32) -> bool {
        let mut m = self.at.tick(dt) | self.glide.tick(dt) & self.glide.moving; for s in self.pages.iter_mut().flatten().chain(self.dock.iter_mut()) { m |= s.at.tick(dt) | s.press.tick(dt) | s.gel.tick(dt) | s.small.tick(dt) | s.lag.tick(dt) | s.come.tick(dt); } if self.edit { self.shake += dt; m = true; } m
    }
    /// The things that are seen now, each with its row: 0 is the uppermost, 1 the dock.
    fn seen(&mut self) -> impl Iterator<Item = (Rect, f32, &mut Spot)> { let g = self.grid; let p = self.now().checked_sub(1).filter(|p| *p < self.pages.len()).unwrap_or(usize::MAX); let of = move |s: &mut Spot, dock: bool| { let (w, h) = if dock { (1, 1) } else { s.what.cells() }; if dock { rect(s.at.x[0], s.at.x[1], g.icon, g.icon) } else { g.face(rect(s.at.x[0], s.at.x[1], w as f32 * g.cw, h as f32 * g.ch), (w, h) == (1, 1)) } };
        let (pages, dock) = (&mut self.pages, &mut self.dock); pages.iter_mut().enumerate().filter(move |x| x.0 == p).flat_map(|x| x.1.iter_mut()).map(move |s| { let r = of(s, false); (r, ((r.cy() - g.y) / (g.dock - g.y)).clamp(0.0, 0.94), s) }).chain(dock.iter_mut().map(move |s| (of(s, true), 1.0, s))) }
    /// The line at the lower edge is pulled: everything draws together towards the middle, what is near the finger first, the upper rows later.
    pub fn pull(&mut self, d: f32) { let d = d / self.grid.h * 1.2; for (_, k, s) in self.seen() { s.lag.spring = Spring::new(0.34 - 0.2 * k, 0.9); s.lag.set(d); } }
    /// It is let go: back they spring, one row after the other, a little too far at first. `v`: how fast the finger was.
    pub fn loose(&mut self, v: f32) { let (cx, cy, h) = (self.grid.w / 2.0, self.grid.h * 0.48, self.grid.h); for (r, k, s) in self.seen() { if s.lag.val() == 0.0 && v == 0.0 { continue; } let far = (s.lag.val() / 0.09).clamp(0.0, 1.0); s.lag.spring = Spring::new(0.58 - 0.12 * k, 0.42 + 0.06 * k); s.lag.to = [0.0]; s.lag.v[0] -= v.clamp(-1500.0, 1500.0) / h * 0.30; s.lag.moving = true; let (x, y) = (r.cx() - cx, r.cy() - cy); let n = x.hypot(y).max(1.0); if far > 0.05 { s.gel.push([x / n * far * 0.6, y / n * far * 0.6]); } } }
    /// How much smaller the dock is for it (and with it what has no spring of its own).
    fn drawn(&self) -> f32 { self.dock.iter().map(|s| s.lag.val()).sum::<f32>() / self.dock.len().max(1) as f32 }
    /// The phone was opened by a finger or a face: a ring goes out from `p`, and each of them gives way to it when it comes by. `when`: after
    /// how long it is so far away.
    pub fn ringed(&mut self, p: [f32; 2], when: impl Fn(f32) -> f32) { self.from = Some(p); for (r, _, s) in self.seen() { s.come.snap(0.0); s.come.spring = RINGED; s.come.later([1.0], when((r.cx() - p[0]).hypot(r.cy() - p[1]))); } }
    /// The phone was opened: they come from the front and from the sides, those in the middle first.
    pub fn arrive(&mut self) { self.from = None; let (cx, cy) = (self.grid.w / 2.0, self.grid.h * 0.58); for (r, _, s) in self.seen() { let far = (0.55 * (r.cx() - cx) / cx).hypot((r.cy() - cy) / cy); s.come.snap(0.0); s.come.spring = COME; s.come.later([1.0], 0.02 + 0.14 * far * far); } }
    /// A window has landed here: the others feel it, the nearer the more, and it bounces itself.
    pub fn felt(&mut self, at: Rect, hard: f32) { for (r, _, s) in self.seen() { let (dx, dy) = (r.cx() - at.cx(), r.cy() - at.cy()); let d = dx.hypot(dy); if d < 12.0 { s.press.snap(0.0); s.press.spring = Gel::UP; s.press.kick(-7.0 * hard); continue; } let k = hard * 1.5 * (-d / 125.0).exp(); if k > 0.03 { s.gel.push([dx / d * k, dy / d * k]); } } }
    /// All of it. `k`: how much of it is there (it steps back while something opens), `sys`: for the widgets.
    pub fn draw(&mut self, c: &mut Rec, sys: &Sys, dark: bool) {
        let (w, n) = (self.grid.w, self.pages.len()); let at = self.at.val(); for p in 0..n { let x = self.off(p); if x.abs() >= w { continue; } c.with(|c| { c.shift(x, 0.0); for i in 0..self.pages[p].len() { self.one(c, p, i, sys, dark, x); } }); }
        if at < 0.999 { c.with(|c| { c.shift(-at * w, 0.0); self.drawn_in(c, self.drawn(), 0.0); self.left(c, sys, dark); }); }
        let g = (n as f32 + 1.0 - at) * w; if g < w { c.with(|c| { c.shift(g, 0.0); self.drawn_in(c, self.drawn(), 0.0); self.gallery(c, dark); }); }
        // the dock goes away with the first and the last page
        let k = (at.min(n as f32 + 1.0 - at)).clamp(0.0, 1.0); if k > 0.01 { let b = self.grid.dock_box(); let y = self.sunk(); c.with(|c| { c.shift(0.0, y); { let q = self.dock.iter().map(|s| s.come.val()).fold(1.0, f32::min); c.with(|c| { self.drawn_in(c, self.drawn(), 0.0); c.shift(0.0, (1.0 - q) * if self.from.is_some() { 8.0 } else { 70.0 }); glass(c, b, 34.0, dark); c.fill(b, 34.0, white(if dark { 0.10 } else { 0.16 })); }); } for i in 0..self.dock.len() { self.one(c, DOCK, i, sys, dark, 0.0); } }); c.with(|c| { c.fade(k); self.drawn_in(c, self.drawn(), 0.0); self.dots(c, at); }); }
    }
    /// Everything lies a little nearer to the middle, `off`: how far the page is shifted aside already.
    fn drawn_in(&self, c: &mut Rec, l: f32, off: f32) { if l.abs() > 0.0004 { c.zoom(1.0 - l.clamp(-0.06, 0.3), self.grid.w / 2.0 - off, self.grid.h * 0.48); } }
    /// How far the dock has gone down: it goes away with the first and the last page.
    pub fn sunk(&self) -> f32 { let at = self.at.val(); (1.0 - at.min(self.pages.len() as f32 + 1.0 - at).clamp(0.0, 1.0)) * 130.0 }
    fn dots(&self, c: &mut Rec, at: f32) { let n = self.pages.len(); let y = self.grid.dock - 17.0; let x0 = self.grid.w / 2.0 - (n + 1) as f32 * 6.5; for i in 0..n + 2 { let k = 1.0 - (at - i as f32).abs().min(1.0); let z = 6.0 + 1.5 * k; let r = rect(x0 + i as f32 * 13.0 - z / 2.0, y - z / 2.0, z, z); if i == 0 { c.symbol("list.bold", r.inset(-1.5), ink(self.pale, 0.4 + 0.6 * k)); } else if i == n + 1 { c.symbol("squares-four.fill", r.inset(-1.5), ink(self.pale, 0.4 + 0.6 * k)); } else { c.fill(r, z / 2.0, ink(self.pale, 0.36 + 0.64 * k)); } } }
    pub fn one(&self, c: &mut Rec, p: usize, i: usize, sys: &Sys, dark: bool, off: f32) {
        let s = &self.spots(p)[i]; if self.held == Some((p, i)) && !off.is_nan() { return; } let away = match &s.what { Thing::App(a) => self.gone.contains(a), Thing::Widget(k, ..) => self.seed.contains(k), _ => false }; let r = self.seat(p, s); if r.x + off > self.grid.w || r.right() + off < 0.0 { return; }
        c.with(|c| {
            let q = s.come.val(); let lag = if off.is_nan() { 0.0 } else { s.lag.val() }; if q < 0.999 && !off.is_nan() { if q < 0.004 { return; } let g = self.grid; match self.from { Some(p) => { let (dx, dy) = (r.cx() + off - p[0], r.cy() - p[1]); let k = (1.0 - q) * 20.0 / dx.hypot(dy).max(1.0); c.shift(dx * k, dy * k); c.zoom(0.80 + 0.20 * q, r.cx() + off, r.cy()); } None => { c.fade(ramp(q, 0.03, 0.62)); let k = (1.0 - q) * 1.35; c.shift((r.cx() + off - g.w / 2.0) * k, (r.cy() - g.h * 0.54) * k); } } }
            self.drawn_in(c, lag, off); let z = (1.0 + 0.09 * s.press.val()) * s.small.val() * (1.0 + if self.from.is_some() { 0.0 } else { 1.35 * (1.0 - q) }); if self.edit { let q = (i * 7 + p % 9) as f32; c.shift((self.shake * 23.0 + q).sin() * 0.7, (self.shake * 19.0 + q * 1.7).cos() * 0.7); } if (z - 1.0).abs() > 0.0005 { c.zoom(z, r.cx(), r.cy()); } let mut l = s.gel.lean(); /* (one that is pressed grows, and pushes those around it aside) */ for o in self.spots(p) { let k = o.press.val(); if k.abs() > 0.01 && !std::ptr::eq(o, s) { if let Some((d, _)) = (ui::draw::Hot { id: 0, r: self.seat(p, o), k, at: [0.0; 2] }).felt(r) { l[0] += d[0] * 8.0 * k; l[1] += d[1] * 8.0 * k; } } } c.shift(l[0], l[1]);
            // (it is a window now: only its name waits for it)
            if away { let n = match &s.what { Thing::App(a) => self.app(a).map_or(String::new(), |a| a.name.clone()), Thing::Widget(k, ..) => crate::widgets::name(k), _ => String::new() }; if p != DOCK { let z = r.w.max(self.grid.cw - 4.0); word(c, &n, 11.5, 500, Align::Center, rect(r.cx() - z / 2.0, r.bottom() + 5.0, z, 16.0), ink(self.pale, 1.0 - self.mist)); } return; }
            let name = match &s.what { Thing::App(a) => { let a = self.app(a); let (ic, nm) = a.map_or(("app", ""), |a| (a.icon.as_str(), a.name.as_str())); icon(c, ic, nm, r); nm.to_string() } Thing::Folder { name, apps, big } => { self.folder(c, r, apps, *big, dark); name.clone() } Thing::Widget(k, ..) => { crate::widgets::draw(c, k, r, sys, dark); crate::widgets::name(k) } };
            let k = s.press.val().clamp(0.0, 1.0); if k > 0.01 && !matches!(s.what, Thing::Widget(..)) { c.fill(r, r.w * 0.24, gfx::black(0.26 * k)); }
            if p != DOCK && !name.is_empty() { word(c, &name, 11.5, 500, Align::Center, { let z = r.w.max(self.grid.cw - 4.0); rect(r.cx() - z / 2.0, r.bottom() + 5.0, z, 16.0) }, ink(self.pale, 1.0)); }
            let n = match &s.what { Thing::App(a) => self.marks.get(a).copied().unwrap_or(0), Thing::Folder { apps, .. } => apps.iter().filter_map(|a| self.marks.get(a)).sum(), _ => 0 }; if n > 0 { mark(c, r, n); }
            if self.edit { let b = rect(r.x - 7.0, r.y - 7.0, 22.0, 22.0); c.fill(b, 11.0, white(0.86)); c.fill(rect(b.cx() - 5.0, b.cy() - 1.0, 10.0, 2.0), 1.0, hex(0x202024)); }
        });
    }
    fn folder(&self, c: &mut Rec, r: Rect, apps: &[String], big: bool, dark: bool) {
        glass(c, r, if big { 30.0 } else { r.w * 0.26 }, dark); let pic = |c: &mut Rec, a: &str, q: Rect| if let Some(a) = self.app(a) { icon(c, &a.icon, &a.name, q); };
        if big { for (k, a) in apps.iter().take(if apps.len() > 4 { 3 } else { 4 }).enumerate() { pic(c, a, big_cell(r, k)); } if apps.len() > 4 { let q = big_cell(r, 3); for (k, a) in apps.iter().skip(3).take(4).enumerate() { let z = q.w * 0.45; pic(c, a, rect(q.x + (k % 2) as f32 * (q.w - z), q.y + (k / 2) as f32 * (q.h - z), z, z)); } } } else { for (k, a) in apps.iter().take(9).enumerate() { pic(c, a, mini(r, k)); } }
    }
    fn left(&mut self, c: &mut Rec, sys: &Sys, dark: bool) {
        let (w, h) = (self.grid.w, self.grid.h); let m = 20.0; let mut y = 62.0 - self.glide.at; let bar = rect(m, y, w - 2.0 * m, 42.0); glass(c, bar, 21.0, dark); c.symbol("magnifying-glass.bold", rect(bar.x + 14.0, bar.cy() - 8.0, 16.0, 16.0), ink(!dark, 0.7)); word(c, &t("Search"), 15.0, 500, Align::Start, rect(bar.x + 38.0, bar.y + 10.5, 200.0, 20.0), ink(!dark, 0.7)); y += 58.0;
        let v = flow(&self.lefts(), w, y); for (k, r) in &v { if self.seed.contains(k) { continue; } card(c, k, *r, sys, dark, ink(self.pale, 1.0)); } let end = v.iter().map(|x| x.1.bottom()).fold(y, f32::max); self.glide.bounds(end + self.glide.at + 64.0, h);
    }
    /// The widgets of the first page, where they are now.
    pub fn left_spots(&self) -> Vec<(String, Rect)> { flow(&self.lefts(), self.grid.w, 120.0 - self.glide.at) }
    /// Those whose app is there.
    fn lefts(&self) -> Vec<String> { self.left.iter().filter(|k| self.app(crate::widgets::app(k)).is_some()).cloned().collect() }
    /// Which app stands where in the gallery: its small pictures open the app, the group of four opens the whole kind.
    pub fn gallery_spots(&self) -> Vec<(Rect, Option<usize>, &'static str)> {
        let (w, m) = (self.grid.w, 22.0); let cw = (w - 2.0 * m - 18.0) / 2.0; let mut o = vec![]; let mut n = 0; for (kind, _) in crate::apps::KINDS { let v: Vec<usize> = self.apps.iter().enumerate().filter(|(_, a)| a.kind == *kind).map(|x| x.0).collect(); if v.is_empty() { continue; } let r = rect(m + (n % 2) as f32 * (cw + 18.0), 124.0 + (n / 2) as f32 * (cw + 34.0) - self.glide.at, cw, cw); n += 1; o.push((r, None, *kind)); for (k, a) in v.iter().take(if v.len() > 4 { 3 } else { 4 }).enumerate() { o.push((big_cell(r, k), Some(*a), *kind)); } if v.len() > 4 { let q = big_cell(r, 3); let z = q.w * 0.45; for (k, a) in v.iter().skip(3).take(4).enumerate() { o.push((rect(q.x + (k % 2) as f32 * (q.w - z), q.y + (k / 2) as f32 * (q.h - z), z, z), Some(*a), *kind)); } } } o
    }
    fn gallery(&mut self, c: &mut Rec, dark: bool) {
        let w = self.grid.w; let v = self.gallery_spots(); for (r, a, kind) in &v { match a { None => { glass(c, *r, 30.0, dark); let name = crate::apps::KINDS.iter().find(|k| k.0 == *kind).map_or("", |k| k.1); word(c, &t(name), 11.5, 500, Align::Center, rect(r.x, r.bottom() + 6.0, r.w, 16.0), ink(self.pale, 1.0)); } Some(a) => { let a = &self.apps[*a]; icon(c, &a.icon, &a.name, *r); } } }
        let end = v.iter().filter(|x| x.1.is_none()).map(|x| x.0.bottom()).fold(0.0, f32::max) + self.glide.at; self.glide.bounds(end + 70.0, self.grid.h); let bar = rect(20.0, 62.0 - self.glide.at.min(0.0), w - 40.0, 42.0); glass(c, bar, 21.0, dark); c.symbol("magnifying-glass.bold", rect(bar.x + 14.0, bar.cy() - 8.0, 16.0, 16.0), ink(!dark, 0.7)); word(c, &t("App Gallery"), 15.0, 500, Align::Center, rect(bar.x, bar.y + 10.5, bar.w, 20.0), ink(!dark, 0.75));
    }
}
/// Widgets below each other, two of the square ones in a row, each with room for its name.
pub fn flow(kinds: &[String], w: f32, y: f32) -> Vec<(String, Rect)> {
    let (m, g, under) = (20.0, 16.0, 30.0); let cw = (w - 2.0 * m - g) / 2.0; let (mut y, mut x) = (y, 0); let mut o = vec![]; for k in kinds { let (a, b) = crate::widgets::cells(k); if a > 2 { if x == 1 { y += cw + under; x = 0; } let r = rect(m, y, w - 2.0 * m, if b > 2 { w - 2.0 * m } else { cw }); y += r.h + under; o.push((k.clone(), r)); } else { o.push((k.clone(), rect(m + x as f32 * (cw + g), y, cw, cw))); x += 1; if x == 2 { x = 0; y += cw + under; } } } o
}
/// A widget with its name below.
pub fn card(c: &mut Rec, k: &str, r: Rect, sys: &Sys, dark: bool, ink: gfx::Color) { crate::widgets::draw(c, k, r, sys, dark); word(c, &crate::widgets::name(k), 11.5, 500, Align::Center, rect(r.x, r.bottom() + 5.0, r.w, 16.0), ink); }
/// One of the four places in a large folder.
pub fn big_cell(r: Rect, k: usize) -> Rect { let m = r.w * 0.1; let g = r.w * 0.08; let z = (r.w - 2.0 * m - g) / 2.0; rect(r.x + m + (k % 2) as f32 * (z + g), r.cy() - z - g / 2.0 + (k / 2) as f32 * (z + g), z, z) }
fn mini(r: Rect, k: usize) -> Rect { let z = r.w * 0.22; let g = r.w * 0.06; let m = (r.w - 3.0 * z - 2.0 * g) / 2.0; rect(r.x + m + (k % 3) as f32 * (z + g), r.y + m + (k / 3) as f32 * (z + g), z, z) }

pub fn cap(s: &str) -> String { let mut c = s.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str()) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn everything_has_a_place_of_its_own() { let h = Home::new(384.0, 832.0, crate::apps::ours()); for p in &h.pages { let v: Vec<&Thing> = p.iter().map(|s| &s.what).collect(); let l = places(&v); let mut seen = std::collections::HashSet::new(); for (t, l) in v.iter().zip(l) { let (c, r) = l.expect("no room"); let (w, q) = t.cells(); for x in c..c + w { for y in r..r + q { assert!(x < COLS && y < ROWS && seen.insert((x, y))); } } } } }
    #[test] fn what_is_large_is_square() { for (w, h) in [(384.0, 832.0), (411.0, 891.0), (360.0, 740.0), (673.0, 841.0)] { let g = Grid::new(w, h); let a = g.face(g.cell(0, 0, 2, 2), false); assert!((a.w - a.h).abs() < 0.01, "{a:?}"); let b = g.face(g.cell(0, 0, 4, 2), false); assert!((b.h - a.h).abs() < 0.01); let q = big_cell(a, 0); assert!((q.w - q.h).abs() < 0.01 && a.has(big_cell(a, 3).right() - 0.1, big_cell(a, 3).bottom() - 0.1)); } }
    #[test] fn only_what_is_there() {
        let app = |id: &str| App { id: id.into(), name: id.into(), icon: id.into(), kind: "tools", android: false, system: true }; let mut h = Home::new(384.0, 832.0, vec![]); let has = |h: &Home, id: &str| h.pages.iter().chain([&h.dock]).flatten().any(|s| match &s.what { Thing::App(a) => a == id, Thing::Folder { apps, .. } => apps.iter().any(|a| a == id), _ => false });
        assert!(h.news(["phone", "photos", "settings"].map(app).to_vec())); assert!(has(&h, "photos") && !has(&h, "clock") && !has(&h, "videos") && h.dock.len() == 3 && !h.pages.iter().flatten().any(|s| matches!(&s.what, Thing::App(a) if a == "photos"))); assert!(!h.news(["phone", "photos", "settings"].map(app).to_vec()));
        assert!(h.news(["phone", "photos", "settings", "orbita"].map(app).to_vec())); assert!(has(&h, "orbita")); assert!(h.news(["phone", "settings"].map(app).to_vec())); assert!(!has(&h, "orbita") && !h.pages.iter().flatten().any(|s| matches!(s.what, Thing::Folder { .. })));
    }
    #[test] fn what_is_kept_comes_back() { let h = Home::new(384.0, 832.0, vec![]); let s = h.save(); let mut g = Home::new(384.0, 832.0, vec![]); g.pages.clear(); g.load(&s).unwrap(); assert_eq!(g.save(), s); assert!(g.load("{}").is_none()); assert!(g.load("nonsense").is_none()); assert_eq!(g.save(), s); }
    #[test] fn every_app_of_a_page_is_known() { let h = Home::new(384.0, 832.0, crate::apps::ours()); for s in h.pages.iter().flatten().chain(&h.dock) { match &s.what { Thing::App(a) => assert!(h.app(a).is_some(), "{a}"), Thing::Folder { apps, .. } => for a in apps { assert!(h.app(a).is_some(), "{a}") }, _ => {} } } }
}
