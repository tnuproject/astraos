//! astra-update: a new version of astraOS. The server says which one is the newest
//! in a list that is signed (its key: /etc/astra-update/keys); the bundle that it
//! names has our packages for Debian in it, and apt lays them out with what they
//! need. Before that the system is remembered as it is (crates/init/src/early.rs):
//! `rollback` brings it back with the next start.
//!
//! On a computer whose whole system is FreeTNU's the bundle is that system: it is
//! laid out beside the one that runs, and takes its place with the next start
//! (crates/init/src/base.rs). In the same way one base takes the place of the other:
//! `base freetnu`, `base debian`.
//!
//!     astra-update [check | apply [FILE] | download | rollback | status | base NAME [--remove]]
use sha2::Digest;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const CONF: &str = "/etc/astra-update.conf";
const KEYS: &str = "/etc/astra-update/keys";
const DIR: &str = "/var/astra-update";
const END: &str = ".astraup";
/// Debian whole comes as the image of the disc.
const DISC: &str = ".iso";
const SUFFIX: &str = if cfg!(target_arch = "aarch64") { "-aarch64" } else { "" };
type Res<T> = Result<T, String>;

fn text(p: impl AsRef<Path>) -> String { std::fs::read_to_string(p).unwrap_or_default() }
fn conf(k: &str) -> String { text(CONF).lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).unwrap_or("").trim().to_string() }
fn os(k: &str) -> String { text("/etc/os-release").lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).unwrap_or("").trim_matches('"').to_string() }
fn nums(v: &str) -> Vec<u32> { v.split('.').map(|x| x.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0)).collect() }
fn newer(a: &str, than: &str) -> bool { nums(a) > nums(than) }
fn has(k: &str) -> bool { std::env::args().skip(1).any(|a| a == k) }
/// For programs: how far it is.
fn step(n: u32, t: &str) { if has("--progress") { println!("@progress {n} {t}"); let _ = std::io::stdout().flush(); } }

/// What the list says of a version.
#[derive(Clone, Debug, Default, PartialEq)] struct News { version: String, codename: String, released: String, notes: String, bundle: String, size: u64, sha256: String, /// how much room it needs laid out
    room: u64 }
fn read(t: &str) -> Res<News> {
    let g = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(':')).unwrap_or("").trim().to_string(); let n = News { version: g("Version"), codename: g("Codename"), released: g("Released"), notes: g("Notes"), bundle: g("Bundle"), size: g("Size").parse().unwrap_or(0), sha256: g("SHA256").to_lowercase(), room: g("Room").parse().unwrap_or(0) };
    if n.version.is_empty() || n.bundle.contains('/') || ![END, DISC].iter().any(|e| n.bundle.ends_with(e)) || n.sha256.len() != 64 { return Err("the list of the server cannot be read".into()); } Ok(n)
}
fn hex(s: &str) -> Option<Vec<u8>> { let s = s.trim(); (s.len() % 2 == 0 && s.is_ascii()).then(|| (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect())? }
fn signed(d: &[u8], sig: &str, keys: &Path) -> Option<String> {
    let s = ed25519_dalek::Signature::from_slice(&hex(sig)?).ok()?;
    std::fs::read_dir(keys).ok()?.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "pub")).find_map(|e| { let k: [u8; 32] = hex(text(e.path()).lines().find(|l| !l.starts_with('#') && !l.trim().is_empty())?)?.try_into().ok()?; ed25519_dalek::VerifyingKey::from_bytes(&k).ok()?.verify_strict(d, &s).ok()?; Some(e.file_name().to_string_lossy().trim_end_matches(".pub").to_string()) })
}
fn sum(p: &Path) -> Res<String> { let e = |e: std::io::Error| format!("{}: {e}", p.display()); let mut f = std::fs::File::open(p).map_err(e)?; let mut h = sha2::Sha256::new(); let mut b = vec![0u8; 1 << 20]; loop { match f.read(&mut b).map_err(e)? { 0 => break, n => h.update(&b[..n]) } } Ok(h.finalize().iter().map(|x| format!("{x:02x}")).collect()) }
fn curl(a: &[&str]) -> Res<Vec<u8>> { let o = Command::new("curl").args(["-fsSL", "--retry", "2", "--connect-timeout", "10", "--max-time", "40", "-A", "astra-update"]).args(a).stdin(Stdio::null()).output().map_err(|e| format!("curl: {e}"))?; if o.status.success() { Ok(o.stdout) } else { Err("the update server cannot be reached".into()) } }
/// The list for one of the bases, or for the one that is here.
fn server(ch: Option<&str>) -> Res<(News, Vec<u8>, Vec<u8>)> {
    let (s, c) = (conf("Server"), ch.map_or_else(|| conf("Channel"), String::from)); let s = s.trim_end_matches('/'); if s.is_empty() { return Err(format!("{CONF} names no server")); } let u = format!("{s}/{}{SUFFIX}.manifest", if c.is_empty() { "linux" } else { &c });
    let m = curl(&[&u])?; let g = curl(&[&format!("{u}.sig")])?; signed(&m, &String::from_utf8_lossy(&g), Path::new(KEYS)).ok_or("the list of the server is not signed with a key of astraOS")?; Ok((read(&String::from_utf8_lossy(&m))?, m, g))
}

/// A bundle on the disk, and who has signed it.
struct Bundle { at: PathBuf, news: News, by: String }
/// The list beside it says what it has to be.
fn proven(f: &Path) -> Res<Bundle> {
    let beside = |x: &str| PathBuf::from(format!("{}.{x}", f.display())); let m = std::fs::read(beside("manifest")).map_err(|_| format!("{}: its signed list is missing", f.display()))?; let by = signed(&m, &text(beside("manifest.sig")), Path::new(KEYS)).ok_or(format!("{}: its list is not signed with a key of astraOS", f.display()))?; let news = read(&String::from_utf8_lossy(&m))?;
    if sum(f)? != news.sha256 { return Err(format!("{}: this is not what was signed", f.display())); } Ok(Bundle { at: f.into(), news, by })
}
fn waiting() -> Vec<PathBuf> { let mut v: Vec<PathBuf> = std::fs::read_dir(format!("{DIR}/incoming")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.to_string_lossy().ends_with(END)).collect(); v.sort(); v }
/// One that has been brought already and is newer than what is here (its list alone is looked at).
fn brought() -> Option<(PathBuf, News)> { waiting().into_iter().filter_map(|p| { let m = std::fs::read(format!("{}.manifest", p.display())).ok()?; signed(&m, &text(format!("{}.manifest.sig", p.display())), Path::new(KEYS))?; let n = read(&String::from_utf8_lossy(&m)).ok()?; newer(&n.version, &os("VERSION_ID")).then_some((p, n)) }).max_by_key(|x| nums(&x.1.version)) }
/// Is it there, as long as it has to be? (The mirror does not bear a question for a part of what is still on its way to it.)
fn there(url: &str, size: u64) -> bool { curl(&["-I", url]).is_ok_and(|b| String::from_utf8_lossy(&b).to_lowercase().lines().filter_map(|l| l.strip_prefix("content-length:")?.trim().parse::<u64>().ok()).next_back() == Some(size)) }
fn download(ch: Option<&str>) -> Res<Option<PathBuf>> {
    let (n, m, g) = server(ch)?; if ch.is_none() && !newer(&n.version, &os("VERSION_ID")) && !has("--force") { return Ok(None); } let d = PathBuf::from(format!("{DIR}/incoming")); std::fs::create_dir_all(&d).map_err(|e| format!("{}: {e}", d.display()))?; let (to, part) = (d.join(&n.bundle), d.join(format!("{}.part", n.bundle)));
    let mut from: Vec<String> = vec![]; if !conf("Mirror").is_empty() { from.push(conf("Mirror")); } from.push(conf("Server")); step(2, "Downloading the update");
    for (i, s) in from.iter().enumerate() {
        let last = i + 1 == from.len(); let u = format!("{}/{}", s.trim_end_matches('/'), n.bundle); if !last && !there(&u, n.size) { continue; } let r = Command::new("curl").args(["-fL", "--retry", "3", "--connect-timeout", "10", "--speed-time", "30", "--speed-limit", "2000", "-C", "-", "-A", "astra-update", if has("--progress") { "-sS" } else { "-#" }, "-o"]).arg(&part).arg(&u).stdin(Stdio::null()).status();
        if r.is_ok_and(|s| s.success()) || std::fs::metadata(&part).is_ok_and(|m| m.len() == n.size) { if sum(&part)? == n.sha256 { for (x, b) in [("manifest", &m), ("manifest.sig", &g)] { std::fs::write(format!("{}.{x}", to.display()), b).map_err(|e| e.to_string())?; } std::fs::rename(&part, &to).map_err(|e| e.to_string())?; return Ok(Some(to)); } let _ = std::fs::remove_file(&part); if last { return Err("what the server sent is not what was signed".into()); } }
    } Err("the update could not be downloaded".into())
}

// ------------------------------------------------------------------

fn root() -> Res<()> { if unsafe { libc::geteuid() } == 0 { Ok(()) } else { Err("this needs an administrator: sudo astra-update …".into()) } }
fn free(at: &str) -> u64 { let c = std::ffi::CString::new(at).unwrap(); let mut s: libc::statvfs = unsafe { std::mem::zeroed() }; if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 { return u64::MAX; } s.f_bavail as u64 * s.f_frsize as u64 }
fn apt(a: &[&str], from: u32, to: u32, what: &str) -> Res<()> {
    let o = ["-y", "-q", "--no-install-recommends", "-o", "Dpkg::Use-Pty=0", "-o", "Dpkg::Options::=--force-confdef", "-o", "Dpkg::Options::=--force-confold", "-o", "DPkg::Lock::Timeout=300", "-o", "APT::Sandbox::User=root"]; let mut c = Command::new("apt-get"); c.args(o).env("DEBIAN_FRONTEND", "noninteractive").env("LC_ALL", "C.UTF-8").env("PATH", "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin").stdin(Stdio::null());
    if !has("--progress") { return if c.args(a).status().is_ok_and(|s| s.success()) { Ok(()) } else { Err(format!("apt-get {} failed", a[0])) }; }
    let mut v = o.to_vec(); v.extend(["-o", "APT::Status-Fd=3"]); v.extend(a); ground::packs::run("apt-get", &v, &mut |l| if let Some(k) = far(l) { step(from + ((to - from) as f64 * k) as u32, what); })
}
fn far(l: &str) -> Option<f64> { let mut f = l.split(':'); let k = f.next()?; let p = (f.nth(1)?.parse::<f64>().ok()? / 100.0).clamp(0.0, 1.0); match k { "dlstatus" => Some(p * 0.4), "pmstatus" => Some(0.4 + p * 0.6), _ => None } }
/// Which version of ours is here, whole.
fn whole() -> Option<String> { let o = Command::new("dpkg-query").args(["-W", "-f", "${db:Status-Abbrev}${Version}", "astraos"]).output().ok()?; String::from_utf8_lossy(&o.stdout).strip_prefix("ii ").map(|v| v.trim().to_string()) }
/// What is in a bundle: our packages, and perhaps something to do before and after them.
fn unpack(f: &Path, to: &Path) -> Res<Vec<String>> {
    let _ = std::fs::remove_dir_all(to); std::fs::create_dir_all(to).map_err(|e| e.to_string())?; let e = |e: std::io::Error| format!("{}: {e}", f.display()); let mut debs = vec![]; let mut a = tar::Archive::new(BufReader::with_capacity(1 << 20, std::fs::File::open(f).map_err(e)?));
    for x in a.entries().map_err(e)? { let mut x = x.map_err(e)?; if !x.header().entry_type().is_file() { continue; } let n = x.path().map_err(e)?.to_string_lossy().trim_start_matches("./").to_string(); if n.contains('/') || !(n.ends_with(".deb") || n == "before" || n == "after") { continue; } let p = to.join(&n); std::io::copy(&mut x, &mut std::fs::File::create(&p).map_err(e)?).map_err(e)?; if n.ends_with(".deb") { debs.push(p.display().to_string()); } }
    if debs.is_empty() { return Err(format!("{}: there is no version of astraOS in it", f.display())); } debs.sort(); Ok(debs)
}
fn script(f: &Path) -> Res<()> { if !f.exists() { return Ok(()); } if Command::new("/bin/sh").arg(f).stdin(Stdio::null()).status().is_ok_and(|s| s.success()) { Ok(()) } else { Err(format!("“{}” of the update failed", f.file_name().unwrap().to_string_lossy())) } }

fn apply(file: Option<&String>, yes: bool) -> Res<()> {
    root()?; if Path::new("/run/astra-live").exists() { return Err("this is the live system, which starts afresh each time: install astraOS to update it".into()); } let cur = os("VERSION_ID");
    let b = match file { Some(f) if has("--unsigned") => Bundle { at: f.into(), news: News { version: "?".into(), ..Default::default() }, by: String::new() }, Some(f) => proven(Path::new(f))?, None => { let p = match brought() { Some((p, _)) => p, None => match download(None)? { Some(p) => p, None => { println!("astraOS {cur} is up to date."); return Ok(()); } } }; proven(&p).inspect_err(|_| { let _ = std::fs::remove_file(&p); })? } };
    println!("astraOS {cur} → {}", b.news.version); if b.by.is_empty() { println!("Not signed."); } else { println!("Signed by {}", b.by); } if !b.news.notes.is_empty() { println!("\n{}\n", b.news.notes.replace("\\n", "\n")); }
    if !yes { print!("Install it? [Y/n] "); let _ = std::io::stdout().flush(); let mut a = String::new(); let _ = std::io::stdin().lock().read_line(&mut a); if !matches!(a.trim().to_lowercase().as_str(), "" | "y" | "yes" | "s" | "si" | "sì") { println!("Nothing was changed."); return Ok(()); } }
    if whole_one(&b.at) { return lay(&b, &cur, None); } if ground::base::next(Path::new("/")).is_some() { return Err("the other base waits for a restart: restart the computer first".into()); }
    let need = std::fs::metadata(&b.at).map_or(0, |m| m.len()) * 4 + (600 << 20); let have = free("/"); if have < need { return Err(format!("there is not enough room on the disk: {} MB are needed, {} MB are free", need >> 20, have >> 20)); }
    step(50, "Getting the update ready"); let d = PathBuf::from(format!("{DIR}/unpacked")); let debs = unpack(&b.at, &d)?; let r = (|| -> Res<()> {
        step(55, "Remembering this version"); println!("Remembering this version…"); ground::early::remember(Path::new("/"), &cur)?; let was = whole(); script(&d.join("before"))?; step(60, "Installing the new version"); println!("Installing the new version…");
        let mut a = vec!["install", "--allow-downgrades", "--reinstall"]; a.extend(debs.iter().map(|s| s.as_str())); let mut r = apt(&["update"], 60, 62, "Installing the new version").and_then(|_| apt(&a, 62, 96, "Installing the new version")).or_else(|_| apt(&a, 62, 96, "Installing the new version"));
        // (cut off in the middle: what is there is brought to its end, then once more)
        if r.is_err() && whole().is_none() { let _ = Command::new("dpkg").args(["--configure", "-a", "--force-confold"]).env("DEBIAN_FRONTEND", "noninteractive").stdin(Stdio::null()).status(); let _ = apt(&["install", "-f"], 90, 93, "Installing the new version"); r = apt(&a, 93, 96, "Installing the new version"); }
        if let Err(e) = r { if whole().is_none() || whole() != was { back()?; return Err(format!("{e}. The previous version comes back with the next restart")); } return Err(e); }
        if let Err(e) = script(&d.join("after")) { eprintln!("astra-update: {e}"); } Ok(())
    })(); let _ = std::fs::remove_dir_all(&d); r?;
    if !has("--progress") { println!("Bringing the other packages up to date…"); if let Err(e) = apt(&["dist-upgrade"], 96, 99, "Updating the packages") { eprintln!("astra-update: {e}"); } }
    let _ = std::fs::File::options().create(true).append(true).open(format!("{DIR}/history")).and_then(|mut f| writeln!(f, "{}\t{cur}\t{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()), os("VERSION_ID"))); for p in waiting() { for x in ["", ".manifest", ".manifest.sig"] { let _ = std::fs::remove_file(format!("{}{x}", p.display())); } }
    unsafe { libc::sync(); } step(100, "Finished"); println!("astraOS {} is installed: it starts with the next restart. “sudo astra-update rollback” takes it back.", os("VERSION_ID")); Ok(())
}
// ------------------------------------------------------------------ a whole system

/// Is it a system, and not packages for one? (Zstandard, or the image of a disc.)
fn whole_one(f: &Path) -> bool { use std::os::unix::fs::FileExt; let mut b = [0u8; 5]; let Ok(h) = std::fs::File::open(f) else { return false }; h.read_exact_at(&mut b[..4], 0).is_ok() && b[..4] == [0x28, 0xb5, 0x2f, 0xfd] || h.read_exact_at(&mut b, 32769).is_ok() && &b == b"CD001" }
/// It comes to lie beside the one that runs. `base`: it is to take the place of the other one, which is kept or removed.
fn lay(b: &Bundle, cur: &str, base: Option<&str>) -> Res<()> {
    use ground::base::*; let r = Path::new("/"); let disc = b.at.to_string_lossy().ends_with(DISC); let size = std::fs::metadata(&b.at).map_or(0, |m| m.len()); let kind = if disc { DEBIAN } else { FREETNU }; let here = of(r);
    if here == Some(DEBIAN) && kind == FREETNU && base.is_none() { return Err("this is a system of FreeTNU, and here is Debian: sudo astra-update base freetnu".into()); } if here == Some(kind) && kind == DEBIAN { return Err("Debian is here already".into()); }
    ground::early::gone(&r.join(".astra-gone")); if base.is_some() { ground::early::gone(&kept(r)); } ground::early::gone(&r.join(".astra-next")); let new = r.join(".astra-new"); ground::early::gone(&new);
    let need = if b.news.room > 0 { b.news.room } else { size * 4 } + (600 << 20); let have = free("/"); if have < need { return Err(format!("there is not enough room on the disk: {} MB are needed, {} MB are free", need >> 20, have >> 20)); }
    println!("Laying out the system…"); let mut last = 0; let mut tell = |k: f64| { let n = 50 + (k * 44.0) as u32; if n != last { last = n; step(n, "Laying out the system"); } };
    let r_ = (|| -> Res<()> { if disc { ground::early::disc(&b.at, r, &mut tell)?; } else { std::fs::create_dir_all(&new).map_err(|e| e.to_string())?; pour(&b.at, &new, size, &mut tell)?; } if of(&new) != Some(kind) { return Err(format!("{}: there is no system in it", b.at.display())); } ready(r) })();
    if let Err(e) = r_ { ground::early::gone(&r.join(".astra-next")); ground::early::gone(&new); return Err(e); }
    step(95, "Getting the next start ready"); if let Some(how) = base { set_full(r, Some(how))?; } let init = |a: &[&str]| Command::new("/System/Core/astra-init").args(a).status().is_ok_and(|s| s.success());
    if !(if base.is_some() { init(&["other", if kind == FREETNU { "freetnu" } else { "linux" }]) } else { init(&["kernel"]) }) { ground::early::gone(&r.join(".astra-next")); ground::early::gone(&new); return Err("the startup partition cannot be written".into()); }
    let _ = std::fs::File::options().create(true).append(true).open(format!("{DIR}/history")).and_then(|mut f| writeln!(f, "{}\t{cur}\t{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()), b.news.version)); for x in ["", ".manifest", ".manifest.sig"] { let _ = std::fs::remove_file(format!("{}{x}", b.at.display())); }
    unsafe { libc::sync(); } step(100, "Finished"); println!("astraOS {} on {} starts with the next restart.", b.news.version, if disc { "Debian" } else { "FreeTNU" }); Ok(())
}
fn pour(f: &Path, to: &Path, size: u64, tell: &mut dyn FnMut(f64)) -> Res<()> {
    let e = |e: std::io::Error| format!("{}: {e}", f.display()); let mut z = Command::new("zstd").args(["-dcq", "--long=27"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().map_err(|e| format!("zstd: {e}"))?; let mut t = Command::new("tar").args(["-x", "-p", "--numeric-owner", "-f", "-", "-C"]).arg(to).stdin(z.stdout.take().unwrap()).spawn().map_err(|e| format!("tar: {e}"))?;
    let mut i = z.stdin.take().unwrap(); let mut h = std::fs::File::open(f).map_err(e)?; let mut b = vec![0u8; 1 << 20]; let mut at = 0u64; loop { let n = h.read(&mut b).map_err(e)?; if n == 0 || i.write_all(&b[..n]).is_err() { break; } at += n as u64; tell(at as f64 / size.max(1) as f64); } drop(i);
    let (a, b) = (z.wait(), t.wait()); if at == size && a.is_ok_and(|s| s.success()) && b.is_ok_and(|s| s.success()) { Ok(()) } else { Err("the system could not be laid out".into()) }
}
/// The other base: the one that is kept here, if it is not older than this one, or a new one from the server.
fn base(to: Option<&String>, file: Option<&String>, yes: bool) -> Res<()> {
    use ground::base::*; let r = Path::new("/"); let Some(to) = to else { print!("{}", tell(r)); return Ok(()) }; root()?; if Path::new("/run/astra-live").exists() { return Err("this is the live system: install astraOS first".into()); } if to != DEBIAN && to != FREETNU { return Err(format!("“{to}”? There are {DEBIAN} and {FREETNU}")); } if of(r) == Some(to) { println!("astraOS is on that already."); return Ok(()); }
    if cfg!(target_arch = "aarch64") { return Err("FreeTNU is not for this kind of processor yet".into()); } let how = if has("--remove") { "remove" } else { "keep" }; let word = if to == FREETNU { "freetnu" } else { "linux" };
    /* (a kept one that is older: updates itself afterwards, as it always did) */ if file.is_none() && of(&kept(r)) == Some(to) { set_full(r, Some(how))?; if !Command::new("/System/Core/astra-init").args(["other", word]).status().is_ok_and(|s| s.success()) { return Err("the startup partition cannot be written".into()); } step(100, "Finished"); println!("It starts with the next restart."); return Ok(()); }
    if !yes { print!("The system is fetched and laid out (several GB). Your files, apps and settings stay. Go on? [Y/n] "); let _ = std::io::stdout().flush(); let mut a = String::new(); let _ = std::io::stdin().lock().read_line(&mut a); if !matches!(a.trim().to_lowercase().as_str(), "" | "y" | "yes" | "s" | "si" | "sì") { println!("Nothing was changed."); return Ok(()); } }
    let b = match file { Some(f) if has("--unsigned") => Bundle { at: f.into(), news: News { version: "?".into(), ..Default::default() }, by: String::new() }, Some(f) => proven(Path::new(f))?, None => { let p = download(Some(to))?.ok_or("the server has none")?; proven(&p).inspect_err(|_| { let _ = std::fs::remove_file(&p); })? } }; lay(&b, &os("VERSION_ID"), Some(how))
}
fn before() -> Option<String> { let v = text("/.astra-old/info").lines().find_map(|l| l.strip_prefix("version=")).unwrap_or("").trim().to_string(); (Path::new("/.astra-old/usr").is_dir() && !v.is_empty()).then_some(v) }
/// (What puts it back is the small first system, and that belongs to Linux: the next start is with that.)
fn back() -> Res<()> { std::fs::write("/.astra-old/back", "").map_err(|e| format!("/.astra-old: {e}"))?; let _ = Command::new("/System/Core/astra-init").arg("kernel").status(); unsafe { libc::sync(); } Ok(()) }
fn check() -> Res<()> {
    let p = has("--porcelain"); if p { println!("current={}\nname={}\nvariant={}\nchannel={}", os("VERSION_ID"), os("PRETTY_NAME"), os("VARIANT_ID"), conf("Channel")); }
    let (n, all) = match brought() { Some((_, n)) => (n, 0), None => match server(None) { Ok((n, ..)) => { let s = n.size; (n, s) } Err(e) => { if p { println!("error={e}"); } return Err(e); } } };
    if !newer(&n.version, &os("VERSION_ID")) { if !p { println!("astraOS {} is up to date.", os("VERSION_ID")); } return Ok(()); }
    if p { println!("version={}\ncodename={}\nreleased={}\nnotes={}\nsize={all}\nbundle={}", n.version, n.codename, n.released, n.notes, n.bundle); } else { println!("astraOS {} is available{}.\n\n{}\n\nInstall it with: sudo astra-update apply", n.version, if all > 0 { format!(" ({} MB)", all >> 20) } else { String::new() }, n.notes.replace("\\n", "\n")); } Ok(())
}
const USAGE: &str = "astra-update [check | apply [FILE] | download | rollback | status | base [NAME]]\n\n  check       is there a new version?\n  apply       install it (-y: without a question)\n  download    only fetch it\n  rollback    the version before the last update comes back with the next restart\n  status      what is here, and where new versions come from\n  base NAME   the system on debian or on freetnu (--remove: the one of now goes, once the other is known to work)\n";
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let known = ["-y", "--yes", "--porcelain", "--progress", "--force", "--last", "--unsigned", "--boot", "--keep", "--remove"]; if has("-h") || has("--help") || a.first().is_some_and(|x| x == "help") { return print!("{USAGE}"); } if let Some(x) = a.iter().find(|x| x.starts_with('-') && !known.contains(&x.as_str())) { eprint!("{USAGE}\nunknown option “{x}”\n"); std::process::exit(2); }
    let w: Vec<&String> = a.iter().filter(|x| !x.starts_with('-')).collect(); let yes = has("-y") || has("--yes"); let r = match w.first().map_or("check", |s| s.as_str()) {
        "check" => check(), "apply" | "install" | "upgrade" => apply(w.get(1).copied(), yes), "download" | "fetch" => root().and_then(|_| download(None)).map(|p| match p { Some(p) => println!("{} is here. Install it with: sudo astra-update apply", p.display()), None => println!("astraOS {} is up to date.", os("VERSION_ID")) }),
        "rollback" => root().and_then(|_| before().ok_or("there is no version to go back to".into())).and_then(|v| { back()?; println!("astraOS {v} comes back with the next restart."); Ok(()) }),
        "base" => base(w.get(1).copied(), w.get(2).copied(), yes),
        "status" => { println!("astraOS {} ({})\nChannel: {}\nServer: {}\nBefore: {}", os("VERSION_ID"), if ground::base::of(Path::new("/")) == Some(ground::base::FREETNU) { format!("FreeTNU {}", ground::about::Base::now(Path::new("/")).version) } else { format!("Debian {}, {}", text("/etc/debian_version").trim(), text("/proc/sys/kernel/osrelease").trim()) }, conf("Channel"), conf("Server"), before().unwrap_or("nothing to go back to".into())); Ok(()) } x => Err(format!("“{x}”?\n{USAGE}")),
    }; if let Err(e) = r { if !has("--porcelain") { eprintln!("astra-update: {e}"); } std::process::exit(1); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn a_list() {
        let t = format!("Version: 27.2\nCodename: \nReleased: 2027-01-05\nBundle: astraOS-27.2.astraup\nSize: 300\nSHA256: {}\nNotes: New: things\\nand more\n", "Ab".repeat(32)); let n = read(&t).unwrap(); assert_eq!((n.version.as_str(), n.size, n.notes.as_str(), n.sha256.starts_with("abab")), ("27.2", 300, "New: things\\nand more", true)); assert!(read(&t.replace("astraOS-27.2.a", "../x.a")).is_err() && read(&t.replace("SHA256", "SHA")).is_err()); assert!(newer("27.10", "27.9") && !newer("27.1", "27.1") && newer("27.1", "27.0.9"));
    }
    #[test] fn only_with_our_key() {
        use ed25519_dalek::Signer; let d = std::env::temp_dir().join(format!("astra-up-{}", std::process::id())); let _ = std::fs::create_dir_all(&d); let k = ed25519_dalek::SigningKey::from_bytes(&[7; 32]); let h = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>(); std::fs::write(d.join("a.pub"), format!("# ours\n{}\n", h(k.verifying_key().as_bytes()))).unwrap();
        let s = h(&k.sign(b"x").to_bytes()); assert_eq!(signed(b"x", &format!("{s}\n"), &d).as_deref(), Some("a")); assert!(signed(b"y", &s, &d).is_none() && signed(b"x", "", &d).is_none()); let o = ed25519_dalek::SigningKey::from_bytes(&[8; 32]); assert!(signed(b"x", &h(&o.sign(b"x").to_bytes()), &d).is_none()); let _ = std::fs::remove_dir_all(d);
    }
    #[test] fn what_is_taken_from_a_bundle() {
        let d = std::env::temp_dir().join(format!("astra-un-{}", std::process::id())); let _ = std::fs::create_dir_all(&d); let f = d.join("x.astraup"); { let mut t = tar::Builder::new(std::fs::File::create(&f).unwrap()); for n in ["astraos.deb", "after", "readme", "a/b.deb"] { let mut h = tar::Header::new_gnu(); h.set_size(1); h.set_mode(0o644); t.append_data(&mut h, n, &b"1"[..]).unwrap(); } t.finish().unwrap(); } let l = unpack(&f, &d.join("o")).unwrap(); assert_eq!(l.len(), 1); assert!(d.join("o/after").exists() && !d.join("o/readme").exists()); let _ = std::fs::remove_dir_all(d);
    }
    #[test] fn how_far() { assert_eq!((far("dlstatus:1:50.0:x"), far("pmstatus:x:50.0:y"), far("x")), (Some(0.2), Some(0.7), None)); }
}
