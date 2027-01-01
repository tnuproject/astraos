//! The bar at the top: the menus of the app in front, and how the computer
//! is doing.
use crate::board::*;
use crate::lang::{self, t, tf};
use crate::pane::Acts;
use crate::win::{Fit, Owner};
use gfx::{rect, white, Lay, Rec, Rect, Style};
use sysanim::{Anim, Motion, Spring};
use ui::{item, line, Glass, Item, Theme, Tone};

pub const H: f32 = 32.0;
#[derive(Clone, PartialEq, Debug)]
pub enum B { Logo, App(String), Menu(usize, String), Live(String, bool), Rec(String), Warn, Quiet, Keys(String), Search, /// whether it is on, whether somebody waits, how far it is
    Petal(bool, bool, i32), Miria, Wifi(&'static str), Battery(i32, bool), Control, Clock(String) }
pub struct Bar { pub hot: Option<usize>, pub open: Option<usize>, /// the control centre came from the sign of the network
    pub net: bool, pub items: Vec<(B, Rect)>, hl: Motion<4>, a: Anim, shown: Anim, near: bool, pub last_title: (f64, u32) }
impl Bar { pub fn new(_: Theme) -> Bar { Bar { hot: None, open: None, net: false, items: vec![], hl: Motion::new([0.0; 4]).with(Spring::new(0.26, 0.84)), a: Anim::at(0.0).with(Spring::QUICK), shown: Anim::at(0.0).with(Spring::new(0.46, 0.86)), near: false, last_title: (-9.0, 0) } } }
fn st(size: f32, w: u16) -> Style { Style::new(size, w) }
fn wide(s: &str, w: u16) -> f32 { gfx::text(s, &st(13.5, w), &Lay::default()).w }

impl Board {
    fn bar_items(&self) -> Vec<(B, Rect)> {
        let mut left = vec![B::Logo]; let act = self.active(); let app = act.map_or("astra".to_string(), |w| w.app.clone()); left.push(B::App(if app == "astra" { t("Home") } else { self.apps.name(&app) })); for (i, (n, _)) in self.menus_of().into_iter().enumerate() { left.push(B::Menu(i, n)); }
        let s = &self.host.sys; let mut right = vec![]; if let Some(r) = &self.shot.recording { right.push(B::Rec(r.clone())); } else if self.casts() { right.push(B::Rec(t("Sharing"))); } if let Some(n) = self.clients.live() { right.push(B::Live(n.live.title, n.live.on)); } if s.wifi_there || s.cable { right.push(B::Wifi(wifi_sym(s))); } if let Some(b) = s.battery { right.push(B::Battery((b * 100.0).round() as i32, s.charging)); } { let (a, b, c) = self.petal_sign(); right.push(B::Petal(a, b, c)); } if self.conf.focus { right.push(B::Quiet); } if let Some(s) = self.pen_sign() { right.push(B::Keys(s)); } right.push(B::Search); if self.conf.miria { right.push(B::Miria); } right.push(B::Control); let tm = &self.time; right.push(B::Clock(format!("{}  {}", lang::cap(&lang::fmt(tm, "EEE d MMM").replace(',', "")), lang::clock(tm, self.conf.h24))));
        let w = |b: &B| match b { B::Logo => 62.0, B::App(n) => wide(n, 700) + 20.0, B::Menu(_, n) => wide(n, 500) + 20.0, B::Live(n, _) => wide(n, 500).min(170.0) + 46.0, B::Rec(n) => gfx::text(n, &Style { digits: true, ..st(12.5, 600) }, &Lay::default()).w + 34.0, B::Battery(_, chg) => if self.conf.bar_percent { full(*chg) + 20.0 } else { 44.0 }, B::Clock(n) => gfx::text(n, &Style { digits: true, ..st(13.5, 500) }, &Lay::default()).w + 20.0, _ => 36.0 };
        let mut v = vec![]; let mut x = 8.0; for b in left { let k = w(&b); v.push((b, rect(x, 3.0, k, H - 6.0))); x += k; } let mut e = self.w - 8.0; let mut r = vec![]; for b in right.into_iter().rev() { let k = w(&b); e -= k; r.push((b, rect(e, 3.0, k, H - 6.0))); } r.reverse(); v.retain(|(_, q)| q.right() < e - 20.0 || q.x < 60.0); v.extend(r); v
    }
    /// The menus of the program in front: its own, and those every one has.
    fn menus_of(&self) -> Vec<(String, Vec<Item>)> { let Some(w) = self.active() else { return vec![] }; let mut v: Vec<(String, Vec<Item>)> = match w.owner { Owner::Client(c, _) => self.clients.menus(c).iter().map(|m| (m.title.clone(), m.items.clone())).collect(), _ => vec![] }; v.push((t("Window"), vec![])); v }
    pub fn bar_tick(&mut self, dt: f32) -> bool {
        let full = self.full_here() && !self.mission_on; let used = self.menu.any() || self.control.shown || self.notes.pane.shown || self.spot.pane.shown || self.miria.pane.shown || self.petal.pane.shown; self.bar.shown.set(if (full && !self.menu.any() || self.conf.bar_hide && !self.mission_on && !used) && !self.bar.near { 0.0 } else { 1.0 }); let v = self.bar_items(); let ch = v != self.bar.items; self.bar.items = v; let (ctl, net) = (self.control.shown, self.control.shown && self.bar.net); let (spot, notes, miria, petal) = (self.spot.pane.shown, self.notes.pane.shown, self.miria.pane.shown, self.petal.pane.shown);
        // (the sign whose window is open stays marked)
        let of = self.bar.items.iter().position(|(k, _)| match k { B::Search => spot, B::Clock(_) => notes, B::Miria => miria, B::Petal(..) => petal, B::Wifi(_) => net, B::Control => ctl && !net, _ => false }); let b = &mut self.bar;
        let at = b.open.or(b.hot).or(of); if let Some((_, r)) = at.and_then(|i| b.items.get(i)) { let r = r.arr(); if b.a.val() < 0.02 { b.hl.jump(r); } else { b.hl.go(r); } b.a.set(1.0); } else { b.a.set(0.0); } ch | b.hl.tick(dt) | b.a.tick(dt) | b.shown.tick(dt)
    }
    pub fn bar_moved(&mut self, x: f32, y: f32) {
        let near = if self.bar.near { y < H + 10.0 } else { y < 2.0 }; if near != self.bar.near { self.bar.near = near; self.dirty = true; } let hit = if y < H && self.bar.shown.val() > 0.5 { self.bar.items.iter().position(|(_, r)| x >= r.x && x < r.right()) } else { None }; self.bar.hot = hit;
        if let (Some(o), Some(h)) = (self.bar.open, hit) { if o != h && matches!(self.bar.items[h].0, B::Logo | B::App(_) | B::Menu(..)) { self.bar_open(h); } }
    }
    fn bar_open(&mut self, i: usize) {
        let Some((b, r)) = self.bar.items.get(i).cloned() else { return }; let r = rect(r.x, 0.0, r.w, H - 2.0); let mut a = Acts::default(); let id = self.active().map_or(0, |w| w.id); let app = self.active().map(|w| w.app.clone()); let c = match self.active().map(|w| w.owner) { Some(Owner::Client(c, _)) => Some(c), _ => None };
        match b {
            B::Logo => { let v = vec![item(&t("About astraOS"), a.on(Msg::About)).sym("info"), line(), item(&t("Settings…"), a.on(Msg::Open("settings".into()))).sym("gear-six"), item(&t("Market…"), a.on(Msg::Open("market".into()))).sym("storefront"), line(), item(&t("Force Quit…"), a.on(Msg::Open("activity".into()))).sym("x-circle"), line(), item(&t("Sleep"), a.on(Msg::Power("sleep"))).sym("moon"), item(&t("Restart…"), a.on(Msg::Conf("ask_power".into(), "restart".into()))).sym("arrow-clockwise"), item(&t("Shut Down…"), a.on(Msg::Conf("ask_power".into(), "off".into()))).sym("power"), line(), item(&t("Lock"), a.on(Msg::Lock)).sym("lock").keys("cmd+l"), item(&t("Log Out"), a.on(Msg::Conf("ask_power".into(), "logout".into()))).sym("sign-out")]; self.shell_menu(v, a, r, false); }
            B::App(n) => { let Some(app) = app else { let v = vec![item(&t("About astraOS"), a.on(Msg::About)).sym("info"), item(&t("Settings…"), a.on(Msg::Open("settings".into()))).sym("gear-six")]; self.shell_menu(v, a, r, false); self.bar.open = Some(i); return }; let v = vec![item(&tf("About {}", &n), a.on(Msg::Conf("about_app".into(), app.clone().into()))).sym("info"), line(), item(&tf("Hide {}", &n), a.on(Msg::Win(id, W::Min))).sym("eye-slash").keys("cmd+h"), line(), item(&tf("Quit {}", &n), a.on(Msg::Quit(app))).sym("x-circle").keys("cmd+q")]; self.shell_menu(v, a, r, false); }
            B::Menu(n, _) => { let m = self.menus_of(); if n + 1 == m.len() { let mut v = self.win_items(id, &mut a); v.push(line()); let app = self.active().map(|w| w.app.clone()).unwrap_or_default(); if self.clients.by_app(&app).is_none() { let more = self.again_items(&app, true, &mut a); if !more.is_empty() { let mut w = more; w.push(line()); w.extend(v); v = w; } }
                    let top = self.active().map(|w| w.id); for w in self.wins.iter().filter(|w| w.ready && !w.dying) { v.push(item(&w.title, a.on(Msg::Win(w.id, W::Front))).on(Some(w.id) == top)); } self.shell_menu(v, a, r, false); }
                else if let Some(c) = c { let v = m[n].1.clone(); let th = self.theme; self.menu.open(v, r, false, MenuFor::App(c), th, self.main_r()); } }
            _ => return,
        } self.bar.open = Some(i);
    }
    pub fn bar_down(&mut self, x: f32, y: f32, b: u8) -> bool {
        if y >= H || self.bar.shown.val() < 0.5 { return false; } let Some(i) = self.bar.items.iter().position(|(_, r)| x >= r.x && x < r.right()) else { self.menu.close(); self.bar.open = None; return b == 1 && self.bar_menu(None, x) }; if self.bar.open == Some(i) { self.menu.close(); self.bar.open = None; return true; } let k = self.bar.items[i].0.clone(); if b == 1 && self.bar_menu(Some(i), x) { return true; }
        match k { B::Logo | B::App(_) | B::Menu(..) => { self.alone(); self.bar_open(i); } B::Keys(_) => { self.alone(); let mut a = Acts::default(); let v = self.pen_menu(&mut a); let r = self.bar.items[i].1; self.shell_menu(v, a, rect(r.x, 0.0, r.w, H - 2.0), false); self.bar.open = Some(i); } B::Search => self.toggle(P::Spot), B::Miria => self.toggle(P::Miria), B::Petal(..) => self.toggle(P::Petal), B::Clock(_) => self.toggle(P::Notes), B::Control | B::Live(..) => { if self.control.shown && self.bar.net { self.page = 0; self.bar.net = false; self.stale = true; } else { self.toggle(P::Control); } } B::Wifi(_) => { if self.control.shown && self.bar.net { self.toggle(P::Control); } else { if !self.control.shown { self.toggle(P::Control); } self.page = 1; self.bar.net = true; self.stale = true; } } B::Rec(_) => if self.reel_on() { self.shot_do(crate::shot::C::Stop) } else { self.cast_do(crate::cast::C::Stop) }, B::Battery(p, chg) => { self.alone(); let mut a = Acts::default(); let s = &self.host.sys; let mut v = vec![item(&format!("{} {p}%", t("Battery")), 0).off(true), item(&if chg { if p >= 100 { t("Fully charged") } else if s.left.is_empty() { t("Charging") } else { tf("{} until full", &s.left) } } else if s.left.is_empty() { t("On battery") } else { tf("{} left", &s.left) }, 0).off(true), line()]; let sv = s.saver; v.push(item(&t("Energy Saver"), a.on(Msg::Saver(!sv))).on(sv)); let pc = self.conf.bar_percent; v.push(item(&t("Show Percentage"), a.on(Msg::Conf("bar_percent".into(), (!pc).into()))).on(pc)); v.push(line()); v.push(item(&t("Battery Settings…"), a.on(Msg::Settings("battery".into())))); let r = self.bar.items[i].1; self.shell_menu(v, a, rect(r.x, 0.0, r.w, H - 2.0), false); self.bar.open = Some(i); } B::Quiet => { self.alone(); let mut a = Acts::default(); let v = self.quiet_items(&mut a); let r = self.bar.items[i].1; self.shell_menu(v, a, rect(r.x, 0.0, r.w, H - 2.0), false); self.bar.open = Some(i); } B::Warn => {} } true
    }
    pub fn bar_power(&mut self) { let mut a = Acts::default(); let v = vec![item(&t("Sleep"), a.on(Msg::Power("sleep"))).sym("moon"), item(&t("Restart"), a.on(Msg::Power("restart"))).sym("arrow-clockwise"), item(&t("Shut Down"), a.on(Msg::Power("off"))).sym("power"), line(), item(&t("Lock"), a.on(Msg::Lock)).sym("lock")]; let r = rect(self.w / 2.0 - 80.0, self.h * 0.36, 0.0, 0.0); self.shell_menu(v, a, r, true); }
    /// A key that belongs to a menu of the program in front.
    pub fn app_key(&mut self, k: &str) -> bool {
        if k == "cmd+h" { if let Some(id) = self.active().map(|w| w.id) { self.minimize(id); } return true; } let Some(Owner::Client(c, _)) = self.active().map(|w| w.owner) else { return false }; fn find(v: &[Item], k: &str) -> Option<u32> { v.iter().find_map(|i| if i.keys == k && !i.off { Some(i.act) } else { find(&i.kids, k) }) }
        let a = self.clients.menus(c).iter().find_map(|m| find(&m.items, k)); if let Some(a) = a { self.clients.send(c, &wire::ToApp::Command { act: a }); return true; } false
    }
    pub fn bar_draw(&mut self, c: &mut Rec, _hide: bool) {
        let th = self.theme; let b = &self.bar; let s = b.shown.val(); if s < 0.002 { return; } let over = self.wins.iter().any(|w| w.seen() && w.space == self.space && w.now().y < H + 1.0); let th = Theme { dark: if over { th.dark } else { self.wall_top < 0.62 }, ..th }; let ink = th.tone(Tone::Text); let l = th.look(Glass::Bar); let over = over || self.bar.shown.moving;
        c.with(|c| { c.shift(0.0, -(1.0 - s) * (H + 4.0)); let f = rect(0.0, 0.0, self.w, H); if over || self.conf.bar_look != "clear" { c.glass(f, [0.0; 4], gfx::Look { tint: l.tint.fade(if over { 1.0 } else { 0.72 }), ..l }); c.fill(rect(0.0, H - 1.0, self.w, 1.0), 0.0, th.tone(Tone::Line).fade(0.6)); }
            let a = b.a.val(); if a > 0.01 { let k = c.fluid; c.fluid = b.hl.moving; c.fill(Rect::from(b.hl.x), 9.0, ink.fade(0.13 * a.clamp(0.0, 1.0))); c.fluid = k; }
            let new = self.notes.unread("") > 0; for (k, r) in &b.items { let word = |c: &mut Rec, s: &str, w: u16, x: f32| { let t = gfx::text(s, &Style { digits: matches!(k, B::Rec(_)), ..st(if matches!(k, B::Rec(_)) { 12.5 } else { 13.5 }, w) }, &Lay { width: if matches!(k, B::Live(..)) { 170.0 } else { 0.0 }, lines: 1, ..Default::default() }); c.text(&t, x, r.cy() - t.h / 2.0, if matches!(k, B::Rec(_)) { white(1.0) } else { ink }); t.w }; let sym = |c: &mut Rec, n: &str, z: f32| c.symbol(n, r.mid(z, z), ink);
                match k { B::Logo => { if let Some(i) = gfx::assets::picture(if th.dark { "logo_white" } else { "logo_black" }) { c.image(&i, None, r.mid(13.5 * i.w as f32 / i.h as f32, 13.5), 0.0, None); } } B::App(n) => { word(c, n, 700, r.x + 10.0); } B::Menu(_, n) => { word(c, n, 500, r.x + 10.0); } B::Clock(n) => { let w = wide(n, 500); word(c, n, 500, r.cx() - w / 2.0); if new { c.fill(rect(r.x + 1.0, r.cy() - 3.0, 6.0, 6.0), 3.0, th.accent); } } B::Search => sym(c, "magnifying-glass", 17.0), B::Control => sym(c, "sliders-horizontal.fill", 18.0), B::Wifi(n) => sym(c, n, 18.0), B::Miria => crate::miria::glyph(c, r.mid(17.0, 17.0), self.now as f32, self.miria.pane.shown), B::Warn => sym(c, "warning", 17.0), B::Quiet => sym(c, "moon.fill", 16.0), B::Keys(n) => { let t = gfx::text(n, &st(11.5, 700), &Lay::default()); let w = (t.w + 10.0).max(22.0); let q = r.mid(w, 18.0); c.ring(q, 5.0, 1.4, ink.fade(0.85)); c.text(&t, q.cx() - t.w / 2.0, q.cy() - t.h / 2.0, ink); }
                    B::Petal(on, waits, far) => { let open = self.petal.pane.shown; let q = r.mid(18.0, 18.0).shift(0.0, if *far >= 0 { -2.0 } else { 0.0 }); c.symbol(if open { "flower-lotus.fill" } else { "flower-lotus" }, q, ink.fade(if *on { 1.0 } else { 0.42 })); if *far >= 0 { let b = rect(r.cx() - 9.0, r.bottom() - 4.5, 18.0, 2.5); c.fill(b, 1.25, ink.fade(0.22)); c.fill(rect(b.x, b.y, (b.w * *far as f32 / 100.0).max(2.5), b.h), 1.25, th.accent); } if *waits { c.fill(rect(q.right() - 4.5, q.y - 1.0, 7.0, 7.0), 3.5, th.accent); } }
                    B::Rec(n) => { let q = rect(r.x + 2.0, r.y + 2.0, r.w - 4.0, r.h - 4.0); c.fill(q, q.h / 2.0, th.tone(Tone::Red)); let p = if n.ends_with(['1', '3', '5', '7', '9']) { 0.45 } else { 1.0 }; c.fill(rect(q.x + 9.0, q.cy() - 3.5, 7.0, 7.0), 3.5, white(p)); word(c, n, 600, q.x + 21.0); }
                    B::Live(n, on) => { let q = rect(r.x + 3.0, r.y + 1.0, r.w - 6.0, r.h - 2.0); c.fill(q, q.h / 2.0, ink.fade(0.10)); let m = q.x + 10.0; if *on { for j in 0..3 { let t = self.now as f32 * 1.0 + j as f32 * 0.37; let h = 4.0 + 7.0 * sysanim::curve::pulse(t, 0.7 + 0.13 * j as f32); c.fill(rect(m + 4.0 * j as f32, q.cy() - h / 2.0, 2.5, h), 1.25, th.accent); } } else { c.symbol("pause.fill", rect(m, q.cy() - 6.0, 12.0, 12.0), th.accent); } word(c, n, 500, m + 18.0); }
                    B::Battery(p, chg) => if self.conf.bar_percent { full_cell(c, r.x + 10.0, r.cy(), *p, *chg, self.host.sys.saver, &th); } else { cell(c, r.x + 10.0, r.cy(), *p, *chg, self.host.sys.saver, &th); }
                } }
        });
    }
}
/// The battery as it is drawn in the bar and on the locked screen: how full it is, and why it has this colour.
pub const CELL: [f32; 2] = [26.0, 12.0];
pub fn cell(c: &mut Rec, x: f32, cy: f32, p: i32, charges: bool, saver: bool, th: &Theme) {
    let ink = th.tone(Tone::Text); let q = rect(x, cy - 6.0, 23.0, 12.0); c.ring(q, 4.0, 1.2, ink.fade(0.55)); c.fill(rect(q.right() + 1.3, q.cy() - 2.0, 1.7, 4.0), 0.8, ink.fade(0.55)); let k = (p as f32 / 100.0).clamp(0.04, 1.0);
    let col = if charges { th.tone(Tone::Green) } else if saver { th.tone(Tone::Yellow) } else if p <= 15 { th.tone(Tone::Red) } else { ink }; c.fill(rect(q.x + 2.0, q.y + 2.0, (q.w - 4.0) * k, q.h - 4.0), 2.2, col); if charges { c.symbol("lightning.fill", q.mid(10.0, 10.0), ink); }
}
/// How wide the battery with its number is.
pub fn full(charges: bool) -> f32 { if charges { 35.7 } else { 29.7 } }
/// The battery with the number cut out of it: what lies behind is seen through the digits. What is used up is pale, and so is the small tip.
pub fn full_cell(c: &mut Rec, x: f32, cy: f32, p: i32, charges: bool, saver: bool, th: &Theme) {
    let ink = th.tone(Tone::Text); let n = p.clamp(0, 100).to_string(); let k = p.clamp(0, 100) as f32 / 100.0; let b = rect(x, cy - 7.0, full(charges) - 2.7, 14.0); let on = if charges { th.tone(Tone::Green) } else if p <= 15 { th.tone(Tone::Red) } else if saver { th.tone(Tone::Yellow) } else { ink }; let low = ink.fade(0.45);
    let to = b.x + if k > 0.995 { b.w } else { (b.w * k).clamp(3.0, b.w - 1.5) }; for (r, q) in [(rect(b.x - 1.0, b.y - 1.0, to - b.x + 1.0, b.h + 2.0), on), (rect(to, b.y - 1.0, b.right() + 1.0 - to, b.h + 2.0), low)] { c.with(|c| { c.clip(r); c.hollow(&n, if charges { "lightning.fill" } else { "" }, 12.6, b, 4.5, q); }); }
    let (nx, m, h, w) = (b.right() + 1.0, b.cy(), 2.4, 1.7); let mut t = gfx::Path::new(); t.go(nx, m - h).cubic(nx + w * 0.75, m - h * 0.85, nx + w, m - h * 0.45, nx + w, m).cubic(nx + w, m + h * 0.45, nx + w * 0.75, m + h * 0.85, nx, m + h).close(); c.path(&t, &gfx::Xf::ONE, low);
}
pub fn wifi_sym(s: &crate::host::Sys) -> &'static str { if s.cable && s.net.is_empty() { "network" } else if !s.wifi { "wifi-slash" } else if !s.joining.is_empty() { "wifi-medium" } else if s.net.is_empty() { "wifi-none" } else if s.signal > 60 { "wifi-high" } else if s.signal > 30 { "wifi-medium" } else { "wifi-low" } }
#[cfg(test)]
mod tests {
    use super::B; use crate::board::{Board, In}; use crate::conf::Conf;
    /// What is open: the windows of the signs, by the letter of the sign.
    fn open(b: &Board) -> String { let mut s = String::new(); if b.menu.any() && matches!(b.bar.open.map(|i| &b.bar.items[i].0), Some(B::Battery(..))) { s.push('b'); } else if b.menu.any() { s.push('?'); } if b.control.shown { s.push(if b.bar.net && b.page == 1 { 'n' } else { 'c' }); } if b.spot.pane.shown { s.push('s'); } if b.miria.pane.shown { s.push('m'); } if b.petal.pane.shown { s.push('p'); } if b.notes.pane.shown { s.push('t'); } s }
    fn press(b: &mut Board, k: char) {
        let r = b.bar.items.iter().find(|(i, _)| match i { B::Wifi(_) => k == 'n', B::Battery(..) => k == 'b', B::Search => k == 's', B::Miria => k == 'm', B::Petal(..) => k == 'p', B::Control => k == 'c', B::Clock(_) => k == 't', _ => false }).unwrap().1;
        b.input(In::Move(r.cx(), r.cy())); b.input(In::Button(0, true)); b.input(In::Button(0, false)); for _ in 0..40 { b.tick(1.0 / 60.0); }
    }
    #[test] fn one_window_at_a_time() {
        let mut b = Board::new(1440, 900, 1.0, Conf { done: true, ..Default::default() }, true); b.setup = None; for _ in 0..30 { b.tick(1.0 / 60.0); } assert_eq!(open(&b), "");
        for a in "nbsmcpt".chars() { for z in "nbsmcpt".chars().filter(|z| *z != a) { press(&mut b, a); assert_eq!(open(&b), a.to_string(), "{a}"); press(&mut b, z); assert_eq!(open(&b), z.to_string(), "{a} then {z}"); press(&mut b, z); assert_eq!(open(&b), "", "{a} then {z} twice"); } }
    }
}
