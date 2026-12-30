//! As much of the zip format as an .apk needs: what is in it is carried over as it is, pressed or not, and what is not pressed lies
//! where Android can use it without a copy (programs at pages of 16 KB, the rest at 4 bytes).
pub struct Entry { pub name: String, method: u16, crc: u32, size: u32, data: Vec<u8> }
fn u16_(b: &[u8], i: usize) -> Option<usize> { Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?) as usize) }
fn u32_(b: &[u8], i: usize) -> Option<usize> { Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?) as usize) }
pub fn crc(b: &[u8]) -> u32 { static T: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new(); let t = T.get_or_init(|| std::array::from_fn(|i| (0..8).fold(i as u32, |c, _| if c & 1 == 1 { 0xedb88320 ^ (c >> 1) } else { c >> 1 }))); !b.iter().fold(!0u32, |c, b| t[(c as u8 ^ b) as usize] ^ (c >> 8)) }
impl Entry {
    pub fn new(name: &str, b: &[u8], press: bool) -> Entry { let p = if press && b.len() > 64 { miniz_oxide::deflate::compress_to_vec(b, 8) } else { vec![] }; let small = !p.is_empty() && p.len() < b.len(); Entry { name: name.into(), method: if small { 8 } else { 0 }, crc: crc(b), size: b.len() as u32, data: if small { p } else { b.to_vec() } } }
    pub fn whole(&self) -> Result<Vec<u8>, String> { let b = match self.method { 0 => self.data.clone(), 8 => miniz_oxide::inflate::decompress_to_vec_with_limit(&self.data, 256 << 20).map_err(|e| format!("{}: {e}", self.name))?, m => return Err(format!("{}: pressed in a way that is not known ({m})", self.name)) }; if b.len() != self.size as usize || crc(&b) != self.crc { return Err(format!("{} is damaged", self.name)); } Ok(b) }
}
pub fn read(b: &[u8]) -> Result<Vec<Entry>, String> { parse(b).ok_or("this is not an app for Android, or it is damaged".into()) }
fn parse(b: &[u8]) -> Option<Vec<Entry>> {
    let end = (b.len().saturating_sub(65557)..=b.len().checked_sub(22)?).rev().find(|i| b[*i..].starts_with(b"PK\x05\x06"))?; let (n, mut at) = (u16_(b, end + 10)?, u32_(b, end + 16)?); let mut o = Vec::with_capacity(n);
    for _ in 0..n {
        if !b.get(at..)?.starts_with(b"PK\x01\x02") { return None; } let (nl, xl, cl, from) = (u16_(b, at + 28)?, u16_(b, at + 30)?, u16_(b, at + 32)?, u32_(b, at + 42)?); let len = u32_(b, at + 20)?; let name = String::from_utf8(b.get(at + 46..at + 46 + nl)?.to_vec()).ok()?;
        if !b.get(from..)?.starts_with(b"PK\x03\x04") { return None; } let d = from + 30 + u16_(b, from + 26)? + u16_(b, from + 28)?; if !name.ends_with('/') { o.push(Entry { name, method: u16_(b, at + 10)? as u16, crc: u32_(b, at + 16)? as u32, size: u32_(b, at + 24)? as u32, data: b.get(d..d.checked_add(len)?)?.to_vec() }); } at += 46 + nl + xl + cl;
    } Some(o)
}
/// The files, the list of them, and the end.
pub fn write(z: &[Entry]) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let (mut o, mut dir) = (vec![], vec![]);
    for e in z {
        let at = o.len(); let (n, f) = (e.name.as_bytes(), if e.name.is_ascii() { 0u16 } else { 1 << 11 }); let to = if e.method != 0 { 1 } else if e.name.ends_with(".so") { 16384 } else { 4 };
        // (the room before it is a field of its own: which number it is counted by, and nothing)
        let x = if to == 1 { vec![] } else { let from = at + 30 + n.len() + 6; let gap = (to - from % to) % to; let mut x = 0xd935u16.to_le_bytes().to_vec(); x.extend((gap as u16 + 2).to_le_bytes()); x.extend((to as u16).to_le_bytes()); x.resize(6 + gap, 0); x };
        let mut h = vec![]; for v in [0u16, f, e.method, 0, 0x5c21] { h.extend(v.to_le_bytes()); } h[0] = 20; for v in [e.crc, e.data.len() as u32, e.size] { h.extend(v.to_le_bytes()); } h.extend((n.len() as u16).to_le_bytes());
        o.extend(b"PK\x03\x04"); o.extend(&h); o.extend((x.len() as u16).to_le_bytes()); o.extend(n); o.extend(&x); o.extend(&e.data);
        dir.extend(b"PK\x01\x02"); dir.extend(20u16.to_le_bytes()); dir.extend(&h); dir.extend([0; 12]); dir.extend((at as u32).to_le_bytes()); dir.extend(n);
    }
    let mut end = b"PK\x05\x06\0\0\0\0".to_vec(); for _ in 0..2 { end.extend((z.len() as u16).to_le_bytes()); } end.extend((dir.len() as u32).to_le_bytes()); end.extend((o.len() as u32).to_le_bytes()); end.extend([0, 0]); (o, dir, end)
}
#[test] fn there_and_back() {
    assert_eq!(crc(b"123456789"), 0xcbf43926); let z = [Entry::new("a.txt", &b"hello ".repeat(50), true), Entry::new("lib/x/libé.so", &[1, 2, 3], false), Entry::new("b", &[9; 5], false)]; let (mut o, d, e) = write(&z); let n = o.len(); o.extend(d); o.extend(e); let r = read(&o).unwrap();
    assert_eq!(r.len(), 3); assert_eq!(r[0].whole().unwrap(), b"hello ".repeat(50)); assert_eq!(r[1].name, "lib/x/libé.so"); let at = o[..n].windows(3).position(|w| w == [1, 2, 3]).unwrap(); assert_eq!(at % 16384, 0); assert!(read(&o[..n]).is_err());
}
