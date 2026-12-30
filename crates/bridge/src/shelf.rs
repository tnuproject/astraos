//! The versions of astraOS that can be laid on a phone. Each has a card, `build.json`: what is in it, for which phones, and the
//! sums of its files. They lie in a folder on this computer, or on the shelf on the net, whose list is signed.
use crate::{e, net, Res};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)] pub struct Part { pub file: String, pub size: u64, pub sha256: String }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)] #[serde(default)]
pub struct Build { pub version: String, pub released: String, pub notes: String, /// how it gets there: "oneos", beside the system of the maker
    pub way: String, pub phones: Vec<String>, /// the maker's Android that it needs (its number)
    pub sdk: Option<u32>, /// what runs it on the phone, and its image (none: the app has it in itself)
    pub app: Part, pub image: Part, /// so many bytes when it is unpacked
    pub raw: u64, /// where it lies; empty: on the net
    #[serde(skip_deserializing)] pub at: String }
impl Build {
    fn good(&self) -> Res<()> { let f = |p: &Part| !p.file.is_empty() && !p.file.contains(['/', '\\']) && !p.file.starts_with('.') && p.size > 0 && p.sha256.len() == 64; if self.version.is_empty() || self.version.len() > 20 || !f(&self.app) || (!self.image.file.is_empty() && !f(&self.image)) { return Err("the card of this version cannot be read".into()); } if self.way != "oneos" { return Err("this version is laid down in a way that this Astraify does not know: a newer one does".into()); } Ok(()) }
    pub fn size(&self) -> u64 { self.app.size + self.image.size }
}
pub const LIST: &str = "https://github.com/tnuproject/astraos/releases/latest/download/";
/// What lies in a folder.
pub fn here(d: &Path) -> Res<Build> { let mut b: Build = serde_json::from_slice(&std::fs::read(d.join("build.json")).map_err(|_| "there is no version of astraOS for phones in this folder")?).map_err(|_| "the card of this version cannot be read")?; b.good()?; for p in [&b.app, &b.image].into_iter().filter(|p| !p.file.is_empty()) { let n = std::fs::metadata(d.join(&p.file)).map_err(|_| format!("{} is not there", p.file))?.len(); if n != p.size { return Err(format!("{} did not come whole", p.file)); } } b.at = d.display().to_string(); Ok(b) }
/// What is on the net. The list is signed with the key of astraOS, and holds the sums of the rest.
pub fn net_list(base: &str, key: &str) -> Res<Vec<Build>> {
    let one = |n: &str| -> Res<Vec<u8>> { let mut o = vec![]; net::get(&format!("{base}{n}"), &mut o, &mut |n, _| n < 1 << 20)?; Ok(o) }; let l = one("phones.json")?; checked(&l, &String::from_utf8_lossy(&one("phones.json.sig")?), key)?;
    let v: Vec<Build> = serde_json::from_slice(&l).map_err(|_| "the list cannot be read")?; Ok(v.into_iter().filter(|b| b.good().is_ok()).collect())
}
fn checked(l: &[u8], sig: &str, key: &str) -> Res<()> { let un = |s: &str| -> Option<Vec<u8>> { let s = s.trim(); (s.len() % 2 == 0 && s.is_ascii()).then(|| (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect())? }; let k: [u8; 32] = key.lines().find(|l| !l.starts_with('#') && !l.trim().is_empty()).and_then(un).and_then(|k| k.try_into().ok()).ok_or("no key")?; let s = un(sig).and_then(|s| ed25519_dalek::Signature::from_slice(&s).ok()).ok_or("the list is not signed")?; ed25519_dalek::VerifyingKey::from_bytes(&k).map_err(|_| "no key")?.verify_strict(l, &s).map_err(|_| "the list is not signed with the key of astraOS".into()) }
/// Is this what the card says? `far` hears the bytes and may stop it.
pub fn whole(p: &Path, x: &Part, far: &mut dyn FnMut(u64) -> bool) -> Res<()> {
    let mut f = std::fs::File::open(p).map_err(|y| format!("{}: {y}", x.file))?; let mut h = Sha256::new(); let mut b = vec![0; 1 << 20]; let mut n = 0u64; loop { let k = f.read(&mut b).map_err(e)?; if k == 0 { break; } h.update(&b[..k]); n += k as u64; if !far(n) { return Err("stopped".into()); } }
    if n == x.size && h.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>() == x.sha256.to_lowercase() { Ok(()) } else { Err(format!("{} is not what its card says: fetch it once more", x.file)) }
}
/// Where fetched things lie until they are on the phone.
pub fn cache() -> PathBuf { let v = |k: &str| std::env::var_os(k).map(PathBuf::from); let d = if cfg!(windows) { v("LOCALAPPDATA") } else if cfg!(target_os = "macos") { v("HOME").map(|h| h.join("Library/Caches")) } else { v("XDG_CACHE_HOME").or_else(|| v("HOME").map(|h| h.join(".cache"))) }; d.unwrap_or_else(std::env::temp_dir).join("astraify") }
/// A file of a version on this computer, fetched if it is not here yet.
pub fn bring(b: &Build, x: &Part, far: &mut dyn FnMut(u64) -> bool) -> Res<PathBuf> {
    if !b.at.is_empty() { let p = Path::new(&b.at).join(&x.file); whole(&p, x, far)?; return Ok(p); } let d = cache(); std::fs::create_dir_all(&d).map_err(e)?; let p = d.join(&x.file); if p.exists() && whole(&p, x, &mut |_| true).is_ok() { return Ok(p); }
    let half = d.join(format!("{}.part", x.file)); let mut why = String::new(); for u in [format!("{}/{}", rom::MIRROR.trim().trim_end_matches('/'), x.file), format!("https://github.com/tnuproject/astraos/releases/download/v{}/{}", b.version, x.file), format!("{LIST}{}", x.file)] {
        let mut f = std::fs::File::create(&half).map_err(e)?; match net::get(&u, &mut f, &mut |n, _| n <= x.size && far(n)).and_then(|_| whole(&half, x, &mut |_| true)) { Ok(_) => { std::fs::rename(&half, &p).map_err(e)?; return Ok(p); } Err(w) if w == "stopped" && !far(0) => return Err(w), Err(w) => why = w } } let _ = std::fs::remove_file(&half); Err(why)
}
#[cfg(test)]
pub(crate) mod tests { use super::*;
    pub fn folder(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("astra-shelf-{}-{name}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let p = |n: &str, b: &[u8]| { std::fs::write(d.join(n), b).unwrap(); serde_json::json!({ "file": n, "size": b.len(), "sha256": Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect::<String>() }) }; let j = serde_json::json!({ "version": "27.1.2", "way": "oneos", "phones": ["e3q"], "sdk": 37, "app": p("a.apk", b"app"), "image": p("i.img.gz", &[3; 200_000]), "raw": 5 }); std::fs::write(d.join("build.json"), j.to_string()).unwrap(); d }
    #[test] fn a_folder_is_a_version_when_all_of_it_is_there() { let d = folder("a"); let b = here(&d).unwrap(); assert_eq!((b.version.as_str(), b.size()), ("27.1.2", 200_003)); bring(&b, &b.image, &mut |_| true).unwrap(); let mut x = std::fs::read(d.join("i.img.gz")).unwrap(); x[9] = 0; std::fs::write(d.join("i.img.gz"), &x).unwrap(); assert!(bring(&b, &b.image, &mut |_| true).is_err()); std::fs::write(d.join("i.img.gz"), b"short").unwrap(); assert!(here(&d).is_err()); std::fs::remove_dir_all(d).unwrap(); }
    #[test] fn only_our_list() { use ed25519_dalek::Signer; let k = ed25519_dalek::SigningKey::from_bytes(&[5; 32]); let hex = |b: &[u8]| b.iter().map(|b| format!("{b:02x}")).collect::<String>(); let open = format!("# key\n{}\n", hex(k.verifying_key().as_bytes())); let s = hex(&k.sign(b"[]").to_bytes()); assert!(checked(b"[]", &s, &open).is_ok() && checked(b"[1]", &s, &open).is_err() && checked(b"[]", &s, rom::KEY).is_err()); }
}
