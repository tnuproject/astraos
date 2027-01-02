//! The toolkit: a window says what it shows (`view`), and this keeps it,
//! moves it, draws it, and tells what the user does with it.
pub mod feel;
pub use feel::{feel, felt};
pub mod liquid;
pub use liquid::Liquid;
pub mod qr;
pub mod code;
pub mod draw;
pub mod edit;
pub mod kit;
pub mod node;
pub mod party;
pub mod theme;
pub mod view;
pub use draw::shine;
pub use draw::Behind;
pub use kit::*;
pub use theme::Theme;
pub use view::*;

use gfx::{rect, Rec, Rect};
use node::{Ex, Node};
use sysanim::{Gel, Scroller, Speed, Spring};

#[derive(Clone, Default, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Key { pub name: String, pub text: String, pub cmd: bool, pub ctrl: bool, pub alt: bool, pub shift: bool, pub repeat: bool }
impl Key {
    pub fn combo(&self) -> String { format!("{}{}{}{}{}", if self.cmd { "cmd+" } else { "" }, if self.ctrl && !self.cmd { "ctrl+" } else { "" }, if self.alt { "alt+" } else { "" }, if self.shift && self.name.len() > 1 || self.shift && (self.cmd || self.ctrl || self.alt) { "shift+" } else { "" }, self.name) }
    pub fn plain(name: &str) -> Key { Key { name: name.into(), ..Default::default() } }
}
/// What comes out: for the app, or for the system around the window.
#[derive(Clone, Debug, PartialEq)]
pub enum Out { Event(Event), Menu(Vec<Item>, Rect, bool), Copy(String), Paste, Drag(String, Rect), Drop(Act), /// to be read aloud
    Say(String) }
/// What the menu of a text field does; the text itself sees to it (`text_do`), the app hears nothing of it.
pub const SAY: Act = u32::MAX - 10; pub const CUT: Act = u32::MAX - 9; pub const COPY: Act = u32::MAX - 8; pub const PASTE: Act = u32::MAX - 7; pub const ALL: Act = u32::MAX - 6; pub const UNDO: Act = u32::MAX - 5; pub const REDO: Act = u32::MAX - 4;
pub fn is_text(a: Act) -> bool { (SAY..=REDO).contains(&a) }
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Cursor { #[default] Arrow, Hand, Text, Grab, Grabbing, Wait, Cross, EastWest, NorthSouth }

/// What is in front of the caret (the last bit of it), what kind of field it is ("", mail, secret, code), whether Enter makes a line or does something, and whether something is chosen.
#[derive(Clone, PartialEq, Debug)] pub struct Pen { pub before: String, pub kind: &'static str, pub lines: bool, pub go: bool, pub chosen: bool }
impl Pen { /// for Kotlin
    pub fn json(&self) -> String { let q = |s: &str| { let mut o = String::from("\""); for c in s.chars() { match c { '"' => o.push_str("\\\""), '\\' => o.push_str("\\\\"), c if (c as u32) < 32 => o.push_str(&format!("\\u{:04x}", c as u32)), c => o.push(c) } } o.push('"'); o }; format!("{{\"before\":{},\"kind\":\"{}\",\"lines\":{},\"go\":{},\"chosen\":{}}}", q(&self.before), self.kind, self.lines, self.go, self.chosen) } }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Grab { None, Term(u32), Tap(u32, [f32; 2]), Slide(u32), Segment(u32), Edit(u32, u8), Bar(u32, f32), Pull(u32, [f32; 2]) }

/// So much of the end of a password is the eye that shows it.
pub(crate) const EYE: f32 = 42.0;
/// On a phone: there is something in it to be shown, and room for the eye.
pub(crate) fn eyed(e: &Ex, w: f32) -> bool { feel::hand() && w > 130.0 && matches!(e, Ex::Edit(e) if !e.s.is_empty()) }
pub struct Ui { /// written in the letters of the desktop itself (`gfx::Letters`)
    /// what is pressed, or swings back from it, and where the finger is
    warm: Vec<(u32, [f32; 2])>, pub round: bool, rest: f32, met: u32, known: Vec<u64>, pub root: Option<Node>, pub w: f32, pub h: f32, pub theme: Theme, pub out: Vec<Out>, ids: u32, hover: Vec<u32>, grab: Grab, pub focus: u32, /// on a phone: the keyboard was sent away, so no field takes the focus by itself until one is touched
    hushed: bool, /// another window is in front: nobody writes here, and no caret is seen
    pub back: bool, ring: bool, pub mouse: Option<[f32; 2]>, now: f64, last: (f64, [f32; 2], u8), pub dirty: bool, still: f32, tipped: bool, pan: Option<u32>, speed: Speed, arrived: u32, waits: bool, /// something is moving
    pub busy: bool, /// the button here (in the window) is a menu just now, as far as this says: it is missing that much
    /// where a thick slider stood when a finger came down on it (on a phone it follows the finger, and does not jump to it)
    slid: [f32; 2], pub follows: bool, pub lent: Option<(Rect, f32)>, /// the last press of the right button found something that has a menu
    pub menued: bool, seen: bool, fit: [u16; 2], /// since when the text cursor has been left alone, and how much of it was seen last
    beat: f64, lit: f32, /// where the text cursor was drawn last: left, top, height
    pub pen: Option<[f32; 3]>, /// a page of glass tiles (`Glass::Thin`) that comes with the finger: how far it is open, and from where the tiles come. What is behind it is blurred already, so the tiles are only painted
    pub open: Option<(f32, [f32; 2])>, /// they come from below, not from above (see `open`)
    pub rises: bool, /// they take their time, one after the other
    pub slow: bool, /// the sheet of a phone that a finger pulls down
    sheet: Option<Sheet>, /// the page of a phone that goes back with the finger
    turn: Option<Turn>, /// a picture on its way from one place to another
    fly: Option<Fly>, /// what a finger moves to the right: which part, and whether it is far enough
    swiped: Option<(u32, bool)> }
/// What flies (a picture by its name; any other part is drawn as it is there), from where, to which part (`old`: the one it was), and how far it is.
struct Fly { src: String, from: Rect, rad: f32, to: u32, old: u32, k: sysanim::Anim }
/// So far something is moved to the right until it counts.
pub const SWIPED: f32 = 58.0;
/// The page, how wide it is, how far the finger has it, and who wants to know. `left`: it was let go, so long is waited yet, and whether it goes.
struct Turn { page: u32, w: f32, far: f32, act: Act, sp: Speed, left: Option<(f32, bool)> }
/// Itself, its veil, how high it is, how far down the finger has it, and what closes it. `left`: it was let go, and so long it is waited for the app to take it away.
struct Sheet { body: u32, veil: u32, high: f32, far: f32, close: Act, sp: Speed, left: Option<f32> }

thread_local! { static PASSED: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) }; static LATER: std::cell::Cell<f32> = const { std::cell::Cell::new(f32::MAX) }; }
/// Time went by in which nothing was drawn (and no `tick` came).
pub fn pass(dt: f32) { PASSED.with(|p| p.set(p.get() + dt as f64)); }
/// Nothing moves now, but something will in `s` seconds.
pub fn later(s: f32) { LATER.with(|l| l.set(l.get().min(s.max(0.001)))); }
/// How soon somebody wants to be asked again; asked once per picture.
pub fn soon() -> f32 { LATER.with(|l| l.replace(f32::MAX)) }
/// The text cursor `t` seconds after the last key: how much of it is seen, and
/// how long that stays so (None: it is changing). It is still most of the time,
/// so that a window with a text field in it costs nothing, and stays on for
/// good when nobody has written for a while.
fn blink(t: f32) -> (f32, Option<f32>) {
    let p = t - 0.55; if p < 0.0 { return (1.0, Some(-p)); } if t > 20.0 { return (1.0, None); } let p = p % 1.15; let soft = |k: f32| k * k * (3.0 - 2.0 * k);
    if p < 0.16 { (1.0 - soft(p / 0.16), None) } else if p < 0.5 { (0.0, Some(0.5 - p)) } else if p < 0.62 { (soft((p - 0.5) / 0.12), None) } else { (1.0, Some(1.15 - p)) }
}

impl Ui {
    pub fn new(w: f32, h: f32, theme: Theme) -> Ui { Ui::with(w, h, theme, gfx::Letters::now()) }
    fn with(w: f32, h: f32, theme: Theme, round: bool) -> Ui { let theme = Theme { quiet: !round, ..theme }; Ui { slid: [0.0; 2], follows: theme.phone.is_some(), lent: None, warm: vec![], round, rest: 0.0, met: 0, known: vec![], root: None, w, h, theme, out: vec![], ids: 0, hover: vec![], grab: Grab::None, focus: 0, hushed: false, back: false, ring: false, mouse: None, now: 0.0, last: (-9.0, [0.0; 2], 0), dirty: true, still: 0.0, tipped: false, pan: None, speed: Speed::default(), arrived: 0, waits: false, busy: false, menued: false, seen: false, fit: [0; 2], beat: 0.0, lit: 1.0, pen: None, open: None, rises: false, slow: false, sheet: None, turn: None, fly: None, swiped: None } }
    /// For windows and apps, whatever the letters around are.
    pub fn plain(w: f32, h: f32, theme: Theme) -> Ui { Ui::with(w, h, theme, false) }
    pub fn set(&mut self, v: View) { let _l = gfx::Letters::round(self.round); let mut was = vec![]; if let Some(r) = &self.root { r.flyers([0.0; 2], &mut was); }
        let ch = match &mut self.root { Some(r) if std::mem::discriminant(&r.kind) == std::mem::discriminant(&v.kind) => r.update(v, &mut self.ids), r => { *r = Some(Node::new(v, &mut self.ids, false)); true } };
        if ch { self.place(self.seen); self.autofocus(); if !was.is_empty() { self.flies(was); } }
    }
    fn flies(&mut self, was: Vec<node::Flyer>) {
        let Some(r) = &self.root else { return }; let mut now = vec![]; r.flyers([0.0; 2], &mut now); let seen = |r: &Rect| r.w > 1.0 && r.cx() > 0.0 && r.cx() < self.w && r.cy() > 0.0 && r.cy() < self.h; let top = |l: &[node::Flyer], a: Act| l.iter().rev().find(|x| x.name == a && seen(&x.r)).copied();
        let Some((a, b)) = now.iter().filter(|x| seen(&x.r)).find_map(|n| { let b = top(&now, n.name)?; let a = top(&was, n.name)?; let far = (a.r.x - b.r.x).abs().max((a.r.y - b.r.y).abs()).max((a.r.w - b.r.w).abs()); (a.id != b.id && far > 1.0).then_some((a, b)) }) else { return }; if !self.seen || sysanim::reduce_motion() { return; }
        let src = match find(r, b.id).map(|n| &n.kind) { Some(Kind::Image { src, .. }) if src.is_empty() => return, Some(Kind::Image { src, .. }) => src.clone(), _ => String::new() };
        let (from, rad) = match self.fly.take() { Some(f) if f.to == a.id => { let k = f.k.val(); now.iter().chain(&was).find(|x| x.id == f.to).map_or((a.r, a.rad), |x| (mix(f.from, x.r, k), f.rad + (x.rad - f.rad) * k)) } _ => (a.r, a.rad) }; let mut k = sysanim::Anim::at(0.0).with(Spring::new(0.36, 0.88)).eps(0.001); k.set(1.0); self.fly = Some(Fly { src, from, rad, to: b.id, old: a.id, k }); self.dirty = true;
        if let Some(n) = self.root.as_mut().and_then(|r| r.find(b.id)) { n.settle(); }
    }
    fn place(&mut self, anim: bool) { let (w, h) = (self.w, self.h); if let Some(r) = &mut self.root { r.place(rect(0.0, 0.0, w, h), anim); } self.waits |= gfx::assets::missed(); self.dirty = true; self.term_fit(); }
    fn term_fit(&mut self) { fn f(n: &Node) -> Option<(Act, [u16; 2])> { if let Kind::Term { size, fit, .. } = &n.kind { let c = gfx::text("0", &gfx::Style { mono: true, lead: 1.35, ..gfx::Style::new(*size, 400) }, &Default::default()); return Some((*fit, [((n.r.w - n.m.pad[0] - n.m.pad[2]) / c.w) as u16, ((n.r.h - n.m.pad[1] - n.m.pad[3]) / c.h) as u16])); } n.kids.iter().find_map(f) } if let Some((a, s)) = self.root.as_ref().and_then(f) { if s != self.fit { self.fit = s; self.emit(a, Val::Pt(s[0] as f32, s[1] as f32)); } } }
    /// The natural size, no larger than this.
    pub fn wants(&mut self, w: f32, h: f32) -> [f32; 2] { let _l = gfx::Letters::round(self.round); let s = self.root.as_mut().map_or([0.0; 2], |r| r.measure([w, h])); self.waits |= gfx::assets::missed(); s }
    pub fn resize(&mut self, w: f32, h: f32, anim: bool) { let _l = gfx::Letters::round(self.round); if (w, h) != (self.w, self.h) || !self.seen { self.w = w; self.h = h; self.place(anim); } }
    /// What is written in the field was taken by somebody else than the field itself: with the next view, which has nothing in it, it is
    /// empty, also when the letters came so fast that no view in between had them.
    pub fn sent(&mut self) { let id = self.focus; if let Some(Ex::Edit(e)) = self.root.as_mut().and_then(|r| r.find(id)).map(|n| &mut n.ex) { e.sent = true; } self.dirty = true; }
    pub fn retheme(&mut self, t: Theme) { let t = Theme { quiet: !self.round, ..t }; if t != self.theme { self.theme = t; self.dirty = true; } }
    fn emit(&mut self, act: Act, val: Val) { if act != 0 { self.out.push(Out::Event(Event { act, val })); } }
    fn autofocus(&mut self) {
        fn find(n: &Node, fresh: bool) -> Option<u32> { if n.gone { return None; } if n.m.focus && (fresh || n.tr.goal() == 1.0) { return Some(writes(n).unwrap_or(n.id)); } n.kids.iter().rev().find_map(|k| find(k, fresh)) }
        // one that has just appeared comes first; one that was only made anew, because things around it moved, has not
        fn new(n: &Node, after: u32, known: &[u64]) -> Option<u32> { if n.gone { return None; } if n.m.focus && !(n.m.key != 0 && known.contains(&n.m.key)) { let i = writes(n).unwrap_or(n.id); if i.max(n.id) > after { return Some(i); } } n.kids.iter().rev().find_map(|k| new(k, after, known)) }
        fn keys(n: &Node, v: &mut Vec<u64>) { if n.gone { return; } if n.m.focus && n.m.key != 0 { v.push(n.m.key); } for k in &n.kids { keys(k, v); } }
        let mut now = vec![]; if let Some(r) = &self.root { keys(r, &mut now); } let known = std::mem::replace(&mut self.known, now);
        let after = std::mem::replace(&mut self.met, self.ids); if let Some(i) = self.root.as_ref().and_then(|r| new(r, after, &known)) { self.hushed = false; self.focus = i; self.reveal(i); return; } if self.hushed && self.focus == 0 { return; }
        let there = self.root.as_mut().is_some_and(|r| r.find(self.focus).is_some_and(|n| !n.gone && matches!(n.kind, Kind::Field { .. } | Kind::Editor { .. }))) || self.root.as_ref().and_then(|r| find(r, true)).is_none() && self.focus != 0 && self.root.as_mut().is_some_and(|r| r.find(self.focus).is_some_and(|n| !n.gone)); if !there { self.focus = self.root.as_ref().and_then(|r| find(r, true)).unwrap_or(0); }
    }
    /// Nobody writes any more, until a field is touched again.
    pub fn unfocus(&mut self) { if self.focus != 0 { self.blur(); self.focus = 0; self.dirty = true; } self.hushed = true; }
    /// A page that moves under the finger sends the keyboard away; not the one that writes line after line into a small field, which scrolls by itself.
    fn hushes(&mut self, id: u32) { let f = self.focus; if f == 0 || !feel::hand() { return; } let Some(r) = &self.root else { return }; let stays = find(r, f).is_none_or(|n| !matches!(n.kind, Kind::Field { .. } | Kind::Editor { .. }) || id == f && !matches!(n.kind, Kind::Editor { grow: 0, .. })); if !stays { self.unfocus(); } }
    pub fn focus_key(&mut self, key: u64) { fn f(n: &Node, k: u64) -> Option<u32> { if n.m.key == k && !n.gone { return Some(writes(n).unwrap_or(n.id)); } n.kids.iter().find_map(|c| f(c, k)) } if let Some(i) = self.root.as_ref().and_then(|r| f(r, key)) { self.hushed = false; self.focus = i; self.reveal(i); self.dirty = true; } }

    /// Let time pass. true: it has to be drawn.
    pub fn tick(&mut self, dt: f32) -> bool { let _l = gfx::Letters::round(self.round);
        self.now += dt as f64; self.turning(dt); self.busy = self.root.as_mut().is_some_and(|r| r.tick(dt)); let mut go = self.busy;
        if !self.warm.is_empty() { let mut l = std::mem::take(&mut self.warm); if let Some(r) = &mut self.root { l.retain(|w| r.find(w.0).is_some_and(|n| n.press.moving || n.press.goal() > 0.0)); if !l.is_empty() { self.dirty = true; } self.warm = l; } }
        if let Some(f) = &mut self.fly { go = true; if !f.k.tick(dt) || self.root.as_ref().and_then(|r| find(r, f.to)).is_none_or(|n| n.gone) { self.fly = None; } self.dirty = true; }
        let a = gfx::assets::arrived(); if a != self.arrived { self.arrived = a; if self.waits { self.waits = false; if let Some(r) = &mut self.root { forget(r); } self.place(true); } } else if self.waits && feel::hand() { /* (nobody rings on a phone when a picture has been read) */ later(0.08); }
        // what was written is told once the fingers rest
        let mut told = vec![]; if let Some(r) = &mut self.root { tell(r, &mut told); } for (a, s) in told { self.emit(a, Val::Str(s)); }
        let mut seen = vec![]; if let Some(r) = self.root.as_mut().filter(|r| r.shows) { shown(r, rect(0.0, 0.0, self.w, self.h), &mut seen); } for (a, v) in seen { self.emit(a, v); }
        if self.focus != 0 && !self.back {
            let at = self.now + PASSED.with(|p| p.get()); let n = self.root.as_mut().and_then(|r| r.find(self.focus)); let on = n.is_some_and(|n| match (&n.kind, &n.ex) { (Kind::Field { .. } | Kind::Editor { .. }, Ex::Edit(e)) => { if e.blink <= dt * 1.5 { self.beat = at; } !e.has_sel() } (Kind::Term { .. }, _) => true, _ => false });
            if on { let t = (at - self.beat) as f32; let (a, rest) = blink(t); /* (in a few steps: more of them nobody sees, and each is a picture) */ let a = (a * 6.0).round() / 6.0; if a != self.lit { self.lit = a; go = true; } match rest { Some(s) => later(s), None => if t <= 20.0 { later(0.03) } } }
        }
        // (an app that keeps its sheet although it was asked to close it gets it back)
        if let Some(mut s) = self.sheet.take() { match &mut s.left { Some(t) => { *t -= dt; if *t > 0.0 { self.sheet = Some(s); go = true; } else { self.springs(&s, 0.0); } } None => self.sheet = Some(s) } }
        self.still += dt; if self.still > 0.7 && !self.tipped { self.tipped = true; go |= self.tip().is_some(); }
        let d = go || self.dirty; if d { self.dirty = true; } d
    }
    /// The words that explain what lies under the pointer.
    pub fn tip(&self) -> Option<(String, Rect)> { if !self.tipped || self.grab != Grab::None { return None; } let r = self.root.as_ref()?; let id = *self.hover.iter().rev().find(|i| find(r, **i).is_some_and(|n| !n.m.tip.is_empty()))?; Some((find(r, id)?.m.tip.clone(), r.where_is(id)?)) }
    pub fn draw(&mut self, rec: &mut Rec, behind: Option<&mut Vec<Behind>>) { let _l = gfx::Letters::round(self.round);
        self.dirty = false; let live = self.seen; self.seen = true; rec.fluid = self.busy || rec.fluid; let Some(r) = &mut self.root else { return };
        let hot: Vec<draw::Hot> = self.warm.iter().filter_map(|(id, at)| { let q = r.where_is(*id)?; let n = r.find(*id)?; Some(draw::Hot { id: *id, r: q, k: n.press.val(), at: *at }) }).collect();
        let mut c = draw::Cx { t: self.theme, rec, behind, mouse: self.mouse, org: [0.0; 2], focus: self.focus, ring: self.ring, now: (self.now % 3600.0) as f32, waits: false, live, gel: None, apart: None, pen: None, lit: if self.back { 0.0 } else { self.lit }, over: false, open: self.open, slow: self.slow, rises: self.rises, lent: self.lent, screen: [0.0, 0.0, self.w], drum: None, hid: self.fly.as_ref().map_or([0; 2], |f| [f.old, f.to]), hot: &hot }; r.draw(&mut c);
        if let Some(f) = &self.fly { let mut l = vec![]; r.flyers([0.0; 2], &mut l); if let Some(to) = l.iter().find(|x| x.id == f.to) { let k = f.k.val(); let (q, rad) = (mix(f.from, to.r, k), (f.rad + (to.rad - f.rad) * k).max(0.0));
            if f.src.is_empty() { c.hid = [0; 2]; if let Some(n) = r.find(f.to) { n.draw_at(&mut c, q, rad); } } else {
                let (p, wait) = gfx::assets::view(&f.src, to.r.w.max(to.r.h).max(f.from.w.max(f.from.h)) * c.rec.zoomed(), true); c.waits |= wait; if let Some(p) = p { let (w, h) = p.size(); let k = (q.w / w).max(q.h / h).max(1e-6); let (sw, sh) = (q.w / k, q.h / k); c.rec.image4(&p, Some(rect((w - sw) / 2.0, (h - sh) / 2.0, sw, sh)), q, [rad; 4], None); } } } }
        self.pen = c.pen; self.waits |= c.waits; if self.waits && gfx::assets::arrived() != self.arrived { self.arrived = u32::MAX; }
    }

    fn path(&self, x: f32, y: f32) -> Vec<u32> { let mut p = vec![]; if let Some(r) = &self.root { hit(r, x, y, &mut p); } p }
    /// Is there something here that takes a click? (Otherwise the window can
    /// be moved by it.)
    pub fn takes(&self, x: f32, y: f32) -> bool { let Some(r) = &self.root else { return false }; self.path(x, y).iter().any(|i| find(r, *i).is_some_and(|n| !n.m.bar && (n.m.tap != 0 || n.m.twice != 0 || !n.m.menu.is_empty() || n.m.drag.is_some() || matches!(n.kind, Kind::Toggle { .. } | Kind::Check { .. } | Kind::Slider { .. } | Kind::Segment { .. } | Kind::Field { .. } | Kind::Editor { .. } | Kind::Term { .. })))) }
    /// The window was taken here, but not moved: a tab in its title is pressed by that.
    pub fn tapped(&mut self, x: f32, y: f32) { if self.root.as_ref().is_some_and(|r| self.path(x, y).iter().any(|i| find(r, *i).is_some_and(|n| n.m.bar && n.m.tap != 0))) { self.down(x, y, 0, false); self.up(x, y); } }
    pub fn over_any(&self, x: f32, y: f32) -> bool { !self.path(x, y).is_empty() }
    fn enter(&mut self, p: Vec<u32>) {
        if p == self.hover { return; } let old = std::mem::replace(&mut self.hover, p); let Some(r) = &mut self.root else { return }; let mut out = vec![];
        for i in &old { if !self.hover.contains(i) { if let Some(n) = r.find(*i) { n.hover.set(0.0); if n.m.over != 0 { out.push((n.m.over, Val::Bool(false))); } } } }
        for i in &self.hover { if !old.contains(i) { if let Some(n) = r.find(*i) { n.hover.set(1.0); if n.m.over != 0 { out.push((n.m.over, Val::Bool(true))); } } } }
        for (a, v) in out { self.emit(a, v); } if self.tipped { self.dirty = true; } self.still = 0.0; self.tipped = false;
    }
    pub fn leave(&mut self) { if self.mouse.take().is_some() { if self.grab == Grab::None { self.enter(vec![]); } self.dirty = true; } }
    pub fn moved(&mut self, x: f32, y: f32) { let _l = gfx::Letters::round(self.round);
        self.mouse = Some([x, y]); let p = self.path(x, y); let light = self.root.as_ref().is_some_and(|r| p.iter().any(|i| find(r, *i).is_some_and(|n| n.m.light || n.m.moved != 0))); if light { self.dirty = true; let m: Vec<(Act, Val)> = self.root.as_ref().map(|r| p.iter().filter_map(|i| find(r, *i).filter(|n| n.m.moved != 0).and_then(|n| r.where_is(*i).map(|w| (n.m.moved, Val::Pt(x - w.x, y - w.y))))).collect()).unwrap_or_default(); for (a, v) in m { self.emit(a, v); } }
        match self.grab {
            Grab::None => self.enter(p),
            Grab::Tap(id, from) => { let inside = p.contains(&id); if let Some(w) = self.warm.iter_mut().find(|w| w.0 == id) { w.1 = [x, y]; } let Some(r) = &mut self.root else { return }; let at = r.where_is(id); if let Some(n) = r.find(id) { let near = inside || at.is_some_and(|w| w.inset(-34.0).has(x, y)); if n.m.bar { return; } if near { n.press.down(); } else if n.press.goal() > 0.5 { n.press.set_with(0.0, Gel::UP); } let (dx, dy) = (x - from[0], y - from[1]); if let Kind::Toggle { on, .. } = &n.kind { let to = if dx.abs() > 9.0 { dx > 0.0 } else { *on }; n.val.set(to as u8 as f32); n.gel.reach(dx, dy * 0.6, 7.0); } else if let Some(w) = at { n.gel.pull(dx, dy, w.w, w.h); } self.dirty = true; if (x - from[0]).hypot(y - from[1]) > 7.0 { if let (Some(d), Some(at)) = (n.m.drag.clone(), at) { n.press.set(0.0); n.gel.free(); self.grab = Grab::None; self.out.push(Out::Drag(d, at)); } } } }
            Grab::Pull(id, from) => self.pull(id, from, x, y, 1),
            Grab::Term(id) => self.pick(id, 'm', x, y), Grab::Slide(id) => self.slide(id, x, y, false), Grab::Segment(id) => self.seg(id, x, y), Grab::Edit(id, how) => self.select(id, x, y, how),
            Grab::Bar(id, off) => { let Some(r) = &mut self.root else { return }; let Some(w) = r.where_is(id) else { return }; if let Some(n) = r.find(id) { if let (Ex::Scroll(s), Kind::Scroll { across, .. }) = (&mut n.ex, &n.kind) { let (p, page) = if *across { (x - w.x, w.w) } else { (y - w.y, w.h) }; let l = (page * page / (page + s.s.max)).max(28.0); let k = ((p - off) / (page - l).max(1.0)).clamp(0.0, 1.0) * s.s.max; s.s.jump(k); s.s.idle = 0.0; s.s.moving = true; } } self.dirty = true; }
        }
    }
    fn pull(&mut self, id: u32, from: [f32; 2], x: f32, y: f32, how: u8) { let Some((a, w)) = self.root.as_ref().and_then(|r| Some((find(r, id)?.m.pull, r.where_is(id)?))) else { return }; self.emit(a, Val::Pull([x - w.x, y - w.y, x - from[0], y - from[1]], how)); self.dirty = true; }
    fn slide(&mut self, id: u32, x: f32, y: f32, first: bool) {
        let Some(r) = &mut self.root else { return }; let Some(w) = r.where_is(id) else { return }; let Some(n) = r.find(id) else { return }; let Kind::Slider { v, act, up, fat, marks, .. } = &mut n.kind else { return };
        let k = if *up { 1.0 - (y - w.y) / w.h } else if *fat { (x - w.x) / w.w } else { (x - w.x - 10.0) / (w.w - 20.0) }.clamp(0.0, 1.0); let k = if *fat && *marks < 2 && self.follows { if first { self.slid = [*v, k]; } self.slid[0] + k - self.slid[1] } else { k }; let k = k.clamp(0.0, 1.0); let k = if *marks > 1 { (k * (*marks - 1) as f32).round() / (*marks - 1) as f32 } else { k };
        { let g = &mut n.gel; let past = |p: f32, n: f32| if p < 0.0 { p } else { (p - n).max(0.0) }; let (dx, dy) = (past(x - w.x, w.w), past(y - w.y, w.h)); let s = if *up { [dx * 0.25, dy] } else { [dx, dy * 0.25] }; g.reach(s[0], s[1], 16.0); self.dirty = true; } if (*v - k).abs() < 0.0005 && (!first || *fat && self.follows) { return; } if (*v - k).abs() > 0.0005 { if *marks > 1 { feel("select"); } else if k == 0.0 || k == 1.0 { feel("rigid"); } } *v = k; let a = *act; n.val.set_with(k, if first || *marks > 1 { Spring::new(0.3, 0.72) } else { Spring::new(0.1, 1.0) }); self.emit(a, Val::Num(k as f64)); self.dirty = true;
    }
    fn seg(&mut self, id: u32, x: f32, y: f32) { let Some(r) = &mut self.root else { return }; let Some(w) = r.where_is(id) else { return }; let Some(n) = r.find(id) else { return }; { let past = |p: f32, n: f32| if p < 0.0 { p } else { (p - n).max(0.0) }; n.gel.reach(past(x - w.x, w.w), past(y - w.y, w.h) * 0.5, 9.0); self.dirty = true; } let Kind::Segment { items, sel, act } = &mut n.kind else { return }; let k = crate::node::cells(items, w.w - 6.0).iter().rposition(|c| x - w.x - 3.0 >= c[0]).unwrap_or(0) as u16; if k != *sel { feel("select"); *sel = k; n.val.set(k as f32); let a = *act; self.emit(a, Val::Num(k as f64)); } }
    fn select(&mut self, id: u32, x: f32, y: f32, how: u8) {
        let Some(r) = &mut self.root else { return }; let Some(w) = r.where_is(id) else { return }; let Some(n) = r.find(id) else { return }; let pad = n.m.pad; let first = how & 128 != 0;
        let (bx, by) = match &n.kind { Kind::Field { bare, center, secret, .. } => { let Ex::Edit(e) = &n.ex else { return }; let (l, tw) = (if *bare { 0.0 } else { 11.0 }, e.lines.first().map_or(0.0, |l| l.t.w)); if *secret { return; } let room = w.w - pad[0] - pad[2] - 2.0 * l; (x - w.x - pad[0] - l + e.scroll.x[0] - if *center { ((room - tw) / 2.0).max(0.0) } else { 0.0 }, 1.0) } Kind::Editor { numbers, grow, .. } => { let Ex::Edit(e) = &n.ex else { return }; let (side, top) = node::editor_edge(*grow); (x - w.x - pad[0] - side - if *numbers { 44.0 } else { 0.0 } + e.scroll.x[0], y - w.y - pad[1] - top + e.scroll.x[1]) } _ => return };
        if let Ex::Edit(e) = &mut n.ex { if how & 127 == 1 && first && e.many && e.tick(bx, by) { self.grab = Grab::None; self.dirty = true; return; } let at = e.hit(bx, by); match how & 127 { 2 if first => e.word(at), 3 if first => e.line(at), 4 if { let p = e.place(at); (p.0 - bx).abs() < 14.0 && by > p.1 - 3.0 && by < p.1 + p.2 + 3.0 } => e.word(at), 2 | 3 => {} _ => { let was = e.at; e.go_to(at, !first); if !first && e.at != was { feel("select"); } } } e.goal = None; } self.dirty = true;
    }
    /// The button goes down. `n`: 0 left, 1 right.
    pub fn down(&mut self, x: f32, y: f32, button: u8, shift: bool) { let _l = gfx::Letters::round(self.round);
        self.moved(x, y); self.ring = false; self.tipped = false; self.still = 0.0; let near = (x - self.last.1[0]).hypot(y - self.last.1[1]) < 6.0 && self.now - self.last.0 < 0.42; let clicks = if near { self.last.2 % 3 + 1 } else { 1 }; self.last = (self.now, [x, y], clicks);
        let p = self.path(x, y); let Some(r) = &mut self.root else { return }; let mut focus = 0;
        if button == 1 { self.menued = true; for i in p.iter().rev() { if let Some(n) = find(r, *i) { if n.m.alt != 0 { feel("heavy"); let a = n.m.alt; let o = self.origin(*i); self.emit(a, Val::Pt(x - o[0], y - o[1])); return; } if !n.m.ctx.is_empty() { feel("heavy"); let m = n.m.ctx.clone(); self.out.push(Out::Menu(m, rect(x, y, 0.0, 0.0), true)); return; } if matches!(n.kind, Kind::Field { .. } | Kind::Editor { .. } | Kind::Term { .. }) { feel("medium"); return self.text_menu(*i, x, y); } } } self.menued = false; return; }
        for i in p.iter().rev() {
            // (words with links in them only take a finger that is on one: beside it, what they stand in has it)
            if find(r, *i).is_some_and(|n| matches!(&n.kind, Kind::Text(t) if !t.links.is_empty()) && n.m.twice == 0 && n.m.pull == 0) && link(r, *i, x, y).is_none() { continue; }
            let w = r.where_is(*i).unwrap_or_default(); let Some(n) = r.find(*i) else { continue }; let id = *i;
            match &n.kind {
                Kind::Toggle { .. } | Kind::Check { .. } => { n.press.down(); self.grab = Grab::Tap(id, [x, y]); break; }
                Kind::Slider { .. } => { n.press.down(); self.grab = Grab::Slide(id); self.slide(id, x, y, true); break; }
                Kind::Segment { .. } => { n.press.down(); self.grab = Grab::Segment(id); self.seg(id, x, y); break; }
                Kind::Editor { .. } if matches!(&n.ex, Ex::Edit(e) if e.hint.as_ref().is_some_and(|h| h.r.has(x, y))) => { focus = id; if let Ex::Edit(e) = &mut n.ex { if let Some(h) = &mut e.hint { let i = h.top + ((y - h.r.y - 5.0) / edit::HINT_H).max(0.0) as usize; if i < h.list.len() && i < h.top + edit::HINTS { h.sel = i; e.take_hint(); } } } self.place(true); break; }
                Kind::Field { secret: true, .. } if x > w.right() - n.m.pad[2] - EYE && eyed(&n.ex, w.w - n.m.pad[0] - n.m.pad[2]) => { if let Ex::Edit(e) = &mut n.ex { e.seen = !e.seen; } feel("light"); focus = self.focus; break; }
                Kind::Field { .. } | Kind::Editor { .. } => { focus = id; self.grab = Grab::Edit(id, clicks); self.select(id, x, y, if shift { clicks } else { clicks | 128 }); break; }
                Kind::Term { .. } => { focus = id; self.grab = Grab::Term(id); self.pick(id, 'd', x, y); break; }
                Kind::Scroll { across, bar: true, .. } if !*across && x > w.right() - 13.0 => if let Ex::Scroll(s) = &mut n.ex { if s.s.max > 1.0 { let page = w.h; let l = (page * page / (page + s.s.max)).max(28.0); let at = s.s.at / s.s.max * (page - l); let q = y - w.y; let off = if q >= at && q <= at + l { q - at } else { l / 2.0 }; n.press.set(1.0); self.grab = Grab::Bar(id, off); self.moved(x, y); break; } },
                Kind::Scroll { .. } => if let Ex::Scroll(s) = &mut n.ex { if s.s.moving { s.s.release(0.0); } },
                _ => {}
            }
            if n.m.pull != 0 { if n.m.tap != 0 { n.press.down(); warm(&mut self.warm, id, x, y); } self.grab = Grab::Pull(id, [x, y]); self.pull(id, [x, y], x, y, 0); if self.focus != 0 { focus = self.focus; } break; }
            if n.m.tap != 0 || n.m.twice != 0 || !n.m.menu.is_empty() || n.m.drag.is_some() { if !n.m.bar { n.press.down(); warm(&mut self.warm, id, x, y); } if let Some(k) = felt_at(n) { feel(k); } self.grab = Grab::Tap(id, [x, y]); if !n.m.menu.is_empty() { feel("light"); let m = n.m.menu.clone(); self.out.push(Out::Menu(m, w, false)); } if self.focus != 0 { focus = self.focus; } break; }
        }
        if focus != 0 { self.hushed = false; } if focus != self.focus { self.blur(); self.focus = focus; } self.dirty = true;
    }
    /// The menu of a text field: for what is chosen, or for the word that was hit.
    fn text_menu(&mut self, id: u32, x: f32, y: f32) {
        if self.focus != id { self.blur(); self.focus = id; } let (mut sel, mut secret, mut some, mut undo, mut redo, mut term) = (false, false, false, false, false, false);
        // (what is chosen stays, if it was hit; otherwise the word below the pointer is chosen)
        let old = self.editing(id).map_or((0, 0), |e| (e.from, e.at)); self.select(id, x, y, 1 | 128); let at = self.editing(id).map_or(0, |e| e.at);
        if old.0 != old.1 && at >= old.0.min(old.1) && at <= old.0.max(old.1) { if let Some(e) = self.editing(id) { (e.from, e.at) = old; } } else { self.select(id, x, y, 4 | 128); }
        if let Some(n) = self.root.as_mut().and_then(|r| r.find(id)) { term = matches!(n.kind, Kind::Term { .. }); secret = matches!(n.kind, Kind::Field { secret: true, .. }); if let Ex::Edit(e) = &mut n.ex { if e.has_sel() && e.selected().trim().is_empty() { let a = e.at; e.go_to(a, false); } sel = e.has_sel(); some = !e.s.is_empty(); (undo, redo) = e.can(); } }
        let i = |t: &str, a: Act, s: &str, k: &str, off: bool| item(t, a).sym(s).keys(k).off(off); let mut v = vec![];
        if term { v.extend([i("Copy", COPY, "copy", "cmd+shift+c", false), i("Paste", PASTE, "clipboard-text", "cmd+shift+v", false)]); } else { if undo || redo { v.extend([i("Undo", UNDO, "arrow-u-up-left", "cmd+z", !undo), i("Redo", REDO, "arrow-u-up-right", "cmd+shift+z", !redo), line()]); } v.extend([i("Cut", CUT, "scissors", "cmd+x", !sel || secret), i("Copy", COPY, "copy", "cmd+c", !sel || secret), i("Paste", PASTE, "clipboard-text", "cmd+v", false), line(), i("Select All", ALL, "selection-all", "cmd+a", !some)]); if sel && !secret { v.extend([line(), i("Read Aloud", SAY, "speaker-high", "alt+escape", false)]); } }
        self.out.push(Out::Menu(v, rect(x, y, 0.0, 0.0), true)); self.dirty = true;
    }
    fn editing(&mut self, id: u32) -> Option<&mut edit::Edit> { match &mut self.root.as_mut()?.find(id)?.ex { Ex::Edit(e) => Some(e), _ => None } }
    /// Something was chosen in the menu of a text field.
    pub fn text_do(&mut self, a: Act) { let _l = gfx::Letters::round(self.round);
        if a == SAY { if let Some(s) = self.chosen() { self.out.push(Out::Say(s)); } return; }
        let term = self.root.as_mut().and_then(|r| r.find(self.focus)).is_some_and(|n| matches!(n.kind, Kind::Term { .. })); let (n, shift) = match a { CUT => ("x", false), COPY => ("c", term), PASTE => ("v", term), ALL => ("a", false), UNDO => ("z", false), REDO => ("z", true), _ => return };
        self.key(&Key { name: n.into(), cmd: !term, ctrl: term, shift, ..Default::default() });
    }
    /// What one writes in, for a keyboard on the screen: nothing if it is not a field.
    pub fn pen(&mut self) -> Option<Pen> {
        let n = self.root.as_mut()?.find(self.focus)?; let Ex::Edit(e) = &n.ex else { return None }; let (kind, lines, go) = match &n.kind { Kind::Field { secret: true, done, .. } => ("secret", false, *done != 0), Kind::Field { hint, done, .. } => (if hint.contains('@') || n.m.keys.iter().any(|k| k.0 == "mail:") || hint.to_lowercase().starts_with("e-mail") || hint.to_lowercase().starts_with("email") { "mail" } else { "" }, false, *done != 0), Kind::Editor { lang, done, .. } => (if lang.is_empty() { "" } else { "code" }, *done == 0, *done != 0), _ => return None };
        let a = e.at.min(e.s.len()); let b: Vec<char> = if kind == "secret" { vec![] } else { e.s[..a].chars().rev().take(60).collect() }; Some(Pen { before: b.into_iter().rev().collect(), kind, lines, go, chosen: e.has_sel() })
    }
    /// The words that are chosen where one writes.
    pub fn chosen(&mut self) -> Option<String> { let _l = gfx::Letters::round(self.round); let n = self.root.as_mut()?.find(self.focus)?; if matches!(n.kind, Kind::Field { secret: true, .. }) { return None; } match &n.ex { Ex::Edit(e) if e.has_sel() => Some(e.selected().to_string()), _ => None } }
    fn blur(&mut self) { let mut t = vec![]; if let Some(n) = self.root.as_mut().and_then(|r| r.find(self.focus)) { if let Ex::Edit(e) = &mut n.ex { if e.changed { e.quiet = 9.0; } e.hint = None; if matches!(n.kind, Kind::Field { .. }) { e.from = e.at; } } tell(n, &mut t); } for (a, s) in t { self.emit(a, Val::Str(s)); } }
    /// What was pressed is let go, and nothing comes of it.
    pub fn cancel(&mut self) { let g = std::mem::replace(&mut self.grab, Grab::None); if let Grab::Tap(i, _) | Grab::Slide(i) | Grab::Segment(i) | Grab::Pull(i, _) = g { if let Some(n) = self.root.as_mut().and_then(|r| r.find(i)) { n.press.up(); n.gel.free(); } } self.dirty = true; }
    /// Where a view begins, in the window.
    fn origin(&self, id: u32) -> [f32; 2] { self.root.as_ref().and_then(|r| r.where_is(id)).map_or([0.0; 2], |w| [w.x, w.y]) }
    pub fn up(&mut self, x: f32, y: f32) { let _l = gfx::Letters::round(self.round);
        let g = std::mem::replace(&mut self.grab, Grab::None); if let Grab::Term(id) = g { self.pick(id, 'u', x, y); } if let Grab::Pull(id, from) = g { self.pull(id, from, x, y, 2); if (x - from[0]).hypot(y - from[1]) < 5.0 { if let Some(a) = self.root.as_ref().and_then(|r| find(r, id)).map(|n| n.m.tap).filter(|a| *a != 0) { let o = self.origin(id); self.emit(a, Val::Pt(x - o[0], y - o[1])); } } } let p = self.path(x, y); let clicks = self.last.2; self.dirty = true;
        let id = match g { Grab::Tap(i, _) | Grab::Slide(i) | Grab::Segment(i) | Grab::Bar(i, _) | Grab::Pull(i, _) => i, _ => 0 }; let mut out = vec![]; let mut linked = 0; let o = self.origin(id); let mut hit = false;
        if let Some(n) = self.root.as_mut().and_then(|r| r.find(id)) {
            n.press.up(); n.gel.free(); hit = matches!(g, Grab::Tap(..)) && p.contains(&id); let pulled = if let (Grab::Tap(_, f), Kind::Toggle { on, .. }) = (g, &n.kind) { let dx = x - f[0]; if dx.abs() > 9.0 { Some((dx > 0.0) != *on) } else { None } } else { None };
            if let (Grab::Tap(..), true, false) = (g, pulled.unwrap_or(p.contains(&id)), n.gone) {
                // (what gives way under the finger is felt; a row of a list is not)
                if matches!(n.kind, Kind::Toggle { .. } | Kind::Check { .. }) { feel("medium"); } else if n.m.tap != 0 && felt_at(n).is_none() && n.m.press.is_some_and(|k| k < 0.976 || k > 1.03) { feel("light"); }
                match &mut n.kind { Kind::Toggle { on, act } | Kind::Check { on, act, .. } => { *on = !*on; out.push((*act, Val::Bool(*on))); n.val.set(*on as u8 as f32); } Kind::Text(t) if !t.links.is_empty() => linked = n.m.tap, _ => { if clicks == 2 && n.m.twice != 0 { out.push((n.m.twice, Val::None)); } else if n.m.tap != 0 { out.push((n.m.tap, Val::Pt(x - o[0], y - o[1]))); } } }
            }
        }
        if hit && self.theme.quiet { if let Some(r) = self.root.as_mut().filter(|r| find(r, id).is_some_and(|n| !n.m.bar)) { r.ripple(id); } }
        for (a, v) in out { self.emit(a, v); } if linked != 0 { if let Some(u) = self.root.as_ref().and_then(|r| link(r, id, x, y)) { self.emit(linked, Val::Str(u)); } } if self.mouse.is_some() { self.enter(p); } else { self.enter(vec![]); }
    }
    /// Letters of a terminal are chosen with the pointer.
    fn pick(&mut self, id: u32, what: char, x: f32, y: f32) { let Some(r) = &mut self.root else { return }; let Some(w) = r.where_is(id) else { return }; let Some(n) = r.find(id) else { return }; if let Kind::Term { act, size, .. } = &n.kind { let (a, c) = (*act, term_cell(*size)); let p = n.m.pad; self.emit(a, Val::Str(format!("\0{what} {} {}", ((x - w.x - p[0]) / c[0]).floor(), ((y - w.y - p[1]) / c[1]).floor()))); } }
    /// The place where another program's picture is shown, if it is; it is drawn anew.
    pub fn live(&mut self, name: &str) -> Option<[f32; 2]> { fn f(n: &Node, s: &str) -> Option<[f32; 2]> { if let Kind::Image { src, .. } = &n.kind { if src.strip_prefix("live:") == Some(s) { return Some([n.r.w - n.m.pad[0] - n.m.pad[2], n.r.h - n.m.pad[1] - n.m.pad[3]]); } } n.kids.iter().find_map(|k| f(k, s)) } let r = self.root.as_ref().and_then(|r| f(r, name)); if r.is_some() { self.dirty = true; } r }
    /// Everything that is written here, to see what is not translated.
    /// Texts that do not fit where they are shown: cut off with "…", or broken in the middle of a word.
    pub fn short(&self) -> Vec<String> { let _l = gfx::Letters::round(self.round);
        fn f(n: &Node, o: &mut Vec<String>) {
            match (&n.kind, &n.ex) {
                (Kind::Text(k), node::Ex::Text(x)) => if let Some(t) = &x.t { if t.cut || node::broken(t, &k.s) { o.push(k.s.clone()); } },
                (Kind::Segment { items, .. }, _) => { let c = node::cells(items, n.r.w - 6.0); for (i, c) in items.iter().zip(c) { if !i.starts_with("symbol:") && node::segment_w(i) - 24.0 > c[1] { o.push(i.clone()); } } }
                _ => {}
            }
            for k in &n.kids { f(k, o); }
        }
        let mut o = vec![]; if let Some(r) = &self.root { f(r, &mut o); } o
    }
    pub fn says(&self) -> Vec<String> { fn f(n: &Node, o: &mut Vec<String>) { match &n.kind { Kind::Text(t) => o.push(t.s.clone()), Kind::Field { hint, .. } => o.push(hint.clone()), Kind::Segment { items, .. } => o.extend(items.iter().cloned()), _ => {} } if !n.m.tip.is_empty() { o.push(n.m.tip.clone()); } for k in &n.kids { f(k, o); } } let mut o = vec![]; if let Some(r) = &self.root { f(r, &mut o); } o }
    pub fn grabbed(&self) -> bool { self.grab != Grab::None }
    /// Something is held that goes with the finger (a slider, a choice, a text, a switch): it is not the page that is moved.
    pub fn holds(&self) -> bool { matches!(self.grab, Grab::Slide(_) | Grab::Segment(_) | Grab::Edit(..) | Grab::Pull(..) | Grab::Bar(..)) }
    fn scroller(&mut self, x: f32, y: f32, across: bool, d: f32) -> Option<u32> {
        let p = self.path(x, y); let r = self.root.as_mut()?; let mut any = None;
        for i in p.iter().rev() { if let Some(n) = r.find(*i) { if let Kind::Term { .. } = n.kind { return Some(*i); } if let (Ex::Edit(e), Kind::Editor { .. }) = (&n.ex, &n.kind) { if if across { matches!(n.kind, Kind::Editor { grow: 0, mono: true, .. }) } else { e.height > n.r.h + 1.0 } { return Some(*i); } } if let (Ex::Scroll(s), Kind::Scroll { across: a, .. }) = (&n.ex, &n.kind) { if *a == across && s.s.max > 0.5 { if any.is_none() { any = Some(*i); } if (d < 0.0 && s.s.at > 0.5) || (d > 0.0 && s.s.at < s.s.max - 0.5) { return Some(*i); } } } } } any
    }
    /// How far what is shown at this place has been moved up: more than 0, and something lies under the edge.
    /// (A list may lie in another: the one inside stands still while the one around it moves.)
    pub fn under(&mut self, x: f32, y: f32) -> f32 { let p = self.path(x, y); let Some(r) = self.root.as_mut() else { return 0.0 }; p.iter().filter_map(|i| r.find(*i).and_then(|n| match (&n.ex, &n.kind) { (Ex::Scroll(s), Kind::Scroll { across: false, .. }) => Some(s.s.at), (Ex::Edit(e), Kind::Editor { .. }) => Some(e.scroll.to[1]), _ => None })).fold(0.0, f32::max) }
    /// Two fingers move, or a wheel turns (`step`). true: something scrolls.
    pub fn wheel(&mut self, x: f32, y: f32, dx: f32, dy: f32, step: bool) -> bool { let _l = gfx::Letters::round(self.round);
        if !step && self.pulls(x, y, dx, dy) { return true; }
        if self.pan.is_none() { let p = self.path(x, y); let at = self.root.as_ref().and_then(|r| p.iter().rev().find_map(|i| find(r, *i).filter(|n| n.m.wheel != 0).and_then(|n| r.where_is(*i).map(|w| (n.m.wheel, w))))); if let Some((a, w)) = at { self.emit(a, Val::Pull([x - w.x, y - w.y, dx, dy], 1)); return true; } }
        let across = dx.abs() > dy.abs(); let d = if across { dx } else { dy }; let id = match self.pan { Some(i) if !step => Some(i), _ => { self.speed.reset(); self.scroller(x, y, across, d).or_else(|| if step { self.scroller(x, y, true, d) } else { None }) } }; let Some(id) = id else { return false }; if !step { if self.pan.is_none() && !across { self.hushes(id); } self.pan = Some(id); }
        self.dirty = true; let now = self.now as f32; let s = &mut self.speed; let p = s.get(now); let _ = p; self.last.0 = -9.0;
        let term = self.root.as_mut().and_then(|r| r.find(id)).and_then(|n| if let Kind::Term { act, size, .. } = &n.kind { Some((*act, term_cell(*size)[1])) } else { None }); if let Some((a, h)) = term { self.rest += d / h; let k = self.rest.trunc(); if k != 0.0 { self.rest -= k; self.emit(a, Val::Num(-k as f64)); } return true; }
        if let Some(n) = self.root.as_mut().and_then(|r| r.find(id)) { match &mut n.ex { Ex::Scroll(s) => { s.own = true; if step { s.s.wheel(d); } else { s.s.drag(d); let at = s.sp; let _ = at; s.sp.add(now, s.s.at, 0.0); } } Ex::Edit(e) => { let most = (e.height + if matches!(n.kind, Kind::Editor { grow: 1.., .. }) || e.height <= n.r.h + 1.0 { 0.0 } else { 40.0 } - n.r.h).max(0.0); let g = [(e.scroll.to[0] + if step { 0.0 } else { dx }).max(0.0), (e.scroll.to[1] + dy).clamp(0.0, most)]; if step { e.scroll.go(g) } else { e.scroll.jump(g) } e.blink = 0.06; } _ => {} } }
        if let Some([x, y]) = self.mouse { let p = self.path(x, y); if self.grab == Grab::None { self.enter(p); } } true
    }
    /// What lies there goes to the right with the finger, so far, if it wants to (`swipe:`, as a message that is to be answered). false: nothing does.
    pub fn swipe(&mut self, x: f32, y: f32, far: f32) -> bool {
        if self.swiped.is_none() { let p = self.path(x, y); let Some(id) = self.root.as_ref().and_then(|r| p.iter().rev().copied().find(|i| find(r, *i).is_some_and(|n| n.m.keys.iter().any(|k| k.0 == "swipe:")))) else { return false }; self.swiped = Some((id, false)); }
        let Some((id, was)) = self.swiped else { return false }; let d = far.max(0.0); let to = if d < SWIPED { d } else { SWIPED + (d - SWIPED) * 0.16 }; let on = d >= SWIPED; if on && !was { feel("medium"); } self.swiped = Some((id, on)); self.dirty = true;
        if let Some(n) = self.root.as_mut().and_then(|r| r.find(id)) { let s = n.m.shift; n.shift.jump([s[0] + to, s[1]]); } true
    }
    /// The finger is gone: it swings back, and who wants to know is told if it was far enough.
    pub fn swipe_end(&mut self, really: bool) { let Some((id, on)) = self.swiped.take() else { return }; let mut out = None; if let Some(n) = self.root.as_mut().and_then(|r| r.find(id)) { let s = n.m.shift; n.shift.go_with(s, Spring::new(0.42, 0.62)); if on && really { out = n.m.keys.iter().find(|k| k.0 == "swipe:").map(|k| k.1); } } if let Some(a) = out { self.emit(a, Val::None); } self.dirty = true; }
    /// A page that lies over another one (it has the key "turn:") goes away to the right with the finger, so far. Who made it is told, and lays
    /// the page before below it ("below:"). false: there is none.
    pub fn turn(&mut self, far: f32) -> bool {
        if self.turn.as_ref().is_none_or(|t| t.left.is_some()) {
            fn f(n: &Node) -> Option<(u32, f32, Act)> { if n.gone { return None; } n.m.keys.iter().find(|k| k.0 == "turn:").map(|k| (n.id, n.r.w, k.1)).or_else(|| n.kids.iter().rev().find_map(f)) } let Some((page, w, act)) = self.root.as_ref().and_then(f) else { return false };
            if matches!(self.turn, Some(Turn { left: Some((_, true)), .. })) { return false; } self.turn = Some(Turn { page, w: w.max(1.0), far: 0.0, act, sp: Speed::default(), left: None }); self.emit(act, Val::Bool(true));
        }
        let now = self.now as f32; if let Some(t) = &mut self.turn { let over = |f: f32| f > t.w * 0.42; if over(far) != over(t.far) { feel("light"); } t.far = far.max(0.0); t.sp.add(now, t.far, 0.0); } self.turning(0.0); self.dirty = true; true
    }
    /// It is let go: true if the page goes, and then the app has to be told that one went back.
    pub fn turned(&mut self) -> bool { let now = self.now as f32; let Some(t) = self.turn.as_mut().filter(|t| t.left.is_none()) else { return false }; let v = t.sp.get(now)[0]; let go = v > 420.0 || t.far > t.w * 0.42 && v > -160.0; t.left = Some((if go { 0.7 } else { 0.45 }, go)); self.swing(go, v); go }
    fn swing(&mut self, go: bool, v: f32) { let Some(t) = &self.turn else { return }; let (page, v, s) = (t.page, v / t.w, Spring::new(0.4, 1.0)); self.dirty = true; if let Some(r) = &mut self.root { if let Some(n) = below(r) { n.tr.set_with(go as u8 as f32, s); n.tr.v[0] = v; } if let Some(n) = r.find(page).filter(|n| !n.gone) { n.tr.set_with(!go as u8 as f32, s); n.tr.v[0] = -v; } } }
    fn turning(&mut self, dt: f32) {
        let Some(t) = &mut self.turn else { return }; let Some(r) = &mut self.root else { return };
        match &mut t.left {
            None => { let k = (t.far / t.w).clamp(0.0, 1.0); if let Some(n) = below(r) { n.trans = Trans::Prev; n.tr.snap(k); } if let Some(n) = r.find(t.page).filter(|n| !n.gone) { n.trans = Trans::Next; n.tr.snap(1.0 - k); } }
            // (an app that keeps the page although one went back gets it again)
            Some((left, go)) => { *left -= dt; if *left > 0.0 { return; } let (go, act) = (*go, t.act); let stays = r.find(t.page).is_some_and(|n| !n.gone); if go && stays { t.left = Some((0.45, false)); self.swing(false, 0.0); } else { self.turn = None; self.emit(act, Val::Bool(false)); } }
        }
    }
    /// The sheet of a phone goes down with the finger, unless there is something in it that can still be scrolled that way.
    fn pulls(&mut self, x: f32, y: f32, dx: f32, dy: f32) -> bool {
        if self.sheet.as_ref().is_none_or(|s| s.left.is_some()) {
            if self.pan.is_some() || dy >= 0.0 || dx.abs() > dy.abs() || self.under(x, y) > 0.5 { return false; } let p = self.path(x, y); let Some(r) = self.root.as_ref() else { return false }; if p.iter().filter_map(|i| find(r, *i)).any(|n| n.drum().is_some()) { return false; }
            if let Some((n, a)) = p.iter().filter_map(|i| find(r, *i)).find_map(|n| n.m.keys.iter().find(|k| k.0 == "falls:" && !n.gone).map(|k| (n, k.1))) { self.sheet = Some(Sheet { body: n.id, veil: 0, high: n.r.h.max(1.0), far: n.shift.x[1], close: a, sp: Speed::default(), left: None }); return self.pulls(x, y, dx, dy); }
            let of = |k: &str| p.iter().filter_map(|i| find(r, *i)).find(|n| !n.gone && n.m.key == key_of(k)); let (Some(s), Some(_), Some(b)) = (of("sheet"), of("hold"), of("body")) else { return false }; let Some(close) = s.m.keys.iter().find(|k| k.0 == "escape").map(|k| k.1) else { return false };
            self.sheet = Some(Sheet { body: b.id, veil: s.kids.iter().find(|k| k.m.key == key_of("veil")).map_or(0, |k| k.id), high: b.r.h.max(1.0), far: b.shift.x[1], close, sp: Speed::default(), left: None });
        }
        let now = self.now as f32; let Some(s) = &mut self.sheet else { return false }; let (was, edge) = (s.far, (s.high * 0.34).min(240.0)); s.far -= dy; if (was > edge) != (s.far > edge) { feel("light"); } s.sp.add(now, 0.0, s.far); let (body, veil, high, far) = (s.body, s.veil, s.high, s.far); self.dirty = true;
        if let Some(r) = &mut self.root { if let Some(n) = r.find(body) { n.shift.jump([0.0, if far < 0.0 { -18.0 * (1.0 - (far / 90.0).exp()) } else { far }]); } if let Some(n) = r.find(veil) { n.alpha.snap(1.0 - 0.7 * (far / high).clamp(0.0, 1.0)); } } true
    }
    /// It is let go: far enough down, or thrown, it is closed as if one had tapped beside it; else it jumps back.
    fn lets(&mut self, s: &mut Sheet) { let v = s.sp.get(self.now as f32)[1]; self.dirty = true; if v > 700.0 || s.far > (s.high * 0.34).min(240.0) && v > -150.0 { s.left = Some(0.35); self.emit(s.close, Val::None); } else { self.springs(s, v); } }
    fn springs(&mut self, s: &Sheet, v: f32) { if let Some(r) = &mut self.root { if let Some(n) = r.find(s.body).filter(|n| !n.gone) { n.shift.go_with([0.0; 2], Spring::new(0.42, if s.veil == 0 { 0.9 } else { 0.74 })); n.shift.v[1] = v; } if let Some(n) = r.find(s.veil).filter(|n| !n.gone) { let a = n.m.alpha.unwrap_or(1.0); n.alpha.set(a); } } }
    /// The fingers leave: it glides on.
    pub fn wheel_end(&mut self) { if let Some(mut s) = self.sheet.take() { if s.left.is_none() { self.lets(&mut s); if s.left.is_some() { self.sheet = Some(s); } return; } self.sheet = Some(s); }
        let now = self.now as f32; if let Some(n) = self.pan.take().and_then(|i| self.root.as_mut().and_then(|r| r.find(i))) { if let Ex::Scroll(s) = &mut n.ex { let v = s.sp.get(now)[0]; s.sp.reset(); match n.m.keys.iter().find(|k| k.0 == "drum:" || k.0 == "steps:" || k.0 == "pages:") { Some(k) if k.0 == "pages:" => s.s.leaf(v, k.1 as f32), Some(k) => s.s.land(v, k.1 as f32), None => s.s.release(v) } } } self.dirty = true; }
    /// How far what it shows has been scrolled.
    pub fn scrolled(&self) -> f32 { fn at(n: &Node) -> Option<f32> { if let Ex::Scroll(s) = &n.ex { return Some(s.s.at); } n.kids.iter().filter(|k| !k.gone).find_map(at) } self.root.as_ref().and_then(at).unwrap_or(0.0) }
    pub fn scroll_state(&mut self, id: u32) -> Option<&mut Scroller> { match self.root.as_mut()?.find(id).map(|n| &mut n.ex) { Some(Ex::Scroll(s)) => Some(&mut s.s), _ => None } }

    /// A key. true: somebody took it.
    pub fn key(&mut self, k: &Key) -> bool { let _l = gfx::Letters::round(self.round);
        self.still = 0.0; self.tipped = false; self.beat = self.now + PASSED.with(|p| p.get()); let combo = k.combo(); let id = self.focus; let mut out: Vec<Out> = vec![]; let mut took = false; self.dirty = true;
        // (keys that the app wants for itself although somebody writes)
        let claimed: Vec<&str> = ["up", "down", "enter", "escape", "cmd+v"].into_iter().filter(|c| self.root.as_ref().is_some_and(|r| shortcut(r, c).is_some())).collect(); let first = |c: &str| claimed.contains(&c);
        if let Some(n) = self.root.as_mut().and_then(|r| r.find(id)) {
            match (&mut n.ex, &n.kind) {
                (Ex::Edit(e), Kind::Field { act, done, secret, .. }) => match k.name.as_str() {
                    "enter" => if *done != 0 { e.sent = true; let (a, s) = (*done, e.s.clone()); out.push(Out::Event(Event { act: a, val: Val::Str(s) })); took = true; }, "escape" | "up" | "down" | "tab" => {}
                    "c" | "x" if k.cmd && !k.shift => { took = true; if e.has_sel() && !*secret { out.push(Out::Copy(e.selected().into())); if k.name == "x" { e.insert(""); } } } "v" if k.cmd => { took = true; out.push(Out::Paste); }
                    _ => { took = e.key(k); if e.changed { e.changed = false; let s = e.s.clone(); e.told.push(s.clone()); if e.told.len() > 64 { e.told.remove(0); } out.push(Out::Event(Event { act: *act, val: Val::Str(s) })); } }
                },
                // one that grows with what is written: a message
                (Ex::Edit(e), Kind::Editor { grow: 1.., act, done, .. }) => { let bare = !k.cmd && !k.ctrl && !k.alt; match k.name.as_str() {
                    "up" | "down" | "enter" | "escape" if bare && !k.shift && first(&k.name) => {} "escape" | "tab" => {}
                    "enter" if !k.shift && *done != 0 => { took = true; e.expand(0); e.changed = false; e.sent = true; out.push(Out::Event(Event { act: *done, val: Val::Str(e.s.clone()) })); }
                    "c" | "x" if k.cmd && !k.shift => { took = true; if e.has_sel() { out.push(Out::Copy(e.selected().into())); if k.name == "x" { e.insert(""); } } } "v" if k.cmd && !first("cmd+v") => { took = true; out.push(Out::Paste); } "v" if k.cmd => {}
                    _ => took = e.key(k),
                } if std::mem::take(&mut e.changed) { let s = e.s.clone(); e.told.push(s.clone()); if e.told.len() > 64 { e.told.remove(0); } out.push(Out::Event(Event { act: *act, val: Val::Str(s) })); } }
                (Ex::Edit(e), Kind::Editor { .. }) => match k.name.as_str() { "escape" if e.hint.is_none() => {} "c" | "x" if k.cmd && !k.shift => { took = true; if !e.has_sel() { let a = e.at; e.line(a); } out.push(Out::Copy(e.selected().into())); if k.name == "x" { e.insert(""); } } "v" if k.cmd => { took = true; out.push(Out::Paste); } _ => took = e.key(k) },
                (_, Kind::Term { act, .. }) => { if k.name == "v" && (k.cmd && !k.ctrl || k.ctrl && k.shift) { out.push(Out::Paste); took = true; } else if k.name == "c" && (k.cmd && !k.ctrl || k.ctrl && k.shift) { out.push(Out::Event(Event { act: *act, val: Val::Str("\0c".into()) })); took = true; } else if let Some(s) = term_key(k) { out.push(Out::Event(Event { act: *act, val: Val::Str(s) })); took = true; } }
                _ => {}
            }
            if matches!(n.ex, Ex::Edit(_)) && took { self.last.0 = -9.0; }
        }
        let relayout = took && self.root.as_mut().and_then(|r| r.find(id)).is_some_and(|n| matches!(n.ex, Ex::Edit(_))); self.out.extend(out);
        if relayout { self.grown(id); self.place(true); self.reveal(id); return true; } if took { return true; }
        if let Some(a) = self.root.as_ref().and_then(|r| shortcut(r, &combo)) { if self.focus != 0 { let keep = self.focus; self.blur(); self.focus = keep; } self.emit(a, Val::None); return true; }
        match k.name.as_str() {
            // (somebody who wants every key: a letter as it is, the others by name)
            _ if self.root.as_ref().is_some_and(|r| shortcut(r, "any").is_some()) && !k.cmd => { let a = self.root.as_ref().and_then(|r| shortcut(r, "any")).unwrap(); let s = if k.text.is_empty() || k.ctrl || k.text.chars().any(|c| c.is_control()) { combo } else { k.text.clone() }; self.emit(a, Val::Str(s)); true }
            "tab" => { let mut all = vec![]; if let Some(r) = &self.root { stops(r, self.focus, &mut all); } if all.is_empty() { return false; } let i = all.iter().position(|a| *a == self.focus); let n = all.len(); let i = match i { None => if k.shift { n - 1 } else { 0 }, Some(i) => if k.shift { (i + n - 1) % n } else { (i + 1) % n } }; self.blur(); self.focus = all[i]; self.ring = true; if let Some(Ex::Edit(e)) = self.root.as_mut().and_then(|r| r.find(all[i])).map(|n| &mut n.ex)  { if !e.many { e.all(); } } self.reveal(all[i]); true }
            "up" | "down" | "left" | "right" | "pageup" | "pagedown" | "home" | "end" if !k.cmd && !k.ctrl && !k.alt && !k.shift => self.walk(&k.name),
            "enter" | "space" | " " if self.ring => { let r = self.root.as_ref().and_then(|r| r.where_is(id)); let mut ev = None; if let Some(n) = self.root.as_mut().and_then(|r| r.find(id)) { n.press.kick(6.0); match &mut n.kind { Kind::Toggle { on, act } | Kind::Check { on, act, .. } => { *on = !*on; n.val.set(*on as u8 as f32); ev = Some((*act, Val::Bool(*on))); } _ => if n.m.tap != 0 { ev = Some((n.m.tap, Val::None)); } else if let (false, Some(r)) = (n.m.menu.is_empty(), r) { let m = n.m.menu.clone(); self.out.push(Out::Menu(m, r, false)); return true; } } } match ev { Some((a, v)) => { self.emit(a, v); true } None => false } }
            _ => false,
        }
    }
    /// What has the keys now is brought into sight, in every list that it lies in.
    fn reveal(&mut self, id: u32) {
        fn f(n: &mut Node, id: u32) -> Option<Rect> {
            let r = n.r; if n.id == id { return Some(r); } let t = n.kids.iter_mut().filter(|k| !k.gone).find_map(|k| f(k, id))?; let top = if n.m.glass == Some(Glass::Side) { 62.0 } else { 0.0 };
            let (Ex::Scroll(s), Kind::Scroll { across, .. }) = (&mut n.ex, &n.kind) else { return Some(t.shift(r.x, r.y)) }; let x = *across; let (from, size, page) = if x { (t.x, t.w, r.w) } else { (t.y - top, t.h, r.h - top) }; let at = s.s.aim(); let edge = 20.0f32.min(((page - size) / 2.0).max(0.0));
            let to = if size > page { if from + size < at + 40.0 || from > at + page - 40.0 { from } else { at } } else if from - edge < at { from - edge } else if from + size + edge > at + page { from + size + edge - page } else { at }; if (to - at).abs() > 0.5 { s.s.to(to); }
            let at = s.s.aim(); Some(if x { t.shift(r.x - at, r.y) } else { t.shift(r.x, r.y - at) })
        }
        if let Some(r) = &mut self.root { f(r, id); } self.dirty = true;
    }
    /// The arrows without a mouse: to the next thing on that side, and where there is none the page moves on.
    fn walk(&mut self, to: &str) -> bool {
        let far = matches!(to, "pageup" | "pagedown" | "home" | "end"); let on = self.ring || self.root.as_ref().and_then(|r| find(r, self.focus)).is_some_and(|n| matches!(n.kind, Kind::Field { .. } | Kind::Editor { .. })); let id = self.focus;
        // a slider and a choice between a few things are moved by them
        if on && !far { let mut ev = None; if let Some(n) = self.root.as_mut().and_then(|r| r.find(id)) { match &mut n.kind {
            Kind::Slider { v, act, up, marks, .. } => { let d = match (to, *up) { ("right", false) | ("up", true) => 1.0, ("left", false) | ("down", true) => -1.0, _ => 0.0 }; if d != 0.0 { *v = (*v + d / if *marks > 1 { (*marks - 1) as f32 } else { 20.0 }).clamp(0.0, 1.0); ev = Some((*act, *v as f64)); n.val.set(*v); } }
            Kind::Segment { items, sel, act } if to == "left" || to == "right" => { let k = if to == "left" { sel.saturating_sub(1) } else { (*sel + 1).min(items.len().max(1) as u16 - 1) }; *sel = k; ev = Some((*act, k as f64)); n.val.set(k as f32); } _ => {} } }
            if let Some((a, v)) = ev { self.emit(a, Val::Num(v)); return true; } }
        let mut v: Vec<Spot> = vec![]; let mut rolls: Vec<(u32, Rect, bool, f32, f32)> = vec![]; if let Some(r) = &self.root { spots(r, [0.0; 2], rect(0.0, 0.0, self.w, self.h), &mut vec![], &mut v, &mut rolls); }
        let here = if on { v.iter().find(|s| s.id == id).cloned() } else { None }; let (down, across) = (matches!(to, "down" | "right" | "pagedown" | "end"), matches!(to, "left" | "right"));
        // where it lies, or the largest list that is seen
        let mut around: Vec<u32> = match &here { Some(h) if !far || !h.rolls.is_empty() => h.rolls.clone(), _ => rolls.iter().filter(|r| !r.2 && r.4 > 0.5 && r.1.w > 0.0 && r.1.h > 0.0).max_by(|a, b| (a.1.w * a.1.h).total_cmp(&(b.1.w * b.1.h))).map(|r| r.0).into_iter().collect() };
        let roll = |i: u32| rolls.iter().find(|r| r.0 == i).copied(); let can = |i: u32| roll(i).filter(|r| r.2 == across && if down { r.3 < r.4 - 0.5 } else { r.3 > 0.5 });
        if far { while let Some(i) = around.pop() { if let Some(r) = can(i) { let goal = match to { "home" => 0.0, "end" => r.4, "pagedown" => r.3 + r.1.h * 0.9, _ => r.3 - r.1.h * 0.9 }; self.roll(i, goal); return true; } } return false; }
        let Some(h) = here else { if across { return false; } let i = around.last().copied(); let mut l = v.iter().filter(|s| s.seen && i.is_none_or(|i| s.rolls.contains(&i))); let first = l.clone().find(|s| s.one).or_else(|| if down { l.next() } else { l.last() }).map(|s| s.id);
            return match (first, i.and_then(can)) { (Some(f), _) => { self.go(f); true } (None, Some(r)) => { self.roll(r.0, r.3 + if down { 70.0 } else { -70.0 }); true } _ => false } };
        loop {
            let n = around.len(); let c = h.r; let side = |a0: f32, a1: f32, b0: f32, b1: f32| (b0 - a1).max(a0 - b1).max(0.0);
            let best = v.iter().filter(|s| s.id != id && s.rolls.starts_with(&around) && (s.seen || s.rolls.len() <= n)).filter_map(|s| { let r = s.r; let (gap, off, mid) = match to { "down" => (r.y - c.bottom(), side(c.x, c.right(), r.x, r.right()), r.cx() - c.cx()), "up" => (c.y - r.bottom(), side(c.x, c.right(), r.x, r.right()), r.cx() - c.cx()), "right" => (r.x - c.right(), side(c.y, c.bottom(), r.y, r.bottom()), r.cy() - c.cy()), _ => (c.x - r.right(), side(c.y, c.bottom(), r.y, r.bottom()), r.cy() - c.cy()) };
                if gap < -0.4 * if across { r.w.min(c.w) } else { r.h.min(c.h) } || across && off > 30.0 { return None; } Some((gap.max(0.0), gap.max(0.0) + 2.0 * off + 0.05 * mid.abs(), s.id)) }).min_by(|a, b| a.1.total_cmp(&b.1));
            // (something to read may lie between: then a piece of the way)
            let roll = around.last().and_then(|i| can(*i)); if let Some(r) = roll { if best.is_none_or(|b| b.0 > if across { r.1.w } else { r.1.h } * 0.6) { self.roll(r.0, r.3 + if down { 1.0 } else { -1.0 } * (if across { r.1.w } else { r.1.h } * 0.4).min(160.0)); return true; } }
            if let Some(b) = best { self.go(b.2); return true; } if around.pop().is_none() { return false; }
        }
    }
    /// The keys are at a line of a list that one chooses from.
    pub fn chosen_line(&self) -> bool { fn f(n: &Node, id: u32, l: bool) -> bool { let l = l || n.m.one && matches!(n.kind, Kind::Scroll { .. }); n.id == id && l || n.kids.iter().any(|k| f(k, id, l)) } self.ring && self.root.as_ref().is_some_and(|r| f(r, self.focus, false)) }
    fn go(&mut self, id: u32) { self.blur(); self.focus = id; self.ring = true; if let Some(e) = self.editing(id) { if !e.many { e.all(); } } self.reveal(id); }
    fn roll(&mut self, id: u32, to: f32) { if let Some(s) = self.scroll_state(id) { s.to(to); } self.dirty = true; }
    pub fn paste(&mut self, s: &str) { let _l = gfx::Letters::round(self.round); let id = self.focus; let mut ev = None; if let Some(n) = self.root.as_mut().and_then(|r| r.find(id)) { match (&mut n.ex, &n.kind) { (Ex::Edit(e), Kind::Field { act, .. } | Kind::Editor { act, grow: 1.., .. }) => { e.insert(s); e.changed = false; e.told.push(e.s.clone()); ev = Some((*act, e.s.clone())); } (Ex::Edit(e), _) => e.insert(s), (_, Kind::Term { act, .. }) => ev = Some((*act, s.into())), _ => {} } } if let Some((a, s)) = ev { self.emit(a, Val::Str(s)); } self.grown(id); self.place(true); }
    /// What grows with its text has another height now.
    fn grown(&mut self, id: u32) { if let Some(r) = &mut self.root { if r.find(id).is_some_and(|n| matches!(n.kind, Kind::Editor { grow: 1.., .. })) { r.grown(id); } } }
    /// Whether signs can be put together where one writes (not in a password), and whether what is begun can be seen there.
    pub fn composes(&mut self) -> Option<bool> { let id = self.focus; let n = self.root.as_mut().and_then(|r| r.find(id))?; match (&n.ex, &n.kind) { (_, Kind::Term { .. }) => Some(false), (Ex::Edit(_), Kind::Field { secret, .. }) => (!secret).then_some(true), (Ex::Edit(_), _) => Some(true), _ => None } }
    /// Words that others put together (Japanese, Korean, Chinese): what is decided is written, what is not yet stays marked after it, and is taken away by the next ones.
    pub fn compose(&mut self, s: &str, open: &str) {
        let id = self.focus; let edit = self.root.as_mut().and_then(|r| r.find(id)).is_some_and(|n| matches!(n.ex, Ex::Edit(_))); if !edit { if !s.is_empty() { self.paste(s); } return; }
        self.paste(&format!("{s}{open}")); if let Some(Ex::Edit(e)) = self.root.as_mut().and_then(|r| r.find(id)).map(|n| &mut n.ex) { e.from = e.at - open.len().min(e.at); } self.dirty = true;
    }
    /// What was open is as it should be.
    pub fn composed(&mut self) { let id = self.focus; if let Some(Ex::Edit(e)) = self.root.as_mut().and_then(|r| r.find(id)).map(|n| &mut n.ex) { e.from = e.at; } self.dirty = true; }
    /// Text is being said or written by someone else (dictation).
    pub fn writes(&mut self) -> bool { let id = self.focus; self.root.as_mut().and_then(|r| r.find(id)).is_some_and(|n| matches!(n.ex, Ex::Edit(_)) || matches!(n.kind, Kind::Term { .. })) }
    /// Choose a part of what is in the field where one writes.
    pub fn mark(&mut self, a: usize, b: usize) { let _l = gfx::Letters::round(self.round); let id = self.focus; if let Some(Ex::Edit(e)) = self.root.as_mut().and_then(|r| r.find(id)).map(|n| &mut n.ex) { let f = |mut i: usize| { i = i.min(e.s.len()); while !e.s.is_char_boundary(i) { i -= 1; } i }; let (a, b) = (f(a), f(b)); e.from = a; e.at = b; self.dirty = true; } }
    pub fn cursor(&self) -> Cursor { let Some(r) = &self.root else { return Cursor::Arrow }; for i in self.hover.iter().rev() { if let Some(n) = find(r, *i) { match n.kind { Kind::Field { .. } | Kind::Editor { .. } | Kind::Term { .. } => return Cursor::Text, Kind::Text(ref t) if !t.links.is_empty() => return if self.mouse.and_then(|m| link(r, *i, m[0], m[1])).is_some() { Cursor::Hand } else { Cursor::Arrow }, _ => {} } match n.m.cursor { 1 => return Cursor::Hand, 2 => return Cursor::EastWest, 3 => return Cursor::NorthSouth, 4 => return Cursor::Cross, _ => {} } } } Cursor::Arrow }
    /// Something is dropped here: who wants it?
    pub fn drop_at(&mut self, x: f32, y: f32, what: &str) -> bool { let p = self.path(x, y); let Some(r) = &self.root else { return false }; let a = p.iter().rev().find_map(|i| find(r, *i).map(|n| n.m.drop).filter(|a| *a != 0)); match a { Some(a) => { self.emit(a, Val::Drop(what.into())); true } None => false } }
    pub fn drag_over(&mut self, x: f32, y: f32) { let p = self.path(x, y); let q: Vec<u32> = match &self.root { Some(r) => p.into_iter().filter(|i| find(r, *i).is_some_and(|n| n.m.drop != 0)).collect(), None => vec![] }; self.enter(q); self.dirty = true; }
    /// All commands with a key, for the menu bar.
    pub fn rect_of(&self, key: u64) -> Option<Rect> { self.root.as_ref()?.find_key(key) }
}

/// The word that leads somewhere at this place of the text `id`.
fn link(root: &Node, id: u32, x: f32, y: f32) -> Option<String> {
    let r = root.where_is(id)?; let n = find(root, id)?; let (Kind::Text(t), Ex::Text(e)) = (&n.kind, &n.ex) else { return None }; let l = e.t.as_ref()?; let (lx, ly) = (x - r.x, y - r.y - if l.lines.len() <= 1 { (r.h - l.h) / 2.0 } else { 0.0 });
    if ly < 0.0 || ly > l.h { return None; } let i = l.hit(lx, ly); let c = l.caret(i); if (c.0 - lx).abs() > t.size { return None; } let i = if c.0 > lx && i > 0 { i - 1 } else { i } as u32; t.links.iter().find(|k| k.0 <= i && i < k.1).map(|k| k.2.clone())
}
/// Who has come into sight since the last picture (`c`: what is seen of the place it lies in).
fn shown(n: &mut Node, c: Rect, out: &mut Vec<(Act, Val)>) {
    if n.gone { return; } let r = n.r.shift(n.m.shift[0], n.m.shift[1]); let (x0, y0, x1, y1) = (r.x.max(c.x), r.y.max(c.y), r.right().min(c.right()), r.bottom().min(c.bottom())); let sees = x1 > x0 && y1 > y0;
    if n.m.show != 0 { if sees && !n.inside { out.push((n.m.show, Val::None)); } n.inside = sees; }
    if let (Some((h, drum)), Ex::Scroll(s), Kind::Scroll { tells: a, .. }) = (n.m.keys.iter().find(|k| k.0 == "drum:" || k.0 == "pages:").map(|k| (k.1 as f32, k.0 == "drum:")), &mut n.ex, &n.kind) { let i = (s.s.at.clamp(0.0, s.s.max) / h).round() as i32; if i != s.line { if s.line >= 0 && *a != 0 { if drum { feel("select"); } out.push((*a, Val::Num(i as f64))); } s.line = i; } }
    else if let (Ex::Scroll(s), Kind::Scroll { tells: a @ 1.., .. }) = (&mut n.ex, &n.kind) { let e = s.s.aim() >= s.s.max - 60.0; if e != s.ended { s.ended = e; out.push((*a, Val::Bool(e))); } }
    let o = n.origin(); let c = if n.m.clip || matches!(n.kind, Kind::Scroll { .. }) { rect(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0)) } else { c }.shift(-r.x - o[0], -r.y - o[1]);
    for k in n.kids.iter_mut().filter(|k| k.shows) { shown(k, c, out); }
}
fn forget(n: &mut Node) { n.forget(); for k in &mut n.kids { forget(k); } }
/// The first place to write in, if `n` holds one.
fn writes(n: &Node) -> Option<u32> { if n.gone { return None; } if matches!(n.kind, Kind::Field { .. } | Kind::Editor { .. } | Kind::Term { .. }) { return Some(n.id); } n.kids.iter().find_map(writes) }
fn tell(n: &mut Node, out: &mut Vec<(Act, String)>) { if let (Ex::Edit(e), Kind::Editor { act, .. }) = (&mut n.ex, &n.kind) { if e.changed && e.quiet > 0.22 { e.changed = false; e.told.push(e.s.clone()); if e.told.len() > 12 { e.told.remove(0); } out.push((*act, e.s.clone())); } } for k in &mut n.kids { tell(k, out); } }
fn mix(a: Rect, b: Rect, k: f32) -> Rect { let l = |a: f32, b: f32| a + (b - a) * k; rect(l(a.x, b.x), l(a.y, b.y), l(a.w, b.w).max(1.0), l(a.h, b.h).max(1.0)) }
fn below(n: &mut Node) -> Option<&mut Node> { if n.gone { return None; } if n.m.keys.iter().any(|k| k.0 == "below:") { return Some(n); } n.kids.iter_mut().find_map(below) }
/// It is to be felt as soon as the finger is there (`View::feels`).
fn felt_at(n: &Node) -> Option<&'static str> { n.m.keys.iter().find(|k| k.0 == "feels:").and_then(|k| feel::KINDS.get(k.1 as usize).copied()) }
fn find(n: &Node, id: u32) -> Option<&Node> { if n.id == id { return Some(n); } n.kids.iter().find_map(|k| find(k, id)) }
/// Pressed from here on; more than a few at once nobody has fingers for.
fn warm(l: &mut Vec<(u32, [f32; 2])>, id: u32, x: f32, y: f32) { l.retain(|w| w.0 != id); if l.len() > 5 { l.remove(0); } l.push((id, [x, y])); }
fn wants(n: &Node) -> bool { let m = &n.m; m.tap != 0 || m.twice != 0 || m.alt != 0 || m.over != 0 || m.moved != 0 || m.pull != 0 || m.wheel != 0 || !m.menu.is_empty() || !m.ctx.is_empty() || m.drag.is_some() || m.drop != 0 || m.hover.is_some() || m.light || !m.tip.is_empty() || matches!(n.kind, Kind::Toggle { .. } | Kind::Check { .. } | Kind::Slider { .. } | Kind::Segment { .. } | Kind::Field { .. } | Kind::Editor { .. } | Kind::Term { .. } | Kind::Scroll { .. }) }
/// Which parts lie under this point, from the outside in. true: it is taken
/// (what lies below gets nothing of it).
fn hit(n: &Node, x: f32, y: f32, p: &mut Vec<u32>) -> bool {
    if n.gone || n.m.off || n.alpha.goal() < 0.02 { return false; } let r = Rect::from(n.at.x).shift(n.shift.x[0], n.shift.x[1]); let inside = r.has(x, y); if !inside && (n.m.clip || matches!(n.kind, Kind::Scroll { .. })) { return false; }
    let o = n.origin(); let (lx, ly) = (x - r.x, y - r.y); p.push(n.id); let len = p.len();
    for k in n.kids.iter().rev() { if hit(k, lx - o[0], ly - o[1], p) { return true; } }
    p.truncate(len); if inside && (wants(n) || n.m.bg.is_some() || n.m.glass.is_some()) { return true; } p.pop(); false
}
fn shortcut(n: &Node, c: &str) -> Option<Act> { if n.gone || n.m.off { return None; } n.kids.iter().rev().find_map(|k| shortcut(k, c)).or_else(|| n.m.keys.iter().find(|k| k.0 == c).map(|k| k.1)) }
fn term_cell(size: f32) -> [f32; 2] { let c = gfx::text("0", &gfx::Style { mono: true, lead: 1.35, ..gfx::Style::new(size, 400) }, &Default::default()); [c.w, c.h] }
fn stop(n: &Node) -> bool { n.m.tap != 0 && n.m.press.is_some() || !n.m.menu.is_empty() || matches!(n.kind, Kind::Toggle { act: 1.., .. } | Kind::Check { act: 1.., .. } | Kind::Slider { act: 1.., .. } | Kind::Segment { act: 1.., .. } | Kind::Field { .. } | Kind::Editor { .. } | Kind::Term { .. }) }
/// Where Tab stops, in order. A list of which one line is chosen is one stop: from line to line the arrows go.
fn stops(n: &Node, now: u32, v: &mut Vec<u32>) {
    if n.gone || n.m.off { return; }
    if n.m.one && matches!(n.kind, Kind::Scroll { .. }) { fn f(n: &Node, now: u32, l: &mut [u32; 3]) { if n.gone || n.m.off { return; } if stop(n) { if l[0] == 0 { l[0] = n.id; } if n.m.one { l[1] = n.id; } if n.id == now { l[2] = now; } } for k in &n.kids { f(k, now, l); } } let mut l = [0; 3]; f(n, now, &mut l); v.extend(l.into_iter().rev().find(|i| *i != 0)); return; }
    if stop(n) { v.push(n.id); } for k in &n.kids { stops(k, now, v); }
}
/// Something the keys can go to: where it lies when all has arrived, and in which lists.
#[derive(Clone)] struct Spot { id: u32, r: Rect, rolls: Vec<u32>, seen: bool, one: bool }
fn spots(n: &Node, o: [f32; 2], c: Rect, rolls: &mut Vec<u32>, v: &mut Vec<Spot>, l: &mut Vec<(u32, Rect, bool, f32, f32)>) {
    if n.gone || n.m.off || n.alpha.goal() < 0.02 { return; } let r = n.r.shift(o[0] + n.m.shift[0], o[1] + n.m.shift[1]); let (x0, y0, x1, y1) = (r.x.max(c.x), r.y.max(c.y), r.right().min(c.right()), r.bottom().min(c.bottom()));
    if stop(n) { v.push(Spot { id: n.id, r, rolls: rolls.clone(), seen: x1 - x0 > r.w.min(12.0) * 0.9 && y1 - y0 > r.h.min(12.0) * 0.9, one: n.m.one }); }
    let mut o = [r.x, r.y]; let mut c = c; let list = if let (Ex::Scroll(s), Kind::Scroll { across, .. }) = (&n.ex, &n.kind) { let at = s.s.aim(); o[*across as usize ^ 1] -= at; c = rect(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0)); l.push((n.id, c, *across, at, s.s.max)); rolls.push(n.id); true } else { false };
    for k in &n.kids { spots(k, o, c, rolls, v, l); } if list { rolls.pop(); }
}
fn term_key(k: &Key) -> Option<String> {
    let m = 1 + k.shift as u8 + 2 * k.alt as u8 + 4 * k.ctrl as u8; let arrow = |c: char| if m > 1 { format!("\x1b[1;{m}{c}") } else { format!("\x1b[{c}") };
    Some(match k.name.as_str() { "enter" => "\r".into(), "backspace" => if k.alt { "\x1b\x7f".into() } else { "\x7f".into() }, "tab" => if k.shift { "\x1b[Z".into() } else { "\t".into() }, "escape" => "\x1b".into(), "up" => arrow('A'), "down" => arrow('B'), "right" => arrow('C'), "left" => arrow('D'), "home" => arrow('H'), "end" => arrow('F'), "delete" => "\x1b[3~".into(), "pageup" => "\x1b[5~".into(), "pagedown" => "\x1b[6~".into(), "insert" => "\x1b[2~".into(),
        "f1" => "\x1bOP".into(), "f2" => "\x1bOQ".into(), "f3" => "\x1bOR".into(), "f4" => "\x1bOS".into(), "f5" => "\x1b[15~".into(), "f6" => "\x1b[17~".into(), "f7" => "\x1b[18~".into(), "f8" => "\x1b[19~".into(), "f9" => "\x1b[20~".into(), "f10" => "\x1b[21~".into(), "f12" => "\x1b[24~".into(),
        n if k.ctrl && n.len() == 1 => { let c = n.as_bytes()[0].to_ascii_lowercase(); if c.is_ascii_lowercase() { ((c - b'a' + 1) as char).to_string() } else { match c { b'[' => "\x1b".into(), b'\\' => "\x1c".into(), b']' => "\x1d".into(), b' ' => "\0".into(), _ => return None } } }
        _ if k.text.is_empty() || k.cmd => return None, _ => if k.alt { format!("\x1b{}", k.text) } else { k.text.clone() } })
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The tabs of Terminal: the window is moved by them, and a press without a pull chooses one.
    /// A message goes to the right with the finger and comes back; only from so far on it is answered, and nothing else there hears of it.
    #[test] fn a_password_can_be_seen() {
        crate::kit::for_phones(true); let v = || { let mut f = field("geheim12", "Password", 3).fill_w().h(50.0).focus().key("word"); if let Kind::Field { secret, .. } = &mut f.kind { *secret = true; } column().fill().add(f) }; let mut u = Ui::new(384.0, 500.0, Theme { phone: Some(gfx::hex(0)), ..Theme::default() });
        fn seen(n: &Node) -> bool { matches!(&n.ex, Ex::Edit(e) if e.seen) || n.kids.iter().any(seen) } u.set(v()); u.tick(0.016); assert!(u.writes()); u.down(365.0, 25.0, 0, false); u.up(365.0, 25.0); assert!(u.writes() && seen(u.root.as_ref().unwrap())); u.set(v()); assert!(seen(u.root.as_ref().unwrap()));
        assert_eq!(u.pen().unwrap().kind, "secret"); u.down(365.0, 25.0, 0, false); u.up(365.0, 25.0); assert!(!seen(u.root.as_ref().unwrap())); u.down(100.0, 25.0, 0, false); u.up(100.0, 25.0); assert!(!seen(u.root.as_ref().unwrap()));
    }
    /// A page that moves under the finger sends the keyboard away, and a field that wants the focus by itself gets it back only when it is touched.
    #[test] fn a_page_that_moves_ends_the_writing() {
        crate::kit::for_phones(true); let v = || { let mut l = column().fill_w().add(field("", "Name", 3).fill_w().h(44.0).focus().key("name")); for i in 0..40 { l = l.add(text(format!("{i}"), 15.0).h(40.0)); } pile().fill().add(scroll(l).fill()) }; let mut u = Ui::new(384.0, 500.0, Theme { phone: Some(gfx::hex(0)), ..Theme::default() });
        u.set(v()); u.tick(0.016); assert!(u.writes()); assert!(u.wheel(190.0, 300.0, 4.0, 2.0, false) || u.writes()); u.wheel_end(); u.wheel(190.0, 300.0, 0.0, 12.0, false); u.wheel_end(); assert!(!u.writes()); u.set(v()); u.tick(0.016); assert!(!u.writes(), "it comes back by itself");
        u.wheel(190.0, 300.0, 0.0, -60.0, false); u.wheel_end(); for _ in 0..90 { u.tick(0.016); } u.down(60.0, 20.0, 0, false); u.up(60.0, 20.0); assert!(u.writes()); u.set(v()); assert!(u.writes()); u.unfocus(); assert!(!u.writes());
    }
    #[test] fn a_message_is_answered() { fn run(u: &mut Ui, s: f32) { for _ in 0..(s * 120.0) as usize { u.tick(1.0 / 120.0); } } crate::kit::for_phones(true); let _ = crate::feel::felt();
        let mut u = Ui::new(384.0, 800.0, Theme { phone: Some(gfx::hex(0)), ..Theme::default() }); u.set(pile().fill().add(row().h(50.0).fill_w().tap(7).swipes(9))); run(&mut u, 1.0); u.out.clear();
        assert!(!u.swipe(100.0, 600.0, 30.0)); assert!(u.swipe(100.0, 410.0, 30.0) || u.swipe(100.0, 25.0, 30.0)); u.swipe_end(true); assert!(u.out.is_empty()); run(&mut u, 2.0);
        let y = if u.swipe(100.0, 410.0, 30.0) { 410.0 } else { 25.0 }; assert!(u.swipe(100.0, y, 90.0)); assert_eq!(crate::feel::felt(), Some("medium")); u.swipe_end(true); assert!(u.out.iter().any(|o| matches!(o, Out::Event(e) if e.act == 9)) && !u.out.iter().any(|o| matches!(o, Out::Event(e) if e.act == 7))); crate::kit::for_phones(false);
    }
    #[test] fn a_tab_in_the_title_moves_the_window() {
        let tab = |i: u32, bar: bool| { let v = row().h(30.0).fill_w().tap(i); if bar { v.titlebar() } else { v } }; let mut u = Ui::new(400.0, 200.0, Theme::default());
        u.set(column().align(Side::Fill).fill().add(row().h(52.0).add(tab(1, false)).add(tab(2, true)))); u.tick(0.016); assert!(u.takes(100.0, 26.0)); assert!(!u.takes(300.0, 26.0)); assert!(u.out.is_empty());
        u.tapped(300.0, 26.0); assert!(u.out.iter().any(|o| matches!(o, Out::Event(e) if e.act == 2)), "{:?}", u.out.len()); u.out.clear(); u.tapped(100.0, 26.0); assert!(u.out.is_empty());
    }
    /// The sheet of a phone goes down with the finger: a little, and it jumps back; far, or fast, and it is closed. A list in it that is not at its beginning comes first.
    #[test] fn a_sheet_is_pulled_down() {
        crate::kit::for_phones(true); let v = |n: usize| pile().fill().add(crate::kit::sheet(column().fill_w().pad(20.0).add(gap().h(60.0)).add(scroll(column().fill_w().kids((0..n).map(|i| row().h(40.0).fill_w().tap(100 + i as u32)).collect::<Vec<_>>())).h(200.0)), 7).on_key("escape", 7)); let run = |u: &mut Ui, s: f32| for _ in 0..(s * 120.0) as u32 { u.tick(1.0 / 120.0); };
        let mut u = Ui::new(384.0, 800.0, Theme { phone: Some(gfx::hex(0)), ..Theme::default() }); u.set(v(20)); run(&mut u, 1.0); let at = |u: &Ui| { let r = u.root.as_ref().unwrap(); fn f(n: &Node) -> Option<f32> { if n.m.key == key_of("body") { return Some(n.shift.x[1]); } n.kids.iter().find_map(f) } f(r) };
        let pull = |u: &mut Ui, y: f32, d: f32, n: u32| for _ in 0..n { u.wheel(190.0, y, 0.0, -d, false); u.tick(1.0 / 120.0); }; let closed = |u: &mut Ui| std::mem::take(&mut u.out).iter().any(|o| matches!(o, Out::Event(e) if e.act == 7));
        pull(&mut u, 540.0, 2.0, 20); assert_eq!(at(&u), Some(40.0)); for _ in 0..20 { u.tick(1.0 / 120.0); } u.wheel_end(); assert!(!closed(&mut u)); run(&mut u, 1.0); assert!(at(&u).unwrap().abs() < 0.5);
        pull(&mut u, 540.0, 9.0, 12); u.wheel_end(); assert!(closed(&mut u), "thrown"); run(&mut u, 1.0); assert!(at(&u).unwrap().abs() < 0.5, "the app keeps it");
        pull(&mut u, 700.0, -30.0, 3); u.wheel_end(); run(&mut u, 0.6); let s = u.under(190.0, 700.0); assert!(s > 20.0); pull(&mut u, 700.0, 4.0, 5); assert!(at(&u).unwrap().abs() < 0.5 && u.under(190.0, 700.0) < s); u.wheel_end();
        pull(&mut u, 540.0, 9.0, 12); u.wheel_end(); assert!(closed(&mut u)); u.set(pile().fill()); assert!(at(&u).is_some(), "it goes down, and is not gone at once"); run(&mut u, 1.5); assert!(at(&u).is_none()); crate::kit::for_phones(false);
    }
    /// Who comes back to a list finds it where it was; and a page goes back with the finger, or stays if it was let go too soon.
    #[test] fn a_page_goes_back_with_the_finger() {
        let list = || pile().fill().key("one").add(scroll(column().fill_w().kids((0..40).map(|i| row().h(40.0).fill_w().tap(100 + i as u32)).collect::<Vec<_>>())).fill()); let page = || { let mut v = pile().fill().key("two").enter(Trans::Next).add(row().h(50.0).fill_w().tap(3)); v.m.keys.push(("turn:".into(), 9)); v };
        let mut u = Ui::new(384.0, 800.0, Theme { phone: Some(gfx::hex(0)), ..Theme::default() }); let run = |u: &mut Ui, s: f32| for _ in 0..(s * 120.0) as u32 { u.tick(1.0 / 120.0); }; let told = |u: &mut Ui| std::mem::take(&mut u.out).into_iter().filter_map(|o| if let Out::Event(e) = o { Some((e.act, e.val == Val::Bool(true))) } else { None }).collect::<Vec<_>>();
        u.set(pile().fill().add(list().enter(Trans::Prev))); run(&mut u, 0.5); for _ in 0..10 { u.wheel(190.0, 400.0, 0.0, 30.0, false); } u.wheel_end(); run(&mut u, 2.0); let at = u.under(190.0, 400.0); assert!(at > 200.0); assert!(!u.turn(20.0), "nothing lies over another page");
        u.set(pile().fill().add(page())); run(&mut u, 1.0); u.set(pile().fill().add(list().enter(Trans::Prev))); run(&mut u, 1.0); assert_eq!(u.under(190.0, 400.0), at); u.set(pile().fill().add(page())); run(&mut u, 1.0); told(&mut u);
        // a little, slowly: it goes back to its place
        let both = || { let mut b = list().enter(Trans::Prev); b.m.keys.push(("below:".into(), 0)); pile().fill().add(b).add(page()) }; let x = |u: &Ui| u.root.as_ref().unwrap().kids.iter().map(|k| (k.gone, (k.tr.val() * 100.0).round() as i32)).collect::<Vec<_>>();
        assert!(u.turn(10.0)); assert_eq!(told(&mut u), [(9, true)]); u.set(both()); for i in 1..=30 { u.turn(10.0 + i as f32 * 2.2); u.tick(1.0 / 60.0); } assert_eq!(x(&u), [(false, 20), (false, 80)]); assert!(!u.turned()); run(&mut u, 1.0); assert_eq!(x(&u), [(false, 0), (false, 100)]); assert_eq!(told(&mut u), [(9, false)]); u.set(pile().fill().add(page())); run(&mut u, 1.0); assert_eq!(x(&u), [(false, 100)]);
        // far: it goes, and the one below is there at once, where it was left
        u.turn(5.0); u.set(both()); for i in 1..=20 { u.turn(i as f32 * 12.0); u.tick(1.0 / 60.0); } assert!(u.turned()); run(&mut u, 0.05); u.set(pile().fill().add(list().enter(Trans::Prev))); let l = x(&u); assert!(l.len() == 2 && !l[0].0 && l[0].1 > 60 && l[1].0 && l[1].1 < 40, "{l:?}"); run(&mut u, 1.0); assert_eq!(x(&u), [(false, 100)]); assert_eq!(u.under(190.0, 400.0), at); told(&mut u);
        // the app does not let it go: it comes back
        u.set(pile().fill().add(page())); run(&mut u, 1.0); u.turn(5.0); u.set(both()); for i in 1..=20 { u.turn(i as f32 * 12.0); u.tick(1.0 / 60.0); } assert!(u.turned()); run(&mut u, 2.0); assert_eq!(x(&u), [(false, 0), (false, 100)]);
    }
    /// A picture that is opened flies from its place among the others, and back there; what comes from below goes down with the finger.
    #[test] fn a_picture_flies() {
        let one = |n: &str| cover("a.png").flies(n); let few = || row().gap(0.0).size(300.0, 100.0).add(one("x").size(100.0, 100.0)).add(one("y").size(100.0, 100.0)); let run = |u: &mut Ui, s: f32| for _ in 0..(s * 120.0) as u32 { u.tick(1.0 / 120.0); };
        let mut u = Ui::new(400.0, 800.0, Theme::default()); u.seen = true; u.set(pile().fill().add(few().at(0.0, 0.0))); run(&mut u, 0.5); assert!(u.fly.is_none()); u.set(pile().fill().add(few().at(0.0, 0.0)).add(pile().fill().enter(Trans::Fade).add(one("y").fill()))); let f = u.fly.as_ref().unwrap(); assert_eq!((f.from.x, f.from.y, f.from.w, f.from.h), (100.0, 0.0, 100.0, 100.0)); assert_ne!(f.old, f.to); run(&mut u, 1.0); assert!(u.fly.is_none());
        u.set(pile().fill().add(few().at(0.0, 0.0))); let f = u.fly.as_ref().unwrap(); assert_eq!((f.from.w, f.from.h), (400.0, 800.0)); run(&mut u, 1.0); assert!(u.fly.is_none());
        // what is no picture flies as well, and is as round as where it comes from
        let of = |s: f32, r: f32| pile().size(s, s).round(r).clip().flies("z").add(row().fill().enter(Trans::Fade)); let mut u = Ui::new(400.0, 800.0, Theme::default()); u.seen = true; u.set(pile().fill().add(of(40.0, 8.0).at(0.0, 1.0))); run(&mut u, 0.3); u.set(pile().fill().add(of(40.0, 8.0).at(0.0, 1.0)).add(of(200.0, 20.0).at(0.5, 0.5))); let f = u.fly.as_ref().unwrap(); assert_eq!((f.from.w, f.from.y, f.rad), (40.0, 760.0, 8.0)); let to = f.to; assert_eq!(find(u.root.as_ref().unwrap(), to).unwrap().kids[0].tr.val(), 1.0); u.draw(&mut Rec::new(400, 800, 1.0), None);
        // with a finger on it, it is where the finger is; then it swings back
        let at = |x: f32, held: bool| { let mut v = pile().size(50.0, 50.0).shift(x, 0.0); v.m.held = held; pile().fill().add(v) }; let x = |u: &Ui| u.root.as_ref().unwrap().kids[0].shift.x[0]; let mut u = Ui::new(400.0, 800.0, Theme::default()); u.set(at(0.0, false)); u.set(at(80.0, true)); assert_eq!(x(&u), 80.0); u.set(at(0.0, false)); u.tick(0.016); assert!(x(&u) > 40.0); run(&mut u, 1.0); assert!(x(&u).abs() < 0.5);
        // a page from below
        let mut u = Ui::new(384.0, 800.0, Theme { phone: Some(gfx::hex(0)), ..Theme::default() }); let v = |on: bool| pile().fill().add(row().h(50.0).fill_w()).add_if(on, || pile().fill().key("p").falls(5).add(row().h(50.0).fill_w().tap(3))); u.set(v(false)); u.set(v(true)); run(&mut u, 1.0); let y = |u: &Ui| u.root.as_ref().unwrap().kids[1].shift.x[1];
        for _ in 0..10 { u.wheel(190.0, 400.0, 0.0, -5.0, false); u.tick(1.0 / 60.0); } assert_eq!(y(&u), 50.0); for _ in 0..10 { u.tick(1.0 / 60.0); } u.wheel_end(); assert!(u.out.is_empty()); run(&mut u, 1.0); assert!(y(&u).abs() < 0.5); for _ in 0..10 { u.wheel(190.0, 400.0, 0.0, -30.0, false); u.tick(1.0 / 60.0); } u.wheel_end(); assert!(matches!(&u.out[0], Out::Event(e) if e.act == 5));
    }
    /// Pictures beside each other: a push goes to the next one and no further, a small one comes back, and who made them hears which one it is.
    #[test] fn pages_go_one_by_one() {
        let run = |u: &mut Ui, s: f32| for _ in 0..(s * 120.0) as i32 { u.tick(1.0 / 120.0); }; let mut u = Ui::new(300.0, 400.0, Theme::default()); let mut s = scroll_x(row().gap(0.0).kids((0..4).map(|i| pile().size(300.0, 200.0).key(i as u32)).collect::<Vec<_>>())).w(300.0).h(200.0).pages(300.0); if let Kind::Scroll { tells, .. } = &mut s.kind { *tells = 9; } u.set(pile().fill().add(s.at(0.0, 0.0))); run(&mut u, 0.3); u.out.clear();
        let push = |u: &mut Ui, d: f32, n: i32| { for _ in 0..n { u.wheel(150.0, 100.0, d, 0.0, false); run(u, 0.01); } u.wheel_end(); run(u, 1.5); }; let heard = |u: &mut Ui| std::mem::take(&mut u.out).into_iter().filter_map(|o| if let Out::Event(Event { act: 9, val: Val::Num(n) }) = o { Some(n as i32) } else { None }).collect::<Vec<_>>();
        push(&mut u, 14.0, 8); assert!((u.scrolled() - 300.0).abs() < 1.0, "{}", u.scrolled()); assert_eq!(heard(&mut u), [1]); push(&mut u, 1.0, 20); assert!((u.scrolled() - 300.0).abs() < 1.0, "{}", u.scrolled()); assert_eq!(heard(&mut u), [0i32; 0]); push(&mut u, -14.0, 8); assert!(u.scrolled().abs() < 1.0); assert_eq!(heard(&mut u), [0]);
    }
    /// A drum stands still on a row, tells of those that pass, and goes where the app says, but not back while it is turned.
    #[test] fn a_drum_stops_on_a_row() {
        let v = |at: usize| pile().fill().add(drum((0..60).map(|i| text(i.to_string(), 20.0)).collect(), 38.0, at, 9).w(80.0).at(0.0, 0.0)); let run = |u: &mut Ui, s: f32| for _ in 0..(s * 120.0) as u32 { u.tick(1.0 / 120.0); }; let told = |u: &mut Ui| std::mem::take(&mut u.out).into_iter().filter_map(|o| match o { Out::Event(Event { act: 9, val: Val::Num(n) }) => Some(n as i32), _ => None }).collect::<Vec<_>>();
        let mut u = Ui::new(384.0, 800.0, Theme::default()); u.set(v(5)); run(&mut u, 0.1); assert_eq!(u.under(40.0, 90.0), 190.0); assert!(told(&mut u).is_empty());
        for _ in 0..12 { u.wheel(40.0, 90.0, 0.0, 9.0, false); u.tick(1.0 / 60.0); } u.wheel_end(); u.set(v(6)); run(&mut u, 2.5); let at = u.under(40.0, 90.0) / 38.0; assert!((at - at.round()).abs() < 0.01 && at > 8.0, "{at}"); let l = told(&mut u); assert_eq!(*l.last().unwrap(), at.round() as i32); assert!(l.windows(2).all(|p| p[1] > p[0]), "{l:?}");
        u.set(v(at.round() as usize)); run(&mut u, 0.1); u.set(v(20)); run(&mut u, 0.1); u.set(v(at.round() as usize)); run(&mut u, 0.4); assert_eq!((u.under(40.0, 90.0) / 38.0).round(), at.round()); u.set(v(30)); run(&mut u, 1.0); assert!((u.under(40.0, 90.0) - 30.0 * 38.0).abs() < 0.5, "{} {at}", u.under(40.0, 90.0)); u.draw(&mut Rec::new(384, 800, 1.0), None);
        // pulled down at the first row, it is the drum that is pulled, and not the page it lies on
        u.set(v(0)); run(&mut u, 1.0); u.wheel(40.0, 90.0, 0.0, -30.0, false); u.wheel_end(); run(&mut u, 1.0); assert!(u.under(40.0, 90.0).abs() < 0.5);
    }
    /// Without a mouse: Tab and the arrows bring into sight what they go to.
    #[test] fn the_page_follows_the_keys() {
        let key = |u: &mut Ui, n: &str| { let r = u.key(&Key { name: n.into(), ..Default::default() }); for _ in 0..90 { u.tick(0.016); } r }; let seen = |u: &Ui| { let r = u.root.as_ref().unwrap().where_is(u.focus).unwrap(); r.y >= -0.5 && r.bottom() <= 300.5 };
        let line = |i: u32| row().h(40.0).fill_w().press(0.98).tap(i).key(("l", i)); let mut u = Ui::new(400.0, 300.0, Theme::default()); u.set(scroll(column().align(Side::Fill).fill_w().kids((1..40).map(line)))); u.tick(0.016);
        for i in 1..40 { assert!(key(&mut u, "tab")); assert!(seen(&u), "tab {i}"); } assert!(key(&mut u, "tab")); assert!(seen(&u)); assert!(u.under(200.0, 100.0) < 1.0);
        for i in 0..38 { assert!(key(&mut u, "down"), "{i}"); assert!(seen(&u), "down {i}"); } assert!(!key(&mut u, "down")); u.out.clear(); key(&mut u, "enter"); assert!(u.out.iter().any(|o| matches!(o, Out::Event(e) if e.act == 39)));
        assert!(key(&mut u, "home")); assert!(u.under(200.0, 100.0) < 1.0); assert!(key(&mut u, "pagedown")); assert!(u.under(200.0, 100.0) > 200.0);
        // a page of the setup: the list is one stop for Tab, and the arrows go through all of it before they leave it
        let mut u = Ui::new(400.0, 300.0, Theme::default()); u.set(column().align(Side::Fill).fill().add(scroll(column().align(Side::Fill).fill_w().kids((1..21).map(|i| if i == 5 { line(i).one() } else { line(i) }))).fill().one()).add(row().h(50.0).fill_w().add(row().size(90.0, 40.0).press(0.98).tap(98)).add(gap()).add(row().size(90.0, 40.0).press(0.98).tap(99)))); u.tick(0.016);
        let at = |u: &mut Ui| { u.out.clear(); u.key(&Key { name: "enter".into(), ..Default::default() }); u.out.iter().find_map(|o| if let Out::Event(e) = o { Some(e.act) } else { None }).unwrap_or(0) };
        key(&mut u, "tab"); assert_eq!(at(&mut u), 5); key(&mut u, "tab"); assert_eq!(at(&mut u), 98); key(&mut u, "tab"); assert_eq!(at(&mut u), 99); key(&mut u, "tab"); assert_eq!(at(&mut u), 5); key(&mut u, "down"); assert_eq!(at(&mut u), 6);
        for _ in 0..14 { key(&mut u, "down"); } assert_eq!(at(&mut u), 20); key(&mut u, "down"); assert_eq!(at(&mut u), 98); key(&mut u, "right"); assert_eq!(at(&mut u), 99); key(&mut u, "up"); assert_eq!(at(&mut u), 20);
        // something to read, with nothing in it to press
        let mut u = Ui::new(400.0, 300.0, Theme::default()); u.set(scroll(column().h(2000.0).fill_w())); u.tick(0.016); key(&mut u, "down"); assert!(u.under(200.0, 100.0) > 30.0); key(&mut u, "end"); assert!(u.under(200.0, 100.0) > 1690.0); assert!(!key(&mut u, "left"));
    }
    /// The bar at the side of Settings: a picture, and below it a list in the list.
    #[test] fn what_lies_under_the_buttons_is_seen_in_a_list_inside_a_list_too() {
        let v = kit::sidebar(vec![row().h(56.0).tap(1), scroll(column().kids((0..30).map(|i| kit::side_item(symbol("gear", 14.0), &format!("Line {i}"), false, 2 + i)).collect::<Vec<_>>())).fill()]);
        let mut u = Ui::new(226.0, 400.0, Theme::default()); u.set(v); u.tick(0.016); assert_eq!(u.under(46.0, 26.0), 0.0);
        for d in [30.0, 40.0, 60.0, 200.0] { assert!(u.wheel(100.0, 200.0, 0.0, d, false)); u.wheel_end(); for _ in 0..120 { u.tick(0.016); } assert!(u.under(46.0, 26.0) > 3.0, "after {d}"); }
        u.wheel(100.0, 200.0, 0.0, -900.0, false); u.wheel_end(); for _ in 0..200 { u.tick(0.016); } assert!(u.under(46.0, 26.0) < 3.0);
    }
}
