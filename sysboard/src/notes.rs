//! Notices: they come in at the right, can be pushed away, and wait in the
//! notification centre.
use crate::board::*;
use crate::lang::{self, t, tf};
use crate::pane::{Acts, Pane};
use gfx::{black, hex, rect, white, Rec};
use sysanim::{Anim, Spring};
use ui::*; use ui::kit::pane::{button, button_with};
use wire::Note;

pub struct Entry { pub id: u64, pub app: String, pub client: Option<u32>, pub n: Note, pub at: lang::Time, pub when: f64, /// how far it is
    pub bar: Option<f32> }
pub struct Toast { pub id: u64, pub pane: Pane, pub left: f32, y: Anim, dx: Anim, h: f32 }
pub struct Notes { pub pane: Pane, pub toasts: Vec<Toast>, pub list: Vec<Entry>, ids: u64, /// up to which of them everything, and what came with one app, was seen
    upto: u64, read: std::collections::HashMap<String, u64>, pub month: i32, pub open: Vec<String>, grab: Option<(u64, f32, f32)>, planned: Option<bool>, speed: sysanim::Speed, held: f32, theme: Theme, now: f64, w: f32 }
const W: f32 = 352.0;
/// The sign of an announcement: it is shown whole, and for longer.
pub const WORD: &str = "megaphone.fill";

pub fn round_icon(n: &Note, icon: &str, z: f32) -> View { if !n.image.is_empty() { cover(n.image.clone()).size(z, z).round(z / 2.0) } else if !n.symbol.is_empty() { pile().size(z, z).round(z / 2.0).bg(Fill::Down(hex(0xff4aa6).into(), hex(0xc8007a).into())).add(symbol(n.symbol.clone(), z * 0.52).col(white(1.0))) } else { app_icon(icon, z) } }
/// The face of a person carries the icon of the app it came with.
fn badged(n: &Note, icon: &str, app: &str) -> View { let v = round_icon(n, icon, 38.0); if n.image.is_empty() || !app.starts_with("phone:") && app != crate::chat::APP { return v; } pile().size(42.0, 40.0).add(v.at(0.0, 0.0)).add(app_icon(icon, 19.0).at(1.0, 1.0)) }
fn ago(now: f64, w: f64) -> String { let m = ((now - w) / 60.0) as i64; if m < 1 { t("now") } else if m < 60 { tf("{} min", &m.to_string()) } else { tf("{} h", &(m / 60).to_string()) } }
fn body(e: &Entry, icon: &str, name: &str, now: f64, a: &mut Acts, toast: bool, reply: Option<&str>) -> View {
    let mut txt = column().gap(1.0).align(Side::Fill).fill_w().add(row().gap(6.0).fill_w().add(text(if e.n.title.is_empty() { name.to_string() } else { e.n.title.clone() }, 13.5).weight(600).lines(if e.n.symbol == WORD { 2 } else { 1 }).fill_w()).add(text(ago(now, e.when), 11.0).col(Tone::Text3).lines(1))); if !e.n.text.is_empty() { txt = txt.add(text(e.n.text.clone(), 12.5).col(Tone::Text2).lines(if e.n.symbol == WORD { if toast { 6 } else { 12 } } else if toast { 3 } else { 4 }).lead(1.35)); } if let Some(b) = e.bar { txt = txt.add(space(4.0)).add(progress(Some(b)).fill_w()); }
    let mut c = column().gap(9.0).align(Side::Fill).fill_w().add(row().gap(12.0).align(Side::Center).fill_w().add(badged(&e.n, icon, &e.app)).add(txt));
    if let Some(r) = reply { let id = e.id; let mut f = field(r.to_string(), t("Reply"), a.text_of(&id.to_string(), |k, s| Msg::Near(crate::near::N::Write(k, s)))).fill_w().focus(); if let Kind::Field { done, .. } = &mut f.kind { *done = a.on(Msg::Near(crate::near::N::Send(id))); } return c.add(row().gap(8.0).pad4(50.0, 0.0, 0.0, 0.0).fill_w().key("reply").add(f).add(button_with("paper-plane-right.fill", "", Look::Main, a.on(Msg::Near(crate::near::N::Send(id)))))); }
    // (half of the width each; a long word takes what it needs)
    let long = e.n.buttons.iter().map(|b| b.title.chars().count()).max().filter(|n| *n > 10 && e.n.buttons.len() > 1).unwrap_or(0);
    if !e.n.buttons.is_empty() { c = c.add(row().gap(8.0).pad4(50.0, 0.0, 0.0, 0.0).fill_w().kids(e.n.buttons.iter().map(|b| { let k = button(&b.title, if b.on { Look::Main } else { Look::Soft }, a.on(Msg::NoteDo(e.id, b.act))); if b.title.chars().count() == long { k } else { k.fill_w() } }))); } c
}
impl Notes {
    pub fn new(t: Theme) -> Notes { Notes { pane: Pane::new(t).slide(W + 40.0, 0.0).spring(Spring::new(0.44, 0.84)), toasts: vec![], list: vec![], ids: 0, upto: 0, read: Default::default(), month: 0, open: vec![], grab: None, planned: None, speed: Default::default(), held: 0.0, theme: t, now: 0.0, w: 0.0 } }
    /// How many there are of an app that nobody has looked at; "": of all.
    pub fn unread(&self, app: &str) -> usize { self.list.iter().filter(|e| (app.is_empty() || e.app == app) && e.id > self.upto && self.read.get(&e.app).is_none_or(|r| e.id > *r)).count() }
    pub fn read(&mut self, app: &str) { if self.list.iter().any(|e| e.app == app) { self.read.insert(app.into(), self.ids); } }
    pub fn seen(&mut self) { self.upto = self.ids; self.month = 0; for i in &mut self.toasts { if i.id != crate::near::CALL { i.left = 0.0; } } }
    /// Not now: something else is there.
    pub fn hush(&mut self) { for t in &mut self.toasts { if t.id != crate::near::CALL { t.left = 0.0; } } }
    /// One that stays until it is sent away.
    pub fn sticky(&mut self, id: u64, th: Theme, w: f32) { self.w = w; self.theme = th; if let Some(t) = self.toasts.iter_mut().find(|t| t.id == id) { t.left = 1e9; t.pane.show(true); return; } let mut p = Pane::new(th).slide(W + 40.0, 0.0).spring(Spring::new(0.5, 0.72)); p.show(true); self.toasts.insert(0, Toast { id, pane: p, left: 1e9, y: Anim::at(crate::bar::H + 10.0).with(Spring::new(0.42, 0.76)), dx: Anim::at(0.0).with(Spring::new(0.4, 0.75)), h: 74.0 }); }
    /// Somebody writes in one of them.
    pub fn writes(&mut self) -> Option<&mut Toast> { for t in &mut self.toasts { if t.pane.shown && t.pane.ui.writes() { return Some(t); } } None }
    pub fn close(&mut self, id: u64) { self.list.retain(|e| e.id != id); for t in &mut self.toasts { if t.id == id { t.left = 0.0; } } }
    pub fn clear(&mut self) { self.list.clear(); }
    pub fn group(&mut self, a: &str) { if let Some(i) = self.open.iter().position(|x| x == a) { self.open.remove(i); } else { self.open.push(a.into()); } }
    pub fn hold(&mut self) { self.held = 0.25; }
    pub fn grab(&mut self, x: f32, y: f32) { if let Some(t) = self.toasts.iter().find(|t| t.pane.has(x, y)) { self.speed.reset(); self.grab = Some((t.id, x, t.dx.val())); } }
    pub fn drag(&mut self, x: f32, y: f32) { let now = self.now as f32; if let Some((id, x0, d0)) = self.grab { self.speed.add(now, x, y); if let Some(t) = self.toasts.iter_mut().find(|t| t.id == id) { let d = d0 + x - x0; let d = if d < 0.0 { d / (1.0 - d / 30.0) } else { d }; if d.abs() > 4.0 { t.pane.ui.down(-9.0, -9.0, 9, false); } t.dx.snap(d); } } self.held = 0.25; }
    pub fn release(&mut self, _x: f32) { let now = self.now as f32; if let Some((id, _, _)) = self.grab.take() { let v = self.speed.get(now)[0]; if let Some(t) = self.toasts.iter_mut().find(|t| t.id == id) { if t.dx.val() > 90.0 || v > 700.0 && t.dx.val() > 8.0 { t.left = -1.0; t.dx.kick(v.max(400.0)); t.dx.set(W + 60.0); } else { t.dx.set(0.0); } } } }
    /// Time that nobody saw. What has run out is sent away by the next picture.
    pub fn pass(&mut self, dt: f32) { self.now += dt as f64; if self.held <= 0.0 { for t in &mut self.toasts { if t.left > 0.0 { t.left = (t.left - dt).max(1e-4); } } } self.held = (self.held - dt).max(0.0); }
    pub fn tick(&mut self, dt: f32) -> bool {
        self.now += dt as f64; self.held = (self.held - dt).max(0.0); let mut go = self.pane.tick(dt); let mut y = crate::bar::H + 10.0; let held = self.held > 0.0;
        for t in &mut self.toasts { if t.left > 0.0 { if !held { t.left -= dt; } ui::later(t.left.max(self.held)); } if t.left <= 0.0 && t.pane.shown { t.pane.show(false); go = true; } if t.pane.shown { if t.id == crate::near::CALL && t.dx.goal() < 0.0 { t.y.set(crate::bar::H + 10.0); } else { t.y.set(y); y += t.h + 10.0; } } go |= t.y.tick(dt) | t.dx.tick(dt) | t.pane.tick(dt); t.pane.r.y = t.y.val(); t.pane.r.x = self.w - W - 12.0 + t.dx.val(); go |= t.left > 0.0 && t.left < 0.02; }
        let n = self.toasts.len(); self.toasts.retain(|t| t.pane.there()); go || n != self.toasts.len()
    }
}
impl Board {
    pub fn habits(&self) { ui::edit::habits(ui::edit::Habits { list: self.conf.swaps.clone(), dots: self.conf.dots, caps: self.conf.caps }); }
    /// Is it the time for which "Do not disturb" was planned? The days are those on which it begins.
    fn quiet_now(&self) -> bool { let c = &self.conf; let (t, w) = (self.time.h * 60 + self.time.m, self.time.wday % 7); let (a, b) = (c.quiet_from, c.quiet_to); if !c.quiet_plan || a == b { false } else if a < b { t >= a && t < b && c.quiet_days[w] } else { t >= a && c.quiet_days[w] || t < b && c.quiet_days[(w + 6) % 7] } }
    /// Turn it on and off by the clock. Whoever turns it by hand is right until the next time.
    pub fn quiet_look(&mut self, new: bool) {
        if self.setup.is_some() { return; } let on = self.quiet_now(); let was = self.notes.planned.replace(on); let mut to = None; if on && (new || was != Some(true)) && !self.conf.focus { to = Some(true); } else if !on && self.conf.quiet_auto { to = Some(false); }
        let u = self.conf.quiet_until; if u > 0.0 && std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).is_ok_and(|n| n.as_secs_f64() >= u) { to = Some(on); }
        if let Some(to) = to { self.conf.focus = to; self.conf.quiet_auto = to; self.conf.quiet_until = 0.0; self.conf.save(); self.stale = true; self.dirty = true; }
    }
    /// For so many minutes; 0: until tomorrow morning.
    pub fn quiet_for(&mut self, m: u32) { let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |n| n.as_secs_f64()); let t = &self.time; self.conf.focus = true; self.conf.quiet_auto = false; self.conf.quiet_until = if m > 0 { n + m as f64 * 60.0 } else { crate::lang::secs(t.y, t.mon as i32, t.day as i32 + (t.h >= 5) as i32, 7, 0, 0) }; self.conf.save(); self.stale = true; self.dirty = true; }
    pub fn add_note(&mut self, client: Option<u32>, app: &str, n: Note) {
        self.notes.w = self.w; self.notes.theme = self.theme; let quiet = n.quiet || self.conf.focus && !self.conf.loud_apps.iter().any(|a| a == app) || self.conf.quiet_apps.iter().any(|a| a == app) || self.setup.is_some(); if n.id != 0 { let old: Vec<u64> = self.notes.list.iter().filter(|e| e.app == app && e.n.id == n.id).map(|e| e.id).collect(); for o in old { self.notes.close(o); } }
        self.usage_note(app); self.notes.ids += 1; let id = self.notes.ids; let left = if n.symbol == WORD { 14.0 } else { 5.5 }; self.notes.list.insert(0, Entry { id, app: app.into(), client, n, at: self.time, when: self.now, bar: None }); self.notes.list.truncate(120); if self.notes.pane.shown { self.notes.upto = id; } self.stale = true; if quiet || self.notes.pane.shown { return; } if self.lock.on { return; }
        let mut p = Pane::new(self.theme).slide(W + 40.0, 0.0).spring(Spring::new(0.5, 0.72)); p.show(true); let y = crate::bar::H + 10.0; self.notes.toasts.insert(0, Toast { id, pane: p, left, y: Anim::at(y).with(Spring::new(0.42, 0.76)), dx: Anim::at(0.0).with(Spring::new(0.4, 0.75)), h: 70.0 }); if self.notes.toasts.len() > 4 { if let Some(t) = self.notes.toasts.iter_mut().rev().find(|t| t.pane.shown) { t.left = 0.0; } }
        self.eyes_flash(); if self.conf.sound_ui { crate::sound::play("note"); }
    }
    /// Tell programs of others which of their notes the person has put away.
    pub fn notes_told(&self, f: impl Fn(&Entry) -> bool) { for e in self.notes.list.iter().filter(|e| e.n.id >= crate::portal::BASE && f(e)) { crate::portal::closed(e.n.id, 2); } }
    pub fn note_tap(&mut self, id: u64, act: u32) {
        if self.near_tap(id, act) { return; } let Some(e) = self.notes.list.iter().find(|e| e.id == id) else { return }; let (c, app, a) = (e.client, e.app.clone(), if act == 0 { e.n.tap } else { act }); if e.n.id >= crate::portal::BASE { crate::portal::pressed(e.n.id, a); } if let Some(c) = c { if a != 0 { self.clients.send(c, &wire::ToApp::Command { act: a }); } } if act == 0 && app != "astra" { self.close_panels(); self.open_app(&app); } if app == "astra" && self.said_note(a) {} self.notes.close(id);
    }
    fn said_note(&mut self, a: u32) -> bool { self.chore_do(a) }
    pub fn toast_views(&mut self) {
        let now = self.now; let theme = self.theme; let mut hs = vec![]; for i in 0..self.notes.toasts.len() { let id = self.notes.toasts[i].id; if !self.notes.toasts[i].pane.shown { continue; } if id == crate::near::CALL { let away = if self.control.shown || self.notes.pane.shown { -(W + 16.0) } else { 0.0 }; let i0 = &mut self.notes.toasts[i]; if i0.left > 0.0 && i0.dx.goal() != away { i0.dx.set(away); } let mut a = Acts::default(); if let Some(v) = self.call_view(&mut a) { let v = v.pad2(15.0, 14.0).round(26.0).glass(Glass::Menu).border(1.0, Tone::Line).shadow(34.0, 12.0, black(0.34)).w(W); let h = self.measure(&v, W); hs.push((i, v, a, h)); } else { self.notes.toasts[i].left = 0.0; } continue; } let Some(e) = self.notes.list.iter().find(|e| e.id == id) else { self.notes.toasts[i].left = 0.0; continue }; let mut a = Acts::default(); let v = body(e, &self.apps.icon(&e.app), &self.apps.name(&e.app), now, &mut a, true, self.near.reply.as_ref().filter(|r| r.0 == id).map(|r| r.1.as_str())); let tap = a.on(Msg::NoteTap(id)); let v = v.pad2(14.0, 13.0).round(24.0).glass(Glass::Menu).border(1.0, Tone::Line).shadow(34.0, 12.0, black(0.34)).w(W).tap(tap).press(0.98); let h = self.measure(&v, W); hs.push((i, v, a, h)); }
        for (i, v, a, h) in hs { let t = &mut self.notes.toasts[i]; let r = rect(if t.id == crate::near::CALL { t.pane.r.x.max(0.0) } else { t.pane.r.x.max(self.w - W - 12.0) }, t.y.val(), W, h); t.h = h; t.pane.ui.retheme(theme); t.pane.view(r, |o| { *o = a; v }); }
    }
    pub fn notes_view(&mut self) {
        let mut a = Acts::default(); let mut v: Vec<View> = vec![]; let now = self.now;
        if self.conf.miria { v.push(row().gap(10.0).fill_w().h(50.0).pad4(7.0, 0.0, 14.0, 0.0).round(25.0).glass(Glass::Panel).border(1.0, Tone::Line).press(0.98).light().key("ask").tap(a.on(Msg::Panel(P::Miria))).add(canvas(36.0, 36.0, crate::miria::orb(18.0, 18.0, 16.0, now as f32, 0.3))).add(text(t("Ask about the weather, music, files…"), 13.5).col(Tone::Text2).fits().fill_w()).add(symbol("microphone.fill", 18.0).col(Tone::Text2))); }
        let live = self.playing(); if let Some(l) = live { v.push(crate::control::player(&l, &mut a, true).pad(13.0).round(26.0).glass(Glass::Panel).border(1.0, Tone::Line).key("player")); }
        for (app, l) in self.clients.doing() { v.push(row().gap(11.0).fill_w().pad2(14.0, 13.0).round(24.0).glass(Glass::Panel).border(1.0, Tone::Line).press(0.98).key(("doing", app.clone())).trans(Trans::Zoom).tap(a.on(Msg::Open(app.clone()))).add(app_icon(&self.apps.icon(&app), 38.0)).add(column().gap(5.0).align(Side::Fill).fill_w().add(text(if l.sub.is_empty() { l.title.clone() } else { l.sub.clone() }, 13.5).weight(600).lines(1)).add(progress((l.of > 0.0).then(|| (l.at / l.of) as f32)).fill_w()))); }
        let mut apps: Vec<String> = vec![]; for e in &self.notes.list { if !apps.contains(&e.app) { apps.push(e.app.clone()); } }
        if apps.is_empty() { v.push(row().gap(9.0).pad2(16.0, 13.0).fill_w().round(24.0).glass(Glass::Panel).border(1.0, Tone::Line).key("none").add(symbol("check-circle", 20.0).col(Tone::Text2)).add(text(t("Nothing new"), 13.5).col(Tone::Text2))); } else { v.push(row().fill_w().pad4(8.0, 0.0, 2.0, 0.0).key("nh").add(text(t("Notifications"), 15.0).weight(600).col(white(0.95))).add(gap()).add(row().pad2(12.0, 5.0).round(13.0).glass(Glass::Panel).press(0.92).tap(a.on(Msg::NoteClear)).add(text(t("Clear"), 12.0).weight(600)))); }
        for app in apps { let es: Vec<&Entry> = self.notes.list.iter().filter(|e| e.app == app).collect(); let all = self.notes.open.contains(&app) || es.len() == 1; let (icon, name) = (self.apps.icon(&app), self.apps.name(&app));
            for (i, e) in es.iter().enumerate().take(if all { 12 } else { 1 }) { let mut b = body(e, &icon, &name, now, &mut a, false, self.near.reply.as_ref().filter(|r| r.0 == e.id).map(|r| r.1.as_str())); if !all { b = b.add(row().gap(5.0).pad4(50.0, 0.0, 0.0, 0.0).add(text(tf("{} more", &(es.len() - 1).to_string()), 11.5).weight(600).col(Tone::Text3)).add(symbol("caret-down.bold", 9.0).col(Tone::Text3))); } let tap = if all { Msg::NoteTap(e.id) } else { Msg::NoteGroup(app.clone()) }; let cx = vec![item(&t("Dismiss"), a.on(Msg::NoteClose(e.id))).sym("x"), item(&tf("Silence {}", &name), a.on(Msg::Conf("quiet".into(), app.clone().into()))).sym("bell-slash")]; v.push(b.pad2(14.0, 13.0).round(24.0).glass(Glass::Panel).border(1.0, Tone::Line).fill_w().press(0.98).light().tap(a.on(tap)).ctx(cx).key(("note", e.id)).enter(Trans::Zoom).exit(Trans::Right).wait(0.02 * i as f32)); }
            if all && es.len() > 1 { v.push(row().fill_w().spread(Spread::Center).key(("less", &app)).add(row().gap(5.0).pad2(12.0, 5.0).round(13.0).glass(Glass::Panel).press(0.92).tap(a.on(Msg::NoteGroup(app.clone()))).add(text(t("Show less"), 12.0).weight(600)))); } }
        v.push(crate::widgets::month(&self.time, self.notes.month, &mut a).pad(16.0).round(26.0).glass(Glass::Panel).border(1.0, Tone::Line).fill_w().key("month")); v.push(crate::widgets::weather(&crate::sky::now(), true).fill_w().key("sky"));
        let v = scroll(column().gap(10.0).align(Side::Fill).fill_w().pad4(12.0, 8.0, 12.0, 14.0).kids(v)).fill(); let r = rect(self.w - W - 24.0, crate::bar::H, W + 24.0, self.h - crate::bar::H); self.notes.pane.view(r, |o| { *o = a; v });
    }
}

/// Loudness and light, shown for a moment while they change.
pub struct Osd { a: Anim, v: Anim, sym: String, left: f32 }
impl Osd {
    pub fn new() -> Osd { Osd { a: Anim::at(0.0).with(Spring::new(0.36, 0.7)), v: Anim::at(0.0).with(Spring::new(0.26, 0.8)), sym: String::new(), left: 0.0 } }
    pub fn show(&mut self, s: &str, v: f32) { if self.a.val() < 0.05 { self.v.snap(v); } self.sym = s.into(); self.v.set(v); self.a.set_with(1.0, Spring::new(0.36, 0.7)); self.left = 1.5; }
    pub fn pass(&mut self, dt: f32) { if self.left > 0.0 { self.left = (self.left - dt).max(1e-4); } }
    pub fn tick(&mut self, dt: f32) -> bool { if self.left > 0.0 { self.left -= dt; ui::later(self.left); if self.left <= 0.0 { self.a.set_with(0.0, Spring::new(0.3, 1.0)); } } self.a.tick(dt) | self.v.tick(dt) }
    pub fn draw(&self, c: &mut Rec, th: Theme, w: f32) { let a = self.a.val(); if a < 0.004 { return; } let r = rect(w / 2.0 - 120.0, crate::bar::H + 14.0 - 60.0 * (1.0 - a), 240.0, 48.0); let f = c.fluid; c.fluid = self.a.moving; c.with(|c| { c.fade(a.clamp(0.0, 1.0)); c.glass(r, [24.0; 4], th.look(Glass::Panel)); c.shadow(r, 24.0, 26.0, 10.0, black(0.36), true); c.ring(r, 24.0, 1.0, th.rim()); let ink = th.tone(Tone::Text); c.symbol(&self.sym, rect(r.x + 16.0, r.cy() - 11.0, 22.0, 22.0), ink); let b = rect(r.x + 50.0, r.cy() - 4.0, 172.0, 8.0); c.fill(b, 4.0, ink.fade(0.16)); let v = self.v.val().clamp(0.0, 1.0); if v > 0.0 { c.fill(rect(b.x, b.y, (b.w * v).max(8.0), b.h), 4.0, ink); } }); c.fluid = f; }
}
#[cfg(test)]
mod tests {
    #[test] fn a_message_goes_away_while_nobody_moves() {
        let mut b = crate::board::Board::new(1440, 900, 1.0, crate::conf::Conf::default(), true); b.setup = None; b.notify_own("info.fill", "One", "two"); b.osd.show("sun.fill", 0.5);
        for _ in 0..90 { b.tick(1.0 / 60.0); } assert!(b.notes.toasts.iter().any(|t| t.pane.shown)); ui::soon(); b.notes.tick(1.0 / 60.0); let s = ui::soon(); assert!(s > 0.5 && s < 10.0, "{s}");
        b.pass(s + 0.1); for _ in 0..120 { b.tick(1.0 / 60.0); } assert!(b.notes.toasts.is_empty()); assert!(b.osd.left <= 0.0 && b.osd.a.val() < 0.01); assert_eq!(b.notes.list.len(), 1);
    }
}
#[cfg(test)]
mod quiet {
    use crate::board::Board;
    #[test] fn by_the_clock() {
        let mut b = Board::new(1440, 900, 1.0, crate::conf::Conf { done: true, ..Default::default() }, true); b.setup = None; b.conf.quiet_plan = true; let at = |b: &mut Board, w: usize, h: u32| { b.time.wday = w; b.time.h = h; b.time.m = 0; b.quiet_look(false); b.conf.focus };
        assert!(!at(&mut b, 1, 12)); assert!(at(&mut b, 1, 22)); assert!(at(&mut b, 2, 3)); assert!(!at(&mut b, 2, 7)); assert!(at(&mut b, 2, 23)); b.conf.focus = false; b.apply("focus"); assert!(!at(&mut b, 3, 1)); assert!(!at(&mut b, 3, 9)); assert!(at(&mut b, 3, 22)); assert!(!at(&mut b, 4, 8));
        b.conf.quiet_days[5] = false; assert!(!at(&mut b, 5, 23)); assert!(!at(&mut b, 6, 3)); assert!(at(&mut b, 6, 23)); b.conf.focus = true; b.apply("focus"); assert!(at(&mut b, 0, 9)); b.quiet_for(60); assert!(b.conf.quiet_until > 0.0 && at(&mut b, 0, 10)); b.conf.quiet_until = 1.0; assert!(!at(&mut b, 0, 11));
    }
}
