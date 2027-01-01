//! One window: what the app shows, and above it what belongs to the desktop:
//! the three lights, menus, questions and messages.
use crate::menu::Menus;
use crate::stage::Want;
use gfx::{black, hex, rect, white, Image, Rec, Rect, Region, Renderer};
use std::sync::Arc;
use sysanim::{Anim, Spring};
use ui::{app_icon, button, column, icon_button, row, space, symbol, text, tile, Glass, Look, Out, Side, Theme, Tone, Ui, View};
use wire::{Note, Spec, Value};

/// A question: it lies over the window until it is answered.
pub struct Sheet { ui: Ui, r: Rect, open: Anim, id: u32, only: bool }
impl Sheet {
    pub fn new(id: u32, w: &Value, th: Theme) -> Sheet {
        let s = |k: &str| w[k].as_str().unwrap_or("").to_string(); let (icon, only, red) = (w["icon"].as_str().unwrap_or("question.fill").to_string(), w["only"] == true, w["red"] == true); let yes = w["yes"].as_str().map_or(tongue::t("OK"), Into::into);
        let mut c = column().gap(8.0).align(Side::Center).fill_w().pad4(24.0, 26.0, 24.0, 20.0).add(if icon.contains('/') || gfx::assets::picture(&icon).is_some() { app_icon(&icon, 68.0) } else { tile(&icon, th.accent, 60.0) }).add(space(4.0)).add(text(s("title"), 17.0).weight(600).center()).add(text(s("text"), 13.0).col(Tone::Text2).center());
        let mut r = row().gap(10.0).fill_w().pad4(0.0, 12.0, 0.0, 0.0); if !only { r = r.add(button(&tongue::t("Cancel"), Look::Soft, 2).fill_w()); } r = r.add(button(&yes, if red { Look::Red } else { Look::Main }, 1).fill_w()); c = c.add(r); if let Some(n) = w["no"].as_str() { c = c.add(button(n, Look::Plain, 3).fill_w()); }
        let v = c.w(340.0).round(26.0).glass(Glass::Panel).border(1.0, Tone::Line).shadow(60.0, 24.0, black(0.5)); let (ui, h) = fit(v, 340.0, th); let mut open = Anim::at(0.0).with(Spring::new(0.36, 0.68)); open.set(1.0); Sheet { ui, r: rect(0.0, 0.0, 340.0, h), open, id, only }
    }
}
fn fit(v: View, w: f32, th: Theme) -> (Ui, f32) { let mut u = Ui::new(w, 2000.0, th); u.set(v); let h = u.wants(w, 2000.0)[1].ceil(); u.resize(w, h, false); (u, h) }
/// A message of the app; it goes by itself.
pub struct Toast { ui: Ui, h: f32, at: Anim, y: Anim, left: f32, tap: u32, buttons: Vec<u32> }
pub const TOAST: f32 = 332.0;
impl Toast {
    pub fn new(n: Note, icon: String, th: Theme) -> Toast {
        let pic = if !n.image.is_empty() { app_icon(&n.image, 40.0) } else if !n.symbol.is_empty() { tile(&n.symbol, th.accent, 38.0) } else { app_icon(&icon, 40.0) }; let mut c = column().gap(1.0).align(Side::Fill).fill_w().add(text(n.title, 13.5).weight(600).lines(2)); if !n.text.is_empty() { c = c.add(text(n.text, 12.5).col(Tone::Text2).lines(5)); }
        let mut r = row().gap(8.0); for (i, b) in n.buttons.iter().enumerate() { r = r.add(button(&b.title, Look::Soft, 10 + i as u32)); } if !n.buttons.is_empty() { c = c.add(r.pad4(0.0, 7.0, 0.0, 0.0)); }
        let v = row().gap(12.0).align(Side::Start).pad(13.0).w(TOAST).round(18.0).glass(Glass::Panel).border(1.0, Tone::Line).shadow(34.0, 12.0, black(0.35)).add(pic).add(c).press(0.98).tap(1); let (ui, h) = fit(v, TOAST, th); let mut at = Anim::at(0.0).with(Spring::new(0.42, 0.7)); at.set(1.0);
        Toast { ui, h, at, y: Anim::at(-1.0).with(Spring::new(0.4, 0.8)), left: if n.buttons.is_empty() { 5.0 } else { 12.0 }, tap: n.tap, buttons: n.buttons.iter().map(|b| b.act).collect() }
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Grab { None, Ui, Sheet, Toast(usize), Light(u8), List, Finger }

pub struct Frame {
    pub n: u32, pub spec: Spec, pub gen_: u32, /// done with a view that has gone since
    pub early: Vec<(ui::Event, u32)>, pub ready: bool, pub ui: Ui, pub menu: Menus, pub theme: Theme, pub w: f32, pub h: f32, pub scale: f32, pub active: Anim, pub dirty: bool, pub full: bool, /// nothing under what the app draws: something else is seen there
    pub clear: bool, /// so much of the lower edge is covered by the keyboard of a phone
    pub keys: f32, /// which pictures of films have been seen: they change in place
    films: u64, /// the app has menus
    pub menus: bool, /// the lights and the menu are drawn here, not by the system
    own: bool, sheets: Vec<Sheet>, toasts: Vec<Toast>, hot: Anim, held: Anim, light: u8, list: Anim, grab: Grab, mouse: [f32; 2], rend: Renderer, pub img: Arc<Image>, pub want: Vec<Want>, pub answers: Vec<(u32, Value)>, pub commands: Vec<u32>, /// the button that opens the menu was clicked
    pub asked: bool, last: (f64, [f32; 2]), now: f64, /// the screen of a phone: what is pressed there is pressed by a finger, and what lies there moves with it
    pub glass: Option<Rect>, /// 1 it lies still, 2 it moves something, 3 it does nothing any more; since when, from where, where it was last
    finger: (u8, f64, [f32; 2], [f32; 2]),
}
/// Where the three lights are, as in every window of astraOS.
fn light(i: usize) -> Rect { rect(19.0 + 21.0 * i as f32, 19.5, 13.0, 13.0) }
const COLORS: [(u32, &str); 3] = [(0xe0635c, "x.bold"), (0xd8a53f, "minus.bold"), (0x5aae68, "arrows-out-simple.bold")];

impl Frame {
    pub fn new(n: u32, spec: Spec, theme: Theme, own: bool) -> Frame {
        let (w, h) = (spec.w, spec.h); let q = || Anim::at(0.0).with(Spring::QUICK); Frame { n, keys: 0.0, films: 0, gen_: 0, early: vec![], ready: false, ui: Ui::new(w, h, theme), menu: Menus::default(), theme, w, h, scale: 1.0, active: Anim::at(1.0).with(Spring::SMOOTH), dirty: true, full: false, clear: false, menus: false, own: own && !spec.bare, spec, sheets: vec![], toasts: vec![], hot: q(), held: q(), light: 9, list: q(), grab: Grab::None, mouse: [-9.0; 2], rend: Renderer::fast(), img: Image::new(8, 8), want: vec![], answers: vec![], commands: vec![], asked: false, last: (-9.0, [0.0; 2]), now: 0.0, glass: None, finger: (0, 0.0, [0.0; 2], [0.0; 2]) }
    }
    pub fn show(&mut self, v: View, g: u32) { let was = self.gen_; for o in std::mem::take(&mut self.ui.out) { match o { ui::Out::Event(e) => self.early.push((e, was)), o => self.ui.out.push(o) } } self.gen_ = g; self.ui.set(v); self.ready = true; self.dirty = true; }
    /// Whether something else is seen through this window (`clear`).
    pub fn see(&mut self, through: bool) { if self.clear != through { self.clear = through; self.dirty = true; self.rend.forget(); } }
    pub fn retheme(&mut self, t: Theme) { self.theme = t; self.ui.retheme(t); self.menu.retheme(t); for s in &mut self.sheets { s.ui.retheme(t); } for s in &mut self.toasts { s.ui.retheme(t); } self.rend.forget(); self.dirty = true; }
    pub fn size(&mut self, w: f32, h: f32, scale: f32) { if (w, h, scale) == (self.w, self.h, self.scale) { return; } self.w = w; self.h = h; self.scale = scale; self.menu.close(); self.ui.resize(w, h, false); self.dirty = true; }
    pub fn ask(&mut self, s: Sheet) { self.menu.close(); self.ui.leave(); self.sheets.push(s); self.dirty = true; }
    pub fn toast(&mut self, t: Toast) { self.toasts.insert(0, t); self.dirty = true; }
    pub fn burger(&self) -> Rect { rect(84.0, 12.0, 32.0, 28.0) }
    /// Whether the button for the menu is there: not where the app has put something.
    fn listed(&self) -> bool { self.own && self.menus && !self.full && !self.ui.takes(100.0, 26.0) }

    pub fn tick(&mut self, dt: f32) -> bool {
        self.now += dt as f64; if self.grab == Grab::Finger && self.finger.0 == 1 { ui::later(0.06); if self.now - self.finger.1 > 0.5 && !self.ui.holds() { self.long(); } } let mut go = self.ui.tick(dt) | self.menu.tick(dt) | self.active.tick(dt) | self.hot.tick(dt) | self.held.tick(dt) | self.list.tick(dt);
        // questions
        let mut done = vec![]; for s in &mut self.sheets { go |= s.open.tick(dt) | s.ui.tick(dt); let g = self.glass.unwrap_or(rect(0.0, 0.0, self.w, self.h)); s.r.x = (g.x + (g.w - s.r.w) / 2.0).round(); s.r.y = (g.y + (g.h - s.r.h) * 0.4).round().max(8.0); for o in std::mem::take(&mut s.ui.out) { if let Out::Event(e) = o { done.push((s.id, e.act)); } } }
        for (id, a) in done { self.answer(id, a); } let n = self.sheets.len(); self.sheets.retain(|s| s.id != 0 || s.open.moving); go |= n != self.sheets.len();
        // messages
        let mut y = 0.0; let mut say = vec![]; for (i, t) in self.toasts.iter_mut().enumerate() { let _ = i; t.left -= dt; ui::later(t.left.max(0.05)); if t.left <= 0.0 && t.at.goal() == 1.0 { t.at.set_with(0.0, Spring::new(0.3, 1.0)); } if t.y.val() < 0.0 { t.y = Anim::at(y).with(Spring::new(0.4, 0.8)); } else { t.y.set(y); } if t.at.goal() == 1.0 { y += t.h + 10.0; } go |= t.at.tick(dt) | t.y.tick(dt) | t.ui.tick(dt); for o in std::mem::take(&mut t.ui.out) { if let Out::Event(e) = o { let a = if e.act >= 10 { t.buttons.get(e.act as usize - 10).copied().unwrap_or(0) } else { t.tap }; if a != 0 { say.push(a); } t.left = 0.0; } } }
        self.commands.append(&mut say); let n = self.toasts.len(); self.toasts.retain(|t| t.left > 0.0 || t.at.moving || t.at.goal() == 1.0); go |= n != self.toasts.len();
        if go { self.dirty = true; } go || self.dirty
    }
    /// 1 yes, 2 no, 3 the third way.
    fn answer(&mut self, id: u32, a: u32) { let Some(s) = self.sheets.iter_mut().find(|s| s.id == id && id != 0) else { return }; s.id = 0; s.open.set_with(0.0, Spring::new(0.2, 1.0)); self.answers.push((id, match a { 1 => true.into(), 3 => "no".into(), _ => false.into() })); self.dirty = true; }
    fn asking(&self) -> Option<usize> { self.sheets.iter().rposition(|s| s.id != 0) }
    fn toast_at(&self, x: f32, y: f32) -> Option<usize> { self.toasts.iter().position(|t| t.at.goal() == 1.0 && self.place(t).has(x, y)) }
    fn place(&self, t: &Toast) -> Rect { let g = self.glass.unwrap_or(rect(0.0, 0.0, self.w, self.h)); let x = if self.glass.is_some() { g.x + (g.w - TOAST) / 2.0 } else { self.w - TOAST - 14.0 + (1.0 - t.at.val()) * (TOAST + 40.0) }; rect(x, g.y + 60.0 + t.y.val().max(0.0), TOAST, t.h) }

    /// Which edge is under the pointer: 1 left, 2 right, 4 top, 8 bottom.
    pub fn edge(&self, x: f32, y: f32) -> u8 { if !self.own || self.spec.fixed || self.full { return 0; } let e = 5.0; let c = 14.0; let (l, r, t, b) = (x, self.w - x, y, self.h - y); if l.min(r).min(t).min(b) >= e { return 0; } (l < if t.min(b) < e { c } else { e }) as u8 | ((r < if t.min(b) < e { c } else { e }) as u8) << 1 | ((t < if l.min(r) < e { c } else { e }) as u8) << 2 | ((b < if l.min(r) < e { c } else { e }) as u8) << 3 }
    fn light_at(&self, x: f32, y: f32) -> Option<u8> { if !self.own || self.full { return None; } (0..3).find(|i| light(*i).inset(-4.0).has(x, y)).map(|i| i as u8) }
    pub fn moved(&mut self, x: f32, y: f32) {
        self.mouse = [x, y]; self.dirty |= self.menu.any() || !self.sheets.is_empty(); if self.menu.any() { self.menu.moved(x, y); return; }
        match self.grab { Grab::Ui => return self.ui.moved(x, y), Grab::Finger => return self.pull(x, y), Grab::Sheet => {} Grab::Toast(i) => { if let Some(r) = self.toasts.get(i).map(|t| self.place(t)) { self.toasts[i].ui.moved(x - r.x, y - r.y); } return; } Grab::Light(_) | Grab::List => return, Grab::None => {} }
        if let Some(i) = self.asking() { let s = &mut self.sheets[i]; s.ui.moved(x - s.r.x, y - s.r.y); return; }
        let over = self.toast_at(x, y); for i in 0..self.toasts.len() { let r = self.place(&self.toasts[i]); let t = &mut self.toasts[i]; if Some(i) == over { t.left = t.left.max(2.0); t.ui.moved(x - r.x, y - r.y); } else { t.ui.leave(); } }
        let hot = self.own && !self.full && rect(12.0, 12.0, 72.0, 28.0).has(x, y); self.hot.set(hot as u8 as f32); let list = self.listed() && self.burger().has(x, y); self.list.set(list as u8 as f32); if hot || list { self.dirty = true; }
        if over.is_some() || hot || list || self.edge(x, y) != 0 { self.ui.leave(); } else { self.ui.moved(x, y); }
    }
    pub fn leave(&mut self) { if self.grab == Grab::None { self.ui.leave(); self.hot.set(0.0); self.list.set(0.0); for t in &mut self.toasts { t.ui.leave(); } } }
    pub fn down(&mut self, b: u8, shift: bool) {
        let [x, y] = self.mouse; self.dirty = true; if self.menu.any() { if !self.menu.down(x, y) { self.menu.close(); } return; } if self.menu.who.is_some() && self.menu.tick(0.0) && !self.menu.any() && self.grab != Grab::None { return; }
        if let Some(i) = self.asking() { let s = &mut self.sheets[i]; s.ui.down(x - s.r.x, y - s.r.y, b, shift); self.grab = Grab::Sheet; return; }
        if let Some(i) = self.toast_at(x, y) { let r = self.place(&self.toasts[i]); self.toasts[i].ui.down(x - r.x, y - r.y, b, shift); self.grab = Grab::Toast(i); return; }
        if b == 0 { if let Some(k) = self.light_at(x, y) { self.light = k; self.held.set(1.0); self.grab = Grab::Light(k); return; } if self.listed() && self.burger().has(x, y) { self.asked = true; self.grab = Grab::List; return; } let e = self.edge(x, y); if e != 0 { self.want.push(Want::Edge(self.n, e)); return; } }
        if b == 0 && self.glass.is_some_and(|g| g.has(x, y)) { self.ui.moved(x, y); self.ui.down(x, y, 0, shift); self.finger = (1, self.now, [x, y], [x, y]); self.grab = Grab::Finger; return; }
        // (the window is moved by all of it that does nothing else)
        if b == 0 && !self.ui.takes(x, y) { let twice = self.now - self.last.0 < 0.4 && (self.last.1[0] - x).abs() + (self.last.1[1] - y).abs() < 6.0; self.last = (self.now, [x, y]); self.ui.down(x, y, b, shift); self.ui.up(x, y); if y < 54.0 || !self.ui.over_any(x, y) { self.want.push(if twice && y < 54.0 { Want::Zoom(self.n) } else { Want::Move(self.n) }); return; } self.grab = Grab::None; return; }
        self.ui.down(x, y, b, shift); self.grab = Grab::Ui;
    }
    pub fn up(&mut self) {
        let [x, y] = self.mouse; self.dirty = true; if self.menu.touch && self.menu.any() { self.menu.lift(x, y); } match std::mem::replace(&mut self.grab, Grab::None) {
            Grab::Ui => self.ui.up(x, y), Grab::Finger => { match self.finger.0 { 1 => { self.ui.up(x, y); self.ui.leave(); } 2 => self.ui.wheel_end(), 4 => if self.ui.turned() { self.ui.out.push(Out::Event(ui::Event { act: lyra::phone::BACK, val: ui::Val::None })); }, 5 => self.ui.swipe_end(true), _ => {} } self.finger.0 = 0; } Grab::Sheet => if let Some(s) = self.sheets.last_mut() { s.ui.up(x - s.r.x, y - s.r.y); }, Grab::Toast(i) => if i < self.toasts.len() { let r = self.place(&self.toasts[i]); self.toasts[i].ui.up(x - r.x, y - r.y); },
            Grab::Light(k) => { self.held.set(0.0); if self.light_at(x, y) == Some(k) { self.want.push(match k { 0 => Want::Close(self.n), 1 => Want::Min(self.n), _ => Want::Zoom(self.n) }); } } Grab::None | Grab::List => {}
        }
    }
    fn pull(&mut self, x: f32, y: f32) {
        let [fx, fy] = self.finger.2; let [lx, ly] = std::mem::replace(&mut self.finger.3, [x, y]); self.dirty = true;
        match self.finger.0 {
            1 => { let (dx, dy) = (x - fx, y - fy); if self.ui.holds() || dx.hypot(dy) <= 9.0 { return self.ui.moved(x, y); } self.ui.cancel(); self.ui.leave();
                // (from the edge a page goes back before anything else hears of it; elsewhere if nothing there wants to be moved to the side)
                let side = dx > 0.0 && dx > dy.abs() * 1.2; if side && fx - self.glass.map_or(0.0, |g| g.x) < 24.0 && self.ui.turn(dx - 9.0) { self.finger.0 = 4; return; } if side && self.ui.swipe(fx, fy, dx - 9.0) { self.finger.0 = 5; return; } let (a, b) = if dy.abs() >= dx.abs() { (0.0, 0.0001f32.copysign(-dy)) } else { (0.0001f32.copysign(-dx), 0.0) }; self.finger.0 = if self.ui.wheel(fx, fy, a, b, false) { 2 } else if side && self.ui.turn(dx - 9.0) { 4 } else { 3 }; }
            2 => { self.ui.wheel(fx, fy, lx - x, ly - y, false); } 4 => { self.ui.turn(x - fx - 9.0); } 5 => { self.ui.swipe(fx, fy, x - fx - 9.0); } _ => {}
        }
    }
    /// It has lain there for a while: what the other button of a mouse does.
    fn long(&mut self) { let [x, y] = self.finger.2; self.finger.0 = 3; self.ui.cancel(); self.ui.down(x, y, 1, false); self.ui.up(x, y); self.dirty = true; }
    /// The system has taken the mouse (to move the window): nothing is held.
    pub fn free(&mut self) { if self.grab == Grab::Finger { self.ui.cancel(); self.ui.leave(); if self.finger.0 == 2 { self.ui.wheel_end(); } else if self.finger.0 == 4 { self.ui.turn(0.0); self.ui.turned(); } else if self.finger.0 == 5 { self.ui.swipe_end(false); } self.finger.0 = 0; } self.grab = Grab::None; self.held.set(0.0); }
    pub fn wheel(&mut self, dx: f32, dy: f32, step: bool) { let [x, y] = self.mouse; if self.menu.any() { return; } if self.asking().is_none() { self.ui.wheel(x, y, dx, dy, step); self.dirty = true; } }
    pub fn key(&mut self, k: &ui::Key) -> bool {
        self.dirty = true; if self.menu.any() { if self.menu.key(k) { self.menu.close(); } return true; }
        if let Some(i) = self.asking() { let (id, only) = (self.sheets[i].id, self.sheets[i].only); match k.name.as_str() { "enter" if !self.sheets[i].ui.key(k) => self.answer(id, 1), "escape" => self.answer(id, if only { 1 } else { 2 }), "enter" => {} _ => { self.sheets[i].ui.key(k); } } return true; }
        self.ui.key(k)
    }
    pub fn paste(&mut self, s: &str) { self.ui.paste(s); self.dirty = true; }
    pub fn cursor(&self) -> ui::Cursor { if self.menu.any() { return ui::Cursor::Arrow; } if let Some(i) = self.asking() { return self.sheets[i].ui.cursor(); } self.ui.cursor() }

    pub fn at(&self) -> [f32; 2] { self.mouse }
    /// Paints what has changed, and says where.
    pub fn paint(&mut self) -> Region {
        self.dirty = false; let (w, h) = (((self.w * self.scale).round() as i32).max(1), ((self.h * self.scale).round() as i32).max(1)); if (self.img.w, self.img.h) != (w, h) { self.img = crate::canvas(w, h); self.rend.forget(); }
        let mut c = Rec::fast(w, h, self.scale); let th = self.theme; let all = rect(0.0, 0.0, self.w, self.h);
        // what shines through the glass at the side
        if !self.clear { c.fill(all, 0.0, th.tone(Tone::Window)); let glow = |x: f32, y: f32, r: f32, k: gfx::Color| (rect(x - r, y - r, 2.0 * r, 2.0 * r), gfx::Paint::Radial((0.5, 0.5), 0.5, vec![(0.0, k), (1.0, k.with_a(0.0))]));
        for (r, p) in [glow(20.0, 30.0, 330.0, th.accent.with_a(if th.dark { 0.42 } else { 0.30 })), glow(110.0, self.h * 0.62, 300.0, hex(0x7a3dff).with_a(if th.dark { 0.38 } else { 0.24 })), glow(0.0, self.h, 260.0, hex(0xff7a45).with_a(if th.dark { 0.30 } else { 0.24 }))] { c.fill(r, 0.0, p); } }
        self.ui.draw(&mut c, None); c.fluid = false;
        if self.own && !self.full {
            let (f, hot) = (self.active.val().clamp(0.0, 1.0), self.hot.val().clamp(0.0, 1.0)); let off = th.tone(Tone::Press); for (i, (col, sym)) in COLORS.iter().enumerate() { let mut b = light(i); if self.light == i as u8 { b = b.zoom(1.0 - 0.18 * self.held.val()); } c.fill(b, 6.5, off.mix(hex(*col), f.max(hot))); c.ring(b, 6.5, 1.0, black(0.12)); if hot > 0.02 { c.symbol(sym, b.zoom(0.66), black(0.62 * hot)); } }
            if self.listed() { let b = self.burger(); let l = self.list.val().clamp(0.0, 1.0); if l > 0.01 { c.fill(b, 9.0, th.tone(Tone::Hover).fade(l)); } c.symbol("list.bold", rect(b.cx() - 8.5, b.cy() - 8.5, 17.0, 17.0), th.tone(Tone::Text).fade(0.45 + 0.4 * f)); }
        }
        if let Some((s, r)) = self.ui.tip().filter(|_| !self.menu.any() && self.sheets.is_empty()) { let t = gfx::text(&s, &gfx::Style::new(12.0, 500), &gfx::Lay { width: 280.0, ..Default::default() }); let (tw, tth) = (t.w + 18.0, t.h + 10.0); let x = (r.cx() - tw / 2.0).clamp(6.0, (self.w - tw - 6.0).max(6.0)); let y = if r.bottom() + 8.0 + tth < self.h { r.bottom() + 8.0 } else { r.y - tth - 8.0 }; let b = rect(x.round(), y.round(), tw, tth); c.shadow(b, 9.0, 14.0, 5.0, black(0.3), true); c.glass(b, [9.0; 4], th.look(Glass::Menu)); c.ring(b, 9.0, 1.0, th.rim()); c.text(&t, b.x + 9.0, b.y + 5.0, th.tone(Tone::Text)); }
        for i in 0..self.toasts.len() { let r = self.place(&self.toasts[i]); let t = &mut self.toasts[i]; c.with(|c| { c.fade(t.at.val().clamp(0.0, 1.0)); c.shift(r.x, r.y); t.ui.draw(c, None); }); c.fluid = false; }
        for s in &mut self.sheets { let k = s.open.val(); c.fill(all, 0.0, black(0.42 * k.clamp(0.0, 1.0))); let r = s.r; c.with(|c| { c.fade((k * 1.3).clamp(0.0, 1.0)); c.zoom(0.88 + 0.12 * k, r.cx(), r.cy()); c.shift(r.x, r.y); s.ui.draw(c, None); }); c.fluid = false; }
        self.ui.lent = self.menu.lent(); self.menu.draw(&mut c);
        // (the keyboard of a phone is glass: what it covers of this app is blurred here)
        if self.keys > 1.0 { let n = self.keys; c.glass(rect(0.0, self.h - n, self.w, n), [30.0, 30.0, 0.0, 0.0], gfx::Look { blur: 30.0, sat: 1.6, gain: 1.0, tint: gfx::white(0.0) }); }
        if self.own && !self.full { c.ring(all, 0.0, 1.0, if th.dark { white(0.12) } else { black(0.16) }); }
        // (a film, or what a camera sees, is drawn over in place: its name alone does not tell that it went on)
        let also = gfx::assets::films(&mut self.films); self.rend.draw(&c.list, &self.img, &also, false)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// What a camera sees comes again and again in the same picture: each time it is drawn anew, and nothing else is.
    #[test] fn a_film_goes_on() {
        let spec = Spec { title: String::new(), w: 200.0, h: 300.0, min_w: 0.0, min_h: 0.0, fixed: false, bare: true, remember: false, key: String::new() }; let mut f = Frame::new(1, spec, Theme::default(), false);
        let all = rect(0.0, 0.0, 64.0, 48.0); let i = Image::from(64, 48, vec![0xff00_00ff; 64 * 48]); let next = || gfx::assets::set_live("test-eye", Some(gfx::assets::Live { w: 64.0, h: 48.0, layers: vec![(i.clone(), all, all)] }));
        next(); f.ui.set(ui::pile().fill().add(ui::image("live:test-eye").size(64.0, 48.0))); f.paint(); assert!(f.paint().is_empty(), "nothing is new");
        for _ in 0..3 { next(); let r = f.paint(); assert!(!r.is_empty(), "it stands still"); assert!(r.0.iter().all(|r| r.w() <= 80 && r.h() <= 64), "{r:?}"); }
        gfx::assets::set_live("test-eye", None);
    }
}
#[allow(unused)]
fn unused() -> (View, View) { (icon_button("", 0), symbol("", 1.0)) }
