//! The home screen: pages of icons, folders (small and large) and widgets, the dock, the page of widgets on the left
//! and the App Gallery on the right.
use crate::host::{App, Sys};
use crate::pic::*;
use gfx::{black, hex, rect, white, Align, Paint, Rec, Rect};
use sysanim::{Anim, Gel, Motion, Scroller, Spring};
use tongue::t;

#[derive(Clone, PartialEq, Debug)]
pub enum Thing { App(String), Folder { name: String, apps: Vec<String>, big: bool }, Widget(String, u8, u8) }
impl Thing {
    pub fn cells(&self) -> (usize, usize) { match self { Thing::App(_) => (1, 1), Thing::Folder { big, .. } => if *big { (2, 2) } else { (1, 1) }, Thing::Widget(_, w, h) => (*w as usize, *h as usize) } }
    pub fn save(&self) -> serde_json::Value { match self { Thing::App(a) => serde_json::json!(a), Thing::Folder { name, apps, big } => serde_json::json!({ "folder": name, "apps": apps, "big": big }), Thing::Widget(k, w, h) => serde_json::json!({ "widget": k, "w": w, "h": h }) } }
    pub fn load(v: &serde_json::Value) -> Option<Thing> { if let Some(s) = v.as_str() { return Some(Thing::App(s.into())); } if let Some(n) = v["folder"].as_str() { return Some(Thing::Folder { name: n.into(), apps: v["apps"].as_array()?.iter().filter_map(|a| a.as_str().map(String::from)).collect(), big: v["big"] == true }); } Some(Thing::Widget(v["widget"].as_str()?.into(), v["w"].as_u64()?.clamp(1, 4) as u8, v["h"].as_u64()?.clamp(1, 6) as u8)) }
}
pub struct Spot { pub what: Thing, pub at: Motion<2>, pub press: Anim, pub gel: Gel, pub small: Anim, set: bool }
impl Spot { pub fn new(what: Thing) -> Spot { Spot { what, at: Motion::new([0.0; 2]).with(Spring::new(0.38, 0.8)), press: Anim::at(0.0), gel: Gel::default(), small: Anim::at(1.0), set: false } } }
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
    pub gone: Option<String>, /// this one is at the finger
    pub held: Option<At>, pub left: Vec<String>, pub glide: Scroller, pub apps: Vec<App> }
impl Home {
    pub fn new(w: f32, h: f32, apps: Vec<App>) -> Home {
        let a = |s: &str| Spot::new(Thing::App(s.into())); let f = |n: &str, v: &[&str], big: bool| Spot::new(Thing::Folder { name: t(n), apps: v.iter().map(|s| s.to_string()).collect(), big }); let wd = |k: &str, w: u8, h: u8| Spot::new(Thing::Widget(k.into(), w, h));
        let pages = vec![vec![wd("weather", 2, 2), wd("day", 2, 2), a("photos"), a("camera"), a("maps"), a("clock"), f("Photos & Music", &["music", "videos", "photos", "books", "camera", "voice"], true), a("notes"), a("reminders"), a("market"), a("settings"), a("calendar"), a("email"), a("files"), a("home")], vec![wd("music", 4, 2), a("contacts"), a("translate"), a("calculator"), a("books"), f("Games", &["chess", "games"], false), a("voice"), a("videos"), a("miria"), a("weather")]];
        Home { pages, dock: ["phone", "mechat", "browser", "music"].iter().map(|s| a(s)).collect(), at: Anim::at(1.0).with(Spring::new(0.42, 0.88)).eps(0.0006), grid: Grid::new(w, h), edit: false, shake: 0.0, gone: None, held: None, left: ["weather", "battery", "calendar", "music", "notes"].map(String::from).to_vec(), glide: Scroller::default(), apps }
    }
    pub fn save(&self) -> String { let v = |p: &Vec<Spot>| p.iter().map(|s| s.what.save()).collect::<Vec<_>>(); serde_json::json!({ "pages": self.pages.iter().map(v).collect::<Vec<_>>(), "dock": v(&self.dock), "left": self.left }).to_string() }
    pub fn load(&mut self, s: &str) -> Option<()> { let v: serde_json::Value = serde_json::from_str(s).ok()?; let p = |v: &serde_json::Value| -> Option<Vec<Spot>> { Some(v.as_array()?.iter().filter_map(Thing::load).map(Spot::new).collect()) }; let pages: Vec<_> = v["pages"].as_array()?.iter().filter_map(p).collect(); if pages.is_empty() { return None; } self.dock = p(&v["dock"])?; self.pages = pages; if let Some(l) = v["left"].as_array() { self.left = l.iter().filter_map(|x| x.as_str().map(String::from)).collect(); } Some(()) }
    /// How many pages there are, with the widgets on the left and the gallery on the right.
    pub fn count(&self) -> usize { self.pages.len() + 2 }
    pub fn app(&self, id: &str) -> Option<&App> { self.apps.iter().find(|a| a.id == id) }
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
    pub fn of_app(&self, id: &str) -> Option<Rect> {
        let is = |s: &Spot| matches!(&s.what, Thing::App(a) if a == id); if let Some(p) = self.now().checked_sub(1).filter(|p| *p < self.pages.len()) { if let Some(i) = self.pages[p].iter().position(is) { return self.face((p, i)); } for (i, s) in self.pages[p].iter().enumerate() { if let Thing::Folder { apps, big, .. } = &s.what { if let Some(k) = apps.iter().position(|a| a == id) { let r = self.face((p, i))?; return Some(if *big { big_cell(r, k.min(3)) } else { mini(r, k.min(8)) }); } } } }
        self.dock.iter().position(is).and_then(|i| self.face((DOCK, i)))
    }
    pub fn hit(&self, x: f32, y: f32) -> Option<At> { if let Some(i) = (0..self.dock.len()).find(|i| self.face((DOCK, *i)).is_some_and(|r| r.inset(-9.0).has(x, y))) { return Some((DOCK, i)); } let p = self.now().checked_sub(1).filter(|p| *p < self.pages.len())?; (0..self.pages[p].len()).find(|i| self.face((p, *i)).is_some_and(|r| rect(r.x - 6.0, r.y - 6.0, r.w + 12.0, r.h + 26.0).has(x, y))).map(|i| (p, i)) }
    pub fn tick(&mut self, dt: f32) -> bool {
        let mut m = self.at.tick(dt) | self.glide.tick(dt) & self.glide.moving; for s in self.pages.iter_mut().flatten().chain(self.dock.iter_mut()) { m |= s.at.tick(dt) | s.press.tick(dt) | s.gel.tick(dt) | s.small.tick(dt); } if self.edit { self.shake += dt; m = true; } m
    }
    /// All of it. `k`: how much of it is there (it steps back while something opens), `sys`: for the widgets.
    pub fn draw(&mut self, c: &mut Rec, sys: &Sys, dark: bool) {
        let (w, n) = (self.grid.w, self.pages.len()); let at = self.at.val(); for p in 0..n { let x = self.off(p); if x.abs() >= w { continue; } c.with(|c| { c.shift(x, 0.0); for i in 0..self.pages[p].len() { self.one(c, p, i, sys, dark, x); } }); }
        if at < 0.999 { c.with(|c| { c.shift(-at * w, 0.0); self.left(c, sys, dark); }); }
        let g = (n as f32 + 1.0 - at) * w; if g < w { c.with(|c| { c.shift(g, 0.0); self.gallery(c); }); }
        // the dock goes away with the first and the last page
        let k = (at.min(n as f32 + 1.0 - at)).clamp(0.0, 1.0); if k > 0.01 { let b = self.grid.dock_box(); let y = (1.0 - k) * 130.0; c.with(|c| { c.shift(0.0, y); glass(c, b, 34.0, dark); for i in 0..self.dock.len() { self.one(c, DOCK, i, sys, dark, 0.0); } }); c.with(|c| { c.fade(k); self.dots(c, at); }); }
    }
    fn dots(&self, c: &mut Rec, at: f32) { let n = self.pages.len(); let y = self.grid.dock - 17.0; let x0 = self.grid.w / 2.0 - (n + 1) as f32 * 6.5; for i in 0..n + 2 { let k = 1.0 - (at - i as f32).abs().min(1.0); let z = 6.0 + 1.5 * k; let r = rect(x0 + i as f32 * 13.0 - z / 2.0, y - z / 2.0, z, z); if i == 0 { c.symbol("list.bold", r.inset(-1.5), white(0.4 + 0.6 * k)); } else if i == n + 1 { c.symbol("squares-four.fill", r.inset(-1.5), white(0.4 + 0.6 * k)); } else { c.fill(r, z / 2.0, white(0.36 + 0.64 * k)); } } }
    pub fn one(&self, c: &mut Rec, p: usize, i: usize, sys: &Sys, dark: bool, off: f32) {
        let s = &self.spots(p)[i]; if self.held == Some((p, i)) && !off.is_nan() { return; } if matches!(&s.what, Thing::App(a) if Some(a) == self.gone.as_ref()) { return; } let r = self.seat(p, s); if r.x + off > self.grid.w || r.right() + off < 0.0 { return; }
        c.with(|c| {
            let z = (1.0 - 0.09 * s.press.val()) * s.small.val(); if self.edit { let q = (i * 7 + p % 9) as f32; c.shift((self.shake * 23.0 + q).sin() * 0.7, (self.shake * 19.0 + q * 1.7).cos() * 0.7); } if (z - 1.0).abs() > 0.0005 { c.zoom(z, r.cx(), r.cy()); } let l = s.gel.lean(); c.shift(l[0], l[1]);
            let name = match &s.what { Thing::App(a) => { let a = self.app(a); let (ic, nm) = a.map_or(("app", ""), |a| (a.icon.as_str(), a.name.as_str())); icon(c, ic, nm, r); nm.to_string() } Thing::Folder { name, apps, big } => { self.folder(c, r, apps, *big, dark); name.clone() } Thing::Widget(k, w, _) => { widget(c, k, r, *w > 2, sys, dark); String::new() } };
            if p != DOCK && !name.is_empty() { word(c, &name, 11.5, 500, Align::Center, rect(r.cx() - self.grid.cw, r.bottom() + 5.0, self.grid.cw * 2.0, 16.0), white(1.0)); }
            if self.edit { let b = rect(r.x - 7.0, r.y - 7.0, 22.0, 22.0); c.fill(b, 11.0, white(0.86)); c.fill(rect(b.cx() - 5.0, b.cy() - 1.0, 10.0, 2.0), 1.0, hex(0x202024)); }
        });
    }
    fn folder(&self, c: &mut Rec, r: Rect, apps: &[String], big: bool, dark: bool) {
        glass(c, r, if big { 30.0 } else { r.w * 0.26 }, dark); let pic = |c: &mut Rec, a: &str, q: Rect| if let Some(a) = self.app(a) { icon(c, &a.icon, &a.name, q); };
        if big { for (k, a) in apps.iter().take(if apps.len() > 4 { 3 } else { 4 }).enumerate() { pic(c, a, big_cell(r, k)); } if apps.len() > 4 { let q = big_cell(r, 3); for (k, a) in apps.iter().skip(3).take(4).enumerate() { let z = q.w * 0.45; pic(c, a, rect(q.x + (k % 2) as f32 * (q.w - z), q.y + (k / 2) as f32 * (q.h - z), z, z)); } } } else { for (k, a) in apps.iter().take(9).enumerate() { pic(c, a, mini(r, k)); } }
    }
    fn left(&mut self, c: &mut Rec, sys: &Sys, dark: bool) {
        let (w, h) = (self.grid.w, self.grid.h); let m = 20.0; let cw = (w - 2.0 * m - 14.0) / 2.0; let mut y = 62.0 - self.glide.at; let bar = rect(m, y, w - 2.0 * m, 42.0); glass(c, bar, 21.0, dark); c.symbol("magnifying-glass.bold", rect(bar.x + 14.0, bar.cy() - 8.0, 16.0, 16.0), white(0.7)); word(c, &t("Search"), 15.0, 500, Align::Start, rect(bar.x + 38.0, bar.y + 10.5, 200.0, 20.0), white(0.7)); y += 58.0; let mut x = 0;
        for k in &self.left { let wide = matches!(k.as_str(), "calendar" | "music" | "notes"); if wide && x == 1 { y += cw + 14.0; x = 0; } let r = if wide { rect(m, y, w - 2.0 * m, if k == "calendar" { w - 2.0 * m } else { cw }) } else { rect(m + x as f32 * (cw + 14.0), y, cw, cw) }; widget(c, k, r, wide, sys, dark); if wide { y += r.h + 14.0; } else { x += 1; if x == 2 { x = 0; y += cw + 14.0; } } }
        if x == 1 { y += cw + 14.0; } self.glide.bounds(y + self.glide.at + 40.0, h);
    }
    /// Which app stands where in the gallery: its small pictures open the app, the group of four opens the whole kind.
    pub fn gallery_spots(&self) -> Vec<(Rect, Option<usize>, &'static str)> {
        let (w, m) = (self.grid.w, 22.0); let cw = (w - 2.0 * m - 18.0) / 2.0; let mut o = vec![]; let mut n = 0; for (kind, _) in crate::apps::KINDS { let v: Vec<usize> = self.apps.iter().enumerate().filter(|(_, a)| a.kind == *kind).map(|x| x.0).collect(); if v.is_empty() { continue; } let r = rect(m + (n % 2) as f32 * (cw + 18.0), 124.0 + (n / 2) as f32 * (cw + 34.0) - self.glide.at, cw, cw); n += 1; o.push((r, None, *kind)); for (k, a) in v.iter().take(if v.len() > 4 { 3 } else { 4 }).enumerate() { o.push((big_cell(r, k), Some(*a), *kind)); } if v.len() > 4 { let q = big_cell(r, 3); let z = q.w * 0.45; for (k, a) in v.iter().skip(3).take(4).enumerate() { o.push((rect(q.x + (k % 2) as f32 * (q.w - z), q.y + (k / 2) as f32 * (q.h - z), z, z), Some(*a), *kind)); } } } o
    }
    fn gallery(&mut self, c: &mut Rec) {
        let w = self.grid.w; let v = self.gallery_spots(); for (r, a, kind) in &v { match a { None => { glass(c, *r, 30.0, true); let name = crate::apps::KINDS.iter().find(|k| k.0 == *kind).map_or("", |k| k.1); word(c, &t(name), 11.5, 500, Align::Center, rect(r.x, r.bottom() + 6.0, r.w, 16.0), white(1.0)); } Some(a) => { let a = &self.apps[*a]; icon(c, &a.icon, &a.name, *r); } } }
        let end = v.iter().filter(|x| x.1.is_none()).map(|x| x.0.bottom()).fold(0.0, f32::max) + self.glide.at; self.glide.bounds(end + 70.0, self.grid.h); let bar = rect(20.0, 62.0 - self.glide.at.min(0.0), w - 40.0, 42.0); glass(c, bar, 21.0, true); c.symbol("magnifying-glass.bold", rect(bar.x + 14.0, bar.cy() - 8.0, 16.0, 16.0), white(0.7)); word(c, &t("App Gallery"), 15.0, 500, Align::Center, rect(bar.x, bar.y + 10.5, bar.w, 20.0), white(0.75));
    }
}
/// One of the four places in a large folder.
pub fn big_cell(r: Rect, k: usize) -> Rect { let m = r.w * 0.1; let g = r.w * 0.08; let z = (r.w - 2.0 * m - g) / 2.0; rect(r.x + m + (k % 2) as f32 * (z + g), r.cy() - z - g / 2.0 + (k / 2) as f32 * (z + g), z, z) }
fn mini(r: Rect, k: usize) -> Rect { let z = r.w * 0.22; let g = r.w * 0.06; let m = (r.w - 3.0 * z - 2.0 * g) / 2.0; rect(r.x + m + (k % 3) as f32 * (z + g), r.y + m + (k / 3) as f32 * (z + g), z, z) }

fn sky(code: u8) -> (gfx::Color, gfx::Color) { match code { 0..=2 => (hex(0x2f8bf0), hex(0x7cc4ff)), 95..=99 => (hex(0x2a2d44), hex(0x5d5a86)), _ => (hex(0x5a7699), hex(0x9db4c9)) } }
fn sky_word(code: u8) -> String { t(match code { 0 => "Clear sky", 1 => "Mostly clear", 2 => "Partly cloudy", 45 | 48 => "Fog", 51..=57 => "Drizzle", 61..=67 => "Rain", 71..=77 | 85 | 86 => "Snow", 80..=82 => "Showers", 95..=99 => "Thunderstorm", _ => "Cloudy" }) }
fn sky_sign(code: u8) -> &'static str { match code { 0 => "sun.fill", 1 | 2 => "cloud-sun.fill", 45 | 48 => "cloud-fog.fill", 51..=67 | 80..=82 => "cloud-rain.fill", 71..=77 | 85 | 86 => "cloud-snow.fill", 95..=99 => "cloud-lightning.fill", _ => "cloud.fill" } }
/// A widget. The same ones as on the desktop, in the measures of a phone.
pub fn widget(c: &mut Rec, kind: &str, r: Rect, wide: bool, s: &Sys, dark: bool) {
    let rad = 28.0; let p = r.w.min(r.h) * 0.095; let i = r.inset(p); let w = white(1.0);
    match kind {
        "weather" => { let (a, b) = sky(s.weather.1); c.fill(r, rad, Paint::down(a, b)); c.ring(r, rad, 1.0, Paint::down(white(0.35), white(0.06))); word(c, &s.weather.2, 14.0, 600, Align::Start, i, w); word(c, &format!("{}°", s.weather.0), 46.0, 500, Align::Start, rect(i.x, i.y + 13.0, i.w, 60.0), w); c.symbol(sky_sign(s.weather.1), rect(i.right() - 26.0, i.y - 1.0, 26.0, 26.0), white(1.0)); word(c, &sky_word(s.weather.1), 12.5, 500, Align::Start, rect(i.x, i.bottom() - 18.0, i.w, 20.0), white(0.85)); }
        "day" => { let (a, b, ink, low) = if dark { (hex(0x212121), hex(0x101010), w, hex(0xcfcfcf)) } else { (w, hex(0xededf0), hex(0x111111), hex(0x5c5c60)) }; c.fill(r, rad, Paint::down(a, b)); c.ring(r, rad, 1.0, white(if dark { 0.1 } else { 0.7 })); word(c, &cap(&s.weekday), 14.0, 600, Align::Start, i, hex(0xff3b30)); word(c, &s.day.to_string(), 46.0, 500, Align::Start, rect(i.x, i.y + 13.0, i.w, 60.0), ink); word(c, &t("No Events"), 12.5, 500, Align::Start, rect(i.x, i.bottom() - 18.0, i.w, 20.0), low); }
        "battery" => { glass(c, r, rad, dark); let z = i.w * 0.62; let q = rect(r.cx() - z / 2.0, i.y + 2.0, z, z); c.ring(q, z / 2.0, 8.0, white(0.16)); arc(c, q, s.battery, if s.battery < 0.2 { hex(0xff453a) } else { hex(0x32d74b) }); c.symbol("device-mobile.fill", q.mid(z * 0.4, z * 0.4), w); word(c, &format!("{:.0}%", s.battery * 100.0), 17.0, 600, Align::Center, rect(r.x, i.bottom() - 24.0, r.w, 24.0), w); }
        "music" => {
            glass(c, r, rad, dark); let Some((a, b, on, at, of)) = &s.music else { c.symbol("music-notes.fill", rect(r.cx() - 16.0, r.cy() - 26.0, 32.0, 32.0), white(0.5)); word(c, &t("Not playing"), 13.0, 500, Align::Center, rect(r.x, r.cy() + 12.0, r.w, 20.0), white(0.6)); return };
            let z = if wide { i.h * 0.52 } else { i.h * 0.4 }; let q = rect(i.x, i.y, z, z); c.fill(q, z * 0.2, Paint::slant(hex(0xff4fa0), hex(0x7a3cff))); c.symbol("music-note.fill", q.mid(z * 0.5, z * 0.5), w); let x = q.right() + 14.0; let ww = i.right() - x; word(c, a, 16.0, 600, Align::Start, rect(x, q.cy() - 21.0, ww, 22.0), w); word(c, b, 13.0, 500, Align::Start, rect(x, q.cy() + 1.0, ww, 20.0), white(0.65));
            let y = q.bottom() + 12.0; let l = rect(i.x, y, i.w, 5.0); c.fill(l, 2.5, white(0.2)); c.fill(rect(l.x, l.y, l.w * (at / of.max(1.0)).clamp(0.0, 1.0), l.h), 2.5, w); let cy = (y + 5.0 + i.bottom()) / 2.0; for (k, n) in ["skip-back.fill", if *on { "pause.fill" } else { "play.fill" }, "skip-forward.fill"].iter().enumerate() { let z = if k == 1 { 30.0 } else { 23.0 }; c.symbol(n, rect(r.cx() + (k as f32 - 1.0) * 74.0 - z / 2.0, cy - z / 2.0, z, z), w); }
        }
        "calendar" => {
            glass(c, r, rad, dark); word(c, &cap(&s.date), 15.0, 600, Align::Start, i, w); let (cw, ch) = (i.w / 7.0, (i.h - 28.0) / 6.0); let first = (s.month.0 + 6) % 7; for d in 0..s.month.1 { let k = (d + first) as usize; let q = rect(i.x + (k % 7) as f32 * cw, i.y + 30.0 + (k / 7) as f32 * ch, cw, ch); if d + 1 == s.day { let z = ch.min(cw) - 2.0; c.fill(q.mid(z, z), z / 2.0, hex(0xff0084)); } word(c, &(d + 1).to_string(), 13.0, if d + 1 == s.day { 700 } else { 500 }, Align::Center, rect(q.x, q.cy() - 9.0, q.w, 18.0), white(if k % 7 > 4 { 0.6 } else { 1.0 })); }
        }
        _ => { c.fill(r, rad, Paint::down(hex(0xffd95a), hex(0xffb42e))); word(c, &t("Notes"), 14.0, 700, Align::Start, i, black(0.75)); words(c, &t("Nothing written yet"), 14.0, 500, Align::Start, rect(i.x, i.y + 26.0, i.w, i.h), 3, black(0.6)); }
    }
}
/// A part of a ring, from the top and to the right.
fn arc(c: &mut Rec, r: Rect, k: f32, col: gfx::Color) { if k <= 0.004 { return; } let q = -std::f32::consts::FRAC_PI_2; let mut p = gfx::Path::new(); p.arc(r.cx(), r.cy(), r.w / 2.0 - 4.0, q, q + std::f32::consts::TAU * k.min(1.0)); c.stroke(&p, 8.0, col); }
pub fn cap(s: &str) -> String { let mut c = s.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str()) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn everything_has_a_place_of_its_own() { let h = Home::new(384.0, 832.0, crate::apps::ours()); for p in &h.pages { let v: Vec<&Thing> = p.iter().map(|s| &s.what).collect(); let l = places(&v); let mut seen = std::collections::HashSet::new(); for (t, l) in v.iter().zip(l) { let (c, r) = l.expect("no room"); let (w, q) = t.cells(); for x in c..c + w { for y in r..r + q { assert!(x < COLS && y < ROWS && seen.insert((x, y))); } } } } }
    #[test] fn what_is_large_is_square() { for (w, h) in [(384.0, 832.0), (411.0, 891.0), (360.0, 740.0), (673.0, 841.0)] { let g = Grid::new(w, h); let a = g.face(g.cell(0, 0, 2, 2), false); assert!((a.w - a.h).abs() < 0.01, "{a:?}"); let b = g.face(g.cell(0, 0, 4, 2), false); assert!((b.h - a.h).abs() < 0.01); let q = big_cell(a, 0); assert!((q.w - q.h).abs() < 0.01 && a.has(big_cell(a, 3).right() - 0.1, big_cell(a, 3).bottom() - 0.1)); } }
    #[test] fn what_is_kept_comes_back() { let h = Home::new(384.0, 832.0, vec![]); let s = h.save(); let mut g = Home::new(384.0, 832.0, vec![]); g.pages.clear(); g.load(&s).unwrap(); assert_eq!(g.save(), s); assert!(g.load("{}").is_none()); assert!(g.load("nonsense").is_none()); assert_eq!(g.save(), s); }
    #[test] fn every_app_of_a_page_is_known() { let h = Home::new(384.0, 832.0, crate::apps::ours()); for s in h.pages.iter().flatten().chain(&h.dock) { match &s.what { Thing::App(a) => assert!(h.app(a).is_some(), "{a}"), Thing::Folder { apps, .. } => for a in apps { assert!(h.app(a).is_some(), "{a}") }, _ => {} } } }
}
