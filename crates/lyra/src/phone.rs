//! An app for phones (`"device": "phone"`): its windows are pages on one screen, the last one in front, and who swipes back closes
//! it. The desktop around it sees a single window. On a computer that window looks like a phone, to try the app out; on a phone it
//! is the whole screen, and this only keeps the app out of the corners and the clock (`edges`).
use std::cell::RefCell;
use std::collections::VecDeque;
use ui::{Col, Fill, Side, Tone, Trans, View};
use wire::{Menu, Spec, ToApp, ToBoard};

/// The window that the desktop knows, and what is touched in it that is not of the app.
const ONE: u32 = 1; const OWN: u32 = 1 << 29; const MENU: u32 = 1 << 30; pub const BACK: u32 = OWN + 1; const LIGHT: u32 = OWN + 2; const TURN: u32 = OWN + 3; pub const LEAVE: u32 = OWN + 4; const PEEK: u32 = OWN + 5;
/// The screen of the phone on a computer, and its edge.
pub const SCREEN: (f32, f32) = (384.0, 832.0); const EDGE: f32 = 11.0; /// so high is the bar over a page
const BAR: f32 = 52.0; /// around the phone: left, above, right (what one does with it), below
const AWAY: [f32; 4] = [22.0, 40.0, 66.0, 22.0];

static EDGES: std::sync::Mutex<[f32; 4]> = std::sync::Mutex::new([0.0; 4]);
/// What of the screen is not for the app: left, top, right, bottom. Said by who shows it, before the size.
pub fn edges(e: [f32; 4]) { *EDGES.lock().unwrap() = e; }
/// How much of the lower edge the keyboard covers.
pub fn keyed() -> f32 { let n = EDGES.lock().unwrap()[3]; if n > 150.0 { n } else { 0.0 } }

/// The screen in a window of that size.
pub fn glass(w: f32, h: f32) -> gfx::Rect { gfx::rect(AWAY[0] + EDGE, AWAY[1] + EDGE, w - AWAY[0] - AWAY[2] - 2.0 * EDGE, h - AWAY[1] - AWAY[3] - 2.0 * EDGE) }
/// How many pages lie on each other.
pub fn deep() -> usize { DEEP.load(std::sync::atomic::Ordering::Relaxed) }
/// Whether the page in front goes back with the finger (then the edge of the screen is the app's).
pub fn turns() -> bool { TURNS.load(std::sync::atomic::Ordering::Relaxed) }
static TURNS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static DEEP: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// What the page in front is painted with, for the clock over it: a dark colour of its own, a light one, or none (as the phone is).
pub fn ground() -> Option<bool> { match GROUND.load(std::sync::atomic::Ordering::Relaxed) { 1 => Some(true), 2 => Some(false), _ => None } }
static GROUND: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
/// Whether the page in front has no ground at all, since something else is seen through it: a map (`.bare(clear: true)`).
pub fn clear() -> bool { CLEAR.load(std::sync::atomic::Ordering::Relaxed) }
static CLEAR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn seen_through(v: &View, deep: u8) -> bool { v.m.keys.iter().any(|k| k.0 == "clear:") || deep > 0 && v.kids.iter().any(|k| seen_through(k, deep - 1)) }
/// (`.bare(dark: true)`: what lies under the clock is dark, whatever the phone is)
fn said(v: &View, deep: u8) -> Option<bool> { if let Some(k) = v.m.keys.iter().find(|k| k.0 == "dark:" || k.0 == "light:") { return Some(k.0 == "dark:"); } if deep == 0 { return None; } v.kids.iter().find_map(|k| said(k, deep - 1)) }
/// (a page that fills the screen says it with the first thing in it that does)
fn shade(v: &View) -> Option<bool> {
    let c = match &v.m.bg { Some(Fill::One(Col::C(c)) | Fill::Down(Col::C(c), _)) if c[3] > 0.9 => Some(*c), Some(Fill::Linear(_, l)) => l.first().and_then(|x| if let Col::C(c) = x.1 { Some(c) } else { None }), _ => None };
    if let Some(c) = c { return Some(0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2] < 0.6); } if v.m.bg.is_some() { return None; } v.kids.iter().find(|k| matches!(k.m.w, Some(ui::Len::Fill(_))) && matches!(k.m.h, Some(ui::Len::Fill(_)))).and_then(shade)
}

struct Page { id: u32, title: String, view: Option<View>, gen: u32, shut: bool, at: Stand, /// which of its own pages `view` shows, and those before it as they were left
    seen: usize, low: Vec<(usize, View)> }
/// How a page stands on the screen, as its app says it.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Stand { /// which of its own pages is seen (`split`), how many it has, and what this one is called
    pub level: usize, pub levels: usize, pub name: String, /// something lies over it that the way back takes away (`app.back`), and what is seen then
    pub back: bool, /// the name is that of the page which is seen, however deep it lies (`pages`)
    pub each: bool, pub over: String, /// that is a page which came from below (`falls`): the one behind it stays as it is
    pub fall: bool, /// without the bar (`app.bare`), and out to the edges
    pub bare: bool, pub whole: bool }
thread_local! { static FREE: std::cell::Cell<[f32; 4]> = const { std::cell::Cell::new([0.0; 4]) }; }
/// What of the screen lies under the clock and the line below.
pub fn free() -> [f32; 4] { FREE.with(|f| f.get()) }
/// Stands between an app and the desktop.
pub struct Phone { pages: Vec<Page>, menus: Vec<Menu>, gen: u32, had: VecDeque<(u32, u32, u32)>, size: (f32, f32), /// so high a window can be on this computer
    most: f32, open: bool, /// on a computer: the phone is drawn around it
    dress: bool, lies: bool, /// what was not for the app when its pages got their size
    kept: [f32; 4], look: Option<ToApp>, dark: bool, name: String, /// for the app, from here
    pub tell: Vec<ToApp>, /// it was moved deeper or back: for how the page comes
    deeper: bool, /// the colour of its icon
    tint: u32, /// said of a window that is not there yet
    next: Option<(u32, Stand)>, /// a finger has this page (the window, its own page), and what lies below it is seen
    turn: Option<(u32, usize)> }
thread_local! { static NOW: RefCell<Option<Phone>> = const { RefCell::new(None) }; }
/// The colour of an app, of which its pages have their light: what its icon has most of.
pub const PLAIN: u32 = 0x8a6bff;
thread_local! { static TINT: std::cell::Cell<u32> = const { std::cell::Cell::new(PLAIN) }; }
pub fn tint() -> gfx::Color { gfx::hex(TINT.with(|t| t.get())) }
pub fn dye(icon: Option<Vec<u8>>) { let Some(i) = icon.and_then(|b| gfx::Image::decode(&b)) else { return }; let mut bins = [[0f32; 4]; 24]; let px = i.px(); let step = (px.len() / 9000).max(1);
    for p in px.iter().step_by(step) { if p >> 24 < 200 { continue; } let c = [(p >> 16 & 255) as f32 / 255.0, (p >> 8 & 255) as f32 / 255.0, (p & 255) as f32 / 255.0]; let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2])); let d = hi - lo; if d < 0.12 || hi < 0.2 { continue; }
        let h = if hi == c[0] { ((c[1] - c[2]) / d).rem_euclid(6.0) } else if hi == c[1] { (c[2] - c[0]) / d + 2.0 } else { (c[0] - c[1]) / d + 4.0 }; let w = d * d; let b = &mut bins[(h * 4.0) as usize % 24]; for k in 0..3 { b[k] += c[k] * w; } b[3] += w; }
    let all: f32 = bins.iter().map(|b| b[3]).sum(); let best = (0..24).max_by(|a, b| (bins[*a][3]).total_cmp(&bins[*b][3])).unwrap(); if all < 25.0 { return; } let mut s = [0f32; 4]; for d in [23, 0, 1] { let b = bins[(best + d) % 24]; for k in 0..4 { s[k] += b[k]; } }
    let c = [s[0] / s[3], s[1] / s[3], s[2] / s[3]]; let l = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]; let k = if l < 0.34 { (0.34 - l) * 1.1 } else { 0.0 }; let c = c.map(|v| ((v + (1.0 - v) * k) * 255.0).round() as u32); TINT.with(|t| t.set(c[0] << 16 | c[1] << 8 | c[2])); }
/// Whether this app runs as one for phones.
pub fn on() -> bool { NOW.with(|n| n.borrow().is_some()) }
pub fn begin(dress: bool, name: &str) { ui::kit::for_phones(true); NOW.with(|n| *n.borrow_mut() = Some(Phone::new(dress, name))) }
/// Which of its own pages a window shows, of how many. Said before what it shows.
pub fn level(win: u32, at: Stand) { NOW.with(|n| if let Some(p) = n.borrow_mut().as_mut() { let was = p.room(); if let Some(p) = p.pages.iter_mut().find(|p| p.id == win) { p.at = at; } else { p.next = Some((win, at)); } if p.room() != was { p.sizes(); } }) }
/// What the app says, for the desktop.
pub fn out(m: ToBoard) -> Vec<ToBoard> { NOW.with(|n| match n.borrow_mut().as_mut() { Some(p) => p.out(m), None => vec![m] }) }
/// What the desktop says, for the app; and what the desktop has to hear of it.
pub fn back(m: ToApp) -> (Vec<ToApp>, Vec<ToBoard>) { NOW.with(|n| match n.borrow_mut().as_mut() { Some(p) => p.back(m), None => (vec![m], vec![]) }) }
pub fn told() -> Vec<ToApp> { NOW.with(|n| n.borrow_mut().as_mut().map(|p| std::mem::take(&mut p.tell)).unwrap_or_default()) }

impl Phone {
    pub fn new(dress: bool, name: &str) -> Phone { Phone { pages: vec![], menus: vec![], gen: 0, had: VecDeque::new(), size: SCREEN, most: 9999.0, open: false, dress, lies: false, kept: [0.0; 4], look: None, dark: true, name: name.into(), tell: vec![], deeper: true, tint: TINT.with(|t| t.get()), next: None, turn: None } }
    fn edges(&self) -> [f32; 4] { if self.dress { if self.lies { [47.0, 0.0, 47.0, 21.0] } else { [0.0, 54.0, 0.0, 28.0] } } else { *EDGES.lock().unwrap() } }
    fn screen(&self) -> (f32, f32) { if !self.dress { self.size } else if self.lies { (SCREEN.1, SCREEN.0) } else { (SCREEN.0, SCREEN.1.min(self.most - 2.0 * EDGE - AWAY[1] - AWAY[3])) } }
    fn window(&self) -> (f32, f32) { let (w, h) = self.screen(); (w + 2.0 * EDGE + AWAY[0] + AWAY[2], h + 2.0 * EDGE + AWAY[1] + AWAY[3]) }
    /// The bar over a page: only when there is a way back or something to choose.
    fn bar(&self) -> bool { let top = self.pages.last().map(|p| &p.at); if top.is_some_and(|p| p.bare) { return false; } self.pages.len() > 1 || top.is_some_and(|p| p.levels > 1 || p.back && !p.fall) || self.menus.iter().any(|m| !m.items.is_empty()) }
    /// As large as this is a page for the app.
    fn room(&self) -> (f32, f32) { let (w, h) = self.screen(); let e = self.edges(); FREE.with(|f| f.set(e)); if self.pages.last().is_some_and(|p| p.at.whole) { return (w, h); } (w - e[0] - e[2], h - e[1] - e[3] - if self.bar() { BAR } else { 0.0 }) }
    fn sizes(&mut self) { let (w, h) = self.room(); self.tell.extend(self.pages.iter().map(|p| ToApp::Size { win: p.id, w, h })); }

    /// How often one can go back.
    fn deep(&self) -> usize { self.pages.len() + self.pages.last().map_or(0, |p| p.at.level + p.at.back as usize + p.view.as_ref().is_some_and(|v| sheet(v).is_some()) as usize) }
    fn draw(&mut self) -> Vec<ToBoard> {
        if !self.dress { DEEP.store(self.deep(), std::sync::atomic::Ordering::Relaxed); }
        let Some(p) = self.pages.last().filter(|p| p.view.is_some()) else { return vec![] }; let (id, gen, title, view, level, name) = (p.id, p.gen, p.title.clone(), p.view.clone().unwrap(), p.at.level, p.at.name.clone()); let each = p.at.each && level > 0 && !name.is_empty(); let (over, whole, seen, fall) = ((p.at.back && !p.at.fall).then(|| p.at.over.clone()), p.at.whole, p.seen, p.at.fall); let low = p.low.last().filter(|l| l.0 + 1 == seen).map(|l| l.1.clone()); self.gen += 1; self.had.push_back((self.gen, id, gen)); if self.had.len() > 48 { self.had.pop_front(); }
        // (the ground of the page goes on under the clock)
        CLEAR.store(seen_through(&view, 3), std::sync::atomic::Ordering::Relaxed); let dark = said(&view, 3).or_else(|| shade(&view)); GROUND.store(dark.map_or(0, |d| 2 - d as u8), std::sync::atomic::Ordering::Relaxed);
        // (what can go back with the finger: a page of its own, or a window over another one)
        let e = self.edges(); let mut view = view; let pull = over.is_none() && !fall && !covered(&view); if self.turn.is_some_and(|t| t != (id, seen)) { self.turn = None; } let held = self.turn.is_some(); let mut turns = false;
        if let Some((mut low, pages)) = low.filter(|_| pull && seen > 0).and_then(|l| own(&mut view, 5).map(|p| (l, p))) { if let Some(k) = pages.kids.last_mut() { turns = true; k.m.keys.push(("turn:".into(), PEEK)); if held { k.m.enter = Some(Trans::Next); low.m.enter = Some(Trans::Prev); low.m.keys.push(("below:".into(), 0)); let i = pages.kids.len() - 1; pages.kids.insert(i, low); } } }
        let mut over_: Vec<View> = vec![]; if let Some(mut f) = fall.then(|| down(&mut view, 4)).flatten() { if f.m.key == 0 { f = f.key("fall"); } over_.push(f); }
        while let Some(mut s) = lift(&mut view) { if let Some(k) = s.kids.last_mut() { for i in 0..4 { k.m.pad[i] += e[i]; } } over_.push(s); }
        // (the page itself stays the same one when a sheet comes)
        if !over_.is_empty() && view.kids.len() == 1 && view.m.bg.is_none() && view.m.key == 0 { view = view.kids.remove(0); }
        let ground = view.m.bg.clone().unwrap_or(Tone::Window.into()); let foot = if afloat(&mut view, e[3], whole, 4) || whole { 0.0 } else { e[3] }; let mut c = ui::column().align(Side::Fill).fill();
        if self.bar() {
            let pages = self.pages.len() > 1; let many = pages || level > 0 || over.is_some(); let above = if level > 1 && !name.is_empty() && !each { name.clone() } else { title.clone() }; let above = over.clone().filter(|o| !o.is_empty()).unwrap_or(above); let back = if (level > 0 || over.as_ref().is_some_and(|o| !o.is_empty())) && above.chars().count() < 14 { above } else { tongue::t("Back") }; let round = |k: &str, sym: &str| ui::pile().size(42.0, 42.0).round(21.0).bg(Tone::Field).border(1.0, ui::kit::lit()).press(0.86).light().key(k.to_string()).add(ui::symbol(sym, 20.0).col(Tone::Text)); let mut r = ui::row().gap(4.0).fill_w().h(BAR).pad2(14.0, 0.0).key("bar").add_if(many, || round("back", "caret-left.bold").tap(BACK).tip(back).trans(Trans::Pop)).add(ui::gap());
            let mut l: Vec<ui::Item> = vec![]; for m in &self.menus { let k: Vec<ui::Item> = m.items.iter().map(for_menu).collect(); if k.is_empty() { continue; } if self.menus.len() == 1 { l = k; } else { l.push(ui::Item { title: tongue::t(&m.title), kids: k, ..Default::default() }); } }
            if !l.is_empty() { r = r.add(round("more", "dots-three.bold").menu(l)); }
            let mut b = ui::pile().fill_w().h(BAR); b.m.dark = dark; c = c.add(b.add_if(!many, || ui::row().fill().pad4(20.0, 4.0, 66.0, 0.0).key("name").trans(Trans::Fade).add(ui::text(&title, 32.0).weight(700).fits().col(Tone::Text))).add(ui::row().fill().pad2(64.0, 0.0).add(ui::gap()).add_if(pages && level == 0 || each || level == 1 && !name.is_empty(), || ui::text(if each || level == 1 { &name } else { &title }, 17.5).weight(650).lines(1).col(Tone::Text)).add(ui::gap())).add(r));
        }
        let t = if self.pages.len() > 1 || !self.deeper { if self.deeper { Trans::Next } else { Trans::Prev } } else { Trans::Fade }; let mut page = ui::pile().fill().key(("page", id)).enter(t).add(view); let plain = |g: &Fill| matches!(g, Fill::One(Col::T(Tone::Window, a)) if *a == 1.0); if plain(&ground) { page = page.bg(Tone::Window); } let mut all = ui::pile().fill().key("pages");
        if seen == 0 && pull && plain(&ground) { if let Some(b) = self.pages.len().checked_sub(2).map(|i| &self.pages[i]).filter(|b| b.view.as_ref().is_some_and(|v| v.m.bg.as_ref().is_none_or(plain))) {
            turns = true; page.m.keys.push(("turn:".into(), PEEK)); if held { page.m.enter = Some(Trans::Next); let mut v = b.view.clone().unwrap(); while lift(&mut v).is_some() {} afloat(&mut v, e[3], whole, 4); let mut b = ui::pile().fill().key(("page", b.id)).enter(Trans::Prev).bg(Tone::Window).add(v); b.m.keys.push(("below:".into(), 0)); all = all.add(b); } } }
        if !self.dress { TURNS.store(turns, std::sync::atomic::Ordering::Relaxed); } c = c.add(all.add(page));
        let mut v = ui::pile().fill().bg(ground); v.m.keys.push(("phone:".into(), self.tint)); let v = v.add(ui::pile().fill().pad4(if whole { 0.0 } else { e[0] }, if whole { 0.0 } else { e[1] }, if whole { 0.0 } else { e[2] }, foot).add(c)).kids(over_); vec![ToBoard::Show { win: ONE, view: if self.dress { self.dressed(v) } else { v }, gen: self.gen }]
    }
    /// The phone around the screen, and beside it what one does with a phone.
    fn dressed(&self, v: View) -> View {
        let (w, h) = self.screen(); let (ww, wh) = self.window(); let (px, py) = (AWAY[0], AWAY[1]); let ink = Tone::Text; let of = |mut v: View| { v.m.dark = ground(); v }; let clock = of(ui::row()).fill_w().h(54.0).pad4(36.0, 8.0, 28.0, 0.0).key("clock").add(ui::text("9:41", 16.5).weight(650).col(ink)).add(ui::gap()).add(ui::row().gap(6.0).hug().add(ui::symbol("cell-signal-full.fill", 17.0).col(ink)).add(ui::symbol("wifi-high.bold", 17.0).col(ink)).add(ui::symbol("battery-full.fill", 22.0).col(ink)));
        let hole = put(ui::pile().round(6.5).bg(gfx::hex(0x000000)), if self.lies { (15.0, h / 2.0 - 6.5) } else { (w / 2.0 - 6.5, 19.0) }, (13.0, 13.0), (w, h));
        let screen = put(ui::pile().round(46.0).clip().key("screen").dark(self.dark), (px + EDGE, py + EDGE), (w, h), (ww, wh)).add(v).add_if(!self.lies, || ui::column().fill().align(Side::Fill).add(clock).add(ui::gap())).add(hole.key("eye")).add(ui::column().fill().align(Side::Center).add(ui::gap()).add(of(ui::pile()).size(136.0, 5.0).round(2.5).bg(Tone::Text).press(0.95).tap(LEAVE)).add(ui::space(9.0)));
        let knob = |n: &str, a: u32, k: &str, tip: &str| ui::pile().size(40.0, 40.0).round(20.0).bg(gfx::hex(0x1c1c1f)).border(1.0, gfx::white(0.14)).press(0.92).tap(a).tip(tongue::t(tip)).key(k.to_string()).add(ui::symbol(n, 19.0).col(gfx::white(0.9)));
        let tools = put(ui::column().gap(9.0).align(Side::Center).key("tools"), (ww - 53.0, py + EDGE + 14.0), (40.0, h - 28.0), (ww, wh)).add(knob("x.bold", LEAVE, "leave", "Close")).add(knob("arrow-left.bold", BACK, "return", "Back")).add(knob(if self.dark { "sun.bold" } else { "moon.bold" }, LIGHT, "light", if self.dark { "Light" } else { "Dark" })).add(knob("device-rotate.bold", TURN, "turn", "Rotate")).add(ui::gap());
        ui::pile().size(ww, wh).add(put(ui::pile().round(57.0).bg(gfx::hex(0x050506)).border(1.5, gfx::hex(0x5b5b62)).titlebar().key("body"), (px, py), (w + 2.0 * EDGE, h + 2.0 * EDGE), (ww, wh))).add(screen).add(tools)
    }

    pub fn out(&mut self, m: ToBoard) -> Vec<ToBoard> {
        let top = self.pages.last().map(|p| p.id); match m {
            ToBoard::Open { win, spec } => {
                self.deeper = true; let at = self.next.take().filter(|n| n.0 == win).map(|n| n.1).unwrap_or_default(); self.pages.push(Page { id: win, title: spec.title.clone(), view: None, gen: 0, shut: false, at, seen: 0, low: vec![] }); self.sizes(); if std::mem::replace(&mut self.open, true) { return vec![]; } let (w, h) = self.window();
                vec![ToBoard::Open { win: ONE, spec: Spec { title: self.name.clone(), w, h, min_w: w, min_h: 480.0, fixed: true, bare: true, remember: true, key: "phone".into() } }]
            }
            ToBoard::Show { win, view, gen } => { let Some(p) = self.pages.iter_mut().find(|p| p.id == win) else { return vec![] };
                let (was, now) = (std::mem::replace(&mut p.seen, p.at.level), p.at.level); let mut old = p.view.replace(view); p.gen = gen; if now > was { if let Some(mut k) = old.as_mut().and_then(|v| own(v, 5)).and_then(|p| p.kids.pop()) { while lift(&mut k).is_some() {} p.low.push((was, k)); } } else if now < was { p.low.retain(|l| l.0 < now); } if top == Some(win) { self.draw() } else { vec![] } }
            ToBoard::Title { win, title } => { if let Some(p) = self.pages.iter_mut().find(|p| p.id == win) { p.title = title; } if top == Some(win) { self.draw() } else { vec![] } }
            ToBoard::Close { win } => { self.pages.retain(|p| p.id != win); if self.pages.is_empty() { self.open = false; return vec![ToBoard::Close { win: ONE }]; } if top != Some(win) { return vec![]; } self.deeper = false; self.sizes(); let id = self.pages.last().map_or(0, |p| p.id); self.tell.push(ToApp::Active { win: id, on: true }); self.draw() }
            ToBoard::Raise { win } => { if let Some(i) = self.pages.iter().position(|p| p.id == win) { let p = self.pages.remove(i); self.pages.push(p); } if top == Some(win) { vec![] } else { self.deeper = true; self.draw() } }
            ToBoard::Menus(l) => { let was = self.bar(); self.menus = l; if self.bar() != was { self.sizes(); } self.draw() }
            ToBoard::Focus { win, key } => if top == Some(win) { vec![ToBoard::Focus { win: ONE, key }] } else { vec![] }, ToBoard::Type { win, text } => if top == Some(win) { vec![ToBoard::Type { win: ONE, text }] } else { vec![] },
            // (a phone has no windows that grow, float or fill the screen: they always do)
            ToBoard::Resize { .. } | ToBoard::Full { .. } | ToBoard::Above { .. } | ToBoard::Little { .. } => vec![], m => vec![m],
        }
    }
    pub fn back(&mut self, m: ToApp) -> (Vec<ToApp>, Vec<ToBoard>) {
        let top = self.pages.last().map(|p| p.id); let away = |p: &mut Vec<Page>| p.last_mut().map(|p| {
            // (what lies over the page goes first, then its own pages, then the page)
            if let Some(act) = p.view.as_ref().and_then(sheet) { return ToApp::Event { win: p.id, ev: ui::Event { act, val: ui::Val::None }, gen: p.gen, mods: 0 }; } if p.at.level == 0 && !p.at.back { p.shut = true; } ToApp::Closing { win: p.id }
        }).into_iter().collect::<Vec<_>>();
        match m {
            ToApp::Event { ev, .. } if ev.act == BACK => if self.deep() > 1 { (away(&mut self.pages), vec![]) } else { (vec![], vec![]) },
            ToApp::Event { ev, .. } if ev.act == PEEK => { self.turn = if ev.val == ui::Val::Bool(true) { self.pages.last().map(|p| (p.id, p.seen)) } else { None }; let d = self.draw(); (vec![], d) }
            ToApp::Event { ev, .. } if ev.act == LEAVE => (vec![ToApp::Quit], vec![]),
            ToApp::Event { ev, .. } if ev.act == LIGHT => { self.dark = !self.dark; let l = self.look.clone().map(|l| if let ToApp::Look { accent, lang, h24, us, .. } = l { ToApp::Look { dark: self.dark, accent, lang, h24, us } } else { l }); let d = self.draw(); (l.into_iter().collect(), d) }
            ToApp::Event { ev, .. } if ev.act == TURN => { self.lies = !self.lies; let (w, h) = self.window(); let (sw, sh) = self.room(); let l = self.pages.iter().map(|p| ToApp::Size { win: p.id, w: sw, h: sh }).collect(); let mut o = vec![ToBoard::Resize { win: ONE, w, h }]; o.extend(self.draw()); (l, o) }
            ToApp::Event { ev, .. } if ev.act & MENU != 0 => (vec![ToApp::Command { act: ev.act & !MENU }], vec![]),
            ToApp::Event { ev, gen, mods, .. } => (self.had.iter().rev().find(|h| h.0 == gen).map(|h| ToApp::Event { win: h.1, ev, gen: h.2, mods }).into_iter().collect(), vec![]),
            // (who has a small screen gets a phone that is less tall)
            ToApp::Size { h, .. } if self.dress => { if self.lies || h >= self.window().1 - 1.0 || h < 400.0 { return (vec![], vec![]); } self.most = h; let (w, h) = self.room(); (self.pages.iter().map(|p| ToApp::Size { win: p.id, w, h }).collect(), self.draw()) }
            ToApp::Size { w, h, .. } => { let e = self.edges(); if (w, h) == self.size && e == self.kept && self.pages.iter().all(|p| p.view.is_some()) { return (vec![], vec![]); } self.size = (w, h); self.kept = e; let (w, h) = self.room(); let l = self.pages.iter().map(|p| ToApp::Size { win: p.id, w, h }).collect(); let d = self.draw(); (l, d) }
            ToApp::Active { on, .. } => (top.map(|win| ToApp::Active { win, on }).into_iter().collect(), vec![]),
            // (back on a phone closes the page in front; closing the window of a computer ends the app)
            ToApp::Closing { .. } => if self.dress { (vec![ToApp::Quit], vec![]) } else { (away(&mut self.pages), vec![]) },
            ToApp::Look { dark, accent, lang, h24, us } => { self.dark = dark; let l = ToApp::Look { dark, accent, lang, h24, us }; self.look = Some(l.clone()); (vec![l], vec![]) }
            m => (vec![m], vec![]),
        }
    }
}
/// The parts of an app (`tabBar`) float over the page as a bubble of glass, and the page goes on under them, down to the edge of the screen: what
/// can be scrolled ends above them, what stands still makes room. `low`: so much of the screen lies under the line below (or the keyboard, which
/// covers the bubble too). `whole`: whether the page reaches down there by itself; if not, what else lies on it keeps away from there.
fn afloat(v: &mut View, low: f32, whole: bool, deep: u8) -> bool {
    let is = |v: &View| v.m.keys.iter().any(|k| k.0 == "tabs:");
    if let Some(i) = v.kids.iter().position(is) {
        let mut bar = v.kids.remove(i); let room = bar.m.keys.iter().find(|k| k.0 == "tabs:").map_or(0, |k| k.1) as f32; bar.m.keys.retain(|k| k.0 != "tabs:"); let typing = low > 120.0; let by = low + room + if typing { 0.0 } else { 14.0 + ui::kit::TABS };
        let over = ui::column().fill().align(Side::Center).pad4(0.0, 0.0, 0.0, low + 4.0).key("afloat").add(ui::gap()).add(bar);
        if matches!(v.kind, ui::Kind::Pile) { for k in v.kids[..i].iter_mut().filter(|k| fills(k)) { under(k, by); } if !typing { v.kids.insert(i, over); } }
        else { under(v, by); let page = std::mem::replace(v, ui::pile().fill().key("tabbed")); v.kids.push(page.fill()); if !typing { v.kids.push(over); } }
        return true;
    }
    if deep == 0 { return false; } let Some(i) = v.kids.iter_mut().position(|k| afloat(k, low, whole, deep - 1)) else { return false };
    if !whole && matches!(v.kind, ui::Kind::Pile) { let sheet = View::new(ui::Kind::Gap).key("sheet").m.key; for (n, k) in v.kids.iter_mut().enumerate() { if n != i { if k.m.key == sheet { if let Some(k) = k.kids.last_mut() { k.m.pad[3] += low; } } else if fills(k) { k.m.pad[3] += low; } } } } true
}
fn fills(v: &View) -> bool { matches!(v.m.h, Some(ui::Len::Fill(_))) || matches!(v.kind, ui::Kind::Scroll { across: false, .. }) }
/// So much of the lower edge of this lies under something.
fn under(v: &mut View, by: f32) {
    let goes = |v: &View| fills(v) && matches!(v.kind, ui::Kind::Scroll { across: false, .. } | ui::Kind::Pile | ui::Kind::Column { .. }); match v.kind {
        ui::Kind::Scroll { across: false, .. } => if let Some(k) = v.kids.first_mut() { k.m.pad[3] += by; },
        ui::Kind::Pile if v.kids.iter().any(goes) => for k in v.kids.iter_mut().filter(|k| fills(k)) { under(k, by); },
        ui::Kind::Column { .. } if v.kids.last().is_some_and(goes) => under(v.kids.last_mut().unwrap(), by), _ => v.m.pad[3] += by }
}
/// Where an app has its own pages, one of them (`split`).
fn own(v: &mut View, deep: u8) -> Option<&mut View> { if v.m.key == View::new(ui::Kind::Gap).key("split").m.key { return Some(v); } if deep == 0 { return None; } v.kids.iter_mut().find_map(|k| own(k, deep - 1)) }
/// A page that came from below lies over the whole screen as well (`falls`).
fn down(v: &mut View, deep: u8) -> Option<View> { if deep == 0 || !matches!(v.kind, ui::Kind::Pile) { return None; } if let Some(i) = v.kids.iter().position(falls) { return Some(v.kids.remove(i)); } v.kids.iter_mut().find_map(|k| down(k, deep - 1)) }
pub fn fallen(v: &View, deep: u8) -> bool { deep > 0 && matches!(v.kind, ui::Kind::Pile) && v.kids.iter().any(|k| falls(k) || fallen(k, deep - 1)) }
pub fn falls(v: &View) -> bool { v.m.keys.iter().any(|k| k.0 == "falls:" || k.0 == "over:") }
/// What closes the sheet that lies on a page.
/// A sheet lies over the whole screen, not only over its page: it is taken out of there.
fn lift(v: &mut View) -> Option<View> { if !matches!(v.kind, ui::Kind::Pile) { return None; } let k = View::new(ui::Kind::Gap).key("sheet").m.key; if let Some(i) = v.kids.iter().position(|c| c.m.key == k) { return Some(v.kids.remove(i)); } v.kids.iter_mut().find_map(lift) }
fn covered(v: &View) -> bool { v.m.key == View::new(ui::Kind::Gap).key("sheet").m.key || matches!(v.kind, ui::Kind::Pile) && v.kids.iter().any(covered) }
fn sheet(v: &View) -> Option<u32> { let k = View::new(ui::Kind::Gap).key("sheet").m.key; if v.m.key == k { if let Some(e) = v.m.keys.iter().find(|k| k.0 == "escape") { return Some(e.1); } } if !matches!(v.kind, ui::Kind::Pile) { return None; } v.kids.iter().rev().find_map(sheet) }
/// At this place of a pile that is so large, with its own size.
fn put(v: View, (x, y): (f32, f32), (w, h): (f32, f32), (pw, ph): (f32, f32)) -> View { let k = |x: f32, room: f32| if room.abs() < 0.5 { 0.0 } else { x / room }; v.size(w, h).at(k(x, pw - w), k(y, ph - h)) }
fn for_menu(i: &ui::Item) -> ui::Item { let mut i = i.clone(); if i.act != 0 { i.act |= MENU; } i.title = tongue::t(&i.title); i.kids = i.kids.iter().map(for_menu).collect(); i }

#[cfg(test)]
mod tests {
    /// What a finger may do (`TURNS`) is one thing for the whole program: these tests take turns with it.
    fn one_by_one() -> std::sync::MutexGuard<'static, ()> { static L: std::sync::Mutex<()> = std::sync::Mutex::new(()); L.lock().unwrap_or_else(|e| e.into_inner()) } use super::*; use ui::{Event, Val};
    fn spec(t: &str) -> Spec { Spec { title: t.into(), w: 700.0, h: 400.0, ..Default::default() } }
    fn ev(act: u32, gen: u32) -> ToApp { ToApp::Event { win: ONE, ev: Event { act, val: Val::None }, gen, mods: 0 } }
    #[test] fn windows_are_pages() { let _one = one_by_one();
        let mut p = Phone::new(true, "Try"); let o = p.out(ToBoard::Open { win: 101, spec: spec("A") }); assert!(matches!(&o[0], ToBoard::Open { win: ONE, spec } if spec.bare && spec.fixed && spec.title == "Try")); assert!(matches!(p.tell[0], ToApp::Size { win: 101, w: 384.0, h: 750.0 }));
        let o = p.out(ToBoard::Show { win: 101, view: ui::text("a", 12.0), gen: 7 }); let ToBoard::Show { win: ONE, gen: g1, .. } = o[0] else { panic!() }; assert_eq!(p.back(ev(3, g1)).0, vec![ToApp::Event { win: 101, ev: Event { act: 3, val: Val::None }, gen: 7, mods: 0 }]);
        // a second one lies over it, with a way back; the first one hears nothing meanwhile, and is there again
        p.tell.clear(); assert!(p.out(ToBoard::Open { win: 102, spec: spec("B") }).is_empty()); assert!(p.tell.iter().all(|s| matches!(s, ToApp::Size { h: 698.0, .. }))); let o = p.out(ToBoard::Show { win: 102, view: ui::text("b", 12.0), gen: 1 }); let ToBoard::Show { gen: g2, .. } = o[0] else { panic!() }; assert!(p.out(ToBoard::Show { win: 101, view: ui::text("a2", 12.0), gen: 8 }).is_empty());
        assert_eq!(p.back(ev(BACK, g2)).0, vec![ToApp::Closing { win: 102 }]); assert_eq!(p.out(ToBoard::Close { win: 102 }).len(), 1); assert!(p.back(ev(BACK, g2)).0.is_empty()); assert!(matches!(p.out(ToBoard::Close { win: 101 })[0], ToBoard::Close { win: ONE }));
    }
    #[test] fn the_page_before_lies_below_while_a_finger_pulls() { let _one = one_by_one();
        let has = |v: &View, k: &str| { fn f<'a>(v: &'a View, k: &str) -> Option<&'a View> { if v.m.keys.iter().any(|m| m.0 == k) { return Some(v); } v.kids.iter().find_map(|v| f(v, k)) } f(v, k).map(|v| v.m.key) }; let key = |k: (&str, u32)| ui::gap().key(k).m.key; let one = |o: Vec<ToBoard>| { let ToBoard::Show { view, .. } = o.into_iter().next().unwrap() else { panic!() }; view }; let peek = |b| ToApp::Event { win: ONE, ev: Event { act: PEEK, val: Val::Bool(b) }, gen: 1, mods: 0 };
        let level = |n: u32| ui::pile().fill().add(ui::pile().fill().key("split").add(ui::pile().fill().key(("level", n)).enter(Trans::Prev).add(ui::text(n.to_string(), 12.0)))); let mut p = Phone::new(false, "Try"); p.out(ToBoard::Open { win: 5, spec: spec("A") }); let v = one(p.out(ToBoard::Show { win: 5, view: level(0), gen: 1 })); assert_eq!(has(&v, "turn:"), None);
        p.pages[0].at = Stand { level: 1, levels: 2, ..Default::default() }; let v = one(p.out(ToBoard::Show { win: 5, view: level(1), gen: 2 })); assert_eq!((has(&v, "turn:"), has(&v, "below:")), (Some(key(("level", 1))), None)); assert!(turns()); let v = one(p.back(peek(true)).1); assert_eq!(has(&v, "below:"), Some(key(("level", 0)))); let v = one(p.back(peek(false)).1); assert_eq!(has(&v, "below:"), None); p.back(peek(true));
        p.pages[0].at.level = 0; let v = one(p.out(ToBoard::Show { win: 5, view: level(0), gen: 3 })); assert_eq!((has(&v, "turn:"), has(&v, "below:")), (None, None)); assert!(p.pages[0].low.is_empty());
        // a window over another one
        p.out(ToBoard::Open { win: 6, spec: spec("B") }); let v = one(p.out(ToBoard::Show { win: 6, view: ui::text("b", 12.0), gen: 1 })); assert_eq!(has(&v, "turn:"), Some(key(("page", 6)))); let v = one(p.back(peek(true)).1); assert_eq!(has(&v, "below:"), Some(key(("page", 5)))); let v = one(p.out(ToBoard::Close { win: 6 })); assert_eq!((has(&v, "turn:"), has(&v, "below:")), (None, None));
        // with a sheet over it, or where the app has a way back of its own, it is not pulled
        p.pages[0].at = Stand { level: 1, levels: 2, ..Default::default() }; let mut l = level(1); l = l.add(ui::kit::sheet(ui::text("s", 12.0), 5)); let v = one(p.out(ToBoard::Show { win: 5, view: l, gen: 4 })); assert_eq!(has(&v, "turn:"), None);
    }
    #[test] fn what_is_seen_goes_on_under_the_glass() { let _one = one_by_one();
        let bar = || ui::kit::tab_bar(&[("house".into(), "Home".into(), true, 1), ("gear".into(), "More".into(), false, 2)], 0.0); let by = 28.0 + 14.0 + 60.0; let list = || ui::scroll(ui::column().add(ui::text("a", 12.0)));
        // a list ends above it, but is seen under it; the bar itself is taken out of the column
        let mut v = ui::pile().fill().add(ui::column().fill().add(ui::pile().fill().add(list())).add(bar())).add(ui::kit::sheet(ui::text("s", 12.0), 5)); let was = v.kids[1].kids.last().unwrap().m.pad[3]; assert!(afloat(&mut v, 28.0, false, 4)); let p = &v.kids[0]; assert_eq!(p.kids.len(), 2); assert_eq!(p.kids[0].kids.len(), 1); assert_eq!(p.kids[0].kids[0].kids[0].kids[0].m.pad[3], by); assert_eq!(p.kids[0].m.pad[3], 0.0); assert_eq!(p.kids[1].m.pad[3], 32.0); assert_eq!(v.kids[1].kids.last().unwrap().m.pad[3], was + 28.0);
        // what stands still makes room, and the keyboard covers the bar
        let mut v = ui::column().fill().add(ui::column().fill().add(ui::gap()).add(ui::text("a", 12.0))).add(bar()); assert!(afloat(&mut v, 28.0, false, 4)); assert_eq!(v.kids[0].kids[0].m.pad[3], by);
        let mut v = ui::pile().fill().add(ui::pile().fill().add(ui::text("a", 12.0))).add(bar()); assert!(afloat(&mut v, 300.0, true, 4)); assert_eq!((v.kids.len(), v.kids[0].m.pad[3]), (1, 300.0)); assert!(!afloat(&mut ui::pile().fill().add(list()), 28.0, false, 4));
    }
    #[test] fn a_real_phone_fills_its_screen_and_back_closes() { let _one = one_by_one();
        let mut p = Phone::new(false, "Try"); edges([0.0, 40.0, 0.0, 20.0]); p.out(ToBoard::Open { win: 5, spec: spec("A") }); p.out(ToBoard::Show { win: 5, view: ui::text("a", 12.0), gen: 1 }); let (l, d) = p.back(ToApp::Size { win: ONE, w: 400.0, h: 900.0 }); assert_eq!(l, vec![ToApp::Size { win: 5, w: 400.0, h: 840.0 }]); assert_eq!(d.len(), 1);
        // the clock and the line below may be heard of a moment later than the size
        edges([0.0, 50.0, 0.0, 20.0]); let (l, d) = p.back(ToApp::Size { win: ONE, w: 400.0, h: 900.0 }); assert_eq!(l, vec![ToApp::Size { win: 5, w: 400.0, h: 830.0 }]); assert_eq!(d.len(), 1); assert!(p.back(ToApp::Size { win: ONE, w: 400.0, h: 900.0 }).0.is_empty()); edges([0.0, 40.0, 0.0, 20.0]);
        assert_eq!(p.back(ToApp::Closing { win: ONE }).0, vec![ToApp::Closing { win: 5 }]);
        let m = p.out(ToBoard::Menus(vec![Menu { title: "File".into(), items: vec![ui::Item { title: "Go".into(), act: 4, ..Default::default() }] }])); assert_eq!(m.len(), 1); assert_eq!(p.back(ev(4 | MENU, 9)).0, vec![ToApp::Command { act: 4 }]);
    }
}
