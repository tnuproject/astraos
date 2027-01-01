//! How the lock looks: its clock, the small widgets below it, what the two knobs do, and the light the picture is in. And the
//! place where all of it is changed, on the lock itself: whoever holds it finds frames around what can be changed.
use crate::acts::{Acts, Msg};
use crate::home::ink;
use crate::host::Sys;
use crate::panel::Pan;
use crate::pic::*;
use gfx::{black, hex, rect, tall::Tall, white, Align, Color, Look, Paint, Rec, Rect};
use sysanim::{curve::ramp, Anim, Spring};
use tongue::t;
use ui::*;

#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)] #[serde(default)]
pub struct Face { /// the letters of the clock (`gfx::CLOCKS`), how heavy, how high compared with how they are drawn
    pub font: String, pub heavy: u16, pub tall: f32, /// its colour (0: as the picture behind it wants), how strong, and whether it is made of glass
    pub ink: u32, pub deep: f32, pub glass: bool, /// the small widgets, from the left (`ADDS`)
    pub adds: Vec<String>, /// what the knobs do (`KNOBS`; empty: there is none)
    pub knobs: [String; 2], /// the light of the picture (`TONES`)
    pub tone: u8 }
impl Default for Face { fn default() -> Face { Face { font: "Poppins".into(), heavy: 600, tall: 1.0, ink: 0, deep: 0.5, glass: true, adds: vec![], knobs: ["torch".into(), "camera".into()], tone: 0 } } }

/// The widgets: what it is, what it is called, and whether it is as wide as two.
pub const ADDS: [(&str, &str, bool); 8] = [("battery", "Battery", false), ("sky", "Weather", false), ("steps", "Steps", false), ("date", "Date", false), ("next", "Next event", true), ("skies", "Weather", true), ("power", "Battery", true), ("memory", "Memory", false)];
/// What a knob can do: an app, or the torch.
pub const KNOBS: [(&str, &str, &str); 8] = [("torch", "Flashlight", "flashlight.fill"), ("camera", "Camera", "camera.fill"), ("calculator", "Calculator", "calculator.fill"), ("clock", "Timer", "timer.fill"), ("notes", "Notes", "note-pencil.fill"), ("music", "Music", "music-note.fill"), ("mechat", "MeChat", "chat-circle.fill"), ("", "None", "prohibit.bold")];
pub const TONES: [&str; 4] = ["Natural", "Black and white", "Evening", "Soft"];
const INKS: [u32; 12] = [0, 0xffffff, 0x86e3f7, 0x9dbbff, 0xcbb2ff, 0xe07bff, 0xff8cb8, 0xff6b62, 0xffb159, 0xffe07a, 0xa3eab0, 0x1b1a20];
/// Of how high a clock may be: as it is drawn, and as high as can be.
const LOW: f32 = 1.0; const HIGH: f32 = 3.1;
const TOP: f32 = 132.0; const Z: f32 = 118.0; const UNIT: f32 = 62.0; const GAP: f32 = 12.0;

impl Face {
    fn digits(&self, s: &Sys, w: f32, tall: f32, k: f32) -> std::sync::Arc<Tall> { let n = format!("{}:{:02}", s.time[0], s.time[1]); let i = gfx::clock_face(&self.font); let most = w - 60.0; let wide = gfx::tall::wide(&n, i, self.heavy, Z); let z = if wide > most { (Z * most / wide * 4.0).floor() / 4.0 } else { Z }; gfx::tall::tall(&n, i, self.heavy, z, (tall.clamp(0.7, 3.6) * 200.0).round() / 200.0, k) }
    /// Where the clock lies.
    pub fn place(&self, s: &Sys, w: f32, tall: f32, k: f32) -> Rect { let t = self.digits(s, w, tall, k); rect((w - t.w) / 2.0, TOP, t.w, t.h) }
    fn col(&self, pale: bool) -> Color { if self.ink == 0 { ink(pale, 1.0) } else { hex(self.ink) } }
    /// The date and the time. `still`: the screen rests, and they are drawn dark and without glass. Gives back where the clock lies.
    pub fn clock(&self, c: &mut Rec, s: &Sys, w: f32, tall: f32, pale: bool, still: bool) -> Rect {
        let col = self.col(pale); word(c, &crate::home::cap(&s.date), 17.0, 600, Align::Center, rect(0.0, 93.0, w, 22.0), if self.ink == 0 { ink(pale, 0.94) } else { white(1.0).mix(col, 0.4 + 0.6 * self.deep) });
        let k = c.zoomed(); let t = self.digits(s, w, tall, k); let x = (w - t.w) / 2.0; let d = self.deep.clamp(0.0, 1.0); let all = rect(x, TOP, t.w, t.h);
        if still { c.digits(&t, x, TOP, None, &Paint::One(if self.ink == 0 { white(0.9) } else { white(1.0).mix(col, d) }), 0.0); }
        else if self.glass { let (a, b) = if self.ink == 0 { (0.06 + 0.34 * d, 0.22 + 0.62 * d) } else { (0.12 + 0.74 * d, 0.10 + 0.56 * d) }; let low = if self.ink == 0 { col } else { col.mix(white(1.0), 0.35) }; c.digits(&t, x, TOP, Some(Look { blur: 7.0, sat: 1.5, gain: if pale { 0.94 } else { 1.14 }, tint: white(0.05) }), &Paint::down(col.with_a(a), low.with_a(b)), 1.0); }
        else { c.digits(&t, x, TOP, None, &Paint::One(if self.ink == 0 { col } else { white(1.0).mix(col, 0.25 + 0.75 * d) }), 0.0); }
        all
    }
    /// The places of the small widgets, in one row below `y`.
    pub fn seats(&self, w: f32, y: f32) -> Vec<Rect> { let z = |k: &str| if wide(k) { UNIT * 2.0 + GAP } else { UNIT }; let all: f32 = self.adds.iter().map(|k| z(k) + GAP).sum::<f32>() - GAP; let mut x = (w - all) / 2.0; self.adds.iter().map(|k| { let r = rect(x, y, z(k), UNIT); x += r.w + GAP; r }).collect() }
    fn used(&self) -> usize { self.adds.iter().map(|k| 1 + wide(k) as usize).sum() }
    /// How far down everything reaches that belongs to the clock.
    pub fn foot(&self, clock: &Rect) -> f32 { clock.bottom() + if self.adds.is_empty() { 0.0 } else { 23.0 + UNIT } }
    pub fn adds(&self, c: &mut Rec, s: &Sys, w: f32, clock: &Rect) { for (k, r) in self.adds.iter().zip(self.seats(w, clock.bottom() + 23.0)) { add(c, k, r, s); } }
    /// The light the picture is in, `k` of it (without colours it is another picture: `Phone::light`).
    pub fn light(c: &mut Rec, tone: u8, full: Rect, k: f32) { if tone < 2 || k < 0.004 { return; } c.with(|c| { c.fade(k); match tone { 2 => c.fill(full, 0.0, Paint::down(black(0.52), black(0.30))), _ => c.glass(full, [0.0; 4], Look { blur: 26.0, sat: 1.25, gain: 0.96, tint: white(0.0) }) } }); }
    /// How high the clock may be if something lies below it from `y` on.
    pub fn fits(&self, s: &Sys, w: f32, k: f32, y: f32) -> f32 { let one = self.place(s, w, 1.0, k).h; let more = if self.adds.is_empty() { 0.0 } else { 23.0 + UNIT }; self.tall.min(((y - 18.0 - more - TOP) / one.max(1.0)).max(1.0)) }
}
fn wide(k: &str) -> bool { ADDS.iter().any(|a| a.0 == k && a.2) }
fn knob_of(k: &str) -> (&'static str, &'static str) { KNOBS.iter().find(|a| a.0 == k).map_or(("None", "prohibit.bold"), |a| (a.1, a.2)) }
/// What a knob shows.
pub fn sign(k: &str) -> &'static str { knob_of(k).1 }

/// One of the small widgets: white on glass, and only what can be read at a glance.
fn add(c: &mut Rec, k: &str, r: Rect, s: &Sys) {
    let w = |a: f32| white(a); let z = r.h; glass(c, r, if r.w > z { 20.0 } else { z / 2.0 }, true); let part = |c: &mut Rec, v: f32| { let q = r.inset(4.0); let mut p = gfx::Path::new(); p.arc(q.cx(), q.cy(), q.w / 2.0 - 1.5, 2.45, 2.45 + 4.52); c.path(&p.stroke(3.6, 1.0), &gfx::Xf::ONE, w(0.24)); c.path(&p.stroke(3.6, v.clamp(0.02, 1.0)), &gfx::Xf::ONE, w(0.96)); };
    let mid = |c: &mut Rec, n: &str, size: f32, y: f32| { word(c, n, size, 600, Align::Center, rect(r.x, r.y + y, r.w, size * 1.4), w(1.0)); }; let sky = |c: &mut Rec, q: Rect| crate::widgets::sky_icon(c, s.sky.code, s.sky.day, q); let deg = |v: i32| if s.sky.known { format!("{v}°") } else { "–".into() };
    match k {
        "battery" => { part(c, s.battery); c.symbol(if s.charging { "lightning.fill" } else { "device-mobile.fill" }, rect(r.cx() - 7.0, r.y + 12.0, 14.0, 14.0), w(0.9)); mid(c, &format!("{:.0}", s.battery * 100.0), 17.0, 25.0); }
        "steps" => { part(c, s.steps[0] as f32 / s.steps[1].max(1) as f32); c.symbol("sneaker-move.fill", rect(r.cx() - 8.0, r.y + 11.0, 16.0, 16.0), w(0.9)); let n = s.steps[0]; mid(c, &if n >= 10000 { format!("{}k", n / 1000) } else { n.to_string() }, if n >= 1000 { 13.5 } else { 16.0 }, 28.0); }
        "memory" => { part(c, s.memory); c.symbol("cpu.fill", rect(r.cx() - 7.5, r.y + 11.0, 15.0, 15.0), w(0.9)); mid(c, &format!("{:.0}", s.memory * 100.0), 16.0, 26.0); }
        "sky" => { sky(c, rect(r.cx() - 10.0, r.y + 10.0, 20.0, 20.0)); mid(c, &deg(s.sky.temp), 17.0, 30.0); }
        "date" => { mid(c, &s.weekday.chars().take(3).collect::<String>().to_uppercase(), 11.0, 11.0); mid(c, &s.day.to_string(), 24.0, 22.0); }
        "next" => { let (n, at) = s.next.clone().unwrap_or((t("No more events"), String::new())); c.fill(rect(r.x + 13.0, r.y + 14.0, 3.0, z - 28.0), 1.5, w(0.9)); let q = rect(r.x + 24.0, r.y, r.w - 34.0, z); if at.is_empty() { words(c, &n, 13.5, 600, Align::Start, rect(q.x, q.cy() - 18.0, q.w, 36.0), 2, w(1.0)); } else { word(c, &n, 14.0, 600, Align::Start, rect(q.x, r.y + 11.0, q.w, 20.0), w(1.0)); word(c, &at, 12.5, 500, Align::Start, rect(q.x, r.y + 31.0, q.w, 18.0), w(0.75)); } }
        "skies" => { sky(c, rect(r.x + 13.0, r.cy() - 14.0, 28.0, 28.0)); let x = r.x + 50.0; word(c, &deg(s.sky.temp), 21.0, 600, Align::Start, rect(x, r.y + 8.0, r.right() - x - 8.0, 28.0), w(1.0)); word(c, &if s.sky.known { format!("{}°  {}°", s.sky.hi, s.sky.lo) } else { t("Weather") }, 12.0, 500, Align::Start, rect(x, r.y + 36.0, r.right() - x - 8.0, 17.0), w(0.75)); }
        _ => { c.symbol(if s.charging { "lightning.fill" } else { "device-mobile.fill" }, rect(r.x + 13.0, r.y + 12.0, 16.0, 16.0), w(0.95)); word(c, &format!("{:.0}%", s.battery * 100.0), 16.0, 600, Align::Start, rect(r.x + 34.0, r.y + 9.0, r.w - 44.0, 22.0), w(1.0)); let b = rect(r.x + 14.0, r.bottom() - 21.0, r.w - 28.0, 7.0); c.fill(b, 3.5, w(0.24)); c.fill(rect(b.x, b.y, (b.w * s.battery.clamp(0.0, 1.0)).max(7.0), b.h), 3.5, w(0.96)); }
    }
}

/// What lies at the lower edge while something is changed.
#[derive(Clone, Copy, PartialEq, Debug)] enum Sheet { Font, Adds, Knob(usize) }
#[derive(Clone, Copy, PartialEq, Debug)] enum Hand { None, /// not known yet
    Wait, Pull(f32, f32), Tone, Sheet, /// a sheet is pushed down
    Down, Dead }
/// What came of it.
#[derive(Clone, Copy, PartialEq, Debug)] pub enum End { Keep, Drop }
pub struct Dress { pub face: Face, was: Face, /// how much of it is there
    k: Anim, pub tall: Anim, sheet: Anim, on: Sheet, pan: Pan, stale: bool, hand: Hand, from: [f32; 2], at: [f32; 2], tone: Anim, before: u8, press: [Anim; 2], tick: i32, now: f32, grown: [f32; 8] }
impl Dress {
    pub fn new(face: Face, th: Theme) -> Dress { let mut k = Anim::at(0.0).with(Spring::new(0.44, 0.84)).eps(0.001); k.set(1.0); let tall = Anim::at(face.tall).with(Spring::new(0.38, 0.72)).eps(0.001); Dress { was: face.clone(), before: face.tone, face, k, tall, sheet: Anim::at(0.0).with(Spring::new(0.46, 0.86)).eps(0.001), on: Sheet::Font, pan: Pan::new(Theme { dark: true, accent: white(1.0), ..th }), stale: false, hand: Hand::None, from: [0.0; 2], at: [0.0; 2], tone: Anim::at(1.0).with(Spring::new(0.5, 1.0)).eps(0.004), press: std::array::from_fn(|_| Anim::at(0.0).with(Spring::new(0.3, 0.7))), tick: 0, now: 0.0, grown: [0.0; 8] } }
    pub fn shut(&mut self) { self.k.set_with(0.0, Spring::new(0.34, 1.0)); self.sheet.set(0.0); self.hand = Hand::None; }
    pub fn there(&self) -> bool { self.k.goal() > 0.5 }
    pub fn over(&self) -> bool { !self.there() && self.k.val() < 0.004 }
    pub fn much(&self) -> f32 { self.k.val().clamp(0.0, 1.0) }
    pub fn tick(&mut self, dt: f32) -> bool { self.now += dt; let mut m = self.k.tick(dt) | self.tall.tick(dt) | self.sheet.tick(dt) | self.tone.tick(dt); for p in &mut self.press { m |= p.tick(dt); } if self.sheet.val() > 0.01 && self.on == Sheet::Font { m |= self.pan.ui.tick(dt); } m }
    fn bar(&self, w: f32, i: usize) -> Rect { let z = if i == 0 { 92.0 } else { 76.0 }; rect(if i == 0 { 20.0 } else { w - 20.0 - z }, 44.0, z, 36.0) }
    fn clock(&self, s: &Sys, w: f32, k: f32) -> Rect { self.face.place(s, w, self.tall.val(), k) }
    fn frame(&self, r: &Rect, w: f32) -> Rect { let q = r.inset2(-13.0, -9.0); let m = q.w.max(w - 48.0); rect((w - m) / 2.0, q.y, m, q.h) }
    fn slot(&self, r: &Rect, w: f32) -> Rect { rect(24.0, r.bottom() + 23.0 - 8.0, w - 48.0, UNIT + 16.0) }
    fn handle(&self, f: &Rect) -> [f32; 2] { [f.right() - 15.0, f.bottom() - 3.0] }
    fn high(&self) -> f32 { match self.on { Sheet::Font => 352.0, Sheet::Adds => 350.0, Sheet::Knob(_) => 296.0 } }
    fn paper(&self, w: f32, h: f32) -> Rect { let z = self.high(); rect(10.0, h - (z + 10.0) * self.sheet.val(), w - 20.0, z + 30.0) }
    fn choices(&self, p: &Rect) -> Vec<Rect> { match self.on {
        Sheet::Adds => { let mut v = vec![]; let (mut x, mut y) = (0.0, p.y + 66.0); let all = UNIT * 4.0 + GAP * 3.0 + 24.0; let left = p.cx() - all / 2.0; for a in ADDS { let z = if a.2 { UNIT * 2.0 + GAP + 8.0 } else { UNIT }; if x + z > all + 1.0 { x = 0.0; y += UNIT + 32.0; } v.push(rect(left + x, y, if a.2 { UNIT * 2.0 + GAP + 8.0 } else { UNIT }, UNIT)); x += z + GAP + 8.0; } v }
        Sheet::Knob(_) => { let g = (p.w - 40.0) / 4.0; (0..KNOBS.len()).map(|i| rect(p.x + 20.0 + g * (i % 4) as f32 + (g - 58.0) / 2.0, p.y + 66.0 + (i / 4) as f32 * 102.0, 58.0, 58.0)).collect() } Sheet::Font => vec![] } }
    fn show(&mut self, s: Sheet) { self.on = s; self.stale = true; self.pan.ui.root = None; self.sheet.set(1.0); ui::feel("light"); }
    /// What the phone says, or what was pressed, has to be seen on the sheet.
    pub fn lay(&mut self, w: f32, h: f32) { if self.on != Sheet::Font || self.sheet.goal() < 0.5 && self.sheet.val() < 0.01 { return; } let p = self.paper(w, h); let f = self.face.clone(); let fresh = self.pan.ui.root.is_none(); let r = rect(p.x, p.y, p.w, self.high()); if fresh || std::mem::take(&mut self.stale) { self.pan.view(r, fresh, |a| sheet(&f, a)); } self.pan.r = r; }
    pub fn down(&mut self, x: f32, y: f32, s: &Sys, w: f32, h: f32, k: f32) {
        self.from = [x, y]; self.at = [x, y]; if !self.there() { self.hand = Hand::Dead; return; } self.hand = Hand::Wait;
        if self.sheet.goal() > 0.5 { let p = self.paper(w, h); if p.has(x, y) { self.hand = if self.on == Sheet::Font && y > p.y + 46.0 { self.pan.down(x, y); Hand::Sheet } else { Hand::Wait }; return; } }
        let f = self.frame(&self.clock(s, w, k), w); let q = self.handle(&f); if (x - q[0]).hypot(y - q[1]) < 34.0 { self.hand = Hand::Pull(y, self.tall.val()); ui::feel("light"); return; }
        for i in 0..2 { if self.bar(w, i).inset(-6.0).has(x, y) { self.press[i].set(1.0); } }
    }
    pub fn moved(&mut self, x: f32, y: f32, s: &Sys, w: f32, h: f32, k: f32) {
        self.at = [x, y]; let (dx, dy) = (x - self.from[0], y - self.from[1]); match self.hand {
            Hand::Pull(y0, t0) => { let one = self.face.place(s, w, 1.0, k).h.max(1.0); let to = t0 + (y - y0) / one; let most = (h * 0.52 - TOP) / one; let most = most.min(HIGH); let over = |v: f32| v / (1.0 + v.abs() * 2.2); let v = if to < LOW { LOW + over(to - LOW) } else if to > most { most + over(to - most) } else { to };
                // (it is felt as it grows, and harder at its ends)
                let n = if to <= LOW { -1 } else if to >= most { 1000 } else { ((to - LOW) * 9.0) as i32 }; if n != self.tick { ui::feel(if n == -1 || n == 1000 { "rigid" } else { "select" }); self.tick = n; } self.tall.snap(v); self.face.tall = to.clamp(LOW, most); }
            Hand::Wait if dx.hypot(dy) > 9.0 => { for p in &mut self.press { p.set(0.0); } let sheet = self.sheet.goal() > 0.5; self.hand = if sheet && dy > dx.abs() { Hand::Down } else if !sheet && dx.abs() > dy.abs() { Hand::Tone } else { Hand::Dead }; }
            Hand::Sheet => { if self.pan.moved(x, y) { self.pan.cancel(); self.hand = if dy > dx.abs() { Hand::Down } else { Hand::Dead }; } self.heard(); }
            Hand::Down => { let z = self.high() + 10.0; self.sheet.snap((1.0 - dy.max(-20.0) / z).min(1.02)); self.sheet.to = [1.0]; self.sheet.moving = true; } _ => {} }
    }
    fn heard(&mut self) { for m in self.pan.take() { self.stale = true; let f = &mut self.face; match m {
        Msg::Write(k, v) if k == "font" => { f.font = v; if let Some(c) = gfx::CLOCKS.iter().find(|c| c.0 == f.font) { f.heavy = f.heavy.clamp(c.2, c.3); } } Msg::Write(_, v) => f.ink = v.parse().unwrap_or(0),
        Msg::Num("heavy", v) => if let Some(c) = gfx::CLOCKS.iter().find(|c| c.0 == f.font) { f.heavy = c.2 + ((v as f32 * (c.3 - c.2) as f32 / 25.0).round() * 25.0) as u16; }, Msg::Num("deep", v) => f.deep = v as f32, Msg::Num("glass", v) => f.glass = v < 0.5, Msg::Cancel => self.sheet.set(0.0), _ => {} } } }
    /// The finger leaves. Some: it is over, with what was changed or without.
    pub fn up(&mut self, x: f32, y: f32, s: &Sys, w: f32, h: f32, k: f32) -> Option<End> {
        for p in &mut self.press { p.set(0.0); } let hand = std::mem::replace(&mut self.hand, Hand::None); let dx = x - self.from[0]; match hand {
            Hand::Pull(..) => { self.tall.set(self.face.tall); return None; } Hand::Sheet => { self.pan.up(x, y); self.heard(); return None; } Hand::Down => { let on = self.sheet.val() > 0.72; self.sheet.set(on as u8 as f32); return None; }
            Hand::Tone => { if dx.abs() > w * 0.12 { let n = TONES.len() as i32; self.before = self.face.tone; self.face.tone = (self.face.tone as i32 + if dx < 0.0 { 1 } else { -1 }).rem_euclid(n) as u8; self.tone.snap(0.0); self.tone.set(1.0); ui::feel("light"); } return None; } Hand::Wait => {} _ => return None }
        if self.sheet.goal() > 0.5 { let p = self.paper(w, h); if !p.has(x, y) { self.sheet.set(0.0); return None; } if y < p.y + 54.0 { if x > p.right() - 60.0 { self.sheet.set(0.0); } return None; }
            if let Some(i) = self.choices(&p).iter().position(|r| r.inset2(-5.0, -5.0).has(x, y) || rect(r.x, r.bottom(), r.w, 24.0).has(x, y)) { match self.on { Sheet::Adds => self.toggle(ADDS[i].0), Sheet::Knob(n) => { self.face.knobs[n] = KNOBS[i].0.into(); ui::feel("select"); self.sheet.set(0.0); } _ => {} } } return None; }
        if self.bar(w, 0).inset(-6.0).has(x, y) { return Some(End::Drop); } if self.bar(w, 1).inset(-6.0).has(x, y) { return Some(End::Keep); }
        let q = self.clock(s, w, k); if let Some(i) = self.face.seats(w, q.bottom() + 23.0).iter().position(|r| (x - r.x - 4.0).hypot(y - r.y - 4.0) < 20.0) { self.face.adds.remove(i); ui::feel("rigid"); return None; }
        if self.slot(&q, w).has(x, y) { self.show(Sheet::Adds); return None; } if y < q.bottom() + 14.0 && y > 84.0 { self.show(Sheet::Font); return None; }
        for i in 0..2 { let r = knob(i, w, h); if !self.face.knobs[i].is_empty() && (x - r.x - 5.0).hypot(y - r.y - 5.0) < 19.0 { self.face.knobs[i].clear(); ui::feel("rigid"); return None; } if r.inset(-8.0).has(x, y) { self.show(Sheet::Knob(i)); return None; } } None
    }
    pub fn cancel(&mut self) { for p in &mut self.press { p.set(0.0); } if self.hand == Hand::Sheet { self.pan.cancel(); } if matches!(self.hand, Hand::Pull(..)) { self.tall.set(self.face.tall); } if self.hand == Hand::Down { self.sheet.set(1.0); } self.hand = Hand::None; }
    fn toggle(&mut self, k: &str) { let f = &mut self.face; if let Some(i) = f.adds.iter().position(|a| a == k) { f.adds.remove(i); ui::feel("rigid"); return; } if f.used() + 1 + wide(k) as usize > 4 { ui::feel("warning"); return; } let i = ADDS.iter().position(|a| a.0 == k).unwrap_or(0); self.grown[i] = self.now; f.adds.push(k.into()); ui::feel("light"); }
    pub fn back(&mut self) { self.face = self.was.clone(); self.tall.set(self.face.tall); self.before = self.face.tone; }

    /// The light of the picture, on its way from one to the next: how much there is of each.
    pub fn lights(&self) -> [(u8, f32); 2] { let k = self.tone.val().clamp(0.0, 1.0); [(self.before, 1.0), (self.face.tone, k)] }
    pub fn draw(&mut self, c: &mut Rec, s: &Sys, w: f32, h: f32, pale: bool) {
        let k = self.much(); let sh = self.sheet.val().clamp(0.0, 1.0); let q = self.face.clock(c, s, w, self.tall.val(), pale, false); let f = self.frame(&q, w).inset(-7.0 * (1.0 - self.k.val())); let line = |c: &mut Rec, r: Rect, rad: f32| { c.ring(r.inset(-0.5), rad + 0.5, 1.0, black(0.16 * k)); c.ring(r, rad, 1.3, white(0.62 * k)); };
        line(c, rect(24.0, 88.0, w - 48.0, 30.0).inset(-5.0 * (1.0 - self.k.val())), 11.0); line(c, f, 20.0);
        // (the handle is a piece of the frame, thick enough to be taken: an arc around its corner)
        { let a = (std::f32::consts::FRAC_PI_2 * 0.06, std::f32::consts::FRAC_PI_2 * 0.94); let z = if matches!(self.hand, Hand::Pull(..)) { 7.5 } else { 5.5 }; let mut p = gfx::Path::new(); p.arc(f.right() - 20.0, f.bottom() - 20.0, 20.0, a.0, a.1); let p = p.stroke(z, 1.0); c.path(&p, &gfx::Xf::ONE, white(k)); }
        let slot = self.slot(&q, w); let low = 1.0 - sh * (self.on != Sheet::Adds) as u8 as f32 * ramp(slot.bottom(), h - self.high() - 60.0, h - self.high()); c.with(|c| { c.fade(low); line(c, slot.inset(-7.0 * (1.0 - self.k.val())), 22.0);
            if self.face.adds.is_empty() { c.with(|c| { c.fade(k); let n = t("Add widgets"); let z = word_w(&n, 15.0) + 4.0; let x = (w - z - 22.0) / 2.0; c.symbol("plus.bold", rect(x, slot.cy() - 8.0, 16.0, 16.0), ink(pale, 0.95)); word(c, &n, 15.0, 600, Align::Start, rect(x + 22.0, slot.cy() - 11.0, z + 20.0, 22.0), ink(pale, 0.95)); }); }
            for (a, r) in self.face.adds.iter().zip(self.face.seats(w, q.bottom() + 23.0)) { let i = ADDS.iter().position(|x| x.0 == a).unwrap_or(0); let g = ((self.now - self.grown[i]) / 0.34).clamp(0.0, 1.0); let g = if self.grown[i] == 0.0 { 1.0 } else { 1.0 - (1.0 - g).powi(3) * (1.0 - 1.6 * g) }; c.with(|c| { c.zoom(0.5 + 0.5 * g, r.cx(), r.cy()); add(c, a, r, s); minus(c, r.x + 4.0, r.y + 4.0, k); }); } });
        let down = 1.0 - ramp(sh, 0.0, 0.6); for i in 0..2 { let r = knob(i, w, h); let id = self.face.knobs[i].clone(); c.with(|c| { c.fade(down); if id.is_empty() { c.fade(k); c.ring(r, r.w / 2.0, 1.4, white(0.55)); c.symbol("plus.bold", r.mid(20.0, 20.0), white(0.9)); } else { glass(c, r, r.w / 2.0, true); c.symbol(sign(&id), r.mid(25.0, 25.0), white(1.0)); minus(c, r.x + 5.0, r.y + 5.0, k); } }); }
        c.with(|c| { c.fade(k * down); let y = h - 92.0; word(c, &t(TONES[self.face.tone as usize % TONES.len()]), 15.0, 600, Align::Center, rect(0.0, y, w, 22.0), white(1.0)); let n = TONES.len(); for i in 0..n { let on = i == self.face.tone as usize; c.fill(rect(w / 2.0 - (n as f32 * 13.0 - 7.0) / 2.0 + i as f32 * 13.0, y + 31.0, 6.0, 6.0), 3.0, white(if on { 1.0 } else { 0.4 })); } });
        for i in 0..2 { let r = self.bar(w, i).shift(0.0, -60.0 * (1.0 - self.k.val())); let p = self.press[i].val(); c.with(|c| { c.fade(k); c.zoom(1.0 + 0.07 * p, r.cx(), r.cy()); glass(c, r, r.h / 2.0, true); if i == 1 { c.fill(r, r.h / 2.0, white(0.92)); } word(c, &t(if i == 0 { "Cancel" } else { "Done" }), 15.0, 600, Align::Center, rect(r.x, r.cy() - 11.0, r.w, 22.0), if i == 0 { white(1.0) } else { hex(0x17161a) }); }); }
        if sh > 0.004 { self.sheet_draw(c, s, w, h); }
    }
    fn sheet_draw(&mut self, c: &mut Rec, s: &Sys, w: f32, h: f32) {
        let p = self.paper(w, h); c.glass(p, [38.0; 4], Look { blur: 30.0, sat: 1.4, gain: 0.72, tint: black(0.30) }); c.ring(p, 38.0, 1.0, white(0.14));
        let name = match self.on { Sheet::Font => "Font and colour", Sheet::Adds => "Widgets", Sheet::Knob(_) => "Button" }; word(c, &t(name), 16.0, 600, Align::Center, rect(p.x, p.y + 19.0, p.w, 22.0), white(1.0)); let x = rect(p.right() - 46.0, p.y + 15.0, 30.0, 30.0); c.fill(x, 15.0, white(0.14)); c.symbol("x.bold", x.mid(13.0, 13.0), white(0.9));
        if self.on == Sheet::Font { self.lay(w, h); self.pan.r = rect(p.x, p.y, p.w, self.high()); self.pan.draw(c); return; }
        let all = self.choices(&p); let full = self.face.used(); for (i, r) in all.iter().enumerate() { match self.on {
            Sheet::Adds => { let (k, n, z) = ADDS[i]; let on = self.face.adds.iter().any(|a| a == k); let can = on || full + 1 + z as usize <= 4; c.with(|c| { c.fade(if can { 1.0 } else { 0.35 }); add(c, k, *r, s); if on { let q = rect(r.right() - 17.0, r.y - 4.0, 21.0, 21.0); c.fill(q, 10.5, white(1.0)); c.symbol("check.bold", q.mid(12.0, 12.0), hex(0x17161a)); } word(c, &t(n), 11.5, 500, Align::Center, rect(r.x - 12.0, r.bottom() + 6.0, r.w + 24.0, 17.0), white(0.85)); }); }
            Sheet::Knob(k) => { let (id, n, sym) = KNOBS[i]; let on = self.face.knobs[k] == id; c.fill(*r, r.w / 2.0, white(if on { 0.95 } else { 0.14 })); c.symbol(sym, r.mid(25.0, 25.0), if on { hex(0x17161a) } else { white(1.0) }); word(c, &t(n), 12.0, 500, Align::Center, rect(r.x - 14.0, r.bottom() + 7.0, r.w + 28.0, 17.0), white(0.85)); } _ => {} } }
    }
}
/// The place of a knob on the lock.
pub fn knob(i: usize, w: f32, h: f32) -> Rect { let z = 54.0; rect(if i == 0 { 42.0 } else { w - 42.0 - z }, h - 104.0, z, z) }
fn minus(c: &mut Rec, x: f32, y: f32, k: f32) { if k < 0.01 { return; } let r = rect(x - 11.0, y - 11.0, 22.0, 22.0).zoom(k); c.glass(r, [r.w / 2.0; 4], Look { blur: 14.0, sat: 1.2, gain: 1.1, tint: white(0.72) }); c.fill(rect(r.cx() - 5.0 * k, r.cy() - 1.1, 10.0 * k, 2.2), 1.1, hex(0x17161a)); }
/// Letters, their weight, colours, how strong they are, and what they are made of.
fn sheet(f: &Face, a: &mut Acts) -> View {
    let mut faces = row().gap(8.0).pad4(20.0, 4.0, 20.0, 4.0); for c in gfx::CLOCKS { let on = c.0 == f.font; let act = a.on(Msg::Write("font".into(), c.0.into())); faces = faces.add(pile().size(66.0, 58.0).round(16.0).border(1.6, white(if on { 0.95 } else { 0.0 })).bg(white(if on { 0.12 } else { 0.0 })).press(0.93).feels("select").tap(act).key(("font", c.0)).add(text("12", 29.0).face(c.0).weight(f.heavy.clamp(c.2, c.3)).lines(1).col(white(1.0)).center())); }
    let mut inks = row().gap(13.0).pad4(20.0, 4.0, 20.0, 4.0); for c in INKS { let on = c == f.ink; let act = a.on(Msg::Write("ink".into(), c.to_string())); let dot = pile().size(30.0, 30.0).round(15.0).bg(if c == 0 { Fill::from(white(0.24)) } else { hex(c).into() }).border(1.0, white(0.22)).add_if(c == 0, || text("A", 15.0).weight(700).col(white(1.0)).center()); inks = inks.add(pile().size(40.0, 40.0).round(20.0).border(2.0, white(if on { 1.0 } else { 0.0 })).press(0.9).feels("select").tap(act).key(("ink", c)).add(dot)); }
    let c = gfx::CLOCKS.iter().find(|c| c.0 == f.font).unwrap_or(&gfx::CLOCKS[0]); let line = |low: &str, high: &str, v: f32, act: u32, k: &str| row().gap(13.0).fill_w().h(30.0).pad4(22.0, 0.0, 22.0, 0.0).key(("line", k)).add(symbol(low, 15.0).col(white(0.7))).add(slider(v, act).fill_w()).add(symbol(high, 20.0).col(white(0.7)));
    let heavy = (f.heavy - c.2.min(f.heavy)) as f32 / (c.3 - c.2) as f32; let (h, d, g) = (a.num("heavy"), a.num("deep"), a.num("glass")); let (x, y) = (t("Glass"), t("Solid"));
    column().gap(13.0).align(Side::Fill).fill_w().pad4(0.0, 56.0, 0.0, 16.0).add(scroll_x(faces).fill_w().h(66.0)).add(line("text-t", "text-t.bold", heavy, h, "heavy")).add(scroll_x(inks).fill_w().h(48.0)).add(line("drop", "drop.fill", f.deep, d, "deep")).add(row().fill_w().pad4(20.0, 4.0, 20.0, 0.0).add(segment(&[&x, &y], !f.glass as usize, g).fill_w()))
}
