//! A whole tree of files somewhere else, as it is: owners, rights, times, links
//! of both kinds, devices, and what is written beside files (their capabilities).
use std::collections::HashMap;
use std::fs;
use std::io;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use crate::c;

/// How many bytes the files below have.
pub fn size(p: &Path) -> u64 { let mut n = 0; for f in fs::read_dir(p).into_iter().flatten().flatten() { let Ok(m) = f.metadata() else { continue }; n += if m.is_dir() { 4096 + size(&f.path()) } else if m.is_file() { m.len() } else { 512 }; } n }
fn at(e: io::Error, p: &Path) -> io::Error { io::Error::new(e.kind(), format!("{}: {e}", p.display())) }
fn done(r: libc::c_int) -> io::Result<()> { if r == 0 { Ok(()) } else { Err(io::Error::last_os_error()) } }
fn beside(from: &Path, to: &Path) {
    let (f, t) = (c(&from.to_string_lossy()), c(&to.to_string_lossy())); let mut b = [0u8; 4096]; let n = unsafe { libc::llistxattr(f.as_ptr(), b.as_mut_ptr() as _, b.len()) }; if n <= 0 { return; }
    for k in b[..n as usize].split(|x| *x == 0).filter(|k| !k.is_empty()) { let k = c(&String::from_utf8_lossy(k)); let mut v = [0u8; 65536]; let n = unsafe { libc::lgetxattr(f.as_ptr(), k.as_ptr(), v.as_mut_ptr() as _, v.len()) }; if n >= 0 { unsafe { libc::lsetxattr(t.as_ptr(), k.as_ptr(), v.as_ptr() as _, n as usize, 0); } } }
}
/// The outside of a file: whose it is, what may be done with it, when it was made.
fn clothe(from: &Path, to: &Path, m: &fs::Metadata) -> io::Result<()> {
    let t = c(&to.to_string_lossy()); unsafe { done(libc::lchown(t.as_ptr(), m.uid(), m.gid()))?; if !m.file_type().is_symlink() { done(libc::chmod(t.as_ptr(), m.mode() & 0o7777))?; } } beside(from, to);
    let s = libc::timespec { tv_sec: m.mtime() as _, tv_nsec: m.mtime_nsec() as _ }; unsafe { libc::utimensat(libc::AT_FDCWD, t.as_ptr(), [s, s].as_ptr(), libc::AT_SYMLINK_NOFOLLOW); } Ok(())
}
type Open = Box<dyn FnMut(&Path) -> io::Result<Box<dyn io::Read>>>;
/// How many files may fail to be read before it is given up: a stick that was pulled out fails them all.
const FEW: usize = 24;
pub struct Copy<'a> { pub tell: &'a mut dyn FnMut(u64), /// not these, by their way from the top
    pub not: &'a dyn Fn(&Path) -> bool, links: HashMap<(u64, u64), PathBuf>, n: u64, open: Open, /// what could not be read at once, and why
    late: Vec<(PathBuf, PathBuf, io::Error)>, pause: u64 }
impl<'a> Copy<'a> {
    pub fn new(tell: &'a mut dyn FnMut(u64), not: &'a dyn Fn(&Path) -> bool) -> Copy<'a> { Copy { tell, not, links: HashMap::new(), n: 0, open: Box::new(|p| Ok(Box::new(fs::File::open(p)?))), late: vec![], pause: 700 } }
    /// What is in the folder `from` into the folder `to`. An error names the file that could not be read, or the one that could not be written:
    /// by that one knows which of the two disks is at fault.
    pub fn all(&mut self, from: &Path, to: &Path) -> io::Result<()> { self.dir(from, to, Path::new(""))?; self.again() }
    fn dir(&mut self, from: &Path, to: &Path, rel: &Path) -> io::Result<()> {
        let m = from.symlink_metadata().map_err(|e| at(e, from))?; if !to.is_dir() { fs::create_dir_all(to).map_err(|e| at(e, to))?; } let mut l: Vec<_> = fs::read_dir(from).map_err(|e| at(e, from))?.flatten().collect(); l.sort_by_key(|f| f.file_name());
        for f in l { let r = rel.join(f.file_name()); if (self.not)(&r) { continue; } let (a, b) = (f.path(), to.join(f.file_name())); let m = f.metadata().map_err(|e| at(e, &a))?; if m.is_dir() { self.dir(&a, &b, &r)?; self.n += 4096; } else { self.one(&a, &b, &m)?; } }
        clothe(from, to, &m).map_err(|e| at(e, to))
    }
    fn one(&mut self, a: &Path, b: &Path, m: &fs::Metadata) -> io::Result<()> {
        let w = |e| at(e, b); if b.symlink_metadata().is_ok() { if b.is_dir() && !b.is_symlink() { fs::remove_dir_all(b).map_err(w)?; } else { fs::remove_file(b).map_err(w)?; } }
        if m.nlink() > 1 { if let Some(p) = self.links.get(&(m.dev(), m.ino())) { return fs::hard_link(p, b).map_err(w); } self.links.insert((m.dev(), m.ino()), b.into()); }
        let t = m.file_type(); if t.is_symlink() { std::os::unix::fs::symlink(fs::read_link(a).map_err(|e| at(e, a))?, b).map_err(w)?; }
        else if t.is_file() { match self.bytes(a, b, m.len()) { Err(Fail::Read(e)) if self.late.len() < FEW => { self.late.push((a.into(), b.into(), e)); return Ok(()); } Err(Fail::Read(e)) => return Err(at(e, a)), Err(Fail::Write(e)) => return Err(w(e)), Ok(()) => {} } }
        else { done(unsafe { libc::mknod(c(&b.to_string_lossy()).as_ptr(), m.mode() as _, m.rdev() as _) }).map_err(w)?; }
        if !t.is_file() { self.n += 512; } clothe(a, b, m).map_err(w)?; (self.tell)(self.n); Ok(())
    }
    /// The bytes of one file. What was already there of it (a link may lie on it) is written anew.
    fn bytes(&mut self, a: &Path, b: &Path, len: u64) -> Result<(), Fail> {
        let mut o = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(b).map_err(Fail::Write)?; let mut i = (self.open)(a).map_err(Fail::Read)?; let was = self.n; let (mut n, mut buf) = (0u64, vec![0u8; 1 << 20]);
        loop { match io::Read::read(&mut i, &mut buf) { Ok(0) => break, Ok(k) => { io::Write::write_all(&mut o, &buf[..k]).map_err(Fail::Write)?; n += k as u64; self.n += k as u64; (self.tell)(self.n); } Err(e) if e.kind() == io::ErrorKind::Interrupted => {} Err(e) => { self.n = was; return Err(Fail::Read(e)); } } }
        if n != len { self.n = was; return Err(Fail::Read(io::Error::new(io::ErrorKind::UnexpectedEof, "not whole"))); } Ok(())
    }
    /// What could not be read the first time: a stick or its port often gives it a little later. (The kernel keeps a block that
    /// went wrong until others took its place, so it is asked for only after the rest, and with the kept pages given up.)
    fn again(&mut self) -> io::Result<()> {
        for k in 1..=4u64 {
            if self.late.is_empty() { return Ok(()); } std::thread::sleep(std::time::Duration::from_millis(self.pause * k)); let _ = fs::write("/proc/sys/vm/drop_caches", "1");
            for (a, b, _) in std::mem::take(&mut self.late) {
                if k > 1 { for f in a.parent().and_then(|d| fs::read_dir(d).ok()).into_iter().flatten().flatten().filter(|f| f.path() != a && f.metadata().is_ok_and(|m| m.is_file() && m.len() < 4 << 20)).take(40) { let _ = fs::read(f.path()); } }
                let m = a.symlink_metadata().map_err(|e| at(e, &a))?; match self.bytes(&a, &b, m.len()) { Ok(()) => { clothe(&a, &b, &m).map_err(|e| at(e, &b))?; if let (Some(x), Some(y)) = (a.parent(), b.parent()) { if let Ok(m) = x.symlink_metadata() { let _ = clothe(x, y, &m); } } } Err(Fail::Read(e)) => self.late.push((a, b, e)), Err(Fail::Write(e)) => return Err(at(e, &b)) }
            }
        }
        match self.late.pop() { Some((a, _, e)) => Err(at(e, &a)), None => Ok(()) }
    }
}
enum Fail { Read(io::Error), Write(io::Error) }

/// A stick that does not give a file the first time, one that never does, and a disk that does not take one.
#[test] fn what_cannot_be_read() {
    let d = std::env::temp_dir().join(format!("astra-tree-late-{}", std::process::id())); let _ = fs::remove_dir_all(&d); let (a, b) = (d.join("a"), d.join("b")); fs::create_dir_all(a.join("x")).unwrap(); for i in 0..40 { fs::write(a.join(format!("x/f{i:02}")), vec![i as u8; 3000]).unwrap(); } fs::hard_link(a.join("x/f07"), a.join("x/g")).unwrap();
    struct Bad(fs::File, bool); impl io::Read for Bad { fn read(&mut self, b: &mut [u8]) -> io::Result<usize> { if std::mem::take(&mut self.1) { let n = b.len().min(100); return self.0.read(&mut b[..n]); } Err(io::Error::from_raw_os_error(libc::EIO)) } }
    let open = |which: &'static str, times: usize| -> Open { let mut left = times; Box::new(move |p| { let f = fs::File::open(p)?; if left > 0 && p.to_string_lossy().contains(which) { left -= 1; return Ok(Box::new(Bad(f, true))); } Ok(Box::new(f)) }) };
    let no = |_: &Path| false; let go = |o: Open, to: &Path| { let mut n = 0; let mut t = |k| n = k; let mut c = Copy::new(&mut t, &no); c.open = o; c.pause = 1; let r = c.all(&a, to); (r, n) };
    let (r, n) = go(open("x/f07", 2), &b); r.unwrap(); assert_eq!(fs::read(b.join("x/f07")).unwrap(), vec![7u8; 3000]); assert_eq!(fs::read(b.join("x/g")).unwrap(), vec![7u8; 3000]); assert_eq!(n, 40 * 3000 + 4096); assert_eq!(b.join("x").metadata().unwrap().mtime(), a.join("x").metadata().unwrap().mtime());
    let (r, _) = go(open("x/f07", 99), &d.join("c")); let t = r.unwrap_err().to_string(); assert!(t.contains("/a/x/f07") && !t.contains("/c/"), "{t}"); let (r, _) = go(open("x/f", 999), &d.join("e")); assert!(r.is_err());
    fs::create_dir_all(d.join("w")).unwrap(); fs::write(d.join("w/x"), "a file where a folder goes").unwrap(); let (r, _) = go(open("none", 0), &d.join("w")); let t = r.unwrap_err().to_string(); assert!(t.contains("/w/x"), "{t}"); let _ = fs::remove_dir_all(&d);
}

#[test] fn as_it_is() {
    let d = std::env::temp_dir().join(format!("astra-tree-{}", std::process::id())); let _ = fs::remove_dir_all(&d); let (a, b) = (d.join("a"), d.join("b")); fs::create_dir_all(a.join("x/y")).unwrap(); fs::create_dir_all(a.join("no")).unwrap(); fs::write(a.join("x/y/f"), "hello").unwrap(); fs::hard_link(a.join("x/y/f"), a.join("x/g")).unwrap(); std::os::unix::fs::symlink("y/f", a.join("x/l")).unwrap(); fs::write(a.join("no/n"), "").unwrap();
    use std::os::unix::fs::PermissionsExt; fs::set_permissions(a.join("x/y/f"), fs::Permissions::from_mode(0o751)).unwrap(); let mut n = 0; let not = |p: &Path| p == Path::new("no"); Copy::new(&mut |k| n = k, &not).all(&a, &b).unwrap();
    assert_eq!(fs::read(b.join("x/g")).unwrap(), b"hello"); assert_eq!(b.join("x/g").metadata().unwrap().ino(), b.join("x/y/f").metadata().unwrap().ino()); assert_eq!(fs::read_link(b.join("x/l")).unwrap(), Path::new("y/f")); assert_eq!(b.join("x/y/f").metadata().unwrap().mode() & 0o7777, 0o751); assert_eq!(a.join("x/y/f").metadata().unwrap().mtime(), b.join("x/y/f").metadata().unwrap().mtime()); assert!(!b.join("no").exists() && n > 5);
    Copy::new(&mut |_| {}, &not).all(&a, &b).unwrap(); let _ = fs::remove_dir_all(&d);
}
