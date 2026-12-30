//! The messages of the phone's own number (SMS and MMS), in MeChat on this
//! computer. They stay on the phone: here is what is being looked at, in
//! memory, and the pictures of it in the cache. The phone is asked on the line
//! that MyAstra has with it (docs/phone.md), and MeChat there answers.
use crate::phone::Phones;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A conversation by number, and somebody of whom only the number is known.
const HEAD: &str = "sms:"; const TEL: &str = "tel:";
type Say = Arc<dyn Fn(Value) + Send + Sync>;
fn s<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs()) }
/// A phone that has such messages.
pub trait Line: Send + Sync {
    fn there(&self) -> bool;
    fn ask(&self, what: &str, with: &Value, wait: Duration) -> Result<Value, String>;
    fn file(&self, id: &str, i: u64, to: &Path) -> Result<(), String>;
}
fn able(f: &Phones) -> Option<String> { f.list().as_array()?.iter().find(|p| p["can"].as_array().is_some_and(|c| c.iter().any(|x| x == "sms"))).and_then(|p| Some(p["id"].as_str()?.to_string())) }
impl Line for Arc<Phones> {
    fn there(&self) -> bool { able(self).is_some() }
    fn ask(&self, what: &str, with: &Value, wait: Duration) -> Result<Value, String> { let to = able(self).ok_or("The phone is not available")?; let mut v = Phones::ask(self, &to, "sms", json!({ "what": what, "with": with }), wait)?; if v["ok"] == true { Ok(v["with"].take()) } else { Err(s(&v, "with").into()) } }
    fn file(&self, id: &str, i: u64, to: &Path) -> Result<(), String> { let me = able(self).ok_or("The phone is not available")?; let mut f = self.stream(&me, "smsfile", json!({ "id": id, "i": i }), Duration::from_secs(20))?; let t = to.with_extension("part"); let r = f.save(&t); if r.is_ok() && f.whole() { std::fs::rename(&t, to).map_err(|e| e.to_string()) } else { let _ = std::fs::remove_file(&t); Err(r.err().unwrap_or("The connection was lost".into())) } }
}
pub struct Texts { say: Say, dir: PathBuf, me: Mutex<String>, line: Mutex<Option<Arc<dyn Line>>>, /// {chats, people}, as the phone has said last
    list: Mutex<Value>, /// what is before the eyes, and which messages were told already
    seen: Mutex<String>, told: Mutex<HashSet<String>>, /// how many unread ones MeChat itself has
    other: AtomicU64, busy: AtomicBool, again: AtomicBool }
impl Texts {
    pub fn new(dir: PathBuf, say: Say) -> Arc<Texts> { Arc::new(Texts { say, dir, me: Default::default(), line: Default::default(), list: Mutex::new(json!({ "chats": [], "people": {} })), seen: Default::default(), told: Default::default(), other: Default::default(), busy: Default::default(), again: Default::default() }) }
    /// For whom, and on which line. Another account, or none: nothing is left of the one before.
    pub fn mine(&self, me: &str, line: Option<Arc<dyn Line>>) { let was = std::mem::replace(&mut *self.me.lock().unwrap(), me.to_string()); *self.line.lock().unwrap() = line; if was != me { self.none(); } }
    fn none(&self) { *self.list.lock().unwrap() = json!({ "chats": [], "people": {} }); self.told.lock().unwrap().clear(); let _ = std::fs::remove_dir_all(&self.dir); }
    fn tell(&self, what: &str, mut v: Value) { v["ev"] = json!("chat"); v["do"] = json!(what); (self.say)(v); }
    fn ask(&self, what: &str, with: &Value, secs: u64) -> Result<Value, String> { self.phone()?.ask(what, with, Duration::from_secs(secs)) }
    /// (let go of the lock at once: an answer may take long)
    fn phone(&self) -> Result<Arc<dyn Line>, String> { self.line.lock().unwrap().clone().ok_or("The phone is not available".into()) }
    fn there(&self) -> bool { self.phone().is_ok_and(|l| l.there()) }

    // ---- what the phone says
    /// Something of a phone, before the others hear it. True: it was only for us.
    pub fn hear(self: &Arc<Self>, v: &Value) -> bool { match s(v, "do") {
        "hi" => { if !v["can"].as_array().is_some_and(|c| c.iter().any(|x| x == "sms")) { if !self.there() && !self.list.lock().unwrap()["chats"].as_array().is_none_or(|l| l.is_empty()) { self.none(); self.tell("list", json!({})); self.count(); } } else { self.look(); } false }
        "sms" => { if v["msg"].is_object() { self.came(v["msg"].clone()); } self.look(); true } _ => false } }
    /// Who has written, asked once more. Several wishes at the same time are one.
    pub fn look(self: &Arc<Self>) { if self.busy.swap(true, SeqCst) { self.again.store(true, SeqCst); return; } let me = self.clone(); std::thread::spawn(move || loop {
        let r = me.fresh(); if let Err(e) = r { eprintln!("astra-link: sms: {e}"); } me.busy.store(false, SeqCst); if !me.again.swap(false, SeqCst) || me.busy.swap(true, SeqCst) { return; } std::thread::sleep(Duration::from_millis(300)); }); }
    fn fresh(&self) -> Result<(), String> { let v = self.ask("chat.list", &json!({}), 15)?; if !v["chats"].is_array() { return Err("no list".into()); } let same = { let mut l = self.list.lock().unwrap(); let same = *l == v; *l = v; same }; if !same { self.tell("list", json!({})); self.count(); } Ok(()) }
    fn came(&self, m: Value) { let m = self.show(m); let chat = s(&m, "chat").to_string(); if !chat.starts_with(HEAD) { return; } self.tell("word", json!({ "chat": chat, "msg": m }));
        if m["mine"] == true || s(&m, "state") == "waits" || now().abs_diff(m["time"].as_u64().unwrap_or(0)) > 300 || *self.seen.lock().unwrap() == chat || !self.told.lock().unwrap().insert(s(&m, "id").into()) { return; }
        let (mute, group, name, title) = { let l = self.list.lock().unwrap(); let c = l["chats"].as_array().and_then(|l| l.iter().find(|c| c["id"] == chat.as_str())).cloned().unwrap_or(Value::Null); let name = |i: &str| { let n = s(&l["people"][i], "name"); if n.is_empty() { i.trim_start_matches(TEL).to_string() } else { n.into() } }; (c["own"]["mute"] == true, c["group"] == true, name(s(&m, "who")), c["people"].as_array().into_iter().flatten().map(|p| name(s(p, "id"))).collect::<Vec<_>>().join(", ")) };
        if !mute { self.tell("note", json!({ "chat": chat, "group": group, "title": title, "name": name, "msg": { "t": m["t"], "text": m["text"], "files": m["files"].as_array().map_or(0, |f| f.len()), "video": m["files"][0]["kind"].as_str().is_some_and(|k| k.starts_with("video")) }, "more": 0, "asked": false })); } }
    /// Ours are from us, and the small pictures get a place.
    fn show(&self, mut m: Value) -> Value {
        if m["mine"] == true { m["who"] = json!(*self.me.lock().unwrap()); } let id = s(&m, "id").to_string(); if !good(&id) { return m; }
        for (i, f) in m["files"].as_array_mut().into_iter().flatten().enumerate() { f.as_object_mut().map(|o| o.remove("path")); let whole = self.place(&id, i as u64, s(f, "name")); if whole.exists() { f["path"] = json!(whole); }
            let b = f.as_object_mut().and_then(|o| o.remove("thumb")).and_then(|t| { use base64::Engine; base64::engine::general_purpose::STANDARD.decode(t.as_str()?).ok() }).filter(|b| b.starts_with(&[0xff, 0xd8]) && b.len() < 1 << 20); let p = self.dir.join(format!("{id}-{i}.jpg")); if let Some(b) = b { let _ = std::fs::create_dir_all(&self.dir); let _ = std::fs::write(&p, b); } if p.exists() { f["thumb"] = json!(p); } } m
    }
    fn place(&self, id: &str, i: u64, name: &str) -> PathBuf { let n: String = name.chars().filter(|c| !c.is_control() && !"/\\:".contains(*c)).take(80).collect(); let n = n.trim_start_matches('.'); self.dir.join(format!("{id}-{i}")).join(if n.is_empty() { "file" } else { n }) }

    // ---- the number on the icon: theirs and ours
    fn unread(&self) -> u64 { self.list.lock().unwrap()["chats"].as_array().into_iter().flatten().filter(|c| c["own"]["mute"] != true).filter_map(|c| c["unread"].as_u64()).sum() }
    fn count(&self) { self.tell("count", json!({ "n": self.other.load(SeqCst) + self.unread() })); }
    /// What MeChat says goes through here, for its number.
    pub fn with(&self, mut v: Value) -> Value { if v["do"] == "count" { let n = v["n"].as_u64().unwrap_or(0); self.other.store(n, SeqCst); v["n"] = json!(n + self.unread()); } v }

    // ---- what is asked here
    /// A question to MeChat. `chat` answers for people with an astraID; the phone for numbers; both for what is of both.
    pub fn act(self: &Arc<Self>, what: &str, w: &Value, chat: impl Fn(&str, &Value) -> Result<Value, String>) -> Result<Value, String> {
        let c = s(w, "chat"); let tel = w["with"].as_array().is_some_and(|l| l.iter().any(|x| x.as_str().is_some_and(|x| x.starts_with(TEL))));
        if what == "chat.seen" && w["only"] != true { *self.seen.lock().unwrap() = c.into(); }
        if c.starts_with(HEAD) || what == "chat.new" && tel { return self.ours(what, c, w, &chat); }
        let mut r = chat(what, w)?; match what {
            "chat.list" => { let l = self.list.lock().unwrap(); if let Some(o) = r["chats"].as_array_mut() { o.extend(l["chats"].as_array().into_iter().flatten().map(|c| { let mut c = c.clone(); c["last"] = if c["last"].is_object() { c["last"].take() } else { Value::Null }; c["sms"] = json!(true); c })); o.sort_by_key(|c| std::cmp::Reverse(c["last"]["time"].as_u64().max(c["made"].as_u64()))); } if let Some(o) = r["people"].as_object_mut() { o.extend(l["people"].as_object().into_iter().flatten().map(|(k, v)| (k.clone(), v.clone()))); } drop(l); r["sms"] = json!(self.there()); }
            "chat.search" if c.is_empty() && self.there() => if let (Ok(Value::Array(l)), Some(o)) = (self.ask(what, &json!({ "q": w["q"] }), 4), r.as_array_mut()) { o.extend(l.into_iter().map(|m| self.show(m))); },
            _ => {} } Ok(r)
    }
    fn ours(self: &Arc<Self>, what: &str, c: &str, w: &Value, chat: &dyn Fn(&str, &Value) -> Result<Value, String>) -> Result<Value, String> { let yes = Ok(json!(true)); match what {
        "chat.open" => { let mut r = self.ask(what, w, 15)?; for m in r["list"].as_array_mut().into_iter().flatten() { *m = self.show(m.take()); } r["room"]["sms"] = json!(true); Ok(r) }
        "chat.send" => { if w["files"].as_array().is_some_and(|l| !l.is_empty()) { return Err("Send pictures to a phone number from the phone itself.".into()); } if w["at"].as_u64().unwrap_or(0) > 0 { return Err("A text message cannot be sent later.".into()); } self.ask(what, &json!({ "chat": c, "body": { "t": "text", "text": s(&w["body"], "text") } }), 25) }
        "chat.search" | "chat.things" => { let r = self.ask(what, w, 15)?; Ok(r.as_array().into_iter().flatten().map(|m| self.show(m.clone())).collect::<Vec<_>>().into()) }
        // (it is asked for at every turn: only what is new goes to the phone)
        "chat.seen" => { if w["only"] != true { let _ = chat("chat.seen", &json!({ "chat": "" })); } let new = { let mut l = self.list.lock().unwrap(); l["chats"].as_array_mut().and_then(|l| l.iter_mut().find(|x| x["id"] == c)).is_some_and(|x| { let n = x["unread"].as_u64().unwrap_or(0) > 0; x["unread"] = json!(0); n }) }; if new { self.tell("read", json!({ "chat": c })); self.count(); return self.ask(what, &json!({ "chat": c }), 15); } yes }
        "chat.new" => { let r = self.ask(what, &json!({ "with": w["with"] }), 15)?; self.fresh()?; Ok(r) }
        "chat.own" | "chat.turn" | "chat.retry" | "chat.drop" => { let r = self.ask(what, w, 20)?; self.look(); Ok(r) }
        "chat.fetch" => { let id = s(w, "id"); if !good(id) { return Err("It is not here".into()); } let i = w["n"].as_u64().unwrap_or(0); let m = self.ask("one", &json!({ "id": id }), 15)?; let p = self.place(id, i, s(&m["files"][i as usize], "name")); if !p.exists() { std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?; self.phone()?.file(id, i, &p)?; } Ok(json!(p)) }
        _ => yes } }
}
/// The names of messages are of the phone's making: a letter and a number, nothing that leads elsewhere.
fn good(id: &str) -> bool { id.len() < 16 && id.starts_with(['s', 'm']) && id[1..].bytes().all(|b| b.is_ascii_digit()) && id.len() > 1 }

#[cfg(test)]
mod tests { use super::*;
    struct Fake(Arc<Mutex<Vec<(String, Value)>>>, Arc<Mutex<Value>>);
    impl Line for Fake { fn there(&self) -> bool { true }
        fn ask(&self, what: &str, w: &Value, _: Duration) -> Result<Value, String> { self.0.lock().unwrap().push((what.into(), w.clone())); Ok(match what { "chat.list" => self.1.lock().unwrap().clone(), "chat.open" => json!({ "list": [{ "id": "s1", "chat": "sms:4", "t": "text", "mine": true, "who": "", "text": "Ciao" }, { "id": "m2", "chat": "sms:4", "t": "pic", "mine": false, "who": "tel:+39333", "files": [{ "name": "../../x.jpg", "path": "/data/x", "thumb": "/9j/4AAQ" }] }], "more": false, "room": { "id": "sms:4", "state": "in", "people": [{ "id": "tel:+39333" }] } }), "chat.search" => json!([{ "id": "s1", "chat": "sms:4", "text": "Ciao" }]), "chat.new" => json!("sms:9"), "one" => json!({ "id": "m2", "files": [{ "name": "../../x.jpg" }] }), _ => json!(true) }) }
        fn file(&self, _: &str, _: u64, to: &Path) -> Result<(), String> { std::fs::write(to, b"whole").map_err(|e| e.to_string()) } }
    fn list(n: u64) -> Value { json!({ "chats": [{ "id": "sms:4", "group": false, "state": "in", "made": 5, "own": {}, "unread": n, "people": [{ "id": "tel:+39333" }], "last": { "id": "last", "t": "text", "text": "Ciao", "time": 50 } }], "people": { "tel:+39333": { "id": "tel:+39333", "name": "Ada", "tel": "+39333", "known": true } } }) }
    type Heard = Arc<Mutex<Vec<Value>>>; type Asked = Arc<Mutex<Vec<(String, Value)>>>;
    fn made(name: &str) -> (Arc<Texts>, Heard, Asked, Arc<Mutex<Value>>) { let d = std::env::temp_dir().join(format!("astra-texts-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); let h: Heard = Default::default(); let a: Asked = Default::default(); let l = Arc::new(Mutex::new(list(2))); let h2 = h.clone(); let t = Texts::new(d, Arc::new(move |v| h2.lock().unwrap().push(v))); t.mine("me1", Some(Arc::new(Fake(a.clone(), l.clone())))); (t, h, a, l) }
    fn none(what: &str, _: &Value) -> Result<Value, String> { Ok(match what { "chat.list" => json!({ "chats": [{ "id": "p1", "last": { "time": 60 } }, { "id": "p2", "last": { "time": 40 } }], "people": { "x": {} } }), "chat.search" => json!([{ "id": "q" }]), _ => json!("theirs") }) }

    #[test] fn both_in_one_list() { let (t, h, _, _) = made("list"); t.fresh().unwrap(); let r = t.act("chat.list", &json!({}), none).unwrap(); let ids: Vec<&str> = r["chats"].as_array().unwrap().iter().map(|c| s(c, "id")).collect(); assert_eq!(ids, ["p1", "sms:4", "p2"]); assert!(r["chats"][1]["sms"] == true && r["people"]["tel:+39333"]["name"] == "Ada" && r["sms"] == true); assert_eq!(h.lock().unwrap().last().unwrap()["n"], 2); assert_eq!(t.with(json!({ "do": "count", "n": 3 }))["n"], 5); assert_eq!(t.act("chat.search", &json!({ "q": "ciao" }), none).unwrap().as_array().unwrap().len(), 2);
        // nothing new: nobody is told
        let n = h.lock().unwrap().len(); t.fresh().unwrap(); assert_eq!(h.lock().unwrap().len(), n); t.mine("me2", None); assert_eq!(t.act("chat.list", &json!({}), none).unwrap()["chats"].as_array().unwrap().len(), 2); }
    #[test] fn a_conversation_and_its_pictures() { let (t, _, _, _) = made("open"); let r = t.act("chat.open", &json!({ "chat": "sms:4" }), none).unwrap(); assert_eq!(r["list"][0]["who"], "me1"); assert!(r["room"]["sms"] == true); let f = &r["list"][1]["files"][0]; assert!(f["path"].is_null() && Path::new(s(f, "thumb")).starts_with(&t.dir)); let p = t.act("chat.fetch", &json!({ "chat": "sms:4", "id": "m2", "n": 0 }), none).unwrap(); let p = Path::new(p.as_str().unwrap()); assert!(p.starts_with(&t.dir) && !p.to_str().unwrap().contains("..") || p.file_name().unwrap() == "_.._x.jpg", "{p:?}"); assert_eq!(std::fs::read(p).unwrap(), b"whole"); assert!(t.act("chat.fetch", &json!({ "chat": "sms:4", "id": "../m2" }), none).is_err()); t.none(); }
    #[test] fn what_comes_is_told_once() { let (t, h, a, _) = made("came"); t.fresh().unwrap(); h.lock().unwrap().clear(); let m = json!({ "do": "sms", "msg": { "id": "s7", "chat": "sms:4", "t": "text", "mine": false, "who": "tel:+39333", "text": "Ci sei?", "time": now() } }); let notes = |h: &Heard| h.lock().unwrap().iter().filter(|v| v["do"] == "note").count();
        assert!(t.hear(&m)); t.hear(&m); assert_eq!(notes(&h), 1); assert_eq!(h.lock().unwrap().iter().find(|v| v["do"] == "note").unwrap()["name"], "Ada");
        // before the eyes: no notice; and the phone hears once that it was read
        t.act("chat.seen", &json!({ "chat": "sms:4" }), none).unwrap(); t.act("chat.seen", &json!({ "chat": "sms:4" }), none).unwrap(); assert_eq!(a.lock().unwrap().iter().filter(|x| x.0 == "chat.seen").count(), 1); let mut m = m; m["msg"]["id"] = json!("s8"); t.hear(&m); assert_eq!(notes(&h), 1); t.act("chat.seen", &json!({ "chat": "p1" }), none).unwrap(); m["msg"]["id"] = json!("s9"); t.hear(&m); assert_eq!(notes(&h), 2); }
    #[test] fn who_gets_what() { let (t, _, a, _) = made("who"); assert_eq!(t.act("chat.send", &json!({ "chat": "p1", "body": {} }), none).unwrap(), "theirs"); assert!(a.lock().unwrap().is_empty()); assert_eq!(t.act("chat.new", &json!({ "with": ["tel:+39333"] }), none).unwrap(), "sms:9"); t.act("chat.send", &json!({ "chat": "sms:4", "body": { "t": "text", "text": "Ciao", "effect": "ink" } }), none).unwrap(); assert_eq!(a.lock().unwrap().last().unwrap().1["body"], json!({ "t": "text", "text": "Ciao" })); assert!(t.act("chat.send", &json!({ "chat": "sms:4", "body": {}, "files": ["/x"] }), none).is_err()); }
}
