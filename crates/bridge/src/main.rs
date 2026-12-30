//! astra platform-tools: a phone with astraOS (or that is to have it) from a computer, over USB.
use bridge::{lay, phone::{self, How, Phone}, serve, shelf, Res};
use drivers::Fit;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};

const HELP: &str = "astra: a phone, from this computer (USB debugging has to be on)

  astra phones                     which phones are there
  astra look                       what the phone is made of
  astra drivers                    which drivers it needs, and what is missing
  astra lay FOLDER                 lay the astraOS in FOLDER on the phone (build.json)
  astra shell COMMAND...           a command on the phone
  astra put FILE THERE             a file onto the phone
  astra get THERE FILE             a file from the phone
  astra install APP                an app: .apkg for phones, or .apk
  astra restart [recovery|bootloader|download]
  astra root [on|off]              root in astraOS: off, unless you put it on from here
  astra pack DRIVERS FILE          a folder of drivers as one file, as Astraify has it

  -p PHONE    which phone, if there is more than one; HOST:PORT for one on the network
";
/// Where the drivers lie: beside the program, or where it is written.
fn drivers() -> PathBuf {
    if let Some(d) = std::env::var_os("ASTRA_DRIVERS") { return d.into(); } let exe = std::env::current_exe().and_then(|p| p.canonicalize()).unwrap_or_default(); let d = exe.parent().unwrap_or(Path::new("."));
    for p in ["drivers", "../drivers", "../share/astraify/drivers"] { let p = d.join(p); if p.is_dir() { return p; } } Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mobile/drivers")
}
fn main() { match go() { Ok(c) => std::process::exit(c), Err(e) => { eprintln!("astra: {e}"); std::process::exit(1) } } }
fn go() -> Res<i32> {
    let mut a: Vec<String> = std::env::args().skip(1).collect(); let mut id = String::new(); if a.first().is_some_and(|x| x == "-p") && a.len() > 1 { id = a.remove(1); a.remove(0); }
    let open = || Phone::open(&id, &mut || eprintln!("The phone asks whether this computer may: say yes on its screen.")); let io = |e: std::io::Error| e.to_string(); let live = std::io::stderr().is_terminal();
    let far = |what: &str, n: u64, all: u64| if live { eprint!("\r{what} {:3} %", n * 100 / all.max(1)); if n >= all { eprintln!(); } }; let w: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
    match w.as_slice() {
        ["--version"] => println!("astra platform-tools {}", env!("CARGO_PKG_VERSION")),
        ["phones"] => { let v = phone::found(); if v.is_empty() { eprintln!("no phone is there"); return Ok(1); } for f in v { println!("{}\t{}\t{}", f.id, match f.how { How::Ready => "ready", How::Asks => "asks", How::Mute => "USB debugging is off" }, f.name); } }
        ["shell", c @ ..] if !c.is_empty() => { let mut p = open()?; let mut o = std::io::stdout(); let mut n = 0; let (s, c) = p.run_with(&c.join(" "), &mut |l| { n += l.len() + 1; let _ = writeln!(o, "{l}"); })?; if s.len() > n { print!("{}", &s[n..]); } return Ok(c); }
        ["put", f, to] => { let n = std::fs::metadata(f).map_err(|e| format!("{f}: {e}"))?.len(); let name = Path::new(f).file_name().unwrap_or_default().to_string_lossy(); let to = if to.ends_with('/') { format!("{to}{name}") } else { to.to_string() }; open()?.put(&mut std::fs::File::open(f).map_err(io)?, &to, 0o644, &mut |k| far(&name, k, n))? }
        ["get", from, f] => { let half = format!("{f}.part"); let r = open()?.get(from, &mut std::fs::File::create(&half).map_err(io)?, &mut |_| {}); if r.is_err() { let _ = std::fs::remove_file(&half); } r?; std::fs::rename(&half, f).map_err(io)? }
        ["install", f] => { let b = app(f)?; let n = b.len() as u64; open()?.install(&mut &b[..], &mut |k| far("app", k, n))?; println!("installed") }
        ["look"] => { let r = open()?.look()?; for k in ["maker", "model", "device", "soc", "platform", "gpu", "sdk", "kernel"] { if !r.one(k).is_empty() { println!("{k:<9}{}", r.one(k)); } } for k in ["hal", "driver", "input", "node"] { println!("{k:<9}{}", r.all(k).len()); } }
        ["probe"] => { let mut p = open()?; let there = "/data/local/tmp/astra-look.sh"; p.put(&mut phone::PROBE.as_bytes(), there, 0o755, &mut |_| {})?; print!("{}", p.run(&format!("sh {there}; rm -f {there}"))?.0) }
        ["drivers"] => { let d = drivers(); let l = lay::look(&mut open()?, &bridge::drivers(&d)?.0, &bridge::drivers(&d)?.1)?; println!("{} ({})", l.name(), l.device()); for (c, f) in &l.chosen.parts { match f { Fit::Yes(_) => println!("  ok  {:<9}{}", c.name, c.words), Fit::Lacks(x) => println!("  --  {:<9}{}: {}", c.name, c.words, if c.missing.is_empty() { x.join("; ") } else { c.missing.clone() }), Fit::No => println!("      {:<9}{}: not for this phone", c.name, c.words) } } }
        ["lay", at] => { let b = shelf::here(Path::new(at))?; let d = drivers(); let mut p = open()?; let l = lay::look(&mut p, &bridge::drivers(&d)?.0, &bridge::drivers(&d)?.1)?; let mut was = String::new(); println!("astraOS {} on {}", b.version, l.name()); lay::lay(&mut p, &l, &b, &mut |w, f| { if live { if w != was { if !was.is_empty() { eprintln!(); } was = w.into(); } eprint!("\r{w:<8} {:3} %", (f * 100.0) as u32); } true })?; if live { eprintln!(); } println!("It is on the phone. Go on there.") }
        ["root", to @ ..] if matches!(to, [] | ["on" | "off"]) => { let on = lay::root(&mut open()?, to.first().map(|x| *x == "on"))?; println!("root in astraOS is {}", if on { "on, from its next start" } else { "off" }) }
        ["restart"] => open()?.restart("")?, ["restart", to @ ("recovery" | "bootloader" | "download")] => open()?.restart(to)?,
        ["pack", d, f] => { let d = Path::new(d); let mut m = Default::default(); bridge::gather(d, d, &mut m); std::fs::write(f, lay::bundle(&m)?).map_err(io)?; let (s, n) = bridge::drivers(Path::new(f))?; println!("{} drivers, {} phones", s.len(), n.len()) }
        ["serve", r @ ..] => { let g = |k: &str| r.iter().position(|x| *x == k).and_then(|i| r.get(i + 1)); let p = g("--pretend").map(std::fs::read_to_string).transpose().map_err(io)?; serve::serve(g("--drivers").map(PathBuf::from).unwrap_or_else(drivers), p)? }
        _ => { print!("{HELP}"); return Ok(if w.is_empty() || w[0].ends_with("help") { 0 } else { 2 }); }
    } Ok(0)
}
/// The Android app in a file: of an .apkg it is the one inside, if it is made for phones.
fn app(f: &str) -> Res<Vec<u8>> { if !f.ends_with(".apkg") { return std::fs::read(f).map_err(|e| format!("{f}: {e}")); } let a = apkg::Apkg::open(Path::new(f)).map_err(|e| format!("{f}: {e}"))?; if !a.manifest.phone() { return Err("this app is for computers with astraOS, not for phones".into()); } if a.check().is_none() { return Err("somebody changed this app after it was made".into()); } a.read("app.apk").ok_or("there is no app in it".into()) }
