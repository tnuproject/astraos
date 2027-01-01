//! The open lines of this computer: to the person's own devices (PetalDrop,
//! the phone, what was changed elsewhere), and to whoever is around.
use crate::{drop::Petal, keys, net::{Msg, Pen, Url, Ws}, phone::Phones, site::Me, sync::Places};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Say = Arc<dyn Fn(Value) + Send + Sync>;
pub struct Lines { say: Say, places: Places, base: String, name: String, own: Mutex<Option<(Arc<Petal>, Arc<Phones>)>>, around: Mutex<Option<Arc<Petal>>>, turn: AtomicU64, room: Mutex<String>, last: Mutex<Value>, busy: AtomicBool, later: AtomicBool, /// PetalDrop is switched off: nothing comes in, from one's own devices either
    shut: AtomicBool, film: AtomicU64, tune: AtomicU64, touch: AtomicU64, hush: AtomicBool, taken: Mutex<Option<Instant>>, /// the folder of pictures, as the phone was told of it
    index: Mutex<(PathBuf, crate::photos::Index)> }
fn enc(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
/// Says every 25 seconds that we are there, until the line has ended.
fn beat(pen: Pen, on: impl Fn() -> bool + Send + 'static) { std::thread::spawn(move || loop { std::thread::sleep(Duration::from_secs(25)); if !on() { pen.close(); break; } if !pen.ping() { break; } }); }

/// Waits until somebody reads from the pipe, twenty seconds at most.
fn way_in(p: &std::path::Path, on: impl Fn() -> bool) -> Option<std::fs::File> { use std::os::unix::fs::OpenOptionsExt; use std::os::fd::AsRawFd; let t = Instant::now(); loop { match std::fs::OpenOptions::new().write(true).custom_flags(libc::O_NONBLOCK).open(p) { Ok(f) => { unsafe { libc::fcntl(f.as_raw_fd(), libc::F_SETFL, 0); } return Some(f); } Err(_) if on() && t.elapsed() < Duration::from_secs(20) => std::thread::sleep(Duration::from_millis(20)), Err(_) => return None } } }

impl Lines {
    pub fn new(base: String, name: String, say: Say) -> Arc<Lines> { Arc::new(Lines { say, places: Places::here(), base, name, own: Default::default(), around: Default::default(), turn: Default::default(), room: Default::default(), last: Default::default(), busy: Default::default(), later: Default::default(), shut: Default::default(), film: Default::default(), tune: Default::default(), touch: Default::default(), hush: Default::default(), taken: Default::default(), index: Default::default() }) }
    fn cache(&self) -> PathBuf { self.places.home.join(".cache/astra/phone") }
    fn state(&self) -> PathBuf { self.places.data().join("phone.json") }
    pub fn keep(&self) -> Value { std::fs::read(self.state()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({ "photos": true })) }
    /// Something is new in the folder of pictures: the phones hear it, and take what they want.
    pub fn pics(&self, to: Option<&str>) { if self.keep()["give"] == false { return; } let Some((_, f)) = self.own.lock().unwrap().clone() else { return }; for p in f.list().as_array().into_iter().flatten().filter_map(|p| p["id"].as_str()).filter(|p| to.is_none_or(|t| t == *p)) { f.say(p, "pics", json!({})); } }

    // ---- one's own devices
    /// For an account that has come in: what its line is opened with.
    pub fn mine(self: &Arc<Self>, me: &Me) -> (Arc<Petal>, Arc<Phones>) {
        let l = Arc::downgrade(self); let tell: Say = Arc::new(move |v| if let Some(l) = l.upgrade() { l.told(v) }); let p = Petal::new(Some(me.key()), self.places.folder("Downloads"), tell.clone()); let f = Phones::new(me, Box::new(move |v| tell(v))); // (first let go of the lock: those that go tell who is there now, which asks for it)
        let was = self.own.lock().unwrap().replace((p.clone(), f.clone())); if let Some((old, ph)) = was { old.line(None); ph.line(None); } (p, f)
    }
    pub fn none(self: &Arc<Self>) { let o = self.own.lock().unwrap().take(); if let Some((p, f)) = o { p.line(None); f.line(None); } }
    /// Something came for us. True: it is dealt with.
    pub fn hear(&self, m: &Msg) -> bool { let Some((p, f)) = self.own.lock().unwrap().clone() else { return false }; match m { Msg::Bytes(b) => f.bytes(b) || p.take(b), Msg::Text(t) => { let Ok(v) = serde_json::from_str::<Value>(t) else { return true }; if v["t"] == "offer" && self.shut.load(SeqCst) { p.refuse(&v); return true; } if v["t"] == "who" { p.who(&v); f.who(&v); return false; } f.hear(&v) || p.hear(&v) } } }

    // ---- those around
    /// Whether others in this network see this computer, and it them. With a number: those who typed the same.
    pub fn open(self: &Arc<Self>, on: bool, room: &str) {
        let was = self.around.lock().unwrap().is_some(); if on == was && *self.room.lock().unwrap() == room { return; } *self.room.lock().unwrap() = room.into(); let turn = self.turn.fetch_add(1, SeqCst) + 1; let was = self.around.lock().unwrap().take(); if let Some(p) = was { p.line(None); } if !on { self.who(); return; }
        let l = Arc::downgrade(self); let p = Petal::new(None, self.places.folder("Downloads"), Arc::new(move |v| if let Some(l) = l.upgrade() { l.told(v) })); *self.around.lock().unwrap() = Some(p.clone()); let me = self.clone(); let room = room.to_string();
        std::thread::spawn(move || { let mut wait = 2; while me.turn.load(SeqCst) == turn {
            let path = format!("/api/petal?name={}&kind=computer&key={}{}", enc(&me.name), p.pair.open, if room.is_empty() { String::new() } else { format!("&room={}", enc(&room)) });
            match Url::read(&me.base).ok_or("no server".to_string()).and_then(|u| Ws::open(&u.sub("petal"), &path, &[])) { Ok(mut w) => { wait = 2; p.line(Some(w.pen())); let m = me.clone(); beat(w.pen(), move || m.turn.load(SeqCst) == turn); while let Some(m) = w.read() { if me.turn.load(SeqCst) != turn { break; } match m { Msg::Text(t) => { let v: Value = serde_json::from_str(&t).unwrap_or(Value::Null); if v["t"] == "who" { p.who(&v); } else { p.hear(&v); } } Msg::Bytes(b) => { p.take(&b); } } } p.line(None); } Err(e) => eprintln!("astra-link: petal: {e}") }
            for _ in 0..wait * 2 { if me.turn.load(SeqCst) != turn { return; } std::thread::sleep(Duration::from_millis(500)); } wait = (wait * 2).min(120); } });
    }
    fn petals(&self) -> Vec<Arc<Petal>> { let mut l: Vec<Arc<Petal>> = self.own.lock().unwrap().iter().map(|x| x.0.clone()).collect(); l.extend(self.around.lock().unwrap().clone()); l }
    /// All that are there. (One's own device in the same house is there once.)
    pub fn all(&self) -> Value { let mut l: Vec<Value> = vec![]; for p in self.petals() { for d in p.list() { if !l.iter().any(|x| x["name"] == d["name"] && x["kind"] == d["kind"]) { l.push(d); } } } l.into() }
    fn who(&self) { let v = json!({ "ev": "petal", "do": "who", "all": self.all(), "around": self.around.lock().unwrap().is_some(), "room": *self.room.lock().unwrap() }); { let mut o = self.last.lock().unwrap(); if *o == v { return; } *o = v.clone(); } (self.say)(v); }
    fn told(self: &Arc<Self>, mut v: Value) {
        if v["ev"] == "petal" { if v["do"] == "who" { self.who(); } else { (self.say)(v); } return; }
        if v["ev"] == "clip" { (self.say)(v); return; }
        // the phone
        match v["do"].as_str().unwrap_or("") {
            "icon" => { let pkg: String = v["pkg"].as_str().unwrap_or("").chars().filter(|c| c.is_ascii_alphanumeric() || "._-".contains(*c)).take(200).collect(); let Some(b) = v["png"].as_str().and_then(|s| { use base64::Engine; base64::engine::general_purpose::STANDARD.decode(s.replace(['\n', '\r'], "")).ok() }) else { return }; if pkg.is_empty() || !b.starts_with(b"\x89PNG") || b.len() > 2 << 20 { return; } let d = self.cache(); let p = d.join(format!("{pkg}.png")); if std::fs::read(&p).ok().as_deref() != Some(&b) { let _ = std::fs::create_dir_all(&d); let _ = std::fs::write(&p, b); } v.as_object_mut().unwrap().remove("png"); v["path"] = json!(p); }
            "hi" => { let me = self.clone(); let from = v["from"].as_str().unwrap_or("").to_string(); let name = v["name"].as_str().unwrap_or("").to_string(); if v["can"].as_array().is_some_and(|c| c.iter().any(|x| x == "photos")) { std::thread::spawn(move || me.photos(&from, &name, false)); } }
            // it is there: it may want the pictures of this computer
            "there" => { let (me, to) = (self.clone(), v["from"].as_str().unwrap_or("").to_string()); std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(4)); me.pics(Some(&to)); }); }
            "pics" | "pic" => { let (me, one) = (self.clone(), v["do"] == "pic"); std::thread::spawn(move || { let Some((_, f)) = me.own.lock().unwrap().clone() else { return }; let to = v["from"].as_str().unwrap_or(""); let no = |why: &str| { f.say(to, if one { "pic" } else { "pics" }, json!({ "ans": v["ask"], "why": why })); }; if me.keep()["give"] == false { return no("off"); } let (dir, l) = { let mut k = me.index.lock().unwrap(); if !one || k.0.as_os_str().is_empty() { *k = crate::photos::index(f.who_is(), &me.places); } k.clone() };
                if !one { let mut a = crate::photos::list(&l, v["skip"].as_u64().unwrap_or(0) as usize); a["ans"] = v["ask"].clone(); f.say(to, "pics", a); } else if let Some(p) = crate::photos::find(&dir, &l, v["id"].as_str().unwrap_or("")).filter(|p| p.is_file()) { if let Err(e) = f.give(to, &v["ask"], &p) { eprintln!("astra-link: a picture for the phone: {e}"); } } else { no("gone"); } }); return; }
            // (a face or a picture in a notice)
            "note" | "call" => for k in ["pic", "face"] { if let Some(b) = v[k].as_str().filter(|s| !s.is_empty()).and_then(|s| { use base64::Engine; base64::engine::general_purpose::STANDARD.decode(s.replace(['\n', '\r'], "")).ok() }) { if b.len() > 4 << 20 { v[k] = json!(""); continue; } let d = self.cache(); let p = d.join(format!("face-{}", &keys::hex(&{ use sha2::Digest; sha2::Sha256::digest(&b) })[..20])); if !p.exists() { let _ = std::fs::create_dir_all(&d); let _ = std::fs::write(&p, b); } v[k] = json!(p); } },
            _ => {}
        } (self.say)(v);
    }
    /// The phone's pictures come into Pictures, if the person wants that; not more often than every ten minutes, except when asked.
    pub fn photos(self: &Arc<Self>, phone: &str, name: &str, now: bool) {
        if self.keep()["photos"] != true { return; }
        // (one was just looked for: once more in a while, so that the newest does not wait for the next word of the phone)
        if !now && self.taken.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_secs(30)) || self.busy.load(SeqCst) { if !self.later.swap(true, SeqCst) { let (me, p, n) = (self.clone(), phone.to_string(), name.to_string()); std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(31)); me.later.store(false, SeqCst); me.photos(&p, &n, false); }); } return; }
        if self.busy.swap(true, SeqCst) { return; } *self.taken.lock().unwrap() = Some(Instant::now()); let Some((_, f)) = self.own.lock().unwrap().clone() else { self.busy.store(false, SeqCst); return };
        let id: String = phone.chars().filter(|c| c.is_ascii_alphanumeric()).collect(); (self.say)(json!({ "ev": "phone", "do": "taking", "n": 0, "on": true })); let s = self.say.clone(); let r = f.photos(phone, name, &self.places.folder("Pictures"), &self.places.data().join(format!("phone-{id}.json")), &|n| s(json!({ "ev": "phone", "do": "taking", "n": n, "on": true })));
        self.busy.store(false, SeqCst); if let Err(e) = &r { eprintln!("astra-link: photos: {e}"); } (self.say)(json!({ "ev": "phone", "do": "taking", "n": r.as_ref().copied().unwrap_or(0), "on": false, "error": r.err() }));
    }

    /// The phone's screen, as a film that the player reads from a pipe with a name. The person has to allow it on the phone.
    fn screen(self: &Arc<Self>, w: &Value) -> Result<Value, String> {
        let turn = self.film.fetch_add(1, SeqCst) + 1; if w["on"] == false { return Ok(json!(true)); } let f = self.own.lock().unwrap().clone().ok_or("out")?.1; let to = f.first().ok_or("The phone is not available")?;
        let mut s = f.stream(&to, "screen", json!({ "most": w["most"].as_u64().unwrap_or(1600), "fps": w["fps"].as_u64().unwrap_or(60), "sound": true }), Duration::from_secs(90))?; if self.film.load(SeqCst) != turn { return Err("stop".into()); }
        let e = |e: std::io::Error| e.to_string(); let d = self.places.home.join(".cache/astra/apps/phone"); std::fs::create_dir_all(&d).map_err(e)?; let p = d.join(format!("screen-{}.h264", s.x)); { use std::os::unix::ffi::OsStrExt; let c = std::ffi::CString::new(p.as_os_str().as_bytes()).map_err(|e| e.to_string())?; if unsafe { libc::mkfifo(c.as_ptr(), 0o600) } != 0 { return Err(e(std::io::Error::last_os_error())); } }
        let r = json!({ "path": p, "x": s.x, "w": s.what["w"], "h": s.what["h"], "touch": s.what["touch"], "sound": s.what["sound"], "direct": s.direct }); let me = self.clone();
        std::thread::spawn(move || { let x = s.x.clone(); let on = || me.film.load(SeqCst) == turn; if let Some(o) = way_in(&p, on) { let _ = std::fs::remove_file(&p); me.pour(&mut s, o, on); } let _ = std::fs::remove_file(&p); drop(s); (me.say)(json!({ "ev": "phone", "do": "screen", "x": x, "on": false })); }); Ok(r)
    }
    fn pour(&self, s: &mut crate::phone::Stream, mut o: std::fs::File, on: impl Fn() -> bool) { use std::io::Write; let mut size = Value::Null; let mut noise = None;
        while on() { let Some((k, b)) = s.next() else { return }; match k {
            4 => { let v: Value = serde_json::from_slice(&b).unwrap_or_default(); if !size.is_null() && v != size { (self.say)(json!({ "ev": "phone", "do": "screen", "x": s.x, "on": true, "w": v["w"], "h": v["h"] })); } size = v; }
            // (the mark of the next picture: so the player knows at once that this one is whole)
            1..=3 => if o.write_all(&b).is_err() || k > 1 && o.write_all(&[0, 0, 0, 1, 9, 0xf0]).is_err() { return; }, 5 => self.heard(&mut noise, &b), _ => {} } } }
    /// A piece of what the phone plays. (No player: then without.)
    fn heard(&self, n: &mut Option<Option<crate::noise::Noise>>, b: &[u8]) { if self.hush.load(SeqCst) { *n = None; return; } let p = n.get_or_insert_with(crate::noise::Noise::new); if p.as_mut().is_some_and(|p| !p.play(b)) { *n = None; } }
    /// Only the sound of the phone. This has to be allowed there too.
    fn sound(self: &Arc<Self>, w: &Value) -> Result<Value, String> {
        let turn = self.tune.fetch_add(1, SeqCst) + 1; if w["on"] == false { (self.say)(json!({ "ev": "phone", "do": "sound", "on": false })); return Ok(json!(true)); } let f = self.own.lock().unwrap().clone().ok_or("out")?.1; let to = f.first().ok_or("The phone is not available")?; let mut s = f.stream(&to, "sound", json!({}), Duration::from_secs(90))?; if self.tune.load(SeqCst) != turn { return Err("stop".into()); }
        self.hush.store(false, SeqCst); let me = self.clone(); (self.say)(json!({ "ev": "phone", "do": "sound", "on": true })); std::thread::spawn(move || { let mut n = None; while me.tune.load(SeqCst) == turn { match s.next() { Some((5, b)) => me.heard(&mut n, &b), Some(_) => {} None => break } } drop(s); if me.tune.load(SeqCst) == turn { (me.say)(json!({ "ev": "phone", "do": "sound", "on": false })); } }); Ok(json!(true))
    }
    /// The phone as a touchpad and a keyboard, once the desktop said yes: it gives what the
    /// fingers do as a stream, straight through the house where that goes.
    fn hand(self: &Arc<Self>, w: &Value) -> Result<Value, String> {
        let turn = self.touch.fetch_add(1, SeqCst) + 1; let f = self.own.lock().unwrap().clone().ok_or("out")?.1; let to = w["to"].as_str().unwrap_or("").to_string(); if w["on"] != true { f.say(&to, "hand", json!({ "on": false, "why": w["why"] })); return Ok(json!(true)); }
        let mut s = f.stream(&to, "hand", json!({}), Duration::from_secs(12))?; let me = self.clone(); std::thread::spawn(move || { let on = || me.touch.load(SeqCst) == turn; (me.say)(json!({ "ev": "phone", "do": "hand", "from": to, "now": true }));
            while on() { let Some((k, b)) = s.next() else { break }; if k == 6 && on() { if let Ok(l) = serde_json::from_slice::<Value>(&b) { if l.as_array().is_some_and(|l| !l.is_empty()) { (me.say)(json!({ "ev": "hand", "from": to, "l": l })); } } } } drop(s); if on() { (me.say)(json!({ "ev": "phone", "do": "hand", "from": to, "now": false })); } }); Ok(json!(true))
    }

    // ---- what the desktop wants
    pub fn act(self: &Arc<Self>, what: &str, w: &Value) -> Result<Value, String> {
        let s = |k: &str| w[k].as_str().unwrap_or(""); let has = |x: &str| self.petals().into_iter().find(|p| p.has(x)); let phone = || self.own.lock().unwrap().clone().map(|x| x.1).ok_or("out".to_string());
        match what {
            "petal.look" => Ok(json!({ "all": self.all(), "around": self.around.lock().unwrap().is_some(), "room": *self.room.lock().unwrap() })), "petal.open" => { self.shut.store(w["shut"] == true, SeqCst); if w["again"] == true && self.around.lock().unwrap().is_some() { self.open(false, ""); } self.open(w["on"] == true, s("room")); Ok(json!(true)) }
            "petal.send" => { let files: Vec<PathBuf> = w["files"].as_array().into_iter().flatten().filter_map(|f| f.as_str()).map(PathBuf::from).collect(); let p = self.petals().into_iter().find(|p| p.list().iter().any(|d| d["id"] == w["to"])).ok_or("This device is no longer available")?; p.send(s("to"), &files, s("text")).map(|x| json!(x)) }
            "petal.yes" => { if let Some(p) = has(s("x")) { p.yes(s("x")); } Ok(json!(true)) } "petal.no" => { if let Some(p) = has(s("x")) { p.no(s("x")); } Ok(json!(true)) } "petal.stop" => { if let Some(p) = has(s("x")) { p.stop(s("x")); } Ok(json!(true)) }
            "phone.look" => { let f = phone()?; for p in f.list().as_array().into_iter().flatten() { f.say(p["id"].as_str().unwrap_or(""), "look", json!({})); } Ok(json!({ "all": f.list(), "keep": self.keep() })) }
            // {do, with}: said to the phone as it is
            "phone.say" => { let f = phone()?; let to = if s("to").is_empty() { f.first().ok_or("The phone is not available")? } else { s("to").into() }; if f.say(&to, s("do"), if w["with"].is_object() { w["with"].clone() } else { json!({}) }) { Ok(json!(true)) } else { Err("The phone is not available".into()) } }
            // (nobody there is no fault)
            "phone.clip" => { let Ok(f) = phone() else { return Ok(json!(0)) }; let t = s("text"); if t.is_empty() || t.len() > crate::phone::CLIP { return Ok(json!(0)); } Ok(json!(f.copied(t))) }
            "phone.screen" => self.screen(w), "phone.sound" => self.sound(w), "phone.hand" => self.hand(w), "phone.hush" => { self.hush.store(w["on"] == true, SeqCst); Ok(json!(true)) }
            // who called, the newest first
            "phone.calls" => { let f = phone()?; let to = f.first().ok_or("The phone is not available")?; f.ask(&to, "calls", json!({ "most": 200 }), Duration::from_secs(20)) }
            "phone.give" => { let mut k = self.keep(); if let Some(on) = w["on"].as_bool() { k["give"] = json!(on); crate::sync::put(&self.state(), &k).map_err(|e| e.to_string())?; } self.pics(None); Ok(k) }
            "phone.photos" => { let mut k = self.keep(); if let Some(on) = w["on"].as_bool() { k["photos"] = json!(on); crate::sync::put(&self.state(), &k).map_err(|e| e.to_string())?; } if let Ok(f) = phone() { if let Some(p) = f.list().as_array().and_then(|l| l.first().cloned()) { let me = self.clone(); std::thread::spawn(move || me.photos(p["id"].as_str().unwrap_or(""), p["name"].as_str().unwrap_or("Phone"), true)); } } Ok(k) }
            _ => Err(format!("unknown: {what}")),
        }
    }
}
