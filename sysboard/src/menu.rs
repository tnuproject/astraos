//! Menus: a list on glass, with a light that glides from line to line.
use crate::board::MenuFor;
use crate::lang::t;
use gfx::{black, rect, Rec, Rect};
use sysanim::{Anim, Scroller, Speed, Spring};
use ui::Liquid;
use ui::{column, gap, row, rule, symbol, text, Glass, Item, Key, Side, Theme, Tone, Trans, Ui, Val, View};

struct Level { ui: Ui, items: Vec<Item>, r: Rect, from: [f32; 2], open: Anim, at: Option<usize>, tops: Vec<(f32, f32)>, off: f32, h: f32, /// on a phone it is a drop of glass that the button turns into; and whether that button is missing meanwhile
    drop: Option<Liquid>, lends: Option<Rect>, roll: Scroller }
/// A finger on the menu: since where, whether it pulls the lines along, where it was last.
struct Hand { y: f32, slid: bool, last: f32, speed: Speed }
#[derive(Default)]
pub struct Menus { lv: Vec<Level>, old: Vec<Level>, pub acts: crate::pane::Acts, pub done: Vec<(u32, MenuFor, Val)>, pub who: Option<MenuFor>, flash: Option<(f32, u32)>, size: [f32; 2], theme: Theme, fresh: f32, pub from: Rect, /// for a finger: larger lines, and what lies deeper comes over what one sees
    pub touch: bool, hand: Option<Hand>, now: f32 }
const ROW: f32 = 29.0;
/// Lines and words for a finger.
fn row_h(touch: bool) -> f32 { if touch { 46.0 } else { ROW } }
fn size(touch: bool, z: f32) -> f32 { if touch { z * 1.22 } else { z } }

/// Names of keys as they are on the keyboard.
pub fn keys(k: &str) -> String { k.split('+').map(|p| match p { "cmd" | "ctrl" => crate::board::CTRL.to_string(), "shift" => "Shift".into(), "alt" => "Alt".into(), "delete" => "Canc".into(), "backspace" => "Del".into(), "enter" | "return" => "↩".into(), "left" => "←".into(), "right" => "→".into(), "up" => "↑".into(), "down" => "↓".into(), "escape" => "Esc".into(), "space" => t("Space"), p => p.to_uppercase() }).collect::<Vec<_>>().join(" ") }
fn width(items: &[Item], touch: bool) -> f32 { let marks = items.iter().any(|i| i.on); let syms = items.iter().any(|i| !i.symbol.is_empty()); let fix = 30.0 + if marks { 22.0 } else { 0.0 } + if syms { 25.0 } else { 0.0 } + 14.0; let fix = if touch { fix + 26.0 } else { fix }; let mut w = if touch { 210.0f32 } else { 150.0 }; for i in items { let a = gfx::text(&i.title, &gfx::Style::new(size(touch, 13.5), 500), &Default::default()).w; let k = if i.keys.is_empty() || touch { 0.0 } else { 22.0 + gfx::text(&keys(&i.keys), &gfx::Style::new(12.0, 500), &Default::default()).w }; w = w.max(a + k + fix + if i.kids.is_empty() { 0.0 } else { 24.0 }); } w.min(if touch { 340.0 } else { 460.0 }).ceil() }
/// `fresh`: the lines come one after the other (1), from below (2)
fn view(items: &[Item], at: Option<usize>, fresh: u8, touch: bool) -> View {
    let marks = items.iter().any(|i| i.on); let syms = items.iter().any(|i| !i.symbol.is_empty()); let mut c = column().gap(0.0).align(Side::Fill).pad(6.0).fill();
    for (n, i) in items.iter().enumerate() {
        if i.line { c = c.add(row().h(11.0).fill_w().pad2(9.0, 0.0).add(rule().fill_w()).key(("l", n))); continue; } let on = at == Some(n) && !i.off; let ink = if i.off { Tone::Text3 } else if on && !touch { Tone::OnAccent } else if i.red { Tone::Red } else { Tone::Text };
        let mut r = row().gap(if touch { 13.0 } else { 9.0 }).h(row_h(touch)).fill_w().pad2(if touch { 13.0 } else { 9.0 }, 0.0).round(if touch { 13.0 } else { 8.0 }).key(("i", n)); if marks { r = r.add(symbol(if i.on { "check.bold" } else { "" }, 13.0).col(ink).w(13.0)); } if syms { let (s, own) = i.symbol.split_once('#').map_or((i.symbol.as_str(), None), |(s, c)| (s, u32::from_str_radix(c, 16).ok())); r = r.add(symbol(s, size(touch, 16.0)).col(own.map_or(ui::Col::from(ink), |c| ui::Col::from(gfx::hex(c)))).w(size(touch, 16.0))); }
        r = r.add(text(i.title.clone(), size(touch, 13.5)).weight(500).col(ink).lines(1)).add(gap()); if !i.keys.is_empty() && !touch { r = r.add(text(keys(&i.keys), 12.0).weight(500).col(if on { Tone::OnAccent } else { Tone::Text3 }).lines(1)); } if !i.kids.is_empty() { r = r.add(symbol("caret-right.bold", 11.0).col(if on && !touch { Tone::OnAccent } else { Tone::Text3 })); }
        if on { r = r.bg(if touch { Tone::Press } else { Tone::Accent }); } r.m.sel = on; if fresh > 0 { let k = if fresh == 2 { items.len() - 1 - n } else { n }; r = r.enter(Trans::Zoom).wait(k.min(16) as f32 * 0.006); } c = c.add(r);
    } c.trans(Trans::None)
}
impl Menus {
    pub fn any(&self) -> bool { !self.lv.is_empty() && self.flash.is_none() }
    pub fn retheme(&mut self, t: Theme) { self.theme = t; for l in &mut self.lv { l.ui.retheme(t); } }
    pub fn close(&mut self) { self.flash = None; for l in std::mem::take(&mut self.lv) { self.gone(l, 0.18); } }
    fn gone(&mut self, mut l: Level, t: f32) { l.open.set_with(0.0, Spring::new(t, 1.0)); if let Some(d) = &mut l.drop { d.shut(); } self.old.push(l); }
    /// The button that is a menu just now, and how much of it is missing.
    pub fn lent(&self) -> Option<(Rect, f32)> { self.lv.iter().chain(&self.old).find_map(|l| Some((l.lends?, l.drop.as_ref()?.lent()))) }
    #[allow(clippy::too_many_arguments)]
    pub fn open(&mut self, items: Vec<Item>, r: Rect, at: bool, who: MenuFor, th: Theme, w: f32, h: f32) { if items.is_empty() { return; } let again = !self.lv.is_empty(); self.close(); if again { self.old.clear(); } self.theme = th; self.size = [w, h]; self.who = Some(who); self.fresh = 0.0; self.from = r; let _ = at; self.level(items, r, 0, again); }
    fn level(&mut self, items: Vec<Item>, r: Rect, how: u8, quick: bool) {
        let [sw, sh] = self.size; let touch = self.touch; let w = width(&items, touch); let mut tops = vec![]; let mut y = 6.0; for i in &items { let k = if i.line { 11.0 } else { row_h(touch) }; tops.push((y, k)); y += k; } let full = y + 6.0; let h = full.min(if touch { (sh * 0.52).max(200.0) } else { sh - 60.0 });
        let (x, y, from) = if how == 1 && touch { ((r.right() - w + 8.0).min(sw - w - 8.0).max(8.0), (r.y + 14.0).min(sh - h - 8.0), [0.8, 0.0]) } else if how == 1 { let right = r.right() + w < sw - 8.0; (if right { r.right() - 3.0 } else { r.x - w + 3.0 }, (r.y - 6.0).min(sh - h - 8.0), [if right { 0.0 } else { 1.0 }, 0.1]) } else { let below = r.bottom() + 6.0 + h < sh - 6.0; let x = if r.w > 0.0 && !below { r.cx() - w / 2.0 } else { r.x }; (x.min(sw - w - 8.0).max(8.0), if below { r.bottom() + if r.h > 0.0 { 6.0 } else { 2.0 } } else { (r.y - h - 10.0).max(34.0) }, [((r.x + r.w / 2.0 - x) / w).clamp(0.0, 1.0), if below { 0.0 } else { 1.0 }]) };
        let mut ui = Ui::new(w, full, self.theme); ui.set(view(&items, None, if quick { 0 } else if from[1] > 0.5 { 2 } else { 1 }, touch)); let mut open = Anim::at(if quick { 0.7 } else { 0.0 }).with(Spring::new(0.3, 0.72)); open.set(1.0); let to = rect(x.round(), y.round(), w, h);
        // (from a round button, the spot that was held, the end of a long line, or the line that leads deeper)
        let small = how == 0 && r.w > 8.0 && r.w < 130.0 && r.h < 64.0; let drop = touch.then(|| { let spot = if small || how == 1 { r } else if r.w < 8.0 { rect(r.x - 17.0, r.y - 17.0, 34.0, 34.0) } else { rect(r.right() - 58.0, r.cy() - 16.0, 46.0, 32.0) }; Liquid::new(spot, to, 20.0) });
        let mut roll = Scroller::default(); roll.bounds(full, h); if let Some(i) = items.iter().position(|i| i.on).filter(|_| full > h) { roll.jump(tops[i].0 - h * 0.4); } let off = roll.at; self.lv.push(Level { ui, items, r: to, from, open, at: None, tops, off, h: full, roll, drop, lends: (small && touch).then_some(r) });
    }
    fn hit(l: &Level, y: f32) -> Option<usize> { let y = y - l.r.y + l.off; l.tops.iter().position(|(t, h)| y >= *t && y < t + h).filter(|i| !l.items[*i].line) }
    fn point(&mut self, n: usize, at: Option<usize>, enter: bool) {
        if self.lv[n].at == at && !enter { return; } self.lv[n].at = at; let v = view(&self.lv[n].items, at, 0, self.touch); self.lv[n].ui.set(v); while self.lv.len() > n + 1 { let l = self.lv.pop().unwrap(); self.gone(l, 0.16); }
        if let Some(i) = at { let l = &self.lv[n]; if !l.items[i].kids.is_empty() && !l.items[i].off { let (t, h) = l.tops[i]; let r = rect(l.r.x, l.r.y + t - l.off, l.r.w, h); let k = l.items[i].kids.clone(); self.level(k, r, 1, false); } }
    }
    pub fn moved(&mut self, x: f32, y: f32) {
        if self.touch { let now = self.now; if let (Some(h), Some(l)) = (&mut self.hand, self.lv.last_mut()) { h.speed.add(now, x, y); if !h.slid && l.h > l.r.h && (y - h.y).abs() > 8.0 { h.slid = true; h.last = y; } if h.slid { l.roll.drag(h.last - y); l.off = l.roll.at; h.last = y; let n = self.lv.len() - 1; if self.lv[n].at.is_some() { self.point(n, None, false); } return; } } }
        self.over(x, y);
    }
    /// The finger leaves it: what lies under it is chosen, unless the finger only pulled the lines along.
    pub fn lift(&mut self, x: f32, y: f32) {
        if let Some(h) = self.hand.take() { if h.slid { let v = h.speed.get(self.now); if let Some(l) = self.lv.last_mut() { l.roll.release(-v[1]); } return; } }
        if let Some(n) = (0..self.lv.len()).rev().find(|n| self.lv[*n].r.has(x, y)) { if self.lv[n].at.is_some() && Menus::hit(&self.lv[n], y) == self.lv[n].at { self.choose(n); } }
    }
    fn over(&mut self, x: f32, y: f32) { for n in (0..self.lv.len()).rev() { if self.lv[n].r.has(x, y) { let l = &mut self.lv[n]; if l.h > l.r.h && !self.touch { if y > l.r.bottom() - 20.0 { l.off = (l.off + 12.0).min(l.h - l.r.h); } else if y < l.r.y + 20.0 { l.off = (l.off - 12.0).max(0.0); } } let at = Menus::hit(&self.lv[n], y); if self.lv[n].at != at { if self.touch && at.is_some() { ui::feel("select"); } self.point(n, at, false); } return; } } if let Some(n) = self.lv.len().checked_sub(1) { if self.lv[n].at.is_some() && self.lv[n].items[self.lv[n].at.unwrap()].kids.is_empty() { self.point(n, None, false); } } }
    pub fn down(&mut self, x: f32, y: f32) -> bool { if self.touch { self.hand = None; self.over(x, y); if !self.lv.iter().any(|l| l.r.has(x, y)) { return false; } let mut speed = Speed::default(); speed.add(self.now, x, y); self.hand = Some(Hand { y, slid: false, last: y, speed }); return true; } self.moved(x, y); let Some(n) = (0..self.lv.len()).rev().find(|n| self.lv[*n].r.has(x, y)) else { return false }; self.choose(n); true }
    fn choose(&mut self, n: usize) { let l = &self.lv[n]; if let Some(i) = l.at { let i = &l.items[i]; if !i.off && i.kids.is_empty() && i.act != 0 { if self.touch { ui::feel("light"); } self.flash = Some((0.0, i.act)); } } }
    pub fn key(&mut self, k: &Key) -> bool {
        let Some(n) = self.lv.len().checked_sub(1) else { return true }; let n = if self.lv[n].at.is_none() && n > 0 && k.name != "right" { n - 1 } else { n }; let l = &self.lv[n]; let c = l.items.len() as i32;
        match k.name.as_str() { "escape" => return true, "down" | "up" => { let d = if k.name == "down" { 1 } else { -1 }; let mut i = l.at.map_or(if d > 0 { -1 } else { c }, |i| i as i32); for _ in 0..c { i = (i + d).rem_euclid(c); if !l.items[i as usize].line && !l.items[i as usize].off { break; } } self.point(n, Some(i as usize), false); } "right" => { if self.lv.len() > n && self.lv[n].at.is_none() { let i = self.lv[n].items.iter().position(|i| !i.line && !i.off); self.point(n, i, false); } } "left" => if n > 0 { let i = self.lv[n - 1].at; self.point(n - 1, i, true); }, "enter" | "return" | "space" | " " => self.choose(n), _ => {} } false
    }
    pub fn tick(&mut self, dt: f32) -> bool {
        self.fresh += dt; self.now += dt; let mut go = false; if self.touch { for l in &mut self.lv { if l.roll.tick(dt) { go = true; } l.off = l.roll.at; } } if let Some((t, act)) = self.flash { let t = t + dt; self.flash = Some((t, act)); go = true; if t > 0.11 { self.flash = None; if let Some(w) = self.who { self.done.push((act, w, Val::None)); } } }
        for l in &mut self.lv { go |= l.open.tick(dt) | l.ui.tick(dt) | l.drop.as_mut().is_some_and(|d| d.tick(dt)); } for l in &mut self.old { go |= l.open.tick(dt) | l.drop.as_mut().is_some_and(|d| d.tick(dt)); } let n = self.old.len(); self.old.retain(|l| l.drop.as_ref().map_or(l.open.moving, |d| !d.over())); go || n != self.old.len()
    }
    pub fn draw(&mut self, c: &mut Rec) {
        let th = self.theme; let touch = self.touch; let blink = self.flash.is_some_and(|f| f.0 > 0.03 && f.0 < 0.075); let k = self.old.len(); let last = k + self.lv.len(); for (n, l) in self.old.iter_mut().chain(self.lv.iter_mut()).enumerate() {
            let t = l.open.val(); let r = l.r; let f = c.fluid; c.fluid = l.open.moving; let plain = blink && n + 1 == last; let off = l.off;
            if let Some(d) = &l.drop { c.fluid = true; let (ui, items, high) = (&mut l.ui, &l.items, l.h); if d.pour(c, th.look(Glass::Menu), [if th.dark { 0.42 } else { 0.24 }, 13.0, 10.0], if th.dark { 0.30 } else { 0.75 }, &mut |c| { c.shift(r.x, r.y - off); if plain { let mut u = Ui::new(r.w, high, th); u.set(view(items, None, 0, touch)); u.draw(c, None); } else { ui.draw(c, None); } }) { c.fluid = f; continue; } c.fluid = l.open.moving; if n < k && !l.open.moving { c.fluid = f; continue; } }
            c.with(|c| { c.fade((t * 1.4).clamp(0.0, 1.0)); if n >= k { c.zoom(0.9 + 0.1 * t, r.x + r.w * l.from[0], r.y + r.h * l.from[1]); } c.glass(r, [if self.touch { 20.0 } else { 14.0 }; 4], th.look(Glass::Menu)); let rad = if touch { 20.0 } else { 14.0 }; c.shadow(r, rad, 26.0, 10.0, black(if th.dark { 0.42 } else { 0.24 }), true); c.ring(r.inset(-1.0), rad + 1.0, 1.0, th.hair().fade(0.6)); c.ring(r, rad, 1.0, th.rim()); if l.h > r.h { c.clip_round(r, [rad; 4]); } if !(blink && n + 1 == last) { c.shift(r.x, r.y - l.off); l.ui.draw(c, None); } else { c.shift(r.x, r.y - l.off); let mut u = Ui::new(r.w, l.h, th); u.set(view(&l.items, None, 0, touch)); u.draw(c, None); } }); c.fluid = f;
        }
    }
}
