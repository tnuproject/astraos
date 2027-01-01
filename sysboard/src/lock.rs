//! The locked screen, which is also where one signs in.
use crate::board::*;
use crate::lang::{self, t, tf};
use crate::pane::{Acts, Pane};
use gfx::{black, rect, white, Rec};
use sysanim::{Anim, Spring};
use ui::*; use ui::kit::pane::avatar;

#[derive(Clone, Debug, PartialEq)]
pub enum L { Text(String), Go, Wake, Caps, Keys }
pub struct Lock { pub pane: Pane, pub on: bool, a: Anim, enter: Anim, shake: Anim, pub word: String, busy: bool, bad: bool, asks: bool, since: f32, tries: u32, big: bool }
impl Lock {
    pub fn caps(&mut self, on: bool) { if self.big != on { self.big = on; } }
    pub fn new(t: Theme) -> Lock { Lock { pane: Pane::new(t).spring(Spring::new(0.5, 1.0)), on: false, a: Anim::at(0.0).with(Spring::new(0.52, 0.94)), enter: Anim::at(0.0).with(Spring::new(0.46, 0.82)), shake: Anim::at(0.0).with(Spring::new(0.16, 0.16)), word: String::new(), busy: false, bad: false, asks: false, since: 0.0, tries: 0, big: false } }
    pub fn there(&self) -> bool { self.on || self.a.moving || self.a.val() > 0.0 }
    pub fn cover(&self) -> f32 { self.a.val() }
    pub fn pass(&mut self, dt: f32) { self.since += dt; }
    pub fn tick(&mut self, dt: f32) -> bool { self.since += dt; if self.asks && self.word.is_empty() && !self.busy && self.since > 25.0 { self.asks = false; } self.enter.set(self.asks as u8 as f32); self.a.tick(dt) | self.enter.tick(dt) | self.shake.tick(dt) | self.pane.tick(dt) }
}
impl Board {
    pub fn lock_now(&mut self) { if self.lock.on || self.setup.is_some() { return; } self.saver_end(); self.lock.on = true; self.lock.asks = false; self.lock.word.clear(); self.lock.bad = false; self.lock.a.set_with(1.0, Spring::new(0.5, 0.95)); self.lock.pane.ui.root = None; self.lock.pane.show(true); self.close_panels(); self.stale = true; }
    /// Straight from the start: nothing of the desktop is seen before.
    pub fn lock_at_start(&mut self) { self.lock_now(); self.lock.a.snap(1.0); self.lock.pane.open.snap(1.0); }
    pub fn lock_wake(&mut self) { self.lock.since = 0.0; if !self.lock.asks { self.lock.asks = true; self.stale = true; } }
    pub fn lock_do(&mut self, l: L) {
        self.lock.since = 0.0; match l { L::Text(s) => { self.lock.word = s; self.lock.bad = false; } L::Wake => self.lock_wake(), L::Caps => {} L::Keys => self.pen_next(), L::Go => { if self.lock.busy || self.lock.word.is_empty() { return; } let w = self.lock.word.clone(); self.lock.busy = true; let u = self.host.sys.user.clone(); let tx = self.host.tx.clone(); let demo = self.host.demo; self.host.job(move || { let r = if demo { std::thread::sleep(std::time::Duration::from_millis(300)); if w == "no" { Err("wrong".into()) } else { Ok(true.into()) } } else { crate::host::root("check", serde_json::json!({ "user": u, "word": w })) }; let _ = tx.send((0, 2, r)); crate::wake(); }); } }
    }
    pub fn lock_answer(&mut self, ok: bool) {
        self.lock.busy = false; self.lock.word.clear(); self.stale = true; if ok { self.usage_opened(); self.lock.on = false; self.lock.tries = 0; self.lock.a.set_with(0.0, Spring::new(0.5, 1.0)); self.lock.pane.show(false); self.refocus(); if self.conf.sound_ui { crate::sound::play("done"); } } else { self.lock.bad = true; self.finger.said.clear(); self.lock.tries += 1; self.lock_no(); }
    }
    /// Not this one: a shake of the head.
    pub fn lock_no(&mut self) { self.lock.shake.kick(900.0); if self.conf.sound_ui { crate::sound::play("error"); } }
    pub fn lock_key(&mut self, k: &Key) { self.lock.since = 0.0; if k.name == "escape" { self.lock.asks = false; self.lock.word.clear(); self.lock.bad = false; self.stale = true; return; } let sleeps = !self.lock.asks; if sleeps { self.lock_wake(); self.lock_view(); } /* (Enter and Space only light the screen up; a letter is the first one of the password) */ if matches!(k.name.as_str(), "enter" | "return") && self.lock.word.is_empty() || sleeps && k.name == "space" { return; } self.lock.pane.ui.key(k); }
    pub fn lock_view(&mut self) {
        let mut a = Acts::default(); let w = |x: f32| white(x); let l = &self.lock; let tm = self.time; let n = self.notes.list.len(); let s = self.host.sys.clone();
        let big = (self.h * 0.155).clamp(90.0, 190.0); let clock = lang::face(&tm, self.conf.h24); let ask = l.asks;
        let top = column().gap(0.0).align(Side::Center).fill_w().add(symbol(if l.on { "lock-simple.fill" } else { "lock-simple-open.fill" }, 24.0).col(w(0.92))).add(space(10.0)).add(text(lang::long_day(&tm), 21.0).weight(600).col(w(0.94))).add(text(clock, big).face(self.conf.clock().0).weight(self.conf.clock().1).lead(1.06).track(-0.03).flow().col(Col::from(w(0.97))));
        let mut mid = column().gap(10.0).align(Side::Center).fill_w(); let live = self.playing(); if !ask { if n > 0 { mid = mid.add(row().gap(8.0).pad2(16.0, 9.0).round(20.0).glass(Glass::Thin).key("n").trans(Trans::Zoom).add(symbol("bell.fill", 15.0).col(w(0.95))).add(text(if n == 1 { t("One notification") } else { tf("{} notifications", &n.to_string()) }, 13.5).weight(600).col(w(0.95)))); } if let Some(x) = &live { mid = mid.add(crate::control::player(x, &mut a, true).pad(14.0).w(340.0).round(28.0).glass(Glass::Panel).border(1.0, Tone::Line).key("pl").trans(Trans::Zoom)); } if self.finger.ready { mid = mid.add(symbol("fingerprint.fill", 34.0).col(w(0.92)).key("fp").trans(Trans::Zoom)); } mid = mid.add(text(if self.finger.ready { t("Touch the fingerprint reader or press a key") } else { t("Press a key to unlock") }, 14.0).weight(500).col(w(0.72)).key("hint").trans(Trans::Fade)); }
        else { let mut f = field(l.word.clone(), t("Password"), a.text(|s| Msg::Lok(L::Text(s)))).fill_w().focus().key("pw"); if let Kind::Field { secret, bare, done, size, .. } = &mut f.kind { *secret = true; *bare = true; *size = 15.0; *done = 1; } let go = a.on(Msg::Lok(L::Go)); if let Kind::Field { done, .. } = &mut f.kind { *done = go; }
            let keys = a.on(Msg::Lok(L::Keys)); let many = self.conf.boards().len() > 1; let pill = row().gap(6.0).w(264.0).h(44.0).pad4(19.0, 0.0, 6.0, 0.0).round(22.0).glass(Glass::Thin).border(1.0, w(0.24)).add(f).add_if(many, || pile().w(30.0).h(22.0).round(6.0).bg(w(0.14)).press(0.88).tap(keys).key("kb").add(text(crate::places::sign(&self.conf.keys), 11.5).weight(700).col(w(0.95)))).add(if l.busy { pile().size(32.0, 32.0).add(ring(None, 18.0).col(w(0.95))).key("b") } else { pile().size(32.0, 32.0).round(16.0).bg(w(if l.word.is_empty() { 0.14 } else { 0.95 })).press(0.86).tap(go).key("g").add(symbol("arrow-right.bold", 16.0).col(if l.word.is_empty() { w(0.7) } else { black(0.85) })) });
            mid = mid.add(avatar(&self.face(), 104.0).border(2.0, w(0.35)).shadow(24.0, 8.0, black(0.3)).key("face").trans(Trans::Zoom)).add(text(s.full_name.clone(), 24.0).weight(600).col(w(1.0)).key("name").trans(Trans::Up)).add(pill.key("pill").trans(Trans::Up)).add(text(if l.bad { t("Incorrect password") } else if l.big { t("Caps Lock is on") } else if !self.finger.said.is_empty() { self.finger.said.clone() } else if self.finger.ready { t("or use your fingerprint") } else { " ".into() }, 13.0).weight(500).col(w(0.92)).key("bad")); }
        let k = |s: &str, tip: String, m: u32| column().gap(6.0).w(76.0).align(Side::Center).add(pile().size(46.0, 46.0).round(23.0).glass(Glass::Thin).press(0.88).light().tap(m).add(symbol(s, 20.0).col(w(0.97)))).add(text(tip, 12.0).weight(500).col(w(0.85))); let mut low = row().gap(6.0).key("low"); if ask { low = low.add(k("moon.fill", t("Sleep"), a.on(Msg::Power("sleep")))).add(k("arrow-clockwise.bold", t("Restart"), a.on(Msg::Power("restart")))).add(k("power.bold", t("Shut Down"), a.on(Msg::Power("off")))); low = low.trans(Trans::Up); }
        let v = pile().fill().add(column().fill_w().align(Side::Center).add(space(self.h * 0.085)).add(top).at(0.5, 0.0)).add(column().align(Side::Center).fill_w().pad4(0.0, 0.0, 0.0, if ask { self.h * 0.16 } else { 46.0 }).add(mid).at(0.5, 1.0)).add(low.pad4(0.0, 0.0, 0.0, 34.0).at(0.5, 1.0)); let r = rect(0.0, 0.0, self.w, self.h); self.lock.pane.view(r, |o| { *o = a; v });
    }
    /// The person's picture. (With when it was made: another one is another name, and is read anew.)
    pub fn face(&self) -> String { for f in [std::path::PathBuf::from(format!("/var/lib/astra/faces/{}", self.host.sys.user)), crate::conf::home().join(".face")] { if let Ok(m) = f.metadata() { let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_millis()); return format!("{}?{t}", f.display()); } } String::new() }
    /// The network and the battery, with the same signs as in the bar of the desktop.
    fn lock_signs(&self, c: &mut Rec) {
        let th = Theme { dark: true, ..self.theme }; let ink = th.tone(Tone::Text); let s = &self.host.sys; let cy = 24.0; let mut e = self.w - 22.0;
        if let Some(b) = s.battery { let p = (b * 100.0).round() as i32; if self.conf.bar_percent { e -= crate::bar::full(s.charging); crate::bar::full_cell(c, e, cy, p, s.charging, s.saver, &th); } else { e -= crate::bar::CELL[0]; crate::bar::cell(c, e, cy, p, s.charging, s.saver, &th); } e -= 14.0; }
        if s.wifi_there || s.cable { c.symbol(crate::bar::wifi_sym(s), rect(e - 18.0, cy - 9.0, 18.0, 18.0), ink); }
    }
    pub fn lock_draw(&mut self, c: &mut Rec) {
        let a = self.lock.a.val(); if a < 0.003 { return; } let k = a.clamp(0.0, 1.0); let e = self.lock.enter.val().clamp(0.0, 1.0); let full = rect(0.0, 0.0, self.w, self.h); let f = c.fluid; c.fluid = self.lock.a.moving || self.lock.shake.moving;
        c.with(|c| { c.fade(k); c.image(&self.wall, None, full, 0.0, None); }); let more = ((self.wall_lum - 0.42) * 0.9).clamp(0.0, 0.40); self.soft(c, k * (0.12 + 0.88 * e), 0.10 + 0.16 * e + more * 0.6); if more > 0.0 { c.fill(full, 0.0, black(more * k * (1.0 - 0.5 * e))); } c.with(|c| { c.fade(k * k); c.zoom(1.0 + 0.07 * (1.0 - a), self.w / 2.0, self.h / 2.0); c.shift(self.lock.shake.val(), 0.0); self.lock.pane.draw(c); self.lock_signs(c); }); c.fluid = f;
    }
}
