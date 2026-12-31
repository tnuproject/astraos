//! A real phone: what the services of the system say comes in as JSON (`tell`), what is to be done goes out (`out`).
//! Nothing here waits for an answer.
use crate::host::{App, Host, Note, Sys};
use serde_json::Value;

pub struct Real { sys: Sys, apps: Vec<App>, notes: Vec<Note>, found: (String, Vec<[String; 4]>), asked: std::cell::RefCell<String>, pub out: std::cell::RefCell<Vec<[String; 2]>>, news: bool, drawn: Vec<String>, keeps: bool }
fn kind(s: &str) -> &'static str { crate::apps::KINDS.iter().find(|k| k.0 == s).map_or("android", |k| k.0) }
impl Real {
    pub fn new() -> Real { let sys = Sys { sos: vec![], phone_there: false, cam: false, mic: false, tunnel: false, cast: String::new(), deep: Default::default(), offer: Default::default(), other: String::new(), net: String::new(), dev: String::new(), carrier: String::new(), music: None, wifi: false, bt: false, cell_there: false, nfc_there: false, torch_there: false, petal: false, code: false, finger: false, face: false, computer: String::new(), who: String::new(), mail: String::new(), active: false, beside: Default::default(), finger_there: false, rom: Default::default(), pack: Default::default(), parts: vec![], nets: vec![], online: false, sim: String::new(), sky: Default::default(), left: 0, title: String::new(), ..crate::host::Demo::new().sys().clone() }; Real { sys, apps: vec![], notes: vec![], found: Default::default(), asked: Default::default(), out: Default::default(), news: true, drawn: vec![], keeps: true } }
    /// News from the system. "sys": the fields that are different now, the others stay as they are.
    pub fn tell(&mut self, what: &str, v: Value) -> Option<()> {
        match what {
            "sys" => { let mut m = serde_json::to_value(&self.sys).ok()?; for (k, x) in v.as_object()? { if m.get(k).is_some() { m[k] = x.clone(); } } self.sys = serde_json::from_value(m).ok()?; }
            "apps" => { let s = |a: &Value, k: &str| a[k].as_str().unwrap_or("").to_string(); self.apps = v.as_array()?.iter().map(|a| App { id: s(a, "id"), name: if a["ours"] == true { tongue::t(&s(a, "name")) } else { s(a, "name") }, icon: s(a, "icon"), kind: kind(a["kind"].as_str().unwrap_or("android")), android: a["android"] == true, system: a["system"] == true }).filter(|a| !a.id.is_empty()).collect(); }
            "notes" => self.notes = serde_json::from_value(v).ok()?, "found" => { self.found = (v["words"].as_str()?.into(), serde_json::from_value(v["files"].clone()).ok()?); }
            "drawn" => { let id = v.as_str()?.to_string(); self.drawn.retain(|d| *d != id); self.drawn.push(id); } "closed" => { let id = v.as_str()?; self.drawn.retain(|d| d != id); } "keeps" => self.keeps = v == true, "loud" => self.sys.mind.loud = v.as_f64()? as f32, _ => return None
        } self.news = true; Some(())
    }
    fn say(&self, a: &str, b: &str) { self.out.borrow_mut().push([a.into(), b.into()]); }
}
impl Default for Real { fn default() -> Self { Real::new() } }
impl Host for Real {
    fn sys(&self) -> &Sys { &self.sys } fn sys_mut(&mut self) -> &mut Sys { &mut self.sys }
    fn apps(&self) -> Vec<App> { self.apps.clone() } fn notes(&self) -> Vec<Note> { self.notes.clone() }
    fn set(&mut self, what: &str, v: f64) { self.say(&format!("set {what}"), &v.to_string()); }
    fn go(&mut self, what: &str, with: &str) { if matches!(what, "drop" | "note") { self.notes.retain(|n| n.id.to_string() != with); } if what == "clear" { self.notes.clear(); } if what == "close" { self.drawn.retain(|d| d != with); } self.say(what, with); }
    fn code(&mut self, c: &str) -> Option<bool> { self.say("code", c); None }
    fn ready(&self, id: &str) -> bool { self.drawn.iter().any(|d| d == id) }
    fn find(&self, words: &str) -> Vec<[String; 4]> { if *self.asked.borrow() != words { *self.asked.borrow_mut() = words.into(); self.say("find", words); } if self.found.0 == words { self.found.1.clone() } else { vec![] } }
    fn keeps(&self) -> bool { self.keeps } fn poll(&mut self) -> bool { std::mem::take(&mut self.news) }
}
/// The one that `Phone` holds is also told things from outside.
#[derive(Clone)] pub struct Shared(pub std::rc::Rc<std::cell::UnsafeCell<Real>>);
impl Shared {
    pub fn new() -> Shared { Shared(std::rc::Rc::new(std::cell::UnsafeCell::new(Real::new()))) }
    /// All of it runs on the thread that draws, and no reference is kept beyond a call.
    #[allow(clippy::mut_from_ref)] pub fn real(&self) -> &mut Real { unsafe { &mut *self.0.get() } }
}
impl Default for Shared { fn default() -> Self { Shared::new() } }
impl Host for Shared {
    fn sys(&self) -> &Sys { self.real().sys() } fn sys_mut(&mut self) -> &mut Sys { self.real().sys_mut() } fn apps(&self) -> Vec<App> { self.real().apps() } fn notes(&self) -> Vec<Note> { self.real().notes() }
    fn set(&mut self, w: &str, v: f64) { self.real().set(w, v) } fn go(&mut self, a: &str, b: &str) { self.real().go(a, b) } fn code(&mut self, c: &str) -> Option<bool> { self.real().code(c) } fn ready(&self, id: &str) -> bool { self.real().ready(id) } fn find(&self, w: &str) -> Vec<[String; 4]> { self.real().find(w) } fn keeps(&self) -> bool { self.real().keeps() } fn poll(&mut self) -> bool { self.real().poll() }
}
#[cfg(test)]
mod tests {
    use super::*; use serde_json::json;
    #[test] fn only_what_is_new_changes() { let mut r = Real::new(); r.tell("sys", json!({ "wifi": true, "net": "Casa", "nonsense": 3 })).unwrap(); assert!(r.sys.wifi && r.sys.net == "Casa"); r.tell("sys", json!({ "battery": 0.5 })).unwrap(); assert!(r.sys.wifi && r.sys.battery == 0.5); assert!(r.tell("sys", json!({ "wifi": "yes" })).is_none()); assert!(r.sys.wifi); }
    #[test] fn a_notice_that_is_thrown_away_is_gone_at_once() { let mut r = Real::new(); r.tell("notes", json!([{ "id": 4, "app": "a", "title": "t", "text": "x", "when": "" }])).unwrap(); r.go("drop", "4"); assert!(r.notes().is_empty()); assert_eq!(r.out.borrow()[0], ["drop".to_string(), "4".to_string()]); }
    #[test] fn the_search_asks_once() { let r = Real::new(); r.find("a"); r.find("a"); r.find("ab"); assert_eq!(r.out.borrow().len(), 2); }
}
