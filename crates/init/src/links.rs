//! /dev/disk/by-partuuid, by-uuid and by-label: with Linux udev makes them. On a
//! system of FreeTNU there is none, and we look for ourselves, at the start and
//! whenever somebody looks for a partition that is not there.
use crate::text;
use std::fs;
use std::os::unix::fs::FileExt;
use std::path::Path;

fn le(b: &[u8]) -> u64 { b.iter().rev().fold(0, |a, x| a << 8 | *x as u64) }
fn hex(b: impl Iterator<Item = u8>) -> String { b.map(|x| format!("{x:02x}")).collect() }
/// The number of partition `n` in the table of a disk (GPT; the older kind: number of the disk and of the partition).
pub fn number(d: &fs::File, n: u64, block: u64) -> Option<String> {
    let mut h = [0u8; 92]; d.read_exact_at(&mut h, block).ok()?; if &h[..8] == b"EFI PART" {
        if n == 0 || n > le(&h[80..84]) { return None; } let mut e = [0u8; 32]; d.read_exact_at(&mut e, le(&h[72..80]) * block + (n - 1) * le(&h[84..88])).ok()?; let g = &e[16..]; if g.iter().all(|x| *x == 0) { return None; }
        return Some(format!("{}-{}-{}-{}-{}", hex(g[..4].iter().rev().copied()), hex(g[4..6].iter().rev().copied()), hex(g[6..8].iter().rev().copied()), hex(g[8..10].iter().copied()), hex(g[10..16].iter().copied())));
    }
    let mut m = [0u8; 512]; d.read_exact_at(&mut m, 0).ok()?; (m[510..] == [0x55, 0xaa] && le(&m[440..444]) != 0).then(|| format!("{:08x}-{n:02x}", le(&m[440..444])))
}
/// The number and the name of the file system in it (ext4, FAT): those that are in an fstab.
pub fn system(d: &fs::File) -> (Option<String>, Option<String>) {
    let name = |b: &[u8]| { let t = String::from_utf8_lossy(b.split(|x| *x == 0).next().unwrap_or(&[])).trim().to_string(); (!t.is_empty() && t != "NO NAME" && !t.contains(['/', '\u{fffd}'])).then_some(t) };
    let mut s = [0u8; 256]; if d.read_exact_at(&mut s, 1024).is_ok() && s[56..58] == [0x53, 0xef] { let u = &s[104..120]; return (Some(format!("{}-{}-{}-{}-{}", hex(u[..4].iter().copied()), hex(u[4..6].iter().copied()), hex(u[6..8].iter().copied()), hex(u[8..10].iter().copied()), hex(u[10..].iter().copied()))), name(&s[120..136])); }
    let mut b = [0u8; 512]; if d.read_exact_at(&mut b, 0).is_err() || b[510..] != [0x55, 0xaa] { return (None, None); } for (at, kind, k) in [(67, 71, &b"FAT32"[..]), (39, 43, &b"FAT1"[..])] { if b[kind + 11..].starts_with(k) { return (Some(format!("{:04X}-{:04X}", le(&b[at + 2..at + 4]), le(&b[at..at + 2]))), name(&b[kind..kind + 11])); } } (None, None)
}
/// All of them, as they are now.
pub fn make() {
    if Path::new("/usr/lib/systemd/systemd-udevd").exists() { return; } let link = |k: &str, n: &str, dev: &str| { let d = format!("/dev/disk/{k}"); let _ = fs::create_dir_all(&d); let p = format!("{d}/{}", n.replace(' ', "\\x20")); let to = format!("../../{dev}"); if fs::read_link(&p).is_ok_and(|t| t.as_os_str() == to.as_str()) { return; } let _ = fs::remove_file(&p); let _ = std::os::unix::fs::symlink(to, p); };
    for e in fs::read_dir("/sys/class/block").into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned(); if ["loop", "ram", "zram", "sr", "fd"].iter().any(|k| n.starts_with(k)) { continue; } let part: u64 = text(e.path().join("partition")).parse().unwrap_or(0);
        if part > 0 { let disk = e.path().canonicalize().ok().and_then(|p| Some(p.parent()?.file_name()?.to_string_lossy().into_owned())).filter(|d| n.starts_with(d.as_str()) && *d != n).unwrap_or_else(|| { let t = n.trim_end_matches(|c: char| c.is_ascii_digit()); t.strip_suffix('p').filter(|x| x.ends_with(|c: char| c.is_ascii_digit())).unwrap_or(t).to_string() }); let b = text(format!("/sys/class/block/{disk}/queue/logical_block_size")).parse().unwrap_or(512); if let Some(u) = fs::File::open(format!("/dev/{disk}")).ok().and_then(|d| number(&d, part, b)) { link("by-partuuid", &u, &n); } }
        if let Ok(d) = fs::File::open(format!("/dev/{n}")) { let (u, l) = system(&d); if let Some(u) = u { link("by-uuid", &u, &n); } if let Some(l) = l { link("by-label", &l, &n); } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn what_a_table_says() {
        let p = std::env::temp_dir().join(format!("astra-links-{}", std::process::id())); let mut b = vec![0u8; 4096]; b[512..520].copy_from_slice(b"EFI PART"); b[512 + 72] = 2; b[512 + 80] = 4; b[512 + 84] = 128; let g = [0x5d, 0xd6, 0xf0, 0x2d, 0x44, 0xab, 0xf2, 0x4c, 0x81, 0x94, 0x03, 0x9a, 0x13, 0x88, 0x22, 0xed]; b[1024 + 128 + 16..1024 + 128 + 32].copy_from_slice(&g); fs::write(&p, &b).unwrap(); let f = fs::File::open(&p).unwrap();
        assert_eq!(number(&f, 2, 512).as_deref(), Some("2df0d65d-ab44-4cf2-8194-039a138822ed")); assert_eq!((number(&f, 1, 512), number(&f, 9, 512)), (None, None));
        b[1024 + 56..1024 + 58].copy_from_slice(&[0x53, 0xef]); b[1024 + 104..1024 + 120].copy_from_slice(&g); b[1024 + 120..1024 + 127].copy_from_slice(b"astraOS"); fs::write(&p, &b).unwrap(); let f = fs::File::open(&p).unwrap(); assert_eq!(system(&f), (Some("5dd6f02d-44ab-f24c-8194-039a138822ed".into()), Some("astraOS".into())));
        let mut b = vec![0u8; 2048]; b[510] = 0x55; b[511] = 0xaa; b[67..71].copy_from_slice(&[0x34, 0x12, 0xcd, 0xab]); b[71..82].copy_from_slice(b"ASTRA      "); b[82..87].copy_from_slice(b"FAT32"); fs::write(&p, &b).unwrap(); let f = fs::File::open(&p).unwrap(); assert_eq!(system(&f), (Some("ABCD-1234".into()), Some("ASTRA".into()))); let _ = fs::remove_file(&p);
    }
}
