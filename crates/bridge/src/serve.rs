//! What Astraify's window talks to: a line of JSON in, lines of JSON out. Each question has a number ("id"), and its answers
//! have the same one. {"do":"phones"} · {"do":"look","phone":…} · {"do":"builds","at":folder} · {"do":"lay",…} · {"do":"stop"}
use crate::{lay::{self, Looked}, phone::{self, Phone}, shelf::{self, Build}, Res};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::{atomic::{AtomicBool, Ordering::SeqCst}, Arc, Mutex};
use std::time::{Duration, Instant};

pub struct Desk { drivers: PathBuf, /// a phone that is not there, by what one has said of itself: to look at the window without one
    pretend: Option<String>, looked: Mutex<Option<(String, Looked)>>, builds: Mutex<Vec<Build>>, stop: AtomicBool, busy: AtomicBool }
fn say(v: Value) { let o = std::io::stdout(); let mut o = o.lock(); let _ = writeln!(o, "{v}"); let _ = o.flush(); }
fn phones(d: &Desk) -> Value {
    if d.pretend.is_some() { return json!([{ "id": "pretend", "name": "Galaxy S24 Ultra", "how": "ready" }]); }
    phone::found().into_iter().map(|f| json!({ "id": f.id, "name": f.name, "how": match f.how { phone::How::Mute => "mute", phone::How::Ready => "ready", phone::How::Asks => "asks" } })).collect()
}
pub fn serve(drivers: PathBuf, pretend: Option<String>) -> Res<()> {
    let d = Arc::new(Desk { drivers, pretend, looked: Mutex::default(), builds: Mutex::default(), stop: AtomicBool::new(false), busy: AtomicBool::new(false) });
    // phones come and go: said when it changes, never while one is worked on (a second program at the cable would be in the way)
    let w = d.clone(); std::thread::spawn(move || { let mut last = Value::Null; loop { if !w.busy.load(SeqCst) { let n = phones(&w); if n != last { say(json!({ "phones": n })); last = n; } } std::thread::sleep(Duration::from_millis(1200)); } });
    for l in std::io::stdin().lock().lines() { let Ok(l) = l else { break }; let Ok(q) = serde_json::from_str::<Value>(&l) else { continue }; let d = d.clone(); if q["do"] == "stop" { d.stop.store(true, SeqCst); say(json!({ "id": q["id"], "ok": true })); continue; }
        std::thread::spawn(move || { let id = q["id"].clone(); let mut r = match answer(&d, &q) { Ok(v) => v, Err(e) => json!({ "error": e }) }; r["id"] = id; r["end"] = true.into(); say(r); }); }
    Ok(())
}
/// Held while a phone is worked on.
struct Busy<'a>(&'a AtomicBool); impl Drop for Busy<'_> { fn drop(&mut self) { self.0.store(false, SeqCst); } }
fn answer(d: &Desk, q: &Value) -> Res<Value> {
    let s = |k: &str| q[k].as_str().unwrap_or("").to_string(); let hold = || -> Res<Busy> { if d.busy.swap(true, SeqCst) { Err("one thing at a time".into()) } else { Ok(Busy(&d.busy)) } }; let find = |v: &str| d.builds.lock().unwrap().iter().find(|b| b.version == v).cloned();
    match s("do").as_str() {
        "phones" => Ok(json!({ "phones": phones(d) })),
        "look" => { let _b = hold()?; let id = s("phone"); let (all, dev) = crate::drivers(&d.drivers)?;
            let l = if let Some(t) = &d.pretend { std::thread::sleep(Duration::from_millis(900)); lay::make(drivers::Report::parse(t), &all, &dev, 82, true, 214 << 30, true) } else { let mut p = Phone::open(&id, &mut || say(json!({ "id": q["id"], "asks": true })))?; lay::look(&mut p, &all, &dev)? };
            let j = l.json(find(&s("version")).as_ref()); *d.looked.lock().unwrap() = Some((id, l)); Ok(json!({ "phone": j })) }
        "builds" => { let at = s("at"); if at.is_empty() { let v = shelf::net_list(shelf::LIST, rom::KEY)?; let mut b = d.builds.lock().unwrap(); b.retain(|x| !x.at.is_empty()); b.extend(v); } else { let n = shelf::here(&PathBuf::from(at))?; let mut b = d.builds.lock().unwrap(); b.retain(|x| x.version != n.version); b.insert(0, n); } Ok(json!({ "builds": *d.builds.lock().unwrap() })) }
        "lay" => { let _b = hold()?; d.stop.store(false, SeqCst); let id = s("phone"); let b = find(&s("version")).ok_or("this version is not there any more")?; let g = d.looked.lock().unwrap(); let (was, l) = g.as_ref().ok_or("look at the phone first")?; if *was != id { return Err("this is another phone".into()); }
            let mut last = (String::new(), Instant::now()); let mut tell = |w: &str, f: f32| { if w != last.0 || last.1.elapsed() > Duration::from_millis(80) { last = (w.into(), Instant::now()); say(json!({ "id": q["id"], "step": w, "far": (f * 1000.0).round() / 1000.0 })); } !d.stop.load(SeqCst) };
            if d.pretend.is_some() { if let Some((w, _)) = l.against(&b).into_iter().find(|x| !x.1) { return Err(format!("not on this phone: {w}")); } for w in ["fetch", "drivers", "app", "image", "check", "open"] { for i in 0..=30 { if !tell(w, i as f32 / 30.0) { return Err("stopped".into()); } std::thread::sleep(Duration::from_millis(40)); } } return Ok(json!({ "done": true })); }
            let mut p = Phone::open(&id, &mut || say(json!({ "id": q["id"], "asks": true })))?; let dev = p.prop("ro.product.device"); if !l.report.all("device").contains(&dev) { return Err("this is another phone".into()); } lay::lay(&mut p, l, &b, &mut tell)?; Ok(json!({ "done": true })) }
        x => Err(format!("{x}: not known")),
    }
}
