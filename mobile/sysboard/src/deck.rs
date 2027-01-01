//! What a tile of the control centre has to say when it is held: the tile becomes a drop of glass that grows into a card with all of it.
//! Everything else steps back behind it; a tap beside the card, or the way back, lets it run into its tile again.
use crate::acts::{Acts, Msg};
use crate::host::Sys;
use crate::panel::Pan;
use crate::pic::{look, ramp};
use gfx::{hex, rect, white, Color, Rec, Rect};
use sysanim::{Anim, Spring};
use tongue::t;
use ui::*;

/// The tiles that have more to say, by the key of their view.
const TILES: [(&str, &str); 6] = [("net", "net"), ("music", "music"), ("sun.fill", "light"), ("speaker", "volume"), ("timer", "timer"), ("camera", "camera")];
pub struct Deck { pub what: &'static str, pub to: Rect, pub pan: Pan, drop: Liquid, /// how far the rest has stepped back
    k: Anim, from: Rect }
const RAD: f32 = 42.0;

/// The tile under the finger, if it has more to say.
pub fn under(ui: &Ui, x: f32, y: f32) -> Option<(&'static str, Rect)> {
    TILES.iter().find_map(|(k, what)| { let key = match *k { "sun.fill" | "speaker" => ui::key_of(("tall", Some(*k))), "timer" | "camera" => ui::key_of(("round", *k)), k => ui::key_of(("deck", k)) }; ui.rect_of(key).filter(|r| r.has(x, y)).map(|r| (*what, r)) })
}
/// A round button with its name below, and how it stands.
fn big(sym: &str, on: bool, c: Color, name: &str, now: &str, act: u32) -> View {
    let z = 66.0; column().gap(0.0).align(Side::Center).fill_w().key(("big", sym)).add(pile().size(z, z).round(z / 2.0).bg(if on { Fill::One(c.into()) } else { Fill::One(white(0.16).into()) }).press(1.08).light().tap(act).add(symbol(if on { format!("{sym}.fill") } else { sym.into() }, 29.0).col(if on { c.ink() } else { white(1.0) })))
        .add(space(8.0)).add(text(name, 13.5).weight(600).lines(1).fits().center().col(white(1.0))).add(text(now, 12.0).lines(1).center().col(white(0.6)))
}
fn view(what: &str, s: &Sys, wide: f32, a: &mut Acts) -> View {
    let on = |a: &mut Acts, k: &'static str| a.on(Msg::Flip(k)); let yes = |b: bool| t(if b { "On" } else { "Off" }); let blue = hex(0x2f8bf0); let violet = hex(0x7a5cff); let body = || column().gap(20.0).align(Side::Fill).fill().pad(22.0);
    match what {
        "net" => {
            let of = |b: bool, n: &String| if b && !n.is_empty() { n.clone() } else { yes(b) }; let mut v = vec![big("airplane", s.plane, hex(0xff9f0a), &t("Airplane mode"), &yes(s.plane), on(a, "plane"))];
            if s.cell_there { let c = s.cell && !s.plane; v.push(big("cell-signal-full", c, hex(0x32c75a), &t("Mobile data"), &of(c, &s.carrier), on(a, "cell"))); }
            v.push(big("wifi-high", s.wifi, hex(0xff0084), "Wi-Fi", &of(s.wifi, &s.net), on(a, "wifi"))); v.push(big("bluetooth", s.bt, blue, "Bluetooth", &of(s.bt, &s.dev), on(a, "bt"))); v.push(big("flower-lotus", s.petal, violet, "PetalDrop", &t(if s.petal { "Everyone nearby" } else { "Off" }), on(a, "petal")));
            if s.nfc_there { v.push(big("contactless-payment", s.nfc, blue, "NFC", &yes(s.nfc), on(a, "nfc"))); } body().spread(Spread::Center).add(columns(2).gap(22.0).fill_w().kids(v))
        }
        "light" | "volume" => {
            let bright = what == "light"; let v = if bright { s.light } else { s.volume }; let sym = if bright { "sun.fill" } else if v < 0.01 { "speaker-x.fill" } else { "speaker-high.fill" }; let act = a.num(if bright { "light" } else { "volume" });
            let bar = View::new(Kind::Slider { v, act, fat: true, up: true, symbol: sym.into(), marks: 0 }).w(118.0).h(286.0).round(40.0).key("bar"); let two = if bright { [big("moon-stars", s.dark, violet, &t("Dark"), &yes(s.dark), on(a, "dark")), big("sun-horizon", s.night, hex(0xffb800), &t("Night light"), &yes(s.night), on(a, "night"))] } else { [big("moon", s.focus, violet, &t("Focus"), &yes(s.focus), on(a, "focus")), big("gear-six", false, violet, &t("Sound"), &t("Settings"), a.on(Msg::Go("page".into(), "x>sound".into())))] };
            body().add(row().gap(0.0).fill_w().spread(Spread::Center).add(bar)).add(columns(2).gap(14.0).fill_w().kids(two))
        }
        "music" => {
            let (n, who, plays, at, long) = s.music.clone().unwrap_or((t("Not playing"), String::new(), false, 0.0, 0.0)); let k = |s: &str, z: f32, m: u32| pile().size(64.0, 64.0).round(32.0).press(1.14).light().tap(m).key(("m", s.split('-').next())).add(symbol(s, z).col(white(1.0)));
            let c = body().spread(Spread::Between).add(row().gap(14.0).fill_w().add(pile().size(72.0, 72.0).round(20.0).bg(white(0.16)).add(symbol("music-note.fill", 34.0).col(white(0.85)))).add(column().gap(2.0).fill_w().align(Side::Start).add(text(n, 18.0).weight(650).lines(2).col(white(1.0))).add_if(!who.is_empty(), || text(who, 14.5).lines(1).col(white(0.65)))));
            let said = |s: f32| { let s = s.max(0.0) as u32; text(format!("{}:{:02}", s / 60, s % 60), 11.5).digits().col(white(0.55)) };
            let c = if long > 1.0 { c.add(column().gap(6.0).align(Side::Fill).fill_w().add(pile().fill_w().h(6.0).round(3.0).bg(white(0.2)).align(Side::Start).add(pile().w((wide - 44.0) * (at / long).clamp(0.02, 1.0)).h(6.0).round(3.0).bg(white(0.95)).at(0.0, 0.5))).add(row().fill_w().spread(Spread::Between).add(said(at)).add(said(long)))) } else { c };
            c.add(row().gap(14.0).fill_w().spread(Spread::Center).add(k("skip-back.fill", 30.0, a.on(Msg::Media("prev")))).add(k(if plays { "pause.fill" } else { "play.fill" }, 44.0, a.on(Msg::Media("play")))).add(k("skip-forward.fill", 30.0, a.on(Msg::Media("next")))))
        }
        "timer" => {
            let one = |m: u32, a: &mut Acts| column().gap(0.0).align(Side::Center).spread(Spread::Center).size(78.0, 78.0).round(39.0).bg(white(0.16)).press(1.08).light().feels("light").tap(a.on(Msg::Go("word".into(), format!("clock timer:{}", m * 60)))).key(("min", m)).add(text(m.to_string(), 27.0).weight(600).digits().col(white(1.0))).add(text(t("min"), 11.5).col(white(0.6)));
            let of = |l: [u32; 3], a: &mut Acts| row().fill_w().spread(Spread::Between).kids(l.map(|m| one(m, a))); body().spread(Spread::Between).add(text(t("Timer"), 18.0).weight(650).center().col(white(1.0))).add(of([1, 3, 5], a)).add(of([10, 15, 30], a))
        }
        _ => {
            let line = |sym: &str, name: &str, w: &str, a: &mut Acts| row().gap(14.0).fill_w().h(58.0).pad2(10.0, 0.0).round(20.0).press(0.97).feels("light").tap(a.on(Msg::Go("word".into(), format!("camera {w}")))).key(("line", sym)).add(pile().size(40.0, 40.0).round(20.0).bg(white(0.16)).add(symbol(sym, 20.0).col(white(1.0)))).add(text(t(name), 16.5).weight(500).lines(1).col(white(1.0)));
            column().gap(2.0).align(Side::Fill).fill().pad(12.0).add(line("camera.fill", "Take a photo", "photo", a)).add(line("video-camera.fill", "Record a video", "film", a))
        }
    }
}
impl Deck {
    pub fn new(what: &'static str, from: Rect, s: &Sys, w: f32, h: f32, theme: Theme) -> Deck {
        let (wide, high) = match what { "net" => (w - 56.0, 76.0 + 114.0 * (4 + s.cell_there as usize + s.nfc_there as usize).div_ceil(2) as f32), "music" => (w - 56.0, if s.music.as_ref().is_some_and(|m| m.4 > 1.0) { 262.0 } else { 206.0 }), "timer" => (312.0f32.min(w - 56.0), 262.0), "camera" => (270.0, 142.0), _ => (264.0, 464.0) }; let high = high.min(h - 130.0);
        // as near to its tile as the edges allow
        let to = rect((from.cx() - wide / 2.0).clamp(28.0, w - 28.0 - wide), (from.cy() - high / 2.0).clamp(62.0, h - 62.0 - high), wide, high); let mut k = Anim::at(0.0).with(Spring::new(0.36, 0.95)).eps(0.002); k.set(1.0);
        Deck { what, to, pan: Pan::new(theme), drop: Liquid::new(from, to, RAD), k, from }
    }
    pub fn build(&mut self, s: &Sys) { let (w, to) = (self.what, self.to); let fresh = self.pan.ui.root.is_none(); self.pan.view(to, fresh, |a| view(w, s, to.w, a)); }
    pub fn shut(&mut self) { self.drop.shut(); self.pan.cancel(); self.k.set_with(0.0, Spring::new(0.28, 1.0)); }
    pub fn there(&self) -> bool { self.k.goal() > 0.5 }
    pub fn much(&self) -> f32 { self.k.val().clamp(0.0, 1.0) }
    pub fn over(&self) -> bool { !self.there() && self.k.val() < 0.004 && (self.drop.over() || !self.drop.moving()) }
    pub fn tick(&mut self, dt: f32) -> bool { self.k.tick(dt) | self.drop.tick(dt) | self.pan.ui.tick(dt) }
    /// The tile it came out of, and how much of that is missing.
    pub fn lent(&self) -> (Rect, f32) { (self.from, self.drop.lent()) }
    pub fn draw(&mut self, c: &mut Rec) {
        let r = self.to; let Deck { drop, pan, .. } = self; if drop.pour(c, look(true), [0.35, 30.0, 16.0], 0.26, &mut |c| pan.draw(c)) { return; }
        let k = self.k.val().clamp(0.0, 1.0); if k < 0.004 { return; } let f = self.from; c.with(|c| { c.fade(ramp(k, 0.05, 0.6)); c.zoom(0.6 + 0.4 * k, f.cx(), f.cy()); c.shadow(r, RAD, 60.0, 16.0, gfx::black(0.35), true); crate::pic::glass(c, r, RAD, true); self.pan.draw(c); });
    }
}
