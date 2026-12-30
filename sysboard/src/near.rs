//! What is near: other devices (PetalDrop), and the person's phone (MyAstra).
//! `astra-link` has the lines; here is what one sees of it.
use crate::{board::*, lang::{t, tf}, notes::round_icon, pane::Acts};
use gfx::{hex, white};
use serde_json::{json, Value};
use std::collections::HashMap;
use ui::*;
use wire::{Note, ToApp};

/// The notice of a call, which stays as long as the call.
pub const CALL: u64 = u64::MAX;
#[derive(Clone, Debug, PartialEq)]
pub enum N { Yes(String), No(String), Stop(String), Open(String), Show(String), Copy(String), Act(u64, usize), Write(String, String), Send(u64), Call(&'static str), Seen, Ring }
/// A notice of the phone: which of its, and what its buttons do.
struct Told { from: String, key: String, acts: Vec<(String, bool)>, clear: bool }
#[derive(Default)]
pub struct Near { pub all: Value, pub around: bool, pub room: String, asked: Option<(bool, String, bool)>, pub drops: Vec<Value>, pub phones: Vec<Value>, /// phones the server sees, which have not said yet how they are
    pub there: Vec<Value>, told: HashMap<u32, Told>, /// the answer that is being written: to which notice
    pub reply: Option<(u64, String)>, /// what went to the other devices or came from them last, and when the next goes
    pub clip: String, pub clip_at: f64, pub call: Option<Value>, /// the card of a call: 1 shown, 2 away while the app shows it
    pub card: u8, mute: bool, rang: f64, pub taking: Value, /// the phone's screen: whether it is shown, and how large it is
    screen: Value, pics: HashMap<String, String>, names: HashMap<String, String>, /// MeChat: which conversation a notice is of, and how much was not read
    pub chats: HashMap<u32, String>, pub unread: usize, /// the sound of the phone comes out here
    pub sound: bool }

fn s<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
/// A number of its own for something that has a name.
pub fn num(x: &str) -> u32 { x.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)) | 1 << 31 }
fn now_ms() -> f64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |t| t.as_millis() as f64) }
fn over(d: &Value) -> bool { matches!(s(d, "go"), "done" | "no" | "stop" | "away" | "bad") }
fn left(d: &Value) -> String { let (n, at, r) = (d["size"].as_f64().unwrap_or(0.0), d["at"].as_f64().unwrap_or(0.0), d["rate"].as_f64().unwrap_or(0.0)); if r < 1.0 { return crate::control::size(n); } let l = (n - at) / r; if l < 2.0 { crate::control::size(n) } else if l < 60.0 { tf("{} s left", &format!("{l:.0}")) } else { tf("{} min left", &format!("{:.0}", l / 60.0)) } }
/// "Beach.jpg", or "Beach.jpg and 3 more"
fn what(d: &Value) -> String { let l: Vec<&str> = d["files"].as_array().into_iter().flatten().map(|f| s(f, "name")).collect(); match l.len() { 0 => s(d, "text").to_string(), 1 => l[0].into(), 2 => tf("{} and one more", l[0]), n => tf("{} and {n} more", l[0]).replace("{n}", &(n - 1).to_string()) } }

impl Board {
    /// To the link; if it does not work, that is said.
    pub fn link_do(&mut self, what: &str, with: Value) { if let Err(e) = self.link.ask(0, 21, what, with) { crate::log(&format!("link: {e}")); } }
    fn phone_do(&mut self, to: &str, what: &str, with: Value) { self.link_do("phone.say", json!({ "to": to, "do": what, "with": with })); }
    fn news_to(&mut self, app: &str) { if let Some(c) = self.clients.by_app(app) { self.clients.send(c, &ToApp::News(app.into())); } }

    /// Whether others in this network see the computer, and whether anything may come in. ("open" was a choice until 27.2.)
    pub fn near_open(&mut self, force: bool) {
        let shut = self.conf.petal == "never"; if shut { self.near.room.clear(); } let on = !shut && (self.conf.petal != "own" || !self.near.room.is_empty()); let want = (on, self.near.room.clone(), shut);
        if !force && self.near.asked.as_ref().unwrap_or(&(false, String::new(), false)) == &want { return; }
        // (what the link does not hear now it is told as soon as it is there: `link_here`)
        self.near.asked = Some(want.clone()); let _ = self.link.ask(0, 5, "petal.open", json!({ "on": want.0, "room": want.1, "shut": want.2 }));
    }
    /// What an app of ours wants to know or do: {do, with}.
    pub fn near_ask(&mut self, c: u32, id: u32, w: &Value) -> Option<Result<Value, String>> {
        let d = s(w, "do"); let v = w["with"].clone(); if d == "say" && s(&v, "do") == "mute" { self.near.mute = v["with"]["on"] == true; }
        match d {
            "look" => Some(Ok(json!({ "all": self.near.all, "around": self.near.around, "room": self.near.room, "drops": self.near.drops, "seen": self.conf.petal, "phones": self.near.phones, "there": self.near.there, "call": self.near.call, "mute": self.near.mute, "taking": self.near.taking, "screen": self.near.screen, "sound": self.near.sound, "hand": self.hand.who, "me": self.host.sys.name, "id": self.link.state["me"] }))),
            "room" => { self.near.room = v.as_str().unwrap_or("").chars().filter(|c| c.is_ascii_alphanumeric()).take(12).collect(); self.near_open(true); Some(Ok(json!(true))) }
            // (the person looks for a device that should be there)
            "wake" => { self.link_wake(); Some(Ok(json!(true))) }
            "forget" => { self.near.drops.retain(|d| !over(d) || !(v.is_null() || d["x"] == v)); Some(Ok(json!(true))) }
            "yes" | "no" | "stop" | "send" => self.link.ask(c, id, &format!("petal.{d}"), v).err().map(Err),
            "unhand" => { self.hand_end("stop"); Some(Ok(json!(true))) }
            "say" | "photos" | "screen" | "calls" | "sound" | "hush" => self.link.ask(c, id, &format!("phone.{d}"), v).err().map(Err),
            _ => Some(Err(format!("unknown: {d}"))),
        }
    }

    /// The link is there (again): who may see us, and which phones it knows already.
    pub fn link_here(&mut self) { self.near_open(true); let _ = self.link.ask(0, 23, "phone.look", Value::Null); }
    pub fn phones_are(&mut self, v: Value) { for p in v["all"].as_array().into_iter().flatten() { let mut p = p.clone(); p["from"] = p["id"].clone(); p["do"] = json!(if p["can"].is_array() { "hi" } else { "there" }); self.phone_says(p); } }
    /// The computer slept, or came into another network: the lines of before are dead.
    pub fn link_wake(&mut self) { let _ = self.link.ask(0, 5, "wake", Value::Null); let a = self.near.asked.take(); let (on, room, shut) = a.clone().unwrap_or_default(); self.near.asked = a; let _ = self.link.ask(0, 5, "petal.open", json!({ "on": on, "room": room, "shut": shut, "again": true })); }

    // ---- PetalDrop
    pub fn petal_says(&mut self, v: Value) {
        if v["do"] == "who" { self.near.all = v["all"].clone(); self.near.around = v["around"] == true; if v["around"] == true { self.near.room = s(&v, "room").into(); } self.news_to("petal"); return; } if v["do"] != "drop" { return; }
        let x = s(&v, "x").to_string(); let old = self.near.drops.iter().position(|d| d["x"] == x.as_str()); let was = old.map_or(String::new(), |i| s(&self.near.drops[i], "go").to_string()); match old { Some(i) => self.near.drops[i] = v.clone(), None => self.near.drops.insert(0, v.clone()) } if self.near.drops.len() > 40 { self.near.drops.truncate(40); } self.news_to("petal"); self.news_to("files");
        let (go, mine, who) = (s(&v, "go").to_string(), v["mine"] == true, s(&v["who"], "name").to_string()); let new = go != was; let front = self.petal.pane.shown; let n = v["files"].as_array().map_or(0, |l| l.len()); let id = num(&x); let b = |t: &str, on: bool, act: u32| Item { title: t.into(), on, act, ..Default::default() };
        let mut note = Note { id, text: what(&v), ..Default::default() }; let count = |n: usize| if n == 1 { t("a file") } else { tf("{} files", &n.to_string()) }; let thing = if n == 0 { t("a text") } else { count(n) };
        match (go.as_str(), mine) {
            ("asked", false) => { note.title = who.clone(); note.text = format!("{}\n{}", if n > 0 { format!("{}: {}, {}", tf("Wants to give you {}", &thing), what(&v), crate::control::size(v["size"].as_f64().unwrap_or(0.0))) } else { tf("Wants to give you {}", &thing) }, tf("Number {}: it is the same over there.", s(&v, "digits"))); note.buttons = vec![b(&t("Decline"), false, 2), b(&t("Accept"), true, 1)]; if new && !front { self.near_note(note, None, 90.0, true); } }
            ("asked", true) => if !front { note.title = tf("{} is being asked", &who); note.text = tf("Number {}: it is the same over there.", s(&v, "digits")); note.buttons = vec![b(&t("Cancel"), false, 3)]; self.near_note(note, None, 90.0, new); }
            ("moving", _) => { let far = v["size"].as_f64().filter(|n| *n > 0.0).map(|n| (v["at"].as_f64().unwrap_or(0.0) / n) as f32); if n == 0 || front { return; } note.title = if mine { tf("To {}", &who) } else { tf("From {}", &who) }; note.text = format!("{} · {}", what(&v), left(&v)); note.buttons = vec![b(&t("Cancel"), false, 3)]; self.near_note(note, far, 8.0, new); }
            ("done", false) => { let one: Vec<&str> = v["got"].as_array().into_iter().flatten().filter_map(|g| g.as_str()).collect(); note.title = tf("From {}", &who); if n == 0 { let u = s(&v, "text").starts_with("http"); note.buttons = if u { vec![b(&t("Copy"), false, 6), b(&t("Open"), true, 4)] } else { vec![b(&t("Copy"), true, 6)] }; note.tap = if u { 4 } else { 6 }; } else { note.buttons = vec![b(&t("Show in Files"), false, 5), b(&t("Open"), true, 4)]; note.tap = if one.len() == 1 { 4 } else { 5 }; if one.len() == 1 { let f = one[0].to_lowercase(); if ["jpg", "jpeg", "png", "webp", "gif"].iter().any(|e| f.ends_with(&format!(".{e}"))) { note.image = one[0].into(); } } } if new { self.near_note(note, None, 8.0, true); crate::sound::play("done"); if ["jpg", "jpeg", "png", "webp"].iter().any(|e| one.iter().any(|f| f.to_lowercase().ends_with(e))) { self.news_to("photos"); } } }
            ("done", true) => { self.drop_note(id); if new { crate::sound::play("done"); if !front { note.title = tf("{} has it", &who); self.near_note(note, None, 5.0, true); } } }
            ("no", true) if new => { self.drop_note(id); if !front { note.title = tf("{} does not want it", &who); self.near_note(note, None, 5.0, true); } }
            ("away" | "bad", _) if new && was != "ring" => { note.title = if mine { tf("Could not be delivered to {}", &who) } else { tf("It did not come from {}", &who) }; note.text = t(if go == "away" { "The other device is no longer available." } else { "Something went wrong. Try again." }); self.near_note(note, None, 6.0, true); }
            ("stop" | "no" | "away" | "bad", _) => self.drop_note(id),
            _ => {}
        }
    }
    /// One notice for a drop, from the question to the end. `back`: it comes into view again.
    fn near_note(&mut self, n: Note, bar: Option<f32>, stay: f32, back: bool) {
        let id = n.id; if let Some(e) = self.notes.list.iter_mut().find(|e| e.app == "petal" && e.n.id == id) { if !back || self.notes.toasts.iter().any(|t| t.id == e.id && t.pane.shown) { e.n = n; e.bar = bar; let i = e.id; if let Some(t) = self.notes.toasts.iter_mut().find(|t| t.id == i && t.pane.shown) { t.left = t.left.max(if back { stay } else { 3.0 }); if back { t.left = stay; } } self.stale = true; return; } }
        self.add_note(None, "petal", n); let i = self.notes.list[0].id; self.notes.list[0].bar = bar; if let Some(t) = self.notes.toasts.iter_mut().find(|t| t.id == i) { t.left = stay; }
    }
    fn drop_note(&mut self, id: u32) { let l: Vec<u64> = self.notes.list.iter().filter(|e| e.app == "petal" && e.n.id == id).map(|e| e.id).collect(); for i in l { self.notes.close(i); } }

    // ---- the phone
    pub fn phone_says(&mut self, v: Value) {
        let from = s(&v, "from").to_string(); let name = |b: &Board| b.near.phones.iter().find(|p| p["id"] == from.as_str()).map_or(t("Phone"), |p| s(p, "name").to_string());
        if matches!(s(&v, "do"), "hi" | "away") { self.near.there.retain(|p| p["id"] != from.as_str()); }
        match s(&v, "do") {
            "there" => if !self.near.phones.iter().chain(&self.near.there).any(|p| p["id"] == from.as_str()) { self.near.there.push(json!({ "id": from, "name": v["name"], "at": now_ms() })); }
            "hi" => { let mut p = v.clone(); p["id"] = json!(from); match self.near.phones.iter().position(|x| x["id"] == from.as_str()) { Some(i) => { let low = |p: &Value| p["battery"].as_f64().unwrap_or(100.0) <= 15.0 && p["charging"] != true; if low(&p) && !low(&self.near.phones[i]) { let a = tf("{} is almost empty", s(&p, "name")); self.notify_own("battery-warning.fill", &a, &tf("{}% left", &format!("{:.0}", p["battery"].as_f64().unwrap_or(0.0)))); } self.near.phones[i] = p } None => self.near.phones.push(p) } }
            "away" => { self.near.phones.retain(|p| p["id"] != from.as_str()); if self.near.call.as_ref().is_some_and(|c| c["from"] == from.as_str()) { self.hang(); } }
            "icon" => { let k = format!("phone:{}", s(&v, "pkg")); let p = format!("{}:{}", if v["full"] == true { "shape" } else { "plate" }, s(&v, "path")); self.near.pics.insert(k.clone(), p.clone()); if let Some(n) = self.near.names.get(&k).cloned() { self.apps.guest(&k, n, p); } }
            "note" => self.phone_note(&from, &v, false),
            // all that are there: what is gone goes, what is new comes in quietly
            "notes" => { let l: Vec<Value> = v["all"].as_array().cloned().unwrap_or_default(); let gone: Vec<u32> = self.near.told.iter().filter(|(_, o)| o.from == from && !l.iter().any(|n| s(n, "key") == o.key)).map(|x| *x.0).collect(); for g in gone { self.un_note(g); } for n in l.iter().rev() { if !self.near.told.contains_key(&num(s(n, "key"))) { self.phone_note(&from, n, true); } } }
            "unnote" => self.un_note(num(s(&v, "key"))),
            "screen" => { self.near.screen = v.clone(); }
            "sound" => self.near.sound = v["on"] == true, "hand" => self.hand_says(&from, &v),
            // (the link has ended: it says anew who is there)
            "none" => { self.near.phones.clear(); self.near.there.clear(); self.near.sound = false; let w = self.hand.who.clone(); self.hand_says(&w, &json!({ "now": false })); if self.near.call.is_some() { self.hang(); } }
            "call" => { let st = s(&v, "state"); if st == "idle" { let c = self.near.call.clone(); if let Some(c) = c.filter(|c| c["from"] == from.as_str()) { if s(&c, "state") == "ring" && c["silent"] != true && self.near.rang > 0.0 && !self.near.mute { let a = if s(&c, "name").is_empty() { s(&c, "number").to_string() } else { s(&c, "name").to_string() }; let n = Note { id: num("missed") ^ num(&a), title: tf("Missed call: {}", &if a.is_empty() { t("Unknown number") } else { a }), text: name(self), symbol: "phone-x.fill".into(), ..Default::default() }; self.add_note(None, "calls", n); } self.hang(); } }
                else { let new = self.near.call.is_none(); if new { self.near.mute = false; self.near.rang = 0.0; } self.near.call = Some(v.clone()); if new && self.setup.is_none() && !(st == "active" && v["out"] == true && !self.conf.told.is_empty() && self.conf.focus) { self.near.card = 1; self.notes.sticky(CALL, self.theme, self.w); } } }
            "taking" => { let was = self.near.taking["on"] == true; self.near.taking = v.clone(); let n = v["n"].as_u64().unwrap_or(0); if v["on"] != true && was && n > 0 { let a = if n == 1 { t("A new photo from the phone") } else { tf("{} new photos from the phone", &n.to_string()) }; let q = Note { id: num("photos"), title: a, text: t("They are in Pictures."), tap: 0, quiet: n < 3, ..Default::default() }; self.add_note(None, "photos", q); self.news_to("photos"); } }
            _ => {}
        } self.news_to("phone"); self.news_to("calls"); self.stale = true;
    }
    fn hang(&mut self) { self.near.call = None; self.near.mute = false; self.near.card = 0; for t in &mut self.notes.toasts { if t.id == CALL { t.left = 0.0; } } }
    fn phone_note(&mut self, from: &str, v: &Value, quiet: bool) {
        // (a call has a card of its own)
        // (and MeChat is on this computer, too: it says itself what came, the messages of the phone's number as well)
        if s(v, "pkg") == "it.astraos.mechat" { return; }
        if v["call"] == true && self.near.call.is_some() { return; } let key = s(v, "key"); let k = format!("phone:{}", s(v, "pkg")); let app = s(v, "app").to_string(); let id = num(key); if key.is_empty() { return; }
        self.near.names.insert(k.clone(), app.clone()); let pic = self.near.pics.get(&k).cloned().unwrap_or_else(|| "myastra".into()); self.apps.guest(&k, app, pic); let acts: Vec<(String, bool)> = v["acts"].as_array().into_iter().flatten().take(3).map(|a| (s(a, "title").to_string(), a["reply"] == true)).collect();
        let (title, sub, text) = (s(v, "title"), s(v, "sub"), s(v, "text")); let title = if !sub.is_empty() && sub != title { format!("{title} · {sub}") } else { title.to_string() }; let same = self.notes.list.iter().any(|e| e.app == k && e.n.id == id && e.n.title == title && e.n.text == text);
        let buttons = acts.iter().enumerate().map(|(i, a)| Item { title: a.0.clone(), on: a.1, act: 100 + i as u32, ..Default::default() }).collect(); let n = Note { id, title, text: text.into(), image: s(v, "pic").into(), buttons, tap: 9, quiet: quiet || same || v["silent"] == true, ..Default::default() };
        self.near.told.insert(id, Told { from: from.into(), key: key.into(), acts, clear: v["clear"] != false }); self.add_note(None, &k, n);
    }
    fn un_note(&mut self, id: u32) { self.near.told.remove(&id); let l: Vec<u64> = self.notes.list.iter().filter(|e| e.app.starts_with("phone:") && e.n.id == id).map(|e| e.id).collect(); for i in l { if self.near.reply.as_ref().is_some_and(|r| r.0 == i) { self.near.reply = None; } self.notes.close(i); } }
    /// A notice was put away here: so it is on the phone.
    pub fn near_closed(&mut self, id: u64) { let Some(e) = self.notes.list.iter().find(|e| e.id == id) else { return }; if e.app.starts_with("phone:") { let n = e.n.id; if let Some(o) = self.near.told.remove(&n) { if o.clear { self.phone_do(&o.from, "dismiss", json!({ "key": o.key })); } } } else if e.app == "phone" && e.n.id == num("hand") { if self.hand.asking() { self.hand_tap(2); } } else if e.app == "petal" { let n = e.n.id; if let Some(x) = self.near.drops.iter().find(|d| num(s(d, "x")) == n && s(d, "go") == "asked" && d["mine"] != true).map(|d| s(d, "x").to_string()) { self.link_do("petal.no", json!({ "x": x })); } } }
    /// A button of a notice of ours. True: it was one.
    pub fn near_tap(&mut self, id: u64, act: u32) -> bool {
        let Some(e) = self.notes.list.iter().find(|e| e.id == id) else { return false }; let (app, n, tap) = (e.app.clone(), e.n.id, e.n.tap); let a = if act == 0 { tap } else { act };
        if app == "petal" { let Some(d) = self.near.drops.iter().find(|d| num(s(d, "x")) == n) else { self.notes.close(id); return true }; let x = s(d, "x").to_string(); match a { 1 => self.near_do(N::Yes(x)), 2 => self.near_do(N::No(x)), 3 => self.near_do(N::Stop(x)), 4 => self.near_do(N::Open(x)), 5 => self.near_do(N::Show(x)), 6 => self.near_do(N::Copy(x)), _ => { if act == 0 { self.close_panels(); self.open_app("petal"); } return true; } } return true; }
        if app == "phone" && n == num("hand") { if a == 0 { self.close_panels(); self.open_app("phone"); } else { self.hand_tap(a); } return true; }
        if app == crate::chat::APP { self.chat_tap(id, n, a); return true; } if app == "calls" { self.notes.close(id); self.open_app("calls"); return true; } if !app.starts_with("phone:") { return false; } if a >= 100 { self.near_do(N::Act(id, a as usize - 100)); return true; } self.start_with("phone", &format!("app:{}", &app[6..])); self.notes.hush(); true
    }
    pub fn near_do(&mut self, n: N) {
        self.stale = true; let drop = |b: &Board, x: &str| b.near.drops.iter().find(|d| d["x"] == x).cloned().unwrap_or_default(); let shut = |b: &mut Board, x: &str| b.drop_note(num(x));
        match n {
            N::Yes(x) => { shut(self, &x); self.link_do("petal.yes", json!({ "x": x })); } N::No(x) => { shut(self, &x); self.link_do("petal.no", json!({ "x": x })); } N::Stop(x) => { shut(self, &x); self.link_do("petal.stop", json!({ "x": x })); }
            N::Copy(x) => { let d = drop(self, &x); shut(self, &x); self.copy(s(&d, "text").into()); }
            N::Open(x) => { let d = drop(self, &x); shut(self, &x); self.close_panels(); let l: Vec<String> = d["got"].as_array().into_iter().flatten().filter_map(|g| g.as_str().map(Into::into)).collect(); if l.is_empty() { let u = s(&d, "text").trim().to_string(); if u.starts_with("https://") || u.starts_with("http://") { self.open_file(&u); } } else { for f in l.iter().take(8) { self.open_file(f); } } }
            N::Show(x) => { let d = drop(self, &x); shut(self, &x); let f = d["got"][0].as_str().unwrap_or("").to_string(); if !f.is_empty() { self.start_with("files", &f); } }
            N::Act(id, i) => { let Some(o) = self.notes.list.iter().find(|e| e.id == id).and_then(|e| self.near.told.get(&e.n.id)) else { return }; let Some(a) = o.acts.get(i) else { return }; if a.1 { self.near.reply = Some((id, String::new())); if let Some(t) = self.notes.toasts.iter_mut().find(|t| t.id == id) { t.left = 3600.0; } } else { let (f, k) = (o.from.clone(), o.key.clone()); self.phone_do(&f, "act", json!({ "key": k, "i": i })); self.notes.close(id); } }
            N::Write(id, t) => if let Some(r) = &mut self.near.reply { if r.0.to_string() == id { r.1 = t; } }
            N::Send(id) => { let Some((_, text)) = self.near.reply.take().filter(|r| r.0 == id && !r.1.trim().is_empty()) else { return }; if let Some(n) = self.notes.list.iter().find(|e| e.id == id && e.app == crate::chat::APP).map(|e| e.n.id) { self.chat_send(id, n, &text); return; } let Some(o) = self.notes.list.iter().find(|e| e.id == id).and_then(|e| self.near.told.get(&e.n.id)) else { return }; let i = o.acts.iter().position(|a| a.1).unwrap_or(0); let (f, k) = (o.from.clone(), o.key.clone()); self.phone_do(&f, "act", json!({ "key": k, "i": i, "text": text })); self.notes.close(id); }
            N::Call(w) => { let to = self.near.call.as_ref().map_or(String::new(), |c| s(c, "from").into()); if w == "mute" { self.near.mute = !self.near.mute; let on = self.near.mute; self.phone_do(&to, "mute", json!({ "on": on })); } else { if w == "decline" { self.near.mute = true; } self.phone_do(&to, w, json!({})); } }
            N::Seen => { let on = self.conf.petal == "never"; self.petal_do(crate::petal::D::On(on)); }
            N::Ring => { self.phone_do("", "ring", json!({})); }
        }
    }
    /// The bell of a call that comes in, and whether others see us.
    pub fn near_tick(&mut self) { self.clip_tick(); self.near_open(false); if self.near.call.is_some() && self.setup.is_none() {
        // (the app shows the call itself while it is in front)
        let front = !self.lock.on && self.top().is_some_and(|i| self.wins[i].app == "calls"); if front && self.near.card == 1 { self.near.card = 2; for t in &mut self.notes.toasts { if t.id == CALL { t.left = 0.0; } } } else if !front && self.near.card == 2 { self.near.card = 1; self.notes.sticky(CALL, self.theme, self.w); } }
        if let Some(c) = &self.near.call { if s(c, "state") == "ring" && c["out"] != true && self.now - self.near.rang > 3.0 { self.near.rang = self.now; if !self.near.mute && !self.conf.focus { crate::sound::play("ring"); } } self.stale = true; } }
    pub fn call_view(&self, a: &mut Acts) -> Option<View> {
        let c = self.near.call.as_ref()?; let ring = s(c, "state") == "ring" && c["out"] != true; let (n, k) = (s(c, "name"), s(c, "number")); let name = if !n.is_empty() { n.to_string() } else if !k.is_empty() { k.into() } else { t("Unknown number") }; let phone = self.near.phones.iter().find(|p| p["id"] == c["from"]).map_or(String::new(), |p| s(p, "name").into());
        let sub = if ring { if phone.is_empty() { t("Incoming call") } else { tf("Call on {}", &phone) } } else { let g = (now_ms() - c["since"].as_f64().unwrap_or(0.0)).max(0.0) as u64 / 1000; if c["since"].as_f64().unwrap_or(0.0) == 0.0 { tf("Call on {}", &phone) } else { format!("{}:{:02} · {phone}", g / 60, g % 60) } };
        let face = if s(c, "face").is_empty() { pile().size(46.0, 46.0).round(23.0).bg(Fill::Down(hex(0xa7a9b4).into(), hex(0x7b7d8a).into())).add(symbol("user.fill", 25.0).col(white(1.0))) } else { round_icon(&Note { image: s(c, "face").into(), ..Default::default() }, "contacts", 46.0) };
        let b = |a: &mut Acts, sym: &str, tip: &str, c: gfx::Color, w: &'static str| pile().size(42.0, 42.0).round(21.0).bg(Fill::Down(c.lighter(0.08).into(), c.into())).press(0.86).light().tip(tip).tap(a.on(Msg::Near(N::Call(w)))).add(symbol(sym, 21.0).col(white(1.0))); let (red, green) = (hex(0xff3b30), hex(0x30c85a));
        let mut r = row().gap(12.0).fill_w().add(face).add(column().gap(1.0).fill_w().add(text(name, 14.5).weight(600).lines(1)).add(text(sub, 12.5).col(Tone::Text2).lines(1)));
        if ring { r = r.add(b(a, "phone-x.fill", &t("Decline"), red, "decline")).add(b(a, "phone.fill", &t("Answer"), green, "answer")); } else { r = r.add(if self.near.mute { b(a, "microphone-slash.fill", &t("Unmute"), hex(0xff9f0a), "mute") } else { b(a, "microphone.fill", &t("Mute"), hex(0x7b7d8a), "mute") }).add(b(a, "phone-x.fill", &t("Hang Up"), red, "hangup")); } Some(r)
    }
}
