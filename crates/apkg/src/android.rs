//! What an app of Android says of itself: enough of an .apk is read to know its name and what it wants. Nothing in it is believed.
use std::io::{Error, ErrorKind, Result};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Android { pub package: String, pub version: String, /// the oldest Android it runs on (an API level)
    pub least: u32, /// the permissions, under Android's names
    pub wants: Vec<String>, /// shared with other apps: only the system's own do that
    pub shared: bool }

fn bad() -> Error { Error::new(ErrorKind::InvalidData, "not an app of Android") }
fn u16(b: &[u8], i: usize) -> Result<usize> { Ok(u16::from_le_bytes(b.get(i..i.checked_add(2).ok_or_else(bad)?).ok_or_else(bad)?.try_into().unwrap()) as usize) }
fn u32(b: &[u8], i: usize) -> Result<usize> { Ok(u32::from_le_bytes(b.get(i..i.checked_add(4).ok_or_else(bad)?).ok_or_else(bad)?.try_into().unwrap()) as usize) }

/// A file of an archive, if it is no longer than `most`.
fn file(z: &[u8], name: &str, most: usize) -> Result<Vec<u8>> {
    let from = z.len().saturating_sub(66_000); let e = (from..z.len().saturating_sub(21)).rev().find(|&i| z[i..].starts_with(b"PK\x05\x06")).ok_or_else(bad)?; let (n, mut i) = (u16(z, e + 10)?, u32(z, e + 16)?); let mut found = None;
    for _ in 0..n {
        if !z.get(i..).is_some_and(|b| b.starts_with(b"PK\x01\x02")) { return Err(bad()); } let (l, x, c) = (u16(z, i + 28)?, u16(z, i + 30)?, u16(z, i + 32)?);
        // (twice the same name: Android and we could be shown different ones)
        if z.get(i + 46..i + 46 + l) == Some(name.as_bytes()) { if found.is_some() { return Err(bad()); } found = Some((u16(z, i + 10)?, u32(z, i + 20)?, u32(z, i + 24)?, u32(z, i + 42)?)); } i += 46 + l + x + c;
    }
    let (how, small, big, at) = found.ok_or_else(bad)?; if big > most { return Err(bad()); } let from = at + 30 + u16(z, at + 26)? + u16(z, at + 28)?; let b = z.get(from..from.checked_add(small).ok_or_else(bad)?).ok_or_else(bad)?;
    match how { 0 => Ok(b.to_vec()), 8 => miniz_oxide::inflate::decompress_to_vec_with_limit(b, big).map_err(|_| bad()), _ => Err(bad()) }
}
/// The words of a manifest: they lie at its beginning, in two bytes a letter or in UTF-8.
fn words(b: &[u8]) -> Result<Vec<String>> {
    let (n, flags, start) = (u32(b, 8)?, u32(b, 16)?, u32(b, 20)?); if n > b.len() / 4 { return Err(bad()); }
    (0..n).map(|k| { let mut i = start + u32(b, 28 + 4 * k)?;
        if flags & 256 != 0 { i += if *b.get(i).ok_or_else(bad)? & 128 != 0 { 2 } else { 1 }; let l = *b.get(i).ok_or_else(bad)? as usize; let (l, i) = if l & 128 != 0 { ((l & 127) << 8 | *b.get(i + 1).ok_or_else(bad)? as usize, i + 2) } else { (l, i + 1) }; return Ok(String::from_utf8_lossy(b.get(i..i + l).ok_or_else(bad)?).into_owned()); }
        let l = u16(b, i)?; let (l, i) = if l & 0x8000 != 0 { ((l & 0x7fff) << 16 | u16(b, i + 2)?, i + 4) } else { (l, i + 2) }; let w = b.get(i..i + 2 * l).ok_or_else(bad)?; Ok(String::from_utf16_lossy(&w.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()))
    }).collect()
}
/// `b`: an .apk
pub fn look(b: &[u8]) -> Result<Android> {
    let m = file(b, "AndroidManifest.xml", 8 << 20)?; let mut a = Android { least: 1, ..Default::default() }; let mut w: Vec<String> = vec![]; let mut ids: Vec<usize> = vec![]; let mut i = 8; if u16(&m, 0)? != 3 { return Err(bad()); }
    while i + 8 <= m.len() {
        let (kind, l) = (u16(&m, i)?, u32(&m, i + 4)?); if l < 8 || i + l > m.len() { return Err(bad()); } let c = &m[i..i + l];
        if kind == 1 && w.is_empty() { w = words(c)?; }
        // (Android goes by the number of an attribute, whatever it is called)
        if kind == 0x180 { ids = (8..l - l % 4).step_by(4).map(|k| u32(c, k)).collect::<Result<_>>()?; }
        if kind == 0x102 {
            let of = |k: usize| w.get(k).map(String::as_str).unwrap_or(""); let tag = of(u32(c, 20)?); let (from, step, n) = (16 + u16(c, 24)?, u16(c, 26)?, u16(c, 28)?); if step < 20 { return Err(bad()); }
            for k in 0..n { let p = from + k * step; let k = u32(c, p + 4)?; let name = match ids.get(k) { Some(0x0101_0003) => "name", Some(0x0101_000b) => "sharedUserId", Some(0x0101_020c) => "minSdkVersion", Some(0x0101_021c) => "versionName", Some(_) => "", None if of(k) == "package" => "package", None => "" }; let (raw, kind, v) = ( u32(c, p + 8)?, *c.get(p + 15).ok_or_else(bad)?, u32(c, p + 16)?); let said = || of(if kind == 3 { v } else { raw }).to_string();
                match (tag, name) { ("manifest", "package") => a.package = said(), ("manifest", "versionName") => a.version = said(), ("manifest", "sharedUserId") => a.shared = true, ("uses-sdk", "minSdkVersion") if kind == 0x10 => a.least = v as u32, ("uses-permission" | "uses-permission-sdk-23", "name") => { let s = said(); if !a.wants.contains(&s) { a.wants.push(s); } } _ => {} } }
        }
        i += l;
    }
    if a.package.is_empty() || !a.package.contains('.') || !a.package.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'_') { return Err(bad()); } Ok(a)
}
/// What a permission of Android is to people, as in "allow" of an app for computers.
pub fn means(p: &str) -> Option<&'static str> {
    Some(match p.strip_prefix("android.permission.")? { "INTERNET" => "network", "READ_MEDIA_IMAGES" | "READ_MEDIA_VIDEO" => "photos", "READ_EXTERNAL_STORAGE" | "MANAGE_EXTERNAL_STORAGE" => "files", "RECORD_AUDIO" => "microphone", "CAMERA" => "camera", "ACCESS_FINE_LOCATION" | "ACCESS_COARSE_LOCATION" => "place", "READ_CONTACTS" => "people", "READ_CALENDAR" => "days", "READ_SMS" | "SEND_SMS" | "RECEIVE_SMS" => "words", "CALL_PHONE" | "READ_CALL_LOG" => "calls", "BLUETOOTH_CONNECT" | "BLUETOOTH_SCAN" => "near", "POST_NOTIFICATIONS" => "notes", _ => return None })
}
impl Android { pub fn asks(&self) -> Vec<String> { let mut l: Vec<String> = vec![]; for x in self.wants.iter().filter_map(|p| means(p)) { if !l.iter().any(|y| y == x) { l.push(x.into()); } } l } }
/// An .apk with nothing in it but a manifest, for trying out.
#[doc(hidden)]
pub fn toy(package: &str, wants: &[&str]) -> Vec<u8> {
    let half = |v: &mut Vec<u8>, n: usize| v.extend((n as u16).to_le_bytes()); let long = |v: &mut Vec<u8>, n: usize| v.extend((n as u32).to_le_bytes()); let mut w = vec!["name", "manifest", "package", "uses-permission", package]; w.extend(wants);
    let (mut at, mut text) = (vec![], vec![]); for x in &w { long(&mut at, text.len()); let u: Vec<u16> = x.encode_utf16().collect(); half(&mut text, u.len()); for c in u { half(&mut text, c as usize); } half(&mut text, 0); } while text.len() % 4 != 0 { text.push(0); }
    let mut m = vec![]; half(&mut m, 3); half(&mut m, 8); long(&mut m, 0); half(&mut m, 1); half(&mut m, 28); long(&mut m, 28 + at.len() + text.len()); for n in [w.len(), 0, 0, 28 + at.len(), 0] { long(&mut m, n); } m.extend(at); m.extend(text); half(&mut m, 0x180); half(&mut m, 8); long(&mut m, 12); long(&mut m, 0x0101_0003);
    for (tag, name, v) in [(1, 2, 4)].into_iter().chain((0..wants.len()).map(|i| (3, 0, 5 + i))) { half(&mut m, 0x102); half(&mut m, 16); long(&mut m, 56); long(&mut m, 1); long(&mut m, u32::MAX as usize); long(&mut m, u32::MAX as usize); long(&mut m, tag); for n in [20, 20, 1, 0, 0, 0] { half(&mut m, n); } long(&mut m, u32::MAX as usize); long(&mut m, name); long(&mut m, v); half(&mut m, 8); m.extend([0, 3]); long(&mut m, v); }
    let l = m.len(); m[4..8].copy_from_slice(&(l as u32).to_le_bytes()); let n = b"AndroidManifest.xml"; let mut z = b"PK\x03\x04".to_vec(); z.extend([0; 14]); long(&mut z, l); long(&mut z, l); half(&mut z, n.len()); half(&mut z, 0); z.extend(n); z.extend(m); let c = z.len();
    z.extend(b"PK\x01\x02"); z.extend([0; 16]); long(&mut z, l); long(&mut z, l); half(&mut z, n.len()); z.extend([0; 16]); z.extend(n); let e = z.len(); z.extend(b"PK\x05\x06"); half(&mut z, 0); half(&mut z, 0); half(&mut z, 1); half(&mut z, 1); long(&mut z, e - c); long(&mut z, c); half(&mut z, 0); z
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn what_an_app_wants() {
        let z = toy("it.dora.onda", &["android.permission.CAMERA", "android.permission.INTERNET", "it.dora.ELSE"]); let a = look(&z).unwrap(); assert_eq!((a.package.as_str(), a.wants.len(), a.asks()), ("it.dora.onda", 3, vec!["camera".to_string(), "network".into()]));
        // whatever is broken is refused, and nothing falls over it
        assert!(look(b"").is_err() && look(b"PK\x05\x06").is_err()); for i in 0..z.len() { let mut y = z.clone(); y[i] ^= 0xff; let _ = look(&y); let _ = look(&z[..i]); }
    }
}
