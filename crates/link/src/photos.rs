//! The pictures of a person, on all their devices. A picture has the name of
//! what is in it, so it goes up only once, and moving it to another folder
//! costs nothing.
use crate::{keys, site::Me, sync::{exchange, gone, put, Items, Kind, Places}};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

const KINDS: &[(&str, &str)] = &[("jpg", "image/jpeg"), ("jpeg", "image/jpeg"), ("png", "image/png"), ("webp", "image/webp"), ("gif", "image/gif"), ("bmp", "image/bmp"), ("heic", "image/heic"), ("avif", "image/avif"), ("mp4", "video/mp4"), ("mov", "video/quicktime"), ("webm", "video/webm"), ("mkv", "video/x-matroska")];
pub fn kind(p: &Path) -> Option<&'static str> { let e = p.extension()?.to_str()?.to_lowercase(); KINDS.iter().find(|k| k.0 == e).map(|k| k.1) }
/// (pictures that came from a phone are there and here already: `phone.rs`)
fn walk(d: &Path, deep: u8, f: &mut dyn FnMut(PathBuf, &std::fs::Metadata)) { if d.join(".phone").exists() { return; } for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if e.file_name().to_string_lossy().starts_with('.') { continue; } let Ok(m) = e.metadata() else { continue }; if m.is_dir() { if deep < 8 { walk(&p, deep + 1, f); } } else if m.is_file() && kind(&p).is_some() { f(p, &m); } } }
fn time(m: &std::fs::Metadata) -> u64 { m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_secs()) }
pub fn stamp(d: &Path) -> u64 { let mut n = 0u64; walk(d, 0, &mut |p, m| { use std::hash::{Hash, Hasher}; let mut h = std::collections::hash_map::DefaultHasher::new(); (p, m.len(), time(m)).hash(&mut h); n = n.wrapping_add(h.finish()); }); n }
/// Small, to show it before it has come.
pub fn small(p: &Path) -> Option<String> { let i = image::ImageReader::open(p).ok()?.with_guessed_format().ok()?.decode().ok()?; let i = i.resize_to_fill(200, 200, image::imageops::FilterType::Triangle).to_rgb8(); let mut b = vec![]; image::codecs::jpeg::JpegEncoder::new_with_quality(&mut b, 72).encode_image(&i).ok()?; Some(format!("data:image/jpeg;base64,{}", base64::Engine::encode(&base64::engine::general_purpose::STANDARD, b))) }
fn sum(p: &Path) -> Option<Vec<u8>> { use sha2::Digest; let mut h = sha2::Sha256::new(); std::io::copy(&mut std::fs::File::open(p).ok()?, &mut h).ok()?; Some(h.finalize().to_vec()) }
/// A place inside the folder of pictures, and nowhere else.
fn inside(d: &Path, r: &str) -> Option<PathBuf> { let p = Path::new(r); (kind(p).is_some() && p.components().all(|c| matches!(c, std::path::Component::Normal(n) if !n.to_string_lossy().starts_with('.')))).then(|| d.join(p)) }
/// If there is another one with this name already: "a 2.jpg".
fn free(p: PathBuf) -> PathBuf { if !p.exists() { return p; } let s = p.file_stem().unwrap_or_default().to_string_lossy().to_string(); let e = p.extension().unwrap_or_default().to_string_lossy().to_string(); (2..).map(|i| p.with_file_name(format!("{s} {i}.{e}"))).find(|q| !q.exists()).unwrap() }
/// To the bin: what was deleted on another device can still be had here.
pub fn bin(home: &Path, p: &Path) -> std::io::Result<()> { let t = home.join(".local/share/Trash"); std::fs::create_dir_all(t.join("files"))?; std::fs::create_dir_all(t.join("info"))?; let to = free(t.join("files").join(p.file_name().unwrap_or_default())); std::fs::rename(p, &to)?; let q: String = p.display().to_string().bytes().map(|b| if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect(); let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs()); let (d, s) = (n / 86400, n % 86400); let (y, m, dd) = day(d as i64); std::fs::write(t.join("info").join(format!("{}.trashinfo", to.file_name().unwrap().to_string_lossy())), format!("[Trash Info]\nPath={q}\nDeletionDate={y:04}-{m:02}-{dd:02}T{:02}:{:02}:{:02}\n", s / 3600, s / 60 % 60, s % 60)) }
fn day(z: i64) -> (i64, i64, i64) { let z = z + 719468; let e = z.div_euclid(146097); let d = z.rem_euclid(146097); let y = (d - d / 1460 + d / 36524 - d / 146096) / 365; let n = d - (365 * y + y / 4 - y / 100); let m = (5 * n + 2) / 153; (y + e * 400 + (m >= 10) as i64, if m < 10 { m + 3 } else { m - 9 }, n - (153 * m + 2) / 5 + 1) }

/// place → (time, size, name)
pub type Index = BTreeMap<String, (u64, u64, String)>;
/// What is in the folder, each picture by the name of what is in it. Only those that are new or different are read.
pub fn index(me: &Me, at: &Places) -> (PathBuf, Index) {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(()); let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let dir = at.folder("Pictures"); let _ = std::fs::create_dir_all(&dir); let ix = at.data().join("id/photos.json"); let old: Index = std::fs::read(&ix).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default(); let mut new = Index::new(); let mut all = vec![]; walk(&dir, 0, &mut |p, m| all.push((p, time(m), m.len()))); all.sort();
    for (p, t, n) in all { if n == 0 || n > 4 << 30 { continue; } let r = p.strip_prefix(&dir).unwrap().to_string_lossy().to_string(); let id = match old.get(&r) { Some(o) if o.0 == t && o.1 == n => o.2.clone(), _ => match sum(&p) { Some(s) => me.name_of(&s), None => continue } }; new.insert(r, (t, n, id)); }
    let _ = put(&ix, &json!(new)); (dir, new)
}
/// For a phone that wants them: a part of the list, the newest first, and whether there is more.
pub fn list(l: &Index, from: usize) -> Value { const MANY: usize = 400; let mut seen = HashSet::new(); let mut a: Vec<(&String, &(u64, u64, String))> = l.iter().filter(|x| seen.insert(&x.1.2)).collect(); a.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(a.0.cmp(b.0))); let more = a.len() > from + MANY; json!({ "list": a.into_iter().skip(from).take(MANY).map(|(p, x)| json!({ "id": x.2, "path": p, "time": x.0, "size": x.1, "kind": kind(Path::new(p)) })).collect::<Vec<_>>(), "more": more }) }
/// Where the one with this name is.
pub fn find(dir: &Path, l: &Index, id: &str) -> Option<PathBuf> { l.iter().find(|x| x.1.2 == id).and_then(|x| inside(dir, x.0)) }
pub fn sync(me: &Me, at: &Places, st: &mut Kind, tell: &dyn Fn(Value)) -> Result<(usize, usize), String> {
    let (dir, new) = index(me, at); let mut here = Items::new(); for (r, (t, n, id)) in &new { let v = json!({ "path": r, "name": Path::new(r).file_name().unwrap_or_default().to_string_lossy(), "kind": kind(Path::new(r)), "time": t, "size": n, "blob": id }); here.entry(id.clone()).or_insert(v); }
    let (mut down, mut up) = (0, 0); let have: HashSet<String> = if here.keys().any(|i| !st.items.contains_key(i)) { me.call("GET", "/api/blob", None)?.as_array().into_iter().flatten().filter_map(|b| b["id"].as_str().map(Into::into)).collect() } else { Default::default() };
    // up, a few at a time so that others see them come
    let mut out = vec![]; let todo: Vec<&String> = here.iter().filter(|(i, v)| st.items.get(*i).is_none_or(|o| o.1 != mark(v))).map(|x| x.0).collect(); let many = todo.len();
    for (c, id) in todo.into_iter().enumerate() { let mut v = here[id].clone(); let p = dir.join(v["path"].as_str().unwrap()); if !have.contains(id) && !st.items.contains_key(id) { let mut f = std::fs::File::open(&p).map_err(|e| e.to_string())?; me.put_file(id, &mut f, v["size"].as_u64().unwrap_or(0))?; tell(json!({ "ev": "far", "kind": "photos", "now": c + 1, "of": many })); } let m = mark(&v); v["thumb"] = small(&p).unwrap_or_default().into(); out.push((id.clone(), st.items.get(id).map_or(0, |o| o.0), Some(v), m)); if out.len() == 8 { let o = std::mem::take(&mut out); let n = one(me, at, &dir, st, o, &here, tell)?; down += n.0; up += n.1; } }
    for (i, r) in gone(st, |i| here.contains_key(i)) { let _ = me.call("DELETE", &format!("/api/blob/{i}"), None); out.push((i, r, None, String::new())); } let n = one(me, at, &dir, st, out, &here, tell)?; if down + n.0 > 0 { tell(json!({ "ev": "news", "with": "photos" })); } Ok((down + n.0, up + n.1))
}
/// Of a picture only its place counts: the small one is made anew everywhere.
fn mark(v: &Value) -> String { keys::hex(&{ use sha2::Digest; sha2::Sha256::digest(format!("{}\n{}", v["path"].as_str().unwrap_or(""), v["blob"].as_str().unwrap_or("")).as_bytes()) }[..12]) }
fn one(me: &Me, at: &Places, dir: &Path, st: &mut Kind, out: Vec<(String, u64, Option<Value>, String)>, here: &Items, tell: &dyn Fn(Value)) -> Result<(usize, usize), String> {
    let known = st.clone(); let r = exchange(me, "photos", st, out, here, &mark, &|ch| { let many = ch.len(); for (c, (id, v)) in ch.iter().enumerate() { let mine = here.get(id).and_then(|v| v["path"].as_str()).map(|p| dir.join(p)); match v {
        None => if let Some(p) = mine { let _ = bin(&at.home, &p); },
        Some(v) => { let Some(to) = inside(dir, v["path"].as_str().unwrap_or("")) else { continue }; if let Some(d) = to.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
            if let Some(m) = mine { if m != to { let _ = std::fs::rename(m, free(to)); } continue; } let part = to.with_file_name(format!(".{id}.part")); { let mut f = std::fs::File::create(&part).map_err(|e| e.to_string())?; if let Err(e) = me.get_file(v["blob"].as_str().unwrap_or(id), &mut f) { let _ = std::fs::remove_file(&part); return Err(e); } if let Some(t) = v["time"].as_u64() { let _ = f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(t)); } } std::fs::rename(&part, free(to)).map_err(|e| e.to_string())?; tell(json!({ "ev": "far", "kind": "photos", "now": c + 1, "of": many })); } } } Ok(()) });
    match r { Ok(r) => Ok((r.0, r.1)), Err(e) => { *st = known; Err(e) } }
}

#[cfg(test)]
mod tests { use super::*;
    #[test] fn what_a_phone_hears_of_the_folder() { let d = std::env::temp_dir().join(format!("astra-pics-{}", std::process::id())); let p = d.join("Pictures"); std::fs::create_dir_all(p.join("Mare")).unwrap(); std::fs::create_dir_all(p.join("Galaxy")).unwrap(); std::fs::write(p.join("Galaxy/.phone"), "").unwrap(); let at = Places { home: d.clone() }; let me = Me { key: keys::b64(&[7; 32]), ..Default::default() };
        let put = |n: &str, b: &[u8], t: u64| { std::fs::write(p.join(n), b).unwrap(); std::fs::File::options().write(true).open(p.join(n)).unwrap().set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(t)).unwrap(); }; put("a.jpg", b"one", 100); put("Mare/b.mp4", b"two!", 300); put("c.png", b"one", 200); put("Galaxy/x.jpg", b"the phone's own", 400); put("notes.txt", b"no", 400);
        let (dir, l) = index(&me, &at); let v = list(&l, 0); let a = v["list"].as_array().unwrap(); assert_eq!(a.iter().map(|x| x["path"].as_str().unwrap()).collect::<Vec<_>>(), ["Mare/b.mp4", "a.jpg"]); assert_eq!((v["more"].clone(), a[0]["kind"].clone(), a[0]["size"].clone()), (json!(false), json!("video/mp4"), json!(4)));
        assert_eq!(find(&dir, &l, a[0]["id"].as_str().unwrap()), Some(p.join("Mare/b.mp4"))); assert_eq!(find(&dir, &l, "nobody"), None); assert!(list(&l, 2)["list"].as_array().unwrap().is_empty()); assert_eq!(index(&me, &at).1, l); std::fs::remove_dir_all(&d).unwrap(); }
}
