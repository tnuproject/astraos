//! astra-link: runs beside the desktop as the person, keeps what is here and
//! what the account has the same, and stays in touch with the other devices.
//!
//! The desktop talks to it over `$XDG_RUNTIME_DIR/astra-link.sock`, a line of
//! JSON each way: {id, do, with} → {id, ok, with}. On its own it says {ev, …}.
use link::{chat::Chat, lines::Lines, net::Msg as M, site::Me, sync::{Engine, Places, KINDS}};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::{mpsc::{channel, RecvTimeoutError, Sender}, Arc, Mutex};
use std::time::{Duration, Instant};

enum Msg { Do(usize, u64, String, Value), Look(Option<String>), Gone(usize) }
struct Hub { ears: Mutex<Vec<(usize, UnixStream)>>, state: Mutex<Value>, live: std::sync::atomic::AtomicU64 }
impl Hub {
    fn say(&self, v: &Value) { let l = format!("{v}\n"); self.ears.lock().unwrap().retain_mut(|e| e.1.write_all(l.as_bytes()).is_ok()); }
    fn to(&self, c: usize, id: u64, r: Result<Value, String>) { let v = match r { Ok(v) => json!({ "id": id, "ok": true, "with": v }), Err(e) => json!({ "id": id, "ok": false, "with": e }) }; for e in self.ears.lock().unwrap().iter_mut() { if e.0 == c { let _ = e.1.write_all(format!("{v}\n").as_bytes()); } } }
    fn set(&self, f: impl FnOnce(&mut Value)) { { let mut s = self.state.lock().unwrap(); f(&mut s); } let v = json!({ "ev": "id", "with": *self.state.lock().unwrap() }); self.say(&v); }
}
fn conf(p: &Places) -> std::path::PathBuf { p.conf().join("id.json") }
fn load(p: &Places) -> Option<Me> { serde_json::from_slice(&std::fs::read(conf(p)).ok()?).ok() }
/// Only the person may read this file: the keys are in it.
fn save(p: &Places, m: Option<&Me>) -> Result<(), String> { let f = conf(p); let Some(m) = m else { let _ = std::fs::remove_file(f); return Ok(()) }; use std::os::unix::fs::OpenOptionsExt; if let Some(d) = f.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; } let t = f.with_extension("new"); let _ = std::fs::remove_file(&t); std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&t).and_then(|mut o| o.write_all(serde_json::to_string(m).unwrap().as_bytes())).and_then(|_| std::fs::rename(&t, &f)).map_err(|e| e.to_string()) }
/// Where our server is. astraOS is closed: the system fixes this; it cannot be changed from the apps.
fn base() -> String { home::site() }
fn device() -> String { let n = std::fs::read_to_string("/etc/hostname").unwrap_or_default(); let n = n.trim(); if n.is_empty() { "astraOS".into() } else { n.into() } }

/// The line to the server: hears at once when another device has changed something.
fn live(me: Me, hub: Arc<Hub>, lines: Arc<Lines>, chat: Arc<Chat>, tx: Sender<Msg>, turn: u64) {
    use std::sync::atomic::Ordering::SeqCst; let (petal, phones) = lines.mine(&me); let mine = |h: &Hub| h.live.load(SeqCst) == turn; let mut wait = 2; while mine(&hub) {
        if let Ok((mut w, pen)) = me.live(&petal.pair.open) { wait = 2; petal.line(Some(pen.clone())); phones.line(Some(pen.clone())); chat.line(Some(pen.clone())); hub.set(|s| s["on"] = true.into()); let _ = tx.send(Msg::Look(None)); { let (pen, hub) = (pen.clone(), hub.clone()); std::thread::spawn(move || loop { std::thread::sleep(Duration::from_secs(25)); if hub.live.load(SeqCst) != turn { pen.close(); break; } if !pen.ping() { break; } }); }
            while let Some(m) = w.read() { if !mine(&hub) { break; } if lines.hear(&m) { continue; } if let M::Text(t) = m { let Ok(v) = serde_json::from_str::<Value>(&t) else { continue }; if chat.hear(&v) { continue; } match v["t"].as_str() { Some("sync") => { let _ = tx.send(Msg::Look(v["kind"].as_str().map(Into::into))); } Some("news") => { if v["with"].is_object() { hub.say(&json!({ "ev": "word", "with": v["with"] })); } else { let _ = tx.send(Msg::Look(Some("news".into()))); } } Some("who") => hub.set(|s| s["near"] = v["all"].clone()), _ => hub.say(&json!({ "ev": "live", "with": v })) } } } petal.line(None); phones.line(None); if mine(&hub) { chat.line(None); } if mine(&hub) { hub.set(|s| s["on"] = false.into()); } }
        for _ in 0..wait * 2 { if !mine(&hub) { return; } std::thread::sleep(Duration::from_millis(500)); } wait = (wait * 2).min(120);
    }
}
/// The language of the system goes along with what we ask the server.
fn tongue(p: &Places) { if let Some(l) = std::fs::read(p.conf().join("settings.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| Some(v["lang"].as_str()?.to_string())) { *link::net::LANG.lock().unwrap() = l; } }
/// One question of the first meeting, when nobody has a home here yet: somebody
/// comes in, or makes an account. The question is a line on the standard input,
/// and the answer holds what the home will keep (id.json).
fn once() {
    let mut l = String::new(); let _ = std::io::stdin().read_line(&mut l); let w: Value = serde_json::from_str(&l).unwrap_or_default(); let s = |k: &str| w[k].as_str().unwrap_or("").to_string(); *link::net::LANG.lock().unwrap() = s("lang"); let (b, d) = (base(), device()); let d = (d.as_str(), "computer");
    let r = match s("do").as_str() { "enter" => Me::enter(&b, &s("mail"), &s("word"), &s("code"), d).map(|m| json!({ "me": m })), "new" => Me::new(&b, &s("name"), &s("mail"), &s("word"), d).map(|(m, w)| json!({ "me": m, "words": w })), "back" => Me::back(&b, &s("mail"), &s("words"), &s("word")).map(|_| Value::Null), "leave" => serde_json::from_value::<Me>(w["me"].clone()).map_err(|e| e.to_string()).and_then(|m| m.call("POST", "/api/id/out", Some(&json!({})))), x => Err(format!("unknown: {x}")) };
    println!("{}", match r { Ok(v) => json!({ "ok": true, "with": v }), Err(e) => json!({ "ok": false, "with": e }) });
}
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--once") { return once(); }
    let places = Places::here(); tongue(&places); let sock = std::env::var_os("ASTRA_LINK").map(Into::into).unwrap_or_else(|| std::path::PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or("/tmp".into())).join("astra-link.sock")); if UnixStream::connect(&sock).is_ok() { eprintln!("astra-link: running already"); return; } let _ = std::fs::remove_file(&sock); let l = UnixListener::bind(&sock).unwrap_or_else(|e| { eprintln!("astra-link: {}: {e}", sock.display()); std::process::exit(1) }); { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(&sock, std::fs::Permissions::from_mode(0o600)); }
    let hub = Arc::new(Hub { ears: Default::default(), state: Mutex::new(json!({ "me": null, "on": false, "busy": false, "kinds": {}, "face": null })), live: Default::default() }); let (tx, rx) = channel::<Msg>(); let lines = { let h = hub.clone(); Lines::new(base(), device(), Arc::new(move |v| h.say(&v))) };
    { let (hub, tx) = (hub.clone(), tx.clone()); std::thread::spawn(move || for (n, s) in l.incoming().flatten().enumerate() { let n = n + 1; let Ok(r) = s.try_clone() else { continue }; { let v = json!({ "ev": "id", "with": *hub.state.lock().unwrap() }); let mut s = s; let _ = s.write_all(format!("{v}\n").as_bytes()); hub.ears.lock().unwrap().push((n, s)); } let tx = tx.clone(); std::thread::spawn(move || { for l in BufReader::new(r).lines().map_while(Result::ok) { let Ok(mut v) = serde_json::from_str::<Value>(&l) else { continue }; let _ = tx.send(Msg::Do(n, v["id"].as_u64().unwrap_or(0), v["do"].as_str().unwrap_or("").into(), v["with"].take())); } let _ = tx.send(Msg::Gone(n)); }); }); }
    let mut e: Option<Engine> = load(&places).map(|m| Engine::open(m, Places::here())); let mut stamps: std::collections::HashMap<String, u64> = Default::default(); let mut pics: Option<u64> = None; let mut whole = Instant::now() - Duration::from_secs(4000); let mut due: Vec<String> = vec![]; let mut face = true; let mut news = true; let mut fresh: Option<Me> = None; // (an account just made: its words are shown first)
    let ln = lines.clone(); let chat: Arc<Mutex<Option<(String, Arc<Chat>)>>> = Default::default(); let ch = chat.clone(); let data = places.data();
    let start = move |e: &Option<Engine>, hub: &Arc<Hub>, tx: &Sender<Msg>| { let turn = hub.live.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1; if let Some(e) = e {
            // (the same one as long as it is the same account: what is on its way stays on its way)
            let c = { let mut o = ch.lock().unwrap(); match o.as_ref().filter(|x| x.0 == e.me.token) { Some(x) => x.1.clone(), None => { if let Some(x) = o.take() { x.1.end(false); } let h = hub.clone(); let c = Chat::open(e.me.clone(), &data, Arc::new(move |v| h.say(&v))); *o = Some((e.me.token.clone(), c.clone())); c } } };
            let (me, hub, tx, ln) = (e.me.clone(), hub.clone(), tx.clone(), ln.clone()); std::thread::spawn(move || live(me, hub, ln, c, tx, turn)); } else { ln.none(); if let Some(x) = ch.lock().unwrap().take() { x.1.end(true); } } }; if let Some(x) = &e { let v = link::face::known(&x.me, &places); hub.set(|s| s["face"] = v); } show(&e, &hub); start(&e, &hub, &tx);
    loop {
        match rx.recv_timeout(Duration::from_secs(if due.is_empty() && !(e.is_some() && (face || news && !hub.ears.lock().unwrap().is_empty())) { 12 } else { 0 })) {
            Ok(Msg::Gone(n)) => hub.ears.lock().unwrap().retain(|x| x.0 != n), Ok(Msg::Look(None)) => whole = Instant::now() - Duration::from_secs(4000), Ok(Msg::Look(Some(k))) => if k == "me" { face = true; } else if k == "news" { news = true; } else if !due.contains(&k) && KINDS.contains(&k.as_str()) { due.push(k); }, Err(RecvTimeoutError::Timeout) => {} Err(_) => break,
            Ok(Msg::Do(c, id, what, w)) => { tongue(&places); let s = |k: &str| w[k].as_str().unwrap_or("").to_string(); let b = base();
                let r: Option<Result<Value, String>> = match what.as_str() {
                    // (not here, so that a slow account does not hold them up)
                    p if p.starts_with("petal.") || p.starts_with("phone.") => { let (l, hub, p, w) = (lines.clone(), hub.clone(), p.to_string(), w.clone()); std::thread::spawn(move || hub.to(c, id, l.act(&p, &w))); None }
                    p if p.starts_with("chat.") => { let (l, hub, p, w) = (chat.lock().unwrap().as_ref().map(|x| x.1.clone()), hub.clone(), p.to_string(), w.clone()); std::thread::spawn(move || hub.to(c, id, l.ok_or("out".to_string()).and_then(|l| l.act(&p, &w)))); None }
                    "look" => Some(Ok(hub.state.lock().unwrap().clone())), "site" => Some(Ok(json!(b))),
                    "enter" => Some(Me::enter(&b, &s("mail"), &s("word"), &s("code"), (&device(), "computer")).and_then(|m| { save(&places, Some(&m))?; e = Some(Engine::open(m, Places::here())); start(&e, &hub, &tx); whole = Instant::now() - Duration::from_secs(4000); Ok(json!(true)) })),
                    "new" => Some(Me::new(&b, &s("name"), &s("mail"), &s("word"), (&device(), "computer")).map(|(m, w)| { fresh = Some(m); json!({ "words": w }) })), "begin" => { if let Some(m) = fresh.take() { let r = save(&places, Some(&m)); e = Some(Engine::open(m, Places::here())); start(&e, &hub, &tx); whole = Instant::now() - Duration::from_secs(4000); Some(r.map(|_| json!(true))) } else { Some(Err("There is nothing to begin".into())) } }
                    // (the person has chosen another picture on this computer)
                    "face" => Some(if e.is_some() { face = true; link::face::chosen(&places).map(|_| json!(true)) } else { Err("out".into()) }), "back" => Some(Me::back(&b, &s("mail"), &s("words"), &s("word")).map(|_| json!(true))), "leave" => { if let Some(x) = e.take() { let _ = x.me.call("POST", "/api/id/out", Some(&json!({}))); } let _ = save(&places, None); start(&e, &hub, &tx); Some(Ok(json!(true))) }
                    "turn" => { if let Some(x) = &mut e { let k = s("kind"); x.state.kinds.entry(k.clone()).or_default().off = w["on"] != true; x.keep(); due.push(k); } Some(Ok(json!(true))) } "sure" => { if let Some(x) = &mut e { let k = w.as_str().unwrap_or("").to_string(); let y = x.state.kinds.entry(k.clone()).or_default(); y.sure = true; due.push(k); } Some(Ok(json!(true))) }
                    // (no: what is missing here comes back from the account)
                    "again" => { if let Some(x) = &mut e { let k = w.as_str().unwrap_or("").to_string(); let y = x.state.kinds.entry(k.clone()).or_default(); y.since = 0; y.items.clear(); y.ask = 0; due.push(k); } Some(Ok(json!(true))) } "now" => { whole = Instant::now() - Duration::from_secs(4000); Some(Ok(json!(true))) }
                    // the computer slept, or is in another network: the old lines are dead, though nobody has said so
                    "wake" => { start(&e, &hub, &tx); whole = Instant::now() - Duration::from_secs(4000); Some(Ok(json!(true))) }
                    // the owner of a refused computer says that it is wrong
                    "plea" => Some(link::site::plea(&b, &w).map(|_| json!(true))),
                    // for the Market: reading and fetching go without an account too
                    "get" | "save" | "send" => { let (me, hub, path, file) = (e.as_ref().map(|x| x.me.clone()), hub.clone(), s("path"), std::path::PathBuf::from(s("file"))); std::thread::spawn(move || hub.to(c, id, if !path.starts_with("/api/") { Err("no".into()) } else if what == "get" { link::site::get(&b, me.as_ref(), &path) } else if what == "save" { link::site::save(&b, &path, &file).map(|_| json!(true)) } else { me.ok_or("out".to_string()).and_then(|m| link::site::send(&b, &m, &path, &file)) })); None }
                    // a site asks who is here ("Enter with astraID"): what it is, and the answer of the person
                    "enter.look" | "enter.say" => { if let Some(x) = &e { let (me, hub, look) = (x.me.clone(), hub.clone(), what == "enter.look"); let w = w.clone(); std::thread::spawn(move || hub.to(c, id, if look { me.asked(&w) } else { me.say_yes(&w) })); None } else { Some(Err("out".into())) } }
                    "call" => { if let Some(x) = &e { let (me, hub, how, path) = (x.me.clone(), hub.clone(), s("how"), s("path")); let body = w.get("body").cloned(); std::thread::spawn(move || hub.to(c, id, if path.starts_with("/api/") { me.call(if how.is_empty() { "GET" } else { &how }, &path, body.as_ref()) } else { Err("no".into()) })); None } else { Some(Err("out".into())) } } _ => Some(Err(format!("unknown: {what}"))),
                }; if let Some(r) = r { hub.to(c, id, r); } show(&e, &hub); continue; }
        }
        let Some(x) = &mut e else { due.clear(); continue }; if std::mem::take(&mut face) { match link::face::both(&x.me, &places) { Ok(v) => hub.set(|s| s["face"] = v), Err(err) => eprintln!("astra-link: face: {err}") } } if whole.elapsed() > Duration::from_secs(900) { whole = Instant::now(); let n = device(); if x.me.called != n && x.me.call("PUT", &format!("/api/id/devices/{}", x.me.device), Some(&json!({ "name": n }))).is_ok() { x.me.called = n; let _ = save(&places, Some(&x.me)); } face = true; news = true; due = KINDS.iter().map(|k| k.to_string()).collect(); } 
        // what the makers of astraOS tell everybody, once somebody is there to show it
        if news && !hub.ears.lock().unwrap().is_empty() { news = false; if let Ok(v) = x.me.call("GET", &format!("/api/news?since={}", x.state.news), None) { for w in v["news"].as_array().into_iter().flatten() { hub.say(&json!({ "ev": "word", "with": w })); } if let Some(n) = v["last"].as_u64().filter(|n| *n > x.state.news) { x.state.news = n; x.keep(); } } }
        for k in KINDS { let n = places.stamp(k); if stamps.insert(k.to_string(), n) != Some(n) && !due.iter().any(|d| d == k) { due.push(k.to_string()); } }
        if due.is_empty() { continue; } let k = due.remove(0); if x.state.kinds.get(&k).is_some_and(|s| s.off) { continue; } hub.set(|s| s["busy"] = k.clone().into()); let r = x.sync(&k, &|v| hub.say(&v)); stamps.insert(k.clone(), places.stamp(&k)); if k == "photos" { let n = places.stamp(&k); if pics.replace(n).is_some_and(|o| o != n) { lines.pics(None); } } if let Err(err) = &r { eprintln!("astra-link: {k}: {err}"); if err == "device" { hub.say(&json!({ "ev": "device" })); due.clear(); } else if err == "out" { e = None; let _ = save(&places, None); start(&e, &hub, &tx); hub.say(&json!({ "ev": "out" })); due.clear(); } else if ["not responding", "was lost", "reached", "network"].iter().any(|w| err.contains(w)) { due.clear(); } } hub.set(|s| s["busy"] = false.into()); show(&e, &hub);
    }
}
fn show(e: &Option<Engine>, hub: &Hub) { let v = e.as_ref().map(|e| (json!({ "id": e.me.id, "name": e.me.name, "mail": e.me.mail, "device": e.me.device, "base": e.me.base }), KINDS.iter().map(|k| { let s = e.state.kinds.get(*k).cloned().unwrap_or_default(); (k.to_string(), json!({ "on": !s.off, "count": s.items.len(), "last": s.last, "ask": s.ask, "error": s.error })) }).collect::<serde_json::Map<_, _>>())); hub.set(|s| { match v { Some((m, k)) => { s["me"] = m; s["kinds"] = k.into(); } None => { s["me"] = Value::Null; s["face"] = Value::Null; s["kinds"] = json!({}); s["on"] = false.into(); } } }); }
