//! What the start of astraOS is made of, also for the program that installs it.
pub mod about;
pub mod base;
pub mod links;
pub mod twins;
pub mod boot;
pub mod early;
pub mod nets;
pub mod other;
pub mod packs;
pub mod parts;
pub mod splash;
pub mod tree;
pub mod unit;
use std::ffi::CString;
use std::path::Path;

pub fn text(p: impl AsRef<Path>) -> String { std::fs::read(p).map(|b| String::from_utf8_lossy(&b).trim().to_string()).unwrap_or_default() }
pub fn c(s: &str) -> CString { CString::new(s.replace('\0', "")).unwrap_or_default() }
/// A line in the kernel's log: that is there before any disk is.
pub fn say(s: &str) { use std::io::Write; if let Ok(mut f) = std::fs::OpenOptions::new().write(true).open("/dev/kmsg") { let _ = f.write_all(format!("<6>astra: {s}\n").as_bytes()); } }
pub fn mount(what: &str, at: &str, kind: &str, flags: libc::c_ulong, more: &str) -> std::io::Result<()> {
    let _ = std::fs::create_dir_all(at); let (a, b, k, m) = (c(what), c(at), c(kind), c(more));
    let r = unsafe { libc::mount(a.as_ptr(), b.as_ptr(), if kind.is_empty() { std::ptr::null() } else { k.as_ptr() }, flags as _, if more.is_empty() { std::ptr::null() } else { m.as_ptr() as _ }) };
    if r == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}
pub fn umount(at: &str, lazy: bool) -> bool { let a = c(at); unsafe { libc::umount2(a.as_ptr(), if lazy { libc::MNT_DETACH } else { 0 }) == 0 } }
/// (what, at, kind, options) of everything that is mounted, in the order it came.
pub fn mounts() -> Vec<(String, String, String, String)> { let undo = |s: &str| s.replace("\\040", " ").replace("\\011", "\t").replace("\\134", "\\"); text("/proc/self/mounts").lines().filter_map(|l| { let f: Vec<&str> = l.split(' ').collect(); (f.len() > 3).then(|| (undo(f[0]), undo(f[1]), f[2].to_string(), f[3].to_string())) }).collect() }
pub fn mounted(at: &str) -> bool { mounts().iter().any(|m| m.1 == at) }
/// `key` or `key=value` of what the boot loader said.
pub fn told(key: &str) -> Option<String> { told_in(&text("/proc/cmdline"), key) }
pub fn told_in(line: &str, key: &str) -> Option<String> { line.split_whitespace().find_map(|w| if w == key { Some(String::new()) } else { w.strip_prefix(key)?.strip_prefix('=').map(String::from) }) }

#[test] fn words_of_the_boot_loader() { let l = "root=PARTUUID=ab-1 quiet astra.live x=1"; assert_eq!(told_in(l, "root").as_deref(), Some("PARTUUID=ab-1")); assert_eq!(told_in(l, "astra.live").as_deref(), Some("")); assert_eq!(told_in(l, "astra"), None); }
