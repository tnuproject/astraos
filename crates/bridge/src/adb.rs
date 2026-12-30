//! What Android's debugging listens to: packets of a head (24 bytes) and what belongs to it, and in them many conversations side
//! by side. Here there is one at a time: that is enough, and nothing can get mixed up.
use crate::{e, key::Key, Line, Res};
use std::io::{Error, ErrorKind, Read, Write};

const fn w(s: &[u8; 4]) -> u32 { u32::from_le_bytes(*s) }
pub const CNXN: u32 = w(b"CNXN"); pub const AUTH: u32 = w(b"AUTH"); pub const OPEN: u32 = w(b"OPEN"); pub const OKAY: u32 = w(b"OKAY"); pub const WRTE: u32 = w(b"WRTE"); pub const CLSE: u32 = w(b"CLSE");
const VERSION: u32 = 0x0100_0001; const MOST: u32 = 1 << 20;

pub struct Pack { pub cmd: u32, pub a: u32, pub b: u32, pub data: Vec<u8> }
pub fn send(l: &mut dyn Line, cmd: u32, a: u32, b: u32, data: &[u8]) -> std::io::Result<()> {
    let mut h = Vec::with_capacity(24); for x in [cmd, a, b, data.len() as u32, data.iter().fold(0u32, |s, b| s.wrapping_add(*b as u32)), !cmd] { h.extend(x.to_le_bytes()); } l.write_all(&h)?; l.end()?; if !data.is_empty() { l.write_all(data)?; l.end()?; } Ok(())
}
pub fn read(l: &mut dyn Line) -> std::io::Result<Pack> {
    let mut h = [0u8; 24]; l.read_exact(&mut h)?; let g = |i: usize| u32::from_le_bytes(h[i * 4..i * 4 + 4].try_into().unwrap()); if g(0) != !g(5) || g(3) > MOST { return Err(Error::new(ErrorKind::InvalidData, "this is not a phone that listens")); }
    let mut data = vec![0; g(3) as usize]; l.read_exact(&mut data)?; Ok(Pack { cmd: g(0), a: g(1), b: g(2), data })
}
pub struct Adb { l: Box<dyn Line>, n: u32, most: usize, /// what the phone says of itself: "device::ro.product.name=…;features=…"
    pub hello: String }
impl Adb {
    /// `asks`: the phone has a question on its screen now, whether this computer may.
    pub fn new(mut l: Box<dyn Line>, key: &dyn Fn() -> Res<Key>, who: &str, asks: &mut dyn FnMut()) -> Res<Adb> {
        send(&mut *l, CNXN, VERSION, MOST, b"host::features=shell_v2,cmd,stat_v2\0").map_err(e)?; let mut tried = 0; let mut k = None;
        loop { let p = read(&mut *l).map_err(e)?; match p.cmd {
            CNXN => return Ok(Adb { l, n: 0, most: (p.b.min(MOST) as usize).max(4096), hello: String::from_utf8_lossy(&p.data).trim_end_matches('\0').into() }),
            AUTH if p.a == 1 && tried < 2 => { if k.is_none() { k = Some(key()?); } let k = k.as_ref().unwrap(); if tried == 0 { let s = k.sign(&p.data)?; send(&mut *l, AUTH, 2, 0, &s) } else { asks(); send(&mut *l, AUTH, 3, 0, format!("{}\0", k.open(who)).as_bytes()) }.map_err(e)?; tried += 1; }
            AUTH => return Err("the phone does not let this computer in".into()),
            // (left over from somebody who spoke with it before)
            _ => {} } }
    }
    /// A conversation: "shell,v2,raw:ls", "sync:", "reboot:".
    pub fn open(&mut self, what: &str) -> Res<Talk<'_>> {
        self.n += 1; let me = self.n; send(&mut *self.l, OPEN, me, 0, format!("{what}\0").as_bytes()).map_err(e)?;
        loop { let p = read(&mut *self.l).map_err(e)?; match p.cmd { OKAY if p.b == me => return Ok(Talk { me, it: p.a, a: self, buf: vec![], at: 0, over: false, free: true }), CLSE if p.b == me => return Err(format!("the phone does not know this: {}", what.split(':').next().unwrap_or(""))), WRTE => { let _ = send(&mut *self.l, CLSE, p.b, p.a, &[]); } _ => {} } }
    }
}
pub struct Talk<'a> { a: &'a mut Adb, me: u32, it: u32, buf: Vec<u8>, at: usize, over: bool, /// what was sent last has arrived
    free: bool }
impl Talk<'_> {
    /// The next packet of this conversation.
    fn next(&mut self) -> std::io::Result<()> { let p = read(&mut *self.a.l)?; if p.b != self.me { return Ok(()); } match p.cmd { WRTE => { if self.at == self.buf.len() { self.buf.clear(); self.at = 0; } self.buf.extend(p.data); send(&mut *self.a.l, OKAY, self.me, self.it, &[])?; } OKAY => self.free = true, CLSE => self.over = true, _ => {} } Ok(()) }
}
impl Read for Talk<'_> { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { while self.at == self.buf.len() { if self.over { return Ok(0); } self.next()?; } let n = b.len().min(self.buf.len() - self.at); b[..n].copy_from_slice(&self.buf[self.at..self.at + n]); self.at += n; Ok(n) } }
impl Write for Talk<'_> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { while !self.free && !self.over { self.next()?; } if self.over { return Err(Error::new(ErrorKind::BrokenPipe, "the phone ended this")); } let n = b.len().min(self.a.most); send(&mut *self.a.l, WRTE, self.me, self.it, &b[..n])?; self.free = false; Ok(n) }
    fn flush(&mut self) -> std::io::Result<()> { while !self.free && !self.over { self.next()?; } Ok(()) }
}
impl Drop for Talk<'_> { fn drop(&mut self) { if !self.over && send(&mut *self.a.l, CLSE, self.me, self.it, &[]).is_ok() { for _ in 0..64 { match read(&mut *self.a.l) { Ok(p) if p.cmd == CLSE && p.b == self.me => break, Ok(_) => {} Err(_) => break } } } } }
