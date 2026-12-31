//! On a phone there is somebody else's system below us: films, sounds, the camera and the rest are asked of it, over what the
//! activity has said here (`mobile/player`). On a computer nobody has, and everything goes its usual way.
use crate::vm::{Stop, Thing, Vm, A, V};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{mpsc, Mutex, OnceLock};

type Do = Box<dyn Fn(&str, Value) + Send + Sync>;
static DO: OnceLock<Do> = OnceLock::new();
static LAST: AtomicU32 = AtomicU32::new(1);
static WAIT: Mutex<Option<HashMap<u32, mpsc::Sender<Result<Value, String>>>>> = Mutex::new(None);
static EARS: Mutex<Option<HashMap<u32, (mpsc::Sender<crate::run::Msg>, u32)>>> = Mutex::new(None);
/// From now on the system below does what is asked for.
pub fn set(f: Do) { let _ = DO.set(f); }
pub fn there() -> bool { DO.get().is_some() }
pub fn tell(what: &str, with: Value) { if let Some(f) = DO.get() { f(what, with); } }
/// Waits for the answer: only for threads that have the time.
pub fn ask(what: &str, with: Value) -> Result<Value, String> { ask_for(what, with, 120.0) }
pub fn ask_for(what: &str, with: Value, seconds: f64) -> Result<Value, String> {
    if !there() { return Err("This is only on a phone".into()); } let id = LAST.fetch_add(1, Relaxed); let (tx, rx) = mpsc::channel(); WAIT.lock().unwrap().get_or_insert_default().insert(id, tx); tell("ask", json!([id, what, with])); let r = rx.recv_timeout(std::time::Duration::from_secs_f64(seconds)); WAIT.lock().unwrap().get_or_insert_default().remove(&id); r.unwrap_or_else(|_| Err("The phone does not answer".into()))
}
pub fn answer(id: u32, r: Result<Value, String>) { let t = WAIT.lock().unwrap().get_or_insert_default().remove(&id); if let Some(t) = t { let _ = t.send(r); } }
/// Something has happened to a player or a recording.
pub fn event(id: u32, v: &Value) { let mut g = EARS.lock().unwrap(); if let Some((t, f)) = g.get_or_insert_default().get(&id) { let _ = t.send(crate::run::Msg::Feed(*f, format!("{v}\n").into_bytes())); } }

/// A player, or a recording, that the system below keeps.
struct Hand { id: u32, kind: &'static str, line: V }
/// `with`: what it has to know at the beginning.
pub fn hand(vm: &mut Vm, kind: &'static str, line: V, mut with: Value) -> V {
    let id = LAST.fetch_add(1, Relaxed); let t: Rc<dyn Thing> = Rc::new(Hand { id, kind, line }); let f = vm.host.watch(Rc::downgrade(&t)); EARS.lock().unwrap().get_or_insert_default().insert(id, (vm.host.tx.0.clone(), f)); with["id"] = id.into(); tell(kind, with); V::Thing(t)
}
impl Hand { fn say(&self, c: Value) { tell(self.kind, json!({ "id": self.id, "do": c })); } }
impl Thing for Hand {
    fn kind(&self) -> &'static str { self.kind }
    fn call(&self, vm: &mut Vm, n: &str, a: &mut A) -> Result<V, Stop> { match (self.kind, n) {
        ("player", "do") => { let mut c: Vec<Value> = a.pos.iter().map(|v| v.json()).collect(); crate::media::asked(vm, &mut c)?; self.say(c.into()); Ok(V::None) } ("player", "close") => { self.say(json!(["quit"])); Ok(V::None) }
        ("recording", "pause") => { self.say(json!(["pause", a.pos.is_empty() || a.at(0).yes()])); Ok(V::None) } ("recording", "stop") => { let id = self.id; crate::kit::js(move || ask("recorded", id.into()).map(|_| Value::Null)) }
        _ => Err(format!("a {} has no “{n}”", self.kind).into()) } }
    fn eat(&self, vm: &mut Vm, b: &[u8]) { for l in b.split(|c| *c == b'\n').filter(|l| !l.is_empty()) { if let Ok(v) = serde_json::from_slice::<Value>(l) { let v = vm.of(&v); vm.later(&self.line, vec![v]); } } }
}
impl Drop for Hand { fn drop(&mut self) { self.say(json!(["quit"])); if let Some(g) = EARS.lock().unwrap().as_mut() { g.remove(&self.id); } } }
#[cfg(test)]
mod tests { use super::*;
    #[test] fn who_asks_gets_his_own_answer() { let (tx, rx) = mpsc::channel(); let tx = Mutex::new(tx); set(Box::new(move |w, v| { let _ = tx.lock().unwrap().send((w.to_string(), v)); })); let a = std::thread::spawn(|| ask("zones", Value::Null)); let (w, v) = rx.recv().unwrap(); assert_eq!((w.as_str(), v[1].as_str()), ("ask", Some("zones"))); answer(9999, Ok(json!(1))); answer(v[0].as_u64().unwrap() as u32, Ok(json!(["Rome"]))); assert_eq!(a.join().unwrap(), Ok(json!(["Rome"]))); }
}
