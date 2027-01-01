//! The small partition the computer starts from: the kernel and its first
//! system are copied there from /boot whenever Debian's packages have made new
//! ones, and the boot loader is told how to start them. The kernel that worked
//! last stays beside the new one.
use crate::{mount, say, text, umount};
use std::fs;
use std::path::{Path, PathBuf};

type Res<T> = Result<T, String>;
fn bad<T: std::fmt::Display>(what: &str) -> impl Fn(T) -> String + '_ { move |e| format!("{what}: {e}") }
const AT: &str = "/run/astra/esp";
/// How the boot loader looks, and what it starts (image/debian/build.py).
const LOOK: &str = "System/Library/Astra/boot/limine.conf";

/// The names of the two partitions in a system's fstab: (the system's, the one it starts from).
fn parts(fstab: &str) -> (Option<String>, Option<String>) { let g = |at: &str| fstab.lines().map(|l| l.split_whitespace().collect::<Vec<_>>()).find(|f| f.len() > 2 && f[1] == at).map(|f| f[0].to_string()); (g("/"), g("/boot/efi")) }
fn device(name: &str) -> Option<PathBuf> { find(name).or_else(|| { crate::links::make(); find(name) }) }
fn find(name: &str) -> Option<PathBuf> { let p = match name.split_once('=') { Some(("PARTUUID", i)) => format!("/dev/disk/by-partuuid/{}", i.to_lowercase()), Some(("UUID", i)) => format!("/dev/disk/by-uuid/{i}"), Some(_) => return None, None => name.into() }; fs::canonicalize(p).ok() }
struct Esp(bool); impl Drop for Esp { fn drop(&mut self) { unsafe { libc::sync(); } if self.0 { umount(AT, false); } } }
fn open(root: &Path) -> Res<Option<Esp>> { let Some(d) = parts(&text(root.join("etc/fstab"))).1 else { return Ok(None) }; let d = device(&d).ok_or_else(|| format!("{d} is not there"))?; mount(&d.to_string_lossy(), AT, "vfat", 0, "umask=0077").map_err(bad("the startup partition"))?; Ok(Some(Esp(true))) }
fn put(p: &Path, b: &[u8]) -> Res<()> { if let Some(d) = p.parent() { fs::create_dir_all(d).map_err(bad("the startup partition"))?; } let n = p.with_extension("new"); let r = fs::write(&n, b).and_then(|_| fs::File::open(&n)?.sync_all()).and_then(|_| if fs::read(&n)? == b { fs::rename(&n, p) } else { Err(std::io::Error::other("it reads back otherwise")) }); if r.is_err() { let _ = fs::remove_file(&n); } r.map_err(bad("the startup partition")) }

/// "7.3.8+deb13-amd64" as numbers, to be compared.
fn order(v: &str) -> Vec<u64> { v.split(|c: char| !c.is_ascii_digit()).filter(|n| !n.is_empty()).take(6).map(|n| n.parse().unwrap_or(0)).collect() }
fn newest(names: &[String]) -> Option<String> { names.iter().filter_map(|n| n.strip_prefix("vmlinuz-")).filter(|v| names.contains(&format!("initrd.img-{v}"))).max_by_key(|v| order(v)).map(String::from) }
/// The settings of the boot loader. `old`: the kernel of before is there too; `other`: FreeTNU is there, and whether it is the one that starts by itself.
pub fn config(look: &str, root: &str, more: &str, old: bool, other: Option<bool>) -> String {
    let t = look.replace("@ROOT@", root).replace("@MORE@", more.trim()); let Some(first) = other else { return with_old(&t, old) }; let l = with_old(&t, old); let t = t.trim_end(); let rest = l.trim_end().strip_prefix(t).unwrap_or(""); let c = format!("{t}\n{}{rest}\n", crate::other::entry(root, more)); if first { crate::other::shown(&c) } else { c }
}
/// Debian is gone from this computer, and Linux with it.
pub fn alone(look: &str, root: &str, more: &str, old: Option<&str>) -> String { let e = crate::other::entry(root, more); let b = if let Some(old) = old { e.replace(crate::other::NAME, "astraOS (the version before)").replace("/boot/astra/freetnu\n", &format!("/boot/astra/{old}\n")).replace(" net=down", " astra=before net=down") } else { String::new() }; format!("{}\n{e}{b}", look.find("\n/").map_or(look, |i| &look[..i]).trim_end()) }
/// With the system of Debian its kernel goes too: what is left is FreeTNU.
pub fn without_linux(root: &Path) -> Res<()> { let Some(_esp) = open(root)? else { return Ok(()) }; let d = Path::new(AT).join("boot/astra"); for f in ["vmlinuz", "initrd.img", "version"] { let _ = fs::remove_file(d.join(f)); } let _ = fs::remove_dir_all(d.join("old")); onto(Path::new(AT), root) }
fn with_old(t: &str, old: bool) -> String {
    let t = t.to_string(); if !old { return t; } let Some(i) = t.find("\n/") else { return t }; let e = &t[i..]; let e = e.replacen("\n/astraOS", "\n/astraOS (previous kernel)", 1).replace("/boot/astra/", "/boot/astra/old/"); format!("{}\n{e}", t.trim_end())
}
/// The kernel of the version before of FreeTNU's system, by its name on the partition: often it is the one of now.
fn before_this(d: &Path, root: &Path) -> Res<Option<&'static str>> {
    let was = if crate::base::next(root) == Some(crate::base::FREETNU) { root.to_path_buf() } else { root.join(".astra-old") }; let old = d.join("freetnu.old"); let k = if crate::base::of(&was) == Some(crate::base::FREETNU) { fs::read(was.join(crate::other::HOME).join("kernel")).ok() } else { None };
    let Some(k) = k else { let _ = fs::remove_file(old); return Ok(None) }; if fs::read(d.join("freetnu")).is_ok_and(|x| x == k) { let _ = fs::remove_file(old); return Ok(Some("freetnu")); } if !fs::read(&old).is_ok_and(|x| x == k) { put(&old, &k)?; } Ok(Some("freetnu.old"))
}
/// The newest kernel of the system at `root` on the partition it starts from.
pub fn lay(root: &Path) -> Res<()> { let Some(_esp) = open(root)? else { return Ok(()) }; onto(Path::new(AT), root) }
/// The same, on a startup partition that is mounted at `at`.
pub fn onto(at: &Path, root: &Path) -> Res<()> {
    let id = parts(&text(root.join("etc/fstab"))).0.and_then(|d| d.strip_prefix("PARTUUID=").map(String::from)).ok_or("the system's partition has no number")?;
    // (the system that will be there with the next start, where Debian has been fetched again)
    let next = crate::base::next(root) == Some(crate::base::DEBIAN); let from = &if next { root.join(".astra-new") } else { root.to_path_buf() };
    let names: Vec<String> = fs::read_dir(from.join("boot")).map_err(bad("/boot"))?.flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect(); let d = at.join("boot/astra"); let now = text("/proc/sys/kernel/osrelease"); let there = text(d.join("version"));
    // (a system of FreeTNU brings no Linux: the one on the partition stays as it is, as the way back to Debian, or has been removed with that)
    let free = crate::base::of(from) == Some(crate::base::FREETNU); let v = if free { there.clone() } else { newest(&names).ok_or("there is no kernel in /boot")? };
    // (only one that has started stays as the one of before)
    if (there == now || crate::other::runs() && !there.is_empty()) && there != v { let _ = fs::remove_dir_all(d.join("old")); fs::create_dir_all(d.join("old")).map_err(bad("the startup partition"))?; for f in ["vmlinuz", "initrd.img", "version"] { fs::rename(d.join(f), d.join("old").join(f)).map_err(bad("the startup partition"))?; } }
    if !free { for (a, b) in [(format!("boot/vmlinuz-{v}"), "vmlinuz"), (format!("boot/initrd.img-{v}"), "initrd.img")] { let b_ = fs::read(from.join(&a)).map_err(bad(&a))?; let to = d.join(b); if to.metadata().is_ok_and(|m| m.len() == b_.len() as u64) && fs::read(&to).is_ok_and(|x| x == b_) { continue; } if let Err(e) = put(&to, &b_) { let _ = fs::remove_dir_all(d.join("old")); if put(&to, &b_).is_err() { return Err(e); } } } put(&d.join("version"), format!("{v}\n").as_bytes())?; }
    let old = ["vmlinuz", "initrd.img"].iter().all(|f| d.join("old").join(f).exists()); let other = match crate::other::id(root) { Some(_) => { let h = crate::base::home(root); let b = fs::read(h.join("kernel")).map_err(bad("FreeTNU"))?; for (to, b) in [("freetnu", b), ("start.splash", fs::read(root.join("System/Library/Astra/boot/start.splash")).unwrap_or_default())] { let to = d.join(to); if !fs::read(&to).is_ok_and(|x| x == b) { put(&to, &b)?; } } Some(crate::other::first(root)) } None => { for f in ["freetnu", "start.splash"] { let _ = fs::remove_file(d.join(f)); } None } }; let c = config(&fs::read_to_string(from.join(LOOK)).map_err(bad(LOOK))?, &id, &text(root.join("etc/astra/boot-options")), old, other); let c = if free && !d.join("vmlinuz").exists() { alone(&fs::read_to_string(from.join(LOOK)).unwrap_or_default(), &id, &text(root.join("etc/astra/boot-options")), before_this(&d, root)?) } else if other.is_some() && crate::other::by_menu(root) { crate::other::shown(&c) } else { c }; for p in ["boot/limine/limine.conf", "EFI/BOOT/limine.conf"] { put(&at.join(p), c.as_bytes())?; } // (the kernel of FreeTNU goes once the system of then is not kept any more)
    if !root.join(".astra-old/sbin/bootd").exists() && root.join(".astra-old/info").exists() || !root.join(".astra-old").exists() && !root.join(".astra-next").exists() { for f in ["boot/freetnu", "boot/freetnu.old", "boot/start.splash", "boot/limine/before.conf"] { let _ = fs::remove_file(at.join(f)); } }
    say(&format!("the computer starts with Linux {v}")); Ok(())
}
/// `astra-init kernel`: called by the packages of Debian after each new kernel or first system.
pub fn kernel() -> i32 { if !Path::new("/proc/self").exists() || crate::early::here() { return 0; } let _one = lock(); match lay(Path::new("/")) { Ok(()) => { let _ = fs::remove_file("/var/lib/astra/moved"); if Path::new("/run/astra-desktop").exists() && !Path::new("/run/astra-live").exists() { if let Some(k) = crate::other::id(Path::new("/")) { if crate::other::runs() { crate::other::renewed(Path::new("/"), &k); } else { crate::other::ask(Path::new("/"), &k); } } } crate::other::stands_back(Path::new("/")); 0 } Err(e) => { eprintln!("astra-init: {e}"); say(&e); 1 } } }
fn lock() -> Option<fs::File> { use std::os::fd::AsRawFd; let _ = fs::create_dir_all("/run/astra"); let f = fs::File::create("/run/astra/kernel.lock").ok()?; unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX); } Some(f) }
/// The boot loader starts again what it started before the update.
pub fn before(root: &Path) { match open(root) { Ok(Some(_esp)) => { let a = Path::new(AT); if let Ok(b) = fs::read(a.join("boot/limine/before.conf")) { for p in ["boot/limine/limine.conf", "EFI/BOOT/limine.conf"] { if let Err(e) = put(&a.join(p), &b) { say(&e); } } } else { say("there is nothing of before to start"); } } Ok(None) => say("no startup partition"), Err(e) => say(&e) } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn the_newest_kernel() { let l: Vec<String> = ["vmlinuz-7.3.8+deb13-amd64", "initrd.img-7.3.8+deb13-amd64", "vmlinuz-7.3.11+deb13-amd64", "initrd.img-7.3.11+deb13-amd64", "vmlinuz-7.4.0-amd64", "config-7.4.0-amd64"].map(String::from).to_vec(); assert_eq!(newest(&l).as_deref(), Some("7.3.11+deb13-amd64")); }
    #[test] fn both_kernels_can_be_started() { let c = config("timeout: 0\n\n/astraOS\n    path: boot():/boot/astra/vmlinuz\n    cmdline: root=PARTUUID=@ROOT@ quiet @MORE@\n", "ab", "x=1", true, None); assert!(c.contains("/astraOS\n    path: boot():/boot/astra/vmlinuz\n    cmdline: root=PARTUUID=ab quiet x=1\n")); assert!(c.contains("/astraOS (previous kernel)\n    path: boot():/boot/astra/old/vmlinuz\n")); assert!(c.starts_with("timeout: 0\n")); }
    #[test] fn freetnu_beside_linux() {
        let l = "timeout: 0\n\n/astraOS\n    path: boot():/boot/astra/vmlinuz\n    cmdline: root=PARTUUID=@ROOT@ quiet @MORE@\n"; let c = config(l, "ab", "x=1", true, Some(false)); let at = |w: &str| c.find(w).unwrap(); assert!(at("\n/astraOS\n") < at("\n/astraOS on FreeTNU\n") && at("\n/astraOS on FreeTNU\n") < at("\n/astraOS (previous kernel)\n")); assert!(c.contains("path: boot():/boot/astra/freetnu\n") && c.contains("root=PARTUUID=ab init=/sbin/init parts=/System/Library/Astra/freetnu net=down quiet splash vt=off panic=30 x=1\n") && !c.contains("default_entry"));
        assert!(config(l, "ab", "", false, Some(true)).starts_with("timeout: 5\ndefault_entry: 2\n")); assert_eq!(c.matches("\n/").count(), 3);
    }
    #[test] fn without_debian() { let c = alone("timeout: 0\n\n/astraOS\n    path: boot():/boot/astra/vmlinuz\n", "ab", "", None); assert!(c.starts_with("timeout: 0\n\n/astraOS on FreeTNU\n") && !c.contains("vmlinuz") && c.matches("\n/").count() == 1, "{c}"); let c = alone("timeout: 0\n\n/x\n", "ab", "", Some("freetnu.old")); assert!(c.contains("\n/astraOS (the version before)\n") && c.contains("freetnu.old\n") && c.contains(" astra=before net=down") && c.matches("PARTUUID=ab").count() == 2, "{c}"); }
    #[test] fn where_it_starts_from() { assert_eq!(parts("# x\nPARTUUID=aa / ext4 defaults 0 1\nPARTUUID=bb /boot/efi vfat noauto 0 2\n"), (Some("PARTUUID=aa".into()), Some("PARTUUID=bb".into()))); }
}
