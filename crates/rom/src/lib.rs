//! A new version of astraOS Mobile. As on the computer, GitHub has a signed list of the
//! newest one (`mobile.manifest`), and the file itself comes from the mirror or from GitHub:
//!
//!   astraOS-mobile-27.1.2.astrarom    the image of the system (ext4), packed with zstd
//!
//! It holds the system alone. The drivers of the phone are in an image of their own at /oem
//! (crates/driver) and stay as they are; so do the people's things in /data.
//!
//! The new image is laid down beside the one that runs, looked at once more, and marked
//! (`next`). What starts the system takes it at the next start, keeps the old one, and goes
//! back to it when the new one does not come up (`Rooms`).
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// `mobile.manifest` is there, and `mobile.manifest.sig`.
pub const LIST: &str = "https://github.com/tnuproject/astraos/releases/latest/download/";
/// The key that versions of astraOS are signed with, the same one for computers and phones.
pub const KEY: &str = include_str!("../../../assets/release/astraos.pub");
pub const MIRROR: &str = include_str!("../../../assets/mirror.txt");
type Res<T> = Result<T, String>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct News { pub version: String, pub released: String, pub notes: String, pub bundle: String, pub size: u64, pub sha256: String, /// of the image that is in it
    pub image: u64, pub image_sha256: String, pub android: String, /// the month of Android's own repairs
    pub patch: String }
fn unhex(s: &str) -> Option<Vec<u8>> { let s = s.trim(); (s.len() % 2 == 0 && s.is_ascii()).then(|| (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect())? }
fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn nums(v: &str) -> Vec<u32> { v.trim().split('.').map(|x| x.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0)).collect() }
/// 27.1.10 comes after 27.1.9, and 27.1 is 27.1.0.
pub fn newer(a: &str, than: &str) -> bool { let (mut a, mut b) = (nums(a), nums(than)); let k = a.len().max(b.len()); a.resize(k, 0); b.resize(k, 0); a > b }

/// The list, if it is ours.
pub fn news(list: &[u8], sig: &str, key: &str) -> Res<News> {
    let k: [u8; 32] = key.lines().find(|l| !l.starts_with('#') && !l.trim().is_empty()).and_then(unhex).and_then(|k| k.try_into().ok()).ok_or("no key")?; let s = unhex(sig).and_then(|s| ed25519_dalek::Signature::from_slice(&s).ok()).ok_or("the list is not signed")?;
    ed25519_dalek::VerifyingKey::from_bytes(&k).map_err(|_| "no key")?.verify_strict(list, &s).map_err(|_| "the list is not signed with the key of astraOS")?;
    let t = String::from_utf8_lossy(list); let g = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(':')).unwrap_or("").trim().to_string(); let n = |k: &str| g(k).parse().unwrap_or(0u64);
    let n = News { version: g("Version"), released: g("Released"), notes: g("Notes").replace("\\n", "\n"), bundle: g("Bundle"), size: n("Size"), sha256: g("SHA256").to_lowercase(), image: n("Image-Size"), image_sha256: g("Image-SHA256").to_lowercase(), android: g("Android"), patch: g("Patch") };
    if g("Channel") != "mobile" { return Err("this list is not for phones".into()); }
    if n.version.is_empty() || n.bundle.contains(['/', '\\']) || !n.bundle.ends_with(".astrarom") || n.sha256.len() != 64 || n.image_sha256.len() != 64 || n.size == 0 || n.image < 1 << 20 || n.image > 16 << 30 { return Err("the list cannot be read".into()); } Ok(n)
}
/// Where to fetch it, the best place first.
pub fn places(n: &News) -> Vec<String> { vec![format!("{}/{}", MIRROR.trim().trim_end_matches('/'), n.bundle), format!("https://github.com/tnuproject/astraos/releases/download/v{}/{}", n.version, n.bundle), format!("{LIST}{}", n.bundle)] }

/// Counts and sums what goes through.
struct Sum<W> { to: W, h: Sha256, n: u64 }
impl<W: Write> Write for Sum<W> { fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { let k = self.to.write(b)?; self.h.update(&b[..k]); self.n += k as u64; Ok(k) } fn flush(&mut self) -> std::io::Result<()> { self.to.flush() } }
pub fn sum(p: &Path) -> Res<(u64, String)> { let mut f = std::fs::File::open(p).map_err(|e| format!("{}: {e}", p.display()))?; let mut s = Sum { to: std::io::sink(), h: Sha256::new(), n: 0 }; std::io::copy(&mut f, &mut s).map_err(|e| e.to_string())?; Ok((s.n, hex(&s.h.finalize()))) }

/// The images of a phone: `now.img` runs, `new.img` is on its way, `next.img` is taken at the next start, `old.img` is the one before.
pub struct Rooms { pub at: PathBuf }
impl Rooms {
    pub fn new(at: impl Into<PathBuf>) -> Rooms { Rooms { at: at.into() } }
    pub fn file(&self, n: &str) -> PathBuf { self.at.join(n) }
    /// Unpack a bundle that has come, and have it taken at the next start. `far` hears how far it is (0..=1) and may stop it.
    pub fn lay(&self, bundle: &Path, n: &News, far: &mut dyn FnMut(f32) -> bool) -> Res<()> {
        let e = |e: std::io::Error| e.to_string(); let (size, s) = sum(bundle)?; if (size, s.as_str()) != (n.size, n.sha256.as_str()) { return Err("this is not what was signed".into()); }
        std::fs::create_dir_all(&self.at).map_err(e)?; let to = self.file("new.img"); let r = (|| { let mut z = ruzstd::decoding::StreamingDecoder::new(std::io::BufReader::with_capacity(1 << 20, std::fs::File::open(bundle).map_err(e)?)).map_err(|_| "the version cannot be unpacked")?;
            let mut o = Sum { to: std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(&to).map_err(e)?), h: Sha256::new(), n: 0 }; let mut b = vec![0u8; 1 << 20];
            loop { let k = z.read(&mut b).map_err(|_| "the version cannot be unpacked")?; if k == 0 { break; } o.write_all(&b[..k]).map_err(e)?; if o.n > n.image { return Err("there is more in it than was signed".into()); } if !far(o.n as f32 / n.image as f32) { return Err("stopped".into()); } }
            let (size, s) = (o.n, hex(&o.h.finalize())); let f = o.to.into_inner().map_err(|e| e.to_string())?; f.sync_all().map_err(e)?; if (size, s) != (n.image, n.image_sha256.clone()) { return Err("the system in it is not what was signed".into()); } Ok(()) })();
        if let Err(x) = r { let _ = std::fs::remove_file(&to); return Err(x); }
        // (the mark is the version: written last, so that a half of anything is never started)
        let _ = std::fs::remove_file(self.file("next")); std::fs::rename(&to, self.file("next.img")).map_err(e)?; std::fs::write(self.file("next"), format!("{}\n{} {}\n", n.version, n.image, n.image_sha256)).map_err(e)?; Ok(())
    }
    /// Which version waits for the next start.
    pub fn waits(&self) -> Option<String> { let t = std::fs::read_to_string(self.file("next")).ok()?; let v = t.lines().next()?.trim().to_string(); (!v.is_empty() && self.file("next.img").exists()).then_some(v) }
    /// Before the system starts: which image. A version that came up says so (`up`); one that was tried twice and did not is put away.
    pub fn start(&self) -> Res<PathBuf> {
        let e = |e: std::io::Error| e.to_string(); let (now, old, next) = (self.file("now.img"), self.file("old.img"), self.file("next.img")); let tries = self.file("tries");
        if self.waits().is_some() { let t = std::fs::read_to_string(self.file("next")).unwrap_or_default(); let want = t.lines().nth(1).unwrap_or(""); let (n, s) = sum(&next)?; if format!("{n} {s}") == want { if now.exists() { std::fs::rename(&now, &old).map_err(e)?; } std::fs::rename(&next, &now).map_err(e)?; std::fs::write(&tries, "0").map_err(e)?; let _ = std::fs::rename(self.file("now"), self.file("old")); let _ = std::fs::write(self.file("now"), t.lines().next().unwrap_or("")); } else { let _ = std::fs::remove_file(&next); } let _ = std::fs::remove_file(self.file("next")); }
        else if let Ok(t) = std::fs::read_to_string(&tries) { let t: u32 = t.trim().parse().unwrap_or(0); if t >= 2 && old.exists() { let _ = std::fs::rename(&now, self.file("bad.img")); std::fs::rename(&old, &now).map_err(e)?; let _ = std::fs::remove_file(self.file("bad.img")); let _ = std::fs::remove_file(&tries); let _ = std::fs::rename(self.file("old"), self.file("now")); let _ = std::fs::write(self.file("went-back"), ""); } }
        if let Ok(t) = std::fs::read_to_string(&tries) { let _ = std::fs::write(&tries, (t.trim().parse::<u32>().unwrap_or(0) + 1).to_string()); }
        if now.exists() { Ok(now) } else { Err("there is no system here".into()) }
    }
    /// The system is up and somebody can use it.
    pub fn up(&self, version: &str) { let _ = std::fs::remove_file(self.file("tries")); if self.file("now.img").exists() { let _ = std::fs::write(self.file("now"), version); } }
    /// The version before this one, if it is still there.
    pub fn old(&self) -> Option<String> { if !self.file("old.img").exists() { return None; } std::fs::read_to_string(self.file("old")).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()) }
    /// Back to the version before, at the next start.
    pub fn back(&self) -> Res<()> { if !self.file("old.img").exists() { return Err("there is no version to go back to".into()); } std::fs::write(self.file("tries"), "9").map_err(|e| e.to_string()) }
}

#[cfg(test)]
mod tests {
    use super::*; use ed25519_dalek::Signer;
    fn key() -> (ed25519_dalek::SigningKey, String) { let k = ed25519_dalek::SigningKey::from_bytes(&[5; 32]); let p = format!("# one for trying\n{}\n", hex(k.verifying_key().as_bytes())); (k, p) }
    fn list(b: (u64, String), i: (u64, String)) -> String { format!("Version: 27.1.3\nReleased: 2027-01-02\nChannel: mobile\nBundle: astraOS-mobile-27.1.3.astrarom\nSize: {}\nSHA256: {}\nImage-Size: {}\nImage-SHA256: {}\nAndroid: 17\nPatch: 2026-12-05\nNotes: One\\nTwo\n", b.0, b.1, i.0, i.1) }
    #[test] fn versions() { assert!(newer("27.1.10", "27.1.9") && newer("27.2", "27.1.9") && !newer("27.1", "27.1.0") && !newer("27.1.2", "27.1.2")); }
    #[test] fn only_ours_and_only_for_phones() {
        let (k, p) = key(); let l = list((9, "0a".repeat(32)), (2 << 20, "0b".repeat(32))); let s = |t: &str| hex(&k.sign(t.as_bytes()).to_bytes()); let n = news(l.as_bytes(), &s(&l), &p).unwrap(); assert_eq!((n.version.as_str(), n.notes.as_str(), n.patch.as_str()), ("27.1.3", "One\nTwo", "2026-12-05"));
        assert!(news(l.as_bytes(), &s(&l), KEY).is_err() && news(l.replace("27.1.3", "27.1.4").as_bytes(), &s(&l), &p).is_err()); for x in [l.replace("Channel: mobile", "Channel: linux"), l.replace("astraOS-mobile", "../a"), l.replace(".astrarom", ".zip")] { assert!(news(x.as_bytes(), &s(&x), &p).is_err()); }
        let w = places(&n); assert!(w[0].contains("raynet") && w[1].ends_with("/v27.1.3/astraOS-mobile-27.1.3.astrarom") && w.iter().all(|u| u.starts_with("https://")));
    }
    #[test] fn laid_down_started_and_back_again() {
        let d = std::env::temp_dir().join(format!("astra-rom-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); let r = Rooms::new(d.join("rom")); std::fs::create_dir_all(&r.at).unwrap(); std::fs::write(r.file("now.img"), "the first").unwrap(); assert_eq!(std::fs::read(r.start().unwrap()).unwrap(), b"the first");
        let img: Vec<u8> = (0..3 << 20).map(|i: u32| (i / 7 % 251) as u8).collect(); let b = d.join("b.astrarom"); std::fs::write(&b, ruzstd::encoding::compress_to_vec(&img[..], ruzstd::encoding::CompressionLevel::Fastest)).unwrap(); std::fs::write(d.join("i"), &img).unwrap();
        let n = News { version: "27.1.3".into(), size: sum(&b).unwrap().0, sha256: sum(&b).unwrap().1, image: img.len() as u64, image_sha256: sum(&d.join("i")).unwrap().1, ..Default::default() };
        // what is not what was signed is not laid down, and nothing of it stays
        for x in [News { sha256: "00".repeat(32), ..n.clone() }, News { image: 1 << 20, ..n.clone() }, News { image_sha256: "00".repeat(32), ..n.clone() }] { assert!(r.lay(&b, &x, &mut |_| true).is_err()); } assert!(r.lay(&b, &n, &mut |f| f < 0.5).is_err()); assert!(r.waits().is_none() && !r.file("new.img").exists());
        let mut far = 0.0; r.lay(&b, &n, &mut |f| { far = f; true }).unwrap(); assert!((far - 1.0).abs() < 1e-3); assert_eq!(r.waits().as_deref(), Some("27.1.3")); assert_eq!(std::fs::read(r.file("now.img")).unwrap(), b"the first");
        // it is taken, comes up, and stays
        r.up("27.1.2"); assert_eq!(r.old(), None); assert_eq!(std::fs::read(r.start().unwrap()).unwrap(), img); r.up("27.1.3"); assert_eq!(r.old().as_deref(), Some("27.1.2")); for _ in 0..4 { assert_eq!(std::fs::read(r.start().unwrap()).unwrap(), img); }
        // one that never comes up: after two tries the one before is back
        r.lay(&b, &n, &mut |_| true).unwrap(); std::fs::write(r.file("now.img"), "good").unwrap(); r.start().unwrap(); r.start().unwrap(); assert_eq!(std::fs::read(r.start().unwrap()).unwrap(), b"good"); assert!(r.file("went-back").exists());
        // damaged while it waited: it is not taken
        r.lay(&b, &n, &mut |_| true).unwrap(); std::fs::write(r.file("next.img"), "x").unwrap(); assert_eq!(std::fs::read(r.start().unwrap()).unwrap(), b"good"); let _ = std::fs::remove_dir_all(d);
    }
}
