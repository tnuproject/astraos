//! The pieces all apps are made of. That is why they look like one family.
use crate::view::*;
use gfx::{black, hex, white, Color};

thread_local! { static PHONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// What this thread draws is for a finger on a small screen: larger things, larger words, lists as wide as the screen.
pub fn phone() -> bool { PHONE.with(|p| p.get()) }
pub fn for_phones(on: bool) { PHONE.with(|p| p.set(on)) }
/// So much on a computer, so much on a phone.
pub fn by(a: f32, b: f32) -> f32 { if phone() { b } else { a } }
/// Words and symbols as large as an app asks for them: what is small on a computer is too small on a phone.
pub fn grown(z: f32) -> f32 { if phone() && z < 24.0 { (z * 1.2 * 2.0).round() / 2.0 } else { z } }
/// Things with a size of their own.
pub fn fit(v: View) -> View { if !phone() { return v; } match v.kind { Kind::Toggle { .. } => v.size(53.0, 30.0), Kind::Check { .. } => v.size(25.0, 25.0), Kind::Segment { .. } => v.h(36.0), Kind::Slider { fat: false, up: false, .. } => v.h(34.0), _ => v } }

pub fn title(s: impl Into<String>) -> View { text(s, by(24.0, 28.0)).weight(600).lead(1.25) }
pub fn heading(s: impl Into<String>) -> View { text(s, by(17.0, 20.0)).weight(600).lead(1.3) }
pub fn label(s: impl Into<String>) -> View { text(s, by(13.0, 16.0)).weight(500) }
pub fn body(s: impl Into<String>) -> View { text(s, by(13.0, 16.0)) }
pub fn small(s: impl Into<String>) -> View { text(s, by(12.0, 14.0)).col(Tone::Text2) }
pub fn section(s: impl Into<String>) -> View { text(s, by(11.5, 14.0)).weight(500).col(Tone::Text2).pad4(12.0, by(8.0, 14.0), 0.0, by(3.0, 5.0)) }

/// How high everything is that stands side by side in the bar of a window: buttons, search, choices. The middle of that bar is the middle of the three round buttons.
pub const HIGH: f32 = 32.0;
/// How round things are: lines one chooses from and fields, what holds others, what lies on top of a window. Buttons are rounder than all of them.
pub const SMALL: f32 = 7.0; pub const CARD: f32 = 10.0; pub const SHEET: f32 = 14.0;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look { Main, Soft, Plain, Red, Glass, Tint }
/// A button. The most important one of a window is `Main`.
pub fn button(s: &str, l: Look, act: Act) -> View { button_with("", s, l, act) }
pub fn button_with(sym: &str, s: &str, l: Look, act: Act) -> View {
    let ink: Col = match l { Look::Main => Tone::OnAccent.into(), Look::Red => white(1.0).into(), Look::Plain | Look::Tint => Tone::Bright.into(), _ => Tone::Text.into() };
    let mut v = row().gap(7.0).pad2(if s.is_empty() { 9.0 } else { by(16.0, 20.0) }, 4.0).min_h(by(HIGH, 44.0)).round(by(11.0, 22.0)).spread(Spread::Center).press(0.92).light().tap(act);
    if !sym.is_empty() { v = v.add(symbol(sym, by(17.0, 20.0)).col(ink)); } if !s.is_empty() { v = v.add(text(s, by(13.5, 16.0)).weight(600).col(ink).lines(1)); }
    let rim = || Fill::Down(white(0.30).into(), white(0.05).into());
    if phone() { match l { Look::Main => return v.bg(Tone::Bright), Look::Red => return v.bg(Tone::Red), _ => {} } } match l { Look::Main => v.bg(Tone::Bright).border(1.0, rim()), Look::Red => v.bg(Tone::Red).border(1.0, rim()), Look::Soft if phone() => v.bg(Tone::Press).border(1.0, lit()), Look::Soft => v.bg(Tone::Press), Look::Tint => v.bg(Col::T(Tone::Bright, 0.16)), Look::Glass => v.glass(Glass::Thin), Look::Plain => v.hover(Tone::Hover) }
}
/// Only a symbol; what it lies on is seen when the pointer is there.
pub fn icon_button(sym: &str, act: Act) -> View { if phone() { return pile().add(symbol(sym, 21.0)).size(42.0, 42.0).round(21.0).bg(Tone::Field).border(1.0, lit()).press(0.86).light().tap(act); } pile().add(symbol(sym, by(17.0, 21.0))).size(by(HIGH, 40.0), by(HIGH, 40.0)).round(by(10.0, 13.0)).hover(Tone::Hover).press(0.86).tap(act) }
/// Several of those that belong together, in one piece.
pub fn tools(v: Vec<View>) -> View { if phone() { return row().gap(0.0).pad2(4.0, 0.0).h(42.0).round(21.0).bg(Tone::Field).border(1.0, lit()).kids(v.into_iter().map(|mut k| { k.m.pad[1] = 0.0; k.m.pad[3] = 0.0; k.m.min[1] = 0.0; k.m.line = None; if !k.m.sel { k.m.bg = None; } k.h(40.0).round(20.0) })); } row().gap(1.0).pad(1.0).h(by(HIGH, 40.0)).round(by(11.0, 14.0)).bg(Tone::Field).border(1.0, Tone::Line).kids(v.into_iter().map(|mut k| { k.m.pad[1] = 0.0; k.m.pad[3] = 0.0; k.m.min[1] = 0.0; k.h(by(HIGH, 40.0) - 2.0).round(by(10.0, 13.0)) })) }
/// Light on the edge of glass, on a phone.
pub fn lit() -> Fill { Fill::One(white(0.07).into()) }
/// The fine line around something.
fn edge() -> Fill { Fill::One(Col::T(Tone::Line, 0.62)) }
pub fn card(v: View) -> View { if phone() { return v.bg(Tone::Card).round(26.0); } v.bg(Tone::Card).round(by(CARD, 24.0)).border(1.0, edge()) }
/// What stands before a line of a list on a phone: a sign on its colour.
pub fn sign(sym: &str, c: Col) -> View { pile().size(30.0, 30.0).round(7.5).bg(c).add(symbol(if sym.contains('.') { sym.to_string() } else { format!("{sym}.fill") }, 19.0).col(white(1.0))) }
/// A small coloured tile with a white symbol.
pub fn tile(sym: &str, c: Color, size: f32) -> View { pile().add(symbol(sym, size * 0.58).col(white(1.0))).size(size, size).round(size * 0.24).bg(if phone() { Fill::One(c.into()) } else { Fill::Down(c.lighter(0.07).into(), c.darker(0.05).into()) }) }
/// The icon of an app.
pub fn app_icon(name: &str, size: f32) -> View { image(name).size(size, size) }
/// A line in the bar at the side of a window.
pub fn side_item(sym: View, s: &str, on: bool, act: Act) -> View {
    // (on a phone it leads to a page: nothing stays chosen, and an arrow says so)
    if phone() { let mut sym = sym; if let Kind::Symbol { name, size, col } = &mut sym.kind { if name.starts_with("plus") { *size = 23.0; *col = Tone::Accent.into(); } else { let c = match col { Fill::One(c) => *c, _ => Tone::Accent.into() }; sym = sign(name, if name.starts_with("trash") { Tone::Gray.into() } else { c }); } } return row().gap(13.0).pad4(14.0, 6.0, 14.0, 6.0).min_h(SIDE).fill_w().add(pile().w(31.0).add(sym)).add(text(s, 17.0).lines(1).col(Tone::Text).fill_w()).hover(Tone::Hover).press(1.0).tap(act).key(("side", s)); }
    let mut v = row().gap(9.0).pad4(8.0, 4.0, 9.0, 4.0).min_h(29.0).round(SMALL).fill_w().add(sym).add(text(s, 13.0).weight(if on { 500 } else { 400 }).fits().col(Tone::Text)).press(0.99).tap(act).key(("side", s));
    v = if on { v.bg(Tone::Press) } else { v.hover(Tone::Hover) }; v.m.sel = on; v
}
/// The bar at the side: glass through which one sees what is behind.
pub fn sidebar(v: Vec<View>) -> View { if phone() { return first(v); } scroll(column().gap(1.0).align(Side::Fill).pad4(10.0, 52.0, 10.0, 12.0).kids(v)).w(216.0).fill_h().glass(Glass::Side) }
const SIDE: f32 = 54.0;
/// The same bar as the first page of a phone: what belongs together lies in one card.
fn first(v: Vec<View>) -> View {
    let mut c = column().gap(12.0).align(Side::Fill).pad4(16.0, 8.0, 16.0, 28.0); let mut l: Vec<View> = vec![]; let shut = |l: &mut Vec<View>, c: View| if l.is_empty() { c } else { let k = l[0].m.key; c.add(group(std::mem::take(l)).key(("side", k))) };
    for x in v { if x.m.min[1] == SIDE && x.m.tap != 0 { let mut x = x; let stays = std::mem::take(&mut x.m.sel); l.push(x.add_if(!stays, || symbol("caret-right.bold", 13.0).col(Tone::Text3))); } else { c = shut(&mut l, c); if !(matches!(&x.kind, Kind::Text(t) if t.s.is_empty()) || matches!(x.kind, Kind::Gap)) { c = c.add(x); } } } c = shut(&mut l, c); scroll(c).fill()
}
/// Window with a bar at the side and its content.
pub fn split(side: Vec<View>, main: View) -> View { row().gap(0.0).align(Side::Fill).fill().add(sidebar(side)).add(View::new(Kind::Rule).w(1.0).bg(Tone::Window)).add(main.fill().bg(Tone::Window)) }
/// The top of a window's content: its name, and things to do.
pub fn header(s: &str, right: Vec<View>) -> View { row().gap(8.0).h(52.0).fill_w().pad2(by(20.0, 16.0), 0.0).add(text(s, by(15.0, 18.0)).weight(600).lines(1)).add(gap()).kids(right) }
/// One line of settings: what it is, and how it is changed.
pub fn setting(sym: Option<View>, s: &str, sub: &str, right: View) -> View {
    let mut t = column().gap(1.0).add(text(s, by(13.0, 16.0))); if !sub.is_empty() { t = t.add(text(sub, by(11.5, 13.5)).col(Tone::Text2)); }
    row().gap(11.0).pad2(by(12.0, 15.0), if sub.is_empty() { 6.0 } else { 8.0 }).min_h(by(41.0, 54.0)).fill_w().kids(sym).add(t.fill_w()).add(right)
}
/// Lines in one card, with fine lines between them.
pub fn group(v: Vec<View>) -> View { let mut c = column().gap(0.0).align(Side::Fill); let n = v.len(); for (i, x) in v.into_iter().enumerate() { let k = x.m.key; c = c.add(x); if i + 1 < n { c = c.add(row().pad4(by(12.0, 16.0), 0.0, by(12.0, 0.0), 0.0).h(1.0).fill_w().add(rule().fill_w()).key(("line", k, i))); } } card(c).fill_w() }
pub fn search_field(v: &str, hint: &str, act: Act) -> View { let mut f = field(v, hint, act).fill_w(); if let Kind::Field { bare, size, .. } = &mut f.kind { *bare = true; *size = by(13.0, 16.5); } let r = row().gap(by(6.0, 9.0)).pad2(by(8.0, 14.0), 0.0).h(by(HIGH, 44.0)).round(by(SMALL, 22.0)).bg(Tone::Field); let r = if phone() { r.border(1.0, lit()) } else { r }; r.add(symbol("magnifying-glass", by(14.0, 18.0)).col(Tone::Text2)).add(f) }
/// Shows a choice and opens the others.
pub fn picker(now: &str, items: Vec<Item>) -> View { row().gap(6.0).pad4(by(12.0, 15.0), 0.0, by(9.0, 12.0), 0.0).h(by(28.0, 38.0)).round(by(9.0, 19.0)).bg(Tone::Press).press(0.96).light().menu(items).add(text(now, by(13.0, 15.5)).weight(500).lines(1)).add(symbol("caret-up-down", 13.0).col(Tone::Text2)) }
pub fn item(s: &str, act: Act) -> Item { Item { title: s.into(), act, ..Default::default() } }
impl Item {
    pub fn sym(mut self, s: &str) -> Item { self.symbol = s.into(); self } pub fn keys(mut self, s: &str) -> Item { self.keys = s.into(); self } pub fn on(mut self, o: bool) -> Item { self.on = o; self } pub fn off(mut self, o: bool) -> Item { self.off = o; self } pub fn red(mut self) -> Item { self.red = true; self } pub fn sub(mut self, k: Vec<Item>) -> Item { self.kids = k; self }
}
pub fn line() -> Item { Item { line: true, ..Default::default() } }
/// Nothing is here yet: a word about it instead of emptiness.
/// The parts of an app on a phone, always under the thumb: a bubble of glass that lies over what is seen. Each: its symbol, its name, whether
/// it is the one in front, what a touch does. Who shows the page lays it down there (`lyra::phone`) and lets the rest go on under it.
pub const TABS: f32 = 60.0;
pub fn tab_bar(l: &[(String, String, bool, Act)], room: f32) -> View {
    let w = if l.len() < 3 { 132.0 * l.len() as f32 } else { 480.0 }; let mut r = row().fill_w().h(TABS).pad(5.0).round(TABS / 2.0).glass(Glass::Panel).border(1.0, Tone::Line).shadow(24.0, 10.0, black(0.25)).key("tabs");
    for (sym, name, on, act) in l {
        let mut one = column().gap(2.0).align(Side::Center).spread(Spread::Center).fill().round(TABS / 2.0 - 5.0); one.m.sel = *on; r = r.add(one.press(0.88).tap(*act).key(("tab", name)).tip(name.clone())
            .add(symbol(if *on && !sym.contains('.') { format!("{sym}.fill") } else { sym.clone() }, 22.0).col(if *on { Tone::Accent } else { Tone::Text }))
            .add(text(name, 10.0).weight(if *on { 700 } else { 600 }).col(if *on { Tone::Text } else { Tone::Text2 }).lines(1).fits()));
    }
    r.m.max[0] = w; let mut v = pile().fill_w().h(TABS).pad2(14.0, 0.0).add(r); v.m.keys.push(("tabs:".into(), room.max(0.0) as Act)); v
}
pub fn nothing(sym: &str, s: &str, sub: &str) -> View { column().gap(8.0).align(Side::Center).spread(Spread::Center).fill().pad(30.0).add(symbol(sym, by(40.0, 52.0)).col(Tone::Text3)).add(text(s, by(15.0, 19.0)).weight(600).center()).add(text(sub, by(13.0, 15.5)).col(Tone::Text2).center().max_w(320.0)) }
pub fn badge(s: &str) -> View { pile().pad2(6.0, 1.0).min_w(18.0).round(9.0).bg(Tone::Accent).add(text(s, 11.0).weight(600).col(Tone::OnAccent)) }
pub fn avatar(src: &str, size: f32) -> View { if src.is_empty() { pile().size(size, size).round(size / 2.0).bg(if phone() { Fill::One(hex(0x8e8e93).into()) } else { Fill::Down(hex(0xa3a3ab).into(), hex(0x7b7b84).into()) }).add(symbol("user.fill", size * 0.55).col(white(1.0))) } else { cover(src).size(size, size).round(size / 2.0) } }
/// "Continue with astraID": the same everywhere, dark on light and light on dark, so that one knows it again.
pub fn astra_button(words: &str, dark: bool) -> View {
    let (ground, ink) = if dark { (white(1.0), hex(0x0b0a12)) } else { (hex(0x0b0a12), white(1.0)) };
    row().gap(10.0).h(50.0).pad2(18.0, 0.0).round(25.0).bg(ground).spread(Spread::Center).press(0.97).light()
        .add(pile().size(26.0, 26.0).round(8.5).bg(hex(0xff0084)).add(symbol("astra", 20.0).col(white(1.0)))).add(text(words, 16.5).weight(600).lines(1).col(ink))
}
/// A question or a task on top of the window; what is below steps back.
pub fn sheet(v: View, close: Act) -> View { sheet_below(v, close, 8.0) }
/// The same, and on a phone it ends so far below the upper edge.
pub fn sheet_below(v: View, close: Act, top: f32) -> View {
    // (on a phone it comes from below, where the thumb is, and is as wide as the screen)
    if phone() { let mut v = pile().fill_w().add(v.fill_w()).add(pile().pad4(0.0, 7.0, 0.0, 0.0).at(0.5, 0.0).add(pile().size(36.0, 5.0).round(2.5).bg(Tone::Line))); v.m.max[0] = 460.0; return pile().fill().key("sheet").add(pile().fill().bg(black(0.5)).tap(close).trans(Trans::Fade).key("veil")).add(pile().fill().pad4(8.0, top, 8.0, 8.0).add(v.round(38.0).glass(Glass::Panel).at(0.5, 1.0).trans(Trans::Sheet).key("body")).key("hold")).trans(Trans::Fade); }
    pile().fill().key("sheet").add(pile().fill().bg(black(0.34)).tap(close).trans(Trans::Fade).key("veil")).add(v.bg(Tone::Window).round(SHEET).border(1.0, Tone::Line).shadow(36.0, 14.0, black(0.42)).trans(Trans::Sheet).key("body")).trans(Trans::Fade) 
}
/// What the panels of glass over the desktop are made of (control centre,
/// notifications, PetalDrop, search): larger and rounder than in windows.
pub mod pane {
    use super::*;
    pub use super::{button, button_with, icon_button}; pub use crate::toggle;
    pub fn body(s: impl Into<String>) -> View { text(s, 14.0) }
    pub fn section(s: impl Into<String>) -> View { text(s, 11.5).weight(600).col(Tone::Text3).pad4(9.0, 10.0, 0.0, 2.0) }
    pub fn card(v: View) -> View { v.bg(Tone::Card).round(16.0).border(1.0, Tone::Line) }
    pub fn nothing(sym: &str, s: &str, sub: &str) -> View { column().gap(8.0).align(Side::Center).spread(Spread::Center).fill().pad(30.0).add(symbol(sym, 52.0).col(Tone::Text3)).add(text(s, 17.0).weight(600).center()).add(text(sub, 13.5).col(Tone::Text2).center().max_w(320.0)) }
    pub fn avatar(src: &str, size: f32) -> View { if src.is_empty() { pile().size(size, size).round(size / 2.0).bg(Fill::Down(hex(0xff5fae).into(), hex(0x8b3dff).into())).add(symbol("user.fill", size * 0.55).col(white(1.0))) } else { cover(src).size(size, size).round(size / 2.0) } }
    pub fn tile(sym: &str, c: Color, size: f32) -> View { pile().add(symbol(sym, size * 0.62).col(white(1.0))).size(size, size).round(size * 0.31).bg(Fill::Down(c.lighter(0.16).into(), c.darker(0.06).into())) }
}
