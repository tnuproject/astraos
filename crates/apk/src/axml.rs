//! The manifest of an app as Android keeps it: words in one table, and after it what refers to them.
fn u16_(b: &[u8], i: usize) -> Option<usize> { Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?) as usize) }
fn u32_(b: &[u8], i: usize) -> Option<usize> { Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?) as usize) }
/// The words at the beginning of `b`, and how much room they take.
fn words(b: &[u8]) -> Option<(Vec<String>, usize)> {
    if u16_(b, 0)? != 1 { return None; } let (head, size, n, styles, flags, from) = (u16_(b, 2)?, u32_(b, 4)?, u32_(b, 8)?, u32_(b, 12)?, u32_(b, 16)?, u32_(b, 20)?); if styles != 0 || n > 100_000 { return None; } let mut o = Vec::with_capacity(n);
    for i in 0..n {
        let mut p = from + u32_(b, head + 4 * i)?;
        o.push(if flags & 0x100 != 0 { let len = |p: &mut usize| { let a = *b.get(*p)? as usize; *p += 1; if a & 0x80 != 0 { let c = *b.get(*p)? as usize; *p += 1; Some((a & 0x7f) << 8 | c) } else { Some(a) } }; len(&mut p)?; let l = len(&mut p)?; String::from_utf8_lossy(b.get(p..p + l)?).into_owned() }
            else { let mut l = u16_(b, p)?; p += 2; if l & 0x8000 != 0 { l = (l & 0x7fff) << 16 | u16_(b, p)?; p += 2; } let v: Option<Vec<u16>> = (0..l).map(|k| u16_(b, p + 2 * k).map(|v| v as u16)).collect(); String::from_utf16_lossy(&v?) });
    } Some((o, size))
}
fn table(w: &[String]) -> Vec<u8> {
    let (mut at, mut data) = (vec![], vec![]); for s in w { at.extend((data.len() as u32).to_le_bytes()); let v: Vec<u16> = s.encode_utf16().take(0x7ffe).collect(); data.extend((v.len() as u16).to_le_bytes()); for c in v { data.extend(c.to_le_bytes()); } data.extend([0, 0]); } while data.len() % 4 != 0 { data.push(0); }
    let from = 28 + at.len(); let mut o = vec![1, 0, 28, 0]; for v in [from + data.len(), w.len(), 0, 0, from, 0] { o.extend((v as u32).to_le_bytes()); } o.extend(at); o.extend(data); o
}
/// Changes words, the number of the version, and leaves out the permissions and the doors in `gone`.
pub fn dress(b: &[u8], change: &[(&str, &str)], code: u32, gone: &[&str]) -> Result<Vec<u8>, String> { let wrong = "the manifest of the player cannot be read"; walk(b, change, code, gone).ok_or(wrong)? }
fn walk(b: &[u8], change: &[(&str, &str)], code: u32, gone: &[&str]) -> Option<Result<Vec<u8>, String>> {
    if u16_(b, 0)? != 3 { return None; } let (mut w, size) = words(b.get(8..)?)?; let mut at = 8 + size; let mut rest = vec![]; let (mut skip, mut coded) = (0, false);
    while at < b.len() {
        let (kind, head, size) = (u16_(b, at)?, u16_(b, at + 2)?, u32_(b, at + 4)?); if size < 8 { return None; } let mut c = b.get(at..at + size)?.to_vec(); at += size;
        if skip > 0 { match kind { 0x102 => skip += 1, 0x103 => skip -= 1, _ => {} } continue; }
        if kind == 0x102 {
            let name = w.get(u32_(&c, head + 4)?)?.clone(); let (from, each, n) = (head + u16_(&c, head + 8)?, u16_(&c, head + 10)?, u16_(&c, head + 12)?); let attr = |c: &[u8], k: &str| (0..n).map(|i| from + i * each).find(|p| u32_(c, p + 4).and_then(|i| w.get(i)).is_some_and(|s| s == k));
            if name == "manifest" { if let Some(p) = attr(&c, "versionCode") { c[p + 15] = 0x10; c[p + 16..p + 20].copy_from_slice(&code.to_le_bytes()); c[p + 8..p + 12].copy_from_slice(&[255; 4]); coded = true; } }
            if name == "uses-permission" || name == "activity-alias" || name == "activity" || name == "service" { if let Some(p) = attr(&c, "name") { if u32_(&c, p + 16).and_then(|i| w.get(i)).is_some_and(|s| gone.contains(&s.as_str())) { skip = 1; continue; } } }
        } rest.extend(c);
    }
    if !coded { return Some(Err("the player has no version".into())); }
    for (a, z) in change { let mut n = 0; for s in w.iter_mut().filter(|s| s == a) { *s = z.to_string(); n += 1; } if n == 0 && !a.ends_with(".door") { return Some(Err(format!("the player does not say {a}"))); } }
    let t = table(&w); let mut o = vec![3, 0, 8, 0]; o.extend(((8 + t.len() + rest.len()) as u32).to_le_bytes()); o.extend(t); o.extend(rest); Some(Ok(o))
}
#[test] fn words_there_and_back() { let l: Vec<String> = ["", "ciao", "però 🚀", "a.b.c"].map(String::from).into(); let t = table(&l); assert_eq!(words(&t).unwrap(), (l, t.len())); assert_eq!(t.len() % 4, 0); }
