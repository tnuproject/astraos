//! The phone as a whole: what a finger and the buttons do, and what is drawn above what.
use crate::acts::Msg;
use crate::charge::Charge;
use crate::fly::{self, Fly};
use crate::home::{ink, Home, Spot, Thing, DOCK};
use crate::host::{App, Host, Sys};
use crate::notes::Notes;
use crate::panel::{self, Pan};
use crate::pic::*;
use crate::setup::Setup;
use gfx::{black, hex, rect, white, Align, Image, Paint, Rec, Rect};
use std::collections::HashMap;
use std::sync::Arc;
use sysanim::{Anim, Gel, Motion, Speed, Spring};
use tongue::t;
use ui::{feel, Theme};

#[derive(Clone, Copy, PartialEq, Debug)] pub enum Touch { Down, Move, Up, Cancel }
#[derive(Clone, Copy, PartialEq, Debug)] pub enum Button { Power, Up, Down }
/// What can lie over the home screen.
#[derive(Clone, Copy, PartialEq, Debug)] pub enum Over { Search, Notes, Control, Drawer, Folder, Pack, Drop, Reply }
/// The control centre takes its time: its tiles come one after the other, and a fast finger does not fling them there.
const CALM: Spring = Spring::new(0.64, 0.88);
/// Under the finger its tiles follow closely; once it lets go they swing out past their places and back.
const HELD: Spring = Spring::new(0.30, 1.0); const LOOSE: Spring = Spring::new(0.58, 0.50);
const OVERS: [Over; 8] = [Over::Reply, Over::Drawer, Over::Folder, Over::Search, Over::Pack, Over::Drop, Over::Notes, Over::Control];
#[derive(Clone, Copy, PartialEq, Debug)]
enum Grab { None, /// not known yet what it is meant for
    Wait, Page(f32), Glide, /// the page of the settings or of the Market goes back with the finger, and how far it was in already
    Turn(f32), Over(Over, f32), Inside(Over), /// in our own window
    Own, Pad, Note(usize), Bar, Back(bool), Lift, /// the notices, up and down
    List, /// the one that has just come
    Pop, /// taken away while arranging, and the shelf of widgets
    Minus(crate::home::At), Shelf, Power(usize), /// how loud it is, and the picture that was just taken
    Loud, Shot, /// the menu of an icon that is held
    Quick, /// on the card of a tile
    Deck, Cards(f32), Throw(usize), /// the line at the lower edge, sideways: to the app beside this one
    Slide, Unlock, Miria, /// back to the lock, from an app over it
    Part }

/// Green: something sees through the camera; orange: something hears through the microphone. They are to be seen wherever one is, also over
/// an app that fills the whole screen: Android's own sign stays away for them (Watch.kt).
/// The battery with its number: the digits are cut out of it, so that the wallpaper is seen through them; what is used up is paler, and its tip stands apart.
fn full_cell(c: &mut Rec, s: &Sys, right: f32, y: f32, ink: gfx::Color) -> Rect {
    let k = s.battery.clamp(0.0, 1.0); let n = format!("{:.0}", k * 100.0); let w = if s.charging { 33.0 } else { 27.0 }; let b = rect(right - 2.7 - w, y + 1.5, w, 14.0); let on = if s.charging { hex(0x32d74b) } else if k <= 0.2 { hex(0xff453a) } else if s.saver { hex(0xffd60a) } else { ink }; let low = ink.fade(0.45);
    let x = b.x + if k > 0.995 { b.w } else { (b.w * k).clamp(3.0, b.w - 1.5) }; for (p, q) in [(rect(b.x - 1.0, b.y - 1.0, x - b.x + 1.0, b.h + 2.0), on), (rect(x, b.y - 1.0, b.right() + 1.0 - x, b.h + 2.0), low)] { c.with(|c| { c.clip(p); c.hollow(&n, if s.charging { "lightning.fill" } else { "" }, 12.6, b, 4.5, q); }); }
    let (nx, m, h, w) = (b.right() + 1.0, b.cy(), 2.4, 1.7); let mut t = gfx::Path::new(); t.go(nx, m - h).cubic(nx + w * 0.75, m - h * 0.85, nx + w, m - h * 0.45, nx + w, m).cubic(nx + w, m + h * 0.45, nx + w * 0.75, m + h * 0.85, nx, m + h).close(); c.path(&t, &gfx::Xf::ONE, low); b
}
/// The bar counts down to a recording; else what it says there is the time.
fn counts(s: &Sys) -> bool { s.cast.len() == 1 && s.cast.as_bytes()[0].is_ascii_digit() }
fn small(s: &Sys) -> std::sync::Arc<gfx::Text> { gfx::text(&if counts(s) { format!("  {}  ", s.cast) } else { format!("{}:{:02}", s.time[0], s.time[1]) }, &gfx::Style { digits: true, ..gfx::Style::new(16.0, 600) }, &gfx::Lay::default()) }
fn lamps(c: &mut Rec, s: &Sys, mut x: f32, y: f32) { for (on, col) in [(s.cam, 0x30d158), (s.mic, 0xff9f0a)] { if on { c.fill(rect(x, y, 7.0, 7.0), 3.5, hex(col)); x += 12.0; } } }
/// An app on its way: from its icon to the whole screen and back.
pub struct Win { pub app: App, pub r: Fly, pub t: Anim, pub shut: bool, /// its icon is on no page that is seen; it has come home, and the others felt it
    pub lost: bool, there: bool, /// how long it has lain there, the page its icon is on, and where that was seen last: when the page goes aside it goes along
    lain: f32, page: usize, seat: Option<Rect>, /// it came out of this widget, which was as wide as that
    pub seed: Option<(String, f32)> }
impl Win { fn rect(&self) -> Rect { self.r.rect() } fn new(app: App, r: Rect, t: f32) -> Win { Win { app, r: Fly::at(r), t: Anim::at(t).with(OPEN).eps(0.001), shut: false, lost: false, there: false, lain: 0.0, page: 1, seat: None, seed: None } } }
/// A card that was thrown out of the switcher, and when it may go.
struct Gone { app: App, r: Fly, wait: f32 }
const OPEN: Spring = Spring::new(0.42, 0.9);
const EDGE: f32 = 40.0; /// how high the pad of the code is
const PAD: f32 = 460.0;
const BAR: f32 = 26.0; /// how far above the edge the line lies
const LINE: f32 = 10.5; /// the corners of a widget
const WIDGET: f32 = 28.0;
/// Above this white can no longer be read on a picture (of 1: how much light it gives).
const PALE: f32 = 0.5;
/// How high the two strips are that stay over an app.
pub const STRIP: [f32; 2] = [EDGE, BAR];

/// What was asked for on the lock, and waits for the code.
#[derive(Clone, PartialEq, Debug, Default)] enum After { #[default] Nothing, Change, Open(String) }
/// The ring in which the phone opens: from where, for how long already, how far it has to go, and what lay over the lock when it began.
#[derive(Clone, Copy)]
struct Ring { at: [f32; 2], t: f32, far: f32, dark: f32, pad: f32 }
impl Ring {
    const LONG: f32 = 1.02; const EASE: f32 = 1.6;
    fn whole(&self) -> f32 { self.far + 260.0 }
    /// It starts fast and gets slower, as water does.
    fn when(&self, l: f32) -> f32 { Ring::LONG * (1.0 - (1.0 - (l / self.whole()).clamp(0.0, 1.0)).powf(1.0 / Ring::EASE)) }
    fn wave(&self) -> gfx::Wave { let x = (self.t / Ring::LONG).clamp(0.0, 1.0); let up = ramp(x, 0.0, 0.10); gfx::Wave { x: self.at[0], y: self.at[1], r: 6.0 + self.whole() * (1.0 - (1.0 - x).powf(Ring::EASE)), w: 24.0 + 88.0 * x.sqrt(), push: 54.0 * up * (1.0 - x * x), light: up * (1.0 - x.powf(1.7)) } }
}

pub struct Phone {
    pub w: f32, pub h: f32, pub scale: f32, pub host: Box<dyn Host>, pub theme: Theme, pub home: Home, wall: Option<Arc<Image>>, /// the one before it, while the new one comes
    past: Option<Arc<Image>>, swap: Anim, /// how high the clock of the lock is now; how the lock looks is being changed; what is to come as soon as the code was right
    high: Anim, dress: Option<crate::face::Dress>, /// the tile of the control centre that is open
    pub deck: Option<Box<crate::deck::Deck>>, dressed: bool, after: After, late_open: Option<String>, /// for how long the lock has been held (a phone that stutters has not been held); the picture without its colours, if the lock wants it so
    waits: f32, /// when a finger last lay where the sensor is
    laid: f32, grey: Option<Arc<Image>>, /// its upper part is bright
    pub pale: bool, /// pictures of apps, for the switcher
    pub faces: HashMap<String, Arc<Image>>, over: [Anim; 8], /// how far the tiles of the control centre are: they follow the finger, a little later
    tiles: Anim, /// see `ahead`
    cold: u8, pans: [Pan; 8], /// what is answered: the notice, which of its buttons, and the words
    reply: Option<(crate::host::Note, usize, String)>, words: String, /// the settings are an app of ours, in a window like all others; `deep`: those of Android are in it now
    set_ui: std::cell::RefCell<Pan>, /// the page that goes away for another one
    before: std::cell::RefCell<Option<Pan>>, /// the pages one came through, as they were left: which, what the phone had said for it
    trail: std::cell::RefCell<Vec<(String, crate::deep::Deep, Pan)>>, page: String, turn: Anim, /// what is being written on a page of the settings, and what was asked about twice
    wrote: HashMap<String, String>, twice: String, deep: bool, fold: Option<(String, Vec<String>, Rect)>,
    pub front: Option<Win>, leaving: Vec<Win>, /// an app that is there before it is in the list: it was installed a moment ago
    late: Option<String>, /// it came to the front while it was still on its way out, and since when: looked at again when that is over
    again: Option<(String, f32)>, recent: Vec<String>, cards: Anim, card: Anim, thrown: (usize, Anim), /// the other cards look in while the finger still pulls; where one was taken away the rest closes up; those that fly away
    /// opened by a finger or a face just now; the page and the card that were in front when it was last felt
    ring: Option<Ring>, passed: [i32; 2], peek: Anim, gap: (usize, bool, Anim), flown: Vec<Gone>, /// the picture of the app is there and it has left the ground; which pictures are new; when the order of the cards is made new; it is pulled aside
    lifted: bool, faced: Vec<String>, order_at: f32, aside: bool, /// where the card in front has lain; how much of what is behind an app at the finger is blurred
    seat: Rect, /// the line at the lower edge: its middle and how long it is
    line: Motion<3>, haze: Anim, /// how loud it is as it is drawn, and how the bar is pulled beyond its ends
    level: Anim, stretch: Anim, /// this one is at the finger, open or not
    pulled: Option<Over>, /// how far the picture of the app has made room for the app itself
    gone: Anim,
    pub locked: bool, lock: Anim, pad: Anim, pad_ui: Pan, typed: String, wrong: Anim, known: bool, /// an app that may be seen over the lock (a call, an alarm, the camera), and what was in front before it
    visit: Option<Option<Win>>, /// it was pushed away: Android has the empty home screen in front, and what was open is to come back
    anew: bool, /// the number that is typed for help, without the code
    sos: Option<String>, /// what helpers should know is open
    aided: bool, unhelped: bool, awake: Anim, /// while it rests the time stays to be seen
    pub ambient: bool, notes: Notes, pub pop: crate::notes::Pop, /// the system cannot blur (it saves power)
    pub flat: bool, /// an app lies on its side, and the strips with it: so wide they are then. An app fills the whole screen: they show nothing
    pub turned: Option<f32>, pub bared: bool, arrive: Anim,
    power: Anim, bars: [Anim; 2], miria: Anim, miria_ui: Pan, asked: String, pub mind: crate::miria::Miria,
    hud: Anim, hud_left: f32, /// how loud what is, if it is not music: a number of Android (0 a call, 2 the bell, 4 the alarm), and the share of it
    loud_of: Option<(u32, f32)>, pub shot: crate::shot::Shot, /// it is being switched off, or started again
    bye: Option<(bool, Anim, f32)>,
    grab: Grab, from: [f32; 2], at: [f32; 2], begun: f32, speed: Speed, back: Anim, back_at: (bool, f32), lift: Motion<2>, edge: f32, held: [Option<f32>; 3], pub now: f32, stale: bool, /// while a finger is on them: the torch and the camera on the lock, the two bars for power, and the way out of there
    lamps: [Anim; 5], press: Option<crate::home::At>, quick: Option<crate::quick::Quick>, room: Gel, /// the widgets that can be laid down
    shelf: Anim, shelf_at: sysanim::Scroller, charge: Charge, live: crate::live::Live, /// the first meeting, until it is over
    pub setup: Option<Box<Setup>>, /// where the account is kept; signing out was pressed once; PetalDrop is looked at; what the sheet of PetalDrop is about
    pub at_home: Option<crate::me::Place>, /// the SIM card has asked for its number since the start, and got it or was sent away
    carded: bool, sure: bool, looks: bool, drop: String, /// the Market is an app of ours too
    pub shop: crate::shop::Shop }
/// Of which colour the light on the pages of the settings is, and of the Market.
fn lit(shop: bool) -> gfx::Color { hex(if shop { 0xff5a1f } else { 0x7a6cff }) }
impl Phone {
    pub fn new(w: f32, h: f32, scale: f32, host: Box<dyn Host>) -> Phone {
        let _l = gfx::Letters::round(true); let theme = Theme { dark: true, ..Default::default() }; let mut home = Home::new(w, h, host.apps()); home.settle(); let zero = |s: Spring| Anim::at(0.0).with(s).eps(0.001); let slow = Spring::new(0.44, 0.9); let mut notes = Notes::default(); let old = host.notes(); let mut pop = crate::notes::Pop::default(); pop.see(&old, false, w); notes.set(old, &home.apps);
        ui::feel::here(); Phone { high: Anim::at(host.sys().look.tall).with(Spring::new(0.46, 0.84)).eps(0.001), dress: None, deck: None, dressed: false, after: After::Nothing, late_open: None, waits: 0.0, laid: -9.0, grey: None, ring: None, passed: [1, 0], w, h, scale, flat: false, turned: None, bared: false, theme, home, wall: None, past: None, swap: Anim::at(1.0).with(Spring::new(0.7, 1.0)).eps(0.003), pale: false, faces: HashMap::new(), tiles: zero(HELD), over: std::array::from_fn(|i| zero(if i == Over::Control as usize { CALM } else { slow })), cold: 0xff, pans: std::array::from_fn(|_| Pan::new(theme)), words: String::new(), page: "settings".into(), wrote: HashMap::new(), twice: String::new(), before: Default::default(), trail: Default::default(), set_ui: std::cell::RefCell::new(Pan::new(theme)), turn: Anim::at(0.0).with(Spring::new(0.42, 0.92)).eps(0.001), deep: false, fold: None, front: None, leaving: vec![], late: None, again: None, recent: vec![], cards: zero(slow), card: zero(Spring::new(0.4, 0.9)), thrown: (usize::MAX, Anim::at(0.0)), peek: zero(Spring::new(0.38, 0.84)), gap: (usize::MAX, true, Anim::at(0.0).with(Spring::new(0.42, 0.82)).eps(0.001)), flown: vec![], lifted: false, faced: vec![], order_at: f32::MAX, aside: false, seat: Rect::default(), line: Motion::new([w / 2.0, h - LINE, 136.0]).eps(0.05), haze: zero(Spring::new(0.34, 1.0)), level: Anim::at(0.0).with(Spring::new(0.24, 0.86)).eps(0.001), stretch: Anim::at(0.0).with(Spring::new(0.4, 0.5)).eps(0.02), pulled: None, gone: zero(Spring::new(0.2, 1.0)), locked: true, lock: Anim::at(1.0).with(Spring::new(0.5, 0.92)).eps(0.001), pad: zero(slow), pad_ui: Pan::new(theme), reply: None, visit: None, anew: false, sos: None, aided: false, unhelped: false, typed: String::new(), wrong: Anim::at(0.0).with(Spring::new(0.22, 0.22)).eps(0.05), known: false, ambient: false, awake: Anim::at(1.0).with(Spring::new(0.3, 1.0)), notes, pop, arrive: Anim::at(1.0).with(Spring::new(0.6, 0.8)).eps(0.0008),
            power: zero(slow), bars: std::array::from_fn(|_| Anim::at(0.0).with(Spring::new(0.4, 0.7))), lamps: std::array::from_fn(|_| Anim::at(0.0)), miria: zero(Spring::new(0.5, 0.76)), miria_ui: Pan::new(theme), asked: String::new(), mind: Default::default(), hud: zero(Spring::new(0.36, 0.8)), hud_left: 0.0, loud_of: None, shot: Default::default(), bye: None, grab: Grab::None, from: [0.0; 2], at: [0.0; 2], begun: 0.0, speed: Speed::default(), back: Anim::at(0.0).with(Spring::new(0.36, 0.6)), back_at: (true, 0.0), lift: Motion::new([0.0; 2]).with(Spring::new(0.18, 0.86)), edge: 0.0, held: [None; 3], now: 0.0, stale: true, press: None, quick: None, room: Gel::default(), shelf: zero(slow), shelf_at: Default::default(), charge: Charge::default(), live: Default::default(), setup: None, carded: false, at_home: None, sure: false, looks: false, drop: String::new(), shop: crate::shop::Shop::new(theme), host }
    }
    fn an(&mut self, o: Over) -> &mut Anim { &mut self.over[o as usize] }
    fn open(&self, o: Over) -> f32 { self.over[o as usize].val() }
    /// Which of them is on top and takes the finger.
    fn top(&self) -> Option<Over> { OVERS.iter().rev().copied().find(|o| self.over[*o as usize].goal() > 0.5) }
    pub fn show(&mut self, o: Over, on: bool) { if on && self.open(o) < 0.05 { match o { Over::Search | Over::Drawer => { self.words.clear(); self.pans[o as usize].ui.root = None; } Over::Control => self.pans[o as usize].ui.root = None, _ => {} } } self.an(o).set(on as u8 as f32); if !on && matches!(o, Over::Search | Over::Drawer | Over::Reply) { self.pans[o as usize].ui.focus = 0; } self.stale = true; }
    /// The phone is new: before anything else the two of them get to know each other.
    pub fn begin(&mut self, lang: &str, at: Option<crate::me::Place>) { let _l = gfx::Letters::round(true); let mut s = Setup::new(self.theme, lang); s.door.at = at.clone(); self.at_home = at; self.setup = Some(Box::new(s)); self.locked = false; self.lock.snap(0.0); self.stale = true; }
    /// Signing in, later than at the first start: the same pages, and nothing else.
    pub fn sign_in(&mut self) { let _l = gfx::Letters::round(true); if self.locked || self.setup.is_some() { return; } for o in OVERS { self.show(o, false); } let mut s = Setup::again(self.theme, &tongue::which()); s.door.at = self.at_home.clone(); self.setup = Some(Box::new(s)); self.stale = true; }
    /// Somebody nearby sends something: the sheet comes up by itself, once for each.
    fn dropped(&mut self) {
        if self.locked || self.setup.is_some() { return; } let l = &self.host.sys().beside.drops;
        if let Some(d) = l.iter().find(|d| !d.mine && d.go == "asked" && d.x != self.drop) { self.drop = d.x.clone(); self.pans[Over::Drop as usize].ui.root = None; self.show(Over::Drop, true); feel("heavy"); }
        else if self.on(Over::Drop) && l.iter().find(|d| d.x == self.drop).is_none_or(|d| d.go == "no") { self.show(Over::Drop, false); }
    }
    /// The sheet was put away: what was not answered is refused, the rest goes on without it.
    fn refuse(&mut self) { let l = &self.host.sys().beside.drops; if l.iter().any(|d| d.x == self.drop && d.go == "asked") { let x = format!("no {}", self.drop); self.host.go("beside", &x); } }
    fn new_here(&self) -> bool { !self.locked && self.setup.as_ref().is_some_and(|s| !s.done) }
    /// An app is to be put on the phone: `Sys::pack` says which one.
    /// The sheet was put away without an answer.
    fn unasked(&mut self) { if self.host.sys().offer.title.is_empty() { self.host.go("pack", "no"); } else { self.host.go("offer", ""); } }
    pub fn pack(&mut self) { if !self.locked && self.setup.is_none() { self.pans[Over::Pack as usize].ui.root = None; self.show(Over::Pack, true); } }
    /// A page of the system: "settings", "update", "drivers".
    pub fn page(&mut self, n: &str) { if n.ends_with("clockface") { return self.change(); } if self.locked { return; } self.sure = false; if n == "astraid" && self.host.sys().who.is_empty() { return self.sign_in(); } if !self.mine() || self.in_shop() { self.launch("settings"); } else { use crate::deep::depth; let back = depth(n) < depth(&self.page); if n == self.page { return; }
        // (a page one goes back to is still as it was left: where it had been scrolled to, and what the phone had said)
        let t = self.trail.get_mut(); let i = if back { t.iter().rposition(|x| x.0 == n) } else { None }; let (kept, deep) = match i { Some(i) => { t.truncate(i + 1); t.pop().map_or((None, None), |x| (Some(x.2), Some(x.1))) } None => { if back { t.clear(); } (None, None) } }; let new = kept.is_none();
        let p = std::mem::replace(self.set_ui.get_mut(), kept.unwrap_or_else(|| Pan::new(self.theme))); if back { *self.before.get_mut() = Some(p); } else { let d = self.host.sys().deep.clone(); self.trail.get_mut().push((self.page.clone(), d, p)); } if let Some(d) = deep { self.host.sys_mut().deep = d; }
        self.turn.snap(if back { -1.0 } else { 1.0 }); self.turn.set(0.0); self.page = n.into(); if new { self.set_ui.get_mut().ui.root = None; } self.set_ui.get_mut().ui.focus = 0; self.stale = true; return self.looks_at(true); } self.page = n.into(); self.set_ui.get_mut().ui.root = None; self.stale = true; self.looks_at(true); }
    /// A finger that comes in from the left or from the right edge.
    fn side(&mut self, x: f32, y: f32, dx: f32) -> Grab { let l = x < 22.0 && dx > 0.0; if !l && !(x > self.w - 22.0 && dx < 0.0) { return Grab::None; } self.back_at = (l, y); Grab::Back(l) }
    /// The page above this one.
    fn over_it(&self) -> Option<String> { match self.page.as_str() { "settings" => None, "wait" | "before" => Some("update".into()), p => Some(crate::deep::parent(p)) } }
    /// It is there as it was left, so that a finger can pull this one away from it.
    fn follows(&mut self) -> bool { if !self.mine() { return false; } if self.in_shop() { return self.shop.way.len() > 1; } let Some(u) = self.over_it() else { return false }; let t = self.trail.get_mut(); match t.iter().rposition(|x| x.0 == u) { Some(i) => { t.truncate(i + 1); true } None => false } }
    /// The phone says what is on a page behind the settings only while somebody looks at it.
    fn looks_at(&mut self, on: bool) { self.wrote.clear(); self.twice.clear(); match crate::deep::key(&self.page).filter(|_| on) { Some(k) => { let k = format!("look {k}"); self.host.go("deep", &k); } None => { self.host.sys_mut().deep.page.clear(); self.host.go("deep", "still"); } } }
    fn own(&self, id: &str) -> bool { id == "market" || id == "settings" && !self.deep }
    /// Our own window is in front.
    fn mine(&self) -> bool { self.front.as_ref().is_some_and(|f| self.own(&f.app.id)) }
    fn in_shop(&self) -> bool { self.front.as_ref().is_some_and(|f| f.app.id == "market") }
    /// What is drawn in it.
    fn own_ui(&mut self) -> &mut Pan { if self.in_shop() { self.shop.pans.get_mut().last_mut().unwrap() } else { self.set_ui.get_mut() } }
    /// Something is wanted in the Market: a page deeper or back slides in.
    /// (To fetch something one has to be signed in, as on the computer.)
    fn shop(&mut self, w: &str) { if (w.starts_with("get ") || w == "all") && self.host.sys().who.is_empty() { return self.sign_in(); } let mut m = vec![]; if let Some(deep) = self.shop.go(w, &mut m) { *self.before.get_mut() = self.shop.gone.take(); self.turn.snap(if deep { 1.0 } else { -1.0 }); self.turn.set(0.0); } self.stale = true; for x in m { self.does(x); } }
    /// The Market with a page of it in front: what the search has found, a notice about updates.
    pub fn market(&mut self, w: &str) { if self.locked { return; } for o in OVERS { self.show(o, false); } if !self.in_shop() { self.launch("market"); } self.shop(&format!("to {w}")); }
    /// One step back in it.
    fn step(&mut self) { if self.in_shop() { if self.shop.way.len() > 1 { self.shop("back"); } else { self.go_home([0.0; 2]); } } else if let Some(up) = self.over_it() { self.page(&up); } else { self.go_home([0.0; 2]); } }
    fn opens(&mut self, id: &str) { if id == "market" { self.host.go("home", id); } else if id != "settings" { self.host.go("open", id); } else if !self.deep { self.host.go("home", id); if self.page.starts_with("x>") { self.looks_at(true); } } }
    /// Android knows the finger, or the face: the open phone goes out from there like a ring on water, and the lock lies around it until it is gone.
    /// Android says that the phone is open, but not what opened it: a finger that has just lain on the sensor, or else the face.
    pub fn opened_by_face(&self) -> bool { let s = self.host.sys(); s.face && !(s.finger && (self.awake.goal() < 0.5 || s.spot(self.w, self.h).is_none() || self.now - self.laid < 2.5)) }
    pub fn greeted(&mut self, face: bool) {
        if !self.locked || self.setup.is_some() { return; } let (w, h) = (self.w, self.h); let at = if face { [w / 2.0, 24.0] } else { self.host.sys().spot(w, h).map_or([w / 2.0, h * 0.86], |s| [s[0], s[1]]) }; let dark = 1.0 - self.awake.val().clamp(0.0, 1.0); let pad = self.pad.val();
        self.unlock(); feel("success"); self.awake.snap(1.0); self.awake.set(1.0); self.lock.snap(0.0); self.arrive.snap(1.0); self.arrive.set(1.0); let far = [[0.0, 0.0], [w, 0.0], [0.0, h], [w, h]].iter().map(|q| (q[0] - at[0]).hypot(q[1] - at[1])).fold(0.0, f32::max); let r = Ring { at, t: 0.0, far, dark, pad };
        if self.front.is_none() { self.home.ringed(at, |l| r.when(l)); } self.ring = Some(r);
    }
    pub fn known(&mut self) { self.known = true; self.fresh(); if self.pad.goal() > 0.5 { self.unlock(); } }
    /// How the lock looks is to be changed: on the lock itself, over whatever is there. Whoever does it has to be known.
    pub fn change(&mut self) {
        if self.dress.is_some() || self.setup.is_some() || self.visit.is_some() { return; } self.let_go(); self.grab = Grab::None; self.stale = true; if self.locked && self.host.sys().code && !self.known { self.typed.clear(); self.after = After::Change; self.pad.set(1.0); return; }
        let _l = gfx::Letters::round(true); feel("heavy"); let look = self.host.sys().look.clone(); self.dressed = self.locked; let mut d = crate::face::Dress::new(look, self.theme); d.tall.snap(self.high.val()); d.tall.set(d.face.tall); self.dress = Some(d);
    }
    fn changed(&mut self, keep: bool) { let Some(d) = &mut self.dress else { return }; if !d.there() { return; } if keep { let f = d.face.clone(); if let Ok(x) = serde_json::to_string(&f) { self.host.go("look", &x); } self.host.sys_mut().look = f; feel("success"); } else { d.back(); feel("light"); } d.shut(); self.stale = true; }
    pub fn unlock(&mut self) { match std::mem::take(&mut self.after) { After::Change if self.locked => { self.known = true; self.typed.clear(); self.pad.set(0.0); return self.change(); } After::Open(id) => self.late_open = Some(id), _ => {} } feel("medium"); self.ring = None; self.visit = None; self.sos = None; self.locked = false; self.typed.clear(); self.lock.set(0.0); self.pad.set(0.0); if self.front.is_none() { self.arrives(); } self.host.go("unlocked", ""); if let Some(id) = self.late_open.take() { self.anew = false; self.launch(&id); } if std::mem::take(&mut self.anew) { if let Some(id) = self.front.as_ref().map(|f| f.app.id.clone()).filter(|id| !matches!(id.as_str(), "settings" | "market")) { self.host.go("open", &id); } } self.fresh(); }
    fn digits(&self) -> usize { self.host.sys().digits.clamp(4, 16) }
    /// Whether what was typed is the code.
    pub fn answer(&mut self, right: bool) { if let Some(s) = &mut self.setup { if s.answer(right, &mut *self.host) { return; } } if right { self.unlock(); self.host.go("sound", "done"); } else { self.typed.clear(); self.wrong.kick(900.0); feel("error"); self.host.go("sound", "error"); } self.stale = true; }
    /// An app fills the screen and nothing of ours lies over it: the large window is not needed, only its strips.
    pub fn quiet(&self) -> bool { self.calm() && self.hud.val() < 0.004 && !self.shot.on() && self.back.val() < 0.5 && !matches!(self.grab, Grab::Back(_)) }
    /// Only something small of ours lies over the app: the large window is there, but takes the finger just in these places.
    pub fn spots(&self) -> Vec<Rect> { if !self.calm() || self.quiet() { return vec![]; } let mut v = vec![]; if self.shot.on() { v.push(self.shot.at(self.w, self.h).inset(-6.0)); } if self.hud.val() > 0.1 { v.push(self.loud().inset(-8.0)); } if matches!(self.grab, Grab::Loud | Grab::Shot) { v = vec![self.full()]; } if v.is_empty() { /* (seen, but not to be touched: a dot in the corner stands for nowhere) */ v.push(rect(0.0, 0.0, 1.0, 1.0)); } v }
    fn loud(&self) -> Rect { rect(12.0 - (1.0 - self.hud.val()) * 40.0, self.h * 0.27, 46.0, 156.0) }
    fn calm(&self) -> bool { self.bye.is_none() && self.setup.is_none() && !self.mine() && self.front.as_ref().is_some_and(|f| !f.r.moving() && !f.t.moving && self.host.ready(&f.app.id)) && self.gone.val() > 0.995 && self.over.iter().chain([&self.tiles]).all(|a| a.val() < 0.004) && self.pulled.is_none() && self.lock.val() < 0.003 && (!self.locked || self.visit.is_some()) && self.cards.val() < 0.004 && self.power.val() < 0.004 && self.miria.val() < 0.004 && self.awake.val() > 0.996 && !self.charge.on() && !matches!(self.grab, Grab::Bar | Grab::Slide) }
    /// The app that is in front of everything, as the system sees it; it comes by itself (a call, a link) or goes.
    pub fn came(&mut self, id: &str) { self.late = None; self.again = None; if self.locked { return; } if id.is_empty() && self.in_shop() { return; } if self.front.as_ref().is_some_and(|f| f.app.id == "settings") { if id.is_empty() || id == "settings" { self.deep = !id.is_empty(); self.stale = true; return; } } if self.front.as_ref().is_some_and(|f| f.app.id == id) { return; } if self.leaving.iter().any(|l| l.app.id == id && l.r.moving()) { self.again = Some((id.into(), self.now)); return; } if id.is_empty() { if self.front.as_ref().is_some_and(|f| !f.r.moving()) && !matches!(self.grab, Grab::Bar | Grab::Slide) { self.go_home([0.0; 2]); } return; } if self.home.app(id).is_some() { self.deep = id == "settings"; /* (it is there already: to open it once more would close what it has opened itself) */ self.start_only(id); if matches!(id, "settings" | "market") { self.opens(id); } } else { self.late = Some(id.into()); } }
    /// What Android shows over its lock is seen over ours too, for as long as it is there: who calls, what rings, the camera. The phone
    /// stays shut all the same.
    pub fn visited(&mut self, id: &str) {
        if !self.locked || self.setup.is_some() { return; } self.stale = true;
        if id.is_empty() { if let Some(was) = self.visit.take() { self.front = was; self.lock.set(1.0); } return; }
        let Some(app) = self.home.app(id).cloned() else { return }; let was = match self.visit.take() { Some(w) => w, None => self.front.take() };
        self.visit = Some(was); self.front = Some(Win::new(app, self.full(), 1.0)); for o in OVERS { self.show(o, false); } self.sos = None; self.typed.clear(); self.pad.set(0.0); self.lock.set(0.0);
    }
    /// Away from it, and the lock is there again.
    fn part(&mut self) { if let Some(was) = self.visit.take() { self.front = was; self.lock.set(1.0); self.stale = true; self.anew = true; self.host.go("part", ""); } }
    /// A button on a notice: it does what the app has said, or an answer is written first.
    /// The motor gets what has come together. Pages and cards are felt when the next one comes to the front.
    fn felt(&mut self) {
        let now = [self.home.at.val().round() as i32, self.card.val().round() as i32]; let seen = [!self.locked && self.home.at.moving && self.front.is_none() || matches!(self.grab, Grab::Page(_)), self.cards.goal() > 0.5 && (self.card.moving || matches!(self.grab, Grab::Cards(_)))];
        for i in 0..2 { if self.passed[i] != now[i] { self.passed[i] = now[i]; if seen[i] { feel("select"); } } } if let Some(k) = ui::felt() { self.host.go("tick", k); }
    }
    fn act(&mut self, n: crate::host::Note, k: usize) {
        feel("light"); self.stale = true; if n.acts.get(k).is_some_and(|a| a.1 == 3) && !self.locked { self.show(Over::Notes, false); self.reply = Some((n, k, String::new())); self.pans[Over::Reply as usize].ui.root = None; self.show(Over::Reply, true); return; }
        self.host.go("act", &format!("{} {k}", n.id)); if !n.rings { self.show(Over::Notes, false); }
    }
    /// The answer goes to the app.
    fn answered(&mut self) { if let Some((n, k, w)) = self.reply.clone().filter(|r| !r.2.trim().is_empty()) { self.host.go("act", &format!("{} {k} {}", n.id, w.trim())); self.host.go("sound", "done"); self.reply = None; self.show(Over::Reply, false); } }
    /// Help is called without the code: a pad of its own, for no other numbers.
    fn help(&mut self, x: &str) {
        self.stale = true; self.unhelped = false; match x {
            "open" => { self.typed.clear(); self.aided = false; self.sos = Some(String::new()); } "aid" => self.aided = !self.aided, "close" => self.sos = None, "erase" => if let Some(n) = &mut self.sos { n.pop(); },
            "call" => if let Some(n) = self.sos.clone().filter(|n| !n.is_empty()) { self.host.go("sos", &n); },
            _ => if let Some(n) = &mut self.sos { if x.len() > 1 { *n = x.into(); } else if n.len() < 16 { n.push_str(x); } }
        }
    }
    /// The number is none for help.
    pub fn unhelped(&mut self) { if self.sos.is_some() { self.unhelped = true; self.wrong.kick(900.0); feel("error"); self.stale = true; } }
    /// Something that has no icon of its own is in front (a picker, a question of Android): it is an app for so long.
    pub fn guest(&mut self, id: &str, name: &str) { if self.home.app(id).is_none() { self.home.guests.push(App { id: id.into(), name: name.into(), icon: format!("shape:app.{}", id.trim_start_matches('?')), kind: "android", android: true, system: true }); } self.came(id); }
    /// The same, over the lock.
    pub fn stranger(&mut self, id: &str, name: &str) { if self.locked { self.guest(id, name); self.visited(id); } }
    pub fn lock(&mut self) { self.ring = None; self.after = After::Nothing; self.dress = None; if let Some(was) = self.visit.take() { self.front = was; } self.sos = None; self.locked = true; self.known = false; self.typed.clear(); self.lock.snap(1.0); self.pad.snap(0.0); for a in &mut self.over { a.snap(0.0); } self.tiles.snap(0.0); self.cards.snap(0.0); self.power.snap(0.0); self.hush(); self.miria.snap(0.0); self.home.edit = false; self.quick = None; self.shelf.snap(0.0); self.grab = Grab::None; self.notes.low = false; self.fresh(); }
    pub fn sleep(&mut self, on: bool) { self.slept(on); self.host.go(if on { "sleep" } else { "wake" }, ""); }
    /// The screen went dark, or came on, without us: what Android says about it is never an order back to it (it may have changed its mind since).
    pub fn slept(&mut self, on: bool) { if on { self.lock(); self.awake.set(0.0); } else { self.awake.set(1.0); } }
    /// Is there a text to be written now (so that the keyboard has to be there)?
    pub fn writes(&self) -> bool { if let Some(s) = &self.setup { return !self.locked && s.writes(); } self.miria.goal() > 0.5 && self.miria_ui.ui.focus != 0 || matches!(self.top(), Some(Over::Search | Over::Drawer | Over::Reply)) && self.top().is_some_and(|o| self.pans[o as usize].ui.focus != 0) || self.shop_writes() }
    /// The keyboard was sent away: nobody writes until a field is touched.
    pub fn hushed(&mut self) { if let Some(s) = &mut self.setup { s.pan.ui.unfocus(); return; } if self.miria.goal() > 0.5 { self.miria_ui.ui.unfocus(); return; } if let Some(o) = self.top() { self.pans[o as usize].ui.unfocus(); return; } if self.mine() { self.own_ui().ui.unfocus(); } }
    /// The field one writes in, for the keyboard.
    pub fn pen(&mut self) -> Option<ui::Pen> { if !self.writes() { return None; } if let Some(s) = &mut self.setup { return s.pan.ui.pen(); } if self.miria.goal() > 0.5 { return self.miria_ui.ui.pen(); } if let Some(o) = self.top() { return self.pans[o as usize].ui.pen(); } if self.in_shop() { self.shop.pans.borrow_mut().last_mut().and_then(|p| p.ui.pen()) } else { self.set_ui.borrow_mut().ui.pen() } }
    fn shop_writes(&self) -> bool { self.top().is_none() && !self.locked && self.mine() && self.cards.goal() < 0.5 && if self.in_shop() { self.shop.pans.borrow().last().is_some_and(|p| p.ui.focus != 0) } else { self.set_ui.borrow().ui.focus != 0 } }
    pub fn key(&mut self, k: &ui::Key) { let _l = gfx::Letters::round(true); if self.new_here() { if let Some(s) = &mut self.setup { s.key(k, &mut *self.host); } return; } if k.name == "escape" { return self.back(); } if self.miria.goal() > 0.5 { if matches!(k.name.as_str(), "enter" | "return") { return self.does(Msg::Go("miria".into(), "go".into())); } self.miria_ui.ui.key(k); return self.take(); } if self.top() == Some(Over::Reply) && matches!(k.name.as_str(), "enter" | "return") { return self.answered(); } if let Some(o) = self.top() { self.pans[o as usize].ui.key(k); self.take(); } else if self.shop_writes() { if !self.in_shop() && matches!(k.name.as_str(), "enter" | "return") { if self.page == "settings" { if let Some(p) = self.wrote.get(crate::pages::FIND).and_then(|w| crate::pages::found(w).into_iter().next()) { self.set_ui.get_mut().ui.focus = 0; self.page(p[3].trim_start_matches("page:")); } return; } if let Some(id) = self.wrote.keys().find(|k| *k != crate::pages::FIND).cloned() { self.does(Msg::Go("deep".into(), format!("send {id}"))); } return; } self.own_ui().ui.key(k); self.take(); } else if self.pad.goal() > 0.5 { if let Some(d) = k.text.chars().next().filter(char::is_ascii_digit) { self.does(Msg::Digit(d)); } else if k.name == "backspace" { self.does(Msg::Erase); } } }

    pub fn launch(&mut self, id: &str) { if id == "miria" { return self.hold(false); } if id == "market" && !self.in_shop() { if self.recent.iter().any(|r| r == id) { self.shop.anew(); } else { self.shop.open(); } self.stale = true; } if id == "settings" && !(self.mine() && !self.in_shop()) { self.deep = false; self.wrote.remove(crate::pages::FIND); if self.page.starts_with("x>") { self.looks_at(false); } self.page = id.into(); self.trail.get_mut().clear(); self.set_ui.get_mut().ui.root = None; self.stale = true; } self.start(id); }
    fn start(&mut self, id: &str) { self.start_only(id); self.opens(id); }
    /// Its window comes; what opens in it is known already.
    fn start_only(&mut self, id: &str) {
        let Some(app) = self.home.app(id).cloned() else { return }; let here = self.top().and_then(|o| { let k = ui::key_of(("a", &app.id)); let p = &self.pans[o as usize]; p.ui.rect_of(k).map(|r| rect(r.cx() - 30.0 + p.r.x, r.y + p.r.y, 60.0, 60.0)) });
        let from = here.or_else(|| self.home.of_app(id).map(|r| self.back_there(r))).unwrap_or_else(|| rect(self.w / 2.0 - 30.0, self.h / 2.0 - 30.0, 60.0, 60.0)); if let Some(w) = self.front.take() { if w.app.id != app.id { self.sends(w); } }
        let mut w = match self.leaving.iter().position(|w| w.app.id == id) { Some(i) => self.leaving.remove(i), None => Win::new(app, from, 0.0) }; w.shut = false; w.there = false; w.lost = false; let full = self.full(); let o = w.r.rect(); w.r.go(full, fly::OPEN); w.r.soft([o.cx(), o.cy()], false, full, 1.0); w.t.set_with(1.0, OPEN); self.front = Some(w); self.recent.retain(|r| r != id); self.recent.push(id.into()); self.order_at = f32::MAX; for o in OVERS { self.show(o, false); } self.deal(false);
    }
    /// Back to the home screen; the window goes where its icon is.
    pub fn go_home(&mut self, v: [f32; 2]) { if let Some(mut w) = self.front.take() { if v != [0.0; 2] { w.r.toss(v); } let id = w.app.id.clone(); self.sends(w); if id == "settings" && self.page.starts_with("x>") { self.looks_at(false); } self.host.go("home", &id); } for o in OVERS { self.show(o, false); } self.deal(false); }
    /// It is on its way home from now on.
    fn sends(&mut self, mut w: Win) { w.shut = true; w.there = false; w.lain = 0.0; w.page = self.home.now(); w.seat = self.seat_of(&w); let to = w.seat.unwrap_or(self.nowhere()); w.r.go(to, fly::SHUT); w.r.soft([to.cx(), to.cy()], true, self.full(), 1.0); w.t.set_with(0.0, Spring::new(0.4, 0.95)); self.leaving.push(w); }
    /// What a window goes back to: the widget it came out of if that is on its page, else its icon.
    fn seat_of(&self, w: &Win) -> Option<Rect> { w.seed.as_ref().and_then(|s| self.home.widget_on(w.page, &s.0)).or_else(|| self.home.app_on(w.page, &w.app.id)).map(|r| self.back_there(r)) }
    /// How much smaller the home screen is seen while something is in front of it, and where a part of it is seen then.
    fn away(&self) -> f32 { let o = |o| self.open(o).clamp(0.0, 1.0); (1.0 - 0.10 * self.haze.val().clamp(0.0, 1.0) - 0.06 * o(Over::Folder).max(o(Over::Drawer)).max(o(Over::Search))) * (1.04 - 0.04 * self.arrive.val()) }
    fn back_there(&self, r: Rect) -> Rect { let z = self.away(); let (x, y) = (self.w / 2.0, self.h * 0.46); rect(x + (r.x - x) * z, y + (r.y - y) * z, r.w * z, r.h * z) }
    /// The line at the lower edge goes with the app that is pulled at it, faintly, and when that is an icon again it comes back down.
    fn line_goal(&self) -> ([f32; 3], bool) {
        let base = [self.w / 2.0, self.h - LINE, 136.0]; let held = matches!(self.grab, Grab::Bar | Grab::Slide); if self.cards.goal() > 0.5 || self.locked { return (base, false); }
        let f = if held { self.front.as_ref() } else if self.front.is_none() { self.leaving.last().filter(|l| l.shut && !l.lost && l.r.s.x[0] > self.w * 0.3) } else { None };
        if let Some(f) = f { let r = f.rect(); let z = (r.w / self.w).min(1.0); return ([r.cx(), r.bottom() - LINE * z, 136.0 * z], true); }
        if held && self.top().is_none() { return ([base[0], base[1] - tough((self.from[1] - self.at[1]).max(0.0), 22.0), base[2] - tough((self.from[1] - self.at[1]).max(0.0), 46.0)], true); } (base, false) }
    /// Whether the line lies where it belongs, over an app: the strip at the lower edge shows it then, for the app is above our picture.
    pub fn lies(&self) -> bool { self.bare() && (self.line.x[0] - self.w / 2.0).abs() < 0.6 && (self.line.x[1] - self.h + LINE).abs() < 0.6 }
    /// The icons come in, as after the lock.
    fn arrives(&mut self) { self.home.arrive(); self.arrive.snap(0.0); self.arrive.set(1.0); }
    /// Where a window goes that has no icon to go to.
    fn nowhere(&self) -> Rect { rect(self.w * 0.2, self.h * 0.2, self.w * 0.6, self.h * 0.6) }
    fn full(&self) -> Rect { rect(0.0, 0.0, self.w, self.h) }
    /// Where a card of the switcher lies. While a window is still on its way (at the finger, coming in, going out to the whole screen) the
    /// others keep their places beside it, as far away as it is large.
    fn card_rect(&self, i: usize) -> Rect { let r = self.dealt(i); let Some((f, k)) = self.front.as_ref().and_then(|f| self.recent.iter().position(|x| *x == f.app.id).map(|k| (f, k))) else { return r }; if k == i { return r; } let b = self.dealt(k); let q = f.rect(); let z = q.w / b.w; rect(q.cx() + (r.cx() - b.cx()) * z - r.w * z / 2.0, q.cy() + (r.cy() - b.cy()) * z - r.h * z / 2.0, r.w * z, r.h * z) }
    fn dealt(&self, i: usize) -> Rect { let (w, h) = (self.w * 0.7, self.h * 0.7); let d = i as f32 - self.card.val() + if (i >= self.gap.0) == self.gap.1 && self.gap.0 != usize::MAX { self.gap.2.val() } else { 0.0 }; let (x, z) = fly::deck(d); let mut r = rect(self.w / 2.0 + x * w - w * z / 2.0, (self.h - h * z) / 2.0 + 6.0, w * z, h * z); if self.thrown.0 == i { r.y += self.thrown.1.val(); } r }
    /// The cards come, or go.
    fn deal(&mut self, on: bool) { let k = on as u8 as f32; self.cards.set(k); self.peek.set(k); if !on { self.lifted = false; } }
    fn switch(&mut self) { let n = self.front.as_ref().and_then(|f| self.recent.iter().position(|x| *x == f.app.id)).unwrap_or(self.recent.len().saturating_sub(1)); self.thrown.0 = usize::MAX; self.gap.0 = usize::MAX; self.card.snap(n as f32); self.lifted = true; self.deal(true); let r = self.dealt(n); self.seat = r; if let Some(w) = &mut self.front { w.r.go(r, fly::DEAL); w.r.soft([r.cx(), 0.0], true, r, 0.5); } feel("light"); self.host.go("faces", ""); }
    fn pick(&mut self, i: usize) { let Some(id) = self.recent.get(i).cloned() else { return }; let r = self.card_rect(i); if self.front.as_ref().is_some_and(|w| w.app.id == id) { let full = self.full(); let w = self.front.as_mut().unwrap(); w.r.go(full, fly::OPEN); w.r.soft([full.cx(), 0.0], true, full, 0.5); } else if let Some(app) = self.home.app(&id).cloned() { let mut w = Win::new(app, r, 1.0); let full = self.full(); w.r.go(full, fly::OPEN); w.r.soft([r.cx(), 0.0], true, full, 0.5); self.front = Some(w); self.order_at = self.now + 0.8; self.opens(&id); } self.deal(false); }
    /// All of them go, one after the other.
    fn sweep(&mut self) { let n = self.recent.len(); for i in 0..n { let r = self.card_rect(i); let id = self.recent[i].clone(); if let Some(a) = self.home.app(&id).cloned() { let mut f = Fly::at(r); f.go(r.shift(0.0, -self.h * 1.1), [Spring::new(0.5, 0.95); 2]); self.flown.push(Gone { app: a, r: f, wait: (n - 1 - i).min(5) as f32 * 0.05 }); } self.host.go("close", &id); } self.recent.clear(); if self.front.take().is_some() { self.host.go("home", ""); } feel("heavy"); self.deal(false); self.arrives(); }
    /// Under the cards: away with all of them.
    fn broom(&self) -> Rect { let n = word_w(&t("Close All"), 14.5) + 44.0; rect((self.w - n) / 2.0, self.h * 0.85 + 26.0, n, 38.0) }
    /// The line was pulled aside: the app that is next to this one comes, and the order stays as it is for a moment, so that one can go on.
    fn beside(&mut self, x: f32, v: f32) { let step = self.w + 22.0; let Some(k) = self.front.as_ref().and_then(|f| self.recent.iter().position(|r| *r == f.app.id)) else { return }; let to = if x + v * 0.12 > self.w * 0.3 { k.checked_sub(1) } else if x + v * 0.12 < -self.w * 0.3 { (k + 1 < self.recent.len()).then_some(k + 1) } else { None };
        let full = self.full(); let Some((to, app)) = to.and_then(|t| self.home.app(&self.recent[t]).cloned().map(|a| (t, a))) else { if let Some(w) = &mut self.front { w.r.stiff(); w.r.go(full, fly::SIDE); w.r.toss([v, 0.0]); } return }; let way = if to < k { 1.0 } else { -1.0 }; let mut old = self.front.take().unwrap(); let z = old.rect(); old.r.stiff(); old.r.go(z.shift(full.cx() + way * step - z.cx(), full.cy() - z.cy()), fly::SIDE); old.r.toss([v, 0.0]);
        let mut w = Win::new(app, rect(z.x - way * step, z.y, z.w, z.h), 1.0); w.r.go(full, fly::SIDE); w.r.toss([v, 0.0]); if old.app.id == "settings" && self.page.starts_with("x>") { self.looks_at(false); } self.leaving.push(old); let id = w.app.id.clone(); self.front = Some(w); self.order_at = self.now + 3.0; feel("light"); self.opens(&id); }
    /// A picture of an app has come: how it looks now.
    pub fn face_of(&mut self, id: &str, i: Arc<Image>) { self.faces.insert(id.into(), i); if !self.faced.iter().any(|f| f == id) { self.faced.push(id.into()); } }
    /// The app at the finger leaves the ground as soon as there is a picture of how it looks now: it is asked for when the line is touched.
    fn lifts(&mut self) -> bool { if self.lifted || self.gone.val() < 0.5 { self.lifted = true; return true; } let Some(f) = &self.front else { return true }; if self.own(&f.app.id) || self.faced.iter().any(|x| *x == f.app.id) || self.now - self.begun > 0.14 { self.lifted = true; } self.lifted }

    pub fn button(&mut self, b: Button, down: bool) {
        let i = b as usize; if down { self.held[i] = Some(self.now); if b != Button::Power { self.volume(if b == Button::Up { 0.0625 } else { -0.0625 }); } return; }
        let Some(s) = self.held[i].take() else { return }; if b == Button::Power && self.now - s < 0.6 { if self.awake.goal() < 0.5 { self.sleep(false); } else if self.power.goal() > 0.5 { self.power.set(0.0); } else { self.sleep(true); } }
    }
    /// The power button was held for three seconds, with the lower volume button or without.
    pub fn hold(&mut self, both: bool) { if both { for b in &mut self.bars { b.snap(0.0); } self.power.set(1.0); } else if !self.locked && self.setup.is_none() { self.power.set(0.0); self.asked.clear(); self.mind.clear(); self.miria_ui.ui.root = None; self.miria.set(1.0); self.host.go("mind", "here"); if self.host.sys().mind.ear { self.does(Msg::Go("miria".into(), "hear".into())); } } self.stale = true; }
    /// The home button of the system (or an app that asks for the home screen): away with everything, and to the first page if one is there already.
    pub fn home_now(&mut self) { if self.visit.is_some() { return self.part(); } if self.locked || self.setup.is_some() { return; } let there = self.front.is_none() && self.top().is_none() && self.cards.goal() < 0.5; self.home.edit = false; if there { self.home.at.set(1.0); } self.go_home([0.0; 2]); }
    /// One step back, from a key.
    pub fn back(&mut self) { if self.power.goal() > 0.5 { self.power.set(0.0); } else if self.new_here() { self.key(&ui::Key::plain("escape")); } else if self.miria.goal() > 0.5 { self.hush(); } else if let Some(d) = self.deck.as_mut().filter(|d| d.there()) { d.shut(); } else if let Some(o) = self.top() { self.show(o, false); } else if self.cards.goal() > 0.5 { self.go_home([0.0; 2]); self.arrive.snap(0.4); self.arrive.set(1.0); } else if self.pad.goal() > 0.5 { self.does(Msg::Cancel); } else if let Some(q) = self.quick.as_mut().filter(|q| q.there()) { q.shut(); } else if self.home.edit { self.home.edit = false; self.keep(); } else if self.mine() { self.step(); } }
    /// The bar under the finger.
    fn louder(&mut self, y: f32) { let r = self.loud(); let v = (r.bottom() - y) / r.h; self.stretch.snap(if v > 1.0 { tough((v - 1.0) * r.h, 22.0) } else if v < 0.0 { tough(v * r.h, 22.0) } else { 0.0 }); let v = v.clamp(0.0, 1.0); if (v <= 0.0 || v >= 1.0) && self.level.val() != v { feel("rigid"); } self.level.snap(v); if let Some((n, x)) = &mut self.loud_of { *x = v; let w = format!("{n} {v}"); self.host.go("stream", &w); } else { self.host.sys_mut().volume = v; self.host.set("volume", v as f64); } self.hud_left = 1.6; self.stale = true; }
    /// It was made louder or quieter by something else than the buttons.
    pub fn volume_shown(&mut self, of: Option<(u32, f32)>) { let was = self.loudness(); let of = match of { Some((3, v)) => { self.host.sys_mut().volume = v; None } o => o }; if self.hud.val() < 0.02 { self.level.snap(if of.is_none() { was } else { of.map_or(was, |o| o.1) }); } self.loud_of = of; if self.power.goal() < 0.5 && self.awake.goal() > 0.5 { let v = self.loudness(); if v <= 0.001 || v >= 0.999 { self.stretch.kick(if v > 0.5 { 150.0 } else { -150.0 }); } self.hud.set(1.0); self.hud_left = 1.6; self.stale = true; } }
    /// Dark from here on, with the name of the system: it is being switched off (`true`) or started again.
    pub fn bye(&mut self, off: bool) { if self.bye.is_none() { let mut a = Anim::at(0.0).with(Spring::new(0.5, 1.0)); a.set(1.0); self.bye = Some((off, a, self.now)); } }
    fn loudness(&self) -> f32 { self.loud_of.map_or(self.host.sys().volume, |x| x.1) }
    fn volume(&mut self, d: f32) { if self.power.goal() > 0.5 { return; } self.loud_of = None; let s = self.host.sys_mut(); s.volume = (s.volume + d).clamp(0.0, 1.0); let v = s.volume; self.host.set("volume", v as f64); if self.hud.val() < 0.02 { self.level.snap(v - d); } if v <= 0.0 || v >= 1.0 { feel("rigid"); self.stretch.kick(if d > 0.0 { 190.0 } else { -190.0 }); } else { feel("select"); } self.hud.set(1.0); self.hud_left = 1.6; self.stale = true; }

    pub fn touch(&mut self, k: Touch, x: f32, y: f32) {
        let _l = gfx::Letters::round(true); if self.awake.goal() < 0.5 { return; } if self.new_here() && self.power.goal() < 0.5 { let h = &mut *self.host; if let Some(s) = &mut self.setup { match k { Touch::Down => s.down(x, y, h), Touch::Move => s.moved(x, y, h), Touch::Up => s.up(x, y, h), Touch::Cancel => s.cancel() } } return; } if let Some(d) = self.dress.as_mut().filter(|_| self.power.goal() < 0.5 && self.bye.is_none()) { let (w, h, z) = (self.w, self.h, self.scale); let s = self.host.sys(); let end = match k { Touch::Down => { d.down(x, y, s, w, h, z); None } Touch::Move => { d.moved(x, y, s, w, h, z); None } Touch::Up => { d.moved(x, y, s, w, h, z); d.up(x, y, s, w, h, z) } Touch::Cancel => { d.cancel(); None } }; d.lay(w, h); self.felt(); if let Some(e) = end { self.changed(e == crate::face::End::Keep); } return; } if k == Touch::Down { self.speed.reset(); } self.speed.add(self.now, x, y); match k { Touch::Down => self.down(x, y), Touch::Move => self.moved(x, y), Touch::Up => { self.moved(x, y); self.up(x, y); } Touch::Cancel => if self.grab == Grab::Unlock { self.crossed(x, y) } else { self.cancel() } } { let end = matches!(k, Touch::Up | Touch::Cancel); let far = (x - self.from[0]).hypot(y - self.from[1]) > 14.0; for (i, l) in self.lamps.iter_mut().enumerate() { if (end || far && i < 2) && l.goal() > 0.5 { l.up(); } } } self.at = [x, y]; self.take(); self.felt();
    }
    /// The way up to the keys leads over the sensor for fingers: there Android takes the finger for itself, and nothing more is heard of it here.
    /// Whoever was on the way up goes on by themselves.
    fn crossed(&mut self, x: f32, y: f32) { if self.pad.goal() < 0.5 && y - self.from[1] < -14.0 && self.speed.get(self.now)[1] < 40.0 { self.grab = Grab::None; if self.host.sys().code && !self.known { self.typed.clear(); self.pad.set(1.0); self.pad.moving = true; } else { self.unlock(); } self.stale = true; } else { self.up(x, y); } }
    fn down(&mut self, x: f32, y: f32) {
        if self.locked && self.host.sys().spot(self.w, self.h).is_some_and(|s| (x - s[0]).hypot(y - s[1]) < s[2] * 0.8) { self.laid = self.now; }
        self.from = [x, y]; self.at = [x, y]; self.begun = self.now; self.waits = 0.0; self.grab = Grab::Wait; self.press = None; if self.charge.on() { self.charge.skip(); }
        if self.bye.is_some() { self.grab = Grab::None; return; } if self.shot.hit(x, y, self.w, self.h) { self.shot.held = true; self.grab = Grab::Shot; return; } if self.hud.goal() > 0.5 && self.loud().inset(-8.0).has(x, y) { self.grab = Grab::Loud; self.louder(y); return; }
        if self.pop.hit(x, y, self.w) && !self.locked { self.pop.held = true; self.grab = Grab::Pop; return; }
        if self.power.goal() > 0.5 { self.grab = (0..2).find(|i| self.power_bar(*i).has(x, y)).map_or(Grab::None, Grab::Power); if let Grab::Power(i) = self.grab { self.lamps[2 + i].down(); } else if y > self.h * 0.45 { self.lamps[4].down(); } if self.grab == Grab::None && y > self.h * 0.45 { self.power.set(0.0); } return; }
        if self.miria.goal() > 0.5 { let r = self.miria_ui.r; if ["bar", "talk"].iter().any(|k| self.miria_ui.ui.rect_of(ui::key_of(k)).is_some_and(|q| q.has(x - r.x, y - r.y))) { self.miria_ui.down(x, y); self.grab = Grab::Miria; } else { self.hush(); self.grab = Grab::None; } return; }
        if y > self.h - BAR { if let Some(f) = &self.front { let id = f.app.id.clone(); if !f.r.moving() { self.faced.retain(|x| *x != id); } if !f.r.moving() { self.lifted = false; } } }
        if y < EDGE && !self.home.edit || y > self.h - BAR { return; }
        if let Some(d) = self.deck.as_mut().filter(|d| d.there()) { if d.to.has(x, y) { d.pan.down(x, y); self.grab = Grab::Deck; } else { d.shut(); feel("light"); self.grab = Grab::None; } return; }
        if let Some(o) = self.top() { if o == Over::Notes { if let Some(i) = self.notes.hit(x, y, self.w) { self.notes.press(i, true); self.grab = Grab::Note(i); } } else { self.pans[o as usize].down(x, y); self.grab = Grab::Inside(o); } return; }
        if self.locked { if self.visit.is_some() { return; } if self.pad.goal() < 0.5 { for i in 0..2 { if self.knob(i).inset(-10.0).has(x, y) { self.lamps[i].down(); } } } if self.pad.goal() > 0.5 { self.pad_ui.down(x, y); self.grab = Grab::Pad; } else if let Some(i) = self.notes.hit(x, y, self.w) { self.notes.press(i, true); self.grab = Grab::Note(i); } return; }
        if self.mine() && self.cards.goal() < 0.5 && x > 22.0 && x < self.w - 22.0 { self.own_ui().down(x, y); self.grab = Grab::Own; return; }
        if self.cards.goal() > 0.5 || self.front.is_some() || self.shelf.goal() > 0.5 { return; }
        if self.quick_down(x, y) { return; }
        if self.home.edit { if self.edit_bar(0).inset(-6.0).has(x, y) || self.edit_bar(1).inset(-6.0).has(x, y) { return; } if let Some(a) = self.home.minus(x, y) { self.grab = Grab::Minus(a); return; } }
        if let Some(a) = self.home.hit(x, y) { self.press = Some(a); if let Some(s) = self.home.spot(a) { s.press.down(); } if self.home.edit { self.lift_up(a); } }
    }
    fn lift_up(&mut self, a: crate::home::At) { let Some(r) = self.home.face(a) else { return }; self.home.edit = true; self.home.held = Some(a); self.lift.jump([r.x, r.y]); self.from = [self.at[0] - r.x, self.at[1] - r.y]; self.grab = Grab::Lift; self.edge = 0.0; feel("heavy"); if let Some(s) = self.home.spot(a) { s.press.up(); } self.press = None; }
    /// An app was held: its menu comes, and goes when the finger pulls on.
    fn hold_app(&mut self, a: crate::home::At) {
        let Some(crate::home::Thing::App(id)) = self.home.spot(a).map(|s| s.what.clone()) else { return self.lift_up(a) }; let Some(app) = self.home.app(&id).cloned() else { return self.lift_up(a) };
        self.let_go(); self.quick = Some(crate::quick::Quick::new(a, &app)); self.grab = Grab::Quick; feel("heavy"); self.host.go("quick", &id);
    }
    /// A tile of the control centre was held: it opens, if it has more to say.
    fn hold_tile(&mut self) -> bool {
        let p = &mut self.pans[Over::Control as usize]; let Some((what, r)) = crate::deck::under(&p.ui, self.from[0] - p.r.x, self.from[1] - p.r.y) else { return false }; let r = rect(r.x + p.r.x, r.y + p.r.y, r.w, r.h); p.cancel(); self.take();
        self.deck = Some(Box::new(crate::deck::Deck::new(what, r, self.host.sys(), self.w, self.h, self.theme))); self.grab = Grab::None; self.stale = true; feel("heavy"); true
    }
    fn quick_card(&self) -> Option<(Rect, Rect)> { let q = self.quick.as_ref()?; let i = self.home.face(q.at)?; Some((q.card(i, self.w, self.h), i)) }
    /// A finger while it is there: on a line, or beside it, and then it goes.
    fn quick_down(&mut self, x: f32, y: f32) -> bool { let Some((r, _)) = self.quick_card() else { return false }; let Some(q) = self.quick.as_mut().filter(|q| q.there()) else { return false }; if r.has(x, y) { q.on = q.hit(r, x, y); } else { q.shut(); } self.grab = Grab::Quick; true }
    fn quick_done(&mut self) {
        let Some(q) = &mut self.quick else { return }; let Some(l) = q.on.take().and_then(|i| q.lines.get(i).cloned()) else { return }; let id = q.id.clone(); q.shut(); feel("light"); let (w, x) = l.go;
        match w.as_str() { "word" => { self.host.go("word", &x); self.start_only(&id); } "short" => { self.host.go("short", &x); self.start_only(&id); } "page" => { self.launch("settings"); self.page(&x); } "info" => self.host.go("info", &x), "edit" => self.home.edit = true, "gone" => self.host.go("gone", &x), _ => {} }
    }
    /// What the app offers by itself has been asked for.
    pub fn offers(&mut self, id: &str, v: &[(String, String, String)]) { if let Some(q) = &mut self.quick { q.more(id, v); } }
    fn let_go(&mut self) { if let Some(a) = self.press.take() { if let Some(s) = self.home.spot(a) { s.press.up(); s.gel.free(); } } }
    fn moved(&mut self, x: f32, y: f32) {
        let (dx, dy) = (x - self.from[0], y - self.from[1]);
        if self.grab == Grab::Wait && dx.hypot(dy) > 8.0 {
            self.let_go(); let tall = dy.abs() > dx.abs(); let (fx, fy) = (self.from[0], self.from[1]);
            self.grab = if fy > self.h - BAR { match self.top() { Some(o @ (Over::Notes | Over::Control | Over::Search)) => Grab::Over(o, self.open(o)), None if self.visit.is_some() => Grab::Part, None if self.locked => Grab::Unlock, None if !tall && self.front.is_some() && self.cards.goal() < 0.5 && self.recent.len() > 1 => { self.aside = true; Grab::Slide } _ => Grab::Bar } }
                else if fy < EDGE { if !tall || dy < 0.0 { Grab::None } else { let o = if fx > self.w * 0.5 { Over::Control } else { Over::Notes }; if self.top() == Some(o) { Grab::None } else { self.show_at(o); Grab::Over(o, 0.0) } } }
                else if self.top() == Some(Over::Notes) { if self.notes.glides() && tall { self.notes.sp.reset(); Grab::List } else { Grab::Over(Over::Notes, self.open(Over::Notes)) } }
                else if self.visit.is_some() { self.side(fx, fy, dx) }
                else if self.locked { if tall && dy > 0.0 && self.notes.open() && self.pad.goal() < 0.5 { self.notes.part(false); Grab::None } else if tall { Grab::Unlock } else { Grab::None } }
                else if self.cards.goal() > 0.5 { if tall { (0..self.recent.len()).rev().find(|i| self.card_rect(*i).has(fx, fy)).map_or(Grab::None, |i| { self.thrown = (i, Anim::at(0.0).with(Spring::new(0.4, 0.72)).eps(0.1)); Grab::Throw(i) }) } else { Grab::Cards(self.card.val()) } }
                else if self.shelf.goal() > 0.5 { Grab::Shelf }
                else if self.front.is_some() { if fx < 22.0 && dx > 0.0 && !tall && self.follows() { Grab::Turn(self.turn.val().max(0.0)) } else { self.side(fx, fy, dx) } }
                else if !tall { Grab::Page(self.home.at.val()) }
                else { let p = self.home.now(); if p == 0 || p + 1 == self.home.count() { if dy > 0.0 && self.home.glide.at <= 0.5 { self.show_at(Over::Search); Grab::Over(Over::Search, 0.0) } else { Grab::Glide } } else if dy > 0.0 { self.show_at(Over::Search); Grab::Over(Over::Search, 0.0) } else { Grab::None } };
            self.from = if matches!(self.grab, Grab::Back(_) | Grab::Turn(_)) { self.from } else { [x, y] }; return self.moved(x, y);
        }
        match self.grab {
            Grab::Page(s) => { let n = self.home.count() as f32 - 1.0; let mut a = s - dx / self.w; if a < 0.0 { a = tough(a * self.w, self.w * 0.3) / self.w; } else if a > n { a = n + tough((a - n) * self.w, self.w * 0.3) / self.w; } self.home.at.snap(a); }
            Grab::Glide => self.home.glide.drag(self.at[1] - y), Grab::Shelf => self.shelf_at.drag(self.at[1] - y), Grab::List => self.notes.scroll.drag(self.at[1] - y),
            Grab::Over(o, s) => { let d = match o { Over::Drawer | Over::Pack | Over::Drop | Over::Reply => -dy, _ => dy }; let v = s + d / self.reach(o); let v = if v > 1.0 { 1.0 + tough((v - 1.0) * 300.0, 40.0) / 300.0 } else { v.max(0.0) }; self.an(o).snap(v); }
            Grab::Inside(o) => if self.pans[o as usize].moved(x, y) { self.pans[o as usize].cancel(); self.from = [x, y]; self.grab = if o == Over::Folder { Grab::None } else { Grab::Over(o, self.open(o)) }; }
            Grab::Own => { self.own_ui().moved(x, y); }
            Grab::Pad => if self.pad_ui.moved(x, y) { self.pad_ui.cancel(); self.from = [x, y]; self.grab = Grab::Unlock; }
            Grab::Miria => { self.miria_ui.moved(x, y); }
            Grab::Pop => self.pop.dy.snap(if dy < 0.0 { dy } else { 60.0 * (1.0 - (-dy / 110.0).exp()) }),
            Grab::Note(i) => { if dx.abs() < 9.0 && dy.abs() > 9.0 { self.notes.press(i, false); self.notes.release(i, 0.0, self.w); self.from = [x, y]; let lock = self.locked && self.top().is_none(); let end = self.notes.scroll.at <= 0.5 && dy > 0.0; self.grab = if self.notes.glides() && !(lock && end) || lock && self.notes.open() && dy < 0.0 { self.notes.sp.reset(); Grab::List } else if lock && self.notes.open() { self.notes.part(false); Grab::None } else if lock { Grab::Unlock } else { Grab::Over(Over::Notes, self.open(Over::Notes)) }; } else if dx.abs() > 5.0 || self.notes.cards.get(i).is_some_and(|c| c.dx.val() != 0.0) { self.notes.pull(i, dx, dy * 0.4, self.w); } }
            Grab::Bar => { if self.cards.goal() > 0.5 || self.top().is_some() || self.setup.is_some() { return; } if self.front.is_none() { let up = tough((-dy).max(0.0), self.h * 0.26); self.home.pull(up); if -dy > self.h * 0.2 && self.peek.goal() < 0.5 { self.comes(); } else if -dy < self.h * 0.14 && self.peek.goal() > 0.5 { self.peek.set(0.0); } return; }
                if !self.lifts() { return; } let up = (-dy).max(0.0); let k = 1.0 - 0.52 * (1.0 - (-up / (self.h * 0.42)).exp()); let (ww, hh) = (self.w * k, self.h * k); let r = rect(self.w / 2.0 - ww / 2.0 + dx * 0.72, (self.h - hh) - up * 0.36, ww, hh); let full = self.full(); if let Some(w) = &mut self.front { w.r.go(r, fly::HAND); w.r.soft([x, full.h * 1.6], true, full, 0.5); }
                // (it slows down, high enough: the others look in from the side)
                let v = self.speed.get(self.now); if up > self.h * 0.13 && v[0].hypot(v[1]) < 190.0 && self.peek.goal() < 0.5 { self.comes(); } else if up < self.h * 0.07 && self.peek.goal() > 0.5 { self.peek.set(0.0); } }
            Grab::Slide => { if !self.lifts() { return; } let k = self.front.as_ref().and_then(|f| self.recent.iter().position(|r| *r == f.app.id)).unwrap_or(0); let end = dx > 0.0 && k == 0 || dx < 0.0 && k + 1 >= self.recent.len(); let x = if end { tough(dx, self.w * 0.2) } else { dx }; let z = 1.0 - 0.06 * ramp(x.abs(), 0.0, 60.0); let r = rect(x + self.w * (1.0 - z) / 2.0, self.h * (1.0 - z) / 2.0, self.w * z, self.h * z); if let Some(w) = &mut self.front { w.r.stiff(); w.r.go(r, fly::HAND); } if -dy > 70.0 && -dy > dx.abs() * 0.8 { self.grab = Grab::Bar; self.aside = false; } }
            Grab::Turn(s) => { let k = (s + dx / self.w).clamp(0.0, 1.0); if (k > 0.42) != (self.turn.val() > 0.42) { feel("light"); } self.turn.snap(k) }
            Grab::Back(l) => { let d = if l { dx } else { -dx }; if (d > 46.0) != (self.back.val() > 46.0) { feel("light"); } self.back.snap(d.max(0.0)); self.back_at = (l, y); }
            Grab::Lift => { self.lift.go([x - self.from[0], y - self.from[1]]); self.reorder(x, y); }
            Grab::Deck => if let Some(d) = &mut self.deck { d.pan.moved(x, y); },
            Grab::Quick => { let card = self.quick_card(); if let (Some((r, _)), Some(q)) = (card, &mut self.quick) { if q.there() { let on = q.hit(r, x, y); if on.is_some() || q.on.is_some() { if on.is_some() && on != q.on { feel("select"); } q.on = on; } else if !r.has(self.from[0], self.from[1]) && dx.hypot(dy) > 14.0 { let a = q.at; self.quick = None; self.at = [x, y]; self.lift_up(a); } } } }
            Grab::Loud => self.louder(y), Grab::Shot => self.shot.moved(dx.min(0.0), self.w),
            Grab::Power(i) => { let b = self.power_bar(i); let k = (dx / (b.w - b.h)).clamp(0.0, 1.0); if (k > 0.86) != (self.bars[i].val() > 0.86) { feel("heavy"); } self.bars[i].snap(k); }
            Grab::Cards(s) => { let n = self.recent.len() as f32 - 1.0; let step = self.w * 0.7; let a = s - dx / step; self.card.snap(if a < 0.0 { tough(a * step, 90.0) / step } else if a > n { n + tough((a - n) * step, 90.0) / step } else { a }); }
            Grab::Throw(_) => { let d = if dy > 0.0 { tough(dy, 50.0) } else { dy }; let far = -self.h * 0.16; if (d < far) != (self.thrown.1.val() < far) { feel("light"); } self.thrown.1.snap(d); }
            Grab::Part => self.lock.snap(((-dy).max(0.0) / (self.h * 0.6)).min(1.0)),
            Grab::Unlock => { let up = (-dy).max(0.0); if self.pad.goal() > 0.5 { let v = 1.0 - dy.max(0.0) / 420.0; self.pad.snap(v.clamp(0.0, 1.0)); self.pad.to = [1.0]; } else if self.host.sys().code && !self.known { self.pad.snap((up / 320.0).min(1.0)); } else { self.lock.snap((1.0 - up / self.h).clamp(0.0, 1.0)); } }
            _ => {}
        }
        if self.grab == Grab::Wait { if let Some(s) = self.press.and_then(|a| self.home.spot(a)) { s.gel.reach(dx, dy, 5.0); } }
    }
    /// The cards of the other apps look in while the finger is still there.
    fn comes(&mut self) { let n = self.front.as_ref().and_then(|f| self.recent.iter().position(|x| *x == f.app.id)).unwrap_or(self.recent.len().saturating_sub(1)); if self.cards.val() < 0.004 && self.peek.val() < 0.004 { self.card.snap(n as f32); self.gap.0 = usize::MAX; self.thrown.0 = usize::MAX; } if self.recent.is_empty() { return; } self.peek.set(1.0); feel("medium"); }
    fn show_at(&mut self, o: Over) { self.show(o, true); let a = self.an(o); a.snap(a.val()); self.pulled = Some(o); self.stale = true; }
    fn on(&self, o: Over) -> bool { self.pulled == Some(o) || self.over[o as usize].goal() > 0.5 }
    fn reach(&self, o: Over) -> f32 { match o { Over::Drawer => self.h * 0.72, Over::Pack | Over::Drop | Over::Reply => self.h * 0.5, Over::Search => 210.0, Over::Control => self.h * 0.52, _ => self.h * 0.42 } }
    fn up(&mut self, x: f32, y: f32) {
        let v = self.speed.get(self.now); let (dx, dy) = (x - self.from[0], y - self.from[1]); let g = std::mem::replace(&mut self.grab, Grab::None);
        match g {
            Grab::Wait => { let a = self.press; self.let_go(); self.tap(a, x, y); } Grab::Loud => self.stretch.set(0.0), Grab::Quick => self.quick_done(), Grab::Deck => if let Some(d) = &mut self.deck { d.pan.up(x, y); }, Grab::Shot => { let w = self.shot.free(dx, dy, v[0]); if !w.is_empty() { self.host.go("shot", w); } }
            Grab::Page(_) => { let n = self.home.count() as f32 - 1.0; let a = self.home.at.val(); let k = if v[0].abs() > 240.0 { if v[0] < 0.0 { a.floor() + 1.0 } else { a.ceil() - 1.0 } } else { a.round() }; self.home.at.set(k.clamp(0.0, n)); self.home.at.v[0] = -v[0] / self.w; self.home.at.moving = true; if k == 0.0 || k == n { self.home.glide.jump(0.0); } }
            Grab::Minus(a) => if dx.hypot(dy) < 14.0 { self.home.remove(a); feel("light"); self.keep(); }, Grab::Shelf => if self.shelf_at.at < 1.0 && dy > 90.0 { self.shelf.set(0.0); } else { self.shelf_at.release(-v[1]) },
            Grab::Glide => self.home.glide.release(-v[1]), Grab::List => self.notes.scroll.release(-v[1]),
            Grab::Over(o, s) => { let q = if matches!(o, Over::Drawer | Over::Pack | Over::Drop | Over::Reply) { -v[1] } else { v[1] } / self.reach(o); let a = self.open(o); let on = if q.abs() > 0.9 { q > 0.0 } else { a > if s > 0.5 { 0.72 } else { 0.4 } }; let an = self.an(o); an.to = [on as u8 as f32]; let most = if o == Over::Control { 3.2 } else { 9.0 }; an.v[0] = q.clamp(-most, most); an.moving = true; if o == Over::Control && on { /* (the push of the finger is felt at once) */ self.tiles.v[0] = self.tiles.v[0].max(q).clamp(1.4, 3.6); self.tiles.moving = true; } self.pulled = None; self.stale = true; if on != (s > 0.5) { feel("light"); } if !on { self.show(o, false); self.an(o).moving = true; if o == Over::Drop { self.refuse(); } if o == Over::Pack { self.unasked(); } } }
            Grab::Inside(o) => { if o == Over::Folder && self.pans[o as usize].state == 1 && !self.fold_box().has(x, y) { self.show(Over::Folder, false); } self.pans[o as usize].up(x, y); }
            Grab::Own => self.own_ui().up(x, y), Grab::Pad => self.pad_ui.up(x, y), Grab::Miria => self.miria_ui.up(x, y),
            Grab::Pop => { self.pop.held = false; let id = self.pop.note.as_ref().map(|n| n.id); if let (true, Some(k), Some(n)) = (dx.abs() < 8.0 && dy.abs() < 8.0, self.pop.act(x, y, self.w), self.pop.note.clone()) { self.pop.hide(); self.act(n, k); } else if dx.abs() < 8.0 && dy.abs() < 8.0 { self.pop.hide(); if let Some(id) = id { self.does(Msg::OpenNote(id)); } } else if dy < -14.0 || v[1] < -250.0 { self.pop.hide(); } else if dy > 34.0 { self.pop.hide(); self.show(Over::Notes, true); } else { self.pop.dy.set(0.0); } }
            Grab::Note(i) if dx.abs() < 6.0 && dy.abs() < 8.0 && self.notes.act(i, x, y, self.w).is_some() => { self.notes.press(i, false); let k = self.notes.act(i, x, y, self.w).unwrap(); let n = self.notes.cards[i].note.clone(); self.act(n, k); }
            Grab::Note(i) => { self.notes.press(i, false); let id = self.notes.cards.get(i).map(|c| c.note.id); if dx.abs() < 6.0 && dy.abs() < 8.0 { if !self.notes.open() && self.notes.many() > 1 { self.notes.part(true); feel("light"); } else if let Some(id) = id { self.does(Msg::OpenNote(id)); } } else if let Some(id) = self.notes.release(i, v[0], self.w) { feel("light"); self.does(Msg::DropNote(id)); } }
            Grab::Bar => {
                if let Some(o) = self.top() { if dy < -20.0 { self.show(o, false); } return; } if self.setup.is_some() { return; } if self.cards.goal() > 0.5 { if dy < -20.0 { self.go_home([0.0; 2]); self.arrive.snap(0.4); self.arrive.set(1.0); } return; }
                let peeks = self.peek.goal() > 0.5; if self.front.is_none() { let far = peeks || dy < -self.h * 0.16 && v[1].abs() < 500.0; if far && v[1] < 500.0 { self.home.pull(0.0); self.home.loose(0.0); return self.switch(); } self.home.loose(v[1]); self.peek.set(0.0); if v[1] < -500.0 && self.home.now() != 1 { self.home.at.set(1.0); } return; }
                if v[1] > 420.0 { return self.lands(v); } if v[1] < -520.0 || !peeks && v[1] < -200.0 && dy < -24.0 { self.lifted = true; self.go_home(v); } else if peeks || dy < -self.h * 0.13 { self.switch(); } else if dy < -64.0 { self.lifted = true; self.go_home(v); } else { self.lands(v); }
            }
            Grab::Slide => { self.lifted = true; self.beside(dx, v[0]); }
            Grab::Turn(_) => { let x = self.turn.val(); if v[0] > 320.0 || x > 0.42 && v[0] > -320.0 { self.step(); self.turn.snap(x - 1.0); } self.turn.set(0.0); self.turn.v[0] = v[0] / self.w; }
            Grab::Back(_) => { let far = self.back.val() > 46.0; self.back.set(0.0); if far && self.mine() { self.step(); } else if far { self.host.go("back", ""); if !self.host.keeps() { self.go_home([0.0; 2]); } } }
            Grab::Lift => { if let Some(a) = self.home.held.take() { let l = self.lift.x; let off = if a.0 == DOCK { 0.0 } else { (a.0 as f32 + 1.0 - self.home.at.val()) * self.w }; if let (Some(r), Some(at)) = (self.home.face(a), self.home.spot(a).map(|s| s.at.x)) { let (ox, oy) = (r.x - at[0], r.y - at[1]); if let Some(s) = self.home.spot(a) { s.at.x = [l[0] - ox + if a.0 == DOCK { 0.0 } else { 0.0 }, l[1] - oy]; s.at.moving = true; } let _ = off; } } self.home.settle(); self.keep(); feel("medium"); }
            Grab::Power(i) => { if self.bars[i].val() > 0.86 { self.host.go(["off", "restart"][i], ""); self.bars[i].set(1.0); self.bye(i == 0); } else { self.bars[i].set(0.0); } }
            Grab::Cards(_) => { let step = self.w * 0.7; let a = self.card.val() - v[0] * 0.26 / step; self.card.spring = Spring::new(0.46, 0.86); self.card.set(a.round().clamp(0.0, self.recent.len().saturating_sub(1) as f32)); self.card.v[0] = -v[0] / step; self.card.moving = true; }
            Grab::Throw(i) => { if (dy < -self.h * 0.16 || v[1] < -700.0) && v[1] < 200.0 && i < self.recent.len() { let r = self.card_rect(i); let id = self.recent.remove(i); let mine = self.front.as_ref().is_some_and(|w| w.app.id == id); if let Some(app) = self.home.app(&id).cloned() { let mut f = Fly::at(r); f.go(r.shift(0.0, -self.h * 1.15), [Spring::new(0.42, 1.0); 2]); f.toss([0.0, v[1].min(-900.0)]); self.flown.push(Gone { app, r: f, wait: 0.0 }); } if mine { self.front = None; }
                    // (what lies beside it closes up: from the right if there is something, else from the left)
                    self.thrown.0 = usize::MAX; let right = i as f32 >= self.card.goal() - 0.4 && i < self.recent.len(); if !right { self.card.shift([-1.0]); } self.gap.0 = i; self.gap.1 = right; self.gap.2.snap(if right { 1.0 } else { -1.0 }); self.gap.2.set(0.0); self.card.set(self.card.goal().round().clamp(0.0, self.recent.len().saturating_sub(1) as f32)); self.card.moving = true; feel("light"); self.host.go("close", &id); if self.recent.is_empty() { if mine { self.host.go("home", ""); } self.deal(false); self.arrives(); } } else { self.thrown.1.v[0] = v[1]; self.thrown.1.to = [0.0]; self.thrown.1.moving = true; } }
            Grab::Part => if v[1] < -300.0 || dy < -self.h * 0.16 { self.part(); self.lock.moving = true; } else { self.lock.set(0.0); self.lock.moving = true; },
            Grab::Unlock => { let code = self.host.sys().code && !self.known; if self.pad.goal() > 0.5 { let on = self.pad.val() > 0.7 && v[1] < 500.0; self.pad.moving = true; self.pad.set(on as u8 as f32); if !on { self.typed.clear(); self.sos = None; self.after = After::Nothing; } } else if v[1] < -350.0 || dy < -self.h * 0.22 { if code { self.typed.clear(); self.pad.set(1.0); self.pad.moving = true; } else { self.unlock(); self.lock.v[0] = v[1] / self.h; } } else { self.lock.set(1.0); self.lock.moving = true; self.pad.set(0.0); self.pad.moving = true; } self.stale = true; }
            Grab::None => {}
        }
    }
    /// The app at the finger lies down again where it was.
    fn lands(&mut self, v: [f32; 2]) { self.peek.set(0.0); let full = self.full(); if let Some(w) = &mut self.front { w.r.go(full, fly::OPEN); w.r.soft([full.cx(), full.h], false, full, 0.6); if self.lifted && v != [0.0; 2] { w.r.toss(v); } } }
    fn cancel(&mut self) { self.let_go(); match std::mem::replace(&mut self.grab, Grab::None) { Grab::Inside(o) => self.pans[o as usize].cancel(), Grab::Own => self.own_ui().cancel(), Grab::Deck => if let Some(d) = &mut self.deck { d.pan.cancel(); }, Grab::Pop => { self.pop.held = false; self.pop.dy.set(0.0); } Grab::Pad => self.pad_ui.cancel(), Grab::Unlock => { self.pad.set(self.pad.val().round()); self.pad.moving = true; self.lock.set(1.0); self.lock.moving = true; } Grab::Miria => self.miria_ui.cancel(), Grab::Note(i) => { self.notes.press(i, false); self.notes.release(i, 0.0, self.w); } Grab::Over(o, _) => { let on = self.open(o) > 0.5; self.pulled = None; self.show(o, on); self.an(o).moving = true; } Grab::Page(_) => { let a = self.home.at.val().round(); self.home.at.set(a); self.home.at.moving = true; } Grab::Bar | Grab::Slide => { self.home.loose(0.0); if self.cards.goal() < 0.5 { self.lands([0.0; 2]); } } Grab::Throw(_) => self.thrown.1.set(0.0), Grab::Cards(_) => { let a = self.card.val().round().clamp(0.0, self.recent.len().saturating_sub(1) as f32); self.card.set(a); self.card.moving = true; } Grab::Loud => self.stretch.set(0.0), Grab::Back(_) => self.back.set(0.0), Grab::Turn(_) => self.turn.set(0.0), Grab::Lift => { self.home.held = None; self.home.settle(); } Grab::Glide => self.home.glide.release(0.0), Grab::Shelf => self.shelf_at.release(0.0), Grab::List => self.notes.scroll.release(0.0), Grab::Power(i) => self.bars[i].set(0.0), _ => {} } }
    fn tap(&mut self, a: Option<crate::home::At>, x: f32, y: f32) {
        if y < EDGE && x < 120.0 && !self.locked && !self.host.sys().cast.is_empty() { return self.host.go("cast", "ask"); }
        if self.locked { return self.lock_tap(x, y); } if self.cards.goal() > 0.5 { if !self.recent.is_empty() && self.broom().inset(-6.0).has(x, y) { return self.sweep(); } match (0..self.recent.len()).rev().find(|i| self.card_rect(*i).has(x, y)) { Some(i) => self.pick(i), None => { self.go_home([0.0; 2]); self.arrive.snap(0.4); self.arrive.set(1.0); } } return; } if self.front.is_some() || self.top().is_some() || y < EDGE && !self.home.edit || y > self.h - BAR { return; }
        if self.shelf.goal() > 0.5 { let got = self.shelf_spots().into_iter().find(|s| s.1.has(x, y)); if let Some((k, _)) = got { let (w, h) = crate::widgets::cells(&k); self.home.add(Thing::Widget(k, w, h)); feel("heavy"); self.keep(); } self.shelf.set(0.0); return; }
        if self.home.edit { if self.edit_bar(0).inset(-6.0).has(x, y) { self.shelf_at.jump(0.0); self.shelf.set(1.0); return; } if a.is_none() { self.home.edit = false; self.keep(); } return; } let p = self.home.now();
        if p == 0 { if y > 62.0 - self.home.glide.at && y < 104.0 - self.home.glide.at { self.show(Over::Search, true); } else if let Some((k, r)) = self.home.left_spots().into_iter().find(|s| s.1.has(x, y)) { let id = crate::widgets::app(&k).to_string(); self.launch_from(&id, r, Some(&k)); } return; }
        if p + 1 == self.home.count() { if y < 106.0 { return self.show(Over::Drawer, true); } let v = self.home.gallery_spots(); if let Some((r, i, k)) = v.iter().rev().find(|s| s.0.has(x, y)) { let kind = *k; let many = self.home.apps.iter().filter(|a| a.kind == kind).count() > 4; match i { Some(i) if !(many && r.w < 40.0) => { let id = self.home.apps[*i].id.clone(); self.launch_from(&id, *r, None); } _ => { let b = v.iter().find(|s| s.1.is_none() && s.2 == kind).map_or(*r, |s| s.0); let ids = self.home.apps.iter().filter(|a| a.kind == kind).map(|a| a.id.clone()).collect(); self.unfold(t(crate::apps::KINDS.iter().find(|q| q.0 == kind).map_or("", |q| q.1)), ids, b); } } } return; }
        let Some(a) = a else { return }; let Some(r) = self.home.face(a) else { return }; let what = self.home.spot(a).map(|s| s.what.clone());
        match what { Some(Thing::App(id)) => self.launch(&id), Some(Thing::Widget(k, ..)) => { let id = crate::widgets::app(&k).to_string(); self.launch_from(&id, r, Some(&k)); } Some(Thing::Folder { name, apps, big }) => { if big { if let Some(k) = (0..if apps.len() > 4 { 3 } else { apps.len() }).find(|k| crate::home::big_cell(r, *k).inset(-3.0).has(x, y)) { return self.launch(&apps[k].clone()); } } self.unfold(name, apps, r); } None => {} }
    }
    fn launch_from(&mut self, id: &str, r: Rect, seed: Option<&str>) { self.launch(id); let full = self.full(); if let Some(w) = &mut self.front { if w.app.id == id && w.t.val() < 0.02 { let to = w.r.goal(); w.r.jump(r); w.r.go(to, fly::OPEN); w.r.soft([r.cx(), r.cy()], false, full, 1.0); w.seed = seed.map(|s| (s.to_string(), r.w)); } } }
    fn unfold(&mut self, name: String, apps: Vec<String>, r: Rect) { feel("light"); self.fold = Some((name, apps, r)); self.pans[Over::Folder as usize].ui.root = None; self.show(Over::Folder, true); }
    fn fold_box(&self) -> Rect { let p = &self.pans[Over::Folder as usize]; p.r }
    /// The thing at the finger goes between the others, to another page, or into the dock.
    fn reorder(&mut self, x: f32, y: f32) {
        let Some(a) = self.home.held else { return }; let p = self.home.now().wrapping_sub(1); let small = self.home.spot(a).is_some_and(|s| matches!(s.what, Thing::App(_) | Thing::Folder { big: false, .. })); let dock = self.home.grid.dock_box().has(x, y);
        let to = if dock { if small && (a.0 == DOCK || self.home.dock.len() < 4) { DOCK } else { return } } else if p < self.home.pages.len() { p } else { return };
        let spot = |s: &mut Self, a: crate::home::At| if a.0 == DOCK { s.home.dock.remove(a.1) } else { s.home.pages[a.0].remove(a.1) };
        let near = |s: &Self| -> usize { let n = if to == DOCK { s.home.dock.len() } else { s.home.pages[to].len() }; (0..n).filter(|i| Some((to, *i)) != s.home.held).find(|i| s.home.face((to, *i)).is_some_and(|r| r.inset(r.w * 0.12).has(x, y))).unwrap_or(usize::MAX) };
        if to != a.0 { let s = spot(self, a); let v = if to == DOCK { &mut self.home.dock } else { &mut self.home.pages[to] }; v.push(s); let i = v.len() - 1; self.home.held = Some((to, i)); self.home.settle(); return; }
        let i = near(self); if i != usize::MAX && self.now - self.edge > 0.16 { let s = spot(self, a); let v = if to == DOCK { &mut self.home.dock } else { &mut self.home.pages[to] }; let i = i.min(v.len()); v.insert(i, s); self.home.held = Some((to, i)); self.home.settle(); self.edge = self.now; feel("light"); }
    }
    /// The two buttons above while things are being arranged: something new, and done.
    /// The home screen is being arranged: “+” and “Done” stand where the clock is otherwise.
    pub fn edits(&self) -> bool { self.home.edit && self.front.is_none() && !self.locked }
    fn edit_bar(&self, i: usize) -> Rect { if i == 0 { rect(20.0, 14.0, 62.0, 36.0) } else { rect(self.w - 20.0 - 80.0, 14.0, 80.0, 36.0) } }
    fn shelf_spots(&self) -> Vec<(String, Rect)> { let v: Vec<String> = crate::widgets::ALL.iter().filter(|w| self.home.app(w.2).is_some()).map(|w| w.0.to_string()).collect(); crate::home::flow(&v, self.w, 128.0 - self.shelf_at.at) }
    fn keep(&mut self) { let s = self.home.save(); self.host.go("layout", &s); }
    fn knob(&self, i: usize) -> Rect { crate::face::knob(i, self.w, self.h) }
    fn lock_tap(&mut self, x: f32, y: f32) { if self.pad.goal() > 0.5 || self.visit.is_some() { return; } if self.notes.open() && y < self.notes.area.y { return self.notes.part(false); } let Some(i) = (0..2).find(|i| self.knob(*i).inset(-10.0).has(x, y)) else { return }; let what = self.host.sys().look.knobs[i].clone(); if what.is_empty() { return; } feel("medium"); match what.as_str() { "torch" => if self.host.sys().torch_there { self.does(Msg::Flip("torch")); }, "camera" => self.host.go("camera", "locked"), id => { if self.host.sys().code && !self.known { self.typed.clear(); self.after = After::Open(id.into()); self.pad.set(1.0); } else { self.late_open = Some(id.into()); self.unlock(); } } } }
    fn power_bar(&self, i: usize) -> Rect { rect(38.0, self.h * 0.095 + i as f32 * 92.0, self.w - 76.0, 72.0) }

    /// Something is done on a page behind the settings.
    fn deeper(&mut self, b: &str) {
        self.stale = true; let (what, x) = b.split_once(' ').unwrap_or((b, "")); match what {
            "sure" => self.twice = x.into(),
            // (the code is asked for on the page that also makes one)
            "do" if matches!(x, "code" | "finger" | "face" | "nocode") => self.guard(x), "do" if matches!(x, "sim" | "simnew" | "simlock 1" | "simlock 0") => { crate::deep::flip(&mut self.host.sys_mut().deep, x); self.about_sim(match x { "simlock 1" => "simon", "simlock 0" => "simoff", x => x }); }
            "do" => { self.twice.clear(); crate::deep::flip(&mut self.host.sys_mut().deep, x); self.host.go("deep", b);  }
            "send" => { let v = self.wrote.remove(x).unwrap_or_default(); self.set_ui.get_mut().ui.focus = 0; let j = format!("do {x} {}", v.trim()); self.host.go("deep", &j); }
            _ => {}
        }
    }
    /// About the PIN of the SIM card.
    fn about_sim(&mut self, what: &str) { let _l = gfx::Letters::round(true); if self.locked || self.setup.is_some() { return; } let s = self.host.sys_mut(); s.sim_said.clear(); if what != "sim" { s.sim_left = 0; } self.setup = Some(Box::new(Setup::about_sim(self.theme, &tongue::which(), what))); self.stale = true; }
    /// A new code, no code, or a finger: first the one that there is has to be known.
    fn guard(&mut self, what: &str) { let _l = gfx::Letters::round(true); if self.locked || self.setup.is_some() { return; } let s = Setup::guard(self.theme, &tongue::which(), what, self.host.sys()); self.setup = Some(Box::new(s)); self.stale = true; }
    fn take(&mut self) { let mut m = vec![]; for p in &mut self.pans { m.extend(p.take()); } if let Some(d) = &mut self.deck { m.extend(d.pan.take()); } m.extend(self.pad_ui.take()); m.extend(self.set_ui.get_mut().take()); if let Some(p) = self.shop.pans.get_mut().last_mut() { m.extend(p.take()); } m.extend(self.miria_ui.take()); for m in m { self.does(m); } }
    pub fn does(&mut self, m: Msg) {
        self.stale = true; match m {
            Msg::Launch(id) => self.launch(&id), Msg::Find(s) => self.words = s, Msg::Miria(s) => { if self.miria.goal() < 0.5 { self.miria.set(1.0); for o in OVERS { self.show(o, false); } self.mind.clear(); if !s.is_empty() { self.asked.clear(); return self.ask(&s); } } self.asked = s; }
            Msg::Go(a, b) if a == "miria" => match b.as_str() { "go" => { let s = std::mem::take(&mut self.asked); self.miria_ui.ui.sent(); if !s.trim().is_empty() { self.ask(s.trim()); } } "hear" => if self.mind.may(&self.host.sys().mind) { self.host.go("sound", "listen"); self.host.go("mind", "hear"); }, "enough" => self.host.go("mind", "enough"), _ => { self.host.go("mind", "quiet"); self.mind.quiet(); } }, Msg::Go(a, b) if a == "mind" => self.host.go("mind", &b), Msg::Go(a, b) if a == "site" => { self.host.go("file", &b); self.hush(); }
            Msg::Flip(k) => { feel("medium"); let s = self.host.sys_mut(); let b = match k { "wifi" => &mut s.wifi, "bt" => &mut s.bt, "cell" => &mut s.cell, "plane" => &mut s.plane, "torch" => &mut s.torch, "dark" => &mut s.dark, "focus" => &mut s.focus, "saver" => &mut s.saver, "turn" => &mut s.turn, "nfc" => &mut s.nfc, "petal" => &mut s.petal, "night" => &mut s.night, _ => return }; *b = !*b; let v = *b as u8 as f64; self.host.set(k, v); }
            Msg::Num(k, v) => { let s = self.host.sys_mut(); if k == "light" { s.light = v as f32 } else { s.volume = v as f32 } self.host.set(k, v); }
            Msg::Go(a, b) if a == "sos" => self.help(&b), Msg::Go(a, b) if a == "reply" => match b.strip_prefix("w") { Some(x) => if let Some(r) = &mut self.reply { r.2 = x.into(); }, None => self.answered(), }, Msg::Media(k) => self.host.go("media", k), Msg::Go(a, b) if a == "power" => { let _ = b; for o in OVERS { self.show(o, false); } self.power.set(1.0); } Msg::Go(a, b) if a == "offer" => { if !b.starts_with('=') { self.show(Over::Pack, false); } if b == "yes" && !self.host.sys().offer.who.is_empty() { feel("success"); } self.host.go("offer", &b); } Msg::Go(a, b) if a == "pack" => { self.host.sys_mut().pack.state = "goes".into(); self.stale = true; self.host.go("pack", &b); } Msg::Go(a, b) if a == "page" => self.page(&b), Msg::Go(a, b) if a == "settings" && matches!(b.as_str(), "myastra" | "petal" | "astraid") || a == "file" && b.starts_with("page:") => { for o in OVERS { self.show(o, false); } self.page(b.trim_start_matches("page:")); }
            Msg::Go(a, b) if a == "deep" => self.deeper(&b), Msg::Write(k, v) => { self.wrote.insert(k, v); } Msg::Slide(k, v) => { let x = format!("{k} {v:.4}"); crate::deep::flip(&mut self.host.sys_mut().deep, &x); self.host.go("deep", &format!("do {x}")); }
            Msg::Go(a, b) if a == "shop" => self.shop(&b), Msg::Go(a, b) if a == "shop out" => self.host.go("shop", &b), Msg::Shop(s) => { let now = self.now as f64; self.shop.write(s, now); }
            Msg::Go(a, b) if a == "me" => if b == "sure" { self.sure = true; } else { self.host.go("me", &b); self.page("settings"); }, Msg::Go(a, b) if a == "beside" => { if self.on(Over::Drop) && (b.starts_with("no ") || b.starts_with("open ") || b.starts_with("stop ")) { self.show(Over::Drop, false); } self.host.go("beside", &b); }
            Msg::Go(a, b) if a == "word" => { let id = b.split(' ').next().unwrap_or("").to_string(); if self.locked { self.launch(&id); } else { self.host.go("word", &b); self.start_only(&id); } }
            Msg::Go(a, b) if a == "rom" => { self.host.go("rom", &b); if b.starts_with("wait") { self.page("update"); } }, Msg::Go(a, b) => { self.host.go(&a, &b); for o in OVERS { self.show(o, false); } }
            Msg::Enter => { let w = self.words.trim().to_lowercase(); if w.is_empty() { return; } let id = self.home.apps.iter().find(|a| a.name.to_lowercase().starts_with(&w)).map(|a| a.id.clone()); match id { Some(id) => self.launch(&id), None => { self.host.go("web", &w); for o in OVERS { self.show(o, false); } } } }
            // (who calls and what rings may be seen without the code)
            Msg::OpenNote(id) if self.locked && self.notes.cards.iter().any(|c| c.note.id == id && c.note.rings) => self.host.go("note", &id.to_string()),
            Msg::OpenNote(id) => { if self.locked { if self.host.sys().code && !self.known { self.pad.set(1.0); return; } self.unlock(); } let app = self.notes.cards.iter().find(|c| c.note.id == id).map(|c| c.note.app.clone()); self.host.go("note", &id.to_string()); if let Some(a) = app { self.launch(&a); } self.fresh(); }
            Msg::DropNote(id) => { self.host.go("drop", &id.to_string()); self.fresh(); } Msg::ClearNotes => { self.host.go("clear", ""); self.fresh(); }
            Msg::Digit(d) => { let n = self.digits(); if self.host.sys().hold > 0 { self.wrong.kick(400.0); } else if self.typed.len() < n { self.typed.push(d); if self.typed.len() == n { if let Some(y) = self.host.code(&self.typed.clone()) { self.answer(y); } } } } Msg::Erase => { self.typed.pop(); } Msg::Cancel if self.on(Over::Reply) => self.show(Over::Reply, false), Msg::Cancel if self.on(Over::Pack) => { self.show(Over::Pack, false); self.unasked(); } Msg::Cancel if self.on(Over::Drop) => { self.refuse(); self.show(Over::Drop, false); } Msg::Cancel => { self.typed.clear(); self.sos = None; self.pad.set(0.0); }
            Msg::PowerOff => self.host.go("off", ""), Msg::Restart => self.host.go("restart", ""), Msg::Lock => self.sleep(true), Msg::Torch => self.does(Msg::Flip("torch")), Msg::Page(_) | Msg::Setup(_) => {}
        }
    }
    /// Miria is asked; what she wants of the phone is done at once.
    fn ask(&mut self, s: &str) { let y = self.host.sys().clone(); let l = self.mind.say(s, &y, &self.home.apps); self.stale = true; for m in l { let goes = matches!(&m, Msg::Launch(_) | Msg::Lock) || matches!(&m, Msg::Go(a, _) if matches!(a.as_str(), "web" | "power")); self.does(m); if goes { self.hush(); } } }
    /// She goes, and nobody listens any more.
    fn hush(&mut self) { self.miria.set(0.0); if self.mind.st == crate::miria::St::Hears { self.host.go("mind", "quiet"); } self.mind.quiet(); }
    /// The microphone has heard enough: the file with it, or nothing.
    pub fn heard(&mut self, wav: &str) { if self.mind.st == crate::miria::St::Hears { let m = self.host.sys().mind.clone(); if !wav.is_empty() { self.host.go("sound", "done"); } self.mind.heard(wav, &m); self.stale = true; } }
    pub fn looked(&mut self, page: String) { self.mind.looked(page); }
    /// What came of it, when it is known only later: whom she was to call has a number, or is not in the contacts; or it did not work.
    pub fn says(&mut self, what: &str, of: &str) { self.mind.answer(match what { "call" => tongue::tf("Here is the number of {}.", of), "nobody" => tongue::tf("I found no {} in your contacts.", of), _ => tongue::t("Something went wrong. Try again.") }); self.stale = true; }
    /// Panels whose first picture is still to be made: their letters, their icons, what the card has to learn for them. It is made while
    /// nothing moves, where nobody sees it, so that the first pull is as smooth as the tenth. false: not now, or there is none left.
    pub fn ahead(&mut self, c: &mut Rec) -> bool {
        const ALL: [Over; 4] = [Over::Notes, Over::Control, Over::Search, Over::Drawer];
        if !self.cold() || self.pulled.is_some() || !matches!(self.grab, Grab::None) || self.top().is_some() { return false; }
        let Some(o) = ALL.into_iter().find(|o| self.cold & (1 << *o as u8) != 0) else { return false }; self.cold &= !(1 << o as u8); let was = std::mem::replace(&mut self.over[o as usize], Anim::at(1.0)); let tiles = (o == Over::Control).then(|| std::mem::replace(&mut self.tiles, Anim::at(1.0)));
        self.build(); self.draw(c); self.over[o as usize] = was; if let Some(t) = tiles { self.tiles = t; } if matches!(o, Over::Search | Over::Drawer | Over::Control) { let p = &mut self.pans[o as usize].ui; p.root = None; p.focus = 0; } self.build(); self.stale = true; true
    }
    /// There is one, and this is a moment for it.
    pub fn cold(&self) -> bool { self.cold != 0 && !self.locked && self.setup.is_none() && self.awake.goal() > 0.5 }
    /// Something came that a page shows.
    pub fn renew(&mut self) { self.stale = true; }
    /// The notices, as they are now.
    pub fn fresh(&mut self) { if let Some(s) = &mut self.setup { s.stale = true; } let mut n = self.host.notes(); self.home.marks.clear(); for x in n.iter().filter(|x| x.mark > 0) { *self.home.marks.entry(x.app.clone()).or_insert(0) += x.mark; } if self.locked && !self.known && self.host.sys().code { crate::notes::shut(&mut n, &self.home.apps); } if self.locked { for x in n.iter_mut().filter(|x| !x.rings) { x.acts.clear(); } } let free = !self.locked && !self.new_here() && !self.on(Over::Notes) && self.awake.goal() > 0.5; self.pop.see(&n, free, self.w); self.notes.set(n, &self.home.apps); self.cold |= 1 << Over::Notes as u8; self.stale = true; self.dropped(); }

    /// What does not come to rest, for the log: a phone that draws while nothing moves gets warm.
    pub fn why(&mut self) -> String { let mut v: Vec<&str> = vec![]; let mut n = |b: bool, s: &'static str| if b { v.push(s) };
        n(self.setup.is_some(), "setup"); n(self.miria.goal() > 0.5 || self.miria.val() > 0.01, "miria"); n(self.held.iter().any(Option::is_some), "button"); n(self.grab != Grab::None, "grab"); n(self.quick.as_mut().is_some_and(|q| q.tick(0.0)), "quick"); n(self.shot.on(), "shot"); n(self.bye.is_some(), "bye"); n(self.hud_left > 0.0, "hud_left"); n(self.charge.tick(0.0), "charge");
        n(self.swap.tick(0.0) || self.past.is_some(), "wall"); n(self.home.edit, "edit"); n(self.home.tick(0.0), "home"); n(self.notes.tick(0.0), "notes"); n(self.pop.tick(0.0), "pop"); for (a, s) in [(&mut self.cards, "cards"), (&mut self.card, "card"), (&mut self.thrown.1, "thrown"), (&mut self.lock, "lock"), (&mut self.pad, "pad"), (&mut self.wrong, "wrong"), (&mut self.awake, "awake"), (&mut self.arrive, "arrive"), (&mut self.power, "power"), (&mut self.hud, "hud"), (&mut self.back, "back"), (&mut self.shelf, "shelf"), (&mut self.gone, "gone"), (&mut self.peek, "peek"), (&mut self.gap.2, "gap"), (&mut self.haze, "haze"), (&mut self.level, "level"), (&mut self.stretch, "stretch")] { n(a.tick(0.0), s); }
        n(self.lift.tick(0.0), "lift"); n(self.room.tick(0.0), "room"); n(self.turn.tick(0.0), "turn"); let seen = !self.locked && self.awake.goal() > 0.5; n(seen && self.mine() && !self.in_shop() && self.set_ui.get_mut().ui.tick(0.0), "page"); n(seen && self.in_shop() && self.own_ui().ui.tick(0.0), "market"); n(self.bars.iter_mut().chain(&mut self.over).any(|a| a.tick(0.0)), "over"); n(!self.leaving.is_empty(), "leaving"); n(!self.flown.is_empty(), "flown"); n(self.order_at < f32::MAX, "order"); if let Some(f) = &mut self.front { n(f.r.tick(0.0) || f.t.tick(0.0), "front"); } for (i, p) in self.pans.iter_mut().enumerate() { if i != Over::Notes as usize && self.over[i].val() > 0.01 && p.ui.tick(0.0) { v.push(["pan 0", "pan 1", "pan 2", "pan 3", "pan 4", "pan 5", "pan 6", "pan 7", "pan 8"][i.min(8)]); } } v.join(", ") }
    pub fn tick(&mut self, dt: f32) -> bool {
        let _l = gfx::Letters::round(true); self.now += dt; let mut m = false; if let Some((id, at)) = self.again.clone() { m = true; if self.front.is_some() || self.locked { self.again = None; } else if self.now - at > 0.9 && !self.leaving.iter().any(|l| l.r.moving()) { self.came(&id); } } if self.host.poll() { if self.home.news(self.host.apps()) { if self.in_shop() { feel("success"); } self.keep(); if let Some(id) = self.late.take_if(|i| self.home.app(i).is_some()) { self.came(&id); } } self.fresh(); }
        if let Some(s) = &mut self.setup { m |= s.tick(dt, self.w, self.h, &mut *self.host); let there = s.done && s.leave_began(); if there { self.home.arrive(); self.arrive.snap(0.0); self.arrive.set(1.0); } if s.gone() { self.setup = None; m = true; } }
        // a card that is shut asks for its number once, as soon as the home screen is there
        if !self.carded && matches!(self.host.sys().sim.as_str(), "pin" | "puk") && !self.locked && self.lock.val() < 0.01 && self.setup.is_none() && self.front.is_none() && self.top().is_none() && self.awake.goal() > 0.5 { self.carded = true; self.about_sim("sim"); } else if self.carded && self.setup.is_none() && self.host.sys().sim == "ready" { self.carded = false; }
        let looks = self.mine() && !self.in_shop() && self.page == "petal" && !self.locked && self.awake.goal() > 0.5; if looks != self.looks { self.looks = looks; self.host.go("beside", if looks { "see 1" } else { "see 0" }); }
        if self.miria.goal() > 0.5 { let (new, want, heard) = self.mind.tick(); self.stale |= new; if let Some(q) = want { self.host.go("mind", &format!("look {q}")); } if let Some(s) = heard { self.ask(&s); } m |= self.mind.st != crate::miria::St::Idle; }
        // buttons that are held
        if let Some(s) = self.held[Button::Power as usize] { if self.now - s >= 3.0 { self.held[0] = None; if self.awake.goal() > 0.5 { self.hold(self.held[Button::Down as usize].is_some()); } } m = true; }
        if self.grab == Grab::Wait { m = true; if self.now - self.begun > 0.45 && !self.locked && self.front.is_none() && self.cards.goal() < 0.5 && self.top().is_none() && self.from[1] > EDGE { let p = self.home.now(); if p > 0 && p + 1 < self.home.count() { if let Some(a) = self.press { self.hold_app(a); } else { self.home.edit = true; self.grab = Grab::None; feel("heavy"); } } } }
        if self.grab == Grab::Wait && self.locked && self.visit.is_none() && self.pad.goal() < 0.5 && self.from[1] > EDGE && self.from[1] < self.h - 120.0 { m = true; self.waits += dt.min(0.05); if self.waits > 0.5 && !(self.notes.open() && self.notes.area.has(self.from[0], self.from[1])) { self.change(); } }
        if let Some(d) = &mut self.dress { m |= d.tick(dt); if d.over() { self.high.snap(d.tall.val()); self.high.moving = true; self.dress = None; m = true; } }
        if self.locked || self.lock.val() > 0.02 { let s = self.host.sys(); let low = self.notes.top(self.w).unwrap_or(f32::MAX).min(self.h - 130.0); let to = if self.notes.open() { 1.0 } else { s.look.fits(s, self.w, self.scale, low) }; if (to - self.high.goal()).abs() > 0.002 { self.high.set(to); } m |= self.high.tick(dt); }
        if self.grab == Grab::Inside(Over::Control) && self.deck.is_none() { m = true; if self.now - self.begun > 0.42 && (self.at[0] - self.from[0]).hypot(self.at[1] - self.from[1]) < 6.0 && !self.hold_tile() { self.begun = f32::MAX; } }
        if let Grab::Note(i) = self.grab { m = true; if self.now - self.begun > 0.45 && self.notes.open() && (self.at[0] - self.from[0]).hypot(self.at[1] - self.from[1]) < 8.0 && self.notes.widen(i) { self.notes.press(i, false); self.grab = Grab::None; feel("heavy"); } }
        if self.grab == Grab::Lift { m = true; let x = self.at[0]; if x < 16.0 || x > self.w - 16.0 { if self.now - self.edge > 0.7 { self.edge = self.now; let n = self.home.now() as i32 + if x < 16.0 { -1 } else { 1 }; if n == self.home.count() as i32 - 1 && self.home.pages.last().is_some_and(|p| p.len() > 1) { self.home.pages.push(vec![]); self.home.at.set(n as f32); } else if n > 0 && n < self.home.count() as i32 - 1 { self.home.at.set(n as f32); } } } }
        // icons do not wobble behind an app, or in the dark
        if self.home.edit && (self.front.is_some() || self.locked || self.awake.goal() < 0.5) && self.grab != Grab::Lift { self.home.edit = false; self.keep(); }
        if self.deck.is_some() && !self.on(Over::Control) { self.deck = None; m = true; } if let Some(d) = &mut self.deck { m |= d.tick(dt); if d.over() { self.deck = None; } }
        if let Some(q) = &mut self.quick { m |= q.tick(dt); if q.over() { self.quick = None; } }
        m |= self.shot.tick(dt); if let Some(b) = &mut self.bye { b.1.tick(dt); m = true; /* (it did not go off: then the phone is there again) */ if self.now - b.2 > 45.0 { self.bye = None; } } if self.hud_left > 0.0 && self.grab != Grab::Loud { self.hud_left -= dt; m = true; if self.hud_left <= 0.0 { self.hud.set(0.0); } }
        while let Some(at) = self.shop.due() { self.shop(&format!("get {at}")); }
        if self.stale { self.stale = false; self.build(); }
        m |= self.live.see(self.host.sys()); let on = self.host.sys().charging; if self.charge.see(on) { feel("success"); } if self.awake.goal() > 0.5 { m |= self.charge.tick(dt); } m |= self.shelf.tick(dt) | (self.shelf.goal() > 0.5 && self.shelf_at.tick(dt) && self.shelf_at.moving);
        // the finger is on the line and may stand still: whether the picture of the app has come, whether it has slowed down
        if matches!(self.grab, Grab::Bar | Grab::Slide) { m |= !self.lifted && self.front.is_some(); let [x, y] = self.at; self.moved(x, y); }
        if self.now >= self.order_at && self.cards.goal() < 0.5 && !matches!(self.grab, Grab::Bar | Grab::Slide) { self.order_at = f32::MAX; if let Some(k) = self.front.as_ref().and_then(|f| self.recent.iter().position(|r| *r == f.app.id)) { let id = self.recent.remove(k); self.recent.push(id); } } m |= self.order_at < f32::MAX;
        self.level.set(self.loudness()); if let Some(r) = &mut self.ring { r.t += dt; m = true; if r.t >= Ring::LONG { self.ring = None; } } m |= self.peek.tick(dt) | self.gap.2.tick(dt) | self.haze.tick(dt) | self.level.tick(dt) | self.stretch.tick(dt);
        let high = self.h; self.flown.retain_mut(|g| { m = true; if g.wait > 0.0 { g.wait -= dt; return true; } g.r.tick(dt); g.r.rect().bottom() > -8.0 && g.r.moving() && g.r.rect().y < high });
        if self.swap.tick(dt) { m = true; } else if self.past.is_some() { self.past = None; m = true; } m |= self.home.tick(dt) | self.notes.tick(dt) | self.pop.tick(dt) | self.cards.tick(dt) | self.card.tick(dt) | self.thrown.1.tick(dt) | self.lock.tick(dt) | self.pad.tick(dt) | self.lamps.iter_mut().fold(false, |m, l| l.tick(dt) | m) | self.wrong.tick(dt) | self.awake.tick(dt) | self.arrive.tick(dt) | self.power.tick(dt) | self.miria.tick(dt) | self.hud.tick(dt) | self.back.tick(dt) | self.lift.tick(dt) | self.room.tick(dt) | { let was = self.turn.val(); let m = self.turn.tick(dt); /* (a page comes to rest at the edge, it does not go beyond it) */ if !matches!(self.grab, Grab::Turn(_)) && was * self.turn.val() < 0.0 { self.turn.snap(0.0); } m }; if !self.turn.moving { *self.before.get_mut() = None; } /* (a wheel that turns on a page nobody sees would keep the phone awake) */ let seen = !self.locked && self.awake.goal() > 0.5; if seen && self.mine() && !self.in_shop() { m |= self.set_ui.get_mut().ui.tick(dt); } if seen && self.in_shop() { m |= self.own_ui().ui.tick(dt); if self.shop.way.last().is_some_and(|w| w == "find") && !self.shop.rests(self.now as f64) { m = true; self.stale = true; } } for a in self.over.iter_mut().chain(&mut self.bars) { m |= a.tick(dt); } { let held = self.pulled == Some(Over::Control); let to = self.over[Over::Control as usize].to[0]; if held || to < 0.5 { self.tiles.spring = HELD; self.tiles.set(self.open(Over::Control)); } else { self.tiles.spring = LOOSE; self.tiles.set(1.0); } } m |= self.tiles.tick(dt);
        if self.notes.low && !self.locked && self.ring.is_none() && self.lock.val() <= 0.02 { self.stale = true; }
        for o in OVERS { /* (the notices draw themselves: their pane would ask for a picture for ever) */ if o != Over::Notes && self.open(o) > 0.01 { m |= self.pans[o as usize].ui.tick(dt); } } if self.pad.val() > 0.01 { m |= self.pad_ui.ui.tick(dt); } if self.miria.val() > 0.01 { self.miria_ui.ui.tick(dt); m = true; }
        if self.cards.goal() > 0.5 { if let Some(k) = self.front.as_ref().and_then(|f| self.recent.iter().position(|r| *r == f.app.id)) { let now = self.dealt(k); let was = std::mem::replace(&mut self.seat, now); if let Some(w) = &mut self.front { w.r.along(was, now); } } } let full = self.full(); let free = !self.lifted && !matches!(self.grab, Grab::Slide) || !matches!(self.grab, Grab::Bar | Grab::Slide); if let Some(w) = &mut self.front { m |= w.r.tick(dt) | w.t.tick(dt); /* (from the first moment in which nobody sees a difference the app itself is there, and takes the finger) */ if free && self.cards.goal() < 0.5 && w.r.goal() == full && w.r.moving() && w.r.near(full, 0.7) { w.r.jump(full); w.t.snap(1.0); } let there = !w.r.moving() && !w.t.moving && !(w.app.id == "market" || w.app.id == "settings" && !self.deep) && self.host.ready(&w.app.id) && free && self.cards.goal() < 0.5; if !w.r.moving() && free { self.aside = false; } if there { self.gone.set(1.0); } else { self.gone.snap(0.0); } m |= self.gone.tick(dt); }
        let mut hits = vec![]; for i in 0..self.leaving.len() { let to = if self.leaving[i].shut { self.seat_of(&self.leaving[i]) } else { None }; let w = &mut self.leaving[i]; w.lost = w.shut && to.is_none(); if let (Some(a), Some(b)) = (w.seat, to) { /* (its icon goes aside with the page: so does it, at once and not behind it) */ if a != b { w.r.along(a, b); } } w.seat = to; if w.shut { /* (without an icon that is seen it gets smaller in the middle and fades: nothing stays behind) */ if w.lost { w.t.set_with(0.0, Spring::new(0.26, 1.0)); } w.r.aim(to.unwrap_or(rect(self.w * 0.2, self.h * 0.2, self.w * 0.6, self.h * 0.6))); } m |= w.r.tick(dt) | w.t.tick(dt); /* (it has landed: those beside it feel it) */ if w.shut && !w.lost && !w.there { if let Some(q) = to.filter(|q| { let c = w.r.rect(); (c.cx() - q.cx()).hypot(c.cy() - q.cy()) < 14.0 && c.w < q.w * 1.5 }) { w.there = true; let v = w.r.c.v[0].hypot(w.r.c.v[1]); hits.push((q, (v / 900.0).clamp(0.35, 1.0))); } } if w.there { w.lain += dt; } } for (q, k) in hits { feel("soft"); self.home.felt(q, k); } /* (the icon itself is back as soon as nobody sees a difference: the end of a spring takes as long as all of it) */ let busy = self.front.is_some(); self.leaving.retain(|w| if w.shut && w.lost { w.t.val() > 0.01 } else if w.shut { let near = w.seat.is_some_and(|q| w.r.near(q, if busy { 3.0 } else { 0.9 })); !(near || w.there && w.lain > if busy { 0.22 } else { 0.7 }) && (w.r.moving() || w.t.moving) } else { w.r.moving() }); if self.notes.cards.is_empty() && self.open(Over::Notes) > 0.0 { m |= false; }
        // (several may be on their way at once: one goes home while the next one comes already, and none of their icons is there twice)
        let (gone, seed): (Vec<_>, Vec<_>) = self.leaving.iter().chain(self.front.as_ref()).partition(|w| w.seed.is_none()); self.home.gone = gone.iter().map(|w| w.app.id.clone()).collect(); self.home.seed = seed.iter().filter_map(|w| w.seed.as_ref()).map(|s| s.0.clone()).collect();
        // (behind an app, behind the cards and behind what is held up everything is seen through milk, and it clears up softly, but soon enough to touch the next icon)
        let mist = (self.front.is_some() || self.cards.goal() > 0.5 || self.peek.goal() > 0.5) as u8 as f32; if self.haze.goal() != mist { self.haze.set_with(mist, if mist > 0.5 { Spring::new(0.32, 1.0) } else { Spring::new(0.44, 1.0) }); m = true; } self.home.mist = self.haze.val().clamp(0.0, 1.0); { let (to, goes) = self.line_goal(); let how = if goes { Spring::new(0.13, 1.0) } else { Spring::new(0.46, 0.88) }; self.line.go_with(to, how); m |= self.line.tick(dt); } self.felt(); m
    }
    /// The views say anew what there is.
    fn build(&mut self) {
        let _l = gfx::Letters::round(true); let s = self.host.sys().clone(); if s.dark != self.theme.dark { self.theme.dark = s.dark; } let full = self.full(); let (w, h) = (self.w, self.h); let dark = Theme { dark: true, ..self.theme }; for p in self.pans.iter_mut().chain([&mut self.pad_ui, &mut self.miria_ui]) { p.ui.retheme(dark); }
        let fresh = |p: &Pan| p.ui.root.is_none(); if self.on(Over::Control) { let p = &mut self.pans[Over::Control as usize]; let f = fresh(p); p.view(full, f, |a| ui::scroll(panel::control(&s, h, a)).fill()); if let Some(d) = self.deck.as_mut().filter(|d| d.there()) { d.build(&s); } }
        if self.on(Over::Search) { let files = if self.words.trim().is_empty() { vec![] } else { let mut v = crate::pages::found(self.words.trim()); v.extend(self.host.find(self.words.trim())); v }; let p = &mut self.pans[Over::Search as usize]; let f = fresh(p); let (ws, ap, rc) = (&self.words, &self.home.apps, &self.recent); p.view(full, f, |a| panel::search(ws, ap, &files, rc, h, a)); }
        if self.on(Over::Drawer) { let p = &mut self.pans[Over::Drawer as usize]; let f = fresh(p); let (ws, ap) = (&self.words, &self.home.apps); p.view(rect(0.0, 52.0, w, h - 52.0), f, |a| panel::drawer(ws, ap, a)); }
        if !self.deep && self.recent.iter().any(|r| r == "settings") { let p = self.set_ui.get_mut(); p.ui.retheme(Theme { phone: Some(lit(false)), ..self.theme }); let f = fresh(p); let n = self.page.as_str(); let sure = self.sure; let r = rect(0.0, 0.0, w, if p.ui.focus != 0 { h - s.keys } else { h }); let (wrote, twice, dark) = (&self.wrote, self.twice.as_str(), self.theme.dark); p.view(r, f, |a| match n { n if n.starts_with("x>") => crate::deep::view(&s.deep, n, dark, h, wrote, twice, a), "update" => crate::pages::update(&s, w, h, a), "wait" => crate::pages::wait(&s, h, a), "before" => crate::pages::before(&s, h, a), "drivers" => crate::pages::drivers(&s, h, a), "leave" => crate::pages::leave(&s, h, a), "myastra" => crate::mine::myastra(&s, h, a), "petal" => crate::mine::petal(&s, h, a), "miria" => crate::miria::page(&s, h, a), "astraid" => crate::mine::astraid(&s, h, sure, a), _ => crate::pages::settings(&s, h, wrote.get(crate::pages::FIND).map_or("", |x| x.as_str()), a) }); }
        if self.recent.iter().any(|r| r == "market") { let (shop, theme, now) = (&self.shop, self.theme, self.now as f64); let mut l = shop.pans.borrow_mut(); let p = l.last_mut().unwrap(); p.ui.retheme(Theme { phone: Some(lit(true)), ..theme }); let f = fresh(p); p.view(full, f, |a| shop.view(&s, now, w, h, a)); drop(l); for x in self.shop.wants() { self.host.go("shop", &x); } }
        if self.on(Over::Reply) { if let Some((n, _, words)) = &self.reply { let p = &mut self.pans[Over::Reply as usize]; let f = fresh(p); let ic = self.home.app(&n.app).map_or("app", |a| a.icon.as_str()); p.view(full, f, |a| panel::reply(n, ic, words, s.keys, a)); } }
        if self.on(Over::Pack) { let p = &mut self.pans[Over::Pack as usize]; let f = fresh(p); p.view(full, f, |a| if s.offer.title.is_empty() { panel::pack(&s.pack, a) } else { panel::offer(&s.offer, a) }); }
        if self.on(Over::Drop) { if let Some(d) = s.beside.drops.iter().find(|d| d.x == self.drop) { let p = &mut self.pans[Over::Drop as usize]; let f = fresh(p); p.view(full, f, |a| crate::mine::sheet(d, a)); } }
        if let Some((n, ids, _)) = &self.fold { if self.on(Over::Folder) { let v: Vec<&App> = ids.iter().filter_map(|i| self.home.apps.iter().find(|a| a.id == *i)).collect(); let ww = w - 56.0; let hh = 58.0 + ww; let p = &mut self.pans[Over::Folder as usize]; let f = fresh(p); p.view(rect(28.0, ((h - hh) * 0.44).max(60.0), ww, hh.min(h - 120.0)), f, |a| panel::folder(n, &v, ww, a)); } }
        if self.locked { let (n, long) = (self.typed.len(), self.digits()); let word = match s.hold { 0 => t(if s.finger { "Touch the sensor or enter the code" } else if s.face { "Look at the phone or enter the code" } else { "Enter the code" }), n if n > 90 => tongue::tf("Try again in {} minutes", &n.div_ceil(60).to_string()), n => tongue::tf("Try again in {} seconds", &n.to_string()) }; let f = fresh(&self.pad_ui); let (sos, bad) = (self.sos.clone(), self.unhelped); let top = match s.spot(w, h).filter(|_| s.finger) { Some([_, y, z]) => (y - z / 2.0 - PAD - 14.0).clamp(96.0, h * 0.2), None => h * 0.2 }; self.pad_ui.view(rect(20.0, if sos.is_some() { h * 0.12 } else { top }, w - 40.0, if sos.is_some() { h * 0.8 } else { h * 0.7 }), f, |a| match &sos { Some(_) if self.aided => panel::aid(&s.aid, h * 0.62, a), Some(x) => panel::help(x, &s.sos, bad, !s.aid.is_empty(), a), None => panel::code(n, long, &word, s.phone_there, a) }); }
        if self.miria.goal() > 0.5 { let said = self.asked.clone(); let f = fresh(&self.miria_ui); let low = if s.keys > 0.0 { h - s.keys - 12.0 } else { h - 34.0 }; let top = 96.0; let mind = &self.mind; self.miria_ui.view(rect(14.0, top, w - 28.0, low - top), f, |a| crate::miria::view(mind, &said, &s.mind, (low - top - 74.0).min(h * 0.62), a)); }
        // (on a lock that is just going away they stay the pile that they were)
        if (self.locked || self.lock.val() > 0.02 || self.ring.is_some()) && !self.on(Over::Notes) { let low = match s.spot(w, h).filter(|_| s.finger) { Some([_, y, z]) => (y - z / 2.0 - 14.0).min(h - 122.0), None => h - 122.0 }; self.notes.stand(rect(0.0, h * 0.3, w, low - h * 0.3), true); } else { self.notes.stand(rect(0.0, 176.0, w, h - 176.0 - 44.0), false); }
    }

    pub fn draw(&mut self, c: &mut Rec) {
        let _l = gfx::Letters::round(true); let s = self.host.sys().clone(); let (w, h) = (self.w, self.h); let full = self.full(); let dark = self.theme.dark; if self.awake.val() < 0.004 { c.fill(full, 0.0, black(1.0)); if self.ambient { self.dozes(c, &s, 1.0); } return; }
        if self.setup.as_ref().is_some_and(|s| s.covers()) { self.ground(c, 1.05); if let Some(m) = &mut self.setup { m.pale = self.home.pale; m.draw(c, w, h); } self.status(c, &s, 0.0, 0.0); c.fill(rect(w / 2.0 - 68.0, h - 13.0, 136.0, 5.0), 2.5, white(0.85)); let lk = self.lock.val().clamp(0.0, 1.0); if lk > 0.003 { c.with(|c| { c.fade(ramp(lk, 0.0, 0.5)); self.ground(c, 1.08); }); self.lock_draw(c, &s, lk); } return self.above(c, &s); }
        let gone = if self.front.is_some() { self.gone.val().clamp(0.0, 1.0) } else { 0.0 }; let bare = gone > 0.0;
        // what is behind steps back while something comes to the front
        /* (one that goes and one that comes together keep it down: it does not bob up between them) */ let up = 1.0 - self.front.iter().chain(&self.leaving).map(|w| 1.0 - w.t.val().clamp(0.0, 1.0)).product::<f32>(); let lk = self.lock.val().clamp(0.0, 1.0); let depth = 1.0 + 0.05 * up + 0.08 * lk;
        if !bare { self.ground(c, depth); } let dim = if self.home.pale && !bare { 0.2 } else { 0.0 };
        let fold = self.open(Over::Folder).clamp(0.0, 1.0); let draw = self.open(Over::Drawer).clamp(0.0, 1.0); let find = self.open(Over::Search).clamp(0.0, 1.0);
        let haze = self.haze.val().clamp(0.0, 1.0); /* (an app of our own fills the screen: what is below is not even drawn) */ let covered = self.front.as_ref().is_some_and(|f| !f.r.moving() && f.r.rect() == full && f.t.val() > 0.999) && self.cards.val() < 0.004 && self.peek.val() < 0.004; let hide = (fold * 0.2).max(ramp(self.open(Over::Notes).max(self.tiles.val()), 0.15, 0.95)).max(draw).max(find).max(self.cards.val()).max(ramp(lk, 0.0, 0.6)).max(covered as u8 as f32).clamp(0.0, 1.0); if hide < 0.995 && !bare { c.with(|c| { c.fade(1.0 - hide); let z = self.away(); if (z - 1.0).abs() > 0.0005 { c.zoom(z, w / 2.0, h * 0.46); } self.home.draw(c, &s, dark); }); }
        if let Some(a) = self.home.held { let l = self.lift.x; if let Some(r) = self.home.face(a) { c.with(|c| { c.shift(l[0] - r.x, l[1] - r.y); c.zoom(1.1, r.cx(), r.cy()); let off = if a.0 == DOCK { 0.0 } else { (a.0 as f32 + 1.0 - self.home.at.val()) * w }; c.shift(off, 0.0); self.home.one(c, a.0, a.1, &s, dark, f32::NAN); }); } }
        if self.home.edit && up < 0.5 { c.with(|c| { c.fade(1.0 - hide); for (i, n) in ["+".to_string(), t("Done")].iter().enumerate() { let r = self.edit_bar(i); glass(c, r, 18.0, true); if i == 0 { c.symbol("plus.bold", r.mid(18.0, 18.0), white(1.0)); } else { word(c, n, 15.0, 600, Align::Center, rect(r.x, r.cy() - 10.0, r.w, 20.0), white(1.0)); } } }); }
        if let (Some((r, i)), Some(q)) = (self.quick_card(), &mut self.quick) { q.lay(r, i); } if let (Some((r, i)), Some(q)) = (self.quick_card(), &self.quick) { let k = q.much().clamp(0.0, 1.0); veil(c, full, k * 0.3, 0.9); q.draw(c, r, i); c.with(|c| { let z = 1.0 + 0.06 * k; c.zoom(z, i.cx(), i.cy()); self.home.one(c, q.at.0, q.at.1, &s, dark, if q.at.0 == crate::home::DOCK { 0.0 } else { (q.at.0 as f32 + 1.0 - self.home.at.val()) * self.w }); }); }
        let sh = self.shelf.val(); if sh > 0.004 { let k = sh.clamp(0.0, 1.0); veil(c, full, k, 0.42 + dim * 0.5); let v = self.shelf_spots(); let end = v.iter().map(|x| x.1.bottom()).fold(0.0, f32::max) + self.shelf_at.at; self.shelf_at.bounds(end + 70.0, h); c.with(|c| { c.shift(0.0, (1.0 - sh) * h * 0.5); c.fade(ramp(k, 0.1, 0.7)); word(c, &t("Widgets"), 30.0, 600, Align::Start, rect(22.0, 70.0 - self.shelf_at.at, w - 44.0, 42.0), white(1.0)); for (n, r) in &v { if r.bottom() > -30.0 && r.y < h { crate::home::card(c, n, *r, &s, dark, white(1.0)); } } }); }
        // what is behind an app at the finger, and behind the cards, is seen through milk
        // (and one that goes home gets in there as it becomes an icon again: it lies among the others, not on top of the milk)
        let wide = |l: &Win| if !l.shut { 1.0 } else { ramp(l.r.s.x[0] / w, 0.28, 0.55) }; if haze > 0.004 && !bare && !covered { for l in self.leaving.iter().filter(|l| !l.lost && wide(l) < 1.0) { c.with(|c| { c.fade(1.0 - hide); self.window(c, l, &s); }); } veil(c, full, haze, 0.34 + dim); }
        for l in &self.leaving { let k = if l.lost { ramp(l.t.val(), 0.02, 0.7) } else if haze > 0.004 { wide(l) } else { 1.0 - hide * (1.0 - wide(l)) }; if k > 0.003 && !bare { c.with(|c| { c.fade(k); self.window(c, l, &s); }); } }
        let sw = self.cards.val().clamp(0.0, 1.0); let pk = self.peek.val(); let own = self.front.as_ref().and_then(|f| self.recent.iter().position(|x| *x == f.app.id)); let put = |c: &mut Rec, f: &Win| if gone < 0.996 { let r = f.rect(); c.with(|c| { c.fade(1.0 - gone); self.window(c, f, &s); }); if sw > 0.02 { self.name(c, &f.app, r, sw * ramp(1.0 - r.w / w, 0.02, 0.2)); } };
        if (pk > 0.004 || sw > 0.004) && !bare { let n = self.recent.len(); let mid = self.card.val(); for i in 0..n { if own == Some(i) { if let Some(f) = &self.front { put(c, f); } continue; } let Some(a) = self.home.app(&self.recent[i]) else { continue }; let d = i as f32 - mid; let r = self.card_rect(i);
                // they come from the side they lie on, the further ones later, and go back there
                let far = (1.0 - pk) * w * (0.62 + 0.16 * d.abs().min(4.0)); let r = r.shift(if d > 0.3 { far } else { -far }, 0.0); if r.right() < -30.0 || r.x > w + 30.0 || d < -4.5 { continue; } let k = ramp(pk, 0.0, 0.25); c.with(|c| { c.fade(k); self.face(c, a, r, 46.0 * r.w / w, 1.0); }); self.name(c, a, r, k * sw * (1.0 + (d + self.gap.2.val()).min(0.0) * 1.1).clamp(0.0, 1.0)); } }
        for g in &self.flown { let r = g.r.rect(); if g.wait > 0.0 || r.bottom() > 0.0 { self.face(c, &g.app, r, 46.0 * r.w / w, 1.0); } }
        // the app beside this one, while the line is pulled aside
        if let (true, Some(f), Some(k), false) = (self.aside, &self.front, own, bare) { let q = f.rect(); let step = w + 22.0; for (i, x) in [(k.wrapping_sub(1), -step), (k + 1, step)] { let r = q.shift(x, 0.0); if r.right() < 0.0 || r.x > w { continue; } if let Some(a) = self.recent.get(i).filter(|r| !self.leaving.iter().any(|l| l.app.id == **r)).and_then(|r| self.home.app(r)) { self.face(c, a, r, 46.0 * r.w / w, 1.0); } } }
        if let Some(f) = self.front.as_ref().filter(|_| own.is_none() || pk <= 0.004 && sw <= 0.004 || bare) { put(c, f); }
        if sw > 0.02 && !self.recent.is_empty() { let r = self.broom(); c.with(|c| { c.shift(0.0, (1.0 - sw) * 60.0); c.fade(ramp(sw, 0.3, 1.0)); glass(c, r, r.h / 2.0, true); word(c, &t("Close All"), 14.5, 600, Align::Center, rect(r.x, r.cy() - 10.5, r.w, 21.0), white(1.0)); }); }
        if sw > 0.02 && self.recent.is_empty() { word(c, &t("No open apps"), 16.0, 500, Align::Center, rect(0.0, h / 2.0, w, 24.0), white(0.6 * sw)); }
        // back, pulled out of the side
        let b = self.back.val(); if b > 0.5 { let (l, y) = self.back_at; let k = (b / 46.0).min(1.0); let z = 40.0 * (0.5 + 0.5 * k); let x = tough(b, 40.0); let r = if l { rect(x - z * 0.55, y - z / 2.0, z, z) } else { rect(w - x - z * 0.45, y - z / 2.0, z, z) }; c.fill(r, z / 2.0, black(0.55 * k)); c.symbol(if l { "caret-left.bold" } else { "caret-right.bold" }, r.mid(18.0, 18.0), white(k)); }
        if fold > 0.004 { veil(c, full, fold, 0.26); let from = self.fold.as_ref().map_or(full, |f| f.2); let q = self.open(Over::Folder); let p = &mut self.pans[Over::Folder as usize]; let r = p.r; c.with(|c| { let z = mix((from.w / r.w).max(0.1), 1.0, q); c.shift((from.cx() - r.cx()) * (1.0 - q), (from.cy() - r.cy()) * (1.0 - q)); c.zoom(z, r.cx(), r.cy()); c.fade(ramp(q, 0.05, 0.6)); p.draw(c); }); }
        for o in [Over::Pack, Over::Drop, Over::Reply] { let q = self.open(o); if q > 0.004 { c.fill(full, 0.0, black(0.5 * q.clamp(0.0, 1.0))); c.with(|c| { c.shift(0.0, (1.0 - q) * h * 0.6); self.pans[o as usize].draw(c); }); } }
        if draw > 0.004 { veil(c, full, draw, 0.25); let q = self.open(Over::Drawer); let p = &mut self.pans[Over::Drawer as usize]; p.ui.open = Some((q, [w * 0.5, 0.0])); p.ui.rises = true; c.with(|c| { c.shift(0.0, (1.0 - q) * 30.0); c.fade(ramp(q, 0.0, 0.35)); p.draw(c); }); }
        if find > 0.004 { veil(c, full, find, 0.2 + dim); let q = self.open(Over::Search); let p = &mut self.pans[Over::Search as usize]; p.ui.open = Some((q, [w * 0.5, 0.0])); c.with(|c| { c.fade(ramp(q, 0.0, 0.3)); p.draw(c); }); }
        // (what was open when the phone went to sleep is not seen on a locked one)
        if lk > 0.003 && (bare || self.front.is_some() || !self.leaving.is_empty() || sw > 0.004) { c.with(|c| { c.fade(ramp(lk, 0.0, 0.5)); self.ground(c, depth); }); }
        if lk > 0.003 { self.lock_draw(c, &s, lk); }
        let nt = self.open(Over::Notes); if nt > 0.004 { let k = nt.clamp(0.0, 1.0); veil(c, full, k, 0.28 + dim); c.with(|c| { c.fade(ramp(k, 0.0, 0.35)); if !self.hangs() { c.with(|c| { let q = 1.0 - (1.0 - k) * (1.0 - k); c.zoom(0.8 + 0.2 * q + (nt - 1.0).max(0.0) * 0.2, w / 2.0, 0.0); c.shift(0.0, (q - 1.0) * 80.0 + (nt - 1.0).max(0.0) * 40.0); self.clock(c, &s, 70.0, 64.0, false); }); } self.notes.back = 1.0 - nt; self.notes.draw(c, w, true); self.notes.back = 0.0; }); }
        let ct = self.tiles.val(); if ct > 0.004 { let k = ct.clamp(0.0, 1.0); veil(c, full, k, 0.34 + dim * 0.7); let p = &mut self.pans[Over::Control as usize]; p.ui.open = Some((ct, [w * 0.84, 0.0])); p.ui.slow = true; let back = self.deck.as_ref().map_or(0.0, |d| d.much()); p.ui.lent = self.deck.as_ref().map(|d| { let (r, k) = d.lent(); (rect(r.x - p.r.x, r.y - p.r.y, r.w, r.h), k) }); c.with(|c| { c.fade(ramp(k, 0.0, 0.3)); c.zoom(1.0 - 0.05 * back, w / 2.0, h / 2.0); p.draw(c); }); if let Some(d) = &mut self.deck { veil(c, full, back, 0.3); c.with(|c| { c.fade(ramp(k, 0.3, 0.8)); d.draw(c); }); } }
        if !(self.home.edit && up < 0.5) { self.status(c, &s, up, sw); } if self.hangs() { self.comes_down(c, &s, nt, self.bar_ink(up, sw)); }
        { let bar = up.max(sw).max(nt).max(ct).max(find).max(draw).max(lk).clamp(0.0, 1.0); let [x, y, n] = self.line.x; /* (away from its place it is hardly to be seen) */ let far = (x - w / 2.0).hypot(y - h + LINE); let a = mix(0.5, 1.0, bar) * mix(1.0, 0.3, ramp(far, 4.0, 90.0)); let dark_ink = !dark && up > 0.5 && sw < 0.5 && nt.max(ct) < 0.5; let t = 5.0 * (n / 136.0).clamp(0.3, 1.0); c.fill(rect(x - n / 2.0, y - t / 2.0, n, t), t / 2.0, if dark_ink { black(0.8 * a) } else { ink(self.home.pale && (lk > 0.5 || bar < 0.5) && self.pad.val() < 0.5 && nt.max(ct) < 0.5, 0.85 * a) }); }
        if self.dress.is_some() { let Some(mut d) = self.dress.take() else { return }; let k = d.much(); let (lk, pale) = (self.dressed, self.pale); c.with(|c| { c.fade(k); self.ground(c, 1.08); let l = d.lights(); for (i, (t, k)) in l.into_iter().enumerate() { if i == 0 && l[1].1 > 0.996 { continue; } c.with(|c| { if i > 0 { c.fade(k); self.ground(c, 1.08); } self.light(c, t, 1.08, 1.0); }); } }); c.with(|c| { if !lk { c.fade(k); } d.draw(c, &s, w, h, pale); }); let was = std::mem::replace(&mut self.locked, true); let lock = std::mem::replace(&mut self.lock, Anim::at(1.0)); self.status(c, &s, 0.0, 0.0); self.locked = was; self.lock = lock; self.dress = Some(d); }
        if let Some(m) = &mut self.setup { m.pale = self.home.pale; m.draw(c, w, h); }
        // opened by a finger or a face: the lock is there once more, around the ring
        if let Some(r) = self.ring { let n = c.half(); let old = |p: &mut Phone, c: &mut Rec| { p.ground(c, 1.08); let was = (std::mem::replace(&mut p.pad, Anim::at(r.pad)), std::mem::replace(&mut p.lock, Anim::at(1.0)), p.locked, p.known); (p.locked, p.known) = (true, false); p.lock_draw(c, &s, 1.0); p.status(c, &s, 0.0, 0.0); c.fill(rect(p.w / 2.0 - 68.0, p.h - 13.0, 136.0, 5.0), 2.5, ink(p.home.pale, 0.85)); (p.pad, p.lock, p.locked, p.known) = was; if r.dark > 0.004 { c.fill(full, 0.0, black(r.dark)); if p.ambient { p.dozes(c, &s, r.dark); } } }; match n { Some(n) => { old(self, c); c.wave(n, r.wave()); } None => c.with(|c| { c.fade(1.0 - ramp(r.t, 0.0, 0.28)); old(self, c); }) } }
        self.above(c, &s);
    }
    /// Another picture behind everything: what is written on it is dark where the picture is bright.
    pub fn paper(&mut self, i: Option<Arc<Image>>) { let lum = |a: f32, b: f32| i.as_ref().map_or(0.0, |i| { let l = i.level(0.06); let (w, h) = (l.w as usize, l.h as usize); let p = l.px(); let (y0, y1) = ((h as f32 * a) as usize, ((h as f32 * b) as usize).max(1).min(h)); let v = &p[y0 * w..y1 * w]; let one = |c: u32| { let f = |s: u32| ((c >> s & 255) as f32 / 255.0).powf(2.2); 0.2126 * f(16) + 0.7152 * f(8) + 0.0722 * f(0) }; v.iter().map(|c| one(*c)).sum::<f32>() / v.len().max(1) as f32 }); self.pale = lum(0.0, 0.3) > PALE; self.home.pale = lum(0.0, 1.0) > PALE; self.grey = None; self.past = std::mem::replace(&mut self.wall, i); if self.past.is_some() { self.swap.snap(0.0); self.swap.set(1.0); } }
    /// The light in which the lock shows the picture, `k` of it. The one without colours is made when it is first wanted.
    fn light(&mut self, c: &mut Rec, tone: u8, depth: f32, k: f32) {
        if tone != 1 || k < 0.004 { return crate::face::Face::light(c, tone, self.full(), k); } let Some(i) = self.wall.clone() else { return };
        if self.grey.is_none() { let p = i.px(); let one = |v: u32| { let y = ((v >> 16 & 255) * 54 + (v >> 8 & 255) * 183 + (v & 255) * 19 + 128) >> 8; 0xff000000 | y << 16 | y << 8 | y }; self.grey = Some(Image::from(i.w, i.h, p.iter().map(|v| one(*v)).collect())); }
        let Some(g) = self.grey.clone() else { return }; let (w, h) = (self.w, self.h); let (iw, ih) = g.size(); let z = (w / iw).max(h / ih); c.with(|c| { c.fade(k); c.zoom(depth, w / 2.0, h / 2.0); c.image(&g, None, rect((w - iw * z) / 2.0, (h - ih * z) / 2.0, iw * z, ih * z), 0.0, None); });
    }
    fn ground(&self, c: &mut Rec, depth: f32) {
        let (w, h) = (self.w, self.h); let k = self.swap.val().clamp(0.0, 1.0); let put = |c: &mut Rec, i: &Arc<Image>| { let (iw, ih) = i.size(); let k = (w / iw).max(h / ih); c.image(i, None, rect((w - iw * k) / 2.0, (h - ih * k) / 2.0, iw * k, ih * k), 0.0, None); };
        c.with(|c| { c.zoom(depth, w / 2.0, h / 2.0); match &self.wall { None => c.fill(self.full(), 0.0, Paint::down(hex(0x2a1140), hex(0xb0306a))), Some(i) => match &self.past { Some(p) if k < 0.997 => { put(c, p); c.with(|c| { c.fade(k); put(c, i); }); } _ => put(c, i) } } });
    }
    /// What lies over everything: how loud it is, Miria, the way to switch it off, the charger, and the dark.
    fn above(&mut self, c: &mut Rec, s: &Sys) {
        let (w, h) = (self.w, self.h); let full = self.full();
        let hd = self.hud.val(); if hd > 0.005 { c.with(|c| { c.fade(hd.clamp(0.0, 1.0)); let (vol, sign) = match self.loud_of { Some((0, v)) => (v, "phone.fill"), Some((4, v)) => (v, "alarm.fill"), Some((_, v)) => (v, if v < 0.01 { "bell-slash.fill" } else { "bell.fill" }), None => (s.volume, if s.volume < 0.01 { "speaker-x.fill" } else { "speaker-high.fill" }) }; let r = self.loud(); let sx = self.stretch.val(); let r = rect(r.x + sx.abs() * 0.07, r.y - sx.max(0.0), r.w - sx.abs() * 0.14, r.h + sx.abs()); glass(c, r, r.w / 2.0, true); c.with(|c| { c.clip_round(r.inset(1.0), [r.w / 2.0 - 1.0; 4]); let k = self.level.val().clamp(0.0, 1.0) * r.h; c.fill(rect(r.x, r.bottom() - k, r.w, k), 0.0, white(0.92)); }); c.symbol(sign, rect(r.cx() - 11.0, r.bottom() - 34.0, 22.0, 22.0), if vol > 0.12 { hex(0x2a2a30) } else { white(1.0) }); }); }
        if !self.locked && !self.quiet() { self.pop.draw(c, w, &self.glassy(), &self.notes.icons); }
        let mi = self.miria.val(); if mi > 0.004 { self.glow(c, mi.clamp(0.0, 1.0)); let p = &mut self.miria_ui; c.with(|c| { c.shift(0.0, (1.0 - mi) * 110.0); c.fade(ramp(mi, 0.0, 0.5)); p.draw(c); }); }
        let pw = self.power.val(); if pw > 0.004 { let k = pw.clamp(0.0, 1.0); veil(c, full, k, 0.5); c.with(|c| { c.fade(k); for (i, (sym, what, col)) in [("power.bold", "slide to power off", 0xff3b30), ("arrow-clockwise.bold", "slide to restart", 0xff9f0a)].iter().enumerate() { let r = self.power_bar(i).shift(0.0, (1.0 - pw) * -60.0 * (i as f32 + 1.0)); let v = self.bars[i].val(); /* (the bar under the finger grows and lights up around its knob, the other one gives way) */ let (k, o) = (self.lamps[2 + i].val(), self.lamps[3 - i].val()); let r = r.inset2(-5.0 * k, -3.0 * k).shift(0.0, if i == 0 { -7.0 } else { 7.0 } * o); let lit = k.clamp(0.0, 1.0); glass(c, r, r.h / 2.0, true); ui::draw::glow(c, r, [r.h / 2.0; 4], [r.x + r.h / 2.0 + v * (r.w - r.h), r.cy()], 170.0, 0.42 * lit); let glint = 0.45 + 0.35 * sysanim::curve::pulse(self.now, 2.4); word(c, &t(what), 17.0, 500, Align::Center, rect(r.x + 50.0, r.cy() - 12.0, r.w - 60.0, 24.0), white(glint * (1.0 - v * 1.6).max(0.0))); let z = r.h - 10.0; let q = rect(r.x + 5.0 + v * (r.w - r.h), r.y + 5.0, z, z); c.fill(q, z / 2.0, white(1.0)); c.symbol(sym, q.mid(30.0, 30.0), hex(*col)); } let z = 66.0; let q = rect(w / 2.0 - z / 2.0, h - 150.0, z, z).inset(-5.0 * self.lamps[4].val()); glass(c, q, q.w / 2.0, true); ui::draw::glow(c, q, [q.w / 2.0; 4], [q.cx(), q.cy()], z * 0.9, 0.46 * self.lamps[4].val().clamp(0.0, 1.0)); c.symbol("x.bold", q.mid(24.0, 24.0), white(1.0)); word(c, &t("Cancel"), 14.0, 500, Align::Center, rect(0.0, q.bottom() + 9.0, w, 20.0), white(0.9)); }); }
        self.charge.draw(c, w, h, s, self.now); self.shot.draw(c, w, h);
        if let Some((off, a, _)) = &self.bye { let k = a.val().clamp(0.0, 1.0); c.fill(full, 0.0, black(k)); c.with(|c| { c.fade(ramp(k, 0.4, 1.0)); if let Some(l) = gfx::assets::picture("logo_white") { let z = w * 0.52; let t = z * l.h as f32 / l.w as f32; c.image(&l, None, rect((w - z) / 2.0, h * 0.46 - t / 2.0, z, t), 0.0, None); } word(c, &t(if *off { "Switching off…" } else { "Starting again…" }), 15.5, 500, Align::Center, rect(0.0, h * 0.86, w, 22.0), white(0.45 + 0.3 * sysanim::curve::pulse(self.now, 2.0))); }); }
        let aw = self.awake.val(); if aw < 0.999 { c.fill(full, 0.0, black(1.0 - aw.clamp(0.0, 1.0))); if self.ambient { self.dozes(c, &s, 1.0 - aw.clamp(0.0, 1.0)); } }
    }
    /// What stays over an app: the status bar (`top`), or the line at the lower edge. The picture begins at the edge.
    /// A notice comes, as it would on a phone (for pictures).
    pub fn host_said(&mut self, app: &str, what: &str) { let mut v = self.host.notes(); let rings = app == "phone"; let (what, more) = what.split_once('#').unwrap_or((what, "")); let acts = more.split('#').filter(|x| !x.is_empty()).map(|x| { let (k, w) = x.split_at(1); (w.to_string(), k.parse().unwrap_or(0)) }).collect(); let (a, b) = what.split_once('|').unwrap_or((what, "")); v.insert(0, crate::host::Note { id: 900 + self.now as u32, app: app.into(), title: a.into(), text: b.into(), when: String::new(), pop: self.now as f64 + 1.0, rings, acts, mark: 1, ..Default::default() }); self.pop.see(&v, !self.locked, self.w); self.notes.set(v, &self.home.apps); }
    /// How high the upper strip has to be now.
    pub fn brow(&self) -> f32 { if self.quiet() { EDGE.max(self.pop.high()) } else { EDGE } }
    /// The colours of what is in glass: without the blur of the system it has to be nearly solid over an app.
    fn glassy(&self) -> Theme { Theme { solid: self.flat && self.bare(), ..self.theme } }
    /// An app is behind the picture, and not our own screen.
    fn bare(&self) -> bool { self.front.is_some() && self.gone.val() > 0.0 }
    /// Glass over an app: we cannot see what is behind it, the system blurs it for us. The surface (0: the large one, 1: the strip), the place, the corners, how much.
    pub fn panes(&self) -> Vec<(usize, Rect, f32, f32)> { let mut o = vec![]; if self.locked || !self.bare() { return o; } if let Some((r, k)) = self.pop.pane(self.w) { let on = self.quiet(); o.push((on as usize, if on { rect(r.x + self.inset(), r.y, r.w, r.h) } else { r }, crate::notes::RAD, k)); } let hd = self.hud.val(); if hd > 0.02 { o.push((0, self.loud(), 23.0, hd.clamp(0.0, 1.0))); } o }
    fn inset(&self) -> f32 { self.turned.map_or(0.0, |w| (w - self.w) / 2.0) }
    pub fn strip(&mut self, c: &mut Rec, top: bool) { let _l = gfx::Letters::round(true); let s = self.host.sys().clone(); let full = self.turned.unwrap_or(self.w); if self.locked && !(top && self.visit.is_some()) { return; } if top { if self.bared || self.locked { lamps(c, &s, full - 26.0, 15.0); if self.locked { return; } } if !self.bared && !self.edits() && !self.hangs() { let w = std::mem::replace(&mut self.w, full); self.status(c, &s, 1.0, 0.0); self.w = w; } if self.quiet() { c.with(|c| { c.shift(self.inset(), 0.0); self.pop.draw(c, self.w, &self.glassy(), &self.notes.icons); }); } } else if !self.bared && self.lies() { let l = !self.theme.dark; c.fill(rect(full / 2.0 - 68.0, STRIP[1] - 13.0, 136.0, 5.0), 2.5, if l { black(0.8) } else { white(0.85) }); } }
    /// A window on its way: what it came out of (an icon, a widget) is drawn out with it, and the app comes to be seen on top of that.
    fn window(&self, c: &mut Rec, l: &Win, s: &Sys) {
        let (r, q) = l.r.shape(); let k = if l.lost { 1.0 } else { l.t.val().clamp(0.0, 1.0) }; let small = (1.0 - (r.w / self.w)).clamp(0.0, 1.0); let n = r.w.min(r.h); let own = if l.seed.is_some() { WIDGET * n / l.seed.as_ref().map_or(n, |s| s.1) } else { n * 0.24 };
        let half = r.w / self.w; /* (the more it is drawn out, the rounder; a card that lies there is as round as the others) */ let bent = q.iter().zip([[r.x, r.y], [r.right(), r.y], [r.right(), r.bottom()], [r.x, r.bottom()]]).map(|(a, b)| (a[0] - b[0]).abs().max((a[1] - b[1]).abs())).fold(0.0, f32::max); let rad = (mix(own.min(n * 0.3), 46.0 * mix(1.0, half, 0.95), ramp(half, 0.3, 0.68)) + 30.0 * (bent / 26.0).tanh() * ramp(half, 0.2, 0.5)).min(n * 0.34) * ramp(small.max(1.0 - k).max(r.x.abs() / self.w), 0.0, 0.02);
        let wide = ramp((r.w * r.h).sqrt() / (self.w * self.h).sqrt(), 0.17, 0.40); c.with(|c| { c.bend(r, q); let app = if l.lost { 1.0 } else { wide.min(ramp(k, 0.02, 0.3)) };
            if app < 0.996 { match &l.seed { Some((w, _)) => crate::widgets::draw(c, w, r, s, self.theme.dark), None => match gfx::assets::picture(&l.app.icon) { Some(i) => { /* (its own corners are those of an icon: what lies between them and those of the window has its colour) */ c.with(|c| { c.fade(ramp(k, 0.02, 0.2)); c.fill(r, rad.max(1.0), edge(&i)); }); c.image(&i, None, r, 0.0, None) } None => icon(c, &l.app.icon, &l.app.name, r.mid(n, n)) } } }
            self.face(c, &l.app, r, rad, app); });
    }
    /// One page of a window of our own: its ground with the light of the app, what is on it, and what is pulled up goes away under the clock.
    fn leaf(&self, c: &mut Rec, _shop: bool, p: &mut Pan, x: f32, dim: f32) { if x.abs() >= self.w { return; } let d = self.theme.dark; let g = crate::pages::ground(d); c.with(|c| { c.shift(x, 0.0); let all = rect(0.0, 0.0, self.w, self.h); if x > 0.0 { c.fill(rect(-26.0, 0.0, 26.0, self.h), 0.0, Paint::Linear((0.0, 0.0), (1.0, 0.0), vec![(0.0, black(0.0)), (1.0, black(0.34))])); } /* (while it comes it has the corners of the screen, and an edge that is seen on black too) */ let rad = 44.0 * ramp(x / self.w, 0.0, 0.10); if rad > 0.5 { c.clip_round(rect(0.0, 0.0, self.w + 60.0, self.h), [rad, 0.0, 0.0, rad]); } else { c.clip(all); } c.fill(all, 0.0, g); p.draw(c); if rad > 0.5 { c.ring(rect(0.5, 0.5, self.w + 60.0, self.h - 1.0), rad, 1.0, if d { white(0.13) } else { black(0.06) }); }
        let k = (p.ui.scrolled() / 26.0).clamp(0.0, 1.0); if k > 0.0 { c.fill(rect(0.0, 0.0, self.w, 58.0), 0.0, Paint::Linear((0.0, 0.0), (0.0, 1.0), vec![(0.0, g.fade(k)), (0.55, g.fade(0.93 * k)), (1.0, g.fade(0.0))])); } if dim > 0.003 { c.fill(all, 0.0, black(dim)); } }); }
    /// A page of the Market comes out of a card, or goes back into it: the card is the uppermost part of that page. `q`: 1, it fills the screen.
    fn opened(&self, c: &mut Rec, p: &mut Pan, r: Rect, q: f32) { let m = |a: f32, b: f32| a + (b - a) * q; let to = rect(m(r.x, 0.0), m(r.y, 0.0), m(r.w, self.w), m(r.h, self.h)); let rad = m(28.0, 44.0); c.with(|c| { c.shadow(to, rad, 44.0, 16.0, black(0.5 * (q * 4.0).min(1.0)), true); c.clip_round(to, [rad; 4]); c.shift(to.x, to.y); c.zoom(to.w / self.w, 0.0, 0.0); self.leaf(c, true, p, 0.0, 0.0); }); }
    /// What an app looks like: its last picture, or its icon on the colour of a window.
    fn face(&self, c: &mut Rec, a: &App, r: Rect, rad: f32, k: f32) {
        if k < 0.004 { return; } c.with(|c| { c.fade(k); if rad > 1.0 { c.shadow(r, rad, 40.0, 14.0, black(0.35), true); } if let Some(i) = self.faces.get(&a.id) { let (iw, ih) = i.size(); let q = (r.w / iw).max(r.h / ih); c.with(|c| { c.clip_round(r, [rad; 4]); c.image(i, None, rect(r.cx() - iw * q / 2.0, r.y, iw * q, ih * q), 0.0, None); }); return; }
            if self.own(&a.id) { let q = r.w / self.w; c.with(|c| { c.clip_round(r, [rad; 4]); c.fill(r, 0.0, crate::pages::ground(self.theme.dark)); c.shift(r.x, r.y); c.zoom(q, 0.0, 0.0); let x = self.turn.val().clamp(-1.0, 1.0); let w = self.w; let shop = a.id == "market"; let mut l = self.shop.pans.borrow_mut(); let n = l.len(); let mut was = self.before.borrow_mut(); let mut trail = self.trail.borrow_mut(); let mut set = self.set_ui.borrow_mut();
                // (deeper: the new page comes over the old one, which steps aside; back: the other way round)
                if let Some(r) = if shop && x != 0.0 { self.shop.card_of(x < 0.0) } else { None } { let q = 1.0 - x.abs(); let q = if x > 0.0 { q } else { 1.0 - q }; let (old, new) = if x > 0.0 { let (a, b) = l.split_at_mut(n - 1); (a.last_mut(), Some(&mut b[0])) } else { (l.get_mut(n - 1), was.as_mut()) }; if let Some(p) = old { self.leaf(c, shop, p, 0.0, 0.5 * q); } if let Some(p) = new { self.opened(c, p, r, q); } }
                else if x > 0.0 { let old = if shop { if n > 1 { l.get_mut(n - 2) } else { None } } else { trail.last_mut().map(|t| &mut t.2) }; if let Some(p) = old { self.leaf(c, shop, p, -0.27 * w * (1.0 - x), 0.55 * (1.0 - x)); } let p = if shop { &mut l[n - 1] } else { &mut *set }; self.leaf(c, shop, p, x * w, 0.0); }
                else { let p = if shop { &mut l[n - 1] } else { &mut *set }; self.leaf(c, shop, p, 0.27 * w * x, -0.55 * x); if x < 0.0 { if let Some(p) = was.as_mut() { self.leaf(c, shop, p, (1.0 + x) * w, 0.0); } } } });
                return; }
            // (there is none yet: the empty ground it will stand on)
            c.fill(r, rad, crate::pages::ground(self.theme.dark)); });
        // (apps are black, and lie on each other among those of late: a fine edge tells them apart)
        if rad > 1.0 { let (i, d) = (0.5f32.min(r.w * 0.01), self.theme.dark); c.with(|c| { c.fade(k * ramp(rad, 1.0, 12.0)); c.ring(rect(r.x + i, r.y + i, r.w - 2.0 * i, r.h - 2.0 * i), rad - i, 1.0, if d { white(0.15) } else { black(0.07) }); }); }
    }
    fn name(&self, c: &mut Rec, a: &App, r: Rect, k: f32) { if k < 0.01 { return; } c.with(|c| { c.fade(k); let k = 1.0; let q = rect(r.x + 14.0, r.y - 40.0, 28.0, 28.0); icon(c, &a.icon, &a.name, q); word(c, &a.name, 14.5, 600, Align::Start, rect(q.right() + 9.0, q.y + 4.0, r.w - 60.0, 20.0), white(k)); }); }
    fn clock(&self, c: &mut Rec, s: &Sys, y: f32, z: f32, pale: bool) { self.day(c, s, y, pale); let (t, low, _) = self.large(s, z); c.text(&t, (self.w - t.w) / 2.0, y + 22.0 + low, if s.look.ink == 0 { ink(pale, 1.0) } else { hex(s.look.ink) }); }
    fn day(&self, c: &mut Rec, s: &Sys, y: f32, pale: bool) { word(c, &crate::home::cap(&s.date), 17.0, 600, Align::Center, rect(0.0, y, self.w, 22.0), ink(pale, 0.92)); }
    /// The time in large letters, how much lower it stands if they had to be smaller, and how large they are.
    fn large(&self, s: &Sys, z: f32) -> (std::sync::Arc<gfx::Text>, f32, f32) { let (l, k) = (&s.look.font, &s.look.heavy); let n = format!("{}:{:02}", s.time[0], s.time[1]);
        // (wide letters are made smaller until the time fits)
        let of = |z: f32| gfx::text(&n, &gfx::Style { digits: true, lead: 1.1, track: -0.02, face: gfx::clock_face(l), ..gfx::Style::new(z, if *k == 0 { 600 } else { *k }) }, &gfx::Lay::default()); let t = of(z); let most = self.w - 40.0; if t.w > most { let q = most / t.w; return (of(z * q), z * (1.0 - q) * 0.55, z * q); } (t, 0.0, z) }
    /// The notices are open, or on their way, and the time of the bar went with them. (Not over the lock, which has a clock of its own, and
    /// not while the bar counts down or has no clock.)
    pub fn hangs(&self) -> bool { self.open(Over::Notes) > 0.004 && !self.locked && self.lock.val() < 0.5 && !self.edits() && !counts(self.host.sys()) }
    /// There is one clock only: that of the bar goes to the middle with the finger and grows there into the large one, and goes back the same
    /// way. `k` says how far, and is a little more than 1 when it swings.
    fn comes_down(&self, c: &mut Rec, s: &Sys, k: f32, bar: gfx::Color) {
        let (t, o) = (k.clamp(0.0, 1.0), (k - 1.0).clamp(0.0, 0.5)); let small = small(s); let (big, low, zb) = self.large(s, 64.0); let foot = |t: &gfx::Text| t.lines.first().map_or(0.0, |l| l.base);
        let x = mix(30.0 + small.w / 2.0, self.w / 2.0, t * t * (3.0 - 2.0 * t)); let y = mix(12.0 + foot(&small), 92.0 + low + foot(&big), t) + o * 46.0; let z = mix(16.0, zb, t) * (1.0 + o * 0.2);
        let to = if s.look.ink == 0 { white(1.0) } else { hex(s.look.ink) }; let bar = if s.cast.is_empty() { bar } else { white(1.0) }; let col = bar.mix(to, ramp(t, 0.0, 0.5));
        // (the letters of the bar may be others than those of the large clock: they change early, while they are small)
        for (n, size, a) in [(&small, 16.0, 1.0 - ramp(t, 0.06, 0.16)), (&big, zb, ramp(t, 0.02, 0.12))] { if a > 0.004 { c.with(|c| { c.fade(a); c.shift(x, y); c.zoom(z / size, 0.0, 0.0); c.text(n, -n.w / 2.0, -foot(n), col); }); } }
        c.with(|c| { c.fade(ramp(t, 0.6, 1.0)); c.shift(0.0, (t - 1.0) * 70.0 + o * 46.0); self.day(c, s, 70.0, false); });
    }
    /// The phone rests and one still sees the time, how full it is, and of which apps something has come. Every minute it stands a
    /// little elsewhere, so that nothing burns into the screen.
    fn dozes(&self, c: &mut Rec, s: &Sys, k: f32) {
        let m = s.time[0] as i32 * 60 + s.time[1] as i32; let (w, h) = (self.w, self.h); c.with(|c| { let far = ramp(k, 0.55, 1.0); c.fade(k * 0.62); c.shift(((m * 7) % 17 - 8) as f32 * 1.1 * far, ((m * 5) % 23 - 11) as f32 * 1.4 * far); s.look.clock(c, s, w, self.high.val(), false, true);
            let mut l: Vec<&App> = vec![]; for n in self.host.notes().iter().filter(|n| n.hide < 2) { if let Some(a) = self.home.app(&n.app) { if !l.iter().any(|x| x.id == a.id) { l.push(a); } } } l.truncate(6);
            let mut x = (w - l.len() as f32 * 40.0 + 12.0) / 2.0; for a in &l { c.with(|c| { c.fade(0.85); icon(c, &a.icon, &a.name, rect(x, 236.0, 28.0, 28.0)); }); x += 40.0; }
            if s.charging || s.battery <= 0.2 { let n = format!("{:.0}%", s.battery * 100.0); let z = word_w(&n, 15.0); if s.charging { c.symbol("lightning.fill", rect((w - z) / 2.0 - 11.0, h - 79.0, 15.0, 15.0), hex(0x5fe08a)); } word(c, &n, 15.0, 600, Align::Center, rect(if s.charging { 7.0 } else { 0.0 }, h - 82.0, w, 21.0), if s.charging { white(1.0) } else { hex(0xff6961) }); }
        });
    }
    fn lock_draw(&mut self, c: &mut Rec, s: &Sys, lk: f32) {
        let (w, h) = (self.w, self.h); let pd = self.pad.val().clamp(0.0, 1.0); self.light(c, s.look.tone, 1.0 + 0.08 * lk, ramp(lk, 0.25, 0.95)); veil(c, self.full(), pd * ramp(lk, 0.2, 0.9), if self.pale { 0.48 } else { 0.3 });
        c.with(|c| { c.shift(0.0, -(1.0 - lk) * h * 0.34); c.fade(ramp(lk, 0.45, 0.94) * (1.0 - ramp(pd, 0.0, 0.5))); let l = rect(w / 2.0 - 11.0, 58.0, 22.0, 22.0); c.symbol(if self.known || !self.locked { "lock-simple-open.fill" } else { "lock-simple.fill" }, l, ink(self.pale, 0.95)); let q = if self.dress.as_ref().is_some_and(|d| d.much() > 0.0) { rect(0.0, 132.0, 0.0, 0.0) } else { /* (the notices bring the time along: this one goes as they come) */ let mut q = rect(0.0, 0.0, 0.0, 0.0); let here = 1.0 - ramp(self.open(Over::Notes), 0.0, 0.3); c.with(|c| { c.fade(here); q = s.look.clock(c, s, w, self.high.val(), self.pale, false); s.look.adds(c, s, w, &q); }); q }; let foot = s.look.foot(&q); self.notes.draw_if(c, w, true);
            for (i, id) in s.look.knobs.iter().enumerate() { if id.is_empty() || id == "torch" && !s.torch_there || self.dress.is_some() { continue; } let (sym, on) = (crate::face::sign(id), id == "torch" && s.torch); let r = self.knob(i); let k = self.lamps[i].val(); c.with(|c| { c.zoom(1.0 + 0.14 * k, r.cx(), r.cy()); if on { c.fill(r, r.w / 2.0, white(0.95)); } else { glass(c, r, r.w / 2.0, true); let k = k.clamp(0.0, 1.0); if k > 0.01 { c.fill(r, r.w / 2.0, white(0.15 * k)); ui::draw::glow(c, r, [r.w / 2.0; 4], [r.cx(), r.cy()], r.w * 0.9, 0.42 * k); } } c.symbol(sym, r.mid(25.0, 25.0), if on { hex(0x17161a) } else { white(1.0) }); }); }
            if s.charging && self.dress.is_none() { let n = format!("{:.0}%", s.battery * 100.0); let z = word_w(&n, 15.0); c.symbol("lightning.fill", rect((w - z) / 2.0 - 11.0, foot + 13.0, 15.0, 15.0), hex(0x5fe08a)); word(c, &n, 15.0, 600, Align::Start, rect((w - z) / 2.0 + 7.0, foot + 10.0, z + 12.0, 21.0), ink(self.pale, 0.95)); }
            word(c, &t("Swipe up to open"), 13.0, 500, Align::Center, rect(0.0, h - 42.0, w, 18.0), ink(self.home.pale, 0.55 + 0.25 * sysanim::curve::pulse(self.now, 3.0))); });
        // (the sensor lies beneath the screen: its sign says where, over the lock and beside the digits)
        if let Some([x, y, z]) = s.spot(w, h).filter(|_| s.finger && (self.locked || lk > 0.01) && !self.known && self.sos.is_none()) { c.with(|c| { c.shift(0.0, -(1.0 - lk) * h * 0.34); c.fade(ramp(lk, 0.45, 0.94)); let r = rect(x - z / 2.0, y - z / 2.0, z, z); glass(c, r, z / 2.0, true); c.symbol("fingerprint.bold", r.mid(z * 0.54, z * 0.54), white(0.92)); }); }
        if pd > 0.004 { let x = self.wrong.val(); let p = &mut self.pad_ui; c.with(|c| { c.shift(x, (1.0 - pd) * 90.0 - (1.0 - lk) * h * 0.3); c.fade(ramp(pd, 0.2, 0.9) * ramp(lk, 0.3, 0.9)); p.draw(c); }); }
    }
    /// Of which colour the bar would be if nothing were pulled over it.
    fn bar_ink(&self, up: f32, sw: f32) -> gfx::Color { if sw > 0.5 { white(1.0) } else if up > 0.6 { ink(!self.theme.dark, 1.0) } else { ink(self.pale && self.pad.val() < 0.5, 1.0) } }
    fn status(&self, c: &mut Rec, s: &Sys, up: f32, sw: f32) {
        let ink = if self.top().is_some() || sw > 0.5 || self.setup.as_ref().is_some_and(|s| s.veils()) { white(1.0) } else if up > 0.6 { ink(!self.theme.dark, 1.0) } else { ink(self.pale && self.pad.val() < 0.5, 1.0) }; let w = self.w; let y = 14.0; if !self.locked || self.lock.val() < 0.5 { let t = small(s); let cast = !s.cast.is_empty(); /* (the time has gone to the middle: what stood beside it moves up, and what said that the screen is recorded stays as a dot) */ let hung = self.hangs(); let k = if hung { ramp(self.open(Over::Notes), 0.0, 0.7) } else { 0.0 }; if cast { let (w, h) = (mix(t.w + 18.0, 10.0, k), mix(26.0, 10.0, k)); c.fill(rect(mix(21.0, 28.0, k), y + 9.0 - h / 2.0, w, h), h / 2.0, hex(0xff3b30)); } if !hung { c.text(&t, 30.0, y - 2.0, if cast { white(1.0) } else { ink }); } let mut x = mix(36.0 + t.w + if cast { 9.0 } else { 0.0 }, if cast { 44.0 } else { 28.0 }, k); if s.focus { c.symbol("moon.fill", rect(x, y + 2.0, 13.0, 13.0), ink); x += 19.0; } lamps(c, s, x + 1.0, y + 5.0); } else { word(c, &s.carrier, 14.0, 500, Align::Start, rect(28.0, y, 120.0, 20.0), ink); lamps(c, s, w / 2.0 + 62.0, y + 5.0); }
        let mut x = w - 28.0; let b = if s.percent { full_cell(c, s, x, y, ink) } else { let b = rect(x - 27.0, y + 2.0, 25.0, 13.0); c.ring(b, 4.2, 1.2, ink.fade(0.45)); c.fill(rect(b.right() + 1.2, b.cy() - 2.2, 1.6, 4.4), 0.8, ink.fade(0.5)); let k = s.battery.clamp(0.0, 1.0); let q = b.inset(2.0); c.fill(rect(q.x, q.y, (q.w * k).max(3.0), q.h), 2.4, if s.charging { hex(0x32d74b) } else if s.saver { hex(0xffd60a) } else if k <= 0.2 { hex(0xff453a) } else { ink }); if s.charging { c.symbol("lightning.fill", b.mid(11.0, 11.0), white(1.0)); } b }; x = b.x - 7.0;
        if s.plane { c.symbol("airplane.fill", rect(x - 16.0, y + 0.5, 16.0, 16.0), ink); x -= 22.0; } if s.wifi && !s.net.is_empty() { let n = ["wifi-none.bold", "wifi-low.bold", "wifi-medium.bold", "wifi-high.bold"][s.bars.min(3) as usize]; c.symbol(n, rect(x - 17.0, y, 17.0, 17.0), ink); x -= 23.0; } else if s.cell && s.cell_there && !s.plane { let z = word_w(&s.cell_kind, 12.5); word(c, &s.cell_kind, 12.5, 600, Align::Start, rect(x - z - 1.0, y + 0.5, z + 3.0, 18.0), ink); x -= z + 7.0; }
        if s.cell_there && !s.plane { for i in 0..4 { let hh = 4.0 + i as f32 * 2.7; c.fill(rect(x - 17.0 + i as f32 * 4.6, y + 14.5 - hh, 3.2, hh), 1.0, if s.cell && i < s.cell_bars as usize { ink } else { ink.fade(0.3) }); } }
        if s.cell_there && !s.plane { x -= 24.0; } if s.tunnel { c.symbol("key.fill", rect(x - 15.0, y + 0.5, 15.0, 15.0), ink); x -= 21.0; } if s.torch { c.symbol("flashlight.fill", rect(x - 15.0, y + 0.5, 15.0, 15.0), ink); }
    }
    /// The light of Miria around the edge of the screen; it wanders.
    fn glow(&self, c: &mut Rec, k: f32) { let f = self.full(); let q = self.now * 0.22; let col = |i: f32| gfx::Color::hsv(((0.86 + 0.16 * (std::f32::consts::TAU * (q + i)).sin()).fract()) as f32, 0.72, 1.0); let g: Vec<(f32, gfx::Color)> = (0..=8).map(|i| { let i = i as f32 / 8.0; (i, col(i)) }).collect(); /* (many thin steps: few of them are seen as rings) */ for (wd, a) in (0..11).map(|i| { let q = 1.0 - i as f32 / 11.0; (3.0 + 31.0 * q.powf(1.5), 0.035 + 0.075 * (1.0 - q)) }).chain([(4.5, 0.5), (2.5, 1.0)]) { c.with(|c| { c.fade(a * k); c.ring(f, 52.0, wd, Paint::Conic((0.5, 0.5), q * std::f32::consts::TAU, g.clone())); }); } }
}
/// For what needs a spot of its own (the setup, tests).
pub fn spot(what: Thing) -> Spot { Spot::new(what) }

#[cfg(test)] mod tests {
    use super::*; use crate::host::Demo;
    #[test] fn the_lock_is_changed_by_whoever_is_known() {
        let mut p = phone(); p.host.sys_mut().code = true; let hold = |p: &mut Phone| { p.touch(Touch::Down, 190.0, 420.0); run(p, 0.7); p.touch(Touch::Up, 190.0, 420.0); run(p, 0.8); };
        // without the code it only asks for it
        hold(&mut p); assert!(p.dress.is_none() && p.pad.goal() > 0.5 && p.locked); p.answer(true); run(&mut p, 1.0); assert!(p.dress.is_some() && p.locked && p.pad.goal() < 0.5);
        // the clock is pulled taller, and no further than there is room for
        let s = p.host.sys().clone(); let r = s.look.place(&s, 384.0, 1.0, 3.0); let f = r.bottom() + 9.0 - 3.0; p.touch(Touch::Down, 345.0, f); for i in 1..40 { p.touch(Touch::Move, 345.0, f + i as f32 * 20.0); run(&mut p, 0.02); } p.touch(Touch::Up, 345.0, f + 800.0); run(&mut p, 1.0); let high = p.dress.as_ref().unwrap().face.tall; assert!(high > 2.0 && high < 3.2, "{high}");
        // what is cancelled is as it was; what is done is kept, and the lock is still there
        p.touch(Touch::Down, 60.0, 62.0); p.touch(Touch::Up, 60.0, 62.0); run(&mut p, 1.0); assert!(p.dress.is_none() && p.locked && p.host.sys().look.tall == 1.0);
        hold(&mut p); let d = p.dress.as_mut().unwrap(); d.face.tall = 2.0; d.face.adds = vec!["sky".into()]; p.touch(Touch::Down, 346.0, 62.0); p.touch(Touch::Up, 346.0, 62.0); run(&mut p, 1.0); assert!(p.dress.is_none() && p.locked); assert_eq!(p.host.sys().look.adds, ["sky"]); assert!(p.high.goal() > 1.3);
        // (and everything comes to rest)
        run(&mut p, 2.0); assert!(!p.tick(0.01));
    }
    /// Nobody says whether it was a finger or a face: who has both is known by where a finger lay.
    #[test] fn a_finger_or_a_face() {
        let mut p = phone(); { let s = p.host.sys_mut(); s.finger = true; s.finger_there = true; s.face = true; s.finger_spot = [0.5, 0.8, 0.06]; } run(&mut p, 1.0); assert!(p.opened_by_face());
        p.touch(Touch::Down, 192.0, 832.0 * 0.8); assert!(!p.opened_by_face()); p.touch(Touch::Up, 192.0, 832.0 * 0.8); run(&mut p, 3.0); assert!(p.opened_by_face()); p.host.sys_mut().face = false; assert!(!p.opened_by_face());
    }
    /// What is touched is felt: a button lightly, a switch more, what was held most; and what nothing came of not at all.
    #[test] fn touches_are_felt() {
        let mut p = phone(); p.host.sys_mut().code = true; run(&mut p, 1.0); fn took(p: &mut Phone) -> Vec<String> { p.host.log().into_iter().filter_map(|l| l.strip_prefix("tick ").map(String::from)).collect() } took(&mut p);
        p.pad.set(1.0); run(&mut p, 1.0); let [x, y] = at_digit('5'); p.touch(Touch::Down, x, y); assert_eq!(took(&mut p), ["light"]); p.touch(Touch::Up, x, y); run(&mut p, 0.2); assert_eq!(took(&mut p), Vec::<String>::new());
        p.answer(false); run(&mut p, 0.1); assert_eq!(took(&mut p), ["error"]); p.answer(true); run(&mut p, 1.0); took(&mut p);
        p.does(Msg::Flip("torch")); run(&mut p, 0.1); assert_eq!(took(&mut p), ["medium"]); let a = p.home.face((0, 2)).unwrap(); p.touch(Touch::Down, a.cx(), a.cy()); run(&mut p, 0.7); assert_eq!(took(&mut p).last().map(|x| x.as_str()), Some("heavy")); p.touch(Touch::Up, a.cx(), a.cy()); run(&mut p, 1.0);
    }
    #[test] fn a_knob_opens_an_app_after_the_code() { let mut p = phone(); { let s = p.host.sys_mut(); s.code = true; s.look.knobs = ["calculator".into(), String::new()]; } let k = p.knob(0); p.touch(Touch::Down, k.cx(), k.cy()); p.touch(Touch::Up, k.cx(), k.cy()); run(&mut p, 0.5); assert!(p.locked && p.pad.goal() > 0.5); p.answer(true); run(&mut p, 1.0); assert!(!p.locked && p.front.as_ref().is_some_and(|f| f.app.id == "calculator")); }
    fn phone() -> Phone { let mut p = Phone::new(384.0, 832.0, 3.0, Box::new(Demo::new())); p.lock(); run(&mut p, 1.0); p }
    fn run(p: &mut Phone, s: f32) { for _ in 0..(s * 100.0) as u32 { p.tick(0.01); } }
    fn drag(p: &mut Phone, a: [f32; 2], b: [f32; 2]) { p.touch(Touch::Down, a[0], a[1]); for i in 1..=12 { let k = i as f32 / 12.0; p.tick(0.01); p.touch(Touch::Move, a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k); } p.touch(Touch::Up, b[0], b[1]); run(p, 1.2); }
    fn code(p: &mut Phone, c: &str) { for d in c.chars() { p.does(Msg::Digit(d)); } run(p, 0.5); }
    #[test] fn an_app_that_comes_back_while_it_leaves_is_there() {
        let mut p = phone(); p.unlock(); run(&mut p, 1.0); p.launch("mechat"); run(&mut p, 1.0); p.go_home([0.0; 2]); run(&mut p, 0.05); p.came(""); p.came("mechat"); assert!(p.front.is_none()); run(&mut p, 2.0); assert_eq!(p.front.as_ref().unwrap().app.id, "mechat");
        p.go_home([0.0; 2]); run(&mut p, 0.05); p.came("mechat"); p.came(""); run(&mut p, 2.0); assert!(p.front.is_none(), "what was said last counts"); assert!(p.again.is_none());
    }
    /// Whatever was done to it: once nobody touches it, nothing moves, and the phone can sleep between two pictures.
    #[test] fn after_everything_it_comes_to_rest() {
        let mut worst: Vec<(usize, u64, Vec<String>, String)> = vec![]; for seed in 1..=if std::env::var("LONG").is_ok() { 20000 } else { 1200u64 } {
            let mut r = seed.wrapping_mul(0x9e3779b97f4a7c15); let mut n = |m: u32| { r ^= r << 13; r ^= r >> 7; r ^= r << 17; ((r >> 33) as u32) % m };
            let mut p = phone(); p.unlock(); run(&mut p, 1.0); let mut did: Vec<String> = vec![];
            for _ in 0..12 { let ids = ["videos", "settings", "market", "notes", "music", "photos"]; let id = ids[n(6) as usize]; let k = n(22); match k {
                0..=2 => { p.launch(id); did.push(format!("launch {id}")); } 3 | 4 => { p.came(id); did.push(format!("came {id}")); } 5 => { p.go_home([0.0, 0.0]); did.push("go_home".into()); } 6 => { p.home_now(); did.push("home_now".into()); }
                7 => { p.back(); did.push("back".into()); } 8 => { p.slept(true); run(&mut p, n(20) as f32 / 10.0); p.slept(false); did.push("slept".into()); } 9 => { p.lock(); did.push("lock".into()); } 10 => { if n(2) == 0 { p.greeted(n(2) == 0); } else { p.unlock(); } did.push("unlock".into()); }
                11 => { p.volume_shown(Some((0, 0.4))); did.push("volume".into()); } 12 => { let l = crate::pages::THERE; let to = l[n(l.len() as u32) as usize].3; p.launch("settings"); p.does(Msg::Go("page".into(), to.into())); did.push(format!("page {to}")); for _ in 0..4 { run(&mut p, 0.4); let (x, y) = (20.0 + n(340) as f32, 90.0 + n(700) as f32); p.touch(Touch::Down, x, y); p.tick(0.02); p.touch(Touch::Up, x, y); if p.writes() { p.key(&ui::Key { name: "a".into(), text: "a".into(), ..Default::default() }); } p.draw(&mut Rec::new(384, 832, 1.0)); } } 13 => { let b = p.host.sys().charging; p.host.sys_mut().charging = !b; did.push("charge".into()); }
                14 => { p.visited(id); did.push(format!("visited {id}")); } 15 => { p.renew(); did.push("renew".into()); } _ => { let e = |n: u32, m: f32| match n % 5 { 0 => 3.0, 1 => m - 3.0, _ => (n / 5) as f32 % m }; let (a, b) = ([e(n(9000), 384.0), e(n(9000), 832.0)], [e(n(9000), 384.0), e(n(9000), 832.0)]);
                    p.touch(Touch::Down, a[0], a[1]); for i in 1..=8 { p.tick(0.01 + n(8) as f32 * 0.01); let q = i as f32 / 8.0; if k < 21 { p.touch(Touch::Move, a[0] + (b[0] - a[0]) * q, a[1] + (b[1] - a[1]) * q); } } p.touch(if n(8) == 0 { Touch::Cancel } else { Touch::Up }, b[0], b[1]); did.push(format!("{} {a:?} {b:?}", if k < 21 { "drag" } else { "tap" })); }
            } run(&mut p, n(15) as f32 / 10.0); }
            // (what is drawn has nothing to ask for any more: it is drawn as on the phone, only not as often)
            let step = |p: &mut Phone, n: usize, each: usize| (0..n).filter(|i| { let m = p.tick(0.01); if i % each == 0 { p.draw(&mut Rec::new(384, 832, 1.0)); } m }).count();
            step(&mut p, 1200, 40); let y = p.why(); /* (icons that wobble until they are let go, a page that waits for the net) */ if step(&mut p, 20, 1) == 20 && !y.split(", ").any(|x| matches!(x, "market" | "page" | "edit")) { worst.push((did.len(), seed, did.clone(), y)); }
            did.push("asleep".into()); p.slept(true); step(&mut p, 400, 40); if step(&mut p, 20, 1) == 20 { worst.push((did.len(), seed, did, format!("asleep: {}", p.why()))); }
        }
        let mut l = std::collections::BTreeMap::new(); for w in &worst { *l.entry(w.3.clone()).or_insert(0) += 1; } assert!(worst.is_empty(), "{} never rest: {l:?}\n{:#?}", worst.len(), worst[0]);
    }
    /// The first meeting, by somebody who touches everything.
    #[test] fn the_setup_bears_every_hand() {
        for seed in 1..=if std::env::var("LONG").is_ok() { 4000 } else { 150u64 } {
            let mut r = seed.wrapping_mul(0x9e3779b97f4a7c15); let mut n = |m: u32| { r ^= r << 13; r ^= r >> 7; r ^= r << 17; ((r >> 33) as u32) % m }; let mut p = phone(); p.unlock(); p.begin(["it", "en", "ja", "de"][n(4) as usize], None); run(&mut p, 1.0);
            for _ in 0..80 { let (x, y) = (n(384) as f32, if n(3) > 0 { 640.0 + n(180) as f32 } else { n(832) as f32 }); match n(12) { 0 => p.back(), 1 => { let (a, b) = (n(384) as f32, n(832) as f32); drag(&mut p, [x, y], [a, b]) } 2 => { p.slept(true); run(&mut p, 0.5); p.slept(false); } 3 => { for c in ["1", "a", "@", "backspace", "enter"] { p.key(&ui::Key { name: c.into(), text: if c.len() == 1 { c.into() } else { String::new() }, ..Default::default() }); } }
                _ => { p.touch(Touch::Down, x, y); p.tick(0.02); p.touch(Touch::Up, x, y); } } run(&mut p, n(8) as f32 / 10.0); p.draw(&mut Rec::new(384, 832, 1.0)); }
        }
    }
    #[test] fn a_held_tile_opens() {
        let mut p = phone(); p.unlock(); run(&mut p, 1.5); drag(&mut p, [330.0, 4.0], [330.0, 560.0]); run(&mut p, 1.0); let at = |p: &Phone, k: u64| { let q = &p.pans[Over::Control as usize]; let r = q.ui.rect_of(k).unwrap(); [q.r.x + r.cx(), q.r.y + r.cy()] };
        for (k, what) in [(ui::key_of(("deck", "net")), "net"), (ui::key_of(("tall", Some("sun.fill"))), "light"), (ui::key_of(("tall", Some("speaker"))), "volume"), (ui::key_of(("round", "timer")), "timer")] {
            let [x, y] = at(&p, k); let was = p.host.sys().light; p.touch(Touch::Down, x, y); run(&mut p, 0.7); p.touch(Touch::Up, x, y); run(&mut p, 0.8); assert_eq!(p.deck.as_ref().map(|d| d.what), Some(what)); assert!(p.grab == Grab::None && p.top() == Some(Over::Control) && p.host.sys().light == was, "{what}");
            // the way back leads to the control centre first, and a tap beside the card does the same
            if what == "net" { p.back(); } else { p.touch(Touch::Down, 20.0, 790.0); p.touch(Touch::Up, 20.0, 790.0); } run(&mut p, 1.2); assert!(p.deck.is_none() && p.top() == Some(Over::Control), "{what}");
        }
        // five minutes, and the clock is there; one that has nothing more to say is pressed as ever
        let [x, y] = at(&p, ui::key_of(("round", "timer"))); p.touch(Touch::Down, x, y); run(&mut p, 0.7); p.touch(Touch::Up, x, y); run(&mut p, 0.8); let d = p.deck.as_ref().unwrap(); let r = d.pan.ui.rect_of(ui::key_of(("min", 5u32))).unwrap(); let (x, y) = (d.to.x + r.cx(), d.to.y + r.cy()); p.host.log(); p.touch(Touch::Down, x, y); p.touch(Touch::Up, x, y); let l = p.host.log(); assert!(l.iter().any(|s| s == "word clock timer:300"), "{l:?}"); run(&mut p, 1.2); assert!(p.deck.is_none() && p.top().is_none() && p.front.as_ref().unwrap().app.id == "clock");
    }
    /// The next one is opened while the last one is still on its way home: both move, neither has its icon there twice, and the new one stays.
    #[test] fn one_goes_while_the_next_one_comes() {
        let mut p = phone(); p.unlock(); run(&mut p, 1.5); p.launch("notes"); run(&mut p, 1.0); p.go_home([0.0; 2]); run(&mut p, 0.08); p.launch("calculator"); run(&mut p, 0.05);
        assert!(p.leaving.iter().any(|w| w.app.id == "notes" && w.r.moving()) && p.front.as_ref().is_some_and(|w| w.app.id == "calculator" && w.r.moving())); let gone = |p: &Phone, i: &str| p.home.gone.iter().any(|g| g == i); assert!(gone(&p, "notes") && gone(&p, "calculator"));
        /* (Android says late that the home screen was there in between) */ p.came(""); run(&mut p, 2.0); assert!(p.leaving.is_empty() && !gone(&p, "notes")); assert_eq!(p.front.as_ref().unwrap().app.id, "calculator");
    }
    /// Three in a row, each opened while the one before is still going home: its icon is back among the others at once, not on top of the milk.
    #[test] fn three_in_a_row() {
        let mut p = phone(); p.unlock(); run(&mut p, 1.5); for a in ["notes", "calculator"] { p.launch(a); run(&mut p, 0.5); p.go_home([0.0, -900.0]); run(&mut p, 0.22); } p.launch("files"); run(&mut p, 0.6);
        assert!(p.leaving.is_empty(), "{:?}", p.leaving.iter().map(|l| (l.app.id.clone(), l.r.rect(), l.seat, l.lain)).collect::<Vec<_>>()); assert_eq!(p.home.gone, vec!["files".to_string()]); assert_eq!(p.front.as_ref().unwrap().app.id, "files");
    }
    /// The page is turned while an app goes home: it goes aside with its page, and lies in its icon in the end.
    #[test] fn goes_with_its_page() {
        let mut p = phone(); p.unlock(); run(&mut p, 1.5); p.launch("notes"); run(&mut p, 1.0); p.go_home([0.0; 2]); run(&mut p, 0.3); assert!(!p.leaving.is_empty());
        let (d, w) = (|p: &Phone| { let l = &p.leaving[0]; let q = p.seat_of(l).unwrap(); (l.r.rect().cx() - q.cx(), l.lost) }, p.w); let was = d(&p).0; p.touch(Touch::Down, 330.0, 420.0); for x in [310.0, 250.0, 180.0, 120.0] { p.touch(Touch::Move, x, 420.0); p.tick(1.0 / 240.0); if let Some(l) = p.leaving.first() { assert!(!l.lost); let n = d(&p).0; assert!((n - was).abs() < 14.0, "{n} {was}"); } } p.touch(Touch::Up, 60.0, 420.0); run(&mut p, 0.1);
        if let Some(l) = p.leaving.first() { assert!(!l.lost && l.r.rect().cx() < w * 0.9); } run(&mut p, 1.2); assert!(p.leaving.is_empty() && p.home.gone.is_empty()); assert_eq!(p.home.now(), 2);
    }
    /// The line at the lower edge: at its place over an app, along with it when it is pulled, and back down in the end.
    #[test] fn the_line_goes_along() {
        let mut p = Phone::new(384.0, 832.0, 3.0, { let mut d = Demo::new(); d.drawn = true; Box::new(d) }); p.unlock(); run(&mut p, 1.5); let low = 832.0 - LINE; assert!((p.line.x[1] - low).abs() < 0.1 && !p.lies()); p.launch("notes"); run(&mut p, 1.5); assert!(p.lies());
        p.touch(Touch::Down, 192.0, 826.0); run(&mut p, 0.2); for y in [800.0, 740.0, 660.0, 580.0] { p.touch(Touch::Move, 192.0, y); run(&mut p, 0.05); } assert!(!p.lies() && p.line.x[1] < low - 40.0 && p.line.x[2] < 125.0, "{:?}", p.line.x); p.touch(Touch::Up, 192.0, 560.0); run(&mut p, 1.5); assert!((p.line.x[1] - low).abs() < 0.3 && (p.line.x[2] - 136.0).abs() < 0.3, "{:?}", p.line.x);
        // (on the home screen it gives way to the finger a little, and everything draws together)
        p.go_home([0.0; 2]); run(&mut p, 1.5); p.touch(Touch::Down, 192.0, 826.0); for y in [800.0, 760.0, 720.0] { p.touch(Touch::Move, 192.0, y); run(&mut p, 0.05); } assert!(p.line.x[1] < low - 5.0); p.touch(Touch::Up, 192.0, 720.0); run(&mut p, 3.0); assert!((p.line.x[1] - low).abs() < 0.3);
    }
    #[test] fn what_lies_over_the_lock_goes_away_first() { let mut p = phone(); drag(&mut p, [330.0, 4.0], [330.0, 560.0]); assert_eq!(p.top(), Some(Over::Control)); drag(&mut p, [192.0, 828.0], [192.0, 420.0]); assert_eq!(p.top(), None); assert!(p.locked && p.pad.goal() < 0.5); drag(&mut p, [192.0, 828.0], [192.0, 420.0]); assert!(p.locked && p.pad.goal() > 0.5); }
    #[test] fn a_sim_card_that_is_shut_asks_once() {
        let mut p = phone(); p.host.sys_mut().sim = "pin".into(); run(&mut p, 1.0); assert!(p.setup.is_none(), "over the lock"); code(&mut p, "123456"); run(&mut p, 2.0); assert!(p.setup.is_some());
        let put = |p: &mut Phone, w: &str| { for d in w.chars() { p.key(&ui::Key { name: d.to_string(), text: d.to_string(), ..Default::default() }); } run(p, 0.3); }; let next = |p: &mut Phone| { p.touch(Touch::Down, 192.0, 771.0); run(p, 0.05); p.touch(Touch::Up, 192.0, 771.0); run(p, 0.6); };
        put(&mut p, "123"); next(&mut p); assert_ne!(p.host.sys().sim_said, "asks", "three digits are none"); put(&mut p, "4"); next(&mut p); assert_eq!(p.host.sys().sim_said, "asks"); p.host.sys_mut().sim_said = "ok".into(); p.host.sys_mut().sim = "ready".into(); run(&mut p, 5.0); assert!(p.setup.is_none());
        // (sent away, it stays away until the next start)
        p.host.sys_mut().sim = "puk".into(); p.host.sys_mut().sim_said.clear(); run(&mut p, 1.0); assert!(p.setup.is_some()); put(&mut p, "12345678"); next(&mut p); for c in ["5555", "5556"] { put(&mut p, c); next(&mut p); } assert_ne!(p.host.sys().sim_said, "asks", "the two were not the same"); p.key(&ui::Key { name: "escape".into(), ..Default::default() }); run(&mut p, 6.0); assert!(p.setup.is_none());
    }
    #[test] fn a_phone_that_rests_is_still_until_something_comes() { let mut p = phone(); p.ambient = true; p.slept(true); run(&mut p, 2.0); assert!(!p.tick(0.01), "it goes on drawing"); p.host.sys_mut().time = [10, 7]; p.slept(false); run(&mut p, 1.0); assert!(p.locked && p.awake.val() > 0.99); }
    #[test] fn a_finger_that_the_sensor_takes_still_brings_the_keys() {
        // (up from the lower edge, slowly and quickly: the sensor begins at 667)
        for n in [3, 30] { let mut p = phone(); p.touch(Touch::Down, 192.0, 720.0); for i in 1..=n { p.touch(Touch::Move, 192.0, 720.0 - 52.0 * i as f32 / n as f32); run(&mut p, 0.012); } p.touch(Touch::Cancel, 192.0, 668.0); run(&mut p, 1.5); assert!(p.locked && p.pad.val() > 0.99, "half open: {}", p.pad.val()); code(&mut p, "123456"); assert!(!p.locked); }
        // whoever goes down again wanted something else; and the keys that are pushed away do not stop on their way
        let mut p = phone(); p.touch(Touch::Down, 192.0, 600.0); for y in [560.0, 580.0, 640.0, 700.0] { p.touch(Touch::Move, 192.0, y); run(&mut p, 0.012); } p.touch(Touch::Cancel, 192.0, 700.0); run(&mut p, 1.5); assert!(p.locked && p.pad.val() < 0.01 && p.lock.val() > 0.99);
        drag(&mut p, [192.0, 720.0], [192.0, 300.0]); run(&mut p, 1.0); assert!(p.pad.val() > 0.99); p.touch(Touch::Down, 192.0, 60.0); for y in [120.0, 200.0, 300.0] { p.touch(Touch::Move, 192.0, y); run(&mut p, 0.012); } p.touch(Touch::Cancel, 192.0, 300.0); run(&mut p, 1.5); assert!(p.pad.val() < 0.01 || p.pad.val() > 0.99, "it hangs at {}", p.pad.val()); }
    #[test] fn a_page_that_a_link_opens_has_our_letters() { let mut p = phone(); p.unlock(); p.launch("market"); p.does(Msg::Go("shop".into(), "to updates".into())); assert!(p.shop.pans.borrow().len() > 1 && p.shop.pans.borrow().iter().all(|x| x.ui.round)); }
    #[test] fn the_pile_leaves_as_it_was() { let mut p = phone(); let draw = |p: &mut Phone| p.draw(&mut Rec::new(384, 832, 1.0)); draw(&mut p); assert!(p.notes.many() > 1); let y = |p: &Phone| p.notes.rect(1, p.w).y - p.notes.rect(0, p.w).y; let was = y(&p); p.unlock(); run(&mut p, 0.05); draw(&mut p); assert!((y(&p) - was).abs() < 2.0, "{} {was}", y(&p)); run(&mut p, 2.0); draw(&mut p); assert!(!p.notes.low); }
    #[test] fn only_the_right_code_opens() { let mut p = phone(); code(&mut p, "111111"); assert!(p.locked && p.typed.is_empty()); code(&mut p, "123456"); assert!(!p.locked); }
    /// Where the digits are on the pad of the lock (as mobile/rom/walk.sh knows them).
    fn at_digit(d: char) -> [f32; 2] { if d == '0' { return [192.0, 590.0]; } let i = d as u8 - b'1'; [92.0 + (i % 3) as f32 * 100.0, 317.0 + (i / 3) as f32 * 91.0] }
    #[test] fn a_phone_that_stutters_loses_no_touch() {
        for (every, step) in [(1, 0.6), (3, 0.6), (6, 1.4), (1, 3.0), (2, 0.05)] {
            let mut p = phone(); p.touch(Touch::Down, 192.0, 700.0); p.tick(step); p.touch(Touch::Move, 192.0, 500.0); p.touch(Touch::Move, 192.0, 200.0); p.touch(Touch::Up, 192.0, 200.0); p.tick(step); assert!(p.pad.goal() > 0.5, "{every} {step}: no pad");
            for (i, d) in "123456".chars().enumerate() { let [x, y] = at_digit(d); p.touch(Touch::Down, x, y); if every == 1 { p.tick(step); } p.touch(Touch::Up, x, y); if i % every == 0 { p.tick(step); } } run(&mut p, 0.5); assert!(!p.locked, "{every} {step}: {:?}", p.typed);
        }
    }
    #[test] fn who_calls_is_seen_over_the_lock_and_the_lock_is_there_again() {
        let mut p = Phone::new(384.0, 832.0, 3.0, { let mut d = Demo::new(); d.drawn = true; Box::new(d) }); p.lock(); run(&mut p, 1.0); assert!(!p.calm()); p.visited("phone"); run(&mut p, 1.0); assert!(p.locked && p.calm(), "the call is hidden"); assert_eq!(p.front.as_ref().unwrap().app.id, "phone");
        // (no way from there into the phone; the control centre opens as it does over the lock, and closes again)
        drag(&mut p, [330.0, 4.0], [330.0, 560.0]); assert_eq!(p.top(), Some(Over::Control)); assert!(!p.calm()); drag(&mut p, [192.0, 826.0], [192.0, 400.0]); run(&mut p, 1.0); assert_eq!(p.top(), None); assert!(p.calm() && p.visit.is_some()); p.came("notes"); assert_eq!(p.front.as_ref().unwrap().app.id, "phone");
        drag(&mut p, [192.0, 826.0], [192.0, 400.0]); run(&mut p, 1.0); assert!(p.locked && !p.calm() && p.front.is_none() && p.visit.is_none());
        // it goes by itself, or the phone is shut meanwhile
        p.visited("clock"); run(&mut p, 0.6); assert!(p.calm()); p.visited(""); run(&mut p, 0.6); assert!(p.locked && !p.calm() && p.front.is_none());
        p.visited("camera"); run(&mut p, 0.6); p.lock(); run(&mut p, 0.6); assert!(p.locked && !p.calm() && p.front.is_none());
        // what was open before is there again after the code, and an open phone knows no visits
        code(&mut p, "123456"); run(&mut p, 1.0); p.launch("notes"); run(&mut p, 1.0); p.lock(); p.visited("phone"); run(&mut p, 0.6); p.home_now(); run(&mut p, 0.6); assert!(p.locked); code(&mut p, "123456"); run(&mut p, 1.0); assert_eq!(p.front.as_ref().unwrap().app.id, "notes"); p.visited("phone"); assert_eq!(p.front.as_ref().unwrap().app.id, "notes");
    }
    fn note(id: u32, pop: f64, acts: &[(&str, u8)]) -> crate::host::Note { crate::host::Note { id, app: "mechat".into(), title: "Anna".into(), text: "Vieni?".into(), pop, acts: acts.iter().map(|a| (a.0.to_string(), a.1)).collect(), ..Default::default() } }
    #[test] fn there_is_one_clock_only() {
        let mut p = phone(); p.known(); p.unlock(); run(&mut p, 1.5); assert!(!p.hangs()); p.touch(Touch::Down, 80.0, 4.0); for y in [30.0, 60.0, 90.0] { p.touch(Touch::Move, 82.0, y); run(&mut p, 0.03); } assert!(p.hangs()); p.touch(Touch::Move, 82.0, 400.0); run(&mut p, 0.05); p.touch(Touch::Up, 82.0, 400.0); run(&mut p, 1.0); assert!(p.hangs());
        p.host.sys_mut().cast = "3".into(); assert!(!p.hangs()); p.host.sys_mut().cast = "0:12".into(); assert!(p.hangs()); p.show(Over::Notes, false); run(&mut p, 2.0); assert!(!p.hangs()); p.lock(); run(&mut p, 1.0); p.show(Over::Notes, true); run(&mut p, 1.0); assert!(!p.hangs());
    }
    #[test] fn a_notice_is_answered_where_it_is() {
        let tap = |p: &mut Phone, x: f32, y: f32| { p.touch(Touch::Down, x, y); p.tick(0.02); p.touch(Touch::Up, x, y); p.tick(0.02); }; let mut p = Phone::new(384.0, 832.0, 3.0, Box::new(Demo::telling(vec![note(70, 1.0, &[("Segna come letto", 0), ("Rispondi", 3)]), note(71, 0.0, &[("Archivia", 0)])]))); p.unlock(); p.pop = crate::notes::Pop::default(); p.fresh(); run(&mut p, 1.0); let said = |p: &mut Phone, w: &str| { let l = p.host.log(); assert!(l.iter().any(|s| s == w), "{w}: {l:?}"); };
        assert!(p.pop.on()); let r = p.pop.rect(384.0); tap(&mut p, r.right() - 60.0, r.bottom() - 30.0); run(&mut p, 0.6); assert_eq!(p.top(), Some(Over::Reply)); assert!(p.writes()); for c in "Si".chars() { p.key(&ui::Key { name: c.to_string(), text: c.to_string(), ..Default::default() }); } p.key(&ui::Key::plain("enter")); run(&mut p, 0.8); said(&mut p, "act 70 1 Si"); assert_eq!(p.top(), None); assert!(!p.writes());
        // in the panel the newest one has its buttons; another one gets them when it is held
        p.show(Over::Notes, true); run(&mut p, 0.8); let r = p.notes.rect(0, 384.0); assert!(p.notes.act(1, 200.0, p.notes.rect(1, 384.0).bottom() - 30.0, 384.0).is_none()); let q = p.notes.rect(1, 384.0); p.touch(Touch::Down, q.cx(), q.cy()); run(&mut p, 0.6); p.touch(Touch::Up, q.cx(), q.cy()); run(&mut p, 0.6); let q = p.notes.rect(1, 384.0); assert!(p.notes.act(1, q.cx(), q.bottom() - 30.0, 384.0).is_some() && r.h > p.notes.rect(0, 384.0).h);
        tap(&mut p, q.cx(), q.bottom() - 30.0); said(&mut p, "act 71 0");
        // on a phone that is shut only a call has buttons
        let mut p = Phone::new(384.0, 832.0, 3.0, Box::new(Demo::telling(vec![crate::host::Note { rings: true, ..note(72, 9.0, &[("Rifiuta", 1), ("Rispondi", 2)]) }, note(70, 0.0, &[("Rispondi", 3)])]))); p.lock(); p.fresh(); run(&mut p, 1.0); assert!(p.notes.cards[1].note.acts.is_empty()); let q = p.notes.rect(0, 384.0); tap(&mut p, q.right() - 60.0, q.bottom() - 30.0); said(&mut p, "act 72 1"); assert!(p.locked && p.pad.goal() < 0.5);
    }
    #[test] fn an_icon_that_is_held_offers_what_it_can() {
        let mut p = Phone::new(384.0, 832.0, 3.0, Box::new(Demo::new())); p.unlock(); run(&mut p, 1.0); let cam = p.home.of_app("camera").unwrap(); let hold = |p: &mut Phone| { let r = p.home.of_app("camera").unwrap(); p.touch(Touch::Down, r.cx(), r.cy()); run(p, 0.7); };
        // its lines, and one of them opens the app with a word
        hold(&mut p); assert!(p.quick.as_ref().unwrap().there() && !p.home.edit); p.touch(Touch::Up, cam.cx(), cam.cy()); run(&mut p, 0.5); let (r, _) = p.quick_card().unwrap(); p.host.log(); p.touch(Touch::Down, r.cx(), r.y + 30.0); p.touch(Touch::Up, r.cx(), r.y + 30.0); let l = p.host.log(); assert!(l.iter().any(|s| s == "word camera photo") && !l.iter().any(|s| s == "open camera"), "{l:?}"); run(&mut p, 0.8); assert!(p.quick.is_none() && p.front.as_ref().unwrap().app.id == "camera");
        // beside it: it goes, and nothing else happens
        p.go_home([0.0; 2]); run(&mut p, 1.0); hold(&mut p); p.touch(Touch::Up, cam.cx(), cam.cy()); p.host.log(); p.touch(Touch::Down, 20.0, 780.0); p.touch(Touch::Up, 20.0, 780.0); run(&mut p, 0.8); assert!(p.quick.is_none() && p.front.is_none() && !p.home.edit);
        // the finger goes from the icon to a line and lets go there
        hold(&mut p); let (r, _) = p.quick_card().unwrap(); p.touch(Touch::Move, r.cx(), r.bottom() - 24.0); p.touch(Touch::Move, r.cx(), r.bottom() - 26.0); p.touch(Touch::Up, r.cx(), r.bottom() - 26.0); assert!(p.home.edit); p.back(); run(&mut p, 0.8);
        // pulled to where no line is: the icon comes along
        hold(&mut p); p.touch(Touch::Move, cam.cx(), cam.y - 60.0); assert!(p.quick.is_none() && p.home.held.is_some()); p.touch(Touch::Up, cam.cx(), cam.y - 60.0); run(&mut p, 0.5); p.back();
        // what an app of others offers comes later
        p.quick = Some(crate::quick::Quick::new((0, 0), &crate::host::App { id: "x/y".into(), name: "X".into(), icon: "app".into(), kind: "other", android: true, system: false })); let n = p.quick.as_ref().unwrap().lines.len(); p.offers("x/y", &[("Nuova chat".into(), "quick.0".into(), "0".into())]); assert_eq!(p.quick.as_ref().unwrap().lines.len(), n + 1); p.offers("x/y", &[("Zwei".into(), "quick.0".into(), "0".into())]); assert_eq!(p.quick.as_ref().unwrap().lines.len(), n + 1);
    }
    #[test] fn help_is_called_without_the_code() {
        let mut p = phone(); let say = |p: &mut Phone, x: &str| p.does(Msg::Go("sos".into(), x.into())); p.pad.set(1.0); run(&mut p, 0.6); say(&mut p, "open"); for x in ["1", "1", "3", "erase", "2"] { say(&mut p, x); } run(&mut p, 0.3); assert_eq!(p.sos.as_deref(), Some("112")); assert!(p.typed.is_empty() && p.locked);
        p.unhelped(); run(&mut p, 0.3); assert!(p.unhelped); say(&mut p, "3"); assert!(!p.unhelped); say(&mut p, "close"); assert!(p.sos.is_none() && p.pad.goal() > 0.5); say(&mut p, "open"); say(&mut p, "aid"); run(&mut p, 0.3); assert!(p.aided && p.locked); say(&mut p, "aid"); assert!(!p.aided); say(&mut p, "close"); code(&mut p, "123456"); assert!(!p.locked);
    }
    #[test] fn after_too_many_nothing_can_be_typed_for_a_while() { let mut p = phone(); p.host.sys_mut().hold = 30; code(&mut p, "123456"); assert!(p.locked && p.typed.is_empty()); p.host.sys_mut().hold = 0; code(&mut p, "123456"); assert!(!p.locked); }
    fn offer(p: &mut Phone, x: &str) { p.host.sys_mut().beside.drops.push(crate::host::Drop { x: x.into(), go: "asked".into(), who: "Marco".into(), ..Default::default() }); p.fresh(); run(p, 0.8); }
    #[test] fn what_is_sent_asks_once_the_phone_is_open() {
        let mut p = phone(); offer(&mut p, "1"); assert_eq!(p.top(), None); code(&mut p, "123456"); run(&mut p, 1.0); assert_eq!(p.top(), Some(Over::Drop));
        // (pulled down is a no, and it does not come again; a yes stays there, and the same sheet says how far it is)
        drag(&mut p, [192.0, 560.0], [192.0, 820.0]); assert_eq!(p.top(), None); assert!(p.host.sys().beside.drops.is_empty()); p.fresh(); assert_eq!(p.top(), None);
        offer(&mut p, "2"); assert_eq!(p.top(), Some(Over::Drop)); p.does(Msg::Go("beside".into(), "yes 2".into())); p.fresh(); run(&mut p, 0.5); assert_eq!(p.top(), Some(Over::Drop)); p.does(Msg::Cancel); run(&mut p, 0.5); assert_eq!(p.top(), None); assert_eq!(p.host.sys().beside.drops.len(), 1);
        // (the other one took it back)
        offer(&mut p, "3"); p.host.sys_mut().beside.drops.retain(|d| d.x != "3"); p.fresh(); assert_eq!(p.top(), None);
    }
    #[test] fn the_market_is_a_window_of_ours() {
        let mut p = phone(); code(&mut p, "123456"); run(&mut p, 1.0); p.launch("market"); run(&mut p, 1.0); assert!(p.mine() && p.in_shop() && !p.quiet() && !p.writes()); p.came(""); run(&mut p, 0.5); assert!(p.in_shop());
        p.does(Msg::Go("shop".into(), "to find".into())); run(&mut p, 0.6); assert!(p.writes()); for c in "vlc".chars() { p.key(&ui::Key { name: c.to_string(), text: c.to_string(), ..Default::default() }); } run(&mut p, 0.6); assert_eq!(p.shop.find, "vlc"); let l = p.host.log(); assert!(l.iter().any(|x| x.starts_with("shop ask /api/droid/find?q=vlc&")), "{l:?}"); assert!(!l.iter().any(|x| x.contains("q=vl&")));
        p.back(); run(&mut p, 0.5); assert!(p.in_shop() && !p.writes() && p.shop.way == ["home"]); p.page("petal"); run(&mut p, 1.0); assert!(p.mine() && !p.in_shop() && p.page == "petal"); p.market("updates"); run(&mut p, 1.0); assert!(p.in_shop() && p.shop.way == ["home", "updates"]);
        p.back(); p.back(); run(&mut p, 1.0); assert!(p.front.is_none()); p.host.sys_mut().who.clear(); p.launch("market"); run(&mut p, 0.5); p.does(Msg::Go("shop".into(), "get droid:org.a.b".into())); assert!(p.setup.is_some());
    }
    #[test] fn back_from_the_side_of_an_app() {
        let mut p = Phone::new(384.0, 832.0, 3.0, { let mut d = Demo::new(); d.drawn = true; Box::new(d) }); p.lock(); run(&mut p, 1.0); code(&mut p, "123456"); run(&mut p, 1.0); p.launch("notes"); run(&mut p, 1.5); assert!(p.quiet());
        // the app stays where it is and as it is, the arrow comes over it, and nothing of ours takes the finger
        p.down(382.0, 400.0); for x in [370.0, 340.0, 300.0] { p.moved(x, 402.0); run(&mut p, 0.03); } assert!(p.calm() && !p.quiet() && p.spots() == vec![rect(0.0, 0.0, 1.0, 1.0)] && p.gone.val() > 0.99); p.moved(376.0, 402.0); p.up(376.0, 402.0); run(&mut p, 1.0); assert!(p.quiet() && p.front.is_some(), "not far enough");
        p.down(2.0, 400.0); for x in [20.0, 60.0, 100.0] { p.moved(x, 402.0); run(&mut p, 0.03); } p.up(100.0, 402.0); run(&mut p, 1.0); assert!(p.front.is_none() && p.host.sys().volume >= 0.0);
    }
    #[test] fn a_page_goes_back_with_the_finger() {
        let mut p = phone(); code(&mut p, "123456"); run(&mut p, 1.0); p.launch("settings"); run(&mut p, 1.0); p.page("x>sound"); run(&mut p, 1.0); assert!(p.trail.borrow().len() == 1);
        // not far enough: it stays, and what the phone had said for it too
        p.down(4.0, 400.0); for x in [20.0, 60.0, 100.0] { p.moved(x, 402.0); run(&mut p, 0.05); } assert!(matches!(p.grab, Grab::Turn(_)) && p.turn.val() > 0.15 && p.trail.borrow().len() == 1); run(&mut p, 0.4); p.up(100.0, 402.0); run(&mut p, 1.0); assert!(p.page == "x>sound" && p.turn.val().abs() < 0.01);
        // far enough: the one above, as it was left
        p.down(4.0, 400.0); for x in [20.0, 120.0, 260.0] { p.moved(x, 402.0); run(&mut p, 0.05); } let was = p.turn.val(); p.up(260.0, 402.0); assert!(p.page == "settings" && (p.turn.val() - (was - 1.0)).abs() < 0.02 && p.before.borrow().is_some() && p.set_ui.borrow().ui.root.is_some()); run(&mut p, 1.0); assert!(p.trail.borrow().is_empty() && p.turn.val().abs() < 0.01 && p.before.borrow().is_none());
    }
    #[test] fn a_picker_gets_a_window_and_gives_it_back() {
        let mut p = phone(); code(&mut p, "123456"); run(&mut p, 1.0); p.page("petal"); run(&mut p, 1.0); assert!(p.mine() && p.looks); p.guest("?com.android.photopicker", "Photos"); run(&mut p, 1.0); assert_eq!(p.front.as_ref().unwrap().app.id, "?com.android.photopicker"); assert!(!p.looks);
        p.page("petal"); p.came(""); run(&mut p, 1.0); assert!(p.mine() && p.page == "petal"); assert!(p.home.apps.iter().all(|a| !a.id.starts_with('?')));
    }
    #[test] fn signing_in_later_comes_and_goes_over_what_was_there() {
        let mut p = phone(); code(&mut p, "123456"); run(&mut p, 1.0); p.page("astraid"); run(&mut p, 1.0); assert_eq!(p.page, "astraid"); p.does(Msg::Go("me".into(), "sure".into())); assert!(!p.host.sys().who.is_empty()); p.does(Msg::Go("me".into(), "leave".into())); assert!(p.host.sys().who.is_empty()); run(&mut p, 1.0); assert_eq!(p.page, "settings");
        p.page("astraid"); run(&mut p, 1.0); assert!(p.setup.is_some()); assert_eq!(p.page, "settings"); drag(&mut p, [36.0, 70.0], [36.0, 70.0]); run(&mut p, 1.5); assert!(p.setup.is_none() && p.mine());
    }
}
