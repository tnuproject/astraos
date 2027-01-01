//! The change of the whole base, for Settings and the first setup: what it would
//! bring and what it costs, and the change itself. The work is done by astra-update
//! (`base NAME`) and, as the computer starts, by crates/init/src/base.rs.
use serde_json::{json, Value};
use crate::log;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;
type Out = Result<Value, String>;

const NAMES: &str = "https://raw.githubusercontent.com/tnuproject/universev2/main/dists/glibc/Packages";
fn text(p: &str) -> String { std::fs::read_to_string(p).unwrap_or_default() }
fn other() -> &'static str { if crate::apt::free() { ground::base::DEBIAN } else { ground::base::FREETNU } }

/// The other base: is it here (switched off), or how large is it to fetch, and which packages it does not have.
pub fn look() -> Out {
    let r = Path::new("/"); let to = other(); if ground::base::of(&ground::base::kept(r)) == Some(to) { return Ok(json!({ "to": to, "here": true, "version": ground::base::version(&ground::base::kept(r)), "lost": lost(to) })); }
    let (version, size, room) = crate::update::whole(to)?; let need = size + if room > 0 { room } else { size * 4 } + (600 << 20); Ok(json!({ "to": to, "here": false, "version": version, "size": size, "need": need, "free": crate::update::free("/"), "lost": lost(to) }))
}
/// What people have added here and the other system does not know. (Debian knows nearly everything; what it does not is skipped.)
fn lost(to: &str) -> Vec<String> {
    if to != ground::base::FREETNU { return vec![]; } let l = ground::twins::asked(&text("/var/lib/dpkg/status"), &text("/var/lib/apt/extended_states")); if l.is_empty() { return l; }
    let Ok(t) = crate::update::curl(&[NAMES]) else { return vec![] }; missing(&l, &String::from_utf8_lossy(&t))
}
/// Of these packages of Debian, those of which nothing is there.
fn missing(l: &[String], list: &str) -> Vec<String> { let there: std::collections::HashSet<&str> = list.lines().filter_map(|l| l.strip_prefix("Package: ")).map(str::trim).collect(); l.iter().filter(|n| !ground::twins::to_freetnu(n).iter().all(|x| there.contains(x.as_str()))).cloned().collect() }

/// What was chosen, until it has happened: { to, keep, state: waits | ready | failed, error }. It outlives a restart.
const WISH: &str = "/var/lib/astra/base.json";
static RUNS: AtomicBool = AtomicBool::new(false);
fn wish() -> Value { serde_json::from_str(&text(WISH)).ok().filter(Value::is_object).unwrap_or(Value::Null) }
fn note(v: &Value) { let n = format!("{WISH}.new"); if std::fs::write(&n, v.to_string()).is_ok() { let _ = std::fs::rename(n, WISH); } }
fn done() { let _ = std::fs::remove_file(WISH); }
/// How far it is: what was chosen, and while it is fetched `at`, as with an update.
pub fn state() -> Value { let mut v = wish(); if v["state"] == "waits" && RUNS.load(SeqCst) { let a = crate::update::state(); if a["on"] == true { v["at"] = a; } } v }
/// The change is wanted. `keep`: the base of now stays on the disk, switched off. It is fetched meanwhile, and happens with a restart.
pub fn want(w: &Value) -> Out {
    let to = other(); if w["to"] != to { return Err("astraOS is on that already".into()); } if crate::device::live() { return Err("not now".into()); } log(&format!("base: {to} is wanted, {}", if w["keep"] == false { "without the other" } else { "the other stays" }));
    note(&json!({ "to": to, "keep": w["keep"] != false, "state": "waits" })); later(0); Ok(state())
}
/// The base that is switched off goes for good.
pub fn drop() -> Out { let r = Path::new("/"); if !wish().is_null() { return Err("not now".into()); } let _one = crate::work::packs(); if crate::apt::free() { ground::base::alone(r)?; } else { ground::base::forget(r); let _ = ground::base::set_full(r, None); } Ok(Value::Null) }
/// Changed their mind. What has been laid out goes; where only the other kernel was chosen, that one is not started any more.
pub fn stop() -> Out {
    let v = wish(); if v.is_null() { return Ok(Value::Null); } if RUNS.load(SeqCst) && crate::update::state()["step"] == "install" { return Err("It is being installed already".into()); } done(); crate::update::stop(); let _one = crate::work::packs(); let r = Path::new("/"); for n in [".astra-next", ".astra-new"] { ground::early::gone(&r.join(n)); }
    let _ = ground::base::set_full(r, None); let _ = std::process::Command::new("/System/Core/astra-init").args(["other", if crate::apt::free() { "freetnu" } else { "linux" }]).status(); Ok(Value::Null)
}
/// The computer has started: either it has happened, or it goes on.
pub fn begin() { let v = wish(); if v.is_null() { return; } if v["to"] != other() || v["state"] == "ready" && ground::base::next(Path::new("/")).is_none() { return done(); } later(40); }
/// What may be otherwise in a minute: the network. Anything else is said at once.
fn passes(e: &str) -> bool { ["reached", "downloaded", "loaded", "what the server sent", "installed already", "waits for a restart"].iter().any(|w| e.contains(w)) }
#[cfg(test)] #[test] fn only_the_network_passes() { assert!(passes("The update server cannot be reached.") && passes("the update could not be downloaded") && !passes("The server has an older version than the one installed") && !passes("there is not enough room on the disk: 5 MB are needed, 1 MB are free")); }
fn later(wait: u64) {
    if wish()["state"] != "waits" || RUNS.swap(true, SeqCst) { return; }
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(wait)); let mut tries = 0;
        loop {
            let v = wish(); if v["state"] != "waits" { break; } let Some(to) = v["to"].as_str().filter(|t| *t == other()) else { done(); break };
            match change(to, v["keep"] != false) { Ok(_) => { if wish()["state"] == "waits" { log(&format!("base: {to} is ready")); note(&json!({ "to": to, "keep": v["keep"], "state": "ready" })); } break; }
                Err(e) => { if wish().is_null() { break; } tries += 1; log(&format!("base: {to}, try {tries}: {e}")); if tries < 6 && passes(&e) { std::thread::sleep(Duration::from_secs(20 * tries)); continue; } note(&json!({ "to": to, "keep": v["keep"], "state": "failed", "error": e })); break; } }
        }
        RUNS.store(false, SeqCst); later(0);
    });
}
fn change(to: &str, keep: bool) -> Out {
    let line = |f: Option<&str>| { let mut a = vec!["base".to_string(), to.into()]; a.extend(f.map(String::from)); a.extend([if keep { "--keep" } else { "--remove" }, "-y", "--progress"].map(String::from)); a }; let go = |a: Vec<String>, say: &mut dyn FnMut(Value)| { let _one = crate::work::packs(); crate::work::run("astra-update", &a.iter().map(|s| s.as_str()).collect::<Vec<_>>(), say) };
    if ground::base::of(&ground::base::kept(Path::new("/"))) == Some(to) { return go(line(None), &mut |_| {}); } while crate::update::busy() { std::thread::sleep(Duration::from_secs(1)); }
    crate::update::whole_go(to, &mut |f, say| go(line(f), say), &mut |_| {})
}

#[test] fn what_is_lost() { let l = ["htop", "build-essential", "krita", "python3-pip"].map(String::from); assert_eq!(missing(&l, "Package: htop\nVersion: 1\n\nPackage: gcc\n\nPackage: make\n\nPackage: pkgconf\n\nPackage: python-pip\n"), ["krita"]); }
