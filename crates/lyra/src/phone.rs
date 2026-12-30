//! An app for phones (`"device": "phone"`): its windows are pages on one screen, the last one in front, and who swipes back closes
//! it. The desktop around it sees a single window. On a computer that window looks like a phone, to try the app out; on a phone it
//! is the whole screen, and this only keeps the app out of the corners and the clock (`edges`).
use std::cell::RefCell;
use std::collections::VecDeque;
use ui::{Side, Tone, Trans, View};
use wire::{Menu, Spec, ToApp, ToBoard};

/// The window that the desktop knows, and what is touched in it that is not of the app.
const ONE: u32 = 1; const OWN: u32 = 1 << 29; const MENU: u32 = 1 << 30; const BACK: u32 = OWN + 1; const LIGHT: u32 = OWN + 2; const TURN: u32 = OWN + 3; const LEAVE: u32 = OWN + 4;
/// The screen of the phone on a computer, and its edge.
pub const SCREEN: (f32, f32) = (384.0, 832.0); const EDGE: f32 = 11.0; /// around the phone: left, above, right (what one does with it), below
const AWAY: [f32; 4] = [22.0, 40.0, 66.0, 22.0];

static EDGES: std::sync::Mutex<[f32; 4]> = std::sync::Mutex::new([0.0; 4]);
/// What of the screen is not for the app: left, top, right, bottom. Said by who shows it, before the size.
pub fn edges(e: [f32; 4]) { *EDGES.lock().unwrap() = e; }

/// The screen in a window of that size.
pub fn glass(w: f32, h: f32) -> gfx::Rect { gfx::rect(AWAY[0] + EDGE, AWAY[1] + EDGE, w - AWAY[0] - AWAY[2] - 2.0 * EDGE, h - AWAY[1] - AWAY[3] - 2.0 * EDGE) }
/// How many pages lie on each other.
pub fn deep() -> usize { DEEP.load(std::sync::atomic::Ordering::Relaxed) }
static DEEP: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

struct Page { id: u32, title: String, view: Option<View>, gen: u32, shut: bool }
/// Stands between an app and the desktop.
pub struct Phone { pages: Vec<Page>, menus: Vec<Menu>, gen: u32, had: VecDeque<(u32, u32, u32)>, size: (f32, f32), /// so high a window can be on this computer
    most: f32, open: bool, /// on a computer: the phone is drawn around it
    dress: bool, lies: bool, look: Option<ToApp>, dark: bool, name: String, /// for the app, from here
    pub tell: Vec<ToApp>, /// it was moved deeper or back: for how the page comes
    deeper: bool }
thread_local! { static NOW: RefCell<Option<Phone>> = const { RefCell::new(None) }; }
/// Whether this app runs as one for phones.
pub fn on() -> bool { NOW.with(|n| n.borrow().is_some()) }
pub fn begin(dress: bool, name: &str) { NOW.with(|n| *n.borrow_mut() = Some(Phone::new(dress, name))) }
/// What the app says, for the desktop.
pub fn out(m: ToBoard) -> Vec<ToBoard> { NOW.with(|n| match n.borrow_mut().as_mut() { Some(p) => p.out(m), None => vec![m] }) }
/// What the desktop says, for the app; and what the desktop has to hear of it.
pub fn back(m: ToApp) -> (Vec<ToApp>, Vec<ToBoard>) { NOW.with(|n| match n.borrow_mut().as_mut() { Some(p) => p.back(m), None => (vec![m], vec![]) }) }
pub fn told() -> Vec<ToApp> { NOW.with(|n| n.borrow_mut().as_mut().map(|p| std::mem::take(&mut p.tell)).unwrap_or_default()) }

impl Phone {
    pub fn new(dress: bool, name: &str) -> Phone { Phone { pages: vec![], menus: vec![], gen: 0, had: VecDeque::new(), size: SCREEN, most: 9999.0, open: false, dress, lies: false, look: None, dark: true, name: name.into(), tell: vec![], deeper: true } }
    fn edges(&self) -> [f32; 4] { if self.dress { if self.lies { [47.0, 0.0, 47.0, 21.0] } else { [0.0, 54.0, 0.0, 28.0] } } else { *EDGES.lock().unwrap() } }
    fn screen(&self) -> (f32, f32) { if !self.dress { self.size } else if self.lies { (SCREEN.1, SCREEN.0) } else { (SCREEN.0, SCREEN.1.min(self.most - 2.0 * EDGE - AWAY[1] - AWAY[3])) } }
    fn window(&self) -> (f32, f32) { let (w, h) = self.screen(); (w + 2.0 * EDGE + AWAY[0] + AWAY[2], h + 2.0 * EDGE + AWAY[1] + AWAY[3]) }
    /// The bar over a page: only when there is a way back or something to choose.
    fn bar(&self) -> bool { self.pages.len() > 1 || self.menus.iter().any(|m| !m.items.is_empty()) }
    /// As large as this is a page for the app.
    fn room(&self) -> (f32, f32) { let (w, h) = self.screen(); let e = self.edges(); (w - e[0] - e[2], h - e[1] - e[3] - if self.bar() { 46.0 } else { 0.0 }) }
    fn sizes(&mut self) { let (w, h) = self.room(); self.tell.extend(self.pages.iter().map(|p| ToApp::Size { win: p.id, w, h })); }

    fn draw(&mut self) -> Vec<ToBoard> {
        if !self.dress { DEEP.store(self.pages.len(), std::sync::atomic::Ordering::Relaxed); }
        let Some(p) = self.pages.last().filter(|p| p.view.is_some()) else { return vec![] }; let (id, gen, title, view) = (p.id, p.gen, p.title.clone(), p.view.clone().unwrap()); self.gen += 1; self.had.push_back((self.gen, id, gen)); if self.had.len() > 48 { self.had.pop_front(); }
        // (the ground of the page goes on under the clock)
        let ground = view.m.bg.clone().unwrap_or(Tone::Window.into()); let e = self.edges(); let mut c = ui::column().align(Side::Fill).fill();
        if self.bar() {
            let many = self.pages.len() > 1; let mut r = ui::row().gap(4.0).fill_w().h(46.0).pad2(10.0, 0.0).key("bar").add_if(many, || ui::row().gap(5.0).hug().h(40.0).pad4(4.0, 0.0, 12.0, 0.0).press(0.94).tap(BACK).key("back").add(ui::symbol("caret-left.bold", 19.0).col(Tone::Accent)).add(ui::text(tongue::t("Back"), 16.5).lines(1).col(Tone::Accent))).add(ui::gap());
            let mut l: Vec<ui::Item> = vec![]; for m in &self.menus { let k: Vec<ui::Item> = m.items.iter().map(for_menu).collect(); if k.is_empty() { continue; } if self.menus.len() == 1 { l = k; } else { l.push(ui::Item { title: tongue::t(&m.title), kids: k, ..Default::default() }); } }
            if !l.is_empty() { r = r.add(ui::pile().size(34.0, 34.0).round(17.0).bg(Tone::Field).press(0.92).menu(l).key("more").add(ui::symbol("dots-three.bold", 19.0).col(Tone::Accent))); }
            c = c.add(ui::pile().fill_w().h(46.0).add(ui::row().fill().pad2(90.0, 0.0).add(ui::gap()).add_if(many, || ui::text(&title, 16.5).weight(600).lines(1).col(Tone::Text)).add(ui::gap())).add(r));
        }
        let t = if self.pages.len() > 1 || !self.deeper { if self.deeper { Trans::Right } else { Trans::Left } } else { Trans::Fade }; c = c.add(ui::pile().fill().key(("page", id)).enter(t).add(view));
        let v = ui::pile().fill().bg(ground).add(ui::pile().fill().pad4(e[0], e[1], e[2], e[3]).add(c)); vec![ToBoard::Show { win: ONE, view: if self.dress { self.dressed(v) } else { v }, gen: self.gen }]
    }
    /// The phone around the screen, and beside it what one does with a phone.
    fn dressed(&self, v: View) -> View {
        let (w, h) = self.screen(); let (ww, wh) = self.window(); let (px, py) = (AWAY[0], AWAY[1]); let ink = Tone::Text; let clock = ui::row().fill_w().h(54.0).pad4(36.0, 8.0, 28.0, 0.0).key("clock").add(ui::text("9:41", 16.5).weight(650).col(ink)).add(ui::gap()).add(ui::row().gap(6.0).hug().add(ui::symbol("cell-signal-full.fill", 17.0).col(ink)).add(ui::symbol("wifi-high.bold", 17.0).col(ink)).add(ui::symbol("battery-full.fill", 22.0).col(ink)));
        let hole = put(ui::pile().round(6.5).bg(gfx::hex(0x000000)), if self.lies { (15.0, h / 2.0 - 6.5) } else { (w / 2.0 - 6.5, 19.0) }, (13.0, 13.0), (w, h));
        let screen = put(ui::pile().round(46.0).clip().key("screen").dark(self.dark), (px + EDGE, py + EDGE), (w, h), (ww, wh)).add(v).add_if(!self.lies, || ui::column().fill().align(Side::Fill).add(clock).add(ui::gap())).add(hole.key("eye")).add(ui::column().fill().align(Side::Center).add(ui::gap()).add(ui::pile().size(136.0, 5.0).round(2.5).bg(Tone::Text).press(0.95).tap(LEAVE)).add(ui::space(9.0)));
        let knob = |n: &str, a: u32, k: &str, tip: &str| ui::pile().size(40.0, 40.0).round(20.0).bg(gfx::hex(0x1c1c1f)).border(1.0, gfx::white(0.14)).press(0.92).tap(a).tip(tongue::t(tip)).key(k.to_string()).add(ui::symbol(n, 19.0).col(gfx::white(0.9)));
        let tools = put(ui::column().gap(9.0).align(Side::Center).key("tools"), (ww - 53.0, py + EDGE + 14.0), (40.0, h - 28.0), (ww, wh)).add(knob("x.bold", LEAVE, "leave", "Close")).add(knob("arrow-left.bold", BACK, "return", "Back")).add(knob(if self.dark { "sun.bold" } else { "moon.bold" }, LIGHT, "light", if self.dark { "Light" } else { "Dark" })).add(knob("device-rotate.bold", TURN, "turn", "Rotate")).add(ui::gap());
        ui::pile().size(ww, wh).add(put(ui::pile().round(57.0).bg(gfx::hex(0x050506)).border(1.5, gfx::hex(0x5b5b62)).titlebar().key("body"), (px, py), (w + 2.0 * EDGE, h + 2.0 * EDGE), (ww, wh))).add(screen).add(tools)
    }

    pub fn out(&mut self, m: ToBoard) -> Vec<ToBoard> {
        let top = self.pages.last().map(|p| p.id); match m {
            ToBoard::Open { win, spec } => {
                self.deeper = true; self.pages.push(Page { id: win, title: spec.title.clone(), view: None, gen: 0, shut: false }); self.sizes(); if std::mem::replace(&mut self.open, true) { return vec![]; } let (w, h) = self.window();
                vec![ToBoard::Open { win: ONE, spec: Spec { title: self.name.clone(), w, h, min_w: w, min_h: 480.0, fixed: true, bare: true, remember: true, key: "phone".into() } }]
            }
            ToBoard::Show { win, view, gen } => { let Some(p) = self.pages.iter_mut().find(|p| p.id == win) else { return vec![] }; p.view = Some(view); p.gen = gen; if top == Some(win) { self.draw() } else { vec![] } }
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
        let top = self.pages.last().map(|p| p.id); let away = |p: &mut Vec<Page>| p.last_mut().map(|p| { p.shut = true; ToApp::Closing { win: p.id } }).into_iter().collect::<Vec<_>>();
        match m {
            ToApp::Event { ev, .. } if ev.act == BACK => if self.pages.len() > 1 { (away(&mut self.pages), vec![]) } else { (vec![], vec![]) },
            ToApp::Event { ev, .. } if ev.act == LEAVE => (vec![ToApp::Quit], vec![]),
            ToApp::Event { ev, .. } if ev.act == LIGHT => { self.dark = !self.dark; let l = self.look.clone().map(|l| if let ToApp::Look { accent, lang, h24, us, .. } = l { ToApp::Look { dark: self.dark, accent, lang, h24, us } } else { l }); let d = self.draw(); (l.into_iter().collect(), d) }
            ToApp::Event { ev, .. } if ev.act == TURN => { self.lies = !self.lies; let (w, h) = self.window(); let (sw, sh) = self.room(); let l = self.pages.iter().map(|p| ToApp::Size { win: p.id, w: sw, h: sh }).collect(); let mut o = vec![ToBoard::Resize { win: ONE, w, h }]; o.extend(self.draw()); (l, o) }
            ToApp::Event { ev, .. } if ev.act & MENU != 0 => (vec![ToApp::Command { act: ev.act & !MENU }], vec![]),
            ToApp::Event { ev, gen, mods, .. } => (self.had.iter().rev().find(|h| h.0 == gen).map(|h| ToApp::Event { win: h.1, ev, gen: h.2, mods }).into_iter().collect(), vec![]),
            // (who has a small screen gets a phone that is less tall)
            ToApp::Size { h, .. } if self.dress => { if self.lies || h >= self.window().1 - 1.0 || h < 400.0 { return (vec![], vec![]); } self.most = h; let (w, h) = self.room(); (self.pages.iter().map(|p| ToApp::Size { win: p.id, w, h }).collect(), self.draw()) }
            ToApp::Size { w, h, .. } => { if (w, h) == self.size && self.pages.iter().all(|p| p.view.is_some()) { return (vec![], vec![]); } self.size = (w, h); let (w, h) = self.room(); let l = self.pages.iter().map(|p| ToApp::Size { win: p.id, w, h }).collect(); let d = self.draw(); (l, d) }
            ToApp::Active { on, .. } => (top.map(|win| ToApp::Active { win, on }).into_iter().collect(), vec![]),
            // (back on a phone closes the page in front; closing the window of a computer ends the app)
            ToApp::Closing { .. } => if self.dress { (vec![ToApp::Quit], vec![]) } else { (away(&mut self.pages), vec![]) },
            ToApp::Look { dark, accent, lang, h24, us } => { self.dark = dark; let l = ToApp::Look { dark, accent, lang, h24, us }; self.look = Some(l.clone()); (vec![l], vec![]) }
            m => (vec![m], vec![]),
        }
    }
}
/// At this place of a pile that is so large, with its own size.
fn put(v: View, (x, y): (f32, f32), (w, h): (f32, f32), (pw, ph): (f32, f32)) -> View { let k = |x: f32, room: f32| if room.abs() < 0.5 { 0.0 } else { x / room }; v.size(w, h).at(k(x, pw - w), k(y, ph - h)) }
fn for_menu(i: &ui::Item) -> ui::Item { let mut i = i.clone(); if i.act != 0 { i.act |= MENU; } i.title = tongue::t(&i.title); i.kids = i.kids.iter().map(for_menu).collect(); i }

#[cfg(test)]
mod tests { use super::*; use ui::{Event, Val};
    fn spec(t: &str) -> Spec { Spec { title: t.into(), w: 700.0, h: 400.0, ..Default::default() } }
    fn ev(act: u32, gen: u32) -> ToApp { ToApp::Event { win: ONE, ev: Event { act, val: Val::None }, gen, mods: 0 } }
    #[test] fn windows_are_pages() {
        let mut p = Phone::new(true, "Try"); let o = p.out(ToBoard::Open { win: 101, spec: spec("A") }); assert!(matches!(&o[0], ToBoard::Open { win: ONE, spec } if spec.bare && spec.fixed && spec.title == "Try")); assert!(matches!(p.tell[0], ToApp::Size { win: 101, w: 384.0, h: 750.0 }));
        let o = p.out(ToBoard::Show { win: 101, view: ui::text("a", 12.0), gen: 7 }); let ToBoard::Show { win: ONE, gen: g1, .. } = o[0] else { panic!() }; assert_eq!(p.back(ev(3, g1)).0, vec![ToApp::Event { win: 101, ev: Event { act: 3, val: Val::None }, gen: 7, mods: 0 }]);
        // a second one lies over it, with a way back; the first one hears nothing meanwhile, and is there again
        p.tell.clear(); assert!(p.out(ToBoard::Open { win: 102, spec: spec("B") }).is_empty()); assert!(p.tell.iter().all(|s| matches!(s, ToApp::Size { h: 704.0, .. }))); let o = p.out(ToBoard::Show { win: 102, view: ui::text("b", 12.0), gen: 1 }); let ToBoard::Show { gen: g2, .. } = o[0] else { panic!() }; assert!(p.out(ToBoard::Show { win: 101, view: ui::text("a2", 12.0), gen: 8 }).is_empty());
        assert_eq!(p.back(ev(BACK, g2)).0, vec![ToApp::Closing { win: 102 }]); assert_eq!(p.out(ToBoard::Close { win: 102 }).len(), 1); assert!(p.back(ev(BACK, g2)).0.is_empty()); assert!(matches!(p.out(ToBoard::Close { win: 101 })[0], ToBoard::Close { win: ONE }));
    }
    #[test] fn a_real_phone_fills_its_screen_and_back_closes() {
        let mut p = Phone::new(false, "Try"); edges([0.0, 40.0, 0.0, 20.0]); p.out(ToBoard::Open { win: 5, spec: spec("A") }); p.out(ToBoard::Show { win: 5, view: ui::text("a", 12.0), gen: 1 }); let (l, d) = p.back(ToApp::Size { win: ONE, w: 400.0, h: 900.0 }); assert_eq!(l, vec![ToApp::Size { win: 5, w: 400.0, h: 840.0 }]); assert_eq!(d.len(), 1); assert_eq!(p.back(ToApp::Closing { win: ONE }).0, vec![ToApp::Closing { win: 5 }]);
        let m = p.out(ToBoard::Menus(vec![Menu { title: "File".into(), items: vec![ui::Item { title: "Go".into(), act: 4, ..Default::default() }] }])); assert_eq!(m.len(), 1); assert_eq!(p.back(ev(4 | MENU, 9)).0, vec![ToApp::Command { act: 4 }]);
    }
}
