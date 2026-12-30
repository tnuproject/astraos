//! What can be asked of a phone: a command, a file there or back, an app, what it is made of.
use crate::{adb::Adb, e, key::Key, usb, Line, Res};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

enum Way { Own(Adb), /// adb runs on this computer and holds the cable: it is asked, for the phone of this number
    Server(String, String) }
pub struct Phone { way: Way, pub id: String, shell2: bool }
/// Where adb listens on this computer.
fn door() -> String { std::env::var("ASTRA_ADB").unwrap_or("127.0.0.1:5037".into()) }
fn dial(to: &str, s: f32) -> Res<TcpStream> { let a = to.to_socket_addrs().map_err(e)?.next().ok_or("no such place")?; let t = TcpStream::connect_timeout(&a, Duration::from_secs_f32(s)).map_err(e)?; let _ = t.set_nodelay(true); Ok(t) }
fn ask(t: &mut TcpStream, what: &str) -> Res<()> {
    t.write_all(format!("{:04x}{what}", what.len()).as_bytes()).map_err(e)?; let mut b = [0; 4]; t.read_exact(&mut b).map_err(e)?; if &b == b"OKAY" { return Ok(()); } Err(words(t).unwrap_or_else(|_| "adb says no".into()))
}
fn words(t: &mut TcpStream) -> Res<String> { let mut b = [0; 4]; t.read_exact(&mut b).map_err(e)?; let n = std::str::from_utf8(&b).ok().and_then(|s| usize::from_str_radix(s, 16).ok()).ok_or("not adb")?; let mut v = vec![0; n]; t.read_exact(&mut v).map_err(e)?; Ok(String::from_utf8_lossy(&v).into()) }

/// How a phone is there.
#[derive(Clone, Copy, Debug, PartialEq)] pub enum How { /// plugged in, but it does not listen: debugging is off
    Mute, /// it listens
    Ready, /// it waits for the person to say yes on its screen
    Asks }
#[derive(Clone, Debug, PartialEq)] pub struct Found { pub id: String, pub name: String, pub how: How, /// by adb of this computer
    pub server: bool }
/// The phones on this computer.
pub fn found() -> Vec<Found> {
    let mut v: Vec<Found> = vec![]; let server = dial(&door(), 0.3).and_then(|mut t| { let _ = t.set_read_timeout(Some(Duration::from_secs(3))); ask(&mut t, "host:devices-l")?; words(&mut t) });
    if let Ok(l) = &server { for l in l.lines() { let mut w = l.split_whitespace(); if let (Some(id), Some(s)) = (w.next(), w.next()) { v.push(Found { id: id.into(), name: w.find_map(|x| x.strip_prefix("model:")).unwrap_or("").replace('_', " "), how: match s { "device" => How::Ready, "unauthorized" | "authorizing" => How::Asks, _ => How::Mute }, server: true }); } } }
    for s in usb::all().unwrap_or_default() { if !v.iter().any(|f| f.id == s.id) { v.push(Found { id: s.id, name: s.name, how: if s.listens { How::Ready } else { How::Mute }, server: false }); } } v
}
impl Phone {
    /// `asks` is called when the phone shows its question. A number with a colon in it is a phone on the network.
    pub fn open(id: &str, asks: &mut dyn FnMut()) -> Res<Phone> {
        if id.is_empty() { let v = found(); let v: Vec<_> = v.iter().filter(|f| f.how != How::Mute).collect(); return match v[..] { [] => Err("no phone is there".into()), [f] => Phone::open(&f.id, asks), _ => Err("more than one phone is there: say which".into()) }; }
        if let Some(f) = found().into_iter().find(|f| f.server && f.id == id) { if f.how == How::Asks { asks(); } return Phone { way: Way::Server(door(), id.into()), id: id.into(), shell2: true }.greet(); }
        Phone::on(if id.contains(':') { Box::new(dial(id, 5.0)?) } else { usb::open(id)? }, id, &|| Key::at(&Key::place()), asks)
    }
    pub fn on(l: Box<dyn Line>, id: &str, key: &dyn Fn() -> Res<Key>, asks: &mut dyn FnMut()) -> Res<Phone> { let a = Adb::new(l, key, "astraOS", asks)?; let shell2 = a.hello.contains("shell_v2"); Ok(Phone { way: Way::Own(a), id: id.into(), shell2 }) }
    fn greet(mut self) -> Res<Phone> { let f = match &self.way { Way::Server(d, id) => { let mut t = dial(d, 3.0)?; ask(&mut t, &format!("host-serial:{id}:features"))?; words(&mut t)? } _ => return Ok(self) }; self.shell2 = f.contains("shell_v2"); Ok(self) }
    fn talk(&mut self, what: &str) -> Res<Box<dyn Speak + '_>> { match &mut self.way { Way::Own(a) => Ok(Box::new(a.open(what)?)), Way::Server(d, id) => { let mut t = dial(d, 3.0)?; ask(&mut t, &format!("host:transport:{id}"))?; ask(&mut t, what)?; Ok(Box::new(t)) } } }
    /// A command: what it says, and how it ended. `line` hears what comes while it runs.
    pub fn run_with(&mut self, cmd: &str, line: &mut dyn FnMut(&str)) -> Res<(String, i32)> {
        let v2 = self.shell2; let what = if v2 { format!("shell,v2,raw:{cmd}") } else { format!("shell:({cmd}); echo \"@@$?\"") }; let mut t = self.talk(&what)?; let (mut out, mut said, mut code) = (vec![], 0, None);
        let mut tell = |out: &[u8]| while let Some(i) = out[said..].iter().position(|c| *c == b'\n') { let l = String::from_utf8_lossy(&out[said..said + i]); if v2 || !l.starts_with("@@") { line(l.trim_end_matches('\r')); } said += i + 1; };
        if v2 { let mut h = [0u8; 5]; while code.is_none() { if let Err(x) = t.read_exact(&mut h) { if x.kind() == std::io::ErrorKind::UnexpectedEof { break; } return Err(e(x)); } let n = u32::from_le_bytes(h[1..].try_into().unwrap()) as usize; if n > 1 << 24 { return Err("the phone speaks strangely".into()); } let mut b = vec![0; n]; t.read_exact(&mut b).map_err(e)?; match h[0] { 1 | 2 => { out.extend(b); tell(&out); } 3 => code = b.first().map(|c| *c as i32), _ => {} } } }
        else { let mut b = [0; 4096]; loop { let n = t.read(&mut b).map_err(e)?; if n == 0 { break; } out.extend(&b[..n]); tell(&out); } }
        let mut s = String::from_utf8_lossy(&out).replace("\r\n", "\n"); if !v2 { if let Some(i) = s.rfind("@@") { code = s[i + 2..].trim().parse().ok(); s.truncate(i); } } Ok((s, code.ok_or("the phone went away")?))
    }
    pub fn run(&mut self, cmd: &str) -> Res<(String, i32)> { self.run_with(cmd, &mut |_| {}) }
    /// What a command says, if it went well.
    pub fn say(&mut self, cmd: &str) -> Res<String> { let (s, c) = self.run(cmd)?; if c == 0 { Ok(s.trim_end().into()) } else { Err(if s.trim().is_empty() { format!("{}: {c}", cmd.split(' ').next().unwrap_or("")) } else { s.trim().into() }) } }
    /// A file onto the phone; `far` hears how many bytes are there.
    pub fn put(&mut self, from: &mut dyn Read, to: &str, mode: u32, far: &mut dyn FnMut(u64)) -> Res<()> {
        let mut t = self.talk("sync:")?; let p = format!("{to},{}", mode | 0o100000); part(&mut *t, b"SEND", p.len() as u32, p.as_bytes())?; let mut b = vec![0u8; 65536]; let mut n = 0u64;
        loop { let mut k = 0; while k < b.len() { match from.read(&mut b[k..]).map_err(e)? { 0 => break, x => k += x } } if k == 0 { break; } if let Err(x) = part(&mut *t, b"DATA", k as u32, &b[..k]) { return Err(t.fault().unwrap_or(x)); } n += k as u64; far(n); }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as u32; part(&mut *t, b"DONE", now, &[])?; t.flush().map_err(e)?; let r = answer(&mut *t); let _ = part(&mut *t, b"QUIT", 0, &[]); r
    }
    /// A file from the phone.
    pub fn get(&mut self, from: &str, to: &mut dyn Write, far: &mut dyn FnMut(u64)) -> Res<()> {
        let mut t = self.talk("sync:")?; part(&mut *t, b"RECV", from.len() as u32, from.as_bytes())?; t.flush().map_err(e)?; let mut n = 0u64;
        loop { let (k, l) = head(&mut *t)?; match &k { b"DATA" if l <= 1 << 20 => { let mut b = vec![0; l as usize]; t.read_exact(&mut b).map_err(e)?; to.write_all(&b).map_err(e)?; n += l as u64; far(n); } b"DONE" => { let _ = part(&mut *t, b"QUIT", 0, &[]); return Ok(()); } b"FAIL" => return Err(fail(&mut *t, l)), _ => return Err("the phone speaks strangely".into()) } }
    }
    /// An app, over the older one if there is one.
    pub fn install(&mut self, f: &mut dyn Read, far: &mut dyn FnMut(u64)) -> Res<()> { let p = "/data/local/tmp/astra-app.apk"; self.put(f, p, 0o644, far)?; let r = self.run(&format!("pm install -r -t {p}")); let _ = self.run(&format!("rm -f {p}")); let (s, c) = r?; if c == 0 && s.contains("Success") { Ok(()) } else { Err(s.trim().into()) } }
    /// What it is made of (mobile/drivers/probe.sh). The phone keeps nothing of it.
    pub fn look(&mut self) -> Res<drivers::Report> { let p = "/data/local/tmp/astra-look.sh"; self.put(&mut PROBE.as_bytes(), p, 0o755, &mut |_| {})?; let r = self.run(&format!("sh {p}")); let _ = self.run(&format!("rm -f {p}")); let t = r?.0; if t.trim().is_empty() { return Err("the phone says nothing of itself".into()); } Ok(drivers::Report::parse(&t)) }
    /// What Android calls things: "ro.build.version.sdk".
    pub fn prop(&mut self, k: &str) -> String { self.say(&format!("getprop {k}")).unwrap_or_default() }
    /// Whether it lets root in, by the program that asks its owner.
    pub fn root(&mut self) -> bool { self.run("su -c id").is_ok_and(|(s, _)| s.contains("uid=0")) }
    pub fn restart(&mut self, to: &str) -> Res<()> { let mut t = self.talk(&format!("reboot:{to}"))?; let mut b = [0; 256]; let _ = t.read(&mut b); Ok(()) }
}
pub const PROBE: &str = include_str!("../../../mobile/drivers/probe.sh");
/// A conversation, and what the other side said when it ended it in the middle.
trait Speak: Read + Write { fn fault(&mut self) -> Option<String>; }
impl<T: Read + Write> Speak for T { fn fault(&mut self) -> Option<String> { let mut h = [0; 8]; self.read_exact(&mut h).ok()?; (&h[..4] == b"FAIL").then(|| { let mut b = vec![0; (u32::from_le_bytes(h[4..].try_into().unwrap()) as usize).min(4096)]; let _ = self.read_exact(&mut b); String::from_utf8_lossy(&b).into() }) } }
fn part(t: &mut dyn Speak, k: &[u8; 4], n: u32, b: &[u8]) -> Res<()> { let mut v = Vec::with_capacity(8 + b.len()); v.extend(k); v.extend(n.to_le_bytes()); v.extend(b); t.write_all(&v).map_err(e) }
fn head(t: &mut dyn Speak) -> Res<([u8; 4], u32)> { let mut h = [0; 8]; t.read_exact(&mut h).map_err(e)?; Ok((h[..4].try_into().unwrap(), u32::from_le_bytes(h[4..].try_into().unwrap()))) }
fn fail(t: &mut dyn Speak, n: u32) -> String { let mut b = vec![0; n.min(4096) as usize]; let _ = t.read_exact(&mut b); String::from_utf8_lossy(&b).into() }
fn answer(t: &mut dyn Speak) -> Res<()> { let (k, n) = head(t)?; match &k { b"OKAY" => Ok(()), b"FAIL" => Err(fail(t, n)), _ => Err("the phone speaks strangely".into()) } }
