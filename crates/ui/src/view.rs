//! What an app says it wants to show. It says it whole each time something
//! changes; what is new, what goes and what moves is found out here, and
//! happens with the springs of SysAnimEngine.
use serde::{Deserialize, Serialize};

/// Something the app wants to hear about; 0: nothing.
pub type Act = u32;

/// The colours of the system: each has a light and a dark side.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Hash)]
pub enum Tone { Text, Text2, Text3, Accent, OnAccent, Window, Side, Card, Field, Line, Hover, Press, Panel, Menu, Red, Orange, Yellow, Green, Mint, Cyan, Blue, Indigo, Purple, Pink, Brown, Gray, White, Black, /// a red that can be read: for words that say what went wrong
    Alarm, /// the chosen colour as it is, also in windows: for what is pressed and moved
    Bright }
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Col { C([f32; 4]), T(Tone, f32) }
impl From<Tone> for Col { fn from(t: Tone) -> Col { Col::T(t, 1.0) } }
impl From<gfx::Color> for Col { fn from(c: gfx::Color) -> Col { Col::C(c.0) } }
impl Col { pub fn a(self, k: f32) -> Col { match self { Col::C(c) => Col::C([c[0], c[1], c[2], c[3] * k]), Col::T(t, a) => Col::T(t, a * k) } } }
pub const NONE: Col = Col::C([0.0; 4]);

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Fill { One(Col), Down(Col, Col), Slant(Col, Col), Linear([f32; 4], Vec<(f32, Col)>), Radial([f32; 3], Vec<(f32, Col)>), Conic([f32; 3], Vec<(f32, Col)>) }
impl From<Tone> for Fill { fn from(t: Tone) -> Fill { Fill::One(t.into()) } }
impl From<Col> for Fill { fn from(c: Col) -> Fill { Fill::One(c) } }
impl From<gfx::Color> for Fill { fn from(c: gfx::Color) -> Fill { Fill::One(c.into()) } }

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Len { Hug, Px(f32), Fill(f32) }
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Side { #[default] Start, Center, End, Fill }
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Spread { #[default] Start, Center, End, Between }
/// How something comes and goes.
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Trans { None, Fade, #[default] Zoom, Pop, Up, Down, Left, Right, Sheet, Grow, /// thrown onto the table; shouted; whispered
    Slam, Loud, Soft, /// a whole page: the next one comes from the right, the one before from the left
    Next, Prev }
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Glass { /// what is behind the window
    Side, Panel, Menu, Bar, Thin, /// what is below it in the same window
    Inner }
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Item { pub title: String, pub symbol: String, pub act: Act, pub keys: String, pub on: bool, pub off: bool, pub red: bool, pub kids: Vec<Item>, pub line: bool }

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Mods {
    pub key: u64, pub w: Option<Len>, pub h: Option<Len>, pub min: [f32; 2], pub max: [f32; 2],
    /// left, top, right, bottom
    pub pad: [f32; 4], pub bg: Option<Fill>, pub rad: [f32; 4], pub line: Option<(f32, Fill)>, pub shadow: Option<(f32, f32, Col)>, pub glass: Option<Glass>,
    pub alpha: Option<f32>, pub zoom: Option<f32>, pub shift: [f32; 2], pub clip: bool,
    pub hover: Option<Col>, pub press: Option<f32>, pub light: bool,
    pub tap: Act, pub twice: Act, pub alt: Act, pub over: Act, pub tip: String, pub menu: Vec<Item>, pub ctx: Vec<Item>, pub drag: Option<String>, pub drop: Act, pub moved: Act, pub pull: Act, pub wheel: Act, /// it has come into sight
    #[serde(default)] pub show: Act, pub keys: Vec<(String, Act)>,
    pub enter: Option<Trans>, pub exit: Option<Trans>, pub wait: f32, pub spring: Option<String>, pub still: bool, /// a list that is one stop for Tab, and the line in it that is chosen
    #[serde(default)] pub one: bool, /// it and what is in it is no bubble: it does not give way, swing or fly
    #[serde(default)] pub comes: bool,
    #[serde(default)] pub rigid: bool, /// part of the title of a window: it can be pressed, but whoever pulls at it moves the window, and it does not give way
    #[serde(default)] pub bar: bool, /// a finger has it: it is at once where it is said to be, and does not swing there
    #[serde(default)] pub held: bool,
    /// a bubble of somebody who speaks: 1 on the left, 2 on the right
    #[serde(default)] pub tail: u8,
    /// what is in it stands on dark (or on light), whatever the rest of the desktop looks like
    #[serde(default)] pub dark: Option<bool>,
    pub off: bool, pub focus: bool, /// place inside a pile, 0 to 1
    pub at: Option<[f32; 2]>, pub cursor: u8, pub sel: bool,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct TPart { pub end: u32, pub col: Option<Col>, pub weight: Option<u16>, pub italic: bool, #[serde(default)] pub mono: bool, #[serde(default)] pub strike: bool }
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct TextView { pub s: String, pub size: f32, pub weight: u16, pub col: Col, pub align: Side, pub lines: u16, pub mono: bool, pub italic: bool, pub track: f32, pub lead: f32, pub digits: bool, /// a change is shown letter by letter
    pub roll: bool, pub parts: Vec<TPart>, /// words that lead somewhere: from, to, where
    #[serde(default)] pub links: Vec<(u32, u32, String)>, /// gets a little smaller before it is cut off
    #[serde(default)] pub fit: bool, /// letters of the clock (`gfx::CLOCKS`, counted from 1)
    #[serde(default)] pub face: u8 }
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Fit { #[default] Contain, Cover, Stretch }
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Draw {
    Rect([f32; 4], f32, Fill), Ring([f32; 4], f32, f32, Fill), Line(Vec<[f32; 2]>, f32, Fill), Shape(Vec<[f32; 2]>, Fill), Arc([f32; 3], [f32; 2], f32, Fill), Svg(String, [f32; 3], Fill), Pen(String, [f32; 3], f32, f32, Fill),
    Text(String, [f32; 2], f32, u16, Side, Col), Symbol(String, [f32; 4], Fill), Pic(String, [f32; 4], f32), Shadow([f32; 4], f32, f32, f32, Col),
}
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct TermRow { pub s: String, /// end (in letters), text colour, ground (0: none), 1 bold 2 slanted 4 underlined
    pub runs: Vec<(u16, u32, u32, u8)> }

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Kind {
    Row { gap: f32, align: Side, spread: Spread }, Column { gap: f32, align: Side, spread: Spread }, Pile,
    /// as many columns of at least this width as there is room for (or exactly `cols`)
    Grid { min: f32, cols: u16, gap: [f32; 2] },
    Scroll { across: bool, bar: bool, end: bool, to: u64, /// hears whether the end is in sight
        #[serde(default)] tells: Act },
    Gap, Rule, Text(TextView), Symbol { name: String, size: f32, col: Fill }, Image { src: String, fit: Fit, tint: Option<Col> },
    Toggle { on: bool, act: Act }, Check { on: bool, round: bool, act: Act }, Slider { v: f32, act: Act, /// a broad bar that is filled, with a symbol in it
        fat: bool, up: bool, symbol: String, marks: u16 }, Segment { items: Vec<String>, sel: u16, act: Act },
    Field { v: String, hint: String, secret: bool, act: Act, done: Act, size: f32, weight: u16, bare: bool, center: bool }, Editor { v: String, lang: String, act: Act, size: f32, numbers: bool, mono: bool, go: u32, /// what is wrong, and in which line
        marks: Vec<(u32, String)>, /// names from elsewhere that can be written here
        names: Vec<String>, /// as high as what is written, up to so many lines (0: it fills its place); then Enter is `done`, and this is said while nothing is written
        #[serde(default)] grow: u16, #[serde(default)] done: Act, #[serde(default)] hint: String, /// words of a colour of their own
    #[serde(default)] ink: Option<Col> },
    Progress { v: Option<f32>, ring: bool, col: Fill }, Canvas { size: [f32; 2], ops: Vec<Draw> }, Term { rows: Vec<TermRow>, cur: Option<[u16; 2]>, size: f32, act: Act, fit: Act }, Waves { v: Vec<f32>, col: Fill },
    Drift { items: Vec<String>, size: f32, rows: u16 }, /// balloons and the like, once; the dust over a hidden word; somebody writes
    Party { what: String, seed: u32, words: String }, Ink { seed: u32, open: bool, col: Fill }, Dots { col: Fill },
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct View { pub kind: Kind, pub m: Mods, pub kids: Vec<View> }

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Val { None, Bool(bool), Num(f64), Str(String), Pt(f32, f32), /// pulled: where it is, how far from where it began; 0 begins, 1 goes on, 2 ends
    Pull([f32; 4], u8), /// dropped here by the person
    Drop(String) }
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Event { pub act: Act, pub val: Val }

/// The number that a key becomes (`Ui::rect_of`).
pub fn key_of(k: impl std::hash::Hash) -> u64 { use std::hash::*; let mut h = std::collections::hash_map::DefaultHasher::new(); k.hash(&mut h); h.finish() | 1 }
impl View {
    pub fn new(kind: Kind) -> View { View { kind, m: Mods::default(), kids: vec![] } }
    pub fn kids(mut self, k: impl IntoIterator<Item = View>) -> View { self.kids.extend(k); self }
    pub fn add(mut self, k: View) -> View { self.kids.push(k); self }
    pub fn add_if(self, on: bool, k: impl FnOnce() -> View) -> View { if on { self.add(k()) } else { self } }
    pub fn key(mut self, k: impl std::hash::Hash) -> View { self.m.key = key_of(k); self }
    pub fn w(mut self, v: f32) -> View { self.m.w = Some(Len::Px(v)); self }
    pub fn h(mut self, v: f32) -> View { self.m.h = Some(Len::Px(v)); self }
    pub fn size(self, w: f32, h: f32) -> View { self.w(w).h(h) }
    pub fn fill_w(mut self) -> View { self.m.w = Some(Len::Fill(1.0)); self }
    pub fn fill_h(mut self) -> View { self.m.h = Some(Len::Fill(1.0)); self }
    pub fn fill(self) -> View { self.fill_w().fill_h() }
    pub fn share(mut self, k: f32) -> View { self.m.w = Some(Len::Fill(k)); self }
    /// as high as what is in it, even if it can scroll
    pub fn hug_h(mut self) -> View { self.m.h = Some(Len::Hug); self }
    pub fn hug(mut self) -> View { self.m.w = Some(Len::Hug); self }
    pub fn min_w(mut self, v: f32) -> View { self.m.min[0] = v; self }
    pub fn min_h(mut self, v: f32) -> View { self.m.min[1] = v; self }
    pub fn max_w(mut self, v: f32) -> View { self.m.max[0] = v; self }
    pub fn max_h(mut self, v: f32) -> View { self.m.max[1] = v; self }
    pub fn pad(mut self, v: f32) -> View { self.m.pad = [v; 4]; self }
    pub fn pad2(mut self, x: f32, y: f32) -> View { self.m.pad = [x, y, x, y]; self }
    pub fn pad4(mut self, l: f32, t: f32, r: f32, b: f32) -> View { self.m.pad = [l, t, r, b]; self }
    pub fn bg(mut self, f: impl Into<Fill>) -> View { self.m.bg = Some(f.into()); self }
    pub fn round(mut self, r: f32) -> View { self.m.rad = [r; 4]; self }
    pub fn round4(mut self, r: [f32; 4]) -> View { self.m.rad = r; self }
    pub fn border(mut self, w: f32, f: impl Into<Fill>) -> View { self.m.line = Some((w, f.into())); self }
    pub fn shadow(mut self, blur: f32, dy: f32, c: impl Into<Col>) -> View { self.m.shadow = Some((blur, dy, c.into())); self }
    pub fn glass(mut self, g: Glass) -> View { self.m.glass = Some(g); self }
    pub fn alpha(mut self, a: f32) -> View { self.m.alpha = Some(a); self }
    pub fn zoom(mut self, a: f32) -> View { self.m.zoom = Some(a); self }
    pub fn dark(mut self, on: bool) -> View { self.m.dark = Some(on); self }
    pub fn shift(mut self, x: f32, y: f32) -> View { self.m.shift = [x, y]; self }
    pub fn clip(mut self) -> View { self.m.clip = true; self }
    pub fn hover(mut self, c: impl Into<Col>) -> View { self.m.hover = Some(c.into()); self }
    pub fn press(mut self, k: f32) -> View { self.m.press = Some(k); self }
    /// Felt as soon as it is touched, and not only when it is let go: keys (`feel::KINDS`).
    pub fn feels(mut self, k: &str) -> View { let i = crate::feel::KINDS.iter().position(|x| *x == crate::feel::named(k)).unwrap_or(0); self.m.keys.push(("feels:".into(), i as Act)); self }
    pub fn light(mut self) -> View { self.m.light = true; self }
    pub fn tap(mut self, a: Act) -> View { self.m.tap = a; self }
    pub fn twice(mut self, a: Act) -> View { self.m.twice = a; self }
    /// The other button.
    pub fn alt(mut self, a: Act) -> View { self.m.alt = a; self }
    pub fn over(mut self, a: Act) -> View { self.m.over = a; self }
    pub fn tip(mut self, t: impl Into<String>) -> View { self.m.tip = t.into(); self }
    pub fn menu(mut self, i: Vec<Item>) -> View { self.m.menu = i; self }
    pub fn ctx(mut self, i: Vec<Item>) -> View { self.m.ctx = i; self }
    pub fn enter(mut self, t: Trans) -> View { self.m.enter = Some(t); self }
    pub fn exit(mut self, t: Trans) -> View { self.m.exit = Some(t); self }
    pub fn trans(self, t: Trans) -> View { self.enter(t).exit(t) }
    pub fn wait(mut self, s: f32) -> View { self.m.wait = s; self }
    pub fn spring(mut self, s: &str) -> View { self.m.spring = Some(s.into()); self }
    pub fn still(mut self) -> View { self.m.still = true; self }
    /// A list of which one line is chosen, and that line: Tab goes there, and next out of the list.
    pub fn one(mut self) -> View { self.m.one = true; self }
    pub fn rigid(mut self) -> View { self.m.rigid = true; self }
    pub fn titlebar(mut self) -> View { self.m.bar = true; self }
    pub fn tail(mut self, t: u8) -> View { self.m.tail = t; self }
    pub fn off(mut self, o: bool) -> View { self.m.off = o; self }
    /// One of the parts that come one after the other when their page is opened (see `Ui::open`).
    pub fn comes(mut self) -> View { self.m.comes = true; self }
    pub fn focus(mut self) -> View { self.m.focus = true; self }
    pub fn at(mut self, x: f32, y: f32) -> View { self.m.at = Some([x, y]); self }
    /// A page of a phone that comes from below over another one, and goes down again with the finger: then this is told.
    /// A finger moves it to the right, and it comes back: what then happens (a message is answered).
    pub fn swipes(mut self, a: Act) -> View { self.m.keys.push(("swipe:".into(), a)); self }
    pub fn falls(mut self, a: Act) -> View { self.m.enter = Some(Trans::Sheet); self.m.exit = Some(Trans::Sheet); self.m.keys.push(("falls:".into(), a)); self }
    /// A field for a mail address, whatever stands in it before something is written: the keyboard keeps small letters and offers no words.
    pub fn mail(mut self) -> View { self.m.keys.push(("mail:".into(), 0)); self }
    /// What is scrolled comes to rest on one of the parts, which are so wide (or high) with the gap between them.
    /// Something that scrolls stops at every page of this size, and never goes past one; who made it hears which one is to be seen.
    pub fn pages(mut self, n: f32) -> View { self.m.keys.push(("pages:".into(), n.round().max(1.0) as Act)); self }
    pub fn steps(mut self, n: f32) -> View { self.m.keys.push(("steps:".into(), n.round() as Act)); self }
    /// A picture that is the same one as another of this name: when that one goes, or this one lies over it, it flies here from there.
    pub fn flies(mut self, name: &str) -> View { let k = key_of(name); self.m.keys.push(("flies:".into(), (k ^ k >> 32) as Act)); self }
    pub fn on_key(mut self, k: &str, a: Act) -> View { self.m.keys.push((k.into(), a)); self }
    pub fn gap(mut self, g: f32) -> View { match &mut self.kind { Kind::Row { gap, .. } | Kind::Column { gap, .. } => *gap = g, Kind::Grid { gap, .. } => *gap = [g, g], _ => {} } self }
    pub fn align(mut self, a: Side) -> View { match &mut self.kind { Kind::Row { align, .. } | Kind::Column { align, .. } => *align = a, Kind::Text(t) => t.align = a, _ => {} } self }
    pub fn spread(mut self, s: Spread) -> View { if let Kind::Row { spread, .. } | Kind::Column { spread, .. } = &mut self.kind { *spread = s; } self }
    fn t(mut self, f: impl FnOnce(&mut TextView)) -> View { if let Kind::Text(t) = &mut self.kind { f(t) } self }
    pub fn weight(mut self, w: u16) -> View { if let Kind::Field { weight, .. } = &mut self.kind { *weight = w; } self.t(|t| t.weight = w) }
    pub fn col(mut self, c: impl Into<Col>) -> View { let c = c.into(); match &mut self.kind { Kind::Symbol { col, .. } | Kind::Progress { col, .. } | Kind::Waves { col, .. } | Kind::Ink { col, .. } | Kind::Dots { col } => *col = c.into(), Kind::Image { tint, .. } => *tint = Some(c), Kind::Text(t) => t.col = c, Kind::Editor { ink, .. } => *ink = Some(c), _ => for k in &mut self.kids { k.inherit(c); } } self }
    /// The colour of the whole goes to the signs and texts in it that have none of their own.
    fn inherit(&mut self, c: Col) { let own = Col::from(Tone::Text); match &mut self.kind { Kind::Symbol { col, .. } if *col == Fill::from(Tone::Text) => *col = c.into(), Kind::Text(t) if t.col == own => t.col = c, _ => {} } for k in &mut self.kids { k.inherit(c); } }
    pub fn paint(mut self, f: impl Into<Fill>) -> View { if let Kind::Symbol { col, .. } | Kind::Progress { col, .. } | Kind::Waves { col, .. } | Kind::Ink { col, .. } | Kind::Dots { col } = &mut self.kind { *col = f.into(); } self }
    pub fn lines(self, n: u16) -> View { self.t(|t| t.lines = n) }
    /// On one line, and a little smaller if there is no room.
    pub fn fits(self) -> View { self.t(|t| { t.lines = 1; t.fit = true; }) }
    pub fn center(self) -> View { self.align(Side::Center) }
    pub fn mono(self) -> View { self.t(|t| t.mono = true) }
    /// In letters of the clock, by their name.
    pub fn face(self, name: &str) -> View { let n = gfx::clock_face(name); self.t(|t| t.face = n) }
    pub fn digits(self) -> View { self.t(|t| t.digits = true) }
    pub fn roll(self) -> View { self.t(|t| { t.roll = true; t.digits = true }) }
    /// rolls, but each digit keeps its own width
    pub fn flow(self) -> View { self.t(|t| { t.roll = true; t.digits = false }) }
    pub fn track(self, v: f32) -> View { self.t(|t| t.track = v) }
    pub fn lead(self, v: f32) -> View { self.t(|t| t.lead = v) }
}

pub fn row() -> View { View::new(Kind::Row { gap: 8.0, align: Side::Center, spread: Spread::Start }) }
pub fn column() -> View { View::new(Kind::Column { gap: 8.0, align: Side::Start, spread: Spread::Start }) }
pub fn pile() -> View { View::new(Kind::Pile) }
pub fn grid(min: f32) -> View { View::new(Kind::Grid { min, cols: 0, gap: [12.0, 12.0] }) }
pub fn columns(n: u16) -> View { View::new(Kind::Grid { min: 0.0, cols: n, gap: [12.0, 12.0] }) }
pub fn scroll(v: View) -> View { View::new(Kind::Scroll { across: false, bar: true, end: false, to: 0, tells: 0 }).add(v) }
/// Rows on a drum that turns under the finger and stands still on one of them: `high` is a row, `at` the one that is chosen, `act`
/// hears of every one that passes.
pub fn drum(rows: Vec<View>, high: f32, at: usize, act: Act) -> View {
    let mut v = View::new(Kind::Scroll { across: false, bar: false, end: false, to: key_of(at as u32), tells: act }).h(high * 5.0); v.m.keys.push(("drum:".into(), high.round() as Act)); v.m.rigid = true;
    let mut c = column().gap(0.0).align(Side::Fill).fill_w(); c.m.pad = [0.0, high * 2.0, 0.0, high * 2.0]; v.add(c.kids(rows.into_iter().enumerate().map(|(i, r)| pile().h(high).fill_w().key(i as u32).add(r)).collect::<Vec<_>>()))
}
pub fn scroll_x(v: View) -> View { View::new(Kind::Scroll { across: true, bar: false, end: false, to: 0, tells: 0 }).add(v) }
pub fn gap() -> View { View::new(Kind::Gap) }
pub fn space(v: f32) -> View { View::new(Kind::Gap).size(v, v) }
pub fn rule() -> View { View::new(Kind::Rule) }
pub fn text(s: impl Into<String>, size: f32) -> View { View::new(Kind::Text(TextView { s: s.into(), size, weight: 400, col: Tone::Text.into(), align: Side::Start, lines: 0, mono: false, italic: false, track: 0.0, lead: 1.4, digits: false, roll: false, parts: vec![], links: vec![], fit: false, face: 0 })) }
/// Icons of apps that go by in rows, each the other way, and fade at the sides.
pub fn party(what: &str, seed: u32, words: &str) -> View { View::new(Kind::Party { what: what.into(), seed, words: words.into() }).still() }
pub fn ink(open: bool, seed: u32) -> View { View::new(Kind::Ink { seed, open, col: Tone::Text.into() }) }
pub fn dots() -> View { View::new(Kind::Dots { col: Tone::Text2.into() }) }
pub fn drift(items: Vec<String>, size: f32, rows: u16) -> View { View::new(Kind::Drift { items, size, rows: rows.max(1) }) }
pub fn symbol(n: impl Into<String>, size: f32) -> View { View::new(Kind::Symbol { name: n.into(), size, col: Tone::Text.into() }) }
pub fn image(src: impl Into<String>) -> View { View::new(Kind::Image { src: src.into(), fit: Fit::Contain, tint: None }) }
pub fn cover(src: impl Into<String>) -> View { View::new(Kind::Image { src: src.into(), fit: Fit::Cover, tint: None }) }
pub fn toggle(on: bool, act: Act) -> View { View::new(Kind::Toggle { on, act }) }
pub fn slider(v: f32, act: Act) -> View { View::new(Kind::Slider { v, act, fat: false, up: false, symbol: String::new(), marks: 0 }) }
pub fn segment(items: &[&str], sel: usize, act: Act) -> View { View::new(Kind::Segment { items: items.iter().map(|s| s.to_string()).collect(), sel: sel as u16, act }) }
pub fn field(v: impl Into<String>, hint: impl Into<String>, act: Act) -> View { View::new(Kind::Field { v: v.into(), hint: hint.into(), secret: false, act, done: 0, size: if gfx::Letters::now() { 14.0 } else { 13.0 }, weight: 400, bare: false, center: false }) }
pub fn progress(v: Option<f32>) -> View { View::new(Kind::Progress { v, ring: false, col: Tone::Accent.into() }) }
pub fn ring(v: Option<f32>, size: f32) -> View { View::new(Kind::Progress { v, ring: true, col: Tone::Accent.into() }).size(size, size) }
pub fn canvas(w: f32, h: f32, ops: Vec<Draw>) -> View { View::new(Kind::Canvas { size: [w, h], ops }) }
