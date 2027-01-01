//! astra-guest: programs that were not made for astraOS. It says what a file is,
//! puts it into the person's own folder (nobody needs the rights of the
//! administrator, and nothing of the system is touched), starts it and takes it
//! away again.
//!   look FILE          what it is, as JSON
//!   add FILE           puts it among the apps; says "p 0.42" on its way, then JSON
//!   run ID|FILE [ARG…] starts it
//!   drop ID            takes it away
//!   web [ARG…]         starts the engine of our Browser
//!   steam [ARG…]       starts Steam, with ProtonTNU for games made for Windows
//!   list               all that were added
//! Called `zenity` or `kdialog` it asks what scripts ask with those (ask.rs).
mod ask;
mod deb;
mod elf;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod guard;
mod ours;
mod parts;
mod pe;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// This kind of processor, as Debian calls it and as programs say it of themselves.
const DEB: &str = if cfg!(target_arch = "aarch64") { "arm64" } else { "amd64" };
const ELF: u8 = if cfg!(target_arch = "aarch64") { 183 } else { 62 };
const SELF: &str = "/System/Core/astra-guest";

pub fn home() -> PathBuf { std::env::var_os("HOME").map_or("/tmp".into(), PathBuf::from) }
fn data() -> PathBuf { std::env::var_os("XDG_DATA_HOME").map_or_else(|| home().join(".local/share"), PathBuf::from).join("astra/guests") }
/// The apps that came with the system.
const SYSTEM: &str = "/System/Applications";
fn apps() -> PathBuf { home().join("Applications") }
fn has(p: &str) -> bool { std::env::var("PATH").unwrap_or_default().split(':').any(|d| Path::new(d).join(p).is_file()) }
fn slug(s: &str) -> String { let mut o = String::new(); for c in s.to_lowercase().chars() { if c.is_ascii_alphanumeric() { o.push(c) } else if !o.ends_with('-') { o.push('-') } } let o = o.trim_matches('-').chars().take(48).collect::<String>(); if o.is_empty() { "program".into() } else { o } }
fn head(p: &Path, n: usize) -> Vec<u8> { let mut b = vec![]; if let Ok(f) = std::fs::File::open(p) { let _ = f.take(n as u64).read_to_end(&mut b); } b }
fn entry(t: &str, k: &str) -> Option<String> { t.split("\n[").next()?.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).map(|s| s.trim().to_string()) }
fn say(p: f64) { println!("p {p:.3}"); let _ = std::io::stdout().flush(); }

#[derive(PartialEq, Clone, Copy)]
enum Kind { Ours, Windows, Msi, AppImage, Deb, Flatpak, Other }
fn kind(p: &Path) -> Kind {
    let h = head(p, 512); let e = p.extension().map_or(String::new(), |e| e.to_string_lossy().to_lowercase());
    if ours::is(&h) { Kind::Ours } else if h.starts_with(b"!<arch>\ndebian-binary") { Kind::Deb } else if h.starts_with(b"\x7fELF") && h.get(8..10) == Some(b"AI") { Kind::AppImage } else if h.starts_with(b"MZ") { Kind::Windows } else if e == "msi" && h.starts_with(&[0xd0, 0xcf, 0x11, 0xe0]) { Kind::Msi } else if e == "flatpak" || e == "flatpakref" { Kind::Flatpak } else { Kind::Other }
}
/// A name as a person would write it: "Foo-1.2.3-x86_64.AppImage" → "Foo".
fn plain(p: &Path) -> String { let s = p.file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned()); let mut o = vec![]; for w in s.split(|c: char| matches!(c, '-' | '_' | ' ')) { let l = w.to_lowercase(); if o.is_empty() || !(l.starts_with(|c: char| c.is_ascii_digit()) || l.starts_with('v') && l[1..].starts_with(|c: char| c.is_ascii_digit()) || matches!(l.as_str(), "x86" | "x64" | "x86_64" | "amd64" | "arm64" | "aarch64" | "linux" | "win64" | "win32" | "windows" | "setup" | "installer" | "64bit")) { o.push(w) } else { break } } let n = o.join(" "); let mut c = n.chars(); c.next().map_or(n.clone(), |f| f.to_uppercase().collect::<String>() + c.as_str()) }
fn keep_icon(key: &str, ext: &str, b: &[u8]) -> String { let d = home().join(".cache/astra/guests"); let _ = std::fs::create_dir_all(&d); let p = d.join(format!("{key}.{ext}")); if std::fs::write(&p, b).is_ok() { p.display().to_string() } else { String::new() } }
/// The best of the icons in a package: how good a path is.
fn worth(n: &str, icon: &str) -> i32 { let f = n.rsplit('/').next().unwrap_or(n); let (s, e) = f.rsplit_once('.').unwrap_or((f, "")); if s != icon || !matches!(e, "png" | "svg") { return -1; } if e == "svg" { return 200; } n.split('/').find_map(|d| d.split_once('x')?.0.parse::<i32>().ok()).map_or(if n.contains("pixmaps") { 100 } else { 60 }, |s| s.min(512)) }

fn look(p: &Path) -> Value {
    let k = kind(p); let size = std::fs::metadata(p).map_or(0, |m| m.len()); let mut v = json!({ "file": p.display().to_string(), "name": plain(p), "about": "", "by": "", "version": "", "size": size, "icon": "", "packs": [], "missing": [], "wrong": "" });
    match k {
        Kind::Windows | Kind::Msi => {
            v["kind"] = "windows".into(); if cfg!(target_arch = "aarch64") { v["wrong"] = "Windows programs need a computer with an Intel or AMD processor.".into(); return v; } if !has("wine") { v["packs"] = json!(["wine"]); } if k == Kind::Msi { v["setup"] = true.into(); return v; } let x = pe::read(&head(p, 256 << 20)).unwrap_or_default(); let g = |k: &str| x.words.get(k).cloned().unwrap_or_default();
            // (a program for the old system, for ARM, or not a program at all)
            if x.bits == 0 { v["wrong"] = "This is not a program that this computer can run.".into(); } let n = [g("ProductName"), g("FileDescription")].into_iter().find(|s| !s.is_empty()); if let Some(n) = n { v["name"] = n.into(); } v["by"] = g("CompanyName").into(); v["version"] = g("ProductVersion").into(); let f = p.file_name().map_or(String::new(), |f| f.to_string_lossy().to_lowercase()); let d = g("FileDescription").to_lowercase(); v["setup"] = (f.contains("setup") || f.contains("install") || d.contains("setup") || d.contains("install")).into(); v["console"] = x.console.into(); if let Some(b) = &x.icon { v["icon"] = keep_icon(&key(p), "png", b).into(); }
        }
        Kind::Deb => {
            v["kind"] = "linux".into(); let c = match deb::control(p) { Ok(c) => c, Err(e) => { v["wrong"] = e.into(); return v; } }; let g = |k: &str| c.get(k).cloned().unwrap_or_default();
            if ![DEB, "all"].contains(&g("architecture").as_str()) { v["wrong"] = "This program was made for another kind of computer.".into(); } v["id"] = slug(&g("package")).into(); v["version"] = g("version").into(); v["by"] = g("maintainer").split('<').next().unwrap_or("").trim().into(); v["about"] = g("description").lines().next().unwrap_or("").into();
            let f = deb::few(p, |n| n.starts_with("usr/share/applications/") && n.ends_with(".desktop") || (n.starts_with("usr/share/icons/") || n.starts_with("usr/share/pixmaps/") || n.starts_with("opt/") && n.contains("icon")) && (n.ends_with(".png") || n.ends_with(".svg"))); let mut l: Vec<&(String, Vec<u8>)> = f.iter().filter(|x| x.0.ends_with(".desktop")).collect(); l.sort_by_key(|x| (x.0.len(), &x.0)); // (the app itself has the shortest name; "foo-settings" lies beside it)
            let d = l.iter().map(|x| String::from_utf8_lossy(&x.1).into_owned()).find(|t| entry(t, "NoDisplay").as_deref() != Some("true"));
            if let Some(d) = d { if let Some(n) = entry(&d, "Name") { v["name"] = n.into(); } if let Some(i) = entry(&d, "Icon") { let i = i.rsplit('/').next().unwrap_or(&i).trim_end_matches(".png").trim_end_matches(".svg").to_string(); if let Some(b) = f.iter().filter(|x| worth(&x.0, &i) >= 0).max_by_key(|x| worth(&x.0, &i)) { v["icon"] = keep_icon(&key(p), b.0.rsplit('.').next().unwrap_or("png"), &b.1).into(); } } } else { v["name"] = g("package").into(); v["wrong"] = "There is no app in this package, only parts for other programs.".into(); }
            let id = v["id"].as_str().unwrap_or("").to_string(); if let Some(o) = meta(&id) { v["had"] = o["version"].clone(); }
        }
        Kind::AppImage => {
            v["kind"] = "linux".into(); v["once"] = true.into(); let h = head(p, 64); if h.get(10) != Some(&2) { v["wrong"] = "This program is packed in an old way that is not known here.".into(); } if !fits(p, &h) { v["wrong"] = "This program was made for another kind of computer.".into(); }
            // what it says of itself
            let t = home().join(".cache/astra/guests").join(format!("{}.look", key(p))); { let _ = std::fs::remove_dir_all(&t); if squash(p, &t, &["*.desktop", ".DirIcon", "*.png", "*.svg"]) { let l = pointed(&t); if !l.is_empty() { squash(p, &t, &l.iter().map(|x| x.as_str()).collect::<Vec<_>>()); } let (n, i, about) = inside(&t); if !n.is_empty() { v["name"] = n.into(); } v["about"] = about.into(); if let Some(i) = i { if let Ok(b) = std::fs::read(&i) { let e = if b.starts_with(b"\x89PNG") { "png" } else { "svg" }; v["icon"] = keep_icon(&key(p), e, &b).into(); } } } let _ = std::fs::remove_dir_all(&t); }
            let id = slug(v["name"].as_str().unwrap_or("")); if let Some(o) = meta(&id) { v["had"] = o["version"].clone(); } v["id"] = id.into();
        }
        Kind::Ours => ours::look(p, Path::new(SYSTEM), &apps(), &mut v), Kind::Flatpak => v["kind"] = "flatpak".into(), Kind::Other => { v["kind"] = "no".into(); v["wrong"] = "This is not a program that can be opened here.".into(); }
    }
    v
}
fn key(p: &Path) -> String { use std::hash::{Hash, Hasher}; let mut h = std::collections::hash_map::DefaultHasher::new(); p.hash(&mut h); std::fs::metadata(p).ok().map(|m| (m.len(), m.modified().ok())).hash(&mut h); format!("{:016x}", h.finish()) }
fn meta(id: &str) -> Option<Value> { if id.is_empty() || id.contains('/') || id.starts_with('.') { return None; } serde_json::from_slice(&std::fs::read(data().join(id).join("about.json")).ok()?).ok() }
/// The files in an AppImage begin where the program in front of them ends. (That one may be of 32 bits.)
fn front(h: &[u8]) -> Option<u64> { if h.len() < 64 { return None; } let n = |o: usize, l: usize| h[o..o + l].iter().rev().fold(0u64, |a, b| a << 8 | *b as u64); Some(if h[4] == 1 { n(32, 4) + n(46, 2) * n(48, 2) } else { n(40, 8) + n(58, 2) * n(60, 2) }) }
/// Is what an AppImage brings made for this processor? Many for 64-bit ARM have a program of 32 bits in front, which is not needed here.
fn fits(p: &Path, h: &[u8]) -> bool {
    if h.get(18) == Some(&ELF) { return true; } if ELF != 183 || h.get(18) != Some(&40) { return false; } let t = home().join(".cache/astra/guests").join(format!("{}.kind", key(p))); let _ = std::fs::remove_dir_all(&t);
    fn any(d: &Path, deep: u8) -> bool { std::fs::read_dir(d).into_iter().flatten().flatten().any(|e| { let f = e.path(); match e.file_type() { Ok(k) if k.is_dir() => deep > 0 && any(&f, deep - 1), Ok(k) if k.is_file() => { let h = head(&f, 20); h.starts_with(b"\x7fELF") && h.get(18) == Some(&ELF) } _ => false } }) }
    let r = squash(p, &t, &["AppRun", "AppRun.wrapped", "usr/bin/*"]) && any(&t, 3); let _ = std::fs::remove_dir_all(&t); r
}
fn squash(p: &Path, to: &Path, only: &[&str]) -> bool { let Some(off) = front(&head(p, 64)) else { return false }; if let Some(d) = to.parent() { let _ = std::fs::create_dir_all(d); } let mut c = Command::new("unsquashfs"); c.args(["-f", "-no-progress", "-no-xattrs", "-o"]).arg(off.to_string()).arg("-d").arg(to).arg(p).args(only); c.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success() || !only.is_empty()) && to.exists() }
/// The pictures at the top of an AppImage are often only links to where they are: those places, if they are not unpacked yet.
fn pointed(d: &Path) -> Vec<String> {
    let mut o = vec![]; for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let mut f = e.path(); for _ in 0..4 {
        let Ok(l) = std::fs::read_link(&f) else { break }; let mut at: Vec<String> = f.parent().and_then(|x| x.strip_prefix(d).ok()).into_iter().flat_map(|x| x.iter()).map(|x| x.to_string_lossy().into_owned()).collect(); let mut ok = !l.is_absolute();
        for c in l.components() { match c { std::path::Component::Normal(n) => at.push(n.to_string_lossy().into_owned()), std::path::Component::ParentDir => ok &= at.pop().is_some(), _ => {} } } let n = at.join("/");
        if !ok || n.is_empty() || n.contains(['*', '?', '[', '\\']) { break; } f = d.join(&n); if std::fs::symlink_metadata(&f).is_err() { if !o.contains(&n) { o.push(n); } break; }
    } } o
}
/// Name, icon and a line about it, from the top of an unpacked AppImage.
fn inside(d: &Path) -> (String, Option<PathBuf>, String) {
    let l: Vec<PathBuf> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).collect(); let t = l.iter().find(|p| p.extension().is_some_and(|e| e == "desktop")).and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default(); let n = entry(&t, "Icon").unwrap_or_default(); let real = |p: PathBuf| std::fs::canonicalize(&p).ok().filter(|r| r.is_file() && std::fs::canonicalize(d).is_ok_and(|d| r.starts_with(d)));
    let i = [format!("{n}.svg"), format!("{n}.png"), ".DirIcon".into()].into_iter().filter_map(|f| real(d.join(f))).max_by_key(|p| if p.extension().is_some_and(|e| e == "svg") { u64::MAX } else { std::fs::metadata(p).map_or(0, |m| m.len()) }); (entry(&t, "Name").unwrap_or_default(), i, entry(&t, "Comment").unwrap_or_default())
}
fn add(p: &Path) -> Result<Value, String> {
    let k = kind(p); if k == Kind::Ours { return ours::add(p, Path::new(SYSTEM), &apps()); } let v = look(p); if v["wrong"] != "" { return Err(v["wrong"].as_str().unwrap_or("").into()); } let id = v["id"].as_str().filter(|i| !i.is_empty()).ok_or("This cannot be added")?.to_string(); let d = data(); let new = d.join(format!(".{id}.new")); let _ = std::fs::remove_dir_all(&new); let root = new.join("root"); std::fs::create_dir_all(&new).map_err(|e| e.to_string())?;
    let gone = |e: String| { let _ = std::fs::remove_dir_all(d.join(format!(".{id}.new"))); Err(e) }; let mut m = json!({ "id": id, "name": v["name"], "version": v["version"], "about": v["about"], "by": v["by"] }); let text;
    match k {
        Kind::Deb => { if let Err(e) = deb::unpack(p, &root, &mut |x| say(x * 0.5)) { return gone(e); } let a = root.join("usr/share/applications"); let mut l: Vec<String> = std::fs::read_dir(&a).into_iter().flatten().flatten().filter_map(|e| std::fs::read_to_string(e.path()).ok()).filter(|t| entry(t, "NoDisplay").as_deref() != Some("true") && entry(t, "Exec").is_some()).collect(); l.sort_by_key(|t| entry(t, "Name").as_deref() != v["name"].as_str()); let Some(t) = l.into_iter().next() else { return gone("There is no app in this package.".into()) }; m["kind"] = "deb".into(); m["exec"] = entry(&t, "Exec").unwrap_or_default().into(); let x = m["exec"].as_str().unwrap_or("").to_string(); let want = || missing(&root, &x); let mut left = want();
            if !left.is_empty() { println!("s Getting what it needs…"); let first = deb::control(p).ok().map_or(String::new(), |c| [c.get("pre-depends"), c.get("depends")].into_iter().flatten().cloned().collect::<Vec<_>>().join(", ")); if let Err(e) = parts::fetch(&first, &root, &want, &mut |x| say(0.5 + x * 0.45)) { eprintln!("{e}"); m["offline"] = true.into(); } left = want(); }
            m["missing"] = json!(left); parts::schemas(&root); text = t; }
        Kind::AppImage => { say(0.1); if !squash(p, &root, &[]) || !root.join("AppRun").exists() { return gone("This program could not be unpacked.".into()); } say(0.9); m["kind"] = "appimage".into(); let e = std::fs::read_dir(&root).into_iter().flatten().flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "desktop")); text = e.and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default(); let _ = std::fs::set_permissions(&root, std::os::unix::fs::PermissionsExt::from_mode(0o755)); }
        _ => return gone("This cannot be added".into()),
    }
    let old = d.join(&id); let mut icon = "app".to_string(); if let Some(i) = v["icon"].as_str().filter(|i| !i.is_empty()) { let e = i.rsplit('.').next().unwrap_or("png"); if std::fs::copy(i, new.join(format!("icon.{e}"))).is_ok() { icon = old.join(format!("icon.{e}")).display().to_string(); } }
    let g = |k: &str| entry(&text, k).filter(|v| !v.is_empty()).map_or(String::new(), |v| format!("{k}={v}\n")); let name = v["name"].as_str().unwrap_or(&id).to_string(); std::fs::write(new.join(format!("{id}.desktop")), format!("[Desktop Entry]\nType=Application\nName={name}\nIcon={icon}\nExec={SELF} run {id} %U\n{}{}{}{}{}", g("Categories"), g("MimeType"), g("Keywords"), g("StartupWMClass"), g("Terminal"))).map_err(|e| e.to_string())?; std::fs::write(new.join("about.json"), m.to_string()).map_err(|e| e.to_string())?;
    let was = d.join(format!(".{id}.old")); let _ = std::fs::remove_dir_all(&was); let _ = std::fs::rename(&old, &was); if let Err(e) = std::fs::rename(&new, &old) { let _ = std::fs::rename(&was, &old); return gone(e.to_string()); } let _ = std::fs::remove_dir_all(&was); link(&name, &old.join(format!("{id}.desktop"))); say(1.0); Ok(m)
}
/// All apps have their place in Applications, these too.
fn link(name: &str, to: &Path) { let _ = std::fs::create_dir_all(apps()); let l = apps().join(format!("{}.desktop", name.replace('/', "-"))); if std::fs::symlink_metadata(&l).is_ok_and(|m| m.file_type().is_symlink()) { let _ = std::fs::remove_file(&l); } let _ = std::os::unix::fs::symlink(to, &l); }
fn unlink(d: &Path) { for e in std::fs::read_dir(apps()).into_iter().flatten().flatten() { if std::fs::read_link(e.path()).is_ok_and(|t| t.starts_with(d)) { let _ = std::fs::remove_file(e.path()); } } }
/// All libraries below a folder, by name.
fn libs(d: &Path) -> std::collections::HashMap<String, PathBuf> { fn all(d: &Path, v: &mut std::collections::HashMap<String, PathBuf>, deep: u32) { if deep > 8 { return; } for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let n = e.file_name().to_string_lossy().into_owned(); if e.file_type().is_ok_and(|t| t.is_dir()) { all(&e.path(), v, deep + 1) } else if n.contains(".so") { v.insert(n, e.path()); } } } let mut v = Default::default(); all(d, &mut v, 0); v }
/// The libraries of the system, as programs find them without being told where.
fn ours() -> std::collections::HashSet<String> { let t = concat_lib(); ["/usr/lib", "/usr/lib64", "/usr/local/lib", t.as_str()].iter().flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.contains(".so")).collect() }
fn concat_lib() -> String { format!("/usr/lib/{}-linux-gnu", std::env::consts::ARCH) }
/// Is this package of Debian part of the system?
fn here(n: &str) -> bool { ours().iter().any(|l| parts::fits(n, l)) }
/// Libraries that are neither in the package nor in what we have.
fn missing(root: &Path, exec: &str) -> Vec<String> {
    let w = words(exec); let Some(x) = w.iter().find(|w| !w.contains('=') && *w != "env") else { return vec![] }; let mut p = if x.starts_with('/') { root.join(&x[1..]) } else { root.join("usr/bin").join(x) }; for _ in 0..8 { match std::fs::read_link(&p) { Ok(t) if t.is_absolute() => p = root.join(t.strip_prefix("/").unwrap_or(&t)), Ok(t) => p = p.parent().unwrap_or(root).join(t), Err(_) => break } }
    // (what the package brings is looked into as well; a program made with Qt also loads what draws its windows)
    let own = libs(root); let have = ours(); let mut q = vec![p]; q.extend(own.iter().filter(|l| l.0.starts_with("libqxcb")).map(|l| l.1.clone())); let mut seen = std::collections::HashSet::new(); let mut v = vec![];
    while let Some(p) = q.pop() { for n in elf::needs(&p) { if n.starts_with("ld-linux") || !seen.insert(n.clone()) { continue; } match own.get(&n) { Some(p) => q.push(p.clone()), None if have.contains(&n) => {} None => v.push(n) } } } v
}
/// The words of an Exec line, without the places for files.
fn words(s: &str) -> Vec<String> { let mut v = vec![]; let mut w = String::new(); let (mut q, mut any) = (false, false); let mut i = s.chars(); while let Some(c) = i.next() { match c { '"' => { q = !q; any = true; } '\\' => if let Some(c) = i.next() { w.push(c) }, ' ' if !q => { if any || !w.is_empty() { v.push(std::mem::take(&mut w)); any = false; } } c => w.push(c) } } if any || !w.is_empty() { v.push(w); } v.retain(|w| !(w.len() == 2 && w.starts_with('%'))); v }

/// A room that is the system itself, with the files of the package above them:
/// a program finds its own in /usr and /opt, and nothing is written there.
fn room(root: &Path) -> Command {
    let mut c = Command::new("bwrap"); c.args(["--dev-bind", "/", "/"]);
    for d in ["usr", "opt"] { let (own, sys) = (root.join(d), format!("/{d}")); if own.is_dir() && Path::new(&sys).is_dir() { c.args(["--overlay-src", &sys, "--overlay-src"]).arg(&own).args(["--ro-overlay", &sys]); } }
    c.args(["--unsetenv", "LD_LIBRARY_PATH"]); c
}
/// An AppImage is unpacked once and started from there, which is quicker than
/// opening it anew each time; what has not been used for a month goes.
fn unpacked(p: &Path) -> Result<PathBuf, String> {
    let d = home().join(".cache/astra/run"); let to = d.join(key(p)); let now = std::time::SystemTime::now();
    for e in std::fs::read_dir(&d).into_iter().flatten().flatten() { let old = std::fs::metadata(e.path().join(".used")).or_else(|_| e.metadata()).and_then(|m| m.modified()).ok().and_then(|t| now.duration_since(t).ok()).is_some_and(|t| t.as_secs() > 30 * 86400); if old && e.path() != to { let _ = std::fs::remove_dir_all(e.path()); } }
    if !to.join("AppRun").exists() { let new = d.join(format!(".{}.{}", key(p), std::process::id())); let _ = std::fs::remove_dir_all(&new); if !squash(p, &new, &[]) || std::fs::symlink_metadata(new.join("AppRun")).is_err() { let _ = std::fs::remove_dir_all(&new); return Err("This program could not be unpacked.".into()); } let _ = std::fs::set_permissions(&new, std::os::unix::fs::PermissionsExt::from_mode(0o755)); let _ = std::fs::remove_dir_all(&to); if std::fs::rename(&new, &to).is_err() { let _ = std::fs::remove_dir_all(&new); } }
    let _ = std::fs::write(to.join(".used"), ""); Ok(to)
}
/// Starts what lies unpacked in a folder, as its own beginning would have done.
fn apprun(root: &Path, file: Option<&Path>, args: &[String]) -> Command { let mut c = Command::new(root.join("AppRun")); c.args(args).env("APPDIR", root).env_remove("LD_LIBRARY_PATH"); if let Some(f) = file { c.env("APPIMAGE", f).env("ARGV0", f); } c }
/// Wine, with its folder made ready and letters as large as the desktop's.
fn wine() -> Result<(), String> {
    if !has("wine") { return Err("Install “Programs for Windows” from the Market first.".into()); } let p = std::env::var_os("WINEPREFIX").map_or_else(|| home().join(".wine"), PathBuf::from); let quiet = |a: &[&str]| { let _ = Command::new("wine").args(a).env("WINEDLLOVERRIDES", "mscoree,mshtml,winemenubuilder.exe=").env("WINEDEBUG", "-all").stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status(); }; if !p.join("system.reg").exists() { quiet(&["wineboot", "-i"]); }
    let dpi = (std::env::var("ASTRA_SCALE").ok().and_then(|s| s.parse::<f32>().ok()).unwrap_or(1.0).clamp(1.0, 4.0) * 96.0).round() as u32; let mark = p.join(".astra-dpi"); if std::fs::read_to_string(&mark).ok().and_then(|s| s.trim().parse().ok()) != Some(dpi) { quiet(&["reg", "add", "HKCU\\Control Panel\\Desktop", "/v", "LogPixels", "/t", "REG_DWORD", "/d", &dpi.to_string(), "/f"]); let _ = std::fs::write(&mark, dpi.to_string()); } Ok(())
}
fn run(what: &str, args: &[String]) -> Result<i32, String> {
    let code = |mut c: Command| -> Result<i32, String> { Err(c.exec().to_string()) };
    if let Some(m) = meta(what) {
        let d = data().join(what); let root = d.join("root");
        if m["kind"] == "appimage" { return code(apprun(&root, None, args)); } let mut c = room(&root); c.args(words(m["exec"].as_str().unwrap_or(""))).args(args); return code(c);
    }
    if what.contains(":\\") {
        wine()?; if let (true, Some(w)) = (what.to_lowercase().ends_with(".lnk"), unix(what).and_then(|p| way(&std::fs::read(p).ok()?))) { let mut c = Command::new("wine"); c.arg(&w.to).args(&w.args).args(args).env("WINEDEBUG", "-all"); if let Some(d) = unix(&w.dir).or_else(|| Some(unix(&w.to)?.parent()?.to_path_buf())) { c.current_dir(d); } return code(c); }
        let mut c = Command::new("wine"); c.arg("start").arg("/wait").arg(what).args(args).env("WINEDEBUG", "-all"); c.status().map_err(|e| e.to_string())?; let _ = Command::new("wineserver").arg("-w").env("WINEDEBUG", "-all").status(); return Ok(0);
    }
    let p = Path::new(what); match kind(p) {
        Kind::Windows | Kind::Msi => { wine()?; let p = std::fs::canonicalize(p).map_err(|e| e.to_string())?; let mut c = Command::new("wine"); if kind(&p) == Kind::Msi { c.args(["msiexec", "/i"]); } c.arg(&p).args(args).current_dir(p.parent().unwrap_or(Path::new("/"))).env("WINEDEBUG", "-all"); let s = c.status().map_err(|e| e.to_string())?; settle(1800, &|| false); Ok(s.code().unwrap_or(1)) }
        Kind::AppImage => { let p = std::fs::canonicalize(p).map_err(|e| e.to_string())?; code(apprun(&unpacked(&p)?, Some(&p), args)) } _ => Err("This is not a program that can be opened here.".into()),
    }
}
/// The engine of our Browser: that of Firefox, as Debian and FreeTNU keep it up to date.
const ENGINE: [&str; 2] = ["/usr/lib/firefox-esr/firefox-esr", "/usr/lib/firefox/firefox"];
/// Where the two bases of astraOS have a program: the first that is there.
fn first<'a>(l: &[&'a str]) -> Option<&'a str> { l.iter().copied().find(|p| Path::new(p).exists()) }
fn web(args: &[String]) -> Result<i32, String> {
    // A name of its own (windows, and who is asked to open one more page) and a
    // folder of its own: a Firefox beside it is another program, also while both run.
    let own = [("MOZ_ALLOW_DOWNGRADE", "1"), ("MOZ_APP_REMOTINGNAME", "planet"), ("MOZ_DESKTOP_FILE_NAME", "planet")]; let p = pages(&home()); let _ = std::fs::create_dir_all(&p);
    let Some(engine) = first(&ENGINE).filter(|e| *e == ENGINE[0] || !Path::new("/usr/bin/dpkg").exists()) else { return Err(Command::new("/System/Core/astra-run").args(["/System/Applications/Browser.apkg", "--window"]).exec().to_string()); };
    // 1: without what an older version left in its stores; 2: the processor draws; 3: and through X11
    guard::run("browser", 4, |n| { let mut c = Command::new(engine); c.arg("--profile").arg(&p).args(args).envs(own).env("MOZ_CRASHREPORTER_DISABLE", "1"); if n > 0 { c.arg("--purgecaches"); } if n > 1 { c.env("LIBGL_ALWAYS_SOFTWARE", "1").env("MOZ_X11_EGL", "0"); } if n > 2 { c.env("MOZ_ENABLE_WAYLAND", "0").env("GDK_BACKEND", "x11"); } c })
}
/// Steam, as Debian brings it: it keeps what somebody had before (its folder ~/.steam
/// says where that is). Games for Windows run with ProtonTNU until their owner chooses
/// otherwise; that is written down before Steam reads it, and never while it runs.
fn steam(args: &[String]) -> Result<i32, String> {
    let h = home(); let own = h.join(".steam/steam"); let had = h.join(".local/share/Steam"); if !own.exists() && had.join("steam.sh").exists() { let _ = std::fs::create_dir_all(h.join(".steam")); let _ = std::fs::remove_file(&own); let _ = std::os::unix::fs::symlink(&had, &own); }
    let program = first(&["/usr/games/steam", "/usr/bin/steam"]).unwrap_or("/usr/games/steam"); let at = std::fs::canonicalize(&own).unwrap_or_else(|_| if program == "/usr/bin/steam" { had.clone() } else { h.join(".steam/debian-installation") }); let runs = std::fs::read_to_string(h.join(".steam/steam.pid")).ok().and_then(|p| std::fs::read_to_string(format!("/proc/{}/comm", p.trim())).ok()).is_some_and(|c| c.to_lowercase().contains("steam"));
    if !runs && Path::new("/usr/share/steam/compatibilitytools.d/protontnu").is_dir() { let _ = Command::new("python3").args(["/System/Library/Astra/linux/proton-default", "protontnu", "1"]).arg(h.join(".local/share/astra/proton")).arg(at.join("config/config.vdf")).stdin(std::process::Stdio::null()).status(); }
    // 1: its pages are not drawn by the card; 2: the program itself is fetched anew (games and settings stay)
    guard::run("steam", 3, |n| { let mut c = Command::new(program); if n > 0 { c.arg("-cef-disable-gpu"); } if n > 1 { c.arg("--reset"); } c.args(args); c })
}
/// Where bookmarks, passwords and pages lie: where they always were for those
/// who have used it before 27.0.10, else in a place that no Firefox looks into.
fn pages(home: &Path) -> PathBuf {
    let own = home.join(".local/share/astra/planet"); if own.is_dir() { return own; } let d = home.join(".mozilla/firefox"); let of = |f: &str| std::fs::read_to_string(d.join(f)).unwrap_or_default();
    profile(&of("installs.ini"), &of("profiles.ini")).map(|p| d.join(p)).filter(|p| p.is_dir()).unwrap_or(own)
}
/// The folder the browser of the system keeps things in.
fn profile(installs: &str, profiles: &str) -> Option<String> {
    let get = |t: &str, k: &str| t.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).map(|v| v.trim().to_string()); let of = profiles.split("\n[").map(|s| s.trim_start_matches('[')).find(|s| s.starts_with("Install") && get(s, "Default").is_some()).unwrap_or(""); if let Some(p) = get(installs, "Default").or_else(|| get(of, "Default")) { return Some(p); }
    let l: Vec<&str> = profiles.split("\n[").filter(|s| s.trim_start_matches('[').starts_with("Profile")).collect(); l.iter().find(|s| get(s, "Default").as_deref() == Some("1")).or(l.first()).and_then(|s| get(s, "Path"))
}
#[test] fn the_folder_of_the_browser() {
    let p = "[Profile1]\nName=default\nIsRelative=1\nPath=a.default\nDefault=1\n\n[Profile0]\nName=default-release\nIsRelative=1\nPath=b.default-release\n\n[General]\nVersion=2\n"; assert_eq!(profile("[4F96D1932A9F858E]\nDefault=b.default-release\nLocked=1\n", p).as_deref(), Some("b.default-release")); assert_eq!(profile("", p).as_deref(), Some("a.default")); assert_eq!(profile("", &format!("[Install4F96D1932A9F858E]\nDefault=b.default-release\nLocked=1\n\n{p}")).as_deref(), Some("b.default-release")); assert_eq!(profile("", ""), None);
    let h = std::env::temp_dir().join(format!("astra-pages-{}", std::process::id())); let _ = std::fs::remove_dir_all(&h); assert_eq!(pages(&h), h.join(".local/share/astra/planet"));
    let old = h.join(".mozilla/firefox/a.default"); std::fs::create_dir_all(&old).unwrap(); std::fs::write(h.join(".mozilla/firefox/profiles.ini"), "[Profile0]\nPath=a.default\nDefault=1\n").unwrap(); assert_eq!(pages(&h), old); std::fs::create_dir_all(h.join(".local/share/astra/planet")).unwrap(); assert_eq!(pages(&h), h.join(".local/share/astra/planet")); let _ = std::fs::remove_dir_all(&h);
}
/// The shortcuts that Wine has told us about.
fn shortcuts() -> Vec<PathBuf> { fn find(d: &Path, v: &mut Vec<PathBuf>) { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() { find(&p, v) } else if p.extension().is_some_and(|x| x == "desktop") { v.push(p) } } } let mut l = vec![]; find(&home().join(".local/share/applications/wine/Programs"), &mut l); l.sort(); l }
/// An installer often goes on in a program of its own: new apps are looked for
/// until nothing of Windows runs any more, or for `most` seconds if others stay open.
fn settle(most: u64, enough: &dyn Fn() -> bool) {
    let mut w = Command::new("wineserver").arg("-w").env("WINEDEBUG", "-all").stdin(std::process::Stdio::null()).spawn().ok(); let mut was = None; let t = std::time::Instant::now();
    loop { let over = w.as_mut().is_none_or(|w| !matches!(w.try_wait(), Ok(None))) || t.elapsed().as_secs() > most || enough(); let now: Vec<_> = shortcuts().into_iter().map(|p| (std::fs::metadata(&p).and_then(|m| m.modified()).ok(), p)).collect(); if over || was.as_ref() != Some(&now) { sweep(); was = Some(now); } if over { break; } std::thread::sleep(std::time::Duration::from_millis(1200)); }
    if let Some(mut w) = w { let _ = w.kill(); let _ = w.wait(); }
}
/// Programs for Windows put shortcuts into the start menu: each gets a place
/// among the apps, and loses it when the shortcut is gone.
fn sweep() {
    let d = data(); let mut keep = vec![];
    for p in shortcuts() { let Ok(t) = std::fs::read_to_string(&p) else { continue }; let name = entry(&t, "Name").unwrap_or_default(); let low = name.to_lowercase(); if name.is_empty() || ["uninstall", "disinstalla", "readme", "website", "help", "license"].iter().any(|w| low.contains(w)) { continue; } let Some(x) = words(&words(&entry(&t, "Exec").unwrap_or_default()).join("\u{1}").replace(' ', "\\ ").replace('\u{1}', " ")).into_iter().find(|w| w.contains(":\\")) else { continue };
        // (Wine leaves its entry when the shortcut has been removed)
        if x.to_lowercase().ends_with(".lnk") && unix(&x).is_none() { let _ = std::fs::remove_file(&p); continue; }
        let id = format!("win-{}", slug(&name)); keep.push(id.clone()); let to = d.join(&id); let _ = std::fs::create_dir_all(&to); let icon = entry(&t, "Icon").unwrap_or_default(); let class = entry(&t, "StartupWMClass").map_or(String::new(), |c| format!("StartupWMClass={c}\n")); let _ = std::fs::write(to.join("about.json"), json!({ "id": id, "name": name, "kind": "windows", "path": x }).to_string());
        let f = to.join(format!("{id}.desktop")); let new = !f.exists(); let _ = std::fs::write(&f, format!("[Desktop Entry]\nType=Application\nName={name}\nIcon={}\nExec={SELF} run \"{}\"\n{class}", own_icon(&x, &to).unwrap_or_else(|| best_icon(&icon)), x.replace('\\', "\\\\"))); if new { link(&name, &f); } }
    for e in std::fs::read_dir(&d).into_iter().flatten().flatten() { let n = e.file_name().to_string_lossy().into_owned(); if n.starts_with("win-") && !keep.contains(&n) { unlink(&e.path()); let _ = std::fs::remove_dir_all(e.path()); } }
}
/// Where a path of Windows is among our files.
fn unix(w: &str) -> Option<PathBuf> { let (d, r) = w.split_once(":\\")?; let p = std::env::var_os("WINEPREFIX").map_or_else(|| home().join(".wine"), PathBuf::from).join("dosdevices").join(format!("{}:", d.to_lowercase())); r.split('\\').filter(|x| !x.is_empty()).try_fold(p, |p, n| { let q = p.join(n); if q.exists() { return Some(q); } std::fs::read_dir(&p).ok()?.flatten().find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(n)).map(|e| e.path()) }) }
/// Where a shortcut leads: the program, what it is given, and where it starts.
struct Way { to: String, args: Vec<String>, dir: String }
fn way(b: &[u8]) -> Option<Way> {
    let n = |o: usize| Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?) as usize); let h = |o: usize| Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?) as usize); if n(0)? != 0x4c { return None; }
    // (a shortcut that an installer watches over names no program of its own: Wine opens it)
    let f = n(0x14)?; if f & 0x1000 != 0 || f & 2 == 0 { return None; } let mut at = 0x4c; if f & 1 != 0 { at += 2 + h(at)?; }
    let to = if n(at + 4)? >= 0x24 && n(at + 0x1c)? != 0 { let s = at + n(at + 0x1c)?; String::from_utf16_lossy(&b.get(s..)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect::<Vec<_>>()) } else { let s = at + n(at + 16)?; String::from_utf8_lossy(&b.get(s..)?.iter().copied().take_while(|c| *c != 0).collect::<Vec<_>>()).into_owned() };
    at += n(at)?; let wide = f & 0x80 != 0; let mut said = [String::new(), String::new(), String::new(), String::new()]; for (i, s) in said.iter_mut().enumerate() { if f & (4 << i) == 0 { continue; } let l = h(at)?; at += 2; let d = b.get(at..at + if wide { l * 2 } else { l })?; at += d.len(); *s = if wide { String::from_utf16_lossy(&d.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) } else { String::from_utf8_lossy(d).into_owned() }; }
    let [_, _, dir, args] = said; if to.is_empty() { None } else { Some(Way { to, args: parted(&args), dir }) }
}
/// The words of a command of Windows: `\` is a letter there, and only quotes keep words together.
fn parted(s: &str) -> Vec<String> { let mut v = vec![]; let mut w = String::new(); let (mut q, mut any) = (false, false); for c in s.chars() { match c { '"' => { q = !q; any = true; } ' ' | '\t' if !q => { if any || !w.is_empty() { v.push(std::mem::take(&mut w)); any = false; } } c => w.push(c) } } if any || !w.is_empty() { v.push(w); } v }
/// The picture of the program itself is larger than what Wine makes of it.
fn own_icon(x: &str, to: &Path) -> Option<String> { let p = unix(x)?; let p = if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) { unix(&way(&std::fs::read(&p).ok()?)?.to)? } else { p }; let b = pe::read(&head(&p, 256 << 20))?.icon?; let f = to.join("icon.png"); std::fs::write(&f, b).ok()?; Some(f.display().to_string()) }
fn best_icon(n: &str) -> String { if n.starts_with('/') { return n.into(); } for s in ["256x256", "128x128", "96x96", "64x64", "48x48", "32x32"] { let p = home().join(format!(".local/share/icons/hicolor/{s}/apps/{n}.png")); if p.exists() { return p.display().to_string(); } } "app".into() }
/// How Windows calls the program with this name in its list of what can be removed.
fn remover(name: &str) -> Option<String> { let o = Command::new("wine").args(["uninstaller", "--list"]).env("WINEDEBUG", "-all").stdin(std::process::Stdio::null()).output().ok()?; which(&format!("{}\n{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)), name) }
fn which(list: &str, name: &str) -> Option<String> { let n = name.to_lowercase(); let l: Vec<(&str, String)> = list.lines().filter_map(|l| { let (k, d) = l.trim().split_once("|||")?; Some((k, d.trim().to_lowercase())) }).collect(); let one = |f: &dyn Fn(&str) -> bool| { let mut i = l.iter().filter(|e| !e.1.is_empty() && f(&e.1)); match (i.next(), i.next()) { (Some(e), None) => Some(e.0.to_string()), _ => None } }; one(&|d| d == n).or_else(|| one(&|d| d.starts_with(&n) || n.starts_with(d))) }
fn drop_(id: &str) -> Result<(), String> { let m = meta(id).ok_or("There is no such program")?; if m["kind"] == "windows" { let mut c = Command::new("wine"); c.arg("uninstaller"); if let Some(k) = remover(m["name"].as_str().unwrap_or("")) { c.args(["--remove", &k]); } let _ = c.env("WINEDEBUG", "-all").stdin(std::process::Stdio::null()).status(); settle(90, &|| !data().join(id).exists()); return if data().join(id).exists() { Err("The app is still installed. Its uninstaller did not finish.".into()) } else { Ok(()) }; } let d = data().join(id); unlink(&d); std::fs::remove_dir_all(&d).map_err(|e| e.to_string()) }
fn main() {
    // (it is also what `zenity` and `kdialog` are here)
    if let Some(n) = std::env::args().next().as_deref().and_then(|a| a.rsplit('/').next()).filter(|n| matches!(*n, "zenity" | "kdialog")) { std::process::exit(ask::run(n, &std::env::args().skip(1).collect::<Vec<_>>())); }
    let a: Vec<String> = std::env::args().skip(1).collect(); if let [k, n, r @ ..] = &a[..] { if k == "as" { std::process::exit(ask::run(n, r)); } } let s = |i: usize| a.get(i).map_or("", |s| s.as_str()); let r = match s(0) {
        "look" => { println!("{}", look(Path::new(s(1)))); Ok(0) } "add" => add(Path::new(s(1))).map(|m| { println!("{m}"); 0 }), "run" if a.len() > 1 => run(s(1), &a[2..]), "web" => web(&a[1..]), "steam" => steam(&a[1..]), "drop" => drop_(s(1)).map(|_| 0), "sweep" => { sweep(); Ok(0) }
        "list" => { let l: Vec<Value> = std::fs::read_dir(data()).into_iter().flatten().flatten().filter_map(|e| meta(&e.file_name().to_string_lossy())).collect(); println!("{}", Value::from(l)); Ok(0) } _ => Err("astra-guest look|add|run|drop|list".into()),
    }; std::process::exit(match r { Ok(c) => c, Err(e) => { eprintln!("{e}"); 1 } })
}

#[cfg(test)]
mod tests { use super::*;
    #[test] fn where_the_files_begin() {
        let mut h = [0u8; 64]; h[4] = 2; h[40..48].copy_from_slice(&1000u64.to_le_bytes()); h[58] = 64; h[60] = 10; assert_eq!(front(&h), Some(1640)); let mut h = [0u8; 64]; h[4] = 1; h[32..36].copy_from_slice(&1000u32.to_le_bytes()); h[46] = 40; h[48] = 10; assert_eq!(front(&h), Some(1400)); assert_eq!(front(&h[..30]), None);
    }
    #[test] fn pictures_that_are_links() {
        use std::os::unix::fs::symlink; let d = std::env::temp_dir().join(format!("guest-links-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); symlink("a.png", d.join(".DirIcon")).unwrap(); symlink("usr/share/icons/a.png", d.join("a.png")).unwrap(); assert_eq!(pointed(&d), ["usr/share/icons/a.png"]);
        symlink("../../etc/passwd", d.join("b.png")).unwrap(); symlink("/etc/passwd", d.join("c.png")).unwrap(); assert_eq!(pointed(&d), ["usr/share/icons/a.png"]); std::fs::create_dir_all(d.join("usr/share/icons")).unwrap(); std::fs::write(d.join("usr/share/icons/a.png"), "x").unwrap(); assert!(pointed(&d).is_empty()); std::fs::remove_dir_all(&d).unwrap();
    }
    #[test] fn names() { for (a, b) in [("Foo-1.2.3-x86_64.AppImage", "Foo"), ("krita-5.2.6.appimage", "Krita"), ("My Game Setup.exe", "My Game"), ("vlc-3.0.21-win64.exe", "Vlc")] { assert_eq!(plain(Path::new(a)), b); } assert_eq!(slug("Visual Studio Code!"), "visual-studio-code"); }
    #[test] fn shortcuts() {
        assert_eq!(parted(r#""C:\a b\" /x "" c"#), [r"C:\a b\", "/x", "", "c"]); let mut b = vec![0u8; 0x4c]; b[0] = 0x4c; b[0x14] = 0x83 | 0x30; b.extend([4, 0, 9, 9, 0, 0]); let p = br"C:\P\q.exe"; let mut i = vec![0u8; 0x1c]; i[0] = 0x1c + p.len() as u8 + 2; i[4] = 0x1c; i[8] = 1; i[16] = 0x1c; i.extend(p); i.extend([0, 0]); b.extend(i);
        for s in [r"C:\P", r#"-a "b c""#] { b.extend((s.len() as u16).to_le_bytes()); b.extend(s.encode_utf16().flat_map(|c| c.to_le_bytes())); } let w = way(&b).unwrap(); assert_eq!((w.to.as_str(), w.dir.as_str(), w.args), (r"C:\P\q.exe", r"C:\P", vec!["-a".to_string(), "b c".to_string()])); for n in 0..b.len() { let _ = way(&b[..n]); }
    }
    #[test] fn removers() { let l = "Q|||Quaderno 1.2\r\n{AB-1}|||Taccuino\n{C}|||Wine Mono\n"; assert_eq!(which(l, "Quaderno").as_deref(), Some("Q")); assert_eq!(which(l, "taccuino").as_deref(), Some("{AB-1}")); assert_eq!(which(l, "Other"), None); assert_eq!(which("a|||Foo 1\nb|||Foo 2", "Foo"), None); }
    #[test] fn exec() { assert_eq!(words("env A=b \"/opt/My App/run\" --x %U"), ["env", "A=b", "/opt/My App/run", "--x"]); }
    #[test] fn icons() { assert!(worth("usr/share/icons/hicolor/256x256/apps/foo.png", "foo") > worth("usr/share/icons/hicolor/48x48/apps/foo.png", "foo")); assert_eq!(worth("usr/share/icons/hicolor/48x48/apps/bar.png", "foo"), -1); }
    /// A small package made here, for each way of packing that needs no other program.
    #[test] fn a_package() { made_for(DEB, ""); made_for(if DEB == "arm64" { "amd64" } else { "arm64" }, "This program was made for another kind of computer."); }
    fn made_for(arch: &str, wrong: &str) {
        let mut t = tar::Builder::new(vec![]); let c = format!("Package: foo\nVersion: 1.0\nArchitecture: {arch}\nMaintainer: Some One <x@example.org>\nDescription: A thing\n more\n"); let mut put = |n: &str, b: &[u8]| { let mut h = tar::Header::new_gnu(); h.set_size(b.len() as u64); h.set_mode(0o755); h.set_cksum(); t.append_data(&mut h, n, b).unwrap(); }; put("./control", c.as_bytes()); let ctl = t.into_inner().unwrap(); let mut z = flate2::write::GzEncoder::new(vec![], Default::default()); z.write_all(&ctl).unwrap(); let ctl = z.finish().unwrap();
        let mut t = tar::Builder::new(vec![]); let mut put = |n: &str, b: &[u8]| { let mut h = tar::Header::new_gnu(); h.set_size(b.len() as u64); h.set_mode(0o755); h.set_cksum(); t.append_data(&mut h, n, b).unwrap(); }; put("./usr/bin/foo", b"#!/bin/sh\n"); put("./usr/share/applications/foo-settings.desktop", b"[Desktop Entry]\nName=Foo Settings\nExec=foo --settings\nIcon=foo\n"); put("./usr/share/applications/foo.desktop", b"[Desktop Entry]\nName=Foo App\nExec=foo %U\nIcon=foo\n"); let body = t.into_inner().unwrap(); let mut x = vec![]; lzma_rs::xz_compress(&mut &body[..], &mut x).unwrap();
        let mut d = b"!<arch>\n".to_vec(); for (n, b) in [("debian-binary", b"2.0\n".to_vec()), ("control.tar.gz", ctl), ("data.tar.xz", x)] { d.extend(format!("{n:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n", 0, 0, 0, "100644", b.len()).bytes()); d.extend(&b); if b.len() % 2 == 1 { d.push(b'\n'); } }
        let f = std::env::temp_dir().join(format!("guest-{}-{arch}", std::process::id())); let _ = std::fs::remove_dir_all(&f); std::fs::create_dir_all(&f).unwrap(); let p = f.join("foo.deb"); std::fs::write(&p, d).unwrap(); let v = look(&p); assert_eq!((v["name"].as_str(), v["version"].as_str(), v["by"].as_str(), v["wrong"].as_str()), (Some("Foo App"), Some("1.0"), Some("Some One"), Some(wrong))); deb::unpack(&p, &f.join("root"), &mut |_| ()).unwrap(); assert!(f.join("root/usr/bin/foo").exists()); std::fs::remove_dir_all(&f).unwrap();
    }
}
