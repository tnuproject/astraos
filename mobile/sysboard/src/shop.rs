//! The Market of the phone: first the apps that are made for astraOS (.apkg), then those for Android, from Google Play (asked by the
//! phone itself, without an account: Play.kt) and from F-Droid (through our server). What is shown is here; fetching, looking at the sums and handing it to Android is done by the system (Shop.kt).
use crate::acts::{Acts, Msg};
use crate::host::Sys;
use crate::pages::{page, plate, rows};
use crate::panel::{Pan, ASKS};
use gfx::{black, hex, white, Rect};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use tongue::{t, tf};
use ui::*;

const PINK: u32 = 0xff0084;
/// How high the card of the day is, if it is so wide.
const HERO: f32 = 440.0;
const WIDE: f32 = 350.0;
const ROOTS: [(&str, &str, &str); 4] = [("home", "Today", "newspaper"), ("games", "Games", "game-controller"), ("apps", "Apps", "squares-four"), ("look", "Search", "magnifying-glass")];
/// The same kinds as on the computer.
pub const CATS: [(&str, &str, &str, u32); 9] = [("games", "Games", "game-controller.fill", 0xff375f), ("create", "Create", "paint-brush.fill", 0xff9f0a), ("work", "Work", "briefcase.fill", 0x0a84ff), ("media", "Music & Film", "film-strip.fill", 0xbf5af2), ("internet", "Internet", "globe.fill", 0x32ade6), ("learn", "Learn", "graduation-cap.fill", 0x30d158), ("tools", "Tools", "wrench.fill", 0x8e8e93), ("system", "System", "gear-six.fill", 0x6b7a90), ("develop", "Develop", "brackets-curly.bold", 0x5e5ce6)];
/// An app in the Market. `kind`: "ours", "play" or "droid". `no`: why it cannot be had (NOT), `price`: what it costs.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Card { pub kind: &'static str, pub id: String, pub name: String, pub about: String, pub by: String, pub icon: String, pub version: String, pub code: i64, pub size: u64, pub file: String, pub sum: String, pub key: String, pub price: String, pub no: String }
impl Card {
    pub fn read(v: &Value, kind: &'static str) -> Option<Card> { let s = |k: &str| v[k].as_str().unwrap_or("").to_string(); let lang = tongue::which(); let named = v["names"][lang.split('-').next().unwrap_or("en")].as_str().map(String::from); let c = Card { kind, id: s("id"), name: named.unwrap_or_else(|| s("name")), about: s("about"), by: if s("by").is_empty() { s("author") } else { s("by") }, icon: s("icon"), version: s("version"), code: v["code"].as_i64().unwrap_or(0), size: v["size"].as_u64().unwrap_or(0), file: s("file"), sum: s("sum"), key: s("key"), price: s("price"), no: s("no") }; (!c.id.is_empty() && !c.name.is_empty()).then_some(c) }
    /// Its name where all are ours: without the "(for astraOS)" at its end.
    fn short(&self) -> &str { self.name.strip_suffix(" (for astraOS)").unwrap_or(&self.name) }
    pub fn at(&self) -> String { format!("{}:{}", self.kind, self.id) }
}
fn cards(v: &Value, kind: &'static str) -> Vec<Card> { v.as_array().into_iter().flatten().filter_map(|x| Card::read(x, kind)).collect() }
fn kind(s: &str) -> &'static str { match s { "ours" => "ours", "play" => "play", _ => "droid" } }
/// Where an app for Android comes from.
fn from(kind: &str) -> String { match kind { "ours" => t("Made for astraOS"), "play" => "Google Play".into(), _ => "F-Droid".into() } }
/// Why it cannot be fetched.
const NOT: [(&str, &str); 5] = [("paid", "This app costs money. With your Google account you get here what you have bought at Google Play."), ("buy", "You do not have this app yet. Buy it at Google Play with your account, then come back here."), ("country", "This app is not offered in your country."), ("phone", "This app is not made for this phone."), ("gone", "This app cannot be fetched from Google Play.")];
fn why(s: &str) -> &str { NOT.iter().find(|n| n.0 == s).map_or(s, |n| n.1) }
/// What is on the phone from here: its version, the number of it, and under which name the home screen has it.
#[derive(Clone, Default, Debug, PartialEq, serde::Deserialize)] #[serde(default)]
pub struct Have { pub version: String, pub code: i64, pub home: String, /** came with the system: nobody takes it away */ pub fixed: bool, /** and newer ones come with the system only */ pub kept: bool }
/// What comes now: how far, and "comes", "lays" or what went wrong.
#[derive(Clone, Default, Debug, PartialEq, serde::Deserialize)] #[serde(default)]
pub struct Job { pub far: f32, pub state: String }
/// What one is about to say of an app (`ours:ID`): the stars, the words, and how it goes ("", "goes", or why not).
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Word { pub at: String, pub stars: u8, pub text: String, pub state: String }

pub struct Shop { pub word: Option<Word>, /// where one is, from the first page on, each with its own place in it
    pub way: Vec<String>, pub pans: RefCell<Vec<Pan>>, /// the page one has just come back from
    pub gone: Option<Pan>, said: HashMap<String, Value>, wrong: HashSet<String>, asked: RefCell<HashSet<String>>, want: RefCell<Vec<String>>, pics: HashSet<String>, pub find: String, typed: f64, pub have: HashMap<String, Have>, pub jobs: HashMap<String, Job>, sure: bool, /// wanted, but the server has yet to say where they are
    late: Vec<String>, /// all of the description is wanted
    whole: bool, theme: Theme, /// the page that came out of a card: how deep it lies, what it shows, what stood over its name, and where the card is
    pub out: Option<(usize, String, String, Rect)> }
/// Newer than that? "1.10" is newer than "1.9".
fn newer(a: &str, b: &str) -> bool { let n = |s: &str| s.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse::<u64>().ok()).collect::<Vec<_>>(); n(a) > n(b) }
fn esc(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
impl Shop {
    pub fn new(theme: Theme) -> Shop { Shop { word: None, way: vec!["home".into()], pans: RefCell::new(vec![Pan::new(theme)]), gone: None, said: HashMap::new(), wrong: HashSet::new(), asked: Default::default(), want: Default::default(), pics: HashSet::new(), find: String::new(), typed: 0.0, have: HashMap::new(), jobs: HashMap::new(), sure: false, late: vec![], whole: false, out: None, theme } }
    fn cpu() -> &'static str { if cfg!(target_arch = "x86_64") { "x86_64" } else { "arm64-v8a" } }
    fn path(&self, p: &str) -> String { format!("{p}{}lang={}&cpu={}&on=phone", if p.contains('?') { '&' } else { '?' }, tongue::which(), Shop::cpu()) }
    /// What our server says of it, if it has said so; else it is asked.
    fn get(&self, p: &str) -> Option<&Value> { let k = self.path(p); if self.asked.borrow_mut().insert(k.clone()) { self.want.borrow_mut().push(format!("ask {k}")); } self.said.get(&k) }
    fn failed(&self, p: &str) -> bool { self.wrong.contains(&self.path(p)) }
    /// A picture, once it is here.
    fn pic(&self, u: &str, big: bool) -> Option<String> { self.pic_as(if big { "shopbig:" } else { "shop:" }, u) }
    fn pic_as(&self, how: &str, u: &str) -> Option<String> { if u.is_empty() { return None; } let n = format!("{how}{u}"); if self.pics.contains(&n) { return Some(n); } if self.asked.borrow_mut().insert(n.clone()) { self.want.borrow_mut().push(format!("pic {n}")); } None }
    /// What is wanted of the system since the last time.
    pub fn wants(&self) -> Vec<String> { std::mem::take(&mut *self.want.borrow_mut()) }
    pub fn drawn(&mut self, name: &str) { self.pics.insert(name.into()); }
    /// "said": [path, answer or nothing], "have": what is installed, "job": [app, far, state].
    pub fn tell(&mut self, what: &str, v: &Value) { match what {
        "said" => { let k = v[0].as_str().unwrap_or("").to_string(); if v[1].is_null() { self.wrong.insert(k); } else { self.wrong.remove(&k); self.said.insert(k, v[1].clone()); } }
        "have" => self.have = serde_json::from_value(v.clone()).unwrap_or_default(),
        "job" => { let k = v[0].as_str().unwrap_or("").to_string(); let s = v[2].as_str().unwrap_or(""); if s.is_empty() { self.jobs.remove(&k); } else { self.jobs.insert(k, Job { far: v[1].as_f64().unwrap_or(0.0) as f32, state: why(s).into() }); } }
        // the server has it, or says why not. The page is asked for once more; until it comes, what was there stays
        "rated" => { let id = v[0].as_str().unwrap_or(""); let no = v[1].as_str().unwrap_or(""); if let Some(w) = self.word.as_mut().filter(|w| w.at.strip_prefix("ours:") == Some(id)) { if no.is_empty() { self.word = None; let p = self.path(&page_of("ours", id)); self.asked.borrow_mut().remove(&p); } else { w.state = no.into(); } } }
        // (another account at Google Play: what was said without it does not hold any more)
        "anew" => { let p = |k: &String| !k.starts_with("/play/"); self.said.retain(|k, _| p(k)); self.wrong.retain(p); self.asked.borrow_mut().retain(p); self.jobs.retain(|_, j| j.state != NOT[0].1 && j.state != NOT[1].1); }
        _ => {}
    } }
    /// The server has answered for one that waits: now it can be fetched, or it cannot.
    pub fn due(&mut self) -> Option<String> { let i = self.late.iter().position(|at| self.card(at).is_some() || at.split_once(':').is_none_or(|(k, id)| self.failed(&page_of(k, id)) || self.said.contains_key(&self.path(&page_of(k, id)))))?; let at = self.late.remove(i); if self.card(&at).is_some() { Some(at) } else { let no = at.split_once(':').and_then(|(k, id)| self.said.get(&self.path(&page_of(k, id)))?["no"].as_str()).filter(|n| !n.is_empty()).map(why).unwrap_or("The Market cannot be reached. Check the connection.").to_string(); self.jobs.insert(at, Job { far: 0.0, state: no }); None } }
    /// It is on the phone already; and it came from the same place, so that it can be brought up to date from there.
    fn here(&self, c: &Card) -> Option<(&Have, bool)> { if let Some(h) = self.have.get(&c.at()) { return Some((h, true)); } if c.kind == "ours" { return None; } ["play", "droid"].iter().find_map(|k| self.have.get(&format!("{k}:{}", c.id))).map(|h| (h, false)) }
    fn mine(&self, kind: &str) -> String { let mut l: Vec<String> = self.have.iter().filter(|(_, h)| !h.kept).filter_map(|(k, h)| k.strip_prefix(kind)?.strip_prefix(':').map(|i| format!("{i}:{}", if kind == "ours" { h.version.clone() } else { h.code.to_string() }))).collect(); l.sort(); l.join(",") }
    /// Those for which there is something newer.
    pub fn news(&self) -> Vec<(Card, String)> { let mut o = vec![]; for (k, p) in [("ours", "/api/market/updates"), ("play", "/play/updates"), ("droid", "/api/droid/updates")] { let have = self.mine(k); if have.is_empty() { continue; } if let Some(v) = self.get(&format!("{p}?have={}", esc(&have))) { for x in v.as_array().into_iter().flatten() { if let Some(c) = Card::read(x, kind(k)) { let old = self.have.get(&c.at()).cloned().unwrap_or_default(); if self.fresh(&c, &old) { o.push((c, x["notes"].as_str().unwrap_or("").trim().to_string())); } } } } } o }
    fn fresh(&self, c: &Card, h: &Have) -> bool { if h.kept { false } else if c.kind == "ours" { newer(&c.version, &h.version) } else { c.code > h.code } }
    /// true: deeper, false: back; nothing: it is the same page.
    pub fn go(&mut self, w: &str, a: &mut Vec<Msg>) -> Option<bool> {
        let (what, with) = w.split_once(' ').unwrap_or((w, "")); let send = |s: String, a: &mut Vec<Msg>| a.push(Msg::Go("shop out".into(), s));
        match what {
            "tab" => { if self.way.len() == 1 && self.way[0] != with { self.way[0] = with.into(); } }
            "hero" => { let mut p = with.splitn(3, ' '); let (k, id, kick) = (p.next().unwrap_or(""), p.next().unwrap_or(""), p.next().unwrap_or("")); let r = self.pans.get_mut().last().and_then(|p| p.ui.rect_of(key_of(("hero", format!("{k}:{id}"))))); let deep = self.go(&format!("to app {k} {id}"), a); if deep.is_some() { self.out = r.map(|r| (self.way.len() - 1, format!("{k}:{id}"), kick.to_string(), r)); } return deep; }
            "to" => { self.sure = false; self.whole = false; if self.way.last().is_some_and(|x| x == with) { return None; } if self.out.as_ref().is_some_and(|o| self.way.len() <= o.0) { self.out = None; } self.way.push(with.into()); self.pans.get_mut().push(Pan::new(self.theme)); return Some(true); }
            // stars: once touched, the words can follow; "rate" alone takes them back
            "rate" => match with.split_once(' ') { Some((n, at)) => { let stars = n.parse::<u8>().unwrap_or(0).clamp(1, 5); let old = at.split_once(':').and_then(|(k, id)| self.said.get(&self.path(&page_of(k, id)))?["mine"]["text"].as_str()).unwrap_or("").to_string(); match self.word.as_mut().filter(|w| w.at == at) { Some(w) if w.state != "goes" => { w.stars = stars; w.state.clear(); } Some(_) => {} None => self.word = Some(Word { at: at.into(), stars, text: old, state: String::new() }) } } None => self.word = None },
            "say" => if let Some(w) = self.word.as_mut().filter(|w| w.state != "goes") { w.state = "goes".into(); send(format!("rate {}", json!({ "app": w.at.strip_prefix("ours:").unwrap_or(&w.at), "stars": w.stars, "text": w.text.trim() })), a); },
            "back" => return self.back().then_some(false),
            "get" => { self.late.retain(|x| x != with); if let Some((k, id)) = with.split_once(':').filter(|_| self.card(with).is_none()) { let p = page_of(k, id); if self.failed(&p) { let p = self.path(&p); self.wrong.remove(&p); self.asked.borrow_mut().remove(&p); } let _ = self.get(&p); self.jobs.insert(with.into(), Job { far: 0.0, state: "comes".into() }); self.late.push(with.into()); } if let Some(c) = self.card(with) { self.jobs.insert(c.at(), Job { far: 0.0, state: "comes".into() }); send(format!("get {}", json!({ "at": c.at(), "kind": c.kind, "id": c.id, "name": c.name, "file": c.file, "sum": c.sum, "key": c.key, "version": c.version, "code": c.code, "size": c.size })), a); } }
            "all" => for (c, _) in self.news() { if !self.jobs.get(&c.at()).is_some_and(|j| j.state == "comes" || j.state == "lays") { self.go(&format!("get {}", c.at()), a); } },
            "whole" => self.whole = true, "stop" => { if self.late.iter().any(|x| x == with) { self.late.retain(|x| x != with); self.jobs.remove(with); } else { send(format!("stop {with}"), a); } }, "drop" => if self.sure { self.sure = false; send(format!("drop {with}"), a); } else { self.sure = true; },
            // (what did not come is asked for again)
            "again" => { let w = std::mem::take(&mut self.wrong); let mut k = self.asked.borrow_mut(); for x in w { k.remove(&x); } }
            _ => {}
        } None
    }
    /// Where the card lies out of which the page in front came (or, `gone`, the one that is just going back).
    pub fn card_of(&self, gone: bool) -> Option<Rect> { self.out.as_ref().filter(|o| o.0 + !gone as usize == self.way.len()).map(|o| o.3) }
    pub fn back(&mut self) -> bool { self.gone = None; self.sure = false; self.whole = false; if self.way.len() < 2 { return false; } let w = self.way.pop().unwrap_or_default(); self.gone = self.pans.get_mut().pop(); if w.starts_with("app ") { self.pics.retain(|p| !p.starts_with("shopbig:")); self.asked.borrow_mut().retain(|p| !p.starts_with("shopbig:")); gfx::assets::leave("shopbig:"); } if w == "find" { self.find.clear(); } true }
    /// It is opened anew: from the first page, and updates are asked for again.
    pub fn open(&mut self) { while self.back() {} self.way[0] = "home".into(); self.out = None; self.anew(); }
    pub fn anew(&mut self) { self.go("again", &mut vec![]); self.said.retain(|k, _| !k.contains("/updates?")); self.asked.borrow_mut().retain(|k| !k.contains("/updates?")); }
    /// The app with everything that is needed to fetch it: from its page, or from the list of updates.
    fn card(&self, at: &str) -> Option<Card> { let (k, id) = at.split_once(':')?; self.news().into_iter().map(|x| x.0).find(|c| c.at() == at).or_else(|| self.get(&page_of(k, id)).and_then(|v| Card::read(v, kind(k)))).filter(|c| !c.file.is_empty()) }
    /// What is typed: on the page of an app that is what one thinks of it, otherwise what one looks for.
    pub fn write(&mut self, s: String, now: f64) { if let Some(w) = self.word.as_mut().filter(|_| self.way.last().is_some_and(|p| p.starts_with("app "))) { w.text = s.chars().take(1500).collect(); return; } self.find = s; self.typed = now; }
    /// The search asks when nothing was typed for a moment.
    pub fn rests(&self, now: f64) -> bool { now - self.typed > 0.35 }

    // ---- the pages
    pub fn view(&self, s: &Sys, now: f64, w: f32, h: f32, a: &mut Acts) -> View { let p = self.way.last().map_or("home", |p| p.as_str()); let (what, with) = p.split_once(' ').unwrap_or((p, "")); match what { "cat" => self.cat(with, s, h, a), "app" => self.app(with, s, w, h, a), "said" => self.all_said(with, s, h, a), "updates" => self.updates(s, h, a), "find" => self.found(s, now, h, a), "games" => self.games(w, h, a), "apps" => self.apps(w, h, s.dark, a), "look" => self.look(s.dark, h, a), _ => self.home(s, w, h, a) } }
    fn before(&self) -> String { let p = self.way.iter().rev().nth(1).map_or("home", |p| p.as_str()); match p.split_once(' ').unwrap_or((p, "")) { ("cat", c) => CATS.iter().find(|x| x.0 == c).map_or(c, |x| x.1).into(), ("updates", _) => "Updates".into(), ("find", _) => "Search apps".into(), ("app", _) => "Back".into(), (r, _) => ROOTS.iter().find(|x| x.0 == r).map_or("Market", |x| x.1).into() } }
    /// A picture of the app for its large card; its page is asked for that.
    fn art(&self, c: &Card) -> Option<String> { let v = self.get(&page_of(c.kind, &c.id))?; let u = v["shots"].as_array()?.iter().find_map(|x| x.as_str().or(x["src"].as_str()))?.to_string(); self.pic_as("shopart:", &u) }
    fn icon_of(&self, c: &Card) -> Option<String> { if let Some(n) = c.icon.strip_prefix("/common/icons/").and_then(|n| n.strip_suffix(".png")) { return Some(n.into()); } self.pic(&c.icon, false).map(|n| format!("shape:{n}")) }
    /// A plain ground in the colour of its icon, so dark that white words stand well on it.
    fn hue(&self, c: &Card) -> gfx::Color { self.icon_of(c).and_then(|n| gfx::assets::picture(&n)).map_or(hex(0x2c2c2e), |i| crate::pic::hue(&i)) }
    /// The icon as every app has it here: on a plate, as long as it is not one of ours.
    fn icon(&self, c: &Card, z: f32) -> View { let p = pile().size(z, z).round(z * 0.24).bg(Tone::Field); if let Some(n) = c.icon.strip_prefix("/common/icons/").and_then(|n| n.strip_suffix(".png")) { return image(n).size(z, z); } match self.pic(&c.icon, false) { Some(n) => image(format!("shape:{n}")).size(z, z), None => if c.icon.is_empty() { p.add(symbol("squares-four.fill", z * 0.5).col(Tone::Text3)) } else { p } } }
    /// Get, how far it is, open.
    fn knob(&self, c: &Card, big: bool, a: &mut Acts) -> View { self.get_it(c, big, false, a) }
    /// `lit`: it lies on a coloured plate.
    fn get_it(&self, c: &Card, big: bool, lit: bool, a: &mut Acts) -> View {
        let go = |a: &mut Acts, s: String| a.on(Msg::Go("shop".into(), s)); let (hh, z) = if big { (38.0, 15.5) } else { (31.0, 14.0) };
        if let Some(j) = self.jobs.get(&c.at()).filter(|j| j.state == "comes" || j.state == "lays") { let lays = j.state == "lays"; let stop = go(a, format!("stop {}", c.at())); return pile().size(hh, hh).key(("ring", c.at())).press(0.9).tap(if lays { 0 } else { stop }).add(ring(if lays || j.far <= 0.0 { None } else { Some(j.far) }, hh - 4.0)).add_if(!lays, || pile().size(8.0, 8.0).round(2.0).bg(if lit { white(1.0) } else { hex(PINK) })); }
        if !c.price.is_empty() && self.here(c).is_none() { let to = if big { 0 } else { go(a, format!("to app {} {}", c.kind, c.id)) }; return pile().hug().h(hh).min_w(68.0).pad2(14.0, 0.0).round(hh / 2.0).bg(Tone::Field).press(0.94).tap(to).key(("price", c.at())).add(text(&c.price, z).weight(600).lines(1).col(Tone::Text2).center()); }
        let (words, act, full) = match self.here(c) { Some((h, true)) if self.fresh(c, h) => ("Update", go(a, format!("get {}", c.at())), true), Some((h, _)) => ("Open", if h.home.is_empty() { 0 } else { a.on(Msg::Launch(h.home.clone())) }, false), None => (if self.jobs.contains_key(&c.at()) { "Try again" } else { "Get" }, go(a, format!("get {}", c.at())), big) };
        pile().hug().h(hh).min_w(68.0).pad2(16.0, 0.0).round(hh / 2.0).bg(if lit { white(0.24).into() } else if full { Col::from(hex(PINK)) } else { Tone::Field.into() }).press(0.94).light().tap(act).key((words, c.at())).add(text(t(words), z).weight(650).lines(1).col(if full || lit { white(1.0) } else { hex(PINK) }).center())
    }
    /// Those that are made for astraOS stand in front: each on its own colour.
    fn front(&self, l: &[Card], w: f32, a: &mut Acts) -> View {
        let wide = if l.len() == 1 { w - 40.0 } else { ((w - 40.0) * 0.86).floor() }; let v: Vec<View> = l.iter().map(|c| { let to = a.on(Msg::Go("shop".into(), format!("to app {} {}", c.kind, c.id)));
            let on = pile().size(wide, 206.0).round(28.0).clip().press(0.975).light().tap(to).key(("front", c.at())); let on = on.bg(self.hue(c));
            on.add(column().align(Side::Fill).size(wide, 206.0).pad4(18.0, 18.0, 16.0, 16.0).add(row().gap(14.0).fill_w().align(Side::Start).add(self.icon(c, 64.0)).add(column().gap(2.0).fill_w().min_h(64.0).add(space(6.0)).add(text(c.short(), 21.0).weight(700).lead(1.15).lines(1).fits().col(white(1.0)).fill_w()).add(text(&c.by, 13.0).lines(1).col(white(0.75)).fill_w()))).add(space(12.0)).add(text(&c.about, 14.5).lead(1.3).lines(2).col(white(0.92)).fill_w().h(40.0)).add(gap()).add(row().fill_w().add(gap()).add(self.get_it(c, false, true, a)))) }).collect();
        if l.len() == 1 { row().align(Side::Start).kids(v).fill_w() } else { along(row().gap(12.0).align(Side::Start).kids(v), w, wide + 12.0) }
    }
    fn line(&self, c: &Card, a: &mut Acts) -> View { let to = a.on(Msg::Go("shop".into(), format!("to app {} {}", c.kind, c.id))); row().gap(12.0).fill_w().h(68.0).key(("app", c.at())).add(row().gap(12.0).fill_w().fill_h().press(0.985).light().tap(to).add(self.icon(c, 54.0)).add(column().gap(1.0).fill_w().add(text(c.short(), 15.5).weight(550).lines(1).col(Tone::Text).fill_w()).add(text(if c.about.is_empty() { &c.by } else { &c.about }, 12.5).lead(1.25).lines(2).col(Tone::Text2).fill_w()))).add(self.knob(c, false, a)) }
    /// Three below each other, then the next three beside them.
    fn shelf(&self, l: &[Card], w: f32, a: &mut Acts) -> View { let one = l.len() <= 3; let wide = if one { w - 40.0 } else { ((w - 40.0) * 0.9).floor() }; let v: Vec<View> = l.chunks(3).map(|c| column().gap(2.0).align(Side::Fill).w(wide).kids(c.iter().map(|c| self.line(c, a)).collect::<Vec<_>>())).collect(); let r = row().gap(16.0).align(Side::Start).kids(v); if one { r.fill_w() } else { along(r, w, wide + 16.0) } }
    fn part(&self, name: &str, l: &[Card], w: f32, a: &mut Acts) -> View { column().gap(6.0).align(Side::Fill).fill_w().key(("part", name)).add(text(t(name), 20.0).weight(700).col(Tone::Text)).add(self.shelf(l, w, a)) }
    fn waits(&self, p: &str, a: &mut Acts) -> View { if self.failed(p) { let again = a.on(Msg::Go("shop".into(), "again".into())); column().gap(14.0).fill_w().align(Side::Center).pad4(0.0, 60.0, 0.0, 40.0).key("none").add(symbol("cloud-slash.bold", 44.0).col(Tone::Text3)).add(text(t("The Market cannot be reached. Check the connection."), 15.0).lead(1.35).col(Tone::Text2).center()).add(pile().hug().h(42.0).pad2(22.0, 0.0).round(21.0).bg(Tone::Field).press(0.95).tap(again).add(text(t("Try again"), 15.0).weight(600).col(Tone::Text))) } else { pile().fill_w().h(220.0).key("waits").add(ring(None, 30.0)) } }
    /// The app of the day and its like: a large card with the light of its icon and a picture of it, that opens into its page (`phone.rs: opened`).
    /// `k`: how large everything on it is; on its page (`full`) it is the same card over the whole width.
    fn hero(&self, c: &Card, kick: &str, w: f32, k: f32, full: bool, a: &mut Acts) -> View {
        let z = |v: f32| v * k; let (h, g, art) = (z(HERO), self.hue(c), self.art(c)); let bare = art.is_none(); let mut v = pile().size(w, h).clip().bg(g).key(("hero", c.at()));
        if !full { let to = a.on(Msg::Go("shop".into(), format!("hero {} {} {kick}", c.kind, c.id))); v = v.round(28.0).press(0.97).light().tap(to); }
        v = match art {
            Some(n) => { let r = gfx::assets::picture(&n).map_or(0.48, |i| { let (w, h) = i.size(); (w / h.max(1.0)).clamp(0.4, 2.4) }); let (sw, sh) = if r > 1.0 { (w - z(36.0), (w - z(36.0)) / r) } else { (z(196.0), z(196.0) / r) }; v.add(pile().size(sw, sh).round(z(22.0)).clip().shadow(34.0, 14.0, black(0.42)).at(0.5, 0.0).shift(0.0, z(if r > 1.0 { 74.0 } else { 56.0 })).add(image(n).size(sw, sh)).key("art").trans(if full { Trans::None } else { Trans::Fade })) }
            None => v.add(self.icon(c, z(136.0)).shadow(34.0, 14.0, black(0.36)).at(0.5, 0.0).shift(0.0, z(72.0)).key("mark").trans(if full { Trans::None } else { Trans::Fade })),
        };
        let low = column().align(Side::Fill).size(w, z(300.0)).at(0.5, 1.0).pad4(z(20.0), 0.0, z(20.0), z(16.0)).bg(Fill::Linear([0.0, 0.0, 0.0, 1.0], /* (a picture goes over into the plain ground before the words begin) */ if bare { vec![(0.0, g.with_a(0.0).into()), (1.0, g.with_a(0.0).into())] } else { vec![(0.0, g.with_a(0.0).into()), (0.36, g.into()), (1.0, g.into())] })).add(gap())
            .add(text(t(kick).to_uppercase(), z(12.0)).weight(750).lines(1).col(white(0.72)).fill_w()).add(space(z(3.0))).add(text(c.short(), z(29.0)).weight(780).lead(1.08).lines(2).col(white(1.0)).fill_w()).add(space(z(4.0))).add(text(&c.about, z(14.5)).lead(1.3).lines(2).col(white(0.82)).fill_w()).add(space(z(13.0)))
            .add(row().gap(z(11.0)).fill_w().add(self.icon(c, z(42.0))).add(text(if c.by.is_empty() { from(c.kind) } else { c.by.clone() }, z(13.5)).weight(550).lines(1).col(white(0.80)).fill_w()).add(self.get_it(c, full, true, a)));
        v.add(low)
    }
    /// A few apps on one card.
    fn deck(&self, name: &str, kick: &str, l: &[Card], w: f32, d: bool, a: &mut Acts) -> View {
        column().align(Side::Fill).w(w).round(28.0).bg(plate(d)).pad4(18.0, 18.0, 16.0, 12.0).key(("deck", name)).add(text(t(kick).to_uppercase(), 12.0).weight(750).lines(1).col(Tone::Text2).fill_w()).add(space(2.0)).add(text(t(name), 25.0).weight(750).lead(1.1).lines(2).col(Tone::Text).fill_w()).add(space(8.0)).add(self.list(l, a))
    }
    /// The first pages: the bar of glass is the same on each.
    fn root(&self, on: &str, h: f32, title: &str, c: View, a: &mut Acts) -> View {
        let l: Vec<(String, String, bool, u32)> = ROOTS.iter().map(|(id, name, sym)| (sym.to_string(), t(name), *id == on, a.on(Msg::Go("shop".into(), format!("tab {id}"))))).collect();
        pile().fill().add(pile().fill().key(("root", on)).trans(Trans::Fade).add(page(title, None, h, c.add(space(58.0))))).add(tab_bar(&l, 0.0).at(0.5, 1.0).shift(0.0, -24.0))
    }
    fn updates_to(&self, d: bool, a: &mut Acts) -> Option<View> { let up = self.news().len(); if up == 0 { return None; } let to = a.on(Msg::Go("shop".into(), "to updates".into())); Some(row().gap(13.0).fill_w().h(58.0).pad2(15.0, 0.0).round(24.0).bg(plate(d)).press(0.985).light().tap(to).key("up").add(crate::pages::mark("arrow-clockwise.bold", hex(PINK), 32.0)).add(text(t("Updates"), 16.0).weight(500).col(Tone::Text).fill_w()).add(text(up.to_string(), 15.0).weight(600).col(Tone::Text2)).add(symbol("caret-right.bold", 13.0).col(Tone::Text3))) }
    /// The card of the day: another one every day, of those that are not here yet.
    fn day<'a>(&self, l: &'a [Card], day: u32, most: usize) -> Option<&'a Card> { let l = &l[..l.len().min(most)]; let new: Vec<&Card> = l.iter().filter(|c| self.here(c).is_none()).collect(); let l = if new.is_empty() { l.iter().collect() } else { new }; if l.is_empty() { None } else { Some(l[day as usize % l.len()]) } }
    fn home(&self, s: &Sys, w: f32, h: f32, a: &mut Acts) -> View {
        let (d, wide, o, p, n) = (s.dark, w - 40.0, self.get("/api/market/home"), self.get("/play/home"), self.get("/api/droid/home")); let mut c = column().gap(26.0).align(Side::Fill).fill_w();
        c = c.add(column().align(Side::Fill).fill_w().pad4(0.0, 6.0, 0.0, 0.0).add(text(s.date.to_uppercase(), 13.0).weight(650).lines(1).col(Tone::Text2).fill_w()).add(text(t("Today"), 33.0).weight(780).col(Tone::Text).fill_w())); if let Some(u) = self.updates_to(d, a) { c = c.add(u); }
        if o.is_none() && p.is_none() && n.is_none() { return self.root("home", h, "", c.add(self.waits(if self.failed("/api/market/home") { "/api/market/home" } else { "/api/droid/home" }, a)), a); }
        // (an app stands once on this page)
        let mut seen = HashSet::new(); let mut ours: Vec<Card> = vec![]; let mut plays: Vec<Card> = vec![]; if let Some(o) = o { for k in ["first", "new", "top", "ours"] { for v in o[k].as_array().into_iter().flatten() { let Some(x) = Card::read(v, "ours").filter(|x| seen.insert(x.at())) else { continue }; if v["category"] == "games" { plays.push(x); } else { ours.push(x); } } } }
        let list = |v: Option<&Value>, k: &[&str], kind| v.map_or(vec![], |v| k.iter().flat_map(|k| cards(&v[*k], kind)).collect::<Vec<_>>()); let (apps, games, free) = (list(p, &["apps"], "play"), list(p, &["games"], "play"), list(n, &["first", "new", "fresh"], "droid")); if !games.is_empty() { plays = games.clone(); }
        let mut told: HashSet<String> = HashSet::new(); let mut rest = |l: &[Card], most: usize| -> Vec<Card> { l.iter().filter(|c| told.insert(c.at())).take(most).cloned().collect() };
        if let Some(x) = self.day(&ours, s.day, 10).map(|x| rest(std::slice::from_ref(x), 1)).and_then(|l| l.into_iter().next()) { c = c.add(self.hero(&x, "App of the Day", wide, wide / WIDE, false, a)); }
        let l = rest(&ours, 5); if !l.is_empty() { c = c.add(self.deck("Made for astraOS", "Collection", &l, wide, d, a)); }
        if let Some(x) = self.day(&plays, s.day, 12).map(|x| rest(std::slice::from_ref(x), 1)).and_then(|l| l.into_iter().next()) { c = c.add(self.hero(&x, "Game of the Day", wide, wide / WIDE, false, a)); }
        let l = rest(&apps, 12); if !l.is_empty() { c = c.add(self.part("Popular apps", &l, w, a)); }
        if let Some(x) = self.day(&free, s.day, 14).map(|x| rest(std::slice::from_ref(x), 1)).and_then(|l| l.into_iter().next()) { c = c.add(self.hero(&x, "Free and open", wide, wide / WIDE, false, a)); }
        let l = rest(&free, 5); if !l.is_empty() { c = c.add(self.deck("Free and open", "Collection", &l, wide, d, a)); }
        let l = rest(&plays, 12); if !l.is_empty() { c = c.add(self.part("Popular games", &l, w, a)); }
        self.root("home", h, "", c, a)
    }
    /// Games, and apps: plates that one pushes aside, then what is wanted most.
    fn games(&self, w: f32, h: f32, a: &mut Acts) -> View {
        let of = |q: &str, k| self.get(q).map_or(vec![], |v| cards(if v.is_array() { v } else { &v["apps"] }, k)); let (o, p, n) = (of("/api/market/apps?cat=games", "ours"), of("/play/cat/games", "play"), of("/api/droid/list/games", "droid")); let mut c = column().gap(24.0).align(Side::Fill).fill_w();
        if o.is_empty() && p.is_empty() && n.is_empty() { return self.root("games", h, "Games", c.add(self.waits("/api/droid/list/games", a)), a); }
        let first: Vec<Card> = p.iter().take(3).chain(o.iter().take(3)).chain(n.iter().take(if p.is_empty() { 3 } else { 0 })).cloned().collect(); c = c.add(self.front(&first, w, a)); let left = |l: Vec<Card>, n: usize| l.into_iter().filter(|c| !first.iter().any(|f| f.at() == c.at())).take(n).collect::<Vec<_>>();
        for (name, l) in [("Popular games", left(p, 24)), ("Made for astraOS", left(o, 12)), ("Free and open", left(n, 24))] { if !l.is_empty() { c = c.add(self.part(name, &l, w, a)); } } self.root("games", h, "Games", c, a)
    }
    fn apps(&self, w: f32, h: f32, d: bool, a: &mut Acts) -> View {
        let (o, p, n) = (self.get("/api/market/home"), self.get("/play/home"), self.get("/api/droid/home")); let mut c = column().gap(24.0).align(Side::Fill).fill_w(); if let Some(u) = self.updates_to(d, a) { c = c.add(u); }
        if o.is_none() && p.is_none() && n.is_none() { return self.root("apps", h, "Apps", c.add(self.waits("/api/droid/home", a)), a); }
        let mut seen = HashSet::new(); let mut fresh = |l: Vec<Card>, most: usize| -> Vec<Card> { l.into_iter().filter(|c| seen.insert(c.at())).take(most).collect() };
        if let Some(o) = o { let l = fresh(["new", "first", "top", "ours"].iter().flat_map(|k| cards(&o[*k], "ours")).collect(), 24); if !l.is_empty() { let (f, r) = l.split_at(l.len().min(6)); c = c.add(self.front(f, w, a)); if !r.is_empty() { c = c.add(self.part("Made for astraOS", r, w, a)); } } }
        if let Some(p) = p { let l = fresh(cards(&p["apps"], "play"), 24); if !l.is_empty() { c = c.add(self.part("Popular apps", &l, w, a)); } }
        if let Some(n) = n { let l = fresh(["first", "new", "fresh"].iter().flat_map(|k| cards(&n[*k], "droid")).collect(), 24); if !l.is_empty() { c = c.add(self.part("Free and open", &l, w, a)); } }
        self.root("apps", h, "Apps", c, a)
    }
    fn look(&self, d: bool, h: f32, a: &mut Acts) -> View {
        let find = a.on(Msg::Go("shop".into(), "to find".into())); let mut c = column().gap(24.0).align(Side::Fill).fill_w();
        c = c.add(row().gap(10.0).fill_w().h(46.0).pad2(15.0, 0.0).round(23.0).bg(plate(d)).press(0.985).tap(find).key("find").add(symbol("magnifying-glass.bold", 17.0).col(Tone::Text2)).add(text(t("Search apps"), 16.0).col(Tone::Text2).fill_w()));
        let g: Vec<View> = CATS.iter().map(|(id, name, sym, col)| { let to = a.on(Msg::Go("shop".into(), format!("to cat {id}"))); let q = hex(*col); column().align(Side::Fill).fill_w().h(92.0).pad4(14.0, 13.0, 12.0, 12.0).round(22.0).bg(q.mix(black(1.0), 0.10)).clip().press(0.96).light().tap(to).key(*id).add(row().fill_w().add(symbol(*sym, 27.0).col(white(1.0)))).add(gap()).add(text(t(name), 16.0).weight(680).lines(1).fits().col(white(1.0)).fill_w()) }).collect();
        c = c.add(column().gap(10.0).align(Side::Fill).fill_w().add(text(t("Categories"), 20.0).weight(700).col(Tone::Text)).add(columns(2).fill_w().kids(g))).add(small(t("The other apps come from Google Play and F-Droid; what you search for is sent to both. You do not need a Google account.")));
        self.root("look", h, "Search", c, a)
    }
    /// What is found under one name or kind: ours in front, then the others, each under where it comes from. While one is still asked, that shows.
    fn lists(&self, o: &str, p: &str, d: &str, a: &mut Acts) -> View {
        let of = |q: &str, k: &'static str| self.get(q).map(|v| cards(if v.is_array() { v } else { &v["apps"] }, k)); let l = [(o, "ours", of(o, "ours")), (p, "play", of(p, "play")), (d, "droid", of(d, "droid"))]; let more = a.on(Msg::Go("shop".into(), "whole".into())); let mut c = column().gap(22.0).align(Side::Fill).fill_w().key("lists"); let mut any = false;
        for (_, k, v) in &l { let Some(v) = v.as_ref().filter(|v| !v.is_empty()) else { continue }; any = true; let most = if *k == "ours" || self.whole { v.len() } else { v.len().min(12) }; c = c.add(column().gap(6.0).align(Side::Fill).fill_w().key(("from", *k)).add(text(from(k), 20.0).weight(700).col(Tone::Text)).add(self.list(&v[..most], a)).add_if(most < v.len(), || row().hug().key("more").press(0.94).tap(more).pad4(0.0, 6.0, 12.0, 6.0).add(text(t("Show more"), 14.5).weight(600).col(hex(PINK))))); }
        let open = l.iter().any(|(q, _, v)| v.is_none() && !self.failed(q)); if open { return c.add(pile().fill_w().h(if any { 70.0 } else { 220.0 }).key("waits").add(ring(None, 30.0))); }
        if any { c } else if l.iter().all(|(q, ..)| self.failed(q)) { self.waits(d, a) } else { text(t("Nothing found"), 16.0).col(Tone::Text2).center().fill_w().pad4(0.0, 50.0, 0.0, 0.0).key("none") }
    }
    fn list(&self, l: &[Card], a: &mut Acts) -> View { column().gap(2.0).align(Side::Fill).fill_w().kids(l.iter().map(|c| self.line(c, a)).collect::<Vec<_>>()) }
    fn cat(&self, id: &str, _: &Sys, h: f32, a: &mut Acts) -> View {
        let name = CATS.iter().find(|c| c.0 == id).map_or(id, |c| c.1); let back = a.on(Msg::Go("shop".into(), "back".into())); let l = self.lists(&format!("/api/market/apps?cat={id}"), &format!("/play/cat/{id}"), &format!("/api/droid/list/{id}"), a);
        page(name, Some((&self.before(), back)), h, l)
    }
    fn found(&self, s: &Sys, now: f64, h: f32, a: &mut Acts) -> View {
        let back = a.on(Msg::Go("shop".into(), "back".into())); let mut f = field(&self.find, t("Search apps"), a.text(Msg::Shop)).fill_w().focus().key("words"); if let Kind::Field { bare, size, .. } = &mut f.kind { *bare = true; *size = 16.0; }
        let mut c = column().gap(14.0).align(Side::Fill).fill_w().add(row().gap(10.0).fill_w().h(46.0).pad2(15.0, 0.0).round(23.0).bg(plate(s.dark)).key("find").add(symbol("magnifying-glass.bold", 17.0).col(Tone::Text2)).add(f)); let w = self.find.trim(); if w.chars().count() < 2 { return page("Search apps", Some((&self.before(), back)), h, c); }
        let (po, pp, pd) = (format!("/api/market/apps?q={}", esc(w)), format!("/play/find?q={}", esc(w)), format!("/api/droid/find?q={}", esc(w))); if !self.rests(now) && !self.said.contains_key(&self.path(&pd)) { return page("Search apps", Some((&self.before(), back)), h, c.add(self.waits("", a))); }
        c = c.add(self.lists(&po, &pp, &pd, a)); page("Search apps", Some((&self.before(), back)), h, c)
    }
    fn updates(&self, _: &Sys, h: f32, a: &mut Acts) -> View {
        let back = a.on(Msg::Go("shop".into(), "back".into())); let l = self.news(); let mut c = column().gap(16.0).align(Side::Fill).fill_w(); if l.is_empty() { return page("Updates", Some((&self.before(), back)), h, c.add(text(t("Everything is up to date"), 16.0).col(Tone::Text2).center().fill_w().pad4(0.0, 60.0, 0.0, 0.0))); }
        let all = a.on(Msg::Go("shop".into(), "all".into())); if l.len() > 1 { c = c.add(pile().fill_w().h(50.0).round(25.0).bg(hex(PINK)).press(0.97).light().tap(all).add(text(t("Update All"), 16.0).weight(600).col(white(1.0)).center())); }
        for (x, notes) in &l { c = c.add(column().gap(4.0).align(Side::Fill).fill_w().key(("up", x.at())).add(self.line(x, a)).add_if(!notes.is_empty(), || text(notes, 13.0).lead(1.4).lines(5).col(Tone::Text2).fill_w().pad4(66.0, 0.0, 0.0, 4.0))); } page("Updates", Some((&self.before(), back)), h, c)
    }
    /// What people think of it: how many stars, and the newest words; in our own part of the Market one can say it oneself.
    fn stars(&self, x: &Card, v: &Value, s: &Sys, w: f32, a: &mut Acts) -> Option<View> {
        let ours = x.kind == "ours"; let rated = v["rated"].as_u64().unwrap_or(0); if !ours && rated == 0 { return None; } let d = s.dark; let gold = hex(0xff9f0a);
        let mut c = column().gap(12.0).align(Side::Fill).fill_w().key("stars"); let l = self.words_of(x, v); let all = a.on(Msg::Go("shop".into(), format!("to said {} {}", x.kind, x.id)));
        c = c.add(row().gap(8.0).fill_w().add(text(t("Ratings & Reviews"), 18.0).weight(700).lines(1).col(Tone::Text).fill_w()).add_if(l.len() > 2, || row().hug().press(0.94).tap(all).key("all").add(text(t("See All"), 15.0).weight(500).col(hex(PINK)))));
        if rated > 0 {
            let each: Vec<f32> = v["each"].as_array().into_iter().flatten().map(|n| n.as_f64().unwrap_or(0.0) as f32).collect(); let most: f32 = each.iter().sum(); let many = match v["many_rated"].as_str().unwrap_or("") { "" if ours => if rated == 1 { t("1 rating").into() } else { tf("{} ratings", &rated.to_string()) }, m => tf("{} ratings", m) };
            let bars = column().gap(5.0).fill_w().align(Side::Fill).kids((1..=5usize).rev().map(|n| { let p = if most > 0.0 { each.get(n - 1).copied().unwrap_or(0.0) / most } else { 0.0 }; let wide = w - 40.0 - 112.0 - 18.0 - 16.0; row().gap(8.0).fill_w().h(9.0).key(("bar", n)).add(text(n.to_string(), 10.5).weight(600).col(Tone::Text3).w(8.0)).add(pile().w(wide).h(5.0).round(2.5).bg(Tone::Field).clip().add(pile().size((wide * p).max(if p > 0.0 { 5.0 } else { 0.0 }), 5.0).round(2.5).bg(Tone::Text2).at(0.0, 0.5))) }).collect::<Vec<_>>());
            c = c.add(row().gap(18.0).fill_w().align(Side::Center).add(column().gap(1.0).w(112.0).align(Side::Center).add(text(tongue::dec(&format!("{:.1}", v["stars"].as_f64().unwrap_or(0.0))), 50.0).weight(700).lead(1.05).lines(1).col(Tone::Text)).add(text(t("out of 5"), 12.5).weight(600).lines(1).col(Tone::Text2))).add(column().gap(8.0).fill_w().align(Side::Fill).add(bars).add(row().fill_w().add(gap()).add(text(many, 12.0).lines(1).col(Tone::Text3)))));
        } else { c = c.add(small(t("Nobody has rated it yet."))); }
        if ours && !s.who.is_empty() {
            let at = x.at(); let word = self.word.as_ref().filter(|w| w.at == at); let mine = v["mine"]["stars"].as_u64().unwrap_or(0) as u8; let now = word.map_or(mine, |w| w.stars); let goes = word.is_some_and(|w| w.state == "goes");
            let mut b = column().gap(12.0).align(Side::Fill).fill_w().round(22.0).bg(plate(d)).pad2(16.0, 14.0).key("mine"); let mut r = row().gap(2.0).hug();
            for n in 1..=5u8 { let act = a.on(Msg::Go("shop".into(), format!("rate {n} {at}"))); r = r.add(pile().size(38.0, 40.0).press(0.8).feels("select").tap(act).tip(tf("{} stars", &n.to_string())).key(("star", n)).add(symbol(if n <= now { "star.fill" } else { "star.bold" }, 25.0).col(if n <= now { Col::from(gold) } else { Tone::Text3.into() }))); }
            b = b.add(row().gap(8.0).fill_w().add(text(t(if word.is_none() && mine > 0 { "Your rating" } else { "Tap to rate" }), 15.0).weight(500).lines(1).fits().col(Tone::Text).fill_w()).add(r));
            if let Some(k) = word {
                let done = a.on(Msg::Go("shop".into(), "say".into())); let no = a.on(Msg::Go("shop".into(), "rate".into())); let e = View::new(Kind::Editor { v: k.text.clone(), lang: String::new(), act: a.text(Msg::Shop), size: 16.0, numbers: false, mono: false, go: 0, marks: vec![], names: vec![], grow: 7, done: 0, hint: t("What do you think of it? (optional)"), ink: None }).fill_w().key("says");
                b = b.add(pile().fill_w().min_h(50.0).round(16.0).bg(Tone::Field).pad2(14.0, 13.0).key("box").add(e)).add_if(!k.state.is_empty() && !goes, || row().gap(8.0).fill_w().key("no").add(symbol("warning.fill", 17.0).col(hex(0xffc93c))).add(text(t(&k.state), 13.5).lead(1.3).col(Tone::Text2).fill_w()));
                b = b.add(row().gap(10.0).fill_w().key("do").add(pile().fill_w().h(44.0).round(22.0).bg(Tone::Field).press(0.96).tap(no).add(text(t("Cancel"), 15.0).weight(600).col(Tone::Text))).add(pile().fill_w().h(44.0).round(22.0).bg(hex(PINK)).press(0.96).light().tap(if goes { 0 } else { done }).add(if goes { ring(None, 20.0) } else { text(t("Send"), 15.0).weight(600).col(white(1.0)) })));
            } else if let Some(m) = v["mine"]["text"].as_str().filter(|m| !m.is_empty()) { b = b.add(text(m, 14.0).lead(1.4).lines(6).col(Tone::Text2).fill_w().key("my")); }
            c = c.add(b);
        }
        if !l.is_empty() { let wide = if l.len() == 1 { w - 40.0 } else { ((w - 40.0) * 0.88).floor() }; let n = l.len().min(8); let v: Vec<View> = l.iter().take(8).enumerate().map(|(i, r)| { let v = one_says(r, d, 5).w(wide).key(("says", i)); if n == 1 { v } else { v.h(164.0) } }).collect(); let r = row().gap(12.0).align(Side::Start).kids(v); c = c.add(if n == 1 { r.fill_w() } else { along(r, w, wide + 12.0) }); }
        Some(c)
    }
    /// The words come with the page in our own part; Google Play is asked for them by themselves.
    fn words_of<'a>(&'a self, x: &Card, v: &'a Value) -> &'a [Value] { match x.kind { "ours" => v["said"].as_array().map_or(&[], |l| l), "play" => self.get(&format!("/play/said/{}", esc(&x.id))).and_then(|v| v.as_array()).map_or(&[], |l| l), _ => &[] } }
    fn all_said(&self, with: &str, s: &Sys, h: f32, a: &mut Acts) -> View {
        let (k, id) = with.split_once(' ').unwrap_or(("ours", with)); let p = page_of(k, id); let back = a.on(Msg::Go("shop".into(), "back".into())); let mut c = column().gap(12.0).align(Side::Fill).fill_w();
        if let Some((v, x)) = self.get(&p).and_then(|v| Some((v, Card::read(v, kind(k))?))) { for (i, r) in self.words_of(&x, v).iter().enumerate() { c = c.add(one_says(r, s.dark, 0).key(("says", i))); } } page("Reviews", Some((&self.before(), back)), h, c)
    }
    fn app(&self, with: &str, s: &Sys, w: f32, h: f32, a: &mut Acts) -> View {
        let (k, id) = with.split_once(' ').unwrap_or(("droid", with)); let p = page_of(k, id); let back = a.on(Msg::Go("shop".into(), "back".into())); let d = s.dark; let Some(v) = self.get(&p) else { return page("", Some((&self.before(), back)), h, self.waits(&p, a)) }; let Some(x) = Card::read(v, kind(k)) else { return page("", Some((&self.before(), back)), h, self.waits(&p, a)) };
        let head = row().gap(16.0).fill_w().align(Side::Start).add(self.icon(&x, 96.0)).add(column().gap(3.0).fill_w().min_h(96.0).add(text(&x.name, 21.0).weight(700).lead(1.15).lines(2).col(Tone::Text).fill_w()).add_if(!x.by.is_empty(), || text(&x.by, 13.5).lines(1).col(Tone::Text2).fill_w()).add(text(from(&x.kind), 12.5).weight(500).lines(1).col(if k == "ours" { hex(PINK).into() } else { Col::from(Tone::Text3) }).fill_w()).add(space(5.0)).add_if(x.no.is_empty() || !x.price.is_empty() || self.here(&x).is_some(), || self.knob(&x, true, a)));
        let fact = |n: &str, v: String| column().gap(3.0).fill_w().align(Side::Center).add(text(t(n), 11.5).weight(500).lines(1).col(Tone::Text3)).add(text(v, 15.0).weight(600).lines(1).fits().col(Tone::Text2)); let mut f = row().gap(4.0).fill_w().pad2(0.0, 2.0).add(fact("Version", x.version.clone())).add(fact("Storage", crate::mine::size(x.size))); let rated = v["rated"].as_u64().unwrap_or(0); f = if rated > 0 { f.add(fact("Rating", format!("★ {}", tongue::dec(&format!("{:.1}", v["stars"].as_f64().unwrap_or(0.0)))))) } else { let l = v["licence"].as_str().unwrap_or(""); let f = f; f.add_if(!l.is_empty(), || fact("Licence", l.replace("-or-later", "+").replace("-only", ""))) }; let many = v["many"].as_str().unwrap_or(""); f = f.add_if(!many.is_empty(), || fact("Downloads", many.into()));
        let out = self.out.as_ref().filter(|o| o.0 + 1 == self.way.len() && o.1 == x.at()); let mut c = column().gap(20.0).align(Side::Fill).fill_w().add_if(out.is_none(), || head); if let Some(j) = self.jobs.get(&x.at()).filter(|j| j.state != "comes" && j.state != "lays") { c = c.add(row().gap(11.0).fill_w().key("wrong").add(symbol("warning.fill", 20.0).col(hex(0xffc93c))).add(text(t(&j.state), 14.5).lead(1.3).col(Tone::Text).fill_w())); } else if !x.no.is_empty() { c = c.add(row().gap(11.0).fill_w().key("no").add(symbol("info.fill", 20.0).col(Tone::Text2)).add(text(t(why(&x.no)), 14.5).lead(1.35).col(Tone::Text).fill_w())); } c = c.add(f);
        let l: Vec<String> = v["shots"].as_array().into_iter().flatten().filter_map(|x| x.as_str().or(x["src"].as_str()).map(String::from)).collect(); if !l.is_empty() { let ratio = |n: &String| gfx::assets::picture(n).map_or(0.48, |i| { let (w, h) = i.size(); (w / h.max(1.0)).clamp(0.4, 2.4) }); let lies = l.first().and_then(|u| self.pic(u, true)).is_some_and(|n| ratio(&n) > 1.0); let sh = if lies { 196.0 } else { 372.0 }; c = c.add(along(row().gap(12.0).kids(l.iter().enumerate().map(|(i, u)| { let n = self.pic(u, true); let sw = sh * n.as_ref().map_or(0.48, ratio); let p = pile().size(sw, sh).round(22.0).bg(plate(d)).clip().key(("shot", i)); match n { Some(n) => p.add(image(n).size(sw, sh)), None => p } }).collect::<Vec<_>>()), w, 0.0)); }
        let long = words(v["long"].as_str().unwrap_or("")); if !x.about.is_empty() { c = c.add(text(&x.about, 16.0).weight(550).lead(1.35).col(Tone::Text).fill_w()); } if !long.is_empty() && long != x.about { let more = !self.whole && (long.chars().count() > 260 || long.lines().count() > 5); let act = a.on(Msg::Go("shop".into(), "whole".into())); c = c.add(column().gap(6.0).align(Side::Fill).fill_w().add(text(long, 14.5).lead(1.5).lines(if more { 5 } else { 60 }).col(Tone::Text2).fill_w()).add_if(more, || row().hug().key("more").press(0.94).tap(act).pad4(0.0, 4.0, 12.0, 4.0).add(text(t("Show more"), 14.5).weight(600).col(hex(PINK))))); }
        let notes = words(v["notes"].as_str().or(v["versions"][0]["notes"].as_str()).unwrap_or("")); if !notes.is_empty() { c = c.add(column().gap(6.0).align(Side::Fill).fill_w().add(text(t("What's New"), 18.0).weight(700).col(Tone::Text)).add(text(notes, 14.5).lead(1.45).lines(14).col(Tone::Text2).fill_w())); }
        if let Some(r) = self.stars(&x, v, s, w, a) { c = c.add(r); }
        let may: Vec<&str> = v["may"].as_array().or(v["allow"].as_array()).into_iter().flatten().filter_map(|x| x.as_str()).map(asks).collect(); let asks: Vec<View> = ASKS.iter().filter(|k| may.contains(&k.0)).map(|k| row().gap(13.0).fill_w().min_h(46.0).pad2(16.0, 0.0).key(k.0).add(symbol(k.1, 20.0).col(Tone::Text2).size(24.0, 24.0)).add(text(t(k.2), 15.0).lines(1).col(Tone::Text).fill_w())).collect(); if !asks.is_empty() { c = c.add(column().gap(8.0).align(Side::Fill).fill_w().add(text(t("It can ask to use"), 18.0).weight(700).col(Tone::Text)).add(rows(d, 53.0, asks))); }
        for b in v["but"].as_array().into_iter().flatten().filter_map(|b| b.as_str()) { let w = match b { "GMS" => t("It expects Google's services, which astraOS does not have. Some parts, like notifications, may not work."), "Buys" => t("It sells things inside the app."), "Ads" => t("It shows advertising."), "Tracking" => t("It reports what you do in it, without being asked."), "NonFreeNet" => t("It needs a service on the internet that is not free software."), "KnownVuln" => t("It has a known security problem."), "NonFreeAdd" | "NonFreeDep" | "NonFreeAssets" => t("It uses or recommends parts that are not free software."), _ => continue }; c = c.add(row().gap(11.0).fill_w().key(("but", b.to_string())).add(symbol("info.fill", 19.0).col(Tone::Text3)).add(text(w, 13.5).lead(1.35).col(Tone::Text2).fill_w())); }
        let site = v["site"].as_str().unwrap_or(""); let mut end = vec![]; if k == "play" && !x.price.is_empty() { if x.no == "paid" { end.push(crate::pages::line("google-logo.bold", hex(0x4285f4), "Google account", "", a.on(Msg::Go("page".into(), "x>google".into())))); } end.push(crate::pages::line("shopping-bag.fill", hex(0x34a853), "Buy at Google Play", &x.price, a.on(Msg::Go("file".into(), format!("https://play.google.com/store/apps/details?id={}", x.id))))); } if site.starts_with("https://") { end.push(crate::pages::line("globe.fill", hex(0x32ade6), "Website", "", a.on(Msg::Go("file".into(), site.into())))); } if let Some((_, same)) = self.here(&x).filter(|h| !h.0.fixed) { let at = if same { x.at() } else { format!("{}:{}", if k == "play" { "droid" } else { "play" }, x.id) }; let act = a.on(Msg::Go("shop".into(), format!("drop {at}"))); end.push(row().gap(13.0).fill_w().min_h(52.0).pad4(15.0, 0.0, 14.0, 0.0).press(0.985).tap(act).key("drop").add(crate::pages::mark("trash.fill", hex(0xff3b30), 32.0)).add(text(if self.sure { tf("Remove “{}”?", &x.name) } else { t("Remove") }, 16.0).weight(500).lines(1).col(hex(0xff453a)).fill_w())); } if !end.is_empty() { c = c.add(rows(d, 60.0, end)); }
        if let Some(o) = out { let k = w / WIDE; return pile().fill().add(scroll(column().align(Side::Fill).fill_w().min_h(h).add(self.hero(&x, &o.2, w, k, true, a)).add(pile().fill_w().pad4(20.0, 20.0, 20.0, 46.0).add(c))).fill()).add(pile().size(36.0, 36.0).round(18.0).bg(black(0.42)).border(1.0, white(0.16)).press(0.86).light().tap(back).tip(t("Close")).key("back").trans(Trans::Pop).at(1.0, 0.0).shift(-18.0, 58.0).add(symbol("x.bold", 16.0).col(white(1.0)))); }
        page("", Some((&self.before(), back)), h, c)
    }
}
/// Pushed aside from one edge of the screen to the other, although the page keeps clear of them.
fn along(r: View, w: f32, step: f32) -> View { let s = scroll_x(r.pad4(20.0, 0.0, 20.0, 0.0)).w(w).hug_h(); pile().w(w - 40.0).hug_h().pad4(-20.0, 0.0, -20.0, 0.0).add(if step > 0.0 { s.steps(step) } else { s }) }
/// What one person has written, with the stars they gave. `lines`: no more than so many (0: all of it, with what its maker has answered).
fn one_says(r: &Value, d: bool, lines: u16) -> View {
    let n = r["stars"].as_u64().unwrap_or(0); let when = tongue::at(r["time"].as_f64().unwrap_or(0.0)); let reply = r["answer"].as_str().unwrap_or("");
    column().gap(7.0).align(Side::Fill).fill_w().round(22.0).bg(plate(d)).pad2(16.0, 14.0)
        .add(row().gap(8.0).fill_w().add(text(r["name"].as_str().unwrap_or(""), 15.0).weight(600).lines(1).col(Tone::Text).fill_w()).add(text(tongue::fmt(&when, "d MMM yyyy"), 12.5).lines(1).col(Tone::Text3)))
        .add(row().gap(1.5).hug().kids((1..=5u64).map(|i| symbol("star.fill", 13.0).col(if i <= n { Col::from(hex(0xff9f0a)) } else { Tone::Line.into() })).collect::<Vec<_>>()))
        .add(text(r["text"].as_str().unwrap_or(""), 14.5).lead(1.4).lines(if lines > 0 { lines } else { 200 }).col(Tone::Text2).fill_w())
        .add_if(lines == 0 && !reply.is_empty(), || column().gap(3.0).align(Side::Fill).fill_w().pad4(12.0, 4.0, 0.0, 0.0).add(text(t("The developer's answer"), 13.0).weight(600).lines(1).col(Tone::Text)).add(text(reply, 13.5).lead(1.4).lines(100).col(Tone::Text2).fill_w()))
}
fn small(s: String) -> View { text(s, 13.0).lead(1.4).col(Tone::Text2).fill_w() }
fn page_of(kind: &str, id: &str) -> String { if kind == "ours" { format!("/api/market/app/{}", esc(id)) } else if kind == "play" { format!("/play/app/{}", esc(id)) } else { format!("/api/droid/app/{}", esc(id)) } }
/// The names of Android in ours (panel::ASKS); those of our packages for phones are of Android too.
fn asks(p: &str) -> &str { match p.rsplit('.').next().unwrap_or(p) { "INTERNET" => "network", "READ_MEDIA_IMAGES" | "READ_MEDIA_VIDEO" => "photos", "READ_EXTERNAL_STORAGE" | "MANAGE_EXTERNAL_STORAGE" | "WRITE_EXTERNAL_STORAGE" => "files", "RECORD_AUDIO" => "microphone", "CAMERA" => "camera", "ACCESS_FINE_LOCATION" | "ACCESS_COARSE_LOCATION" => "place", "READ_CONTACTS" => "people", "READ_CALENDAR" => "days", "READ_SMS" | "SEND_SMS" | "RECEIVE_SMS" => "words", "CALL_PHONE" | "READ_CALL_LOG" => "calls", "BLUETOOTH_CONNECT" | "BLUETOOTH_SCAN" => "near", "POST_NOTIFICATIONS" => "notes", _ => p } }
/// Descriptions come with marks of web pages in them: the words, with their paragraphs.
fn words(s: &str) -> String {
    let mut o = String::new(); let mut tag = None::<String>; for c in s.chars() { match &mut tag { Some(g) => if c == '>' { let g = tag.take().unwrap_or_default().to_lowercase(); let n = g.trim_start_matches('/').split([' ', '/']).next().unwrap_or(""); if matches!(n, "p" | "br" | "ul" | "ol" | "h1" | "h2" | "h3" | "div") { o.push('\n'); } else if g == "li" { o.push_str("\n• "); } } else if g.len() < 300 { g.push(c); }, None => if c == '<' { tag = Some(String::new()); } else { o.push(c); } } }
    let o = o.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "’").replace("&nbsp;", " ").replace("\n* ", "\n• ").replace("\n- ", "\n• "); let mut l: Vec<&str> = vec![]; for x in o.lines().map(|x| x.trim()) { if x == "•" || x.is_empty() && l.last().is_none_or(|p| p.is_empty()) { continue; } l.push(x); } l.join("\n").trim().to_string()
}
#[cfg(test)]
mod tests { use super::*; use crate::host::Host;
    #[test] fn a_card_opens_and_shuts() { tongue::within("en", || { let mut s = shop(); s.pans.get_mut()[0].ui.set(ui::pile().fill().add(ui::pile().size(80.0, 90.0).key(("hero", "droid:org.a.b".to_string())))); let mut m = vec![];
        assert_eq!(s.go("hero droid org.a.b App of the Day", &mut m), Some(true)); assert_eq!(s.way, ["home", "app droid org.a.b"]); let o = s.out.clone().unwrap(); assert_eq!((o.0, o.1.as_str(), o.2.as_str(), o.3.w), (1, "droid:org.a.b", "App of the Day", 80.0)); assert!(s.card_of(false).is_some() && s.card_of(true).is_none());
        assert_eq!(s.go("back", &mut m), Some(false)); assert!(s.card_of(true).is_some()); assert_eq!(s.go("to app droid org.a.b", &mut m), Some(true)); assert!(s.card_of(false).is_none(), "from a list it is a page like any other");
        s.back(); s.go("tab games", &mut m); assert_eq!(s.way, ["games"]); s.open(); assert_eq!(s.way, ["home"]); }); }
    fn shop() -> Shop { let mut s = Shop::new(Theme::default()); let k = s.path("/api/droid/app/org.a.b"); s.tell("said", &json!([k, { "id": "org.a.b", "name": "Bee", "version": "1.2", "code": 12, "size": 5, "file": "https://f-droid.org/repo/a.apk", "sum": "aa", "may": ["INTERNET", "CAMERA"], "long": "x" }])); s }
    #[test] fn it_asks_once_and_goes_deeper_and_back() { tongue::within("en", || { let mut s = shop(); s.view(&crate::host::Demo::new().sys().clone(), 0.0, 384.0, 832.0, &mut Acts::default()); let w = s.wants(); assert!(w.iter().any(|x| x.starts_with("ask /api/market/home?lang=")) && w.iter().any(|x| x.starts_with("ask /api/droid/home?lang="))); s.view(&crate::host::Demo::new().sys().clone(), 0.0, 384.0, 832.0, &mut Acts::default()); assert!(s.wants().is_empty()); let mut a = vec![]; assert_eq!(s.go("to app droid org.a.b", &mut a), Some(true)); assert_eq!(s.go("to app droid org.a.b", &mut a), None); assert_eq!(s.pans.borrow().len(), 2); assert!(s.back() && !s.back()); assert_eq!(s.pans.borrow().len(), 1); }); }
    #[test] fn an_app_is_fetched_with_its_sum() { tongue::within("en", || { let mut s = shop(); let mut a = vec![]; s.go("get droid:org.a.b", &mut a); let Msg::Go(w, v) = &a[0] else { panic!() }; assert_eq!(w, "shop out"); let v: Value = serde_json::from_str(v.strip_prefix("get ").unwrap()).unwrap(); assert_eq!((v["sum"].as_str(), v["code"].as_i64()), (Some("aa"), Some(12))); assert_eq!(s.jobs["droid:org.a.b"].state, "comes"); s.tell("job", &json!(["droid:org.a.b", 1, ""])); assert!(s.jobs.is_empty()); a.clear(); s.go("get droid:no.such", &mut a); assert!(a.is_empty() && s.jobs["droid:no.such"].state == "comes" && s.due().is_none()); let k = s.path("/api/droid/app/no.such"); s.tell("said", &json!([k, { "id": "no.such", "name": "N", "file": "f", "sum": "s" }])); assert_eq!(s.due().as_deref(), Some("droid:no.such")); s.go("get droid:no.such", &mut a); assert_eq!(a.len(), 1); a.clear(); s.go("get droid:none", &mut a); let k = s.path("/api/droid/app/none"); s.tell("said", &json!([k, null])); assert!(s.due().is_none() && s.jobs["droid:none"].state.starts_with("The Market")); s.go("drop droid:org.a.b", &mut a); assert!(a.is_empty()); s.go("drop droid:org.a.b", &mut a); assert_eq!(a.len(), 1); }); }
    #[test] fn what_came_with_the_phone_is_there() { tongue::within("en", || {
        let mut s = shop(); let c = Card::read(&json!({ "id": "calculator", "name": "Calculator", "version": "28.0", "file": "f", "sum": "s" }), "ours").unwrap(); assert!(s.here(&c).is_none());
        s.tell("have", &json!({ "ours:calculator": { "version": "27.3", "home": "calculator", "fixed": true }, "ours:notes": { "version": "27.3", "home": "notes", "fixed": true, "kept": true } }));
        let h = s.here(&c).unwrap().0.clone(); assert!(h.fixed && s.fresh(&c, &h), "a newer one from the same hand is an update"); assert!(!s.fresh(&c, &Have { kept: true, ..h })); assert_eq!(s.mine("ours"), "calculator:27.3", "only these are asked about");
    }); }
    #[test] fn one_says_what_one_thinks() { tongue::within("en", || {
        let mut s = shop(); let page = s.path("/api/market/app/calculator"); let v = json!({ "id": "calculator", "name": "Calculator", "version": "27.3", "file": "f", "sum": "s", "stars": 4.0, "rated": 1, "each": [0, 0, 0, 1, 0], "said": [{ "name": "Ada", "stars": 4, "text": "Good", "time": 1798775822 }], "mine": { "stars": 2, "text": "Hm" } });
        let mut m = vec![]; s.go("to app ours calculator", &mut m); let y = crate::host::Demo::new().sys().clone(); s.tell("said", &json!([page, v])); s.view(&y, 0.0, 384.0, 832.0, &mut Acts::default()); s.wants();
        s.go("rate 5 ours:calculator", &mut m); assert_eq!(s.word.as_ref().map(|w| (w.stars, w.text.as_str())), Some((5, "Hm"))); s.write("Very good ".into(), 0.0); assert_eq!(s.find, ""); m.clear(); s.go("say", &mut m); s.go("say", &mut m); s.view(&y, 0.0, 384.0, 832.0, &mut Acts::default());
        assert_eq!(m.len(), 1, "once"); let Msg::Go(_, o) = &m[0] else { panic!() }; let o: Value = serde_json::from_str(o.strip_prefix("rate ").unwrap()).unwrap(); assert_eq!(o, json!({ "app": "calculator", "stars": 5, "text": "Very good" }));
        s.tell("rated", &json!(["calculator", "This app is yours"])); assert_eq!(s.word.as_ref().unwrap().state, "This app is yours"); s.tell("rated", &json!(["calculator", ""])); assert!(s.word.is_none()); s.view(&y, 0.0, 384.0, 832.0, &mut Acts::default()); assert!(s.wants().iter().any(|w| w.contains("/app/calculator")), "the page comes anew"); assert!(s.said.contains_key(&page));
    }); }
    #[test] fn what_is_newer() { tongue::within("en", || { let mut s = shop(); s.tell("have", &json!({ "droid:org.a.b": { "version": "1.1", "code": 11, "home": "app.org.a.b" }, "ours:orbita": { "version": "1.9" } })); assert!(s.news().is_empty()); let w = s.wants(); assert!(w.iter().any(|x| x.contains("have=org.a.b%3A11"))); for x in w { let p = x.strip_prefix("ask ").unwrap(); s.tell("said", &json!([p, if p.contains("droid") { json!([{ "id": "org.a.b", "name": "Bee", "version": "1.2", "code": 12, "file": "f", "sum": "s" }]) } else { json!([{ "id": "orbita", "name": "Orbita", "version": "1.10", "file": "/f", "sum": "s", "key": "k" }]) }])); } assert_eq!(s.news().len(), 2); let mut a = vec![]; s.go("all", &mut a); assert_eq!(a.len(), 2); }); }
    #[test] fn google_play_says_why_not_and_who_put_it_there() { tongue::within("en", || {
        let mut s = shop(); let mut a = vec![]; let k = s.path("/play/app/com.a.paid"); s.go("get play:com.a.paid", &mut a); assert!(a.is_empty() && s.due().is_none() && s.jobs["play:com.a.paid"].state == "comes"); s.tell("said", &json!([k, { "id": "com.a.paid", "name": "P", "price": "1 €", "no": "paid", "file": "" }])); assert!(s.due().is_none() && s.jobs["play:com.a.paid"].state == NOT[0].1);
        s.tell("job", &json!(["play:com.a.b", 0, "phone"])); assert_eq!(s.jobs["play:com.a.b"].state, why("phone")); let c = |k| Card { kind: k, id: "com.a.b".into(), name: "B".into(), code: 9, ..Default::default() };
        s.tell("have", &json!({ "play:com.a.b": { "version": "1", "code": 5, "home": "x" } })); assert!(s.here(&c("play")).is_some_and(|h| h.1) && s.here(&c("droid")).is_some_and(|h| !h.1) && s.here(&c("ours")).is_none()); s.news(); assert!(s.wants().iter().any(|x| x.starts_with("ask /play/updates?have=com.a.b%3A5")));
    }); }
    #[test] fn ours_stand_in_front() { tongue::within("en", || {
        let mut s = shop(); for (p, id) in [("/api/market/apps?q=or", "ours1"), ("/api/droid/find?q=or", "org.d")] { let k = s.path(p); s.tell("said", &json!([k, if p.contains("market") { json!([{ "id": id, "name": id }]) } else { json!({ "apps": [{ "id": id, "name": id }] }) }])); }
        let k = s.path("/play/find?q=or"); s.tell("said", &json!([k, { "apps": (0..20).map(|i| json!({ "id": format!("com.p{i}"), "name": format!("P{i}") })).collect::<Vec<_>>() }])); s.find = "or".into(); let mut a = Acts::default(); s.found(&crate::host::Demo::new().sys().clone(), 9.0, 832.0, &mut a);
        let l: Vec<String> = a.0.iter().filter_map(|m| if let crate::acts::H::M(Msg::Go(_, w)) = m { w.strip_prefix("to app ").map(String::from) } else { None }).collect(); assert_eq!((l[0].as_str(), l[1].as_str(), l.len()), ("ours ours1", "play com.p0", 14));
    }); }
    #[test] fn words_without_marks() { tongue::within("en", || { assert_eq!(words("<p>One &amp; two</p>\n<ul><li>a</li><li>b</li></ul><br><b>End</b>"), "One & two\n\n• a\n• b\n\nEnd"); assert_eq!(words("a\n* b\n\n\n\nc"), "a\n• b\n\nc"); }); }
}
