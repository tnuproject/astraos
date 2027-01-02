//! An app of astraOS is one file, `Name.apkg`:
//!
//!   "APKG1\n", length of the head (four bytes, little end first), head
//!   (JSON: the manifest and the list of files), the files one after the
//!   other, public key (32 bytes) and signature (64 bytes, Ed25519) of the
//!   SHA-256 of all that comes before them.
//!
//! The signature tells that nobody has changed the app since its maker packed
//! it, and that an update comes from the same maker.
//!
//! An app for phones begins with "APKGP\n" and has `"device": "phone"`; what is
//! in it is an Android app, `app.apk`. An app for computers begins as above:
//! neither can be put on the other, not even on an astraOS from before there
//! were phones. An app that has both has one id and one key for both files.
pub mod android;
pub use ed25519_dalek::SigningKey;
use ed25519_dalek::{Signature, Signer, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Manifest {
    pub id: String, pub name: String, /// the name in other languages
    pub names: BTreeMap<String, String>, pub version: String, pub author: String, pub about: String, /// a picture in the app, or the name of one of the system
    pub icon: String, pub category: String, pub words: Vec<String>, /// kinds of files it opens ("txt", "png")
    pub opens: Vec<String>, /// what it may use: "network", "files", "microphone", "camera", "system", "programs"
    pub allow: Vec<String>, pub hidden: bool, pub developer: bool, /// among the first that the Market shows (the system's own only)
    pub front: bool, /// the oldest astraOS it runs on ("27.2"), if that matters
    pub system: String, pub site: String, /// only for the system's own: a program to run instead of code
    pub run: String, /// "phone", or nothing for a computer
    pub device: String,
    /// only on phones: it waits for messages also while nobody looks (`app.stay()`)
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub stays: bool,
    /// only on phones: "late" when what it may use is asked for once it is wanted, not at the first start
    #[serde(skip_serializing_if = "String::is_empty")]
    pub asks: String,
    /// only on phones: the colour of its buttons and switches ("#25d366"), where the app has one of its own
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tint: String,
    /// the sites it is there for ("tiktok.com", "discord.com/channels", "youtube.com/@"): a link to one of them opens in it
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<String>,
    /// the sites on which it does something for whoever is signed in there ("tiktok.com"): only on their pages may it run anything
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub accounts: Vec<String>,
}
/// Is this address one of the sites an app is there for? "tiktok.com" means every part of it ("vm.tiktok.com") too. How exactly it fits: the longer, the better.
pub fn leads(links: &[String], url: &str) -> Option<usize> {
    let u = url.strip_prefix("https://").or(url.strip_prefix("http://"))?; let (host, way) = u.split_at(u.find(['/', '?', '#']).unwrap_or(u.len())); let host = host.rsplit('@').next()?.split(':').next()?.trim_end_matches('.').to_ascii_lowercase();
    links.iter().filter(|l| { let (h, w) = l.split_at(l.find('/').unwrap_or(l.len())); site(l) && (host == h || host.strip_suffix(h).is_some_and(|x| x.ends_with('.'))) && way.strip_prefix(w).is_some_and(|r| w.is_empty() || w.ends_with(['/', '@']) || r.is_empty() || r.starts_with(['/', '?', '#'])) }).map(|l| l.len()).max()
}
/// A site as it may stand in `links`: a name with a point in it, and perhaps a way.
pub fn site(l: &str) -> bool { let h = l.split('/').next().unwrap_or(""); h.len() > 3 && h.split('.').count() > 1 && h.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')) && !l.contains([' ', '?', '#', '*', '"']) }
#[test] fn links_lead() { let l: Vec<String> = ["tiktok.com", "discord.com/channels", "t.me", "youtube.com/@"].map(String::from).into(); let y = |u| leads(&l, u).is_some();
    assert!(y("https://vm.tiktok.com/ZM1/") && y("https://www.tiktok.com/@a/video/1?x=2") && y("http://tiktok.com") && y("https://TikTok.com/") && y("https://discord.com/channels/1/2") && y("https://t.me/x") && y("https://www.youtube.com/@a/videos"));
    assert!(!y("https://nottiktok.com/") && !y("https://tiktok.com.evil.org/") && !y("https://discord.com/login") && !y("https://discord.com/channelsx") && !y("mailto:a@tiktok.com") && !y("https://tiktok.com@evil.org/") && !y("https://at.me/") && !y("https://youtube.com/") && !y("https://youtube.com/feed"));
    assert!(site("open.spotify.com") && !site("com") && !site("*.x.com") && !site("X.com") && !site("https://x.com")); }
impl Manifest { pub fn phone(&self) -> bool { self.device == PHONE } }
/// What `device` says of an app for phones, and the file in it that is put on the phone.
pub const PHONE: &str = "phone"; pub const ANDROID: &str = "app.apk";
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Entry { name: String, at: u64, len: u64 }
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Head { manifest: Manifest, files: Vec<Entry> }
pub struct Apkg { pub path: PathBuf, pub manifest: Manifest, files: Vec<Entry>, base: u64, end: u64 }
const MAGIC: &[u8] = b"APKG1\n"; const MAGIC_PHONE: &[u8] = b"APKGP\n";
fn bad(s: &str) -> std::io::Error { std::io::Error::new(std::io::ErrorKind::InvalidData, s.to_string()) }

impl Apkg {
    pub fn open(p: &Path) -> std::io::Result<Apkg> {
        let mut f = std::fs::File::open(p)?; let size = f.metadata()?.len(); let mut m = [0u8; 10]; f.read_exact(&mut m)?; let phone = &m[..6] == MAGIC_PHONE; if !phone && &m[..6] != MAGIC { return Err(bad("not an app")); }
        let n = u32::from_le_bytes(m[6..10].try_into().unwrap()) as u64; if n > 1 << 24 || 10 + n + 96 > size { return Err(bad("damaged app")); }
        let mut h = vec![0; n as usize]; f.read_exact(&mut h)?; let h: Head = serde_json::from_slice(&h).map_err(|_| bad("damaged app"))?; let base = 10 + n; let end = size - 96;
        if h.manifest.phone() != phone || phone && !h.files.iter().any(|e| e.name == ANDROID) { return Err(bad("damaged app")); }
        if h.files.iter().any(|e| e.name.starts_with('/') || e.name.split('/').any(|p| p == "..") || e.at.checked_add(e.len).is_none_or(|x| x > end - base)) || h.files.iter().map(|e| e.len as u128).sum::<u128>() > (end - base) as u128 { return Err(bad("damaged app")); }
        Ok(Apkg { path: p.into(), manifest: h.manifest, files: h.files, base, end })
    }
    /// Ten letters that change when anything in the app does: they come from its signature.
    pub fn stamp(&self) -> String { let mut b = vec![]; if let Ok(mut f) = std::fs::File::open(&self.path) { if f.seek(SeekFrom::Start(self.end)).is_ok() { let _ = f.take(96).read_to_end(&mut b); } } digest(&b)[..10].into() }
    pub fn names(&self) -> impl Iterator<Item = &str> { self.files.iter().map(|f| f.name.as_str()) }
    pub fn sizes(&self) -> impl Iterator<Item = (&str, u64)> { self.files.iter().map(|f| (f.name.as_str(), f.len)) }
    pub fn read(&self, name: &str) -> Option<Vec<u8>> { let e = self.files.iter().find(|f| f.name == name)?; let mut f = std::fs::File::open(&self.path).ok()?; f.seek(SeekFrom::Start(self.base + e.at)).ok()?; let mut v = vec![0; e.len as usize]; f.read_exact(&mut v).ok()?; Some(v) }
    /// Who made it, if nobody has changed it since.
    pub fn check(&self) -> Option<String> {
        let b = std::fs::read(&self.path).ok()?; let (body, tail) = b.split_at(self.end as usize); let k = VerifyingKey::from_bytes(tail[..32].try_into().ok()?).ok()?; let s = Signature::from_bytes(tail[32..96].try_into().ok()?);
        k.verify(&Sha256::digest(body), &s).ok()?; Some(hex(&tail[..32]))
    }
    /// Unpack the files into this folder.
    pub fn unpack(&self, to: &Path) -> std::io::Result<()> { for f in &self.files { let p = to.join(&f.name); if let Some(d) = p.parent() { std::fs::create_dir_all(d)?; } std::fs::write(p, self.read(&f.name).ok_or_else(|| bad("damaged app"))?)?; } Ok(()) }
    /// The picture as a file of its own (kept in the user's cache).
    pub fn icon_file(&self) -> Option<String> {
        if !self.manifest.icon.contains('.') { return None; } let t = std::fs::metadata(&self.path).ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs(); let home = std::env::var_os("HOME")?; let d = PathBuf::from(home).join(".cache/astra/icons"); let ext = self.manifest.icon.rsplit('.').next()?; let p = d.join(format!("{}-{t:x}.{ext}", self.manifest.id.replace('/', "_")));
        if !p.exists() { std::fs::create_dir_all(&d).ok()?; std::fs::write(&p, self.read(&self.manifest.icon)?).ok()?; } Some(p.display().to_string())
    }
}
/// The picture that a package brings along, or the name of one of the system's; looked up once for each state of the file.
pub fn picture(p: &Path) -> Option<String> {
    type Seen = std::collections::HashMap<PathBuf, (Option<std::time::SystemTime>, Option<String>)>; thread_local!(static SEEN: std::cell::RefCell<Seen> = Default::default()); let t = std::fs::metadata(p).ok()?.modified().ok();
    if let Some(i) = SEEN.with(|s| s.borrow().get(p).filter(|k| k.0 == t).map(|k| k.1.clone())) { return i; }
    let i = Apkg::open(p).ok().and_then(|a| a.icon_file().map(|f| if p.starts_with("/System") { f } else { format!("shape:{f}") }).or_else(|| Some(a.manifest.icon.clone()).filter(|i| !i.is_empty() && !i.contains(['.', '/'])))); SEEN.with(|s| s.borrow_mut().insert(p.into(), (t, i.clone()))); i
}
/// A name for what is in a file.
pub fn digest(b: &[u8]) -> String { use sha2::Digest; hex(&sha2::Sha256::digest(b)[..20]) }
pub fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
/// The key of a maker of apps; made when it is first needed.
pub fn key(p: &Path) -> std::io::Result<SigningKey> {
    if let Ok(b) = std::fs::read(p) { return Ok(SigningKey::from_bytes(b.as_slice().try_into().map_err(|_| bad("damaged key"))?)); }
    let mut k = [0u8; 32]; getrandom::fill(&mut k).map_err(|_| bad("no key can be made here"))?; if let Some(d) = p.parent() { std::fs::create_dir_all(d)?; }
    use std::io::Write; let mut o = std::fs::OpenOptions::new(); o.write(true).create_new(true); #[cfg(unix)] std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600); o.open(p)?.write_all(&k)?; Ok(SigningKey::from_bytes(&k))
}
pub fn pack(m: &Manifest, files: &[(String, Vec<u8>)], k: &SigningKey, to: &Path) -> std::io::Result<()> {
    let (mut v, mut at) = (vec![], 0u64); for (n, b) in files { v.push(Entry { name: n.clone(), at, len: b.len() as u64 }); at += b.len() as u64; }
    let h = serde_json::to_vec(&Head { manifest: m.clone(), files: v })?; let mut o = Vec::with_capacity(at as usize + h.len() + 128); o.extend(if m.phone() { MAGIC_PHONE } else { MAGIC }); o.extend((h.len() as u32).to_le_bytes()); o.extend(h); for (_, b) in files { o.extend(b); }
    let s = k.sign(&Sha256::digest(&o)); o.extend(k.verifying_key().to_bytes()); o.extend(s.to_bytes()); let t = to.with_extension("part"); std::fs::write(&t, o)?; std::fs::rename(t, to)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn what_phones_are_told_is_not_lost() {
        let m: Manifest = serde_json::from_str(r#"{"id":"x","device":"phone","stays":true,"asks":"late"}"#).unwrap(); let t = serde_json::to_string(&m).unwrap(); assert!(t.contains(r#""stays":true"#) && t.contains(r#""asks":"late""#));
        let t = serde_json::to_string(&Manifest::default()).unwrap(); assert!(!t.contains("stays") && !t.contains("asks"), "an app without them looks as before");
    }
    #[test] fn numbers_began_again() { assert_eq!((level("27.0"), level("27.0.0"), level("27.1.2"), level("27"), level("28.0"), level("")), ("27.6".into(), "27.6".into(), "27.7.2".into(), "27.6".into(), "28.0".into(), String::new())); assert_eq!((needs("27.6"), needs("27.7.2"), needs("27.5.1"), needs("28.1"), needs("")), ("27.0".into(), "27.1.2".into(), String::new(), "28.1".into(), String::new())); assert!(newer(&level("27.0"), "27.5.2") && newer("28.0", &level("27.90"))); assert!(fits("27.5.2") && fits("") && !fits("99")); }
    #[test] fn a_phone_is_no_computer() {
        let d = std::env::temp_dir().join(format!("apkg-p-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let p = d.join("a.apkg"); let k = SigningKey::from_bytes(&[7; 32]); let m = Manifest { id: "a.b".into(), name: "A".into(), device: PHONE.into(), ..Default::default() };
        pack(&m, &[(ANDROID.into(), vec![1, 2, 3])], &k, &p).unwrap(); let a = Apkg::open(&p).unwrap(); assert!(a.manifest.phone() && a.check().is_some()); let b = std::fs::read(&p).unwrap(); assert_ne!(&b[..6], MAGIC);
        // with the beginning of the other kind it is nothing, and without what a phone takes neither
        let mut c = b.clone(); c[..6].copy_from_slice(MAGIC); std::fs::write(&p, c).unwrap(); assert!(Apkg::open(&p).is_err()); pack(&m, &[("main.lyc".into(), vec![1])], &k, &p).unwrap(); assert!(Apkg::open(&p).is_err()); std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn there_and_back() {
        let d = std::env::temp_dir().join(format!("apkg-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let p = d.join("a.apkg"); let k = SigningKey::from_bytes(&[7; 32]);
        pack(&Manifest { id: "a.b".into(), name: "A".into(), ..Default::default() }, &[("main.lyc".into(), vec![1, 2, 3]), ("x/y.txt".into(), b"hello".to_vec())], &k, &p).unwrap();
        let a = Apkg::open(&p).unwrap(); assert_eq!(a.read("x/y.txt").unwrap(), b"hello"); assert!(a.check().is_some()); let mut b = std::fs::read(&p).unwrap(); let n = b.len() - 100; b[n] ^= 1; std::fs::write(&p, b).unwrap(); assert!(Apkg::open(&p).unwrap().check().is_none()); std::fs::remove_dir_all(&d).unwrap();
    }
}

/// Which of two versions is the later one: "1.10" comes after "1.9".
pub fn newer(a: &str, b: &str) -> bool { let n = |s: &str| -> Vec<u64> { s.split(|c: char| !c.is_ascii_digit()).filter_map(|p| p.parse().ok()).collect() }; let (mut a, mut b) = (n(a), n(b)); let k = a.len().max(b.len()); a.resize(k, 0); b.resize(k, 0); a > b }
/// Whether an app that needs this astraOS (or none in particular) runs on the one we belong to.
pub fn fits(system: &str) -> bool { !newer(system, &level(env!("CARGO_PKG_VERSION"))) }
/// The versions of astraOS began again at 27.0 when its source was opened, after
/// 27.5.2 of before. What a package says it needs goes on from there, so that
/// "newer" stays true everywhere: 27.0 is written as 27.6, 27.1 as 27.7.
pub fn level(v: &str) -> String { moved(v, |n| Some(n + 6)) }
/// And back, for people to read. Nothing, if every version of today will do.
pub fn needs(l: &str) -> String { if newer(&level("27.0"), l) { String::new() } else { moved(l, |n| n.checked_sub(6)) } }
fn moved(v: &str, f: impl Fn(u64) -> Option<u64>) -> String { let mut p: Vec<String> = v.trim().split('.').map(String::from).collect(); if p[0] != "27" { return v.trim().into(); } if p.len() < 2 { p.push("0".into()); } match p[1].parse::<u64>().ok().and_then(&f) { Some(n) => p[1] = n.to_string(), None => return v.trim().into() } if p.len() > 2 && p[2] == "0" { p.truncate(2); } p.join(".") }
/// The categories of apps. Programs use many words for the same: these are ours.
pub fn kind(c: &str) -> &'static str { match c.to_lowercase().as_str() { "work" | "productivity" | "office" | "business" => "work", "create" | "graphics" | "photography" | "design" => "create", "media" | "audiovideo" | "audio" | "video" | "music" | "entertainment" => "media", "internet" | "network" | "social" | "news" => "internet", "games" | "game" => "games", "develop" | "development" | "developer" => "develop", "learn" | "education" | "science" => "learn", "system" | "settings" => "system", _ => "tools" } }
