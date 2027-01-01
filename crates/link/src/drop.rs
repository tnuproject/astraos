//! PetalDrop from the computer: docs/petal.md. One `Petal` for each line: the
//! one of the person's own devices, and the one of everybody around.
use crate::{keys::{self, Key}, net::Pen, phone::{hmac, near, reach, tidy, free, Door}};
use p256::elliptic_curve::sec1::ToEncodedPoint;
use serde_json::{json, Value};
use sha2::Digest;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

const PIECE: usize = 65536;
/// So much may be on its way without being confirmed.
const WAY: u64 = 4 << 20;
type Tell = Arc<dyn Fn(Value) + Send + Sync>;

/// A pair of keys, made for one line.
pub struct Pair { secret: p256::SecretKey, pub open: String }
impl Pair {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Pair { loop { if let Ok(s) = p256::SecretKey::from_slice(&keys::random::<32>()) { let open = keys::b64(s.public_key().to_encoded_point(false).as_bytes()); return Pair { secret: s, open }; } } }
    fn shared(&self, other: &str) -> Option<Vec<u8>> { let p = p256::PublicKey::from_sec1_bytes(&keys::unb64(other)?).ok()?; Some(p256::ecdh::diffie_hellman(self.secret.to_nonzero_scalar(), p.as_affine()).raw_secret_bytes().to_vec()) }
    /// For somebody of whom only the open half is known (a page, once).
    pub fn close_for(&self, other: &str, label: &str, m: &[u8]) -> Option<String> { Some(keys::close(&keys::derive(&self.shared(other)?, label), label, m)) }
    pub fn open_from(&self, other: &str, label: &str, m: &str) -> Option<Vec<u8>> { keys::open(&keys::derive(&self.shared(other)?, label), label, m) }
    /// The key for one drop, from A to B.
    fn key(&self, x: &str, a: &str, b: &str, other: &str) -> Option<Key> { Some(keys::derive(&self.shared(other)?, &format!("petal {x} {a} {b}"))) }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Peer { pub id: String, pub name: String, pub kind: String, pub key: String }
#[derive(Clone, Debug)]
pub struct Thing { pub name: String, pub size: u64, pub kind: String, from: PathBuf }
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Debug)]
enum Go { Ring, Asked, Moving, Done, No, Stop, Away, Bad }
impl Go { fn over(self) -> bool { self >= Go::Done } fn word(self) -> &'static str { ["ring", "asked", "moving", "done", "no", "stop", "away", "bad"][self as usize] } }

struct St { go: Go, a: Vec<u8>, b: Vec<u8>, digits: String, n: u64, sure: u64, began: Option<Instant>, f: usize, i: u64, here: u64, into: Option<(BufWriter<File>, PathBuf, PathBuf)>, got: Vec<PathBuf>, shown: Option<Instant>, direct: bool, trust: bool }
struct One { x: String, who: Peer, mine: bool, k: Key, hide: String, things: Vec<Thing>, text: String, size: u64, st: Mutex<St>, bell: Condvar }
pub struct Petal { own: Option<Key>, pub pair: Pair, to: PathBuf, tell: Tell, pen: Mutex<Option<Pen>>, all: Mutex<Vec<Peer>>, drops: Mutex<HashMap<String, Arc<One>>>, pub door: Mutex<Option<Door>> }

fn sha(l: &[&[u8]]) -> Vec<u8> { let mut h = sha2::Sha256::new(); for b in l { h.update(b); } h.finalize().to_vec() }
fn spot(f: u32, i: u64) -> [u8; 12] { let mut n = [0; 12]; n[..4].copy_from_slice(&f.to_be_bytes()); n[4..].copy_from_slice(&i.to_be_bytes()); n }
fn unhex(x: &str) -> [u8; 8] { let mut o = [0; 8]; for (i, b) in o.iter_mut().enumerate() { *b = u8::from_str_radix(x.get(i * 2..i * 2 + 2).unwrap_or("0"), 16).unwrap_or(0); } o }
fn plain(t: &str) -> String { if t.split('/').count() == 2 && t.bytes().all(|c| c.is_ascii_alphanumeric() || b"/.+-_".contains(&c)) && t.len() < 100 { t.into() } else { "application/octet-stream".into() } }
/// Under which addresses this computer is in the house: of the ways out.
pub(crate) fn mine() -> Vec<IpAddr> { [("0.0.0.0:0", "192.0.2.1:9"), ("[::]:0", "[2001:db8::1]:9")].iter().filter_map(|(a, b)| { let s = UdpSocket::bind(a).ok()?; s.connect(b).ok()?; Some(s.local_addr().ok()?.ip()) }).filter(|a| !a.is_unspecified() && !a.is_loopback()).collect() }
/// Kind of a file by its ending, as far as the other side has use for it.
pub fn kind(p: &Path) -> String { match p.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref().unwrap_or("") { "jpg" | "jpeg" => "image/jpeg", "png" => "image/png", "gif" => "image/gif", "webp" => "image/webp", "heic" => "image/heic", "svg" => "image/svg+xml", "mp4" | "m4v" => "video/mp4", "mov" => "video/quicktime", "webm" => "video/webm", "mkv" => "video/x-matroska", "mp3" => "audio/mpeg", "m4a" => "audio/mp4", "ogg" | "opus" => "audio/ogg", "flac" => "audio/flac", "wav" => "audio/wav", "pdf" => "application/pdf", "txt" | "md" => "text/plain", "html" => "text/html", "zip" => "application/zip", "vcf" => "text/vcard", "ics" => "text/calendar", "apk" => "application/vnd.android.package-archive", _ => "application/octet-stream" }.into() }

impl Petal {
    /// `own`: the key of the account, if these are the person's own devices.
    pub fn new(own: Option<Key>, to: PathBuf, tell: Tell) -> Arc<Petal> { Arc::new(Petal { own: own.map(|k| keys::derive(&k, "astra petal")), pair: Pair::new(), to, tell, pen: Default::default(), all: Default::default(), drops: Default::default(), door: Default::default() }) }
    pub fn line(&self, p: Option<Pen>) { let away = p.is_none(); *self.pen.lock().unwrap() = p; if away { self.all.lock().unwrap().clear(); let l: Vec<_> = self.drops.lock().unwrap().values().cloned().collect(); for d in l { self.end(&d, Go::Away); } self.told(); } }
    pub fn who(&self, v: &Value) {
        let l: Vec<Peer> = v["all"].as_array().into_iter().flatten().map(|p| { let s = |k: &str| p[k].as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(200).collect::<String>(); Peer { id: s("id"), name: s("name"), kind: s("kind"), key: s("key") } }).filter(|p| p.id.len() == 16).collect();
        let gone: Vec<_> = self.drops.lock().unwrap().values().filter(|d| !l.iter().any(|p| p.id == d.who.id)).cloned().collect(); *self.all.lock().unwrap() = l; for d in gone { self.end(&d, Go::Away); } self.told();
    }
    /// Those something can be sent to.
    pub fn list(&self) -> Vec<Value> { self.all.lock().unwrap().iter().filter(|p| !p.key.is_empty()).map(|p| json!({ "id": p.id, "name": p.name, "kind": p.kind, "own": self.own.is_some() })).collect() }
    fn told(&self) { (self.tell)(json!({ "ev": "petal", "do": "who" })); }
    fn say(&self, to: &str, mut v: Value) -> bool { v["to"] = json!(to); self.pen.lock().unwrap().as_ref().is_some_and(|p| p.json(&v)) }
    fn one(&self, x: &str) -> Option<Arc<One>> { self.drops.lock().unwrap().get(x).cloned() }
    pub fn has(&self, x: &str) -> bool { self.drops.lock().unwrap().contains_key(x) }
    fn sign(&self, x: &str, a: &str, b: &str) -> Option<String> { self.own.map(|k| keys::b64(&hmac(&k, format!("{x} {a} {b}").as_bytes()))) }

    fn show(&self, d: &One) { let v = { let mut s = d.st.lock().unwrap(); s.shown = Some(Instant::now()); let far = if d.mine { s.sure } else { s.n }; let secs = s.began.map_or(0.0, |b| b.elapsed().as_secs_f64());
        json!({ "ev": "petal", "do": "drop", "x": d.x, "who": { "id": d.who.id, "name": d.who.name, "kind": d.who.kind }, "own": self.own.is_some(), "mine": d.mine, "go": s.go.word(), "files": d.things.iter().map(|t| json!({ "name": t.name, "size": t.size, "type": t.kind })).collect::<Vec<_>>(), "text": d.text, "digits": s.digits, "size": d.size, "at": far, "rate": if secs > 0.5 { (far as f64 / secs) as u64 } else { 0 }, "got": s.got, "direct": s.direct, "trust": s.trust }) }; (self.tell)(v); }
    fn end(&self, d: &One, g: Go) { { let mut s = d.st.lock().unwrap(); if s.go.over() { return; } s.go = g; if let Some((_, p, _)) = s.into.take() { let _ = std::fs::remove_file(p); } if g == Go::Done && d.mine { s.sure = d.size; } } d.bell.notify_all(); self.drops.lock().unwrap().remove(&d.x); self.show(d); }
    /// Both sides see this number: it is another one if somebody is in between.
    fn number(&self, d: &One, s: &mut St) { let me = self.pair.open.as_str(); let (p, q) = if d.mine { (me, d.who.key.as_str()) } else { (d.who.key.as_str(), me) }; let h = sha(&[b"petal number", p.as_bytes(), q.as_bytes(), &s.a, &s.b]); s.digits = format!("{:04}", u32::from_be_bytes(h[..4].try_into().unwrap()) % 10000); }
    fn make(&self, x: &str, who: Peer, mine: bool, k: Key, hide: String, things: Vec<Thing>, text: String) -> Arc<One> { let size = things.iter().map(|t| t.size).sum(); let d = Arc::new(One { x: x.into(), who, mine, k, hide, things, text, size, bell: Condvar::new(), st: Mutex::new(St { go: Go::Ring, a: vec![], b: vec![], digits: String::new(), n: 0, sure: 0, began: None, f: 0, i: 0, here: 0, into: None, got: vec![], shown: None, direct: false, trust: false }) }); self.drops.lock().unwrap().insert(x.into(), d.clone()); d }

    /// Sends files, or words. The name of the drop.
    pub fn send(self: &Arc<Self>, to: &str, files: &[PathBuf], text: &str) -> Result<String, String> {
        let who = self.all.lock().unwrap().iter().find(|p| p.id == to).cloned().ok_or("This device is no longer available")?; let mut things = vec![]; for f in files { gather(f, "", &mut things)?; } if things.is_empty() && text.is_empty() { return Err("There is nothing in it".into()); } if things.len() > 2000 { return Err("These are too many files at once: put them into an archive".into()); }
        let x = keys::hex(&keys::random::<8>()); let me = self.pair.open.clone(); let k = self.pair.key(&x, &me, &who.key, &who.key).ok_or("This device cannot be sent to")?; let what = json!({ "text": text, "files": things.iter().map(|t| json!({ "name": t.name, "size": t.size, "type": t.kind })).collect::<Vec<_>>() }); let a = keys::random::<16>().to_vec();
        let mut v = json!({ "t": "offer", "x": x, "hide": keys::b64(&sha(&[&a])), "what": keys::close(&k, "what", what.to_string().as_bytes()) }); if let Some(s) = self.sign(&x, &me, &who.key) { v["sign"] = json!(s); } let d = self.make(&x, who, true, k, String::new(), things, text.into()); d.st.lock().unwrap().a = a; self.show(&d); if !self.say(to, v) { self.end(&d, Go::Away); } Ok(x)
    }
    pub fn yes(self: &Arc<Self>, x: &str) {
        let Some(d) = self.one(x) else { return }; { let mut s = d.st.lock().unwrap(); if d.mine || s.go != Go::Asked { return; } s.go = Go::Moving; s.began = Some(Instant::now()); } let mut v = json!({ "t": "yes", "x": x });
        // (in the same house it goes from one to the other, and not over the server)
        if d.size > 0 { if let Ok(l) = TcpListener::bind("[::]:0").or_else(|_| TcpListener::bind("0.0.0.0:0")) { if let Ok(a) = l.local_addr() { v["near"] = json!(keys::close(&d.k, "near", json!({ "addrs": mine().iter().map(|a| a.to_string()).collect::<Vec<_>>(), "port": a.port() }).to_string().as_bytes())); let (me, d) = (self.clone(), d.clone()); std::thread::spawn(move || me.door_open(&d, l)); } } }
        self.show(&d); self.say(&d.who.id, v); self.next(&d);
    }
    /// Without asking anybody: this computer takes nothing now.
    pub fn refuse(&self, v: &Value) { if let (Some(to), Some(x)) = (v["from"].as_str(), v["x"].as_str()) { self.say(to, json!({ "t": "no", "x": x })); } }
    pub fn no(&self, x: &str) { if let Some(d) = self.one(x) { self.say(&d.who.id, json!({ "t": "no", "x": x })); self.end(&d, Go::No); } }
    pub fn stop(&self, x: &str) { if let Some(d) = self.one(x) { self.say(&d.who.id, json!({ "t": "stop", "x": x })); self.end(&d, Go::Stop); } }
    fn bad(&self, d: &One, why: &str) { eprintln!("astra-link: petal: {why}"); self.say(&d.who.id, json!({ "t": "stop", "x": d.x })); self.end(d, Go::Bad); }

    /// What comes on the line. True: it was about a drop.
    pub fn hear(self: &Arc<Self>, v: &Value) -> bool {
        let s = |k: &str| v[k].as_str().unwrap_or(""); let from = s("from"); let x = s("x");
        match s("t") {
            "away" => { let l: Vec<_> = self.drops.lock().unwrap().values().filter(|d| d.who.id == s("who")).cloned().collect(); for d in l { self.end(&d, Go::Away); } }
            "offer" => { if let Some(d) = self.offered(from, x, v) { self.say(from, json!({ "t": "ring", "x": x, "n": keys::b64(&d.st.lock().unwrap().b) })); } }
            t @ ("ring" | "say" | "yes" | "no" | "got" | "done" | "stop" | "rtc") => { let Some(d) = self.one(x).filter(|d| d.who.id == from) else { return true }; match (t, d.mine) {
                ("stop", _) => self.end(&d, Go::Stop), ("no", true) => self.end(&d, Go::No), ("done", true) => self.end(&d, Go::Done),
                ("ring", true) => { let a = { let mut st = d.st.lock().unwrap(); if !st.b.is_empty() { return true; } st.b = keys::unb64(s("n")).unwrap_or_default(); self.number(&d, &mut st); st.go = Go::Asked; keys::b64(&st.a) }; self.say(from, json!({ "t": "say", "x": x, "n": a })); self.show(&d); }
                ("say", false) => { let ok = { let mut st = d.st.lock().unwrap(); if !st.a.is_empty() { return true; } st.a = keys::unb64(s("n")).unwrap_or_default(); if keys::b64(&sha(&[&st.a])) == d.hide { self.number(&d, &mut st); st.go = Go::Asked; true } else { false } }; if !ok { self.bad(&d, "the number was changed on the way"); } else { let t = d.st.lock().unwrap().trust; if t { self.yes(x); } else { self.show(&d); } } }
                ("yes", true) => { { let mut st = d.st.lock().unwrap(); if st.go != Go::Asked { return true; } st.go = Go::Moving; st.began = Some(Instant::now()); } self.show(&d); let at = keys::open(&d.k, "near", s("near")).and_then(|b| serde_json::from_slice::<Value>(&b).ok()).unwrap_or(Value::Null); let me = self.clone(); std::thread::spawn(move || if let Err(e) = me.push(&d, &at) { if !d.st.lock().unwrap().go.over() { me.bad(&d, &e); } }); }
                ("got", true) => { let far = { let mut st = d.st.lock().unwrap(); st.sure = st.sure.max(v["n"].as_u64().unwrap_or(0)).min(d.size); st.shown.is_none_or(|t| t.elapsed() > Duration::from_millis(120)) }; d.bell.notify_all(); if far { self.show(&d); } }
                _ => {} } }
            _ => return false,
        } true
    }
    fn offered(&self, from: &str, x: &str, v: &Value) -> Option<Arc<One>> {
        let who = self.all.lock().unwrap().iter().find(|p| p.id == from).cloned()?; if x.len() != 16 || !x.bytes().all(|c| c.is_ascii_hexdigit()) || self.has(x) || self.drops.lock().unwrap().values().filter(|d| d.who.id == from).count() > 3 { return None; }
        let me = &self.pair.open; let k = self.pair.key(x, &who.key, me, &who.key)?; let w: Value = serde_json::from_slice(&keys::open(&k, "what", v["what"].as_str()?)?).ok()?;
        let things: Vec<Thing> = w["files"].as_array().into_iter().flatten().take(2000).map(|f| Thing { name: tidy(f["name"].as_str().unwrap_or("")), size: f["size"].as_u64().unwrap_or(0).min(1 << 50), kind: plain(f["type"].as_str().unwrap_or("")), from: PathBuf::new() }).collect(); let text: String = w["text"].as_str().unwrap_or("").chars().take(200_000).collect(); if things.is_empty() && text.is_empty() { return None; }
        // (signed with the key of the account, which the server does not have: it is really one's own device)
        let trust = self.sign(x, &who.key, me).is_some_and(|s| Some(s.as_str()) == v["sign"].as_str()); let d = self.make(x, who, false, k, v["hide"].as_str()?.into(), things, text); { let mut s = d.st.lock().unwrap(); s.b = keys::random::<16>().to_vec(); s.trust = trust; } Some(d)
    }

    // -- coming in: the pieces come in order
    fn next(&self, d: &One) {
        let r = (|| -> Result<bool, String> { let e = |e: std::io::Error| e.to_string(); let mut s = d.st.lock().unwrap(); if s.go != Go::Moving { return Ok(false); }
            while let Some(t) = d.things.get(s.f) {
                if s.into.is_none() { std::fs::create_dir_all(&self.to).map_err(e)?; let part = self.to.join(format!(".{}-{}.part", d.x, s.f)); s.into = Some((BufWriter::with_capacity(1 << 18, File::create(&part).map_err(e)?), part, self.to.join(&t.name))); } if s.here < t.size { return Ok(false); }
                let (mut w, part, goal) = s.into.take().unwrap(); w.flush().map_err(e)?; let goal = free(goal); std::fs::rename(&part, &goal).map_err(e)?; s.got.push(goal); s.here = 0; s.i = 0; s.f += 1; } Ok(true) })();
        match r { Ok(true) => { self.say(&d.who.id, json!({ "t": "done", "x": d.x })); self.end(d, Go::Done); } Ok(false) => {} Err(e) => self.bad(d, &e) }
    }
    /// f, i, sealed.
    fn piece(&self, d: &One, b: &[u8]) { let r = { let mut s = d.st.lock().unwrap(); if d.mine || s.go != Go::Moving || b.len() < 28 { return; } (|| { let (f, i) = (u32::from_be_bytes(b[..4].try_into().unwrap()), u64::from_be_bytes(b[4..12].try_into().unwrap())); if f as usize != s.f || i != s.i { return Err("a piece is missing".to_string()); } let m = keys::open_raw(&d.k, "file", b).ok_or("a piece was changed on the way")?; s.i += 1; s.here += m.len() as u64; s.n += m.len() as u64; if s.here > d.things[s.f].size { return Err("there is more than was said".into()); }
            s.into.as_mut().ok_or("no file")?.0.write_all(&m).map_err(|e| e.to_string())?; let full = s.here == d.things[s.f].size; Ok((full, (s.n - s.sure >= 1 << 20).then(|| { s.sure = s.n; s.n }), s.shown.is_none_or(|t| t.elapsed() > Duration::from_millis(120)))) })() };
        match r { Ok((full, got, show)) => { if let Some(n) = got { self.say(&d.who.id, json!({ "t": "got", "x": d.x, "n": n })); } if show { self.show(d); } if full { self.next(d); } } Err(e) => self.bad(d, &e) } }
    /// Bytes on the line: from whom (16), x (8), the frame.
    pub fn take(&self, b: &[u8]) -> bool { if b.len() < 52 { return false; } let Some(d) = self.one(&keys::hex(&b[16..24])) else { return false }; if b[..16] == *d.who.id.as_bytes() { self.piece(&d, &b[24..]); } true }
    /// The other one comes by itself, over the house's network.
    fn door_open(&self, d: &One, l: TcpListener) { let _ = l.set_nonblocking(true); let end = Instant::now() + Duration::from_secs(15); let over = || d.st.lock().unwrap().go.over(); let hello = { let mut h = unhex(&d.x).to_vec(); h.extend(hmac(&d.k, b"here")); h };
        // (an older one says so on several lines, and speaks on one of them)
        let mut had: Vec<TcpStream> = vec![]; let mut c = loop { if over() || Instant::now() > end { return; } if let Some(i) = had.iter().position(|c| { let _ = c.set_nonblocking(true); let r = c.peek(&mut [0]).is_ok_and(|n| n > 0); let _ = c.set_nonblocking(false); r }) { break had.swap_remove(i); }
            match l.accept() { Ok((mut c, a)) => { let _ = c.set_nonblocking(false); let _ = c.set_read_timeout(Some(Duration::from_secs(3))); let mut b = [0; 40]; if c.read_exact(&mut b).is_ok() && b[..] == hello[..] { had.push(c); } else { eprintln!("astra-link: petal: a stranger at the door: {a}"); } } Err(_) => std::thread::sleep(Duration::from_millis(10)) } }; drop(had); drop(l);
        d.st.lock().unwrap().direct = true; let _ = c.set_read_timeout(Some(Duration::from_secs(30))); let mut b = vec![]; while !over() { let mut n = [0; 4]; if c.read_exact(&mut n).is_err() { break; } let n = u32::from_be_bytes(n) as usize; if !(28..=PIECE + 28).contains(&n) { break; } b.resize(n, 0); if c.read_exact(&mut b).is_err() { break; } self.piece(d, &b); }
        if !over() { self.bad(d, "the line was cut"); } }

    // -- going out
    fn push(&self, d: &One, at: &Value) -> Result<(), String> {
        let e = |e: std::io::Error| e.to_string(); let port = at["port"].as_u64().unwrap_or(0) as u16; let l: Vec<SocketAddr> = if port == 0 || std::env::var_os("ASTRA_FAR").is_some() { vec![] } else { match self.door.lock().unwrap().as_ref() { Some(f) => f(port).into_iter().collect(), None => at["addrs"].as_array().into_iter().flatten().filter_map(|a| a.as_str()?.parse::<IpAddr>().ok()).filter(near).map(|a| SocketAddr::new(a, port)).take(8).collect() } };
        // (only the line that is kept says who it is: the other side takes the first that does)
        let mut tcp = reach(l).and_then(|mut s| { let _ = s.set_nodelay(true); let _ = s.set_write_timeout(Some(Duration::from_secs(30))); let mut hello = unhex(&d.x).to_vec(); hello.extend(hmac(&d.k, b"here")); s.write_all(&hello).ok().map(|_| s) }); d.st.lock().unwrap().direct = tcp.is_some();
        let mut head = d.who.id.as_bytes().to_vec(); head.extend(unhex(&d.x)); let mut b = vec![0; PIECE];
        for (f, t) in d.things.iter().enumerate() { if t.size == 0 { continue; } let mut r = BufReader::with_capacity(1 << 20, File::open(&t.from).map_err(e)?); let mut left = t.size; let mut i = 0;
            while left > 0 { let k = left.min(PIECE as u64) as usize; r.read_exact(&mut b[..k]).map_err(|_| format!("{} has changed meanwhile", t.name))?;
                { let mut s = d.st.lock().unwrap(); while !s.go.over() && tcp.is_none() && s.n - s.sure > WAY { s = d.bell.wait_timeout(s, Duration::from_millis(500)).unwrap().0; } if s.go.over() { return Ok(()); } s.n += k as u64; }
                let n = spot(f as u32, i); let m = keys::seal_raw(&d.k, &n, "file", &b[..k]); if let Some(c) = &mut tcp { let mut o = ((m.len()) as u32).to_be_bytes().to_vec(); o.extend(m); c.write_all(&o).map_err(e)?; } else { let mut o = head.clone(); o.extend(m); if !self.pen.lock().unwrap().clone().is_some_and(|p| p.bytes(&o)) { return Err("the line is gone".into()); } } left -= k as u64; i += 1; } }
        // (the other side says when all of it is there)
        let mut s = d.st.lock().unwrap(); let t = Instant::now(); while !s.go.over() && t.elapsed() < Duration::from_secs(60) { s = d.bell.wait_timeout(s, Duration::from_secs(1)).unwrap().0; } Ok(())
    }
}
/// The files of a folder come one by one, with the folder in their name.
fn gather(p: &Path, before: &str, to: &mut Vec<Thing>) -> Result<(), String> {
    let e = |x: std::io::Error| format!("{}: {x}", p.display()); let m = std::fs::metadata(p).map_err(e)?; let n = p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned()); if m.is_dir() { if to.len() > 2000 { return Ok(()); } let mut l: Vec<PathBuf> = std::fs::read_dir(p).map_err(e)?.flatten().map(|x| x.path()).filter(|x| !x.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) && !x.is_symlink()).collect(); l.sort(); for x in l { gather(&x, &format!("{before}{n} - "), to)?; } } else if m.is_file() { to.push(Thing { name: format!("{before}{n}"), size: m.len(), kind: kind(p), from: p.into() }); } Ok(())
}

#[cfg(test)]
mod tests { use super::*;
    #[test] fn both_have_the_same_key() { let (a, b) = (Pair::new(), Pair::new()); assert_eq!(a.key("0011223344556677", &a.open, &b.open, &b.open), b.key("0011223344556677", &a.open, &b.open, &a.open)); assert!(a.shared("AAAA").is_none()); }
    #[test] fn kinds() { assert_eq!(plain("image/png"), "image/png"); assert_eq!(plain("a b/<c>"), "application/octet-stream"); assert_eq!(unhex("00ff102030405060"), [0, 255, 16, 32, 48, 64, 80, 96]); }
}
