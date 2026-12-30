//! Messages with pictures that go by the phone's own number (MMS), as the
//! network writes them: what comes is taken apart, and what goes out is put
//! together. OMA-TS-MMS_ENC and WAP-230-WSP say how. Nothing that comes in is
//! believed: every length is looked at before it is used.
use serde_json::{json, Value};

/// Kinds that have a number instead of a name.
const TYPES: [&str; 0x34] = ["*/*", "text/*", "text/html", "text/plain", "text/x-hdml", "text/x-ttml", "text/x-vCalendar", "text/x-vCard", "text/vnd.wap.wml", "text/vnd.wap.wmlscript", "text/vnd.wap.wta-event", "multipart/*", "multipart/mixed", "multipart/form-data", "multipart/byterantes", "multipart/alternative", "application/*", "application/java-vm", "application/x-www-form-urlencoded", "application/x-hdmlc", "application/vnd.wap.wmlc", "application/vnd.wap.wmlscriptc", "application/vnd.wap.wta-eventc", "application/vnd.wap.uaprof", "application/vnd.wap.wtls-ca-certificate", "application/vnd.wap.wtls-user-certificate", "application/x-x509-ca-cert", "application/x-x509-user-cert", "image/*", "image/gif", "image/jpeg", "image/tiff", "image/png", "image/vnd.wap.wbmp", "application/vnd.wap.multipart.*", "application/vnd.wap.multipart.mixed", "application/vnd.wap.multipart.form-data", "application/vnd.wap.multipart.byteranges", "application/vnd.wap.multipart.alternative", "application/xml", "text/xml", "application/vnd.wap.wbxml", "application/x-x968-cross-cert", "application/x-x968-ca-cert", "application/x-x968-user-cert", "text/vnd.wap.si", "application/vnd.wap.sic", "text/vnd.wap.sl", "application/vnd.wap.slc", "text/vnd.wap.co", "application/vnd.wap.coc", "application/vnd.wap.multipart.related"];
struct In<'a>(&'a [u8]);
type R<T> = Option<T>;
impl<'a> In<'a> {
    fn look(&self) -> R<u8> { self.0.first().copied() }
    fn byte(&mut self) -> R<u8> { let b = self.look()?; self.0 = &self.0[1..]; Some(b) }
    fn take(&mut self, n: usize) -> R<&'a [u8]> { if n > self.0.len() { return None; } let (a, b) = self.0.split_at(n); self.0 = b; Some(a) }
    fn uint(&mut self) -> R<usize> { let mut n = 0usize; for _ in 0..5 { let b = self.byte()?; n = n.checked_mul(128)? + (b & 127) as usize; if b < 128 { return Some(n); } } None }
    fn word(&mut self) -> R<&'a [u8]> { let n = self.0.iter().position(|b| *b == 0)?; let s = self.take(n)?; self.byte()?; Some(s) }
    /// A text, with the sign before it that says "this is one" taken away.
    fn text(&mut self) -> R<String> { let s = self.word()?; let s = match s { [127 | 34, r @ ..] => r, s => s }; Some(String::from_utf8_lossy(s).into_owned()) }
    /// How long the value is that follows.
    fn len(&mut self) -> R<usize> { match self.byte()? { 31 => self.uint(), n if n < 31 => Some(n as usize), _ => None } }
    /// A number, short or long.
    fn num(&mut self) -> R<u64> { let b = self.byte()?; if b >= 128 { return Some((b & 127) as u64); } if b > 8 { return None; } Some(self.take(b as usize)?.iter().fold(0, |n, b| n << 8 | *b as u64)) }
    /// A text that may say in which letters it is written.
    fn said(&mut self) -> R<String> { if self.look()? > 31 { return self.text(); } let n = self.len()?; let mut v = In(self.take(n)?); let set = v.num()?; let s = match v.0 { [r @ .., 0] => r, s => s }; let s = match s { [127 | 34, r @ ..] => r, s => s }; Some(letters(s, set)) }
    /// Something we have no use for.
    fn skip(&mut self) -> R<()> { match self.look()? { 0..=31 => { let n = self.len()?; self.take(n)?; } 32..=127 => { self.word()?; } _ => { self.byte()?; } } Some(()) }
    /// {kind, name, charset}
    fn kind(&mut self) -> R<(String, String, u64)> {
        let b = self.look()?; if b >= 128 { self.byte()?; return Some((named(b & 127), String::new(), 0)); } if b > 31 { return Some((self.text()?, String::new(), 0)); }
        let n = self.len()?; let mut v = In(self.take(n)?); let k = match v.look()? { b if b >= 128 => { v.byte()?; named(b & 127) } b if b > 31 => v.text()?, _ => named(v.num()? as u8) }; let (mut name, mut set) = (String::new(), 0);
        while let Some(p) = v.byte() { match p { 0x81 => set = v.num().unwrap_or(0), 0x85 | 0x86 | 0x97 | 0x98 => name = v.said().unwrap_or_default(), p if p >= 128 => { if v.skip().is_none() { break; } } _ => { if v.word().is_none() || v.skip().is_none() { break; } } } }
        Some((k, name, set))
    }
}
fn named(n: u8) -> String { TYPES.get(n as usize).copied().unwrap_or("application/octet-stream").into() }
/// Letters by their number at IANA: Latin-1 and UTF-16 besides UTF-8.
fn letters(b: &[u8], set: u64) -> String { let wide = |big: bool, b: &[u8]| String::from_utf16_lossy(&b.chunks_exact(2).map(|c| if big { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) }).collect::<Vec<_>>());
    match set { 4 => b.iter().map(|b| *b as char).collect(), 1000 | 1013 | 1015 if b.starts_with(&[0xff, 0xfe]) => wide(false, &b[2..]), 1000 | 1013 | 1015 => wide(true, b.strip_prefix(&[0xfe, 0xff]).unwrap_or(b)), 1014 => wide(false, b), _ => String::from_utf8(b.to_vec()).unwrap_or_else(|_| b.iter().map(|b| *b as char).collect()) } }
fn number(s: &str) -> String { s.split("/TYPE=").next().unwrap_or(s).trim().into() }

/// What came: {type, id, from, to, cc, subject, date, size, location, parts: [{kind, name, text | at, len}]}. The pictures themselves stay where they are: `at` says where.
pub fn read(all: &[u8]) -> Result<Value, String> {
    let mut i = In(all); let mut o = json!({ "to": [], "cc": [], "parts": [] }); let push = |o: &mut Value, k: &str, s: String| { let s = number(&s); if !s.is_empty() { if let Some(l) = o[k].as_array_mut() { l.push(json!(s)); } } }; let bad = || "This message cannot be read".to_string();
    let r = (|| -> R<()> { while let Some(h) = i.byte() { match h {
        0x8c => o["type"] = json!(i.byte()?), 0x98 => o["id"] = json!(i.text()?), 0x8b => o["message"] = json!(i.text()?), 0x83 => o["location"] = json!(i.text()?), 0x96 => o["subject"] = json!(i.said()?), 0x85 => o["date"] = json!(i.num()?), 0x8e => o["size"] = json!(i.num()?), 0x95 | 0x99 => o["status"] = json!(i.byte()?), 0x8d => o["version"] = json!(i.byte()?),
        0x97 => { let s = i.said()?; push(&mut o, "to", s); } 0x82 => { let s = i.said()?; push(&mut o, "cc", s); }
        // (from whom: a sign that somebody is named, or that the network is to say it)
        0x89 => { let n = i.len()?; let mut v = In(i.take(n)?); if v.byte()? == 0x80 { o["from"] = json!(number(&v.said()?)); } }
        // the kind of what follows is the last thing before it
        0x84 => { let (k, _, _) = i.kind()?; o["kind"] = json!(k); parts(all, &mut i, &k, &mut o)?; return Some(()); }
        h if h >= 128 => i.skip()?, _ => { i.0 = &all[all.len() - i.0.len() - 1..]; i.word()?; i.word()?; } } } Some(()) })();
    if o["type"].is_null() || r.is_none() && o["parts"].as_array().is_none_or(|l| l.is_empty()) { return Err(bad()); } Ok(o)
}
fn parts(all: &[u8], i: &mut In, kind: &str, o: &mut Value) -> R<()> {
    let put = |o: &mut Value, k: &str, name: &str, set: u64, b: &[u8]| { let at = b.as_ptr() as usize - all.as_ptr() as usize; let mut v = json!({ "kind": k, "name": name, "at": at, "len": b.len() }); if k == "text/plain" { v["text"] = json!(letters(b, set)); } if let Some(l) = o["parts"].as_array_mut() { if l.len() < 100 { l.push(v); } } };
    if !kind.contains("multipart") { put(o, kind, "", 0, i.0); return Some(()); }
    for _ in 0..i.uint()?.min(100) { let (h, d) = (i.uint()?, i.uint()?); let mut v = In(i.take(h)?); let b = i.take(d)?; let (k, mut name, set) = v.kind()?;
        while let Some(h) = v.byte() { match h { 0x8e => { let s = v.text()?; if name.is_empty() { name = s; } } 0xc0 => { let s = v.text()?; if name.is_empty() { name = s.trim_matches(|c| "<>\"".contains(c)).into(); } } h if h >= 128 => { if v.skip().is_none() { break; } } _ => { if v.word().is_none() || v.word().is_none() { break; } } } }
        put(o, &k, &name, set, b); }
    Some(())
}

fn uint(o: &mut Vec<u8>, n: usize) { let mut l = vec![(n & 127) as u8]; let mut n = n >> 7; while n > 0 { l.push((n & 127) as u8 | 128); n >>= 7; } l.reverse(); o.extend(l); }
fn text(o: &mut Vec<u8>, s: &str) { if s.as_bytes().first().is_some_and(|b| *b > 127) { o.push(127); } o.extend(s.bytes().filter(|b| *b != 0)); o.push(0); }
fn said(o: &mut Vec<u8>, s: &str) { if s.is_ascii() { return text(o, s); } let mut v = vec![0xea]; text(&mut v, s); long(o, &v); }
fn long(o: &mut Vec<u8>, v: &[u8]) { if v.len() < 31 { o.push(v.len() as u8); } else { o.push(31); uint(o, v.len()); } o.extend(v); }
/// To whom: a number, or an address.
fn whom(o: &mut Vec<u8>, s: &str) { if s.contains('@') { text(o, s) } else { let n: String = s.chars().filter(|c| c.is_ascii_digit() || *c == '+').collect(); text(o, &format!("{n}/TYPE=PLMN")) } }
/// What goes out: {id, to: [], subject, parts: [{kind, name, text | path}]}.
pub fn write(w: &Value) -> Result<Vec<u8>, String> {
    let s = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string(); let mut o = vec![0x8c, 0x80, 0x98]; text(&mut o, &s(w, "id")); o.extend([0x8d, 0x92]);
    // (the network puts our number there)
    o.extend([0x89, 1, 0x81]); let to: Vec<String> = w["to"].as_array().into_iter().flatten().filter_map(|t| t.as_str().map(String::from)).collect(); if to.is_empty() { return Err("With whom?".into()); } for t in &to { o.push(0x97); whom(&mut o, t); }
    if !s(w, "subject").is_empty() { o.push(0x96); said(&mut o, &s(w, "subject")); } o.extend([0x86, 0x81, 0x90, 0x81, 0x84, 0xa3]);
    let l = w["parts"].as_array().cloned().unwrap_or_default(); if l.is_empty() { return Err("There is nothing to send".into()); } uint(&mut o, l.len());
    for (n, p) in l.iter().enumerate() { let kind = s(p, "kind"); let name: String = { let x: String = s(p, "name").chars().map(|c| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '_' }).collect(); if x.is_empty() { format!("part{n}") } else { x } };
        let body = match p["path"].as_str() { Some(f) => std::fs::read(f).map_err(|e| e.to_string())?, None => s(p, "text").into_bytes() };
        let mut k = vec![]; match TYPES.iter().position(|t| *t == kind) { Some(i) => k.push(i as u8 | 128), None => text(&mut k, &kind) } if kind == "text/plain" { k.extend([0x81, 0xea]); } k.push(0x85); text(&mut k, &name);
        let mut h = vec![]; long(&mut h, &k); h.push(0xc0); text(&mut h, &format!("\"<{name}>")); h.push(0x8e); text(&mut h, &name); uint(&mut o, h.len()); uint(&mut o, body.len()); o.extend(h); o.extend(body); }
    Ok(o)
}
/// "We have it": else the network brings it again and again.
pub fn thanks(id: &str) -> Vec<u8> { let mut o = vec![0x8c, 0x83, 0x98]; text(&mut o, id); o.extend([0x8d, 0x92, 0x95, 0x81]); o }

#[cfg(test)] mod tests { use super::*;
    #[test] fn there_and_back() { let d = std::env::temp_dir().join(format!("mms-{}.jpg", std::process::id())); let pic: Vec<u8> = (0..70_000u32).map(|i| (i * 7) as u8).collect(); std::fs::write(&d, &pic).unwrap();
        let b = write(&json!({ "id": "T1", "to": ["+39 333 123 4567", "anna@example.com"], "subject": "Così", "parts": [{ "kind": "text/plain", "name": "a.txt", "text": "Ciao 🌊" }, { "kind": "image/jpeg", "name": "mare è.jpg", "path": d }, { "kind": "video/mp4", "name": "", "text": "x" }] })).unwrap(); std::fs::remove_file(&d).unwrap();
        let v = read(&b).unwrap(); assert_eq!(v["type"], 0x80); assert_eq!(v["id"], "T1"); assert_eq!(v["to"], json!(["+393331234567", "anna@example.com"])); assert_eq!(v["subject"], "Così"); assert!(v["from"].is_null()); let p = v["parts"].as_array().unwrap(); assert_eq!(p.len(), 3); assert_eq!(p[0]["text"], "Ciao 🌊"); assert_eq!(p[1]["kind"], "image/jpeg"); assert_eq!(p[1]["name"], "mare__.jpg"); let at = p[1]["at"].as_u64().unwrap() as usize; assert_eq!(&b[at..at + p[1]["len"].as_u64().unwrap() as usize], &pic[..]); assert_eq!(p[2]["kind"], "video/mp4"); assert_eq!(p[2]["name"], "part2"); }
    /// As a network says that something is waiting.
    #[test] fn something_waits() { let mut b = vec![0x8c, 0x82, 0x98]; b.extend(b"abc\0"); b.extend([0x8d, 0x90, 0x89, 18, 0x80]); b.extend(b"+391/TYPE=PLMN\0\0\0"); b.extend([0x8a, 0x80, 0x8e, 2, 0x10, 0, 0x88, 4, 0x81, 2, 0x0e, 0x10, 0x83]); b.extend(b"http://mms.example/x\0"); let v = read(&b).unwrap(); assert_eq!((v["type"].as_u64(), v["location"].as_str(), v["from"].as_str(), v["size"].as_u64()), (Some(0x82), Some("http://mms.example/x"), Some("+391"), Some(4096))); }
    /// Whatever comes: it is said that it cannot be read, and nothing falls over.
    #[test] fn nonsense() { assert!(read(b"").is_err()); assert!(read(&[0x84, 0xa3, 0xff, 0xff, 0xff, 0xff, 0x7f]).is_err()); let g = write(&json!({ "id": "T", "to": ["1"], "parts": [{ "kind": "text/plain", "text": "hello" }] })).unwrap(); for n in 0..g.len() { let _ = read(&g[..n]); } let mut x = 1u32; for _ in 0..20_000 { let mut b = g.clone(); for _ in 0..3 { x = x.wrapping_mul(1664525).wrapping_add(1013904223); let i = (x >> 8) as usize % b.len(); b[i] = (x >> 24) as u8; } let _ = read(&b); } assert_eq!(read(&thanks("Q")).unwrap()["status"], 0x81); }
    #[test] fn letters_of_others() { assert_eq!(letters(&[0xe8], 4), "è"); assert_eq!(letters(&[0xfe, 0xff, 0, 0xe8], 1000), "è"); assert_eq!(letters(&[0xe8, 0], 1014), "è"); assert_eq!(letters("è".as_bytes(), 106), "è"); }
}
