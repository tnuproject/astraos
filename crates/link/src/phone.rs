//! The person's phone, from the computer: docs/phone.md. What it says is
//! closed with a key the server does not have; photos and the picture of the
//! screen come over the house's own network if that is possible.
use crate::{keys::{self, Key}, net::Pen, site::Me};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn ms() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_millis() as u64) }
pub(crate) fn hmac(k: &Key, m: &[u8]) -> Vec<u8> { use hmac::{Hmac, Mac}; let mut h = <Hmac<sha2::Sha256> as Mac>::new_from_slice(k).unwrap(); h.update(m); h.finalize().into_bytes().to_vec() }
/// What is in a frame: 0 the thing itself, 1 how the film is made, 2 and 3 its pictures, 4 the size, 9 the end.
pub type Frame = (u32, Vec<u8>);
type Tell = Box<dyn Fn(Value) + Send + Sync>;
/// Somebody who tries things out may say another way to a port of the phone.
pub type Door = Box<dyn Fn(u16) -> Option<SocketAddr> + Send + Sync>;

/// So much of the disk stays free, however many photos the phone has.
const SPARE: u64 = 4 << 30;
fn room(d: &Path) -> Option<u64> { use std::os::unix::ffi::OsStrExt; let c = std::ffi::CString::new(d.as_os_str().as_bytes()).ok()?; let mut s: libc::statvfs = unsafe { std::mem::zeroed() }; (unsafe { libc::statvfs(c.as_ptr(), &mut s) } == 0).then(|| s.f_bavail as u64 * s.f_frsize as u64) }
/// The most that is copied from one device to another (bytes).
pub const CLIP: usize = 200_000;
pub struct Phones {
    /// one's other computers: what was copied goes there and comes from there
    pcs: Mutex<HashMap<String, String>>,
    /// whose devices they are; the pictures that are on their way out
    me: Me, ways: Mutex<HashMap<String, Arc<Way>>>,
    key: Key, tell: Tell, mine: Mutex<String>, pen: Mutex<Option<Pen>>, all: Mutex<HashMap<String, Value>>, waits: Mutex<HashMap<u64, Sender<Value>>>,
    /// phones that were not reached straight a moment ago
    shy: Mutex<HashMap<String, std::time::Instant>>, streams: Mutex<HashMap<String, Sender<Vec<u8>>>>, said: Mutex<HashMap<String, u64>>, icons: Mutex<HashMap<String, String>>, next: AtomicU64, pub door: Mutex<Option<Door>>, /// how far the server's clock is ahead of ours (ms): what devices say to each other has a time, and a computer's clock may be wrong
    ahead: std::sync::atomic::AtomicI64,
}
/// Bytes that come from the phone, opened and in order.
pub struct Stream { pub x: String, pub what: Value, pub direct: bool, key: Key, n: u64, tcp: Option<TcpStream>, far: Receiver<Vec<u8>>, home: Arc<Phones>, to: String, got: u64, told: u64, over: bool, /// how much has come
    pub bytes: u64 }

impl Phones {
    pub fn new(me: &Me, tell: Tell) -> Arc<Phones> { Arc::new(Phones { me: me.clone(), ways: Default::default(), key: keys::derive(&me.key(), "astra phone"), tell, pcs: Default::default(), mine: Default::default(), pen: Default::default(), all: Default::default(), waits: Default::default(), shy: Default::default(), streams: Default::default(), said: Default::default(), icons: Default::default(), next: AtomicU64::new(1), door: Default::default(), ahead: Default::default() }) }
    /// The line to the server is there, or gone.
    pub fn line(&self, pen: Option<Pen>) { let away = pen.is_none(); *self.pen.lock().unwrap() = pen; self.shy.lock().unwrap().clear(); if away { let l: Vec<String> = self.all.lock().unwrap().drain().map(|x| x.0).collect(); self.streams.lock().unwrap().clear(); for w in self.ways.lock().unwrap().values() { w.set(|a| a.over = true); } for i in l { (self.tell)(json!({ "ev": "phone", "do": "away", "from": i })); } } }
    /// Who is there: the phones among them are asked how they are.
    pub fn who(self: &Arc<Self>, v: &Value) { if let Some(n) = v["now"].as_i64() { self.ahead.store(n - ms() as i64, SeqCst); } *self.mine.lock().unwrap() = v["me"].as_str().unwrap_or("").into(); *self.pcs.lock().unwrap() = v["all"].as_array().into_iter().flatten().filter(|p| p["kind"] == "computer" && p["id"] != v["me"]).filter_map(|p| Some((p["id"].as_str()?.to_string(), p["name"].as_str().unwrap_or("").to_string()))).collect(); let l: Vec<&Value> = v["all"].as_array().into_iter().flatten().filter(|p| p["kind"] == "phone").collect(); let mut gone = vec![]; let mut new = vec![];
        { let mut a = self.all.lock().unwrap(); a.retain(|k, _| { let y = l.iter().any(|p| p["id"] == k.as_str()); if !y { gone.push(k.clone()); } y }); for p in l { let Some(i) = p["id"].as_str() else { continue }; if !a.contains_key(i) { a.insert(i.into(), json!({ "name": p["name"] })); new.push(i.to_string()); } } }
        for i in gone { (self.tell)(json!({ "ev": "phone", "do": "away", "from": i })); } for i in new { (self.tell)(json!({ "ev": "phone", "do": "there", "from": i, "name": self.all.lock().unwrap().get(&i).map(|p| p["name"].clone()) })); self.say(&i, "look", json!({})); let me = Arc::downgrade(self);
            // (it may be asleep, or just about to come back: it is asked again until it says how it is)
            std::thread::spawn(move || for s in [3, 6, 12, 25, 60, 120] { std::thread::sleep(Duration::from_secs(s)); let Some(p) = me.upgrade() else { return }; if p.all.lock().unwrap().get(&i).is_none_or(|v| v["can"].is_array()) { return; } p.say(&i, "look", json!({})); }); } }
    fn now(&self) -> u64 { (ms() as i64 + self.ahead.load(SeqCst)) as u64 }
    pub fn list(&self) -> Value { self.all.lock().unwrap().iter().map(|(k, v)| { let mut v = v.clone(); v["id"] = json!(k); v }).collect::<Vec<_>>().into() }
    pub fn first(&self) -> Option<String> { self.all.lock().unwrap().keys().next().cloned() }
    /// To all devices of one's own that are there. How many they are.
    pub fn copied(&self, text: &str) -> usize { let l: Vec<String> = self.pcs.lock().unwrap().keys().chain(self.all.lock().unwrap().keys()).cloned().collect(); l.iter().filter(|i| self.say(i, "clip", json!({ "text": text }))).count() }
    pub fn icon(&self, pkg: &str) -> Option<String> { self.icons.lock().unwrap().get(pkg).cloned() }

    pub fn say(&self, to: &str, what: &str, mut v: Value) -> bool { let mine = self.mine.lock().unwrap().clone(); v["do"] = json!(what); v["at"] = json!(self.now()); if !v["n"].is_u64() { v["n"] = json!(keys::hex(&keys::random::<8>())); } let b = keys::close(&self.key, &format!("phone {mine} {to}"), v.to_string().as_bytes()); self.pen.lock().unwrap().as_ref().is_some_and(|p| p.json(&json!({ "to": to, "t": "phone", "v": b }))) }
    /// A question, and its answer.
    pub fn ask(&self, to: &str, what: &str, mut v: Value, wait: Duration) -> Result<Value, String> { let n = self.next.fetch_add(1, SeqCst); let (tx, rx) = channel(); self.waits.lock().unwrap().insert(n, tx); v["re"] = json!(n); let sent = self.say(to, what, v); let r = if sent { rx.recv_timeout(wait) } else { Err(RecvTimeoutError::Disconnected) }; self.waits.lock().unwrap().remove(&n);
        match r { Ok(v) if v["do"] == "no" => Err(v["why"].as_str().unwrap_or("").into()), Ok(v) => Ok(v), Err(_) => Err(SILENT.into()) } }
    /// Something came for us from a device of ours. True: it was from a phone.
    pub fn hear(&self, m: &Value) -> bool {
        if m["t"] != "phone" { return false; } let from = m["from"].as_str().unwrap_or(""); let pc = self.pcs.lock().unwrap().get(from).cloned(); if pc.is_none() && !self.all.lock().unwrap().contains_key(from) { return true; } let mine = self.mine.lock().unwrap().clone();
        let Some(v) = keys::open(&self.key, &format!("phone {from} {mine}"), m["v"].as_str().unwrap_or("")).and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { return true }; let now = self.now();
        // nothing that is old, and nothing twice
        if now.abs_diff(v["at"].as_u64().unwrap_or(0)) > 300_000 { eprintln!("astra-link: the clocks of phone and computer are too far apart"); return true; } { let mut s = self.said.lock().unwrap(); s.retain(|_, t| now.saturating_sub(*t) < 600_000); if s.insert(v["n"].as_str().unwrap_or("").into(), now).is_some() { return true; } }
        // (a computer gives what was copied there, and nothing else)
        if let Some(name) = pc { if v["do"] == "clip" { if let Some(t) = v["text"].as_str().filter(|t| !t.is_empty() && t.len() <= CLIP) { (self.tell)(json!({ "ev": "clip", "text": t, "name": name })); } } return true; }
        // (a picture of ours that it is taking)
        if let (Some(d), Some(x)) = (v["do"].as_str().filter(|d| ["far", "got", "stop"].contains(d)), v["x"].as_str()) { if let Some(w) = self.ways.lock().unwrap().get(x) { w.set(|a| match d { "far" => a.far = true, "got" => a.sure = a.sure.max(v["sum"].as_u64().unwrap_or(0)), _ => a.over = true }); } return true; }
        if let Some(w) = v["re"].as_u64().and_then(|n| self.waits.lock().unwrap().remove(&n)) { let _ = w.send(v); return true; }
        match v["do"].as_str().unwrap_or("") { "hi" => { let mut h = v.clone(); for k in ["do", "at", "n"] { h.as_object_mut().unwrap().remove(k); } if let Some(x) = self.all.lock().unwrap().get_mut(from) { *x = h; } }
            "icon" => if let (Some(p), Some(i)) = (v["pkg"].as_str(), v["png"].as_str()) { self.icons.lock().unwrap().insert(p.into(), i.into()); },
            "note" => self.want(from, &[v["pkg"].as_str().unwrap_or("")]), "notes" => { let l: Vec<&str> = v["all"].as_array().into_iter().flatten().filter_map(|n| n["pkg"].as_str()).collect(); self.want(from, &l); } _ => {} }
        let mut v = v; /* (whether it moves the pointer here only this computer says) */ if let Some(o) = v.as_object_mut() { o.remove("now"); } v["ev"] = json!("phone"); v["from"] = json!(from); (self.tell)(v); true
    }
    /// The pictures of the apps, those we do not have yet.
    fn want(&self, from: &str, l: &[&str]) { let mut p: Vec<&str> = { let h = self.icons.lock().unwrap(); l.iter().copied().filter(|p| !p.is_empty() && !h.contains_key(*p)).collect() }; p.sort(); p.dedup(); for c in p.chunks(60) { self.say(from, "icons", json!({ "pkgs": c })); } }
    /// Bytes on the line: from whom (16), x (8), the frame.
    pub fn bytes(&self, b: &[u8]) -> bool { if b.len() < 24 { return false; } match self.streams.lock().unwrap().get(&keys::hex(&b[16..24])) { Some(s) => { let _ = s.send(b[24..].to_vec()); true } None => false } }

    /// Asks for something that comes as a stream: a photo, the screen.
    pub fn stream(self: &Arc<Self>, to: &str, what: &str, v: Value, wait: Duration) -> Result<Stream, String> {
        let v = self.ask(to, what, v, wait)?; let x = v["x"].as_str().filter(|x| x.len() == 16 && x.bytes().all(|c| c.is_ascii_hexdigit())).ok_or("The phone sent an invalid response")?.to_string(); let key = keys::derive(&self.key, &format!("stream {x}")); let port = v["port"].as_u64().unwrap_or(0) as u16; let (tx, far) = channel(); self.streams.lock().unwrap().insert(x.clone(), tx);
        let at: Vec<SocketAddr> = match self.door.lock().unwrap().as_ref() { Some(d) => d(port).into_iter().collect(), None => v["addrs"].as_array().into_iter().flatten().filter_map(|a| a.as_str()?.parse::<IpAddr>().ok()).filter(|a| near(a)).map(|a| SocketAddr::new(a, port)).collect() };
        let shy = self.shy.lock().unwrap().get(to).is_some_and(|t| t.elapsed() < Duration::from_secs(120)); let hello = { let mut h = (0..8).map(|i| u8::from_str_radix(&x[i * 2..i * 2 + 2], 16).unwrap()).collect::<Vec<u8>>(); h.extend(hmac(&key, b"here")); h };
        let (tcp, up) = if shy { (None, false) } else { straight(&at.into_iter().take(8).collect::<Vec<_>>(), &hello) };
        // (where nothing goes straight, the next ones do not wait for it to fail again)
        if tcp.is_some() { self.shy.lock().unwrap().remove(to); } else { if !shy && !up { self.shy.lock().unwrap().insert(to.into(), std::time::Instant::now()); } self.say(to, "far", json!({ "x": x })); }
        Ok(Stream { direct: tcp.is_some(), x, what: v, key, n: 0, tcp, far, home: self.clone(), to: to.into(), got: 0, told: 0, over: false, bytes: 0 })
    }

    /// Brings the pictures of the phone that are not here yet into `Pictures/<its name>`. How many came.
    /// One that does not come is tried again, now and the next time, and does not hold up the others.
    pub fn photos(self: &Arc<Self>, to: &str, name: &str, pictures: &Path, state: &Path, far: &dyn Fn(usize)) -> Result<usize, String> {
        let e = |e: std::io::Error| e.to_string(); let dir = pictures.join(tidy(name)); let mut st: Value = std::fs::read(state).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({ "since": 0, "after": 0 })); let mut n = 0; let mut row = 0;
        // (those that did not come the last times)
        for p in std::mem::take(&mut st["missed"]).as_array().cloned().unwrap_or_default() { match self.photo(to, &p, &dir) { Ok(k) => { n += k as usize; far(n); } Err(No::Never(_)) => {} Err(No::Room) => return Err(ROOM.into()), Err(No::Away) => { missed(&mut st, &p, 0); } Err(No::Cut(x)) => { eprintln!("astra-link: photo: {x}"); missed(&mut st, &p, 1); } } } crate::sync::put(state, &st).map_err(e)?;
        loop { let q = || self.ask(to, "photos", json!({ "since": st["since"], "after": st["after"] }), Duration::from_secs(30)); let a = q().or_else(|x| if x == SILENT && self.back(to) { q() } else { Err(x) })?; let l = a["list"].as_array().cloned().unwrap_or_default(); if l.is_empty() { break; }
            std::fs::create_dir_all(&dir).map_err(e)?; let sign = dir.join(".phone"); if !sign.exists() { std::fs::write(&sign, "Pictures of a phone: they are not kept in the account's space.\n").map_err(e)?; }
            for p in &l { match self.photo(to, p, &dir) { Ok(k) => { row = 0; if k { n += 1; far(n); } } Err(No::Never(x)) => eprintln!("astra-link: photo: {x}"), Err(No::Room) => return Err(ROOM.into()), Err(No::Away) => return Err(SILENT.into()), Err(No::Cut(x)) => { eprintln!("astra-link: photo: {x}"); row += 1; if row == 3 { return Err(x); } missed(&mut st, p, 1); } }
                st["since"] = p["added"].clone(); st["after"] = p["id"].clone(); crate::sync::put(state, &st).map_err(e)?; }
            if a["more"] != true { break; } }
        Ok(n)
    }
    /// Waits until the phone is there again: they sleep, and go from one network to another.
    fn back(&self, to: &str) -> bool { let t = std::time::Instant::now(); loop { if self.pen.lock().unwrap().is_some() && self.all.lock().unwrap().contains_key(to) { return true; } if t.elapsed() > PATIENCE { return false; } std::thread::sleep(Duration::from_millis(250)); } }
    /// One picture. False: it was here already.
    fn photo(self: &Arc<Self>, to: &str, p: &Value, dir: &Path) -> Result<bool, No> {
        let size = p["size"].as_u64().unwrap_or(0); let f = dir.join(tidy(p["name"].as_str().unwrap_or(""))); if size == 0 || std::fs::metadata(&f).is_ok_and(|m| m.len() == size) { return Ok(false); } if room(dir).is_some_and(|r| r < size + SPARE) { return Err(No::Room); }
        let mut why = No::Away; for wait in [0u64, 500, 2000, 5000] { std::thread::sleep(Duration::from_millis(wait)); if !self.back(to) { return Err(No::Away); }
            let mut s = match self.stream(to, "photo", json!({ "id": p["id"] }), Duration::from_secs(20)) { Ok(s) => s, Err(x) if x == SILENT => { why = No::Away; continue } Err(x) => return Err(No::Never(x)) };
            let part = dir.join(format!(".{}.part", s.x)); match s.save(&part).and_then(|k| if k == s.what["size"].as_u64().unwrap_or(k) { Ok(()) } else { Err("The photo was not transferred completely".into()) }) { Err(x) => { let _ = std::fs::remove_file(&part); eprintln!("astra-link: photo {}, {}: {x} after {} bytes", p["id"], if s.direct { "straight" } else { "over the server" }, s.bytes); why = No::Cut(x); }
                Ok(()) => { let t = std::time::UNIX_EPOCH + Duration::from_secs(p["time"].as_u64().unwrap_or(0)); if let Ok(h) = std::fs::File::options().write(true).open(&part) { let _ = h.set_modified(t); } return std::fs::rename(&part, free(f)).map(|_| true).map_err(|e| No::Cut(e.to_string())); } } }
        Err(why)
    }
}

/// A picture on its way to a phone: it wants it over the server; so much has come; it does not want it any more.
#[derive(Default)]
struct Way { at: Mutex<At>, bell: std::sync::Condvar }
#[derive(Default)]
struct At { far: bool, sure: u64, over: bool }
impl Way { fn set(&self, f: impl FnOnce(&mut At)) { f(&mut self.at.lock().unwrap()); self.bell.notify_all(); } }
/// What a phone has waited for, and for how long we wait for it.
const COMES: Duration = Duration::from_secs(15);
impl Phones {
    pub fn who_is(&self) -> &Me { &self.me }
    /// The other way round: a phone of ours asked for a picture of this computer (number `ask`). It comes to us and takes
    /// it, or says that it cannot, and then it goes over the server. Returns when all of it is out.
    pub fn give(self: &Arc<Self>, to: &str, ask: &Value, f: &Path) -> Result<u64, String> {
        let e = |e: std::io::Error| e.to_string(); let gone = || "The phone did not take the picture".to_string(); let mut file = std::fs::File::open(f).map_err(e)?; let size = file.metadata().map_err(e)?.len(); let x = keys::hex(&keys::random::<8>()); let key = keys::derive(&self.key, &format!("stream {x}"));
        let l = TcpListener::bind("[::]:0").or_else(|_| TcpListener::bind("0.0.0.0:0")).map_err(e)?; l.set_nonblocking(true).map_err(e)?; let way = Arc::new(Way::default()); self.ways.lock().unwrap().insert(x.clone(), way.clone());
        let r = (|| { let head: Vec<u8> = (0..8).map(|i| u8::from_str_radix(&x[i * 2..i * 2 + 2], 16).unwrap()).collect(); let hello = [head.clone(), hmac(&key, b"here")].concat();
            if !self.say(to, "pic", json!({ "ans": ask, "x": x, "size": size, "addrs": crate::drop::mine().iter().map(|a| a.to_string()).collect::<Vec<_>>(), "port": l.local_addr().map_err(e)?.port() })) { return Err(gone()); }
            let t = std::time::Instant::now(); let mut tcp: Option<TcpStream> = None; while tcp.is_none() { { let a = way.at.lock().unwrap(); if a.over { return Err(gone()); } if a.far { break; } }
                match l.accept() { Ok((mut s, _)) => { let _ = s.set_nonblocking(false); let _ = s.set_nodelay(true); let _ = s.set_read_timeout(Some(Duration::from_secs(3))); let _ = s.set_write_timeout(Some(Duration::from_secs(30))); let mut b = [0; 40]; if s.read_exact(&mut b).is_ok() && b.iter().zip(&hello).fold(0, |n, (a, b)| n | (a ^ b)) == 0 { tcp = Some(s); } } Err(_) => { if t.elapsed() > COMES { return Err(gone()); } std::thread::sleep(Duration::from_millis(20)); } } }
            let (mut n, mut sent, mut all) = (0u64, 0u64, 0u64); let mut b = vec![0; 256 << 10];
            loop { let mut k = 0; while k < b.len() { let r = file.read(&mut b[k..]).map_err(e)?; if r == 0 { break; } k += r; } let end = k == 0; let mut p = [0; 12]; p[..4].copy_from_slice(&(if end { 9u32 } else { 0 }).to_be_bytes()); p[4..].copy_from_slice(&n.to_be_bytes()); n += 1; all += k as u64; let c = keys::seal_raw(&key, &p, "stream", &b[..k]);
                if let Some(s) = &mut tcp { s.write_all(&[&(c.len() as u32).to_be_bytes()[..], &c].concat()).map_err(e)?; }
                else { let mut a = way.at.lock().unwrap(); while !a.over && sent.saturating_sub(a.sure) > 1 << 20 { let (g, late) = way.bell.wait_timeout(a, Duration::from_secs(60)).unwrap(); a = g; if late.timed_out() { return Err(gone()); } } if a.over { return Err(gone()); } drop(a); let Some(pen) = self.pen.lock().unwrap().clone() else { return Err(gone()) }; if !pen.bytes(&[to.as_bytes(), &head, &c].concat()) { return Err(gone()); } sent += c.len() as u64 - 12; }
                if end { return Ok(all); } } })();
        self.ways.lock().unwrap().remove(&x); r
    }
}
const SILENT: &str = "The phone is not responding";
const ROOM: &str = "There is too little room on this computer for the photos of the phone";
const PATIENCE: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 45 });
/// Why a picture did not come: the phone will not give it, it was cut, the phone is away, the disk is full.
enum No { Never(String), Cut(String), Away, Room }
/// It is asked for again the next times, five at most.
fn missed(st: &mut Value, p: &Value, more: u64) { let mut p = p.clone(); let k = p["tries"].as_u64().unwrap_or(0) + more; if k > 5 { return; } p["tries"] = json!(k); if !st["missed"].is_array() { st["missed"] = json!([]); } let l = st["missed"].as_array_mut().unwrap(); if l.len() < 500 { l.push(p); } }
/// The way to a phone in the same house. It has several addresses, and all are tried at once; it takes
/// one of the lines and closes the others, so the one that counts is the one on which it speaks.
/// Also: whether one was open at all.
fn straight(at: &[SocketAddr], hello: &[u8]) -> (Option<TcpStream>, bool) {
    let (tt, tr) = channel(); for a in at.iter().copied() { let (tt, hello) = (tt.clone(), hello.to_vec()); std::thread::spawn(move || { let Ok(mut s) = TcpStream::connect_timeout(&a, Duration::from_millis(1400)) else { return }; let _ = s.set_nodelay(true); let _ = s.set_read_timeout(Some(Duration::from_secs(20))); if s.write_all(&hello).is_ok() { let _ = tt.send(None); if s.peek(&mut [0]).is_ok_and(|n| n > 0) { let _ = tt.send(Some(s)); } } }); } drop(tt);
    let t = std::time::Instant::now(); let mut up = false; loop { let most = Duration::from_millis(if up { 20_000 } else { 1500 }); match tr.recv_timeout(most.saturating_sub(t.elapsed())) { Ok(None) => up = true, Ok(Some(s)) => return (Some(s), true), Err(_) => return (None, up) } }
}
/// Connects to all at once and keeps the first; the others are closed before anything was said on them.
pub(crate) fn reach(at: Vec<SocketAddr>) -> Option<TcpStream> { let (tx, rx) = channel(); for a in at { let tx = tx.clone(); std::thread::spawn(move || if let Ok(s) = TcpStream::connect_timeout(&a, Duration::from_millis(1400)) { let _ = tx.send(s); }); } drop(tx); rx.recv_timeout(Duration::from_millis(1500)).ok() }
/// Only addresses of the house's own network: nobody sends us elsewhere.
pub(crate) fn near(a: &IpAddr) -> bool { match a { IpAddr::V4(a) => a.is_private() || a.is_link_local() || (a.octets()[0] == 100 && a.octets()[1] & 0xc0 == 64), IpAddr::V6(a) => !a.is_loopback() && !a.is_multicast() && !a.is_unspecified() } }
pub(crate) fn tidy(s: &str) -> String { let s: String = s.chars().map(|c| if c == '/' || c.is_control() { '_' } else { c }).collect(); let s = s.trim().trim_start_matches('.'); if s.is_empty() { "Phone".into() } else { s.chars().take(120).collect() } }
pub(crate) fn free(p: PathBuf) -> PathBuf { if !p.exists() { return p; } let s = p.file_stem().unwrap_or_default().to_string_lossy().into_owned(); let x = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default(); (2..).map(|i| p.with_file_name(format!("{s} {i}{x}"))).find(|p| !p.exists()).unwrap() }

impl Stream {
    /// The next frame; None: that was all, or the phone is gone (then `whole` is false).
    pub fn next(&mut self) -> Option<Frame> { if self.over { return None; }
        let b = if let Some(t) = &mut self.tcp { let mut n = [0; 4]; t.read_exact(&mut n).ok()?; let n = u32::from_be_bytes(n) as usize; if !(28..=8 << 20).contains(&n) { return None; } let mut b = vec![0; n]; t.read_exact(&mut b).ok()?; b } else { self.far.recv_timeout(Duration::from_secs(20)).ok()? }; if b.len() < 28 { return None; }
        let f = u32::from_be_bytes(b[..4].try_into().unwrap()); if u64::from_be_bytes(b[4..12].try_into().unwrap()) != self.n { return None; } self.n += 1; let m = keys::open_raw(&self.key, "stream", &b)?; self.bytes += m.len() as u64;
        if self.tcp.is_none() { self.got += b.len() as u64 - 12; if self.got - self.told > 256 << 10 { self.told = self.got; /* (`n` is what makes each word different; phones before 1.7 look there for how much came, too) */ let odd = u16::from_be_bytes(keys::random()) as u64; self.home.say(&self.to, "got", json!({ "x": self.x, "sum": self.got, "n": self.got + odd })); } } if f == 9 { self.over = true; return None; } Some((f, m)) }
    pub fn whole(&self) -> bool { self.over }
    pub fn save(&mut self, to: &Path) -> Result<u64, String> { let mut f = std::io::BufWriter::new(std::fs::File::create(to).map_err(|e| e.to_string())?); let mut n = 0; while let Some((k, b)) = self.next() { if k == 0 { f.write_all(&b).map_err(|e| e.to_string())?; n += b.len() as u64; } } f.flush().map_err(|e| e.to_string())?; if self.over { Ok(n) } else { Err("The connection to the phone was lost".into()) } }
}
impl Drop for Stream { fn drop(&mut self) { self.home.streams.lock().unwrap().remove(&self.x); if !self.over { self.home.say(&self.to, "stop", json!({ "x": self.x })); } } }

#[cfg(test)]
mod tests { use super::*;
    fn me() -> Me { Me { called: "".into(), base: "".into(), token: "".into(), key: keys::b64(&[7; 32]), id: "p".into(), name: "".into(), mail: "".into(), device: "".into() } }
    #[test] fn names() { assert_eq!(tidy("../a/b.jpg"), "._a_b.jpg".trim_start_matches('.')); assert_eq!(tidy(""), "Phone"); assert!(near(&"192.168.1.4".parse().unwrap()) && !near(&"8.8.8.8".parse().unwrap()) && !near(&"127.0.0.1".parse().unwrap())); }
    /// A phone with several addresses: it takes one line and closes the others. Whichever it takes, it is the one we hear.
    #[test] fn the_line_on_which_the_phone_speaks() { for keep in 0..3 { let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); let a = l.local_addr().unwrap(); let t = std::thread::spawn(move || { let mut c: Vec<TcpStream> = (0..3).map(|_| { let mut c = l.accept().unwrap().0; let mut b = [0; 5]; c.read_exact(&mut b).unwrap(); assert_eq!(&b, b"hello"); c }).collect(); drop(l); let mut c = c.swap_remove(keep); std::thread::sleep(Duration::from_millis(60)); c.write_all(b"photo").unwrap(); });
        let (s, up) = straight(&[a, a, a], b"hello"); let mut b = String::new(); assert!(up); s.unwrap().read_to_string(&mut b).unwrap(); assert_eq!(b, "photo"); t.join().unwrap(); } }
    #[test] fn nobody_is_there() { let a = { let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); l.local_addr().unwrap() }; let (s, up) = straight(&[a, a], b"hello"); assert!(s.is_none() && !up); assert!(reach(vec![a]).is_none()); assert!(!straight(&[], b"").1); }
    #[test] fn a_missed_photo_is_asked_for_again() { let mut st = json!({ "since": 1 }); let p = json!({ "id": 4 }); missed(&mut st, &p, 1); assert_eq!(st["missed"][0]["tries"], 1); for _ in 0..9 { let q = std::mem::take(&mut st["missed"]); for p in q.as_array().unwrap() { missed(&mut st, p, 1); } if st["missed"].is_null() { break; } } assert!(st["missed"].is_null()); missed(&mut st, &p, 0); assert_eq!(st["missed"][0]["tries"], 0); }
    #[test] fn a_wrong_clock_does_no_harm() { let heard = Arc::new(Mutex::new(vec![])); let h = heard.clone(); let p = Phones::new(&me(), Box::new(move |v| h.lock().unwrap().push(v["do"].as_str().unwrap_or("").to_string()))); let there = ms() + 7_200_000; p.who(&json!({ "me": "PC", "now": there, "all": [{ "id": "PH", "kind": "phone", "name": "x" }] })); assert_eq!(*heard.lock().unwrap(), ["there"]);
        let say = |at: u64| json!({ "t": "phone", "from": "PH", "v": keys::close(&p.key, "phone PH PC", json!({ "do": "call", "at": at, "n": at.to_string() }).to_string().as_bytes()) }); p.hear(&say(there)); assert_eq!(heard.lock().unwrap().len(), 2); p.hear(&say(ms())); assert_eq!(heard.lock().unwrap().len(), 2); }
    #[test] fn nothing_twice_and_nothing_old() { let heard = Arc::new(Mutex::new(0)); let h = heard.clone(); let p = Phones::new(&me(), Box::new(move |v| if v["do"] == "call" { *h.lock().unwrap() += 1 })); p.who(&json!({ "me": "PC", "all": [{ "id": "PH", "kind": "phone", "name": "x" }] }));
        let say = |at: u64, from: &str, to: &str| json!({ "t": "phone", "from": "PH", "v": keys::close(&p.key, &format!("phone {from} {to}"), json!({ "do": "call", "at": at, "n": "1" }).to_string().as_bytes()) }); let m = say(ms(), "PH", "PC"); assert!(p.hear(&m)); assert_eq!(*heard.lock().unwrap(), 1); p.hear(&m); p.hear(&say(ms() - 400_000, "PH", "PC")); p.hear(&say(ms(), "PC", "PH")); assert_eq!(*heard.lock().unwrap(), 1); }
}
