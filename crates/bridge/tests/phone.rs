//! A phone made of this computer: it listens on a port as Android does, asks for the key, and answers with what `sh` says here.
#![cfg(unix)]
use base64::Engine;
use bridge::{adb::*, key::Key, phone::Phone};
use rsa::BigUint;
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Default)] struct Is { /// the key it knows already
    knows: Option<String>, asked: u32, v2: bool, root: PathBuf, small: u32 }
type Shared = Arc<Mutex<Is>>;
fn checks(open: &str, token: &[u8], sig: &[u8]) -> bool {
    let b = base64::engine::general_purpose::STANDARD.decode(open.split(' ').next().unwrap()).unwrap(); let n = BigUint::from_bytes_le(&b[8..264]); let m = BigUint::from_bytes_be(sig).modpow(&BigUint::from(65537u32), &n).to_bytes_be(); m.len() == 255 && m.ends_with(token) && m[0] == 1
}
/// One conversation's way out: waits for the OKAY after each piece.
struct Out<'a> { s: &'a mut TcpStream, me: u32, it: u32, had: Vec<u8> }
impl Out<'_> {
    fn say(&mut self, b: &[u8]) { for p in b.chunks(4096) { send(self.s, WRTE, self.me, self.it, p).unwrap(); loop { let k = read(self.s).unwrap(); if k.cmd == OKAY { break; } if k.cmd == WRTE { self.had.extend(k.data); send(self.s, OKAY, self.me, self.it, &[]).unwrap(); } } } }
    /// So many bytes that came; what is left waits.
    fn take(&mut self, n: usize) -> Vec<u8> { while self.had.len() < n { let k = read(self.s).unwrap(); if k.cmd == WRTE { self.had.extend(k.data); send(self.s, OKAY, self.me, self.it, &[]).unwrap(); } else if k.cmd == CLSE { return vec![]; } } self.had.drain(..n).collect() }
}
fn phone(is: Shared) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap(); let at = l.local_addr().unwrap().to_string();
    std::thread::spawn(move || for s in l.incoming() { let (is, mut s) = (is.clone(), s.unwrap()); std::thread::spawn(move || {
        assert_eq!(read(&mut s).unwrap().cmd, CNXN); let token = [9u8; 20];
        loop { send(&mut s, AUTH, 1, 0, &token).unwrap(); let p = read(&mut s).unwrap(); assert_eq!(p.cmd, AUTH); let mut i = is.lock().unwrap(); match p.a { 2 => if i.knows.as_ref().is_some_and(|k| checks(k, &token, &p.data)) { break; }, 3 => { i.asked += 1; i.knows = Some(String::from_utf8_lossy(&p.data).trim_end_matches('\0').into()); break; } _ => panic!() } }
        let (v2, small, root) = { let i = is.lock().unwrap(); (i.v2, i.small, i.root.clone()) }; send(&mut s, CNXN, 0x0100_0001, small, format!("device::ro.product.name=x;features={}\0", if v2 { "shell_v2,cmd" } else { "cmd" }).as_bytes()).unwrap(); let mut me = 100;
        while let Ok(p) = read(&mut s) { if p.cmd != OPEN { continue; } me += 1; let what = String::from_utf8_lossy(&p.data).trim_end_matches('\0').to_string(); let sh = |c: &str| std::process::Command::new("sh").arg("-c").arg(c).current_dir(&root).output().unwrap();
            if !["shell", "sync:"].iter().any(|k| what.starts_with(k)) { send(&mut s, CLSE, 0, p.a, &[]).unwrap(); continue; }
            send(&mut s, OKAY, me, p.a, &[]).unwrap(); let mut o = Out { s: &mut s, me, it: p.a, had: vec![] }; let file = |n: &str| root.join(n.trim_start_matches('/'));
            if let Some(c) = what.strip_prefix("shell,v2,raw:") { let r = sh(c); let mut b = vec![]; for (k, d) in [(1u8, r.stdout), (2, r.stderr), (3, vec![r.status.code().unwrap() as u8])] { if !d.is_empty() { b.push(k); b.extend((d.len() as u32).to_le_bytes()); b.extend(d); } } o.say(&b); }
            else if let Some(c) = what.strip_prefix("shell:") { let r = sh(c); o.say(&r.stdout.iter().flat_map(|c| if *c == b'\n' { vec![b'\r', b'\n'] } else { vec![*c] }).collect::<Vec<_>>()); }
            else { loop { let h = o.take(8); if h.len() < 8 { break; } let n = u32::from_le_bytes(h[4..].try_into().unwrap()); match &h[..4] {
                b"SEND" => { let p = String::from_utf8(o.take(n as usize)).unwrap(); let (p, m) = p.rsplit_once(',').unwrap(); assert_eq!(m.parse::<u32>().unwrap() & 0o170000, 0o100000); let mut b = vec![]; loop { let h = o.take(8); let n = u32::from_le_bytes(h[4..].try_into().unwrap()); if &h[..4] == b"DONE" { break; } assert!(&h[..4] == b"DATA" && n <= 65536); b.extend(o.take(n as usize)); } match std::fs::write(file(p), b) { Ok(_) => o.say(b"OKAY\0\0\0\0"), Err(_) => { let mut v = b"FAIL".to_vec(); v.extend(10u32.to_le_bytes()); v.extend(b"no way in!"); o.say(&v); } } }
                b"RECV" => { let p = String::from_utf8(o.take(n as usize)).unwrap(); match std::fs::read(file(&p)) { Ok(b) => { let mut v = vec![]; for c in b.chunks(65536) { v.extend(b"DATA"); v.extend((c.len() as u32).to_le_bytes()); v.extend(c); } v.extend(b"DONE\0\0\0\0"); o.say(&v); } Err(_) => { let mut v = b"FAIL".to_vec(); v.extend(7u32.to_le_bytes()); v.extend(b"not her"); o.say(&v); } } }
                _ => break } } }
            let _ = send(&mut s, CLSE, me, p.a, &[]);
        } }); }); at
}
fn one(v2: bool, small: u32) -> (Shared, String, PathBuf) { static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); let d = std::env::temp_dir().join(format!("astra-phone-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst))); std::fs::create_dir_all(d.join("data/local/tmp")).unwrap(); let s: Shared = Arc::new(Mutex::new(Is { v2, small, root: d.clone(), ..Default::default() })); let at = phone(s.clone()); (s, at, d) }
fn dial(at: &str, k: &str, asked: &mut u32) -> Phone { let p = std::env::temp_dir().join(format!("astra-try-key-{}-{k}", std::process::id())); let s = TcpStream::connect(at).unwrap(); Phone::on(Box::new(s), at, &|| Key::at(&p), &mut || *asked += 1).unwrap() }

#[test] fn it_is_let_in_once_and_known_after() { let (s, at, d) = one(true, 1 << 20); let mut n = 0; dial(&at, "a", &mut n); assert_eq!(n, 1); dial(&at, "a", &mut n); assert_eq!((n, s.lock().unwrap().asked), (1, 1)); std::fs::remove_dir_all(d).unwrap(); }
#[test] fn commands() { for v2 in [true, false] { let (_s, at, d) = one(v2, 4096); let mut p = dial(&at, "b", &mut 0);
    assert_eq!(p.run("echo hello; exit 3").unwrap(), ("hello\n".into(), 3)); assert_eq!(p.say("echo a; echo b").unwrap(), "a\nb"); assert!(p.say("false").is_err()); let mut l = vec![]; p.run_with("for i in 1 2 3; do echo $i; done", &mut |x| l.push(x.to_string())).unwrap(); if v2 { assert_eq!(l, ["1", "2", "3"]); } else { assert_eq!(&l[..3], ["1", "2", "3"]); }
    let long = p.say("i=0; while [ $i -lt 3000 ]; do echo 0123456789; i=$((i+1)); done").unwrap(); assert_eq!(long.len(), 3000 * 11 - 1); assert!(p.restart("recovery").is_err()); assert_eq!(p.say("echo still").unwrap(), "still"); std::fs::remove_dir_all(d).unwrap(); } }
#[test] fn files() { let (_s, at, d) = one(true, 16384); let mut p = dial(&at, "c", &mut 0); let b: Vec<u8> = (0..300_001u32).map(|i| (i * 7 % 251) as u8).collect(); let mut far = 0;
    p.put(&mut &b[..], "/data/local/tmp/x", 0o644, &mut |n| far = n).unwrap(); assert_eq!(far, b.len() as u64); assert_eq!(std::fs::read(d.join("data/local/tmp/x")).unwrap(), b); let mut c = vec![]; p.get("/data/local/tmp/x", &mut c, &mut |_| {}).unwrap(); assert_eq!(b, c);
    assert_eq!(p.put(&mut &b[..], "/nowhere/x", 0o644, &mut |_| {}).unwrap_err(), "no way in!"); assert_eq!(p.get("/nowhere", &mut vec![], &mut |_| {}).unwrap_err(), "not her"); p.put(&mut &b""[..], "/data/local/tmp/none", 0o644, &mut |_| {}).unwrap(); assert_eq!(p.say("echo on").unwrap(), "on"); std::fs::remove_dir_all(d).unwrap(); }
