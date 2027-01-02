//! For those who make apps: is the code right, put it into one file, and keep
//! every version of it. Only for the system's own apps (Astra Code).
use crate::kit::{js, reach, Says};
use crate::vm::{Stop, Vm, A, V};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

type Res = Result<V, Stop>;
fn may(vm: &Vm) -> Result<(), Stop> { if vm.host.ours { Ok(()) } else { Err("only the system's own apps make others".into()) } }

/// What was kept: in `.versions` of the app, every file once however often it is the same.
pub mod versions {
    use super::*;
    fn home(d: &Path) -> PathBuf { d.join(".versions") }
    /// Everything of the app, and app.json, but nothing that was made from it.
    fn now(d: &Path) -> BTreeMap<String, Vec<u8>> { let mut n = vec![]; crate::run::list(d, "", &mut n); n.into_iter().filter_map(|n| { let b = std::fs::read(d.join(&n)).ok()?; Some((n, b)) }).collect() }
    pub fn all(d: &Path) -> Vec<Value> { std::fs::read(home(d).join("list.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    pub fn keep(d: &Path, note: &str) -> Result<Value, String> {
        let mut l = all(d); let h = home(d); std::fs::create_dir_all(h.join("files")).map_err(|e| e.to_string())?; let mut files = BTreeMap::new();
        for (n, b) in now(d) { let k = apkg::digest(&b); let p = h.join("files").join(&k); if !p.exists() { std::fs::write(&p, &b).map_err(|e| e.to_string())?; } files.insert(n, k); }
        if l.last().is_some_and(|o| o["files"] == json!(files)) { return Err("No changes since the last version".into()); }
        let m: Value = std::fs::read(d.join("app.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default(); let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |t| t.as_secs_f64().floor());
        let id = l.last().and_then(|o| o["id"].as_u64()).unwrap_or(0) + 1; let v = json!({ "id": id, "note": note, "time": t, "version": m["version"], "files": files }); l.push(v.clone());
        home::files::keep(&h.join("list.json"), &serde_json::to_vec(&l).unwrap()).map_err(|e| e.to_string())?; Ok(v)
    }
    /// The files as they were in this version; none: as they are now.
    fn at(d: &Path, id: Option<u64>) -> Result<BTreeMap<String, Vec<u8>>, String> {
        let Some(id) = id else { return Ok(now(d)) }; if id == 0 { return Ok(Default::default()); } let l = all(d); let v = l.iter().find(|v| v["id"].as_u64() == Some(id)).ok_or("There is no such version")?; let mut o = BTreeMap::new();
        for (n, k) in v["files"].as_object().into_iter().flatten() { let k = k.as_str().unwrap_or(""); if k.contains(['/', '.']) || n.starts_with('/') || n.split('/').any(|p| p == "..") { return Err("The versions of this app are damaged".into()); } o.insert(n.clone(), std::fs::read(home(d).join("files").join(k)).map_err(|_| "A file of this version is missing")?); } Ok(o)
    }
    pub fn changes(d: &Path, from: Option<u64>, to: Option<u64>) -> Result<Vec<Value>, String> {
        let (a, b) = (at(d, from)?, at(d, to)?); let mut o = vec![]; let names: std::collections::BTreeSet<&String> = a.keys().chain(b.keys()).collect();
        for n in names { let (x, y) = (a.get(n), b.get(n)); if x == y { continue; } let kind = if x.is_none() { "new" } else if y.is_none() { "gone" } else { "changed" }; fn words(v: Option<&Vec<u8>>) -> Option<&str> { v.map_or(Some(""), |b| std::str::from_utf8(b).ok().filter(|s| !s.contains('\0'))) } let l = match (words(x), words(y)) { (Some(p), Some(q)) => diff(p, q), _ => vec![] }; let c = |k: &str| l.iter().filter(|l| l["k"] == k).count(); o.push(json!({ "file": n, "kind": kind, "added": c("+"), "gone": c("-"), "lines": l })); } Ok(o)
    }
    /// Back to what it was. What is there now has to be kept before.
    pub fn back(d: &Path, id: u64) -> Result<(), String> { let v = at(d, Some(id))?; for n in now(d).keys() { if !v.contains_key(n) { let _ = std::fs::remove_file(d.join(n)); } } for (n, b) in v { let p = d.join(&n); if let Some(q) = p.parent() { let _ = std::fs::create_dir_all(q); } std::fs::write(&p, b).map_err(|e| format!("{n}: {e}"))?; } Ok(()) }
    /// Lines that went and came, with three around them.
    pub fn diff(a: &str, b: &str) -> Vec<Value> {
        let (x, y): (Vec<&str>, Vec<&str>) = (a.lines().collect(), b.lines().collect()); let head = x.iter().zip(&y).take_while(|(p, q)| p == q).count(); let tail = x[head..].iter().rev().zip(y[head..].iter().rev()).take_while(|(p, q)| p == q).count(); let (p, q) = (&x[head..x.len() - tail], &y[head..y.len() - tail]);
        // (k, line before, line after)
        let mut ops: Vec<(char, usize, usize)> = (0..head).map(|i| (' ', i, i)).collect();
        if p.len() * q.len() > 9_000_000 { ops.extend((0..p.len()).map(|i| ('-', head + i, head))); ops.extend((0..q.len()).map(|i| ('+', head + p.len(), head + i))); } else {
            let w = q.len() + 1; let mut t = vec![0u32; (p.len() + 1) * w]; for i in (0..p.len()).rev() { for j in (0..q.len()).rev() { t[i * w + j] = if p[i] == q[j] { t[(i + 1) * w + j + 1] + 1 } else { t[(i + 1) * w + j].max(t[i * w + j + 1]) }; } }
            let (mut i, mut j) = (0, 0); while i < p.len() || j < q.len() { if i < p.len() && j < q.len() && p[i] == q[j] { ops.push((' ', head + i, head + j)); i += 1; j += 1; } else if i < p.len() && (j >= q.len() || t[(i + 1) * w + j] >= t[i * w + j + 1]) { ops.push(('-', head + i, head + j)); i += 1; } else { ops.push(('+', head + i, head + j)); j += 1; } }
        }
        ops.extend((0..tail).map(|i| (' ', x.len() - tail + i, y.len() - tail + i))); let n = ops.len(); let mut show = vec![false; n]; for (i, o) in ops.iter().enumerate() { if o.0 != ' ' { for s in &mut show[i.saturating_sub(3)..(i + 4).min(n)] { *s = true; } } }
        let mut o = vec![]; let mut skipped = false; for (i, (k, a, b)) in ops.into_iter().enumerate() { if !show[i] { skipped = true; continue; } if skipped && !o.is_empty() { o.push(json!({ "k": "…", "a": "", "b": "", "text": "" })); } skipped = false; o.push(json!({ "k": k.to_string(), "a": if k == '+' { json!("") } else { json!(a + 1) }, "b": if k == '-' { json!("") } else { json!(b + 1) }, "text": if k == '-' { x[a] } else { y[b] } })); } o
    }
}

/// One signed file from a folder. The faults, if there are any, in place of it.
pub fn pack(dir: &Path, key: &Path, to: &Path) -> Result<(), String> { pack_for(dir, key, to, None) }
/// An app of the system itself has the version of that system, and runs on no older one. On phones its name begins with it.astraos.
pub fn pack_for(dir: &Path, key: &Path, to: &Path, system: Option<&str>) -> Result<(), String> {
    let (f, mut m) = crate::run::Files::open(dir)?; if let Some(s) = system { m.version = s.into(); m.system = s.into(); } m.system = apkg::level(&m.system); if m.id.is_empty() || m.name.is_empty() || m.version.is_empty() { return Err("app.json needs id, name and version".into()); }
    if !matches!(m.device.as_str(), "" | "computer" | apkg::PHONE) { return Err("device is \"phone\", \"computer\" or nothing".into()); }
    let made = m.phone() && f.read(apkg::ANDROID).is_some(); let v = if m.run.is_empty() && !made { crate::run::check(&f.code()) } else { vec![] }; if !v.is_empty() { return Err(v.iter().map(|f| format!("{}:{}:{}: {}", f.file, f.line, f.col, f.what)).collect::<Vec<_>>().join("\n")); }
    let mut files: Vec<(String, Vec<u8>)> = f.names().into_iter().filter(|n| n != "app.json").filter_map(|n| { let b = f.read(&n)?; Some((n, b)) }).collect(); if let Some(d) = key.parent() { let _ = std::fs::create_dir_all(d); } let k = apkg::key(key).map_err(|e| format!("{}: {e}", key.display()))?;
    // (an app for phones is one of Android: the code goes into a copy of the player, and outside it stays what the Market shows)
    if m.phone() && !made { let a = apk::make(&player()?, &apk::App { id: droid(&m.id, system.is_some()), name: m.name.clone(), version: m.version.clone(), allow: m.allow.clone(), opens: m.opens.clone(), links: m.links.clone(), icon: picture(&f, &m.icon), files: files.iter().cloned().chain([("app.json".to_string(), serde_json::to_vec(&m).map_err(|e| e.to_string())?)]).collect() }, &k.to_bytes())?; files.retain(|(n, _)| !n.starts_with("src/") && !n.starts_with("lang/") && apk::program(n).is_none()); files.push((apkg::ANDROID.into(), a)); }
    if let Some(d) = to.parent() { let _ = std::fs::create_dir_all(d); } apkg::pack(&m, &files, &k, to).map_err(|e| e.to_string())
}
/// What an app is called where names have parts: one page in the Market, whose app for computers may be called `my-app`, is `app.my_app` there.
pub fn droid(id: &str, ours: bool) -> String {
    if apk::fits(id) { return id.into(); } if ours && !id.contains('.') { return format!("it.astraos.{id}"); }
    let l: Vec<String> = id.split('.').filter(|p| !p.is_empty()).map(|p| { let p: String = p.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect(); if p.starts_with(|c: char| c.is_ascii_alphabetic()) { p } else { format!("a{p}") } }).collect();
    if l.len() > 1 { l.join(".") } else { format!("app.{}", l.concat()) }
}
/// The player for phones (`mobile/android/player`): it comes with Astra Code, or lies where somebody has put it.
fn player() -> Result<Vec<u8>, String> {
    let mut l: Vec<PathBuf> = std::env::var_os("ASTRA_PLAYER").map(PathBuf::from).into_iter().collect(); l.extend(gfx::assets::dir().parent().map(|d| d.join("phone/player.apk"))); l.push("/usr/share/astra/phone/player.apk".into()); l.push(Path::new(&crate::kit::home()).join(".local/share/astra/phone/player.apk"));
    l.iter().find_map(|p| std::fs::read(p).ok()).ok_or_else(|| tongue::t("The part that apps for phones need is not here. It comes with the newest Astra Code."))
}
/// The picture of an app as a file of its own: one that it brings, or one of the system.
pub fn picture(f: &crate::run::Files, icon: &str) -> Option<Vec<u8>> { let b = if icon.contains('.') { f.read(icon)? } else { std::fs::read(gfx::assets::dir().join("icons/png").join(format!("{}.png", if icon.is_empty() { "app" } else { icon }))).ok()? }; if b.starts_with(b"\x89PNG") { return Some(b); } Some(gfx::Image::decode(&b)?.cover(432, 432).png()) }
/// astra platform-tools, for what is done with a phone at the cable.
fn tools() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("ASTRA_TOOLS") { return Some(p.into()); } let n = if cfg!(windows) { "astra.exe" } else { "astra" }; let exe = std::env::current_exe().ok().and_then(|p| p.canonicalize().ok()); let d = exe.as_ref().and_then(|p| p.parent());
    d.map(|d| d.join(n)).into_iter().chain(gfx::assets::dir().parent().map(|d| d.join("phone").join(n))).chain([Path::new("/System/Core").join(n), Path::new("/usr/bin").join(n)]).find(|p| p.is_file())
}
/// The key of whoever makes apps here: made the first time.
pub fn key() -> PathBuf { std::env::var_os("APKG_KEY").map(PathBuf::from).unwrap_or_else(|| Path::new(&crate::kit::home()).join(".config/astra/maker.key")) }

fn n(v: V) -> Option<u64> { v.num().map(|n| n as u64) }
pub const FUNS: &[(&str, fn(&mut Vm, &mut A) -> Res)] = &[
    ("code.check", |vm, a| { may(vm)?; let j = a.at(0).json(); js(move || { let f: Vec<(String, String)> = j.as_array().into_iter().flatten().filter_map(|p| Some((p[0].as_str()?.to_string(), p[1].as_str()?.to_string()))).collect(); if f.is_empty() { return Ok(json!([])); } Ok(crate::run::check(&f).iter().map(|f| json!({ "file": f.file, "line": f.line, "col": f.col, "what": f.what })).collect::<Vec<_>>().into()) }) }),
    ("code.words", |_, _| js(|| Ok(crate::words().iter().map(|w| json!({ "name": w.name, "form": w.form, "about": w.about, "part": w.part })).collect::<Vec<_>>().into()))),
    ("code.runner", |_, _| Ok(std::env::current_exe().map(|p| p.says()).unwrap_or("/System/Core/astra-run".into()).into())),
    ("code.tools", |vm, _| { may(vm)?; Ok(tools().map_or(V::None, |p| p.says().into())) }),
    ("code.pack", |vm, a| { may(vm)?; let (d, t) = (reach(vm, &a.s("", 0))?, reach(vm, &a.s("", 1))?); js(move || { pack(&d, &key(), &t)?; Ok(t.says().into()) }) }),
    ("code.maker", |vm, _| { may(vm)?; js(|| { let p = key(); if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); } let k = apkg::key(&p).map_err(|e| e.to_string())?; Ok(apkg::hex(k.verifying_key().as_bytes()).into()) }) }),
    ("code.versions", |vm, a| { may(vm)?; let d = reach(vm, &a.s("", 0))?; js(move || { let mut l = versions::all(&d); l.reverse(); Ok(l.into()) }) }),
    ("code.keep", |vm, a| { may(vm)?; let (d, t) = (reach(vm, &a.s("", 0))?, a.s("", 1)); js(move || versions::keep(&d, &t)) }),
    ("code.changes", |vm, a| { may(vm)?; let d = reach(vm, &a.s("", 0))?; let (f, t) = (n(a.at(1)), n(a.at(2))); js(move || Ok(versions::changes(&d, f.or(Some(0)), t)?.into())) }),
    ("code.back", |vm, a| { may(vm)?; let d = reach(vm, &a.s("", 0))?; let id = n(a.at(1)).ok_or("which version?")?; js(move || { versions::back(&d, id)?; Ok(Value::Null) }) }),
];
#[cfg(test)]
mod tests {
    use super::versions::*;
    #[test] fn versions_come_back() {
        let d = std::env::temp_dir().join(format!("astra-versions-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(d.join("src")).unwrap(); let w = |n: &str, s: &str| std::fs::write(d.join(n), s).unwrap();
        w("app.json", "{\"version\":\"1.0\"}"); w("src/main.lyra", "a\nb\nc\n"); keep(&d, "one").unwrap(); assert!(keep(&d, "same").is_err()); w("src/main.lyra", "a\nB\nc\nd\n"); w("src/more.lyra", "x"); let c = changes(&d, Some(1), None).unwrap(); assert_eq!((c.len(), c[0]["added"].as_u64(), c[0]["gone"].as_u64(), c[1]["kind"].as_str()), (2, Some(2), Some(1), Some("new")));
        keep(&d, "two").unwrap(); back(&d, 1).unwrap(); assert_eq!(std::fs::read_to_string(d.join("src/main.lyra")).unwrap(), "a\nb\nc\n"); assert!(!d.join("src/more.lyra").exists()); back(&d, 2).unwrap(); assert!(d.join("src/more.lyra").exists()); assert_eq!(all(&d).len(), 2); std::fs::remove_dir_all(&d).unwrap();
    }
}
