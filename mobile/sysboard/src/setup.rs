//! The first meeting, on a phone: one page after the other, each about one thing. What this phone cannot do has no page,
//! and nothing on them speaks of how it is done.
use crate::acts::{Acts, Msg};
use crate::host::{Host, Sys};
use crate::me::Door;
use crate::panel::{self, Pan};
use crate::pic::*;
use crate::places::REGIONS;
use gfx::{black, hex, rect, white, Align, Rec};
use serde_json::{json, Value};
use sysanim::{Anim, Spring};
use tongue::{t, tf, LANGS};
use ui::*;

#[derive(Clone, Debug, PartialEq)]
pub enum S { Next, Back, Skip, Lang(String), Region(String), Zone(String), Find(String), Net(String), Word(String), Join, Short(bool), Again, Place, Id(I) }
/// The pages about astraID: at the door, at the number of the second step, making an account, at its words, at the way back
/// with those words, or in.
#[derive(Clone, Copy, Debug, Default, PartialEq)] pub enum P { #[default] In, Code, New, Words, Back, Here }
#[derive(Clone, Debug, PartialEq)] pub enum I { Go(P), Name(String), Mail(String), Word(String), Again(String), Code(String), Way(String), Other }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum St { Hello, Lang, Region, Zone, Sim, Wifi, Id, Active, /// (only from the settings: the code that there is)
    Old, Code, Finger, Face, Place, Terms, Moves, Done }
const ORDER: [St; 16] = [St::Hello, St::Lang, St::Region, St::Zone, St::Sim, St::Wifi, St::Id, St::Active, St::Old, St::Code, St::Finger, St::Face, St::Place, St::Terms, St::Moves, St::Done];
/// So long (seconds) a network is looked for before one may go on without.
const ALONE: f32 = 30.0;
/// So many letters a password has at least.
const LEAST: usize = 8;

#[derive(Default)]
pub struct Id { pub at: P, name: String, mail: String, word: String, again: String, code: String, way: String, /// the number came by mail
    post: bool, said: String, wrong: String, busy: u64, /// who is in (nobody: null)
    pub me: Value }
/// The activation: not asked, asked, answered, or not to be reached.
#[derive(Default, PartialEq, Debug)] enum Act { #[default] Not, Asks(u64), Yes, No(Value), Lost(String) }
pub struct Setup { /// what is behind is bright
    pub pale: bool, pub pan: Pan, at: usize, forth: bool, t: f32, here: f32, leave: Anim, card: Anim, shake: Anim, pub done: bool, find: String, lang: String, region: String, /// the country that was chosen when the page came: it stands first
    near: String, /// the network whose password is written
    /// which network was asked for last
    pub tried: String, net: String, word: String, typed: String, first: String, short: bool, wrong: String, /// there is a code since this page
    coded: bool, place: bool, pub id: Id, act: Act, /// so many times the server was not there
    lost: u32, pub door: Door, pub stale: bool, fresh: bool, began: bool, from: [f32; 2], side: bool, /// only to sign in, some time after the first start: it comes over what is there, and goes back to it
    only: bool, /// from the settings: "code" (another one), "nocode" (none any more), "finger", or about the PIN of the SIM card; and how long the code is that there is
    after: String, long: usize, /// the card has said yes: so long ago
    rest: f32, /// how much of the finger or the face is known, as it is shown: it grows
    far: Anim }

impl Id {
    fn pair(&self) -> bool { self.word.chars().count() >= LEAST && self.word == self.again }
    fn ok(&self) -> bool { let on = |s: &str| !s.trim().is_empty(); self.busy == 0 && match self.at { P::In => on(&self.mail) && !self.word.is_empty(), P::Code => on(&self.code), P::New => on(&self.name) && on(&self.mail) && self.pair(), P::Back => on(&self.mail) && on(&self.way) && self.pair(), P::Words | P::Here => true } }
    fn go(&mut self, p: P) { self.at = p; self.busy = 0; for s in [&mut self.wrong, &mut self.said, &mut self.word, &mut self.again, &mut self.code, &mut self.way] { s.clear(); } }
    fn asks(&self) -> Value { json!({ "do": match self.at { P::New => "new", P::Back => "back", _ => "enter" }, "name": self.name.trim(), "mail": self.mail.trim(), "word": self.word, "code": self.code.trim(), "words": self.way, "lang": tongue::which() }) }
    /// The answer. true: somebody is in, and it can go on.
    fn heard(&mut self, r: Result<Value, String>) -> bool {
        self.busy = 0; match (self.at, r) {
            (P::New, Ok(v)) => { self.me = v["me"].clone(); self.go(P::Words); self.way = v["words"].as_str().unwrap_or("").into(); }
            (P::Back, Ok(_)) => { self.go(P::In); self.said = t("Your password was changed. Sign in with the new one."); }
            (_, Ok(v)) => { self.me = v["me"].clone(); self.go(P::Here); return true; }
            (_, Err(e)) if e == "code" || e == "mail" => { self.post = e == "mail"; self.at = P::Code; self.wrong.clear(); }
            (_, Err(e)) => { self.wrong = t(if e == "device" { "This phone was refused" } else { &e }); self.code.clear(); }
        } false
    }
}
/// Why the server refuses a phone, in words.
fn why(k: &str) -> &'static str { match k { "accounts" => "An unusual number of accounts was created on this phone.", "evasion" => "Several suspended accounts were used on this phone.", "guessing" => "Too many incorrect passwords were entered on this phone.", "crowd" => "Too many phones were activated from this network today. Try again tomorrow.", _ => "The server did not accept this phone." } }
/// Codes that everybody tries first: all the same, or one after the other.
fn easy(c: &str) -> bool { let b = c.as_bytes(); let step = |d: i32| b.windows(2).all(|w| w[1] as i32 - w[0] as i32 == d); step(0) || step(1) || step(-1) }

impl Setup {
    pub fn new(theme: Theme, lang: &str) -> Setup {
        let z = |s: Spring| Anim::at(0.0).with(s).eps(0.001); let region = crate::places::for_lang(lang).0.to_string();
        Setup { pale: false, pan: Pan::new(Theme { dark: true, ..theme }), at: 0, forth: true, t: 0.0, here: 0.0, leave: z(Spring::new(0.7, 0.95)), card: z(Spring::new(0.6, 0.95)), shake: Anim::at(0.0).with(Spring::new(0.22, 0.22)).eps(0.05), done: false, find: String::new(), lang: lang.into(), region, near: String::new(), tried: String::new(), net: String::new(), word: String::new(), typed: String::new(), first: String::new(), short: false, wrong: String::new(), coded: false, place: true, id: Id::default(), act: Act::Not, lost: 0, door: Door::default(), stale: true, fresh: true, began: false, from: [0.0; 2], side: false, only: false, after: String::new(), long: 6, rest: 0.0, far: Anim::at(0.0).with(Spring::new(0.55, 0.9)).eps(0.002) }
    }
    /// Later, from the settings: the astraID and the activation, and nothing else.
    pub fn again(theme: Theme, lang: &str) -> Setup { let mut s = Setup::new(theme, lang); s.only = true; s.at = ORDER.iter().position(|x| *x == St::Id).unwrap_or(0); s.card.snap(1.0); s.leave.snap(1.0); s.leave.set(0.0); s }
    /// From the settings: a new code, none any more, or a finger. Whoever wants that has to know the code that there is.
    pub fn guard(theme: Theme, lang: &str, what: &str, s: &Sys) -> Setup { let mut p = Setup::again(theme, lang); p.after = what.into(); p.long = s.digits.clamp(4, 16); let st = if s.code { St::Old } else { St::Code }; p.at = ORDER.iter().position(|x| *x == st).unwrap_or(0); p }
    /// About the SIM card, any time: "sim" opens it, "simon" and "simoff" say whether it asks for its PIN, "simnew" gives it another one.
    pub fn about_sim(theme: Theme, lang: &str, what: &str) -> Setup { let mut p = Setup::again(theme, lang); p.after = what.into(); p.at = ORDER.iter().position(|x| *x == St::Sim).unwrap_or(0); p }
    /// What the pad of the SIM card is for just now: "pin", "puk", "new" (another PIN), "again" (the same once more), "" (nothing is asked for).
    fn wants(&self, s: &Sys) -> &'static str {
        let two = if self.word.is_empty() { "new" } else { "again" }; match self.after.as_str() { "simon" | "simoff" | "simnew" if s.sim_said == "ok" => "", "simon" | "simoff" => "pin", "simnew" => if self.first.is_empty() { "pin" } else { two }, _ => match s.sim.as_str() { "pin" => "pin", "puk" => if self.first.is_empty() { "puk" } else { two }, _ => "" } }
    }
    /// The number is there.
    fn number(&mut self, h: &mut dyn Host) {
        let k = self.wants(h.sys()); if h.sys().sim_said == "asks" || self.typed.len() < if k == "puk" { 8 } else { 4 } { return; } let x = std::mem::take(&mut self.typed); self.wrong.clear(); self.stale = true;
        let say = match (k, self.after.as_str()) { ("pin", "simnew") | ("puk", _) => { self.first = x; h.sys_mut().sim_said.clear(); return; } ("pin", a) => format!("{} {x}", match a { "simon" => "on", "simoff" => "off", _ => "pin" }), ("new", _) => { self.word = x; return; }
            _ if x != self.word => { self.word.clear(); self.shake.kick(900.0); ui::feel("error"); self.wrong = t("The PINs are not the same. Try again."); return; } (_, a) => format!("{} {} {x}", if a == "simnew" { "new" } else { "puk" }, self.first) };
        self.first.clear(); self.word.clear(); h.sys_mut().sim_said = "asks".into(); h.go("first", &format!("sim {say}"));
    }
    /// Whether that was the code. false: it was not asked for here.
    pub fn answer(&mut self, right: bool, h: &mut dyn Host) -> bool { if self.done || self.page() != St::Old { return false; } self.stale = true; if right { self.wrong.clear(); self.guarded(h); } else { self.shake.kick(900.0); ui::feel("error"); self.wrong = t("Incorrect passcode. Try again."); } true }
    fn guarded(&mut self, h: &mut dyn Host) {
        let to = match (self.page(), self.after.as_str()) { (St::Old, "code") => St::Code, (St::Old | St::Code, "finger") => St::Finger, (St::Old | St::Code, "face") => St::Face, (St::Old, "nocode") => { h.go("first", "nocode"); St::Done } _ => St::Done };
        if to == St::Done { h.go("first", "over"); h.go("sound", "start"); return self.end(); } learn(to, h); self.at = ORDER.iter().position(|x| *x == to).unwrap_or(0); self.forth = true; self.typed.clear(); self.first.clear(); self.wrong.clear(); self.stale = true;
    }
    fn end(&mut self) { if !self.done { self.done = true; self.began = !self.only; self.leave.set(1.0); self.pan.ui.focus = 0; } }
    pub fn page(&self) -> St { ORDER[self.at] }
    /// Its pages lie over the picture, and darken it.
    pub fn veils(&self) -> bool { self.card.val() > 0.4 && self.leave.val() < 0.5 }
    /// It stands before everything: nothing behind it is seen.
    pub fn covers(&self) -> bool { self.leave.val() < 0.001 }
    pub fn gone(&self) -> bool { self.done && self.leave.val() > 0.995 }
    /// It has just begun to leave.
    pub fn leave_began(&mut self) -> bool { std::mem::take(&mut self.began) }
    pub fn writes(&self) -> bool { !self.done && self.pan.ui.focus != 0 }
    /// Pages about something that is not there, or that is settled, are passed over.
    fn has(&self, st: St, s: &Sys) -> bool { match st { St::Old => false, St::Zone => s.zones.len() > 1, St::Sim => !s.sim.is_empty(), St::Active => self.id.me.is_object(), St::Finger => s.finger_there && (self.coded || s.code), St::Face => s.face_there && (self.coded || s.code), St::Code => self.coded || !s.code, _ => true } }
    fn ok(&self, s: &Sys) -> bool { match self.page() { St::Zone => s.zones.iter().any(|z| z.on), St::Wifi => s.online || self.alone(s), St::Id => self.id.ok(), St::Active => self.act == Act::Yes, St::Code | St::Old => false, St::Sim => s.sim_said != "asks", _ => true } }
    /// No network is there, and it has been tried for a while.
    fn alone(&self, s: &Sys) -> bool { !s.online && s.joining.is_empty() && self.net.is_empty() && self.here > ALONE }
    fn turn(&mut self, forth: bool, h: &mut dyn Host) {
        if self.after.starts_with("sim") { h.go("first", "over"); if forth { ui::feel("heavy"); } self.stale = true; return self.end(); }
        if !self.after.is_empty() { if forth { return self.guarded(h); } h.go("first", "still"); h.go("first", "over"); self.stale = true; return self.end(); }
        if self.only && (!forth || self.page() == St::Active || !self.has(St::Active, h.sys())) { self.stale = true; return self.end(); }
        let mut i = self.at; loop { if forth { if i + 1 >= ORDER.len() { break; } i += 1; } else { if i <= 1 { i = 0; break; } i -= 1; } if self.has(ORDER[i], h.sys()) { break; } }
        self.at = i; self.forth = forth; self.here = 0.0; self.find.clear(); self.typed.clear(); self.first.clear(); self.wrong.clear(); self.net.clear(); self.word.clear(); self.pan.ui.focus = 0; self.card.set((i > 0) as u8 as f32); self.stale = true;
        h.go("first", "still"); match ORDER[i] { St::Zone | St::Region => { self.near = self.region.clone(); h.go("first", &format!("region {}", self.region)); } St::Wifi => h.go("first", "nets"), St::Active if self.act != Act::Yes => self.activate(), x => learn(x, h) }
        ui::feel("light"); h.go("first", &format!("page {:?}", ORDER[i]));
    }
    fn activate(&mut self) { self.act = Act::Asks(self.door.ask(json!({ "do": "activate", "lang": tongue::which() }))); self.stale = true; }
    fn digits(&self) -> usize { if self.page() == St::Old { self.long } else if self.short { 4 } else { 6 } }
    /// A key of the pad: of the new code, or of the number of the SIM.
    fn digit(&mut self, d: Option<char>, h: &mut dyn Host) {
        self.stale = true; let sim = self.page() == St::Sim; let Some(d) = d else { self.typed.pop(); return }; if self.typed.len() >= if sim { 8 } else { self.digits() } { return; } self.typed.push(d); self.wrong.clear(); if sim || self.typed.len() < self.digits() { return; }
        let c = std::mem::take(&mut self.typed); if self.page() == St::Old { h.go("first", &format!("old {c}")); if let Some(y) = h.code(&c) { self.answer(y, h); } return; } if self.first.is_empty() { if easy(&c) { self.wrong = t("This passcode is easy to guess."); } self.first = c; } else if self.first == c { h.go("first", &format!("code {c}")); self.first.clear(); self.coded = true; self.turn(true, h); } else { self.first.clear(); self.shake.kick(900.0); ui::feel("error"); self.wrong = t("The passcodes are not the same. Try again."); }
    }
    pub fn does(&mut self, m: Msg, h: &mut dyn Host) {
        self.stale = true; let m = match m { Msg::Setup(m) => m, Msg::Digit(d) => return self.digit(Some(d), h), Msg::Erase => return self.digit(None, h), _ => return };
        match m {
            S::Next => { let s = h.sys().clone(); if !self.ok(&s) { return; } match self.page() {
                St::Done => { if !self.done { self.end(); h.go("first", "done"); h.go("sound", "start"); } return; }
                St::Id if self.id.at == P::Words => { self.id.go(P::Here); } St::Id if self.id.at != P::Here => { self.id.wrong.clear(); self.id.said.clear(); let w = self.id.asks(); self.id.busy = self.door.ask(w); self.pan.ui.focus = 0; return; }
                St::Sim if !self.wants(&s).is_empty() => return self.number(h), St::Face if s.enroll.0.is_empty() => return look(h),
                St::Place => h.go("first", if self.place { "place 1" } else { "place 0" }), _ => {} } self.turn(true, h); }
            S::Skip if !self.after.is_empty() => self.turn(false, h),
            S::Skip => { if self.page() == St::Id { self.id.go(P::In); } if self.page() == St::Place { h.go("first", "place 0"); } self.turn(true, h); }
            S::Back => { if self.page() == St::Code && !self.first.is_empty() { self.first.clear(); self.typed.clear(); self.wrong.clear(); return; } if self.page() == St::Id && !matches!(self.id.at, P::In | P::Here | P::Words) { return self.id.go(P::In); } if self.page() == St::Id && self.id.at == P::Words || self.page() == St::Done { return; } self.turn(false, h); }
            S::Lang(l) => { tongue::set(&l); self.region = crate::places::for_lang(&l).0.into(); h.go("first", &format!("lang {l}")); self.lang = l; } S::Region(r) => { h.go("first", &format!("region {r}")); self.region = r; }
            S::Zone(z) => { for x in &mut h.sys_mut().zones { x.on = x.id == z; } h.go("first", &format!("zone {z}")); } S::Find(s) => self.find = s,
            S::Net(n) => { self.word.clear(); let net = h.sys().nets.iter().find(|x| x.name == n).cloned(); let Some(net) = net else { return }; /* (the one it is joined to: then there is nothing left to do here) */ if net.on { return if h.sys().online { self.turn(true, h) }; } h.sys_mut().join_wrong.clear(); if net.locked && !net.known { self.net = n; feel("light"); } else { self.net.clear(); self.tried = n.clone(); join(h, &n, ""); } }
            S::Word(s) => self.word = s, S::Join => { if self.word.chars().count() >= 8 { self.pan.ui.focus = 0; let n = if self.net.is_empty() { self.tried.clone() } else { self.net.clone() }; self.tried = n.clone(); join(h, &n, &self.word); } }
            S::Short(b) => { self.short = b; self.typed.clear(); self.first.clear(); } S::Again => match self.page() { St::Finger => learn(St::Finger, h), St::Face => look(h), _ => self.activate() }, S::Place => self.place = !self.place,
            S::Id(i) => match i { I::Go(p) => { self.id.go(p); self.pan.ui.focus = 0; } I::Name(s) => self.id.name = s, I::Mail(s) => self.id.mail = s, I::Word(s) => self.id.word = s, I::Again(s) => self.id.again = s, I::Code(s) => self.id.code = s, I::Way(s) => self.id.way = s, I::Other => { self.door.ask(json!({ "do": "leave" })); self.act = Act::Not; self.id.me = Value::Null; self.id.go(P::In); } },
        }
    }
    /// What came back from the server.
    fn hear(&mut self, h: &mut dyn Host) {
        while let Some((n, r)) = self.door.heard() { self.stale = true;
            if n == self.id.busy && n != 0 { let on = self.id.heard(r); if on && self.page() == St::Id { let s = h.sys_mut(); s.who = self.id.me["name"].as_str().unwrap_or("").into(); s.mail = self.id.me["mail"].as_str().unwrap_or("").into(); self.turn(true, h); } }
            else if self.act == Act::Asks(n) { self.act = match r { Ok(v) if v["state"] == "active" => Act::Yes, Ok(v) => Act::No(v), Err(e) => { self.lost += 1; Act::Lost(e) } }; if self.act == Act::Yes { h.sys_mut().active = true; ui::feel("heavy"); } }
        }
    }
    pub fn key(&mut self, k: &Key, h: &mut dyn Host) {
        if k.name == "escape" { return self.does(Msg::Setup(S::Back), h); } if matches!(self.page(), St::Code | St::Old | St::Sim) { if let Some(d) = k.text.chars().next().filter(char::is_ascii_digit) { self.digit(Some(d), h); } else if k.name == "backspace" { self.digit(None, h); } return; }
        if k.name == "enter" && self.pan.ui.focus != 0 { if self.page() == St::Wifi { return self.does(Msg::Setup(S::Join), h); } if self.page() == St::Id { if self.ok(h.sys()) { return self.does(Msg::Setup(S::Next), h); } self.pan.ui.key(&Key::plain("tab")); } else { self.pan.ui.focus = 0; } self.stale = true; return; }
        self.pan.ui.key(k); self.take(h);
    }
    fn take(&mut self, h: &mut dyn Host) { for m in self.pan.take() { self.does(m, h); } }
    pub fn down(&mut self, x: f32, y: f32, h: &mut dyn Host) { self.from = [x, y]; self.side = x < 22.0; if !self.side && !self.done { self.pan.down(x, y); } self.take(h); }
    pub fn moved(&mut self, x: f32, y: f32, h: &mut dyn Host) { if !self.side { self.pan.moved(x, y); } self.take(h); }
    pub fn up(&mut self, x: f32, y: f32, h: &mut dyn Host) { if std::mem::take(&mut self.side) { if x - self.from[0] > 60.0 { self.does(Msg::Setup(S::Back), h); } return; } self.pan.up(x, y); self.take(h); }
    pub fn cancel(&mut self) { self.side = false; self.pan.cancel(); }
    pub fn tick(&mut self, dt: f32, w: f32, h: f32, host: &mut dyn Host) -> bool {
        if self.after.starts_with("sim") && !self.done { if self.wants(host.sys()).is_empty() { self.rest += dt; if self.rest > 1.5 { self.turn(true, host); } } else { self.rest = 0.0; } }
        self.t += dt; let was = self.here; self.here += dt; if was <= ALONE && self.here > ALONE { self.stale = true; } self.hear(host); if matches!(self.page(), St::Finger | St::Face) { let e = &host.sys().enroll; self.far.set(if e.0 == "done" { 1.0 } else { e.1.clamp(0.0, 1.0) }); if self.far.tick(dt) || self.page() == St::Face && e.0 == "goes" { self.stale = true; } } /* (joined: the form goes. Being online is not enough, that may be the SIM) */ if self.page() == St::Wifi && !self.net.is_empty() && host.sys().nets.iter().any(|n| n.on && n.name == self.net) { self.net.clear(); self.stale = true; }
        if std::mem::take(&mut self.stale) { let s = host.sys().clone(); let r = rect(0.0, 0.0, w, h - s.keys); let f = std::mem::take(&mut self.fresh); let mut a = Acts::default(); let v = self.view(&s, w, r.h, &mut a); self.pan.view(r, f, |o| { *o = a; v }); }
        self.leave.tick(dt) | self.card.tick(dt) | self.shake.tick(dt) | self.pan.ui.tick(dt) | matches!(self.page(), St::Hello | St::Done | St::Wifi | St::Finger | St::Face) | (self.id.busy != 0) | matches!(self.act, Act::Asks(_))
    }
    /// `back`: what lies behind (the wallpaper) is drawn already.
    pub fn draw(&mut self, c: &mut Rec, w: f32, h: f32) {
        let l = self.leave.val().clamp(0.0, 1.0); let k = self.card.val().clamp(0.0, 1.0); veil(c, rect(0.0, 0.0, w, h), k * (1.0 - l), if self.pale { 0.8 } else { 0.58 });
        c.with(|c| { c.shift(0.0, if self.only { l * h * 0.35 } else { -l * h * 0.5 }); c.fade(1.0 - ramp(l, 0.0, 0.6));
            if k < 0.98 { let per = 3.2; let n = (self.t / per) as usize; let q = self.t % per; let a = soft(ramp(q, 0.0, 0.7)) * (1.0 - soft(ramp(q, per - 0.6, per))); let first = LANGS.iter().position(|x| x.0 == self.lang).unwrap_or(0); let hi = LANGS.iter().filter(|x| x.0 != "es-419").cycle().nth(if n == 0 { first.min(5) } else { first.min(5) + n }).map_or("Hello", |x| x.2); c.with(|c| { c.fade((1.0 - k * 1.6).clamp(0.0, 1.0) * a); c.shift(0.0, -k * 60.0 + (1.0 - soft(ramp(q, 0.0, 0.9))) * 14.0); word(c, hi, 60.0, 600, Align::Center, rect(0.0, h * 0.36, w, 84.0), crate::home::ink(self.pale, 1.0)); }); }
            let x = self.shake.val(); c.shift(x, 0.0); self.pan.draw(c); });
    }

    fn view(&self, s: &Sys, w: f32, h: f32, a: &mut Acts) -> View {
        let set = |a: &mut Acts, m: S| a.on(Msg::Setup(m)); let ok = self.ok(s); let accent = hex(0xff0084); let st = self.page(); let tight = s.keys > 1.0;
        let pill = |words: String, ok: bool, act: u32| pile().fill_w().h(54.0).round(27.0).bg(if ok { Col::from(Tone::Bright) } else { white(0.13).into() }).press(if ok { 0.97 } else { 1.0 }).light().tap(if ok { act } else { 0 }).key("pill").add(text(words, 17.0).weight(600).col(white(if ok { 1.0 } else { 0.45 })).center());
        let quiet = |words: String, act: u32| text(words, 15.5).weight(500).col(white(0.78)).center().pad2(14.0, 9.0).press(0.95).tap(act); let small = |x: String| text(x, 13.5).lead(1.4).col(white(0.6)).center().fill_w();
        let plate = |v: Vec<View>| { let n = v.len(); let mut c = column().gap(0.0).align(Side::Fill).fill_w(); for (i, r) in v.into_iter().enumerate() { c = c.add(r); if i + 1 < n { c = c.add(pile().fill_w().h(1.0).pad4(18.0, 0.0, 0.0, 0.0).add(pile().fill_w().h(1.0).bg(white(0.09)))); } } column().align(Side::Fill).fill_w().add(c).round(26.0).bg(white(0.1)).border(1.0, white(0.08)).clip() };
        let list = |v: Vec<View>| scroll(column().align(Side::Fill).fill_w().pad4(0.0, 2.0, 0.0, 16.0).add(plate(v))).fill();
        let pick = |id: &str, on: bool, left: Option<View>, name: &str, sub: String, act: u32| row().gap(13.0).fill_w().min_h(54.0).pad4(18.0, 6.0, 16.0, 6.0).press(0.985).light().tap(act).key(("pick", id)).kids(left).add(column().gap(1.0).fill_w().align(Side::Fill).add(text(name, 16.5).weight(500).lines(1).col(white(1.0))).add_if(!sub.is_empty(), || text(sub, 13.0).lines(1).col(white(0.6)))).kids(on.then(|| symbol("check.bold", 17.0).col(accent.lighter(0.25)).trans(Trans::Zoom).key("on")));
        let input = |v: &str, hint: &str, hide: bool, act: u32, focus: bool| { let mut f = field(v, t(hint), act).fill_w(); if let Kind::Field { secret, bare, size, .. } = &mut f.kind { *secret = hide; *bare = true; *size = 16.5; } if focus { f = f.focus(); } if hint == "Mail address" { f = f.mail(); } row().fill_w().h(54.0).pad4(18.0, 0.0, if hide { 3.0 } else { 14.0 }, 0.0).round(18.0).bg(white(0.12)).border(1.0, white(0.1)).key(("in", hint)).add(f) };
        let find = |a: &mut Acts, hint: &str| input(&self.find, hint, false, a.text(|x| Msg::Setup(S::Find(x))), false); let hit = |x: &str| self.find.trim().is_empty() || x.to_lowercase().contains(&self.find.trim().to_lowercase()); let mid = |v: View| column().gap(12.0).align(Side::Center).spread(Spread::Center).fill().add(v);
        let mut next = t("Continue"); let mut skip: Option<String> = None; let mut show = true; let spot = s.spot(w, s.keys + h); let say_of = |e: &(String, f32)| (e.0.clone(), e.1 > 0.0);
        let (icon, title, sub, body): (&str, String, String, View) = match st {
            St::Hello => return column().fill().align(Side::Fill).spread(Spread::End).pad4(24.0, 0.0, 24.0, 34.0).add(pill(t("Get Started"), true, set(a, S::Next)).enter(Trans::Up).exit(Trans::Fade)).key("hello"),
            St::Lang => ("translate.bold", t("Choose your language"), String::new(), list(LANGS.iter().map(|l| pick(l.0, self.lang == l.0, None, l.1, String::new(), set(a, S::Lang(l.0.into())))).collect())),
            St::Region => ("globe-hemisphere-west.fill", t("Country or region"), String::new(), column().gap(12.0).align(Side::Fill).fill().add(find(a, "Search for a country")).add(list(REGIONS.iter().filter(|r| r.0 == self.near).chain(REGIONS.iter().filter(|r| r.0 != self.near)).map(|r| (r.0, t(r.1))).filter(|r| hit(&r.1)).map(|r| pick(r.0, self.region == r.0, None, &r.1, String::new(), set(a, S::Region(r.0.into())))).collect()))),
            St::Zone => ("clock.fill", t("Time Zone"), t("Used to set the time and show the weather."), column().gap(12.0).align(Side::Fill).fill().add(find(a, "Search for a city")).add(list(s.zones.iter().filter(|z| hit(&z.name)).map(|z| pick(&z.id, z.on, None, &z.name, z.now.clone(), set(a, S::Zone(z.id.clone())))).collect()))),
            St::Sim => {
                let lay = |sym: &str, c: u32, x: String, y: String| mid(symbol(sym, 78.0).col(hex(c))).add(text(x, 19.0).weight(600).col(white(1.0)).center()).add_if(!y.is_empty(), || small(y)); let k = self.wants(s); let left = s.sim_left.to_string(); let no = s.sim_said == "no" || s.sim_left > 0 && s.sim_left < 3; let mine = self.after.starts_with("sim");
                let mut sub = match k { "pin" if no && s.sim_left > 0 => tf("The PIN is not right. Attempts left: {}", &left), "pin" if no => t("The PIN is not right."), "pin" => t("Enter the PIN of your SIM card."), "puk" if s.sim_said == "no" => tf("The PUK is not right. Attempts left: {}", &left), "puk" => t("The SIM card is locked. Your operator has the PUK that opens it."), "new" => t("Choose a new PIN of 4 to 8 digits."), "again" => t("Enter the new PIN once more."), _ => t("For calls, messages and the internet on the move.") };
                if !self.wrong.is_empty() { sub = self.wrong.clone(); } if !k.is_empty() { skip = Some(t(if mine && self.after != "sim" { "Cancel" } else { "Not now" })); if k == "pin" && matches!(self.after.as_str(), "" | "sim") { next = t("Unlock"); } }
                let v = if !k.is_empty() { mid(panel::code(self.typed.len(), self.typed.len().max(if k == "puk" { 8 } else { 4 }), "", false, a)) } else if mine && self.after != "sim" { sub.clear(); lay("check-circle.fill", 0x30d158, match self.after.as_str() { "simon" => t("The SIM card asks for its PIN after a restart."), "simoff" => t("The SIM card no longer asks for a PIN."), _ => t("The PIN is changed.") }, String::new()) }
                    else { match s.sim.as_str() { "ready" => lay("check-circle.fill", 0x30d158, if s.carrier.is_empty() { t("Connected") } else { s.carrier.clone() }, String::new()), "shut" => lay("lock-key.fill", 0xff9f0a, t("This SIM card is locked"), t("Your operator can help you unlock it. The phone works without it too.")), _ => lay("sim-card.fill", 0x8e8e93, t("No SIM card"), t("Insert one now or later, whenever you like.")) } };
                ("cell-signal-full.fill", if mine && self.after != "sim" { t("SIM PIN") } else { t("Mobile network") }, sub, v)
            }
            St::Wifi => { let mut v = vec![]; for n in &s.nets { let busy = s.joining == n.name; let sign = symbol(match n.bars { 3.. => "wifi-high.bold", 2 => "wifi-medium.bold", _ => "wifi-low.bold" }, 21.0).col(white(0.9)); let state = if n.on { t("Connected") } else if busy { t("Connecting…") } else { String::new() }; let mut r = pick(&n.name, n.on, Some(sign), &n.name, state, set(a, S::Net(n.name.clone()))); if busy { r = r.add(ring(None, 20.0).col(white(0.8))); } else if n.locked && !n.on { r = r.add(symbol("lock-simple.fill", 15.0).col(white(0.5))); } v.push(r);
                let bad = !s.join_wrong.is_empty() && self.tried == n.name && !n.on; if bad && !n.locked && !busy { v.push(text(t("Could not connect. Try again, or move closer to the router."), 13.5).col(Tone::Alarm).pad4(18.0, 0.0, 18.0, 10.0).key("bad")); }
                if (self.net == n.name || bad && n.locked) && !busy { let on = self.word.chars().count() >= 8; v.push(column().gap(10.0).align(Side::Fill).fill_w().pad4(14.0, 10.0, 14.0, 14.0).key("word").trans(Trans::Grow).add(input(&self.word, "Password", true, a.text(|x| Msg::Setup(S::Word(x))), true)).add_if(bad, || text(t(&s.join_wrong), 13.5).col(Tone::Alarm)).add(pill(t("Connect"), on, set(a, S::Join)).h(46.0).key("join"))); } }
                if v.is_empty() { v.push(row().gap(13.0).fill_w().h(56.0).pad4(18.0, 0.0, 16.0, 0.0).key("looks").add(ring(None, 20.0).col(white(0.8))).add(text(t("Looking for networks…"), 16.0).col(white(0.7)))); } if self.alone(s) { skip = Some(t("Do it later")); show = false; } ("wifi-high.bold", t("Choose a Wi-Fi network"), if s.online && s.nets.iter().all(|n| !n.on) { t("Your phone is already connected.") } else { t("Your phone needs the internet to be set up.") }, list(v)) }
            St::Id => { let i = &self.id; let mut c = column().gap(11.0).align(Side::Fill).fill_w(); let f = |a: &mut Acts, v: &str, hint: &str, hide: bool, g: fn(String) -> Msg| input(v, hint, hide, a.text(g), false); if !i.said.is_empty() { c = c.add(small(i.said.clone()).key("said")); } let mut hint = String::new();
                let long = || t("One account for your contacts, notes, photos and settings on all your devices. Everything is encrypted before it leaves this phone: only you can read it."); let (icon, title, sub) = match i.at {
                    P::In => { next = t("Sign In"); c = c.add(f(a, &i.mail, "Mail address", false, |s| Msg::Setup(S::Id(I::Mail(s))))).add(f(a, &i.word, "Password", true, |s| Msg::Setup(S::Id(I::Word(s))))); if !tight { c = c.add(space(4.0)).add(pile().fill_w().add(quiet(t("Create an astraID…"), set(a, S::Id(I::Go(P::New)))))).add(pile().fill_w().add(quiet(t("Forgot your password?"), set(a, S::Id(I::Go(P::Back)))))).add(space(4.0)).add(small(t("Your phone is activated as soon as you sign in."))); } ("user-circle.fill", t("Sign in with your astraID"), long()) }
                    P::Code => { c = c.add(input(&i.code, "000000", false, a.text(|s| Msg::Setup(S::Id(I::Code(s)))), true)); ("shield-check.fill", t("Two-Step Verification"), if i.post { tf("A code was sent to {}.", i.mail.trim()) } else { t("Enter the 6-digit code from your authenticator app.") }) }
                    P::New | P::Back => { let new = i.at == P::New; next = t(if new { "Create" } else { "Save" }); c = if new { c.add(f(a, &i.name, "Name", false, |s| Msg::Setup(S::Id(I::Name(s))))).add(f(a, &i.mail, "Mail address", false, |s| Msg::Setup(S::Id(I::Mail(s))))) } else { c.add(f(a, &i.mail, "Mail address", false, |s| Msg::Setup(S::Id(I::Mail(s))))).add(f(a, &i.way, "XXXX XXXX XXXX XXXX …", false, |s| Msg::Setup(S::Id(I::Way(s))))) }; c = c.add(f(a, &i.word, if new { "Password" } else { "New password" }, true, |s| Msg::Setup(S::Id(I::Word(s))))).add(f(a, &i.again, "Confirm password", true, |s| Msg::Setup(S::Id(I::Again(s)))));
                        if !i.word.is_empty() && i.word.chars().count() < LEAST { hint = t("At least 8 characters."); } else if !i.again.is_empty() && i.word != i.again { hint = t("The two passwords are not the same."); } if new { ("user-circle.fill", t("Create an astraID"), long()) } else { ("key.fill", t("A new password"), t("The recovery words you saved when you created your astraID.")) } }
                    P::Words => { next = t("I Have Saved These Words"); let w: Vec<&str> = i.way.split(['-', ' ']).filter(|w| !w.is_empty()).collect(); c = c.add(column().gap(12.0).align(Side::Center).fill_w().pad(22.0).round(26.0).bg(white(0.1)).border(1.0, white(0.08)).kids(w.chunks(2).map(|l| text(l.join("    "), 21.0).weight(600).col(white(1.0)).center()))); ("key.fill", t("Save Your Recovery Words"), t("These words are the only way to recover your account if you forget your password. astra does not keep a copy of them.")) }
                    P::Here => { c = c.align(Side::Center).add(space(20.0)).add(symbol("check-circle.fill", 78.0).col(hex(0x30d158))).add(text(i.me["name"].as_str().unwrap_or("").to_string(), 20.0).weight(600).col(white(1.0)).center()).add(small(i.me["mail"].as_str().unwrap_or("").into())).add(quiet(t("Use another account"), set(a, S::Id(I::Other)))); ("user-circle.fill", t("Sign in with your astraID"), t("You are signed in.")) }
                }; if !matches!(i.at, P::Words | P::Here) { skip = Some(t("Do it later")); } let bad = if i.wrong.is_empty() { hint } else { i.wrong.clone() }; if !bad.is_empty() { c = c.add(text(bad, 14.0).lead(1.4).col(Tone::Alarm).center().fill_w().key("bad")); } if i.busy != 0 { c = c.add(row().fill_w().add(gap()).add(ring(None, 24.0).col(white(0.9))).add(gap()).key("busy")); }
                (icon, title, if tight { String::new() } else { sub }, scroll(c.key(("id", i.at as u32))).fill()) }
            St::Active => { let lay = |v: View, x: String, y: String| mid(v).add(space(4.0)).add(text(x, 20.0).weight(600).col(white(1.0)).center()).add(small(y)); let big = |n: &str, c: u32| symbol(n, 84.0).col(hex(c)).trans(Trans::Zoom).key(("big", n.to_string())); let v = match &self.act {
                Act::Not | Act::Asks(_) => lay(ring(None, 54.0).col(white(0.9)), t("One moment…"), t("Registering your phone with the activation server.")).key("asks"), Act::Yes => lay(big("check-circle.fill", 0x30d158), t("Your phone is activated"), t("The Market, astraID and all other astra Services are ready for you.")).key("yes"),
                Act::No(v) => { skip = Some(t("Continue without")); show = false; lay(big("shield-warning.fill", 0xff9f0a), t("This phone cannot be activated"), t(why(v["why"].as_str().unwrap_or("")))).add(small(t("You can use the phone, but not the Market, astraID and the other astra Services."))).key("no") }
                Act::Lost(e) => { if self.lost > 2 { skip = Some(t("Do it later")); } show = false; lay(big("cloud-slash.fill", 0x8e8e93), t("The server cannot be reached"), if self.lost > 2 { t("Your phone will be activated automatically as soon as possible. Until then, astra services are unavailable.") } else { t(e) }).add(space(8.0)).add(pill(t("Try Again"), true, set(a, S::Again)).key("again")).key("lost") } }; ("seal-check.fill", t("Activation"), t("astraOS is activated once per phone."), v) }
            St::Old => { show = false; ("lock-key.fill", t("Enter your passcode"), self.wrong.clone(), mid(panel::code(self.typed.len(), self.long, "", false, a)).spread(Spread::End).add(space(39.5))) }
            St::Code => { skip = Some(t("Not now")); show = false; let again = !self.first.is_empty(); let sub = if !self.wrong.is_empty() { self.wrong.clone() } else if again { String::new() } else { t("It protects your phone and everything on it.") }; let other = quiet(t(if self.short { "Use 6 digits" } else { "Use 4 digits" }), set(a, S::Short(!self.short))); ("lock-key.fill", t(if again { "Enter the passcode again" } else { "Create a passcode" }), sub, mid(panel::code(self.typed.len(), self.digits(), "", false, a)).spread(Spread::End).add(if again { space(39.5) } else { other })) }
            St::Finger => { let e = &s.enroll; let done = e.0 == "done"; let bad = e.0 == "wrong"; if !done { skip = Some(t("Not now")); show = false; }
                let say = if done { t("Your fingerprint was added.") } else if bad { t("It did not work. Try again.") } else if e.1 > 0.0 { t("Lift your finger and touch again.") } else if spot.is_some() { t("Touch the sign below with your finger.") } else { t("Touch the sensor with your finger.") }; let say = text(say, 17.0).weight(500).col(white(0.92)).center().key(("say", say_of(e))).trans(Trans::Fade);
                let r = if let (Some([_, y, z]), false) = (spot, done) { column().gap(12.0).align(Side::Center).spread(Spread::End).fill().add(say).add(space(h - 34.0 - y + z / 2.0 + 24.0)) } else { mid(learnt(self.far.val(), done, "fingerprint.bold", 190.0)).add(space(10.0)).add(say) };
                ("fingerprint.bold", t("Your fingerprint"), t("Unlock the phone with a touch."), r.add_if(bad, || pill(t("Try Again"), true, set(a, S::Again)).key("again"))) }
            St::Face => { let e = &s.enroll; let done = e.0 == "done"; let bad = e.0 == "wrong"; if !done { skip = Some(t("Not now")); show = e.0.is_empty(); } if show && !done { next = t("Start"); }
                let say = match (e.0.as_str(), s.enroll_say.as_str()) { ("done", _) => t("Your face was added."), ("wrong", _) => t("It did not work. Try again."), ("", _) => t("Hold the phone in front of your face, as if you were reading. Then move your head slowly in a circle."), (_, "turn") => t("Slowly turn your head in a circle."), (_, "near") => t("Hold the phone a little further away."), (_, "far") => t("Bring the phone closer."), (_, "dark") => t("It is too dark here."), (_, "bright") => t("There is too much light."), (_, "nobody") => t("Your face is not in view."), _ => t("Keep looking at the phone.") };
                let r = mid(seen(self.far.val(), done, (e.0 == "goes").then_some(self.t), 248.0)).add(space(14.0)).add(text(say, 17.0).weight(500).lead(1.35).col(white(0.92)).center().max_w(310.0).key(("say", e.0.clone(), s.enroll_say.clone())).trans(Trans::Fade));
                ("scan-smiley.bold", t("Your face"), t("Unlock the phone by looking at it."), r.add_if(bad, || pill(t("Try Again"), true, set(a, S::Again)).key("again"))) }
            St::Place => { next = t("Continue"); let sw = row().gap(13.0).fill_w().h(64.0).pad4(18.0, 0.0, 16.0, 0.0).add(text(t("Use my location"), 16.5).weight(500).col(white(1.0)).fill_w()).add(toggle(self.place, set(a, S::Place))); ("map-pin.fill", t("Your location"), t("It shows the weather where you are. Every app has to ask you before it may know."), column().align(Side::Fill).fill().add(plate(vec![sw]))) }
            St::Terms => { next = t("Agree"); ("scroll.fill", t("Terms of use"), t("Please read and accept the terms to continue."), scroll(terms()).fill().round(26.0).bg(white(0.1)).border(1.0, white(0.08)).clip()) }
            St::Moves => { let one = |sym: &str, x: &str, y: &str| row().gap(15.0).fill_w().pad4(18.0, 11.0, 16.0, 11.0).key(("move", x)).add(symbol(sym, 26.0).col(white(0.95)).size(30.0, 30.0)).add(column().gap(1.0).fill_w().align(Side::Fill).add(text(t(x), 16.0).weight(600).col(white(1.0))).add(text(t(y), 13.5).lead(1.3).col(white(0.66)))); ("hand-swipe-left.fill", t("Good to know"), String::new(), list(vec![one("house.fill", "Home", "Swipe up from the bottom edge."), one("cards-three.fill", "Open apps", "Swipe up from the bottom edge and hold."), one("arrow-u-up-left.bold", "Go back", "Swipe in from the left or right edge."), one("sliders-horizontal.bold", "Control Centre", "Swipe down from the top right corner."), one("bell.fill", "Notifications", "Swipe down from the top left corner."), one("magnifying-glass.bold", "Search", "Swipe down in the middle of the home screen."), one("star-four.fill", "Miria", "Hold the power button for 3 seconds.")])) }
            St::Done => { let n = self.id.me["name"].as_str().unwrap_or("").split(' ').next().unwrap_or("").to_string(); return column().fill().align(Side::Fill).pad4(24.0, 0.0, 24.0, 34.0).add(mid(symbol("check-circle.fill", 96.0).col(white(1.0)).trans(Trans::Zoom).key("tick")).add(space(6.0)).add(text(if n.is_empty() { t("Welcome") } else { tf("Welcome, {}!", &n) }, 34.0).weight(700).col(white(1.0)).center()).add(text(t("Setup is complete."), 16.5).col(white(0.8)).center())).add(pill(t("Start using astraOS"), true, set(a, S::Next))).key("end").enter(Trans::Right); }
        };
        let slide = if self.forth { (Trans::Next, Trans::Prev) } else { (Trans::Prev, Trans::Next) }; let back = if self.id.at == P::Words && st == St::Id { space(40.0) } else { pile().size(40.0, 40.0).round(20.0).bg(white(0.13)).press(0.86).tap(set(a, S::Back)).add(symbol("caret-left.bold", 18.0).col(white(1.0))) };
        let top = row().fill_w().h(40.0).add(back).add(gap()).kids(skip.map(|k| quiet(k, set(a, S::Skip)).key("skip"))); let pad = matches!(st, St::Code | St::Old) || st == St::Sim && !self.wants(s).is_empty();
        let mut head = column().gap(7.0).align(Side::Center).fill_w(); if !tight && !pad { head = head.add(symbol(icon, 46.0).col(accent.lighter(0.12))).add(space(2.0)); } head = head.add(text(title, if tight { 22.0 } else if pad { 24.0 } else { 27.0 }).weight(700).lines(2).col(white(1.0)).center()); if !sub.is_empty() { head = head.add(text(sub, 14.5).lead(1.4).col(white(0.72)).center().max_w(330.0)); }
        let page = column().gap(if tight { 12.0 } else { 20.0 }).align(Side::Fill).fill().key(("page", self.at as u32, matches!(st, St::Code | St::Sim) && !self.first.is_empty(), st == St::Sim && !self.word.is_empty())).enter(slide.0).exit(slide.1).add(head).add(body); let _ = (h, black(0.0));
        let all = column().gap(10.0).align(Side::Fill).fill().pad4(22.0, 48.0, 22.0, if tight { 12.0 } else { 34.0 }).add(top).add(page).add_if(show, || pill(next, ok, set(a, S::Next)));
        // (a sensor beneath the screen: the sign stands where the finger has to go)
        match spot { Some([x, y, z]) if st == St::Finger => { let done = s.enroll.0 == "done"; pile().fill().add(all).kids((!done).then(|| learnt(self.far.val(), done, "fingerprint.bold", z).at((x - z / 2.0) / (w - z), (y - z / 2.0) / (h - z)).key("spot").enter(Trans::Zoom).exit(Trans::Zoom))) } _ => all }
    }
}
/// How much of a finger or a face is known: a ring that closes around its sign.
fn learnt(far: f32, done: bool, sign: &str, z: f32) -> View { pile().size(z, z).add(pile().size(z, z).round(z / 2.0).bg(white(0.07))).add(ring(Some(if done { 1.0 } else { far.clamp(0.0, 1.0) }), z).col(if done { hex(0x30d158) } else { hex(0xff0084) })).add(symbol(if done { "check.bold" } else { sign }, z * 0.48).col(white(if done { 1.0 } else { 0.9 })).key(("f", done)).trans(Trans::Zoom)) }
/// The same for a face: strokes around it that light up one after the other, and a glow that goes around, as the head should.
fn seen(far: f32, done: bool, goes: Option<f32>, z: f32) -> View {
    const N: usize = 72; let m = z / 2.0; let tau = std::f32::consts::TAU; let lit = far.clamp(0.0, 1.0) * N as f32;
    let ops = (0..N).map(|i| { let a = i as f32 / N as f32 * tau - tau / 4.0; let k = (lit - i as f32).clamp(0.0, 1.0); let near = goes.map_or(0.0, |t| { let d = (i as f32 / N as f32 - t * 0.28).rem_euclid(1.0); (1.0 - (1.0 - d) * 5.0).clamp(0.0, 1.0) }); let (q, e) = (m - 15.0 - 5.0 * k, m - 2.0 - 3.0 * (1.0 - k) * (1.0 - near)); let col = white(0.2 + 0.55 * near).mix(hex(if done { 0x30d158 } else { 0xff0084 }), k);
        Draw::Line(vec![[m + a.cos() * q, m + a.sin() * q], [m + a.cos() * e, m + a.sin() * e]], 3.4, col.into()) }).collect();
    pile().size(z, z).add(canvas(z, z, ops)).add(pile().size(z - 56.0, z - 56.0).round(z).bg(white(0.06))).add(symbol(if done { "check.bold" } else { "smiley" }, z * if done { 0.36 } else { 0.42 }).col(white(if done { 1.0 } else { 0.92 })).key(("f", done)).trans(Trans::Zoom))
}
/// What is known of an earlier one is forgotten; a finger is waited for at once, a face only when its owner says so.
fn learn(st: St, h: &mut dyn Host) { if matches!(st, St::Finger | St::Face) { let s = h.sys_mut(); s.enroll = Default::default(); s.enroll_say.clear(); if st == St::Finger { h.go("first", "finger"); } } }
fn look(h: &mut dyn Host) { let s = h.sys_mut(); s.enroll = ("goes".into(), 0.0); s.enroll_say.clear(); ui::feel("light"); h.go("first", "face"); }
fn join(h: &mut dyn Host, name: &str, word: &str) { let s = h.sys_mut(); s.joining = name.into(); s.join_wrong.clear(); h.go("first", &format!("join {}", json!({ "name": name, "word": word }))); }
/// The terms, as they are on the computer and on our site (assets/legal/terms.txt).
fn terms() -> View {
    let site = home::site(); let mut c = column().gap(9.0).align(Side::Fill).fill_w().pad(20.0); let all = match tongue::which().as_str() { "it" => include_str!("../../../assets/legal/terms.it.txt"), "es" | "es-419" => include_str!("../../../assets/legal/terms.es.txt"), "fr" => include_str!("../../../assets/legal/terms.fr.txt"), "de" => include_str!("../../../assets/legal/terms.de.txt"), "pt" => include_str!("../../../assets/legal/terms.pt.txt"), _ => include_str!("../../../assets/legal/terms.txt") };
    for l in all.lines().filter(|l| !l.trim().is_empty() && !l.starts_with("# ")) { let l = l.replace("{site}", &site); c = c.add(match l.strip_prefix("## ") { Some(x) => text(x.to_string(), 16.0).weight(700).col(white(1.0)).fill_w().pad4(0.0, 8.0, 0.0, 0.0), None => text(l, 14.0).lead(1.5).col(white(0.85)).fill_w() }); } c
}
#[cfg(test)]
mod tests {
    use super::*;
    /// A phone that is online through its SIM can choose a Wi-Fi network all the same: the form for the password stays until that network is joined.
    #[test] fn a_network_is_chosen_although_it_is_online() {
        let mut h = crate::host::Demo::new(); h.sys_mut().online = true; let mut s = Setup::new(Theme::default(), "it"); s.card.snap(1.0); s.at = ORDER.iter().position(|x| *x == St::Wifi).unwrap(); s.does(Msg::Setup(S::Net("Casa".into())), &mut h);
        for _ in 0..30 { s.tick(0.016, 384.0, 832.0, &mut h); } assert_eq!(s.net, "Casa"); s.does(Msg::Setup(S::Word("casamia12".into())), &mut h); s.does(Msg::Setup(S::Join), &mut h); assert_eq!(h.sys().joining, "Casa");
        // refused: that is said, and one can try again
        { let y = h.sys_mut(); y.joining.clear(); y.join_wrong = "Incorrect password.".into(); } s.tick(0.016, 384.0, 832.0, &mut h); assert_eq!((s.net.as_str(), s.tried.as_str()), ("Casa", "Casa"));
        // joined: the form goes, and a tap on that network leads on
        for n in &mut h.sys_mut().nets { n.on = n.name == "Casa"; } s.tick(0.016, 384.0, 832.0, &mut h); assert!(s.net.is_empty()); s.does(Msg::Setup(S::Net("Casa".into())), &mut h); assert_ne!(s.page(), St::Wifi);
    }
}
