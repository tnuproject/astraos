//! astra-release: makes a version of astraOS known.
//!
//!   astra-release key                     a new key (once in the life of the system)
//!   astra-release make --version 27.0 --bundle FILE [--iso FILE or SIZE:SHA256] [--notes TEXT or FILE]
//!                      [--channel linux] [--variant NAME] [--build ID] [--arch aarch64] [--rom FILE] --out FOLDER
//!
//! --arch aarch64: the version for 64-bit ARM. Its files have -aarch64 in their
//! names, and computers of that kind ask for linux-aarch64.manifest.
//! --channel mobile: astraOS Mobile. Its bundle (.astrarom) has the system of a phone in it, and
//! --rom FILE is the rom.json that was made with it: what is in the bundle once it is unpacked.
//! --channel stable: what an astraOS from before 27.1 asks for, whose kernel was
//! FreeTNU. Its bundle (.tnuup) makes it one on Linux.
//!
//! The key is in keys/astraos-ota.key (or in ASTRA_OTA_KEY) and never leaves
//! this computer (tools/sign.sh), or is a secret of the workflow that builds
//! versions: computers take only what was signed with it.
use ed25519_dalek::{Signer, SigningKey};
use std::io::Write;
use std::path::{Path, PathBuf};

const KEY: &str = "keys/astraos-ota.key"; const PUB: &str = "assets/release/astraos.pub";
fn die(s: impl std::fmt::Display) -> ! { eprintln!("astra-release: {s}"); std::process::exit(1) }
fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
fn unhex(s: &str) -> Option<Vec<u8>> { let s = s.trim(); if s.len() % 2 != 0 || !s.is_ascii() { return None; } (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect() }
fn key() -> SigningKey { let t = std::env::var("ASTRA_OTA_KEY").ok().or_else(|| std::fs::read_to_string(KEY).ok()).unwrap_or_else(|| die(format!("there is no key: {KEY}"))); SigningKey::from_bytes(&unhex(&t).and_then(|b| b.try_into().ok()).unwrap_or_else(|| die("this is not a key"))) }
fn sum(p: &Path) -> (u64, String) { use sha2::Digest; let mut f = std::fs::File::open(p).unwrap_or_else(|e| die(format!("{}: {e}", p.display()))); let mut d = sha2::Sha256::new(); let n = std::io::copy(&mut f, &mut d).unwrap_or_else(|e| die(e)); (n, hex(&d.finalize())) }
fn today() -> String { let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64 / 86400 + 719_468; let e = d.div_euclid(146_097); let o = d.rem_euclid(146_097); let y = (o - o / 1460 + o / 36524 - o / 146_096) / 365; let n = o - (365 * y + y / 4 - y / 100); let m = (5 * n + 2) / 153; let (day, mon) = (n - (153 * m + 2) / 5 + 1, if m < 10 { m + 3 } else { m - 9 }); format!("{}-{mon:02}-{day:02}", y + e * 400 + (mon <= 2) as i64) }

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned(); let must = |k: &str| get(k).unwrap_or_else(|| die(format!("{k} is missing")));
    match a.first().map(|s| s.as_str()) {
        Some("key") => {
            if Path::new(KEY).exists() || Path::new(PUB).exists() { die("there is a key already: computers trust only that one"); } let mut b = [0u8; 32]; getrandom::fill(&mut b).unwrap(); let k = SigningKey::from_bytes(&b);
            use std::os::unix::fs::OpenOptionsExt; let _ = std::fs::create_dir_all("keys"); std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(KEY).and_then(|mut f| writeln!(f, "{}", hex(&b))).unwrap_or_else(|e| die(e));
            let _ = std::fs::create_dir_all("assets/release"); std::fs::write(PUB, format!("# The key that versions of astraOS are signed with\n{}\n", hex(k.verifying_key().as_bytes()))).unwrap_or_else(|e| die(e)); println!("{KEY} (keep a copy in a safe place: without it no computer can be updated any more)\n{PUB}");
        }
        Some("make") => {
            let k = key(); let pubs = std::fs::read_to_string(PUB).unwrap_or_default(); if std::env::var("ASTRA_OTA_KEY").is_err() && !pubs.contains(&hex(k.verifying_key().as_bytes())) { die(format!("this key does not belong to {PUB}: computers would refuse the version")); }
            let out = PathBuf::from(must("--out")); std::fs::create_dir_all(&out).unwrap_or_else(|e| die(e)); let v = must("--version"); let ch = get("--channel").unwrap_or("linux".into()); let var = get("--variant").unwrap_or_default(); let arch = get("--arch").unwrap_or("x86_64".into()); let tail = match arch.as_str() { "x86_64" => "", "aarch64" => "-aarch64", a => die(format!("--arch {a}?")) }; let line = if var.is_empty() { format!("{ch}{tail}") } else { format!("{ch}{tail}-{var}") };
            let put = |from: String, name: String| -> (String, u64, String) { let to = out.join(&name); let id = |p: &Path| { use std::os::unix::fs::MetadataExt; std::fs::metadata(p).ok().map(|m| (m.dev(), m.ino())) }; if id(Path::new(&from)) != id(&to) { let _ = std::fs::remove_file(&to); std::fs::copy(&from, &to).unwrap_or_else(|e| die(format!("{from}: {e}"))); } let (n, s) = sum(&to); if n < if name.ends_with(".tnuup") { 1 << 16 } else { 1 << 20 } { die(format!("{name} has only {n} bytes")); } (name, n, s) };
            let b = must("--bundle"); let end = Path::new(&b).extension().map(|e| e.to_string_lossy().to_string()).filter(|e| if ch == "mobile" { e == "astrarom" } else { e == "tnuup" || e == "astraup" }).unwrap_or_else(|| die("a bundle ends in .astraup, in .tnuup for the astraOS of before, and in .astrarom for phones")); let b = put(b, if ch == "mobile" { format!("astraOS-mobile-{v}.{end}") } else { format!("astraOS-{v}{tail}.{end}") }); let mut m = format!("Version: {v}\nCodename: {}\nReleased: {}\nChannel: {ch}\nBuild: {}\n", get("--codename").unwrap_or_default(), today(), get("--build").unwrap_or_default()); if !tail.is_empty() { m += &format!("Architecture: {arch}\n"); } if !var.is_empty() { m += &format!("Variant: {var}\n"); } m += &format!("Bundle: {}\nSize: {}\nSHA256: {}\n", b.0, b.1, b.2);
            if ch == "mobile" { m += &rom(&std::fs::read_to_string(must("--rom")).unwrap_or_else(|e| die(e)), &v).unwrap_or_else(|e| die(e)); }
            if let Some(i) = get("--iso") { let i = match known(&i) { Some((n, s)) => (format!("astraOS-{v}{tail}.iso"), n, s), None => put(i, format!("astraOS-{v}{tail}.iso")) }; m += &format!("ISO: {}\nISO-Size: {}\nISO-SHA256: {}\n", i.0, i.1, i.2); } m += &format!("Notes: {}\n", notes(&get("--notes").unwrap_or(format!("astraOS {v}"))));
            std::fs::write(out.join(format!("{line}.manifest")), &m).unwrap_or_else(|e| die(e)); std::fs::write(out.join(format!("{line}.manifest.sig")), format!("{}\n", hex(&k.sign(m.as_bytes()).to_bytes()))).unwrap_or_else(|e| die(e)); print!("{m}");
        }
        _ => die("key or make"),
    }
}
/// What a phone has to find in the bundle. One that is signed with the keys that everybody has goes to nobody:
/// any app could say that it belongs to the system.
fn rom(j: &str, v: &str) -> Result<String, String> {
    let j: serde_json::Value = serde_json::from_str(j).map_err(|e| e.to_string())?; let g = |k: &str| j[k].as_str().unwrap_or("").to_string(); if g("version") != v { return Err(format!("the system says that it is {}, not {v}", g("version"))); } if g("arch") != "arm64" { return Err("phones are arm64".into()); }
    if g("keys") != "astraos" { return Err("this system is signed with the keys for trying out: it is not for others".into()); } let (n, s) = (j["size"].as_u64().unwrap_or(0), g("sha256")); if n < 1 << 28 || s.len() != 64 { return Err("rom.json does not say what is in it".into()); }
    Ok(format!("Image-Size: {n}\nImage-SHA256: {s}\nAndroid: {}\nPatch: {}\n", g("android"), g("patch")))
}
#[test] fn a_system_for_phones() { let j = |k: &str| format!("{{\"version\":\"27.1.3\",\"arch\":\"arm64\",\"keys\":\"{k}\",\"size\":2000000000,\"sha256\":\"{}\",\"android\":\"17\",\"patch\":\"2026-12-05\"}}", "0a".repeat(32)); assert!(rom(&j("astraos"), "27.1.3").unwrap().contains("Image-Size: 2000000000\n")); assert!(rom(&j("test"), "27.1.3").is_err() && rom(&j("astraos"), "27.1.4").is_err()); }
/// SIZE:SHA256 of an image that lies elsewhere: it need not be fetched only to be named.
fn known(i: &str) -> Option<(u64, String)> { let (n, s) = i.split_once(':')?; let n = n.parse().ok().filter(|n| *n >= 1 << 20)?; (s.len() == 64 && s.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))).then(|| (n, s.to_string())) }
#[test] fn an_image_elsewhere() { let s = "0a".repeat(32); assert_eq!(known(&format!("2000000:{s}")), Some((2_000_000, s.clone()))); for x in ["build/x.iso".to_string(), format!("12:{s}"), format!("2000000:{}", &s[1..]), format!("2000000:{}", s.to_uppercase())] { assert_eq!(known(&x), None); } }
/// What is new, from a text or from a file with it: the manifest has one line
/// for it, so the ends of lines are written \n.
fn notes(n: &str) -> String { let t = if std::path::Path::new(n).is_file() { std::fs::read_to_string(n).unwrap_or_else(|e| die(&format!("{n}: {e}"))) } else { if n.contains('/') && !n.contains(' ') { die(&format!("{n}: there is no such file")); } n.to_string() }; t.trim().lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\\n") }
