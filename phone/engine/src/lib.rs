//! MeChat on a phone: what goes on whether something is on the screen or not.
//! The app says `act(what, {…})` and gets {ok, with}; what happens on its own
//! comes out of `next()`, one after the other. Both are JSON.
mod mms;
mod tls;
use link::{chat::Chat, net::Msg, site::Me};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{atomic::{AtomicU64, Ordering::SeqCst}, mpsc::{channel, Receiver, Sender}, Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;

pub struct Engine { dir: PathBuf, base: String, tx: Mutex<Sender<Value>>, rx: Mutex<Receiver<Value>>, now: Mutex<Option<(Me, Arc<Chat>)>>, /// which line is the one that counts
    turn: AtomicU64, up: Mutex<bool>, bell: Condvar, /// the system has the account (astraOS on phones): then the line is the second one of this phone
    lent: std::sync::atomic::AtomicBool }
impl Engine {
    pub fn new(dir: &str, base: &str, lang: &str, name: &str) -> Arc<Engine> { let _ = post::MAKE.set(tls::open); let _ = link::net::NAME.set(name.into()); *link::net::LANG.lock().unwrap() = lang.into(); let (tx, rx) = channel(); Arc::new(Engine { dir: dir.into(), base: base.into(), tx: Mutex::new(tx), rx: Mutex::new(rx), now: Default::default(), turn: Default::default(), up: Default::default(), bell: Default::default(), lent: Default::default() }) }
    fn say(&self, v: Value) { let _ = self.tx.lock().unwrap().send(v); }
    /// Waits for what happens next.
    pub fn next(&self) -> Value { self.rx.lock().unwrap().recv().unwrap_or(Value::Null) }
    fn begin(self: &Arc<Self>, me: Me) { let w = Arc::downgrade(self); let c = Chat::open(me.clone(), &self.dir, Arc::new(move |v| if let Some(e) = w.upgrade() { e.say(v) })); let old = self.now.lock().unwrap().replace((me, c)); if let Some(o) = old { o.1.end(false); } self.wake(); }
    /// A new line at once: the old one may be dead though nobody has said so.
    fn wake(self: &Arc<Self>) { let turn = self.turn.fetch_add(1, SeqCst) + 1; self.bell.notify_all(); let Some((me, chat)) = self.now.lock().unwrap().clone() else { return }; let e = self.clone(); std::thread::spawn(move || e.live(me, chat, turn)); }
    fn state(&self, on: bool) { *self.up.lock().unwrap() = on; self.say(json!({ "ev": "line", "on": on })); }
    fn live(self: Arc<Self>, me: Me, chat: Arc<Chat>, turn: u64) {
        let mine = || self.turn.load(SeqCst) == turn; let mut wait = 1; while mine() {
            match me.live(if self.lent.load(SeqCst) { "&as=chat" } else { "" }) {
                Ok((mut w, pen)) => { if !mine() { pen.close(); return; } wait = 1; chat.line(Some(pen.clone())); self.state(true); { let (e, pen) = (self.clone(), pen.clone()); std::thread::spawn(move || loop { e.rest(turn, 25); if e.turn.load(SeqCst) != turn { pen.close(); break; } if !pen.ping() { break; } }); }
                    while let Some(m) = w.read() { if !mine() { return; } if let Msg::Text(t) = m { if let Ok(v) = serde_json::from_str::<Value>(&t) { chat.hear(&v); } } } if !mine() { return; } chat.line(None); self.state(false); }
                // (the account is not on this phone any more, or there is no network)
                Err(e) => { eprintln!("mechat: {e}"); if me.call("GET", "/api/chat/me", None).is_err_and(|e| e == "out") { if mine() { self.away(); self.say(json!({ "ev": "out" })); } return; } if mine() { self.state(false); } }
            } self.rest(turn, wait); wait = (wait * 2).min(120);
        }
    }
    fn rest(&self, turn: u64, secs: u64) { let g = self.up.lock().unwrap(); let _ = self.bell.wait_timeout_while(g, Duration::from_secs(secs), |_| self.turn.load(SeqCst) == turn); }
    /// Nobody is here any more, and what was said goes too.
    fn away(&self) -> Option<Me> { self.turn.fetch_add(1, SeqCst); self.bell.notify_all(); let o = self.now.lock().unwrap().take(); *self.up.lock().unwrap() = false; o.map(|o| { o.1.end(true); o.0 }) }
    pub fn act(self: &Arc<Self>, what: &str, w: &Value) -> Result<Value, String> {
        let s = |k: &str| w[k].as_str().unwrap_or(""); let now = || self.now.lock().unwrap().clone().ok_or("out".to_string());
        match what {
            // {mail, word, code, name}: `Err("code")` when a second step is wanted. What comes back is for the safe of the phone.
            "enter" => { let me = Me::enter(&self.base, s("mail"), s("word"), s("code"), (s("name"), "chat"))?; let v = serde_json::to_value(&me).map_err(|e| e.to_string())?; self.begin(me); Ok(v) }
            "load" => { self.lent.store(w["lent"] == true, SeqCst); if let Some(p) = w["pass"].as_str() { *link::net::PASS.lock().unwrap() = Some(p.into()); } let mut me: Me = serde_json::from_value(w.clone()).map_err(|e| e.to_string())?; if !self.lent.load(SeqCst) || me.base.is_empty() { me.base = self.base.clone(); } if self.now.lock().unwrap().as_ref().is_none_or(|n| n.0.token != me.token) { self.begin(me); } Ok(json!(true)) }
            "leave" => { if let Some(me) = self.away() { std::thread::spawn(move || me.call("POST", "/api/id/out", Some(&json!({})))); } Ok(json!(true)) }
            // {sure}: the network is another one; else only if there is no line
            "wake" => { if w["sure"] == true || !*self.up.lock().unwrap() { self.wake(); } Ok(json!(true)) }
            "tools" => link::site::get(&self.base, None, "/api/tools"), "save" if s("path").starts_with("/api/") => link::site::save(&self.base, s("path"), &PathBuf::from(s("to"))).map(|_| json!(true)),
            // {path}, {…, out}, {id, out}: the phone's own messages with pictures
            "mms.read" => mms::read(&std::fs::read(s("path")).map_err(|e| e.to_string())?), "mms.write" => { let b = mms::write(w)?; std::fs::write(s("out"), &b).map_err(|e| e.to_string())?; Ok(json!(b.len())) } "mms.thanks" => { std::fs::write(s("out"), mms::thanks(s("id"))).map_err(|e| e.to_string())?; Ok(json!(true)) }
            "chess" => chess_(w), _ if what.starts_with("chat.") => now()?.1.act(what, w), _ => Err(format!("unknown: {what}")),
        }
    }
}
/// {moves: ["e2e4", …]}: how it stands: the squares from a8 on, what can be moved, and whether it is over.
fn chess_(w: &Value) -> Result<Value, String> {
    let mut b = chess::Board::start(); for m in w["moves"].as_array().into_iter().flatten() { let m = b.find(m.as_str().unwrap_or("")).ok_or("This move is not possible")?; b = b.after(m); } let l = b.moves();
    let q: Vec<String> = b.sq.iter().map(|p| if *p == 0 { String::new() } else { format!("{}{}", if *p > 0 { "w" } else { "b" }, ["", "p", "n", "b", "r", "q", "k"][p.unsigned_abs() as usize]) }).collect();
    Ok(json!({ "squares": q, "white": b.white, "check": b.check(), "moves": l.iter().map(|m| json!({ "from": m.from, "to": m.to, "text": m.text() })).collect::<Vec<_>>(), "over": if !l.is_empty() { if b.bare() || b.half >= 100 { "draw" } else { "" } } else if b.check() { "mate" } else { "draw" } }))
}

static ONE: OnceLock<Arc<Engine>> = OnceLock::new();
pub fn answer(e: &Arc<Engine>, what: &str, w: &str) -> String { match serde_json::from_str::<Value>(w).map_err(|e| e.to_string()).and_then(|w| std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| e.act(what, &w))).unwrap_or(Err("Something went wrong here".into()))) { Ok(v) => json!({ "ok": true, "with": v }), Err(x) => json!({ "ok": false, "with": x }) }.to_string() }

// ---- it.astraos.mechat.Engine
use jni::{objects::{JClass, JString}, sys::jstring, JNIEnv};
fn text(e: &mut JNIEnv, s: &JString) -> String { e.get_string(s).map(|s| s.into()).unwrap_or_default() }
fn give(e: &JNIEnv, s: &str) -> jstring { e.new_string(s).map_or(std::ptr::null_mut(), |s| s.into_raw()) }
#[no_mangle] pub extern "system" fn Java_it_astraos_mechat_Engine_begin<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, dir: JString<'a>, base: JString<'a>, lang: JString<'a>, name: JString<'a>) { let (d, b, l, n) = (text(&mut e, &dir), text(&mut e, &base), text(&mut e, &lang), text(&mut e, &name)); ONE.get_or_init(|| Engine::new(&d, &b, &l, &n)); }
#[no_mangle] pub extern "system" fn Java_it_astraos_mechat_Engine_act<'a>(mut e: JNIEnv<'a>, _: JClass<'a>, what: JString<'a>, with: JString<'a>) -> jstring { let (a, b) = (text(&mut e, &what), text(&mut e, &with)); let s = ONE.get().map_or("{\"ok\":false,\"with\":\"out\"}".to_string(), |x| answer(x, &a, &b)); give(&e, &s) }
#[no_mangle] pub extern "system" fn Java_it_astraos_mechat_Engine_next<'a>(e: JNIEnv<'a>, _: JClass<'a>) -> jstring { let s = ONE.get().map_or("null".to_string(), |x| x.next().to_string()); give(&e, &s) }
