//! Whose phone this is (astraID), and whether it is activated. Each question goes to our server on a thread of its own, and
//! nothing here waits: what comes back lies in `heard` until somebody fetches it.
use link::site::Me;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};

/// Where things are kept, which server is asked, and what this phone shows of itself.
#[derive(Clone, Default)]
pub struct Place { /// only the person's: the account; and the key of the phone
    pub dir: PathBuf, pub base: String, pub version: String, pub model: String, pub name: String, /// kind and number, as the maker wrote them: nothing but their sums leaves the phone
    pub parts: Vec<(String, String)> }
pub struct Door { pub at: Option<Place>, tx: Sender<(u64, Result<Value, String>)>, rx: Receiver<(u64, Result<Value, String>)>, n: u64 }
impl Default for Door { fn default() -> Door { let (tx, rx) = channel(); Door { at: None, tx, rx, n: 0 } } }
impl Door {
    /// Asks; the number is the one that the answer will have.
    pub fn ask(&mut self, w: Value) -> u64 { self.n += 1; let (n, at, tx) = (self.n, self.at.clone(), self.tx.clone()); std::thread::spawn(move || { let r = match &at { Some(p) => p.answer(&w), None => { std::thread::sleep(std::time::Duration::from_millis(120)); demo(&w) } }; let _ = tx.send((n, r)); }); n }
    pub fn heard(&self) -> Option<(u64, Result<Value, String>)> { self.rx.try_recv().ok() }
}
fn write(p: &std::path::Path, b: &[u8]) -> Result<(), String> { use std::io::Write; use std::os::unix::fs::OpenOptionsExt; if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); } let t = p.with_extension("new"); let _ = std::fs::remove_file(&t); std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&t).and_then(|mut f| { f.write_all(b)?; f.sync_all() }).and_then(|_| std::fs::rename(&t, p)).map_err(|e| e.to_string()) }
impl Place {
    /// {dir, base, version, model, name, parts: {product: "…", mac: "…"}}, as Android knows it.
    pub fn read(v: &Value) -> Option<Place> { let s = |k: &str| v[k].as_str().unwrap_or("").to_string(); let p = Place { dir: s("dir").into(), base: Some(s("base")).filter(|b| !b.is_empty()).unwrap_or_else(home::site), version: s("version"), model: s("model"), name: s("name"), parts: v["parts"].as_object().map(|m| m.iter().filter_map(|(k, x)| Some((k.clone(), x.as_str()?.to_string()))).collect()).unwrap_or_default() }; p.dir.is_absolute().then_some(p) }
    /// What our server is asked goes out with the pass of this phone, and under its name.
    pub fn begin(&self) { std::env::set_var("ASTRA_DEVICE", self.dir.join("device")); let _ = link::net::NAME.set(format!("astraOS-mobile/{}", self.version)); #[cfg(feature = "tls")] let _ = post::MAKE.set(crate::tls::open); }
    fn file(&self) -> PathBuf { self.dir.join("astraid.json") }
    pub fn me(&self) -> Option<Me> { serde_json::from_slice(&std::fs::read(self.file()).ok()?).ok() }
    fn home(&self) -> hardware::Home { hardware::Home(self.dir.join("device")) }
    /// Somebody is signed in and the phone is not activated, or was not looked at for a day: done without a word, later again if
    /// the server is not there.
    pub fn catch_up(&self) { static LAST: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None); { let mut l = LAST.lock().unwrap(); if l.is_some_and(|l| l.elapsed().as_secs() < 600) { return; } *l = Some(std::time::Instant::now()); } let p = self.clone(); std::thread::spawn(move || { let s = p.home().state(); let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()); if p.me().is_some() && (s.state != "active" || now.saturating_sub(s.checked) > 86_400) { let _ = p.answer(&json!({ "do": "activate" })); } }); }
    pub fn active(&self) -> bool { self.home().state().state == "active" }
    /// The sums of what its maker numbered.
    fn sums(&self) -> hardware::Parts { let mut o = hardware::Parts::new(); for (k, n) in &self.parts { if !hardware::empty(n) && !n.starts_with("02:00:00") { o.entry(k.clone()).or_default().push(hardware::sum(k, n)); } } o }
    fn keep(&self, m: &Me) -> Result<(), String> { write(&self.file(), &serde_json::to_vec(m).map_err(|e| e.to_string())?) }
    /// The account goes from this phone at once; the server hears of it when it can be reached.
    pub fn leave(&self) -> Result<Value, String> { if let Some(m) = self.me() { let _ = std::fs::remove_file(self.file()); let _ = m.call("POST", "/api/id/out", Some(&json!({}))); } Ok(Value::Null) }
    fn answer(&self, w: &Value) -> Result<Value, String> {
        let s = |k: &str| w[k].as_str().unwrap_or(""); if !s("lang").is_empty() { *link::net::LANG.lock().unwrap() = s("lang").into(); } let d = (self.name.as_str(), "mobile"); let who = |m: &Me| json!({ "name": m.name, "mail": m.mail, "id": m.id });
        match s("do") {
            "enter" => { let m = Me::enter(&self.base, s("mail"), s("word"), s("code"), d)?; self.keep(&m)?; Ok(json!({ "me": who(&m) })) }
            "new" => { let (m, words) = Me::new(&self.base, s("name"), s("mail"), s("word"), d)?; self.keep(&m)?; Ok(json!({ "me": who(&m), "words": words })) }
            "back" => Me::back(&self.base, s("mail"), s("words"), s("word")).map(|_| Value::Null),
            "leave" => self.leave(),
            "activate" => { let s = self.home().go(&self.base, &self.sums(), &self.model, &self.version, false)?; serde_json::to_value(s).map_err(|e| e.to_string()) }
            x => Err(format!("unknown: {x}")),
        }
    }
}
/// Without a server, for pictures and tests: the address says what happens.
fn demo(w: &Value) -> Result<Value, String> {
    let g = |k: &str| w[k].as_str().unwrap_or(""); let me = json!({ "name": if g("name").is_empty() { "Anna Rossi" } else { g("name") }, "mail": g("mail"), "id": "a1" });
    match g("do") { "new" => Ok(json!({ "me": me, "words": "K7QM-2XVD-9RTA-PW4H-6JNC-E3BF-T5LS-Y8CK" })), "enter" if g("mail").starts_with("two") && g("code").is_empty() => Err("code".into()), "enter" if g("word") == "wrong" => Err("The address or the password is not right".into()), "enter" => Ok(json!({ "me": me })), "activate" => Ok(json!({ "state": "active" })), _ => Ok(Value::Null) }
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn only_sums_leave_the_phone() { let p = Place::read(&json!({ "dir": "/x", "base": "http://astra.localhost:1", "parts": { "product": "R5CX12345AB", "mac": "02:00:00:00:00:00", "board": "unknown" } })).unwrap(); let s = p.sums(); assert_eq!(s.keys().collect::<Vec<_>>(), ["product"]); assert!(!format!("{s:?}").contains("R5CX")); assert!(Place::read(&json!({ "dir": "x" })).is_none()); assert_eq!(Place::read(&json!({ "dir": "/x" })).unwrap().base, home::site()); }
}
