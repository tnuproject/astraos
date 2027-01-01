//! What comes when an icon is held: what the app does most, and what can be done with the app itself. The card grows out of the
//! icon on a spring; whoever goes on pulling takes the icon along instead.
use crate::home::At;
use crate::host::App;
use crate::pic::*;
use gfx::{hex, rect, white, Align, Rec, Rect};
use sysanim::{Anim, Spring};
use tongue::t;

#[derive(Clone, PartialEq, Debug)]
pub struct Line { pub name: String, /// a symbol, or a picture of its own ("quick.1")
    pub sym: String, /// what is to be done, and with what
    pub go: (String, String), pub red: bool }
pub struct Quick { pub at: At, pub id: String, pub lines: Vec<Line>, k: Anim, /// how many of them are the app's own
    own: usize, pub on: Option<usize>, /// the card is a drop that the icon lets go of
    drop: Option<ui::Liquid> }
/// The words that apps of the system are opened with (`on open` in their sources).
const OURS: &[(&str, &str, &str, &str)] = &[
    ("camera", "Take a photo", "camera.fill", "photo"), ("camera", "Record a video", "video-camera.fill", "film"), ("clock", "Timer", "timer.fill", "timers"), ("clock", "Alarms", "alarm.fill", "alarms"),
    ("notes", "New Note", "note-pencil.fill", "new"), ("calendar", "New Event", "calendar-plus.fill", "new"), ("contacts", "New Contact", "user-plus.fill", "new"), ("reminders", "New Reminder", "plus.bold", "new"),
    ("email", "New message", "note-pencil.fill", "mailto:"), ("voice", "Record", "microphone.fill", "new"),
];
const PAGES: &[(&str, &str, &str)] = &[("Wi-Fi", "wifi-high.bold", "x>wifi"), ("Bluetooth", "bluetooth.bold", "x>bt"), ("Battery", "battery-full.fill", "x>battery")];
const ROW: f32 = 48.0; const RAD: f32 = 26.0;
impl Quick {
    pub fn new(at: At, a: &App) -> Quick {
        let l = |n: &str, s: &str, w: &str, x: String, red: bool| Line { name: t(n), sym: s.into(), go: (w.into(), x), red }; let mut v: Vec<Line> = OURS.iter().filter(|o| o.0 == a.id).map(|o| l(o.1, o.2, "word", format!("{} {}", a.id, o.3), false)).collect(); if a.id == "settings" { v.extend(PAGES.iter().map(|p| l(p.0, p.1, "page", p.2.into(), false))); }
        let own = v.len(); if !matches!(a.id.as_str(), "settings" | "market") { v.push(l("App information", "info.bold", "info", a.id.clone(), false)); } v.push(l("Edit home screen", "squares-four.bold", "edit", String::new(), false)); if !a.system { v.push(l("Uninstall", "trash.bold", "gone", a.id.clone(), true)); }
        let mut k = Anim::at(0.0).with(Spring::new(0.42, 0.72)).eps(0.001); k.set(1.0); Quick { at, id: a.id.clone(), lines: v, k, own, on: None, drop: None }
    }
    /// What the app itself offers (its own words, in its own language).
    pub fn more(&mut self, id: &str, v: &[(String, String, String)]) { if self.id != id || self.own > 0 { return; } let l: Vec<Line> = v.iter().take(4).map(|x| Line { name: x.0.clone(), sym: x.1.clone(), go: ("short".into(), x.2.clone()), red: false }).collect(); self.own = l.len(); self.lines.splice(0..0, l); }
    pub fn shut(&mut self) { if let Some(d) = &mut self.drop { d.shut(); } self.on = None; self.k.set_with(0.0, Spring::new(0.26, 1.0)); }
    pub fn there(&self) -> bool { self.k.goal() > 0.5 }
    pub fn over(&self) -> bool { !self.there() && self.k.val() < 0.004 && self.drop.as_ref().is_none_or(|d| d.over()) }
    pub fn tick(&mut self, dt: f32) -> bool { self.k.tick(dt) | self.drop.as_mut().is_some_and(|d| d.tick(dt)) }
    /// It is to lie here, next to this icon.
    pub fn lay(&mut self, r: Rect, icon: Rect) { match &mut self.drop { Some(d) => d.aim(r), None => self.drop = Some(ui::Liquid::new(icon.zoom(0.8), r, RAD)) } }
    pub fn much(&self) -> f32 { self.k.val() }
    fn high(&self) -> f32 { self.lines.len() as f32 * ROW + 12.0 + if self.own > 0 { 8.0 } else { 0.0 } }
    /// As wide as its longest line.
    fn wide(&self, w: f32) -> f32 { self.lines.iter().map(|l| gfx::text(&l.name, &gfx::Style::new(16.5, 500), &gfx::Lay { width: 400.0, align: Align::Start, lines: 1 }).w + 80.0).fold(240.0, f32::max).min(w - 40.0) }
    /// Below the icon if there is room, else above it; never over an edge.
    pub fn card(&self, icon: Rect, w: f32, h: f32) -> Rect { let k = self.high(); let wide = self.wide(w); let x = (if icon.cx() < w / 2.0 { icon.x } else { icon.right() - wide }).clamp(14.0, w - wide - 14.0); let below = icon.bottom() + if self.at.0 == crate::home::DOCK { 12.0 } else { 30.0 }; rect(x, if below + k < h - 30.0 { below } else { (icon.y - 12.0 - k).max(54.0) }, wide, k) }
    fn row(&self, i: usize, r: Rect) -> Rect { rect(r.x, r.y + 6.0 + i as f32 * ROW + if self.own > 0 && i >= self.own { 8.0 } else { 0.0 }, r.w, ROW) }
    pub fn hit(&self, r: Rect, x: f32, y: f32) -> Option<usize> { (0..self.lines.len()).find(|i| self.row(*i, r).has(x, y)) }
    pub fn draw(&self, c: &mut Rec, r: Rect, icon: Rect) {
        if self.drop.as_ref().is_some_and(|d| d.pour(c, look(true), [0.35, 18.0, 14.0], 0.26, &mut |c| self.lines_(c, r))) { return; }
        let k = self.k.val(); if k < 0.004 { return; } c.with(|c| { c.fade(ramp(k, 0.05, 0.6)); c.zoom(0.55 + 0.45 * k, icon.cx().clamp(r.x + 20.0, r.right() - 20.0), if r.y > icon.y { r.y } else { r.bottom() }); c.shadow(r, RAD, 36.0, 14.0, gfx::black(0.35), true); glass(c, r, RAD, true); self.lines_(c, r); });
    }
    fn lines_(&self, c: &mut Rec, r: Rect) { c.with(|c| {
            for (i, l) in self.lines.iter().enumerate() { let q = self.row(i, r); if self.on == Some(i) { c.fill(q.inset2(6.0, 1.0), 18.0, white(0.16)); } let ink = if l.red { hex(0xff6961) } else { white(1.0) }; word(c, &l.name, 16.5, 500, Align::Start, rect(q.x + 18.0, q.cy() - 11.5, q.w - 66.0, 23.0), ink); let at = rect(q.right() - 40.0, q.cy() - 11.0, 22.0, 22.0); if l.sym.starts_with("quick.") { icon_(c, &l.sym, at); } else { c.symbol(&l.sym, at, ink); } if i + 1 < self.lines.len() && i + 1 != self.own { c.fill(rect(q.x + 18.0, q.bottom() - 0.5, q.w - 18.0, 0.7), 0.0, white(0.12)); } }
            if self.own > 0 { c.fill(rect(r.x, self.row(self.own, r).y - 8.0, r.w, 8.0), 0.0, gfx::black(0.22)); }
        });
    }
}
fn icon_(c: &mut Rec, name: &str, r: Rect) { if let Some(p) = gfx::assets::picture(name) { c.image(&p, None, r, 0.0, None); } else { c.symbol("arrow-square-out.bold", r, white(1.0)); } }
