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
