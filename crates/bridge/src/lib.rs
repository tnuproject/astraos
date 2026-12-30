//! A phone on the other end of the cable. It is spoken to in the way Android listens (adb), with nothing but this program: no
//! tools of anybody else have to be there. If adb itself runs on the computer it holds the cable, and then it is asked.
pub mod adb;
pub mod key;
pub mod lay;
pub mod net;
pub mod phone;
pub mod serve;
pub mod shelf;
pub mod usb;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::Path;

pub type Res<T> = Result<T, String>;
pub(crate) fn e(x: impl std::fmt::Display) -> String { x.to_string() }
/// Both directions of a line.
pub trait Line: Read + Write + Send { /// this piece is over, the other end shall see it now
    fn end(&mut self) -> std::io::Result<()> { self.flush() } }
impl Line for std::net::TcpStream {}
/// Every file below a folder, by its name from there.
pub fn gather(d: &Path, base: &Path, to: &mut BTreeMap<String, Vec<u8>>) { for x in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = x.path(); if x.file_name().to_string_lossy().starts_with('.') { continue; } if p.is_dir() { gather(&p, base, to) } else if let (Ok(n), Ok(b)) = (p.strip_prefix(base), std::fs::read(&p)) { to.insert(n.to_string_lossy().replace('\\', "/"), b); } } }
/// The files of an archive as `lay::bundle` makes them.
fn unpack(b: &[u8]) -> Res<BTreeMap<String, Vec<u8>>> {
    let mut m = BTreeMap::new(); let mut i = 0; let s = |h: &[u8]| String::from_utf8_lossy(&h[..h.iter().position(|c| *c == 0).unwrap_or(h.len())]).to_string();
    while i + 512 <= b.len() && b[i] != 0 { let h = &b[i..i + 512]; let n = usize::from_str_radix(s(&h[124..136]).trim(), 8).map_err(|_| "the drivers cannot be read")?; let (name, pre) = (s(&h[..100]), s(&h[345..500])); let end = (i + 512).checked_add(n).filter(|e| *e <= b.len()).ok_or("the drivers did not come whole")?; if h[156] == b'0' { m.insert(if pre.is_empty() { name } else { format!("{pre}/{name}") }, b[i + 512..end].to_vec()); } i = end.next_multiple_of(512); } Ok(m)
}
/// The drivers, and the phones that somebody has looked at closely (mobile/drivers/devices): a folder, or one file of it.
pub fn drivers(p: &Path) -> Res<(Vec<drivers::Source>, BTreeMap<String, serde_json::Value>)> {
    let mut m = BTreeMap::new(); if p.is_dir() { gather(p, p, &mut m); } else { m = unpack(&std::fs::read(p).map_err(|x| format!("{}: {x}", p.display()))?)?; } let mut each: BTreeMap<String, BTreeMap<String, Vec<u8>>> = BTreeMap::new(); for (n, b) in m { if let Some((d, f)) = n.split_once('/') { each.entry(d.into()).or_default().insert(f.into(), b); } }
    let phones = each.remove("devices").unwrap_or_default().values().filter_map(|b| { let v: serde_json::Value = serde_json::from_slice(b).ok()?; Some((v["device"].as_str()?.to_string(), v)) }).collect();
    let all = each.into_values().filter(|f| f.contains_key("driver.json")).map(|files| Ok(drivers::Source { driver: drivers::Driver::read(&files["driver.json"])?, files })).collect::<Res<Vec<_>>>()?; if all.is_empty() { return Err("there are no drivers".into()); } Ok((all, phones))
}
