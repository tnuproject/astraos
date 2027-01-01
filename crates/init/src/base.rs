//! The two bases of astraOS. What people have (their files, apps, settings,
//! networks, accounts) belongs to neither of them; the system around it is made
//! of Debian or of FreeTNU, and one of the two lies at the top of the disk. The
//! other, if it is kept, lies switched off in /.astra-other.
//!
//! Each kernel makes the system its own as it starts: what is laid down by
//! the program that fetches it (/.astra-new, and /.astra-next says what it is)
//! or kept in /.astra-other changes places with what is there, by name, without
//! copying. FreeTNU does it as the first program (one.rs), Linux in its small
//! first system (early.rs). So whoever chooses Linux in the boot loader gets
//! Debian, and a FreeTNU that gets stuck ends with Debian at the next start,
//! without anybody having to do anything.
use crate::early::{change_all, exchange, gone, names, put, settle, sync, undo};
use crate::{other, text};
use std::fs;
use std::path::{Path, PathBuf};

type Res<T> = Result<T, String>;
pub const DEBIAN: &str = "debian"; pub const FREETNU: &str = "freetnu";
/// Whether the whole base is to be FreeTNU's, and what becomes of Debian then: keep or remove (below /var/lib/astra/kernel).
const FULL: &str = "var/lib/astra/kernel/full";
fn aside(r: &Path) -> PathBuf { r.join(".astra-aside") }
pub fn kept(r: &Path) -> PathBuf { r.join(".astra-other") }

/// What the system is made of that lies at `r` (none: there is none).
pub fn of(r: &Path) -> Option<&'static str> { if r.join("usr/bin/dpkg").exists() { Some(DEBIAN) } else if r.join("usr/share/freetnu/profiles/astra.profile").exists() { Some(FREETNU) } else { None } }
/// Its version of astraOS.
pub fn version(r: &Path) -> String { text(r.join("etc/os-release")).lines().find_map(|l| l.strip_prefix("VERSION_ID=")).unwrap_or("").trim_matches('"').to_string() }
/// What has been laid down for the next start, if it is whole.
pub fn next(r: &Path) -> Option<&'static str> { let n = r.join(".astra-next"); if !n.join("whole").exists() { return None; } match text(n.join("base")).as_str() { DEBIAN => Some(DEBIAN), FREETNU => Some(FREETNU), _ => None } }
pub fn full(r: &Path) -> Option<String> { Some(text(r.join(FULL))).filter(|t| t == "keep" || t == "remove") }
pub fn set_full(r: &Path, how: Option<&str>) -> Res<()> { let f = r.join(FULL); match how { Some(h) => put(&f, &format!("{h}\n"), 0o644), None => { let _ = fs::remove_file(f); Ok(()) } } }

/// The version before of FreeTNU's system comes back with the next start.
fn returns(r: &Path) -> bool { r.join(".astra-old/back").exists() && of(r) == Some(FREETNU) && of(&r.join(".astra-old")) == Some(FREETNU) }
/// Where the kernel of FreeTNU is that starts next, and what belongs to it: in the system that will be there then.
pub fn home(r: &Path) -> PathBuf {
    let at = |p: PathBuf| p.join(other::HOME); if next(r) == Some(FREETNU) { return at(r.join(".astra-new")); } if returns(r) { return at(r.join(".astra-old")); } if of(r) != Some(FREETNU) && full(r).is_some() && of(&kept(r)) == Some(FREETNU) { return at(kept(r)); } at(r.into())
}
/// Is the system that lies there to change places, now that `kernel` starts? (freetnu, or debian for Linux)
pub fn due(r: &Path, kernel: &str) -> bool {
    // (a change that a power cut stopped goes on, whichever kernel comes)
    if aside(r).exists() && next(r).is_some() { return true; }
    // (a new version of FreeTNU's system, or the one before it again)
    if of(r) == Some(kernel) { return kernel == FREETNU && (next(r) == Some(FREETNU) || returns(r)); }
    if next(r) == Some(kernel) { return true; } of(&kept(r)) == Some(kernel) && (kernel == DEBIAN || full(r).is_some() && other::wish(r) == FREETNU)
}
/// The system of FreeTNU is about to come for the first time, or Debian is to be deleted for it: somebody has to
/// say that all is well, also where FreeTNU's kernel was good already.
pub fn asks(r: &Path) -> bool { of(r) == Some(DEBIAN) && (next(r) == Some(FREETNU) || full(r).as_deref() == Some("remove")) }
/// The system that lies at the top and the one that waits change places.
pub fn turn(r: &Path) -> Res<()> {
    let (new, nx) = (r.join(".astra-new"), r.join(".astra-next"));
    if nx.join("same").exists() && next(r).is_some() { return renew(r); } if of(r) == Some(FREETNU) && !aside(r).exists() && r.join(".astra-old/back").exists() { return undo(r); }
    if next(r).is_none() {
        // (what people changed meanwhile goes along: accounts, networks, the name of the computer)
        let k = kept(r); let b = of(&k).ok_or("there is no other system here")?; same_nets(r, &k); settle(r, &k)?; fs::create_dir_all(&nx).map_err(|e| e.to_string())?; put(&nx.join("base"), &format!("{b}\n"), 0o644)?; gone(&new); fs::rename(&k, &new).map_err(|e| e.to_string())?; gone(&new.join("info")); sync(); put(&nx.join("whole"), "", 0o644)?; sync();
    }
    else if !aside(r).exists() { let _ = settle(r, &new); }
    // (what the last update of the old base remembered is of no use to the new one)
    let old = r.join(".astra-old"); if old.exists() { let g = r.join(".astra-gone"); gone(&g); let _ = fs::rename(&old, &g); }
    let a = aside(r); fs::create_dir_all(&a).map_err(|e| e.to_string())?; sync(); change_all(r, &a)?; let k = kept(r); gone(&k); fs::rename(&a, &k).map_err(|e| e.to_string())?; gone(&nx); sync(); Ok(())
}
/// The same base, in a new version: the old one stays as the one of before.
fn renew(r: &Path) -> Res<()> { let (old, goes) = (r.join(".astra-old"), r.join(".astra-next/goes")); if !goes.exists() { gone(&old); sync(); put(&goes, "", 0o644)?; sync(); } exchange(r)?; gone(&r.join(".astra-next")); sync(); Ok(()) }
/// Networks that were forgotten meanwhile are not to come back.
fn same_nets(r: &Path, k: &Path) { let n = "etc/NetworkManager/system-connections"; if r.join(n).is_dir() { gone(&k.join(n)); } }
/// A new system has been laid out in /.astra-new: it gets what is the person's, and waits for the next start.
pub fn ready(r: &Path) -> Res<()> { let new = r.join(".astra-new"); let b = of(&new).ok_or("/.astra-new is not a system")?; if of(r) == Some(b) && b == DEBIAN { return Err(format!("this is {b} already")); } settle(r, &new)?; let nx = r.join(".astra-next"); gone(&nx); fs::create_dir_all(&nx).map_err(|e| e.to_string())?; put(&nx.join("base"), &format!("{b}\n"), 0o644)?; if of(r) == Some(b) { put(&nx.join("same"), "", 0o644)?; } sync(); put(&nx.join("whole"), "", 0o644)?; sync(); Ok(()) }
/// What nobody needs any more, when there is time for it.
pub fn tidy(r: &Path) { gone(&r.join(".astra-gone")); }
/// The system that is switched off goes for good.
pub fn forget(r: &Path) { let g = r.join(".astra-gone"); let k = kept(r); if k.exists() { gone(&g); if fs::rename(&k, &g).is_ok() { sync(); gone(&g); } } }
/// Somebody has said that FreeTNU stays, and Debian is to go: its files, and the kernel of Linux. From then on the boot
/// loader starts FreeTNU, and after an update also the version before.
pub fn alone(r: &Path) -> Res<()> {
    if of(r) != Some(FREETNU) || !other::runs() { return Err("FreeTNU does not run here".into()); } forget(r); for n in names(&r.join("boot")) { if ["vmlinuz-", "initrd.img-", "config-", "System.map-"].iter().any(|k| n.starts_with(k)) { let _ = fs::remove_file(r.join("boot").join(n)); } } sync(); crate::boot::without_linux(r)
}
/// How often a new version has started without anybody getting to see the desktop.
const NEW: &str = "var/lib/astra/kernel/new";
/// Only FreeTNU is here, and its new version has come to nothing three times: the one before is to come back.
pub fn stuck(r: &Path) -> bool { if !only(r) || of(&r.join(".astra-old")) != Some(FREETNU) || next(r).is_some() { return false; } let n = text(r.join(NEW)).parse().unwrap_or(0) + 1; if n > 3 { let _ = fs::remove_file(r.join(NEW)); return true; } let _ = put(&r.join(NEW), &format!("{n}\n"), 0o644); sync(); false }
/// The desktop is there, so it stays.
pub fn stands(r: &Path) { let _ = fs::remove_file(r.join(NEW)); }
/// Is there only FreeTNU on this computer?
pub fn only(r: &Path) -> bool { of(r) == Some(FREETNU) && of(&kept(r)).is_none() && !names(&r.join("boot")).iter().any(|n| n.starts_with("vmlinuz-")) }
/// For Settings: lines of `key value`.
pub fn tell(r: &Path) -> String { format!("base {}\nother {}\nnext {}\nfull {}\nalone {}\n", of(r).unwrap_or("none"), of(&kept(r)).unwrap_or("none"), next(r).unwrap_or("none"), full(r).unwrap_or("no".into()), if only(r) { "yes" } else { "" }) }

#[cfg(test)]
mod tests {
    use super::*;
    fn sys(r: &Path, b: &str, who: &str) {
        for d in ["usr/bin", "usr/share/freetnu/profiles", "etc", "var/lib/astra", "var/lib/dpkg", "System/Core", "boot"] { fs::create_dir_all(r.join(d)).unwrap(); } fs::write(r.join(if b == DEBIAN { "usr/bin/dpkg" } else { "usr/share/freetnu/profiles/astra.profile" }), "packages=bash\n").unwrap();
        for (f, t) in [("etc/passwd", format!("root:x:0:0::/root:/bin/bash\n{who}")), ("etc/shadow", "root:!:1::::::\n".into()), ("etc/group", "root:x:0:\nwheel:x:10:\n".into()), ("etc/hostname", format!("{b}\n")), ("usr/is", b.into())] { fs::write(r.join(f), t).unwrap(); }
    }
    #[test] fn there_and_back() {
        let r = std::env::temp_dir().join(format!("astra-base-{}", std::process::id())); let _ = fs::remove_dir_all(&r); fs::create_dir_all(r.join("home/ada")).unwrap(); sys(&r, DEBIAN, "ada:x:1000:1000::/home/ada:/bin/bash\n"); fs::write(r.join("etc/hostname"), "desk\n").unwrap(); fs::write(r.join("var/lib/astra/mine"), "1").unwrap(); fs::create_dir_all(r.join("var/lib/astra/kernel")).unwrap(); fs::write(r.join("var/lib/astra/kernel/want"), "freetnu\n").unwrap();
        assert_eq!((of(&r), due(&r, DEBIAN), due(&r, FREETNU)), (Some(DEBIAN), false, false)); sys(&r.join(".astra-new"), FREETNU, ""); ready(&r).unwrap(); assert_eq!((next(&r), due(&r, DEBIAN), due(&r, FREETNU)), (Some(FREETNU), false, true));
        assert!(asks(&r)); turn(&r).unwrap(); assert!(!asks(&r)); assert_eq!((of(&r), of(&kept(&r)), next(&r)), (Some(FREETNU), Some(DEBIAN), None)); assert_eq!((text(r.join("usr/is")), text(r.join("etc/hostname")), text(r.join("var/lib/astra/mine"))), ("freetnu".into(), "desk".into(), "1".into())); assert!(text(r.join("etc/passwd")).contains("ada:") && r.join("home/ada").exists() && !due(&r, FREETNU) && due(&r, DEBIAN));
        // (somebody new comes while it is FreeTNU, and ada goes: so it is on Debian too, and then again on FreeTNU)
        fs::write(r.join("etc/passwd"), "root:x:0:0::/root:/bin/bash\nbob:x:1001:1001::/home/bob:/bin/bash\n").unwrap(); set_full(&r, Some("keep")).unwrap(); turn(&r).unwrap(); assert_eq!((of(&r), of(&kept(&r))), (Some(DEBIAN), Some(FREETNU))); let p = text(r.join("etc/passwd")); assert!(p.contains("bob:") && !p.contains("ada:"), "{p}"); assert!(r.join("var/lib/dpkg").exists() && text(r.join("usr/is")) == "debian" && r.join("var/lib/astra/mine").exists());
        // (it lay here and was good: nothing to ask, unless Debian is to go for good this time)
        assert!(!asks(&r)); set_full(&r, Some("remove")).unwrap(); assert!(asks(&r)); set_full(&r, Some("keep")).unwrap();
        assert!(due(&r, FREETNU) && !due(&r, DEBIAN)); fs::write(r.join("var/lib/astra/kernel/want"), "linux\n").unwrap(); assert!(!due(&r, FREETNU)); forget(&r); assert_eq!(of(&kept(&r)), None); let _ = fs::remove_dir_all(&r);
    }
    #[test] fn a_new_version_and_back() {
        let r = std::env::temp_dir().join(format!("astra-base-new-{}", std::process::id())); let _ = fs::remove_dir_all(&r); fs::create_dir_all(&r).unwrap(); sys(&r, FREETNU, "ada:x:1000:1000::/home/ada:/bin/bash\n"); fs::write(r.join("var/lib/astra/mine"), "1").unwrap(); let n = r.join(".astra-new"); sys(&n, FREETNU, ""); fs::write(n.join("usr/is"), "newer").unwrap(); fs::create_dir_all(n.join(other::HOME)).unwrap(); assert!(!due(&r, FREETNU)); ready(&r).unwrap();
        assert_eq!(home(&r), n.join(other::HOME)); assert!(due(&r, FREETNU)); turn(&r).unwrap(); assert_eq!((text(r.join("usr/is")), text(r.join(".astra-old/usr/is")), next(&r), of(&kept(&r)), due(&r, FREETNU)), ("newer".into(), "freetnu".into(), None, None, false)); assert!(text(r.join("etc/passwd")).contains("ada:") && r.join("var/lib/astra/mine").exists());
        assert!(only(&r)); assert_eq!([0; 4].map(|_| stuck(&r)), [false, false, false, true]); assert!(!stuck(&r)); stands(&r); assert!(!r.join(NEW).exists()); fs::write(r.join(".astra-old/back"), "").unwrap(); assert!(due(&r, FREETNU)); let _ = turn(&r); assert_eq!(text(r.join("usr/is")), "freetnu"); assert!(r.join("var/lib/astra/mine").exists() && !r.join(".astra-old").exists()); let _ = fs::remove_dir_all(&r);
    }
    /// The current goes after each of the steps: whoever starts next brings it to an end, and nothing is lost.
    #[test] fn a_power_cut() {
        let r = std::env::temp_dir().join(format!("astra-base-cut-{}", std::process::id())); for n in 0..6 { let _ = fs::remove_dir_all(&r); fs::create_dir_all(&r).unwrap(); sys(&r, DEBIAN, ""); fs::write(r.join("var/lib/astra/mine"), "1").unwrap(); sys(&r.join(".astra-new"), FREETNU, ""); ready(&r).unwrap();
            let a = aside(&r); fs::create_dir_all(&a).unwrap(); for d in names(&r.join(".astra-new")).into_iter().take(n) { crate::early::change(&r.join(".astra-new").join(&d), &r.join(&d), &a.join(&d)).unwrap(); } assert!(due(&r, DEBIAN) && due(&r, FREETNU)); turn(&r).unwrap(); assert_eq!((of(&r), of(&kept(&r)), text(r.join("usr/is")), text(kept(&r).join("usr/is"))), (Some(FREETNU), Some(DEBIAN), "freetnu".into(), "debian".into()), "{n}"); assert!(r.join("var/lib/astra/mine").exists()); }
        // (and a new version of the same base, cut off while /usr is nowhere)
        for n in 0..6 { let _ = fs::remove_dir_all(&r); fs::create_dir_all(&r).unwrap(); sys(&r, FREETNU, ""); fs::write(r.join("var/lib/astra/mine"), "1").unwrap(); sys(&r.join(".astra-new"), FREETNU, ""); fs::write(r.join(".astra-new/usr/is"), "newer").unwrap(); ready(&r).unwrap(); let old = r.join(".astra-old"); fs::create_dir_all(&old).unwrap(); fs::write(r.join(".astra-next/goes"), "").unwrap();
            for d in names(&r.join(".astra-new")).into_iter().take(n) { crate::early::change(&r.join(".astra-new").join(&d), &r.join(&d), &old.join(&d)).unwrap(); } if n == 5 { let _ = fs::rename(r.join("usr"), r.join(".astra-old/usr")); } assert!(due(&r, FREETNU), "{n}"); turn(&r).unwrap(); assert_eq!((text(r.join("usr/is")), text(old.join("usr/is")), next(&r)), ("newer".into(), "freetnu".into(), None), "{n}"); assert!(r.join("var/lib/astra/mine").exists()); }
        let _ = fs::remove_dir_all(&r);
    }
}
