//! The packages of the system: what the Market has from the system itself, and
//! what people who develop ask for. With Debian they are its own; where the whole
//! system is that of FreeTNU they come from universev2, by tpkg, and a name that
//! Debian has for something else is translated (crates/init/src/twins.rs).
use crate::{log, work};
use serde_json::{json, Value};
use std::path::Path;
use std::process::{Command, Stdio};

type Say<'a> = &'a mut dyn FnMut(Value);
/// While it is there, packages are being laid out: after a power cut that is brought to its end.
const BUSY: &str = "/var/lib/astra/packages-busy";
/// Is the whole system that of FreeTNU?
pub fn free() -> bool { ground::base::of(Path::new("/")) == Some(ground::base::FREETNU) }
/// tpkg with `a`. How far it is it writes into the file that TPKG_PROGRESS names, one line that it replaces.
fn theirs(a: &[&str], say: Say) -> Result<(), String> {
    use std::io::Read; let f = Path::new("/run/astra/tpkg.part"); let _ = std::fs::create_dir_all("/run/astra"); let _ = std::fs::remove_file(f); let mut c = command("tpkg", a); c.env("TPKG_PROGRESS", f); let mut k = c.stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| format!("tpkg: {e}"))?;
    let er = k.stderr.take(); let t = std::thread::spawn(move || { let mut s = Vec::new(); if let Some(mut e) = er { let _ = e.read_to_end(&mut s); } String::from_utf8_lossy(&s).into_owned() }); let mut last = -1.0;
    let ok = loop { match k.try_wait() { Ok(Some(s)) => break s.success(), Ok(None) => {} Err(_) => break false } if let Some(p) = part(&std::fs::read_to_string(f).unwrap_or_default()) { if p != last { last = p; say(json!({ "text": "", "part": p })); } } std::thread::sleep(std::time::Duration::from_millis(250)); };
    let _ = std::fs::remove_file(f); let e = t.join().unwrap_or_default(); if ok { return Ok(()); } let e = e.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("tpkg did not work").trim_start_matches("tpkg: ").to_string(); log(&format!("tpkg {}: {e}", a.join(" "))); Err(e)
}
/// "installing 3 of 12 (name)"
fn part(l: &str) -> Option<f64> { let w: Vec<&str> = l.split_whitespace().collect(); let i = w.iter().position(|x| *x == "of")?; let (a, n): (f64, f64) = (w.get(i.checked_sub(1)?)?.parse().ok()?, w.get(i + 1)?.parse().ok()?); let k = (a - 1.0).max(0.0) / n.max(1.0); let k0 = l.contains("downloading"); if k0 { Some(k * 0.6) } else if l.contains("installing") { Some(0.6 + k * 0.4) } else { None } }
#[test] fn how_far_tpkg_is() { assert_eq!((part("downloading 1 of 2 (a)"), part("installing 3 of 4 (b)").map(|x| (x * 10.0).round()), part("All of it")), (Some(0.0), Some(8.0), None)); }
fn named(l: &[&str]) -> Vec<String> { let mut v: Vec<String> = l.iter().flat_map(|n| ground::twins::to_freetnu(n)).collect(); v.sort(); v.dedup(); v }
fn command(p: &str, a: &[&str]) -> Command { let mut c = Command::new(p); c.args(a).env("LC_ALL", "C.UTF-8").env("DEBIAN_FRONTEND", "noninteractive").env("DEBCONF_NONINTERACTIVE_SEEN", "true").env("PATH", "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin").env("HOME", "/root").env("TERM", "dumb").stdin(Stdio::null()); c }
/// "dlstatus:3:42.5:..." while it is fetched, "pmstatus:mesa:80.0:..." while it is laid out: together from 0 to 1.
fn far(l: &str) -> Option<f64> { let mut f = l.split(':'); let k = f.next()?; let p = f.nth(1)?.parse::<f64>().ok()? / 100.0; match k { "dlstatus" => Some(p * 0.6), "pmstatus" => Some(0.6 + p * 0.4), _ => None } }
/// apt-get with `a`; where it is, and what went wrong.
pub fn get(a: &[&str], say: Say) -> Result<(), String> {
    if free() { let mut v = vec![if a[0] == "dist-upgrade" { "upgrade" } else { a[0] }, "-y"]; let l = named(&a[1..].iter().copied().filter(|x| !x.starts_with('-')).collect::<Vec<_>>()); v.extend(l.iter().map(|s| s.as_str())); return theirs(&v, say); }
    let _ = std::fs::write(BUSY, ""); let mut v = vec!["-y", "-q", "-o", "Dpkg::Use-Pty=0", "-o", "APT::Status-Fd=3", "-o", "Dpkg::Options::=--force-confdef", "-o", "Dpkg::Options::=--force-confold", "-o", "DPkg::Lock::Timeout=300", "--no-install-recommends"]; v.extend(a); let r = one("apt-get", &v, say); let _ = std::fs::remove_file(BUSY); r
}
fn one(p: &str, a: &[&str], say: Say) -> Result<(), String> {
    let Err(e) = ground::packs::run(p, a, &mut |l| if let Some(p) = far(l) { say(json!({ "text": "", "part": p })); }) else { return Ok(()) }; log(&format!("{p} {}: {e}", a.join(" ")));
    Err(if e.contains("Failed to fetch") || e.contains("resolv") || e.contains("Unable to fetch") || e.contains("Unable to locate") && !fresh() { "The server cannot be reached. Check your connection.".into() } else { e.trim_start_matches("E: ").to_string() }).map_err(|e: String| if e.is_empty() { "it did not work".into() } else { e })
}
/// The lists of what there is have been fetched, at some time.
fn fresh() -> bool { std::fs::read_dir("/var/lib/apt/lists").into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().contains("Packages")) }
fn age() -> u64 { std::fs::metadata("/var/lib/apt/lists/partial").ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).map_or(u64::MAX, |d| d.as_secs()) }
pub fn update() -> Result<(), String> { get(&["update"], &mut |_| {}) }
/// These, with what they need; the lists of what there is are no older than a day (and fetched again if it does not work).
pub fn install(l: &[&str], say: Say) -> Result<(), String> { if free() { if !Path::new("/var/tpkg/lists").exists() { update()?; } let mut a = vec!["install"]; a.extend(l); return get(&a, say); } if age() > 86400 || !fresh() { let r = update(); if r.is_err() && !fresh() { return r; } } let mut a = vec!["install"]; a.extend(l); match get(&a, say) { Err(_) if age() > 60 => { update()?; get(&a, say) } r => r } }
/// Programs of 32 bits, which Steam and many Windows programs are.
pub fn both() -> Result<(), String> { if free() { return Ok(()); } let o = Command::new("dpkg").arg("--print-foreign-architectures").output().map_err(|e| e.to_string())?; if String::from_utf8_lossy(&o.stdout).lines().any(|l| l == "i386") { return Ok(()); } one("dpkg", &["--add-architecture", "i386"], &mut |_| {})?; update() }
pub fn remove(l: &[&str], say: Say) -> Result<(), String> { let mut a = vec!["remove", "--autoremove"]; a.extend(l); get(&a, say) }
/// Of the packages a system had (its `status`), those that somebody asked for and that ours does not have.
pub fn added(had: &str, auto: &str, ours: &str) -> Vec<String> {
    fn list(t: &str) -> Vec<&str> { t.split("\n\n").filter(|p| p.lines().any(|l| l == "Status: install ok installed")).filter_map(|p| p.lines().find_map(|l| l.strip_prefix("Package: "))).collect() } let by: Vec<&str> = auto.split("\n\n").filter(|p| p.lines().any(|l| l == "Auto-Installed: 1")).filter_map(|p| p.lines().find_map(|l| l.strip_prefix("Package: "))).collect(); let ours = list(ours);
    list(had).into_iter().filter(|n| !ours.contains(n) && !by.contains(n) && !n.starts_with("linux-image-") && !n.starts_with("linux-headers-")).map(String::from).collect()
}
#[test] fn what_somebody_added() { let p = |n: &str| format!("Package: {n}\nStatus: install ok installed\nVersion: 1\n\n"); assert_eq!(added(&[p("bash"), p("htop"), p("libhtop"), "Package: gone\nStatus: deinstall ok config-files\n\n".into(), p("linux-image-7.3.8+deb13-amd64")].concat(), "Package: libhtop\nArchitecture: amd64\nAuto-Installed: 1\n", &p("bash")), ["htop"]); }
/// One of universev2, which Debian does not have (crates/tpkg).
pub fn tpkg(n: &str) -> Result<(), String> { if free() { log(&format!("packages: FreeTNU has no {n}")); return Ok(()); } let _one = work::PACKS.lock().unwrap_or_else(|e| e.into_inner()); if !Path::new("/var/tpkg/lists").exists() { let _ = command("tpkg", &["update"]).stdout(Stdio::null()).status(); } let o = command("tpkg", &["install", "-y", n]).output().map_err(|e| format!("tpkg: {e}"))?; if o.status.success() { return Ok(()); } let e = String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("").to_string(); if e.contains("unable to locate") || e.contains("FreeTNU") || e.contains(" is in ") || e.contains(" are in ") || e.contains("part of astraOS") || e.contains("without it") || e.contains("already") { log(&format!("packages: {e}")); return Ok(()); } Err(e) }
/// Is there a package of this name?
pub fn knows(n: &str) -> bool { if free() { return named(&[n]).iter().all(|n| command("tpkg", &["show", n]).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())); } Command::new("apt-cache").args(["show", "--no-all-versions", n]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) }
/// What a power cut has left half done is brought to its end.
pub fn mend() { if free() { return; } if !Path::new(BUSY).exists() { return; } log("packages: the last time was cut off"); let _one = work::PACKS.lock().unwrap_or_else(|e| e.into_inner()); let r = one("dpkg", &["--configure", "-a", "--force-confold"], &mut |_| {}); let q = get(&["install", "-f"], &mut |_| {}); if let (Err(e), _) | (_, Err(e)) = (r, q) { log(&format!("packages: {e}")); } }
#[test] fn how_far_it_is() { assert_eq!(far("dlstatus:1:50.0:Retrieving file 1 of 2"), Some(0.3)); assert_eq!(far("pmstatus:libc6:50.0:Unpacking"), Some(0.8)); assert_eq!(far("Reading package lists..."), None); assert_eq!(far("pmerror:/x:0:y"), None); }
