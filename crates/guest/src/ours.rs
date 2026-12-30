//! An app of our own kind that did not come through the Market: somebody made
//! it with Astra Code and passed it on. It is looked at closely before it gets
//! a place among the apps.
use apkg::{Apkg, Manifest};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub fn is(head: &[u8]) -> bool { head.starts_with(b"APKG1\n") }
fn all(d: &Path) -> Vec<Apkg> { std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "apkg") && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))).filter_map(|p| Apkg::open(&p).ok()).collect() }
/// An id is a word: it becomes the name of a folder.
fn sound(m: &Manifest) -> bool { let w = |s: &str, n: usize| !s.is_empty() && s.len() <= n && !s.starts_with('.') && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')); w(&m.id, 80) && !m.name.trim().is_empty() && m.name.chars().count() <= 60 && !m.name.chars().any(|c| c.is_control()) }

/// Why this package gets no place, or which app it takes the place of.
fn fits(a: &Apkg, system: &Path, home: &Path) -> Result<Option<Apkg>, &'static str> {
    let Some(by) = a.check() else { return Err("This app was modified after it was signed and will not be opened.") };
    if !sound(&a.manifest) { return Err("This app is damaged.") }
    if a.manifest.phone() { return Err("This app is for phones with astraOS.") }
    if !a.manifest.run.is_empty() || all(system).iter().any(|o| o.manifest.id == a.manifest.id) { return Err("This app uses the name of a system app and will not be opened.") }
    if !apkg::fits(&a.manifest.system) { return Err("This app needs a newer astraOS. Update the system first.") }
    let old = all(home).into_iter().find(|o| o.manifest.id == a.manifest.id); if old.as_ref().is_some_and(|o| o.check().is_some_and(|k| k != by)) { return Err("An app with this name from another developer is already installed. Remove it first.") }
    Ok(old)
}
fn called(m: &Manifest) -> String { let l = std::env::var("ASTRA_LANG").unwrap_or_default(); m.names.get(&l).or(m.names.get(l.split('-').next().unwrap_or(""))).unwrap_or(&m.name).clone() }
pub fn look(p: &Path, system: &Path, home: &Path, v: &mut Value) {
    v["kind"] = "astra".into(); let a = match Apkg::open(p) { Ok(a) => a, Err(_) => { v["wrong"] = "This app is damaged.".into(); return; } }; let m = &a.manifest;
    v["id"] = m.id.clone().into(); v["name"] = called(m).into(); v["by"] = m.author.clone().into(); v["version"] = m.version.clone().into(); v["about"] = m.about.clone().into(); v["allow"] = json!(m.allow); if sound(m) { v["icon"] = apkg::picture(p).unwrap_or_default().into(); }
    match fits(&a, system, home) { Err(e) => v["wrong"] = e.into(), Ok(Some(o)) => v["had"] = o.manifest.version.into(), Ok(None) => {} }
}
pub fn add(p: &Path, system: &Path, home: &Path) -> Result<Value, String> {
    let e = |e: std::io::Error| e.to_string(); std::fs::create_dir_all(home).map_err(e)?; let new = home.join(format!(".{}.new", std::process::id())); std::fs::copy(p, &new).map_err(e)?;
    // (what is looked at is the copy: nobody can change it any more)
    let r = (|| { let a = Apkg::open(&new).map_err(|_| "This app is damaged.")?; let old = fits(&a, system, home)?; let m = a.manifest.clone(); let to: PathBuf = match old { Some(o) => o.path, None => { let n = m.name.replace('/', "-"); let f = home.join(format!("{}.apkg", n.trim_start_matches('.'))); if f.exists() { home.join(format!("{} ({}).apkg", n.trim_start_matches('.'), m.id)) } else { f } } }; std::fs::rename(&new, to).map_err(|e| e.to_string())?; Ok(json!({ "id": m.id, "name": called(&m), "version": m.version, "missing": [] })) })();
    if r.is_err() { let _ = std::fs::remove_file(&new); } r
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn only_what_is_whole() {
        let t = std::env::temp_dir().join(format!("ours-{}", std::process::id())); let _ = std::fs::remove_dir_all(&t); let (sys, home) = (t.join("sys"), t.join("home")); for d in [&sys, &home] { std::fs::create_dir_all(d).unwrap(); }
        let make = |f: &str, id: &str, name: &str, version: &str, key: u8| { let p = t.join(f); let m = Manifest { id: id.into(), name: name.into(), version: version.into(), ..Default::default() }; apkg::pack(&m, &[("src/main.lyra".into(), b"app \"X\"".to_vec())], &apkg::SigningKey::from_bytes(&[key; 32]), &p).unwrap(); p };
        let a = make("a.apkg", "todo", "Todo", "1.0", 1); assert_eq!(add(&a, &sys, &home).unwrap()["id"], "todo"); assert!(home.join("Todo.apkg").exists());
        // the next version of the same maker takes its place, that of another one does not
        let b = make("b.apkg", "todo", "Todo 2", "1.1", 1); let mut v = json!({}); look(&b, &sys, &home, &mut v); assert_eq!((v["had"].as_str(), v["wrong"].as_str()), (Some("1.0"), None)); add(&b, &sys, &home).unwrap(); assert_eq!(all(&home).len(), 1); assert_eq!(all(&home)[0].manifest.version, "1.1");
        assert!(add(&make("c.apkg", "todo", "Todo", "9", 2), &sys, &home).unwrap_err().contains("another developer"));
        // one of the system's names, a name that leads elsewhere, and a changed file
        std::fs::copy(make("s.apkg", "mail", "Mail", "27", 3), sys.join("Mail.apkg")).unwrap(); assert!(add(&make("d.apkg", "mail", "Mail", "1", 1), &sys, &home).is_err()); assert!(add(&make("e.apkg", "../x", "X", "1", 1), &sys, &home).is_err());
        let f = make("f.apkg", "other", "Todo 2", "1", 4); add(&f, &sys, &home).unwrap(); assert_eq!(all(&home).len(), 2); let mut w = std::fs::read(&f).unwrap(); let i = w.len() - 100; w[i] ^= 1; std::fs::write(&f, w).unwrap(); assert!(add(&f, &sys, &home).is_err());
        let m = Manifest { id: "later".into(), name: "Later".into(), version: "1".into(), system: "99.0".into(), ..Default::default() }; let p = t.join("l.apkg"); apkg::pack(&m, &[], &apkg::SigningKey::from_bytes(&[1; 32]), &p).unwrap(); assert!(add(&p, &sys, &home).unwrap_err().contains("newer"));
        assert_eq!(std::fs::read_dir(&home).unwrap().count(), 2); std::fs::remove_dir_all(&t).unwrap();
    }
}
