//! What happens before the system is there, in the small one the boot loader has
//! brought into memory (image/debian/initramfs): the live system of the stick is
//! found and laid open, or an installed one becomes the next version.
use crate::{c, mount, mounts, say, splash, text, tree, umount};
use std::fs;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileExt, FileTypeExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

type Res<T> = Result<T, String>;
fn bad<T: std::fmt::Display>(what: &str) -> impl Fn(T) -> String + '_ { move |e| format!("{what}: {e}") }
const RO: libc::c_ulong = libc::MS_RDONLY as _;
/// The stick, and the system as it lies on it: nothing of what happened since the start is in there.
/// The stick from which astraOS is put on a disk does not give everything that is on it.
pub const UNREAD: &str = "The USB drive could not be read completely. Write the image to it again, or use another drive or USB port";
pub const STICK: &str = "/run/astra/medium"; pub const ROOT: &str = "/run/astra/root";
/// The system as one file, on the stick and in an update.
const FILE: &str = "astra/root.sqfs";

/// A file as a disk: its name, and what has to stay open until it is mounted.
fn round(file: &Path) -> Res<(String, fs::File)> {
    let f = fs::File::open(file).map_err(bad("the file"))?; let c = fs::File::options().read(true).write(true).open("/dev/loop-control").map_err(bad("loop-control"))?;
    for _ in 0..8 { let n = unsafe { libc::ioctl(c.as_raw_fd(), 0x4C82 as _) }; if n < 0 { break; } let p = format!("/dev/loop{n}"); let t = Instant::now(); while !Path::new(&p).exists() && t.elapsed().as_secs() < 3 { std::thread::sleep(Duration::from_millis(10)); }
        let l = fs::File::open(&p).map_err(bad("the loop"))?; if unsafe { libc::ioctl(l.as_raw_fd(), 0x4C00 as _, f.as_raw_fd()) } == 0 { let mut i = [0u8; 232]; i[52..56].copy_from_slice(&5u32.to_ne_bytes()); unsafe { libc::ioctl(l.as_raw_fd(), 0x4C04 as _, i.as_ptr()); } return Ok((p, l)); } } Err("no loop is free".into())
}
/// Mounts it: 4 = it goes away by itself once nobody has it mounted.
fn over(file: &Path, at: &str, kind: &str) -> Res<()> { let (d, _open) = round(file)?; mount(&d, at, kind, RO, "").map_err(bad(kind)) }

// ------------------------------------------------------------------ the stick

/// Everything that could be a disk or a part of one.
fn blocks() -> Vec<String> { let mut v: Vec<String> = fs::read_dir("/sys/class/block").into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !["loop", "ram", "zram", "fd", "nbd"].iter().any(|p| n.starts_with(p)) && fs::metadata(format!("/dev/{n}")).is_ok_and(|m| m.file_type().is_block_device())).collect(); v.sort(); v }
fn ours(dev: &str) -> bool { let mut b = [0u8; 2048]; fs::File::open(dev).and_then(|f| f.read_exact_at(&mut b, 32768)).is_ok() && &b[1..6] == b"CD001" && b[40..72].starts_with(b"ASTRAOS") }
fn kind(dev: &str) -> Option<&'static str> {
    let mut b = [0u8; 2048]; let f = fs::File::open(dev).ok()?; f.read_exact_at(&mut b, 0).ok()?; if &b[3..11] == b"EXFAT   " { return Some("exfat"); } if &b[3..11] == b"NTFS    " { return Some("ntfs3"); } if b[1024 + 0x38..1024 + 0x3a] == [0x53, 0xef] { return Some("ext4"); } if b[510..512] == [0x55, 0xaa] && (&b[82..87] == b"FAT32" || &b[54..57] == b"FAT") { return Some("vfat"); } None
}
/// The image as a file, as people who have several on one stick keep it (Ventoy).
fn image(at: &Path, deep: u32) -> Option<PathBuf> {
    let mut l: Vec<PathBuf> = fs::read_dir(at).ok()?.flatten().map(|f| f.path()).collect(); l.sort(); let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    if let Some(p) = l.iter().rev().find(|p| name(p).ends_with(".iso") && p.is_file() && ours(&p.to_string_lossy())) { return Some(p.clone()); } if deep == 0 { return None; } l.iter().filter(|p| p.is_dir() && !name(p).starts_with(['.', '$'])).find_map(|p| image(p, deep - 1))
}
fn stick() -> Option<String> {
    let t = Instant::now(); let mut tried: Vec<String> = vec![]; loop {
        let l = blocks(); for n in &l { let d = format!("/dev/{n}"); if ours(&d) && mount(&d, STICK, "iso9660", RO, "").is_ok() { if Path::new(STICK).join(FILE).exists() { return Some(d); } umount(STICK, true); } }
        // (what is written directly is there first; a stick with the image in it as a file, or with its files, is looked for a little later)
        if t.elapsed().as_secs() >= 3 { for n in l.iter().filter(|n| !tried.contains(n)).cloned().collect::<Vec<_>>() { let d = format!("/dev/{n}"); let Some(k) = kind(&d) else { continue }; let at = "/run/astra/outer"; if let Err(e) = mount(&d, at, k, RO, "") { say(&format!("{d}: {k}: {e}")); tried.push(n); continue; }
            if Path::new(at).join(FILE).exists() { let _ = fs::create_dir_all(STICK); if mount(at, STICK, "", libc::MS_BIND as _, "").is_ok() { return Some(d); } } if let Some(p) = image(Path::new(at), 3) { say(&format!("the image is {}", p.display())); match over(&p, STICK, "iso9660") { Ok(_) if Path::new(STICK).join(FILE).exists() => return Some(d), Ok(_) => { umount(STICK, true); } Err(e) => say(&e) } } umount(at, true); tried.push(n); } }
        if t.elapsed().as_secs() > 90 { return None; } if t.elapsed().as_secs() > 12 && tried.len() < 64 { splash::tell("text Looking for the USB drive…"); } std::thread::sleep(Duration::from_millis(250));
    }
}
pub fn live(root: &str) -> i32 {
    splash::tell("10"); let r = (|| -> Res<()> {
        let dev = stick().ok_or("the USB drive with astraOS is not found")?; splash::tell("text"); splash::tell("20"); let _ = fs::write("/run/astra-live", format!("{dev}\n")); over(&Path::new(STICK).join(FILE), ROOT, "squashfs")?;
        mount("tmpfs", "/run/astra/over", "tmpfs", 0, "size=75%,mode=0755").map_err(bad("memory"))?; for d in ["up", "work"] { fs::create_dir_all(format!("/run/astra/over/{d}")).map_err(bad("memory"))?; } mount("overlay", root, "overlay", 0, &format!("lowerdir={ROOT},upperdir=/run/astra/over/up,workdir=/run/astra/over/work")).map_err(bad("overlay"))?; Ok(())
    })(); match r { Ok(()) => { splash::tell("30"); 0 } Err(e) => { say(&e); splash::tell("text The USB drive with astraOS cannot be read. Create it again, or try another port."); 1 } }
}

// ------------------------------------------------------------------ the next version

/// What of the old system goes on in the new one. In /etc:
const STAYS: [&str; 22] = ["hostname", "hosts", "localtime", "timezone", "locale.conf", "vconsole.conf", "machine-id", "fstab", "adjtime", "astra", "ssh", "sudoers.d", "cups", "NetworkManager/system-connections", "subuid", "subgid", "wireguard", "openvpn", "samba", "crypttab", "udev/rules.d", "flatpak"];
/// and in /var:
const KEPT: [&str; 14] = ["lib/astra", "lib/flatpak", "lib/bluetooth", "lib/fprint", "lib/gfx", "lib/docker", "lib/libvirt", "lib/waydroid", "lib/samba", "log/astra", "spool/cron", "spool/cups", "www", "mail"];
/// At the top these belong to people, or are only places.
const NOT: [&str; 14] = ["home", "root", "srv", "opt", "mnt", "media", "tmp", "proc", "sys", "dev", "run", "lost+found", "boot", ".snapshots"];
/// What a person gets in the new system who had it, or its like, in the old one.
const GROUPS: [&str; 12] = ["audio", "video", "render", "users", "netdev", "bluetooth", "plugdev", "dialout", "cdrom", "scanner", "lpadmin", "kvm"];

fn lines(t: &str) -> Vec<Vec<String>> { t.lines().filter(|l| !l.starts_with('#')).map(|l| l.split(':').map(String::from).collect()).collect() }
fn join(v: &[Vec<String>]) -> String { v.iter().map(|f| f.join(":") + "\n").collect() }
/// The people of the old system among the servants of the new one: (passwd, shadow, group).
pub fn people(old: [&str; 3], new: [&str; 3], shell: &dyn Fn(&str) -> bool) -> [String; 3] {
    let (op, os, og) = (lines(old[0]), lines(old[1]), lines(old[2])); let (mut p, mut s, mut g) = (lines(new[0]), lines(new[1]), lines(new[2])); let id = |f: &[String]| f.get(2).and_then(|n| n.parse::<u32>().ok()).unwrap_or(0); let human = |n: u32| (1000..60000).contains(&n);
    // (who is not in the old one any more is not to come back with the new one)
    let was: Vec<String> = p.iter().filter(|f| human(id(f))).map(|f| f[0].clone()).collect(); p.retain(|f| !was.contains(&f[0])); s.retain(|f| !was.contains(&f[0]));
    let who: Vec<&Vec<String>> = op.iter().filter(|f| f.len() > 6 && human(id(f))).collect(); let is = |g: &str, u: &str| og.iter().any(|f| f.len() > 3 && f[0] == g && f[3].split(',').any(|x| x == u));
    for f in &who { p.retain(|x| x[0] != f[0]); let mut f = (*f).clone(); if !shell(&f[6]) { f[6] = "/bin/bash".into(); } let l = os.iter().find(|x| x[0] == f[0]).cloned().unwrap_or_else(|| vec![f[0].clone(), "!".into(), "20000".into(), "0".into(), "99999".into(), "7".into(), String::new(), String::new(), String::new()]); s.retain(|x| x[0] != f[0]); s.push(l); p.push(f); }
    // (groups people made for themselves keep their numbers: files bear them)
    for f in og.iter().filter(|f| f.len() > 3 && human(id(f))) { if !g.iter().any(|x| x[0] == f[0]) { g.push(f.clone()); } }
    let mut add = |n: &str, u: &str| { if let Some(x) = g.iter_mut().find(|x| x.len() > 3 && x[0] == n) { if !x[3].split(',').any(|y| y == u) { if !x[3].is_empty() { x[3].push(','); } x[3] += u; } } }; for (i, f) in who.iter().enumerate() { for n in GROUPS { add(n, &f[0]); } if i == 0 || is("wheel", &f[0]) { add("wheel", &f[0]); } }
    [join(&p), join(&s), join(&g)]
}
/// The networks FreeTNU knew, as NetworkManager keeps them: (name of the file, what is in it).
pub fn networks(wlan: &str, fixed: &str) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = vec![]; let auto = !wlan.lines().any(|l| l.trim() == "autoconnect off"); let clean = |s: &str| s.replace('\\', "\\\\").replace(['\n', '\r'], "");
    for l in wlan.lines() {
        let f: Vec<&str> = l.splitn(3, '\t').collect(); let (n, w) = if f[0] == "network" && f.len() > 1 { (f[1], f.get(2).copied().unwrap_or("")) } else if let Some(r) = l.strip_prefix("network ") { r.split_once(' ').unwrap_or((r, "")) } else { continue }; if n.is_empty() || v.iter().any(|x| x.1.contains(&format!("\nssid={}\n", bytes(n)))) { continue; }
        let mut t = format!("[connection]\nid={}\ntype=wifi\nautoconnect={auto}\nautoconnect-priority={}\n\n[wifi]\nmode=infrastructure\nssid={}\n", clean(n), 50usize.saturating_sub(v.len()), bytes(n));
        if let Some(e) = w.strip_prefix("eap:") { let q: Vec<(String, String)> = e.split('\t').filter_map(|x| x.split_once('=')).map(|(a, b)| (a.trim().to_string(), b.to_string())).collect(); let g = |k: &str| q.iter().find(|x| x.0 == k).map(|x| x.1.clone()).filter(|x| !x.is_empty()); let m = g("method").unwrap_or("peap".into()).to_lowercase();
            t += &format!("\n[wifi-security]\nkey-mgmt=wpa-eap\n\n[802-1x]\neap={m};\nidentity={}\n", clean(&g("identity").unwrap_or_default())); for (a, b) in [("password", "password"), ("anonymous", "anonymous-identity"), ("ca", "ca-cert"), ("domain", "domain-suffix-match"), ("cert", "client-cert"), ("key", "private-key"), ("key-password", "private-key-password")] { if let Some(x) = g(a) { t += &format!("{b}={}\n", clean(&x)); } } if m != "tls" { t += &format!("phase2-auth={}\n", g("phase2").unwrap_or("mschapv2".into()).to_lowercase()); } }
        else if !w.is_empty() { t += &format!("\n[wifi-security]\nkey-mgmt=wpa-psk\npsk={}\n", clean(w)); }
        t += "\n[ipv4]\nmethod=auto\n\n[ipv6]\nmethod=auto\n"; let file: String = n.chars().map(|c| if c.is_alphanumeric() || " -_.".contains(c) { c } else { '_' }).take(60).collect(); let file = format!("{}{}.nmconnection", file.trim_start_matches('.'), if v.iter().any(|x| x.0 == format!("{file}.nmconnection")) { format!("-{}", v.len()) } else { String::new() }); v.push((file, t));
    }
    // (a fixed address: the cards have other names now, so it is only taken over where there was just one)
    let s: Vec<Vec<&str>> = fixed.lines().filter_map(|l| l.strip_prefix("static ")).map(|l| l.split_whitespace().collect()).collect(); if let [f] = &s[..] { if f.len() > 1 { let a = if f[1].contains('/') { f[1].to_string() } else { format!("{}/24", f[1]) }; let dns: String = fixed.lines().filter_map(|l| l.strip_prefix("dns ")).map(|d| format!("{};", d.trim())).collect(); v.push(("Ethernet.nmconnection".into(), format!("[connection]\nid=Ethernet\ntype=ethernet\nautoconnect=true\n\n[ethernet]\n\n[ipv4]\nmethod=manual\naddress1={a}{}\n{}\n[ipv6]\nmethod=auto\n", f.get(2).map_or(String::new(), |g| format!(",{g}")), if dns.is_empty() { String::new() } else { format!("dns={dns}\n") }))); } } v
}
/// The name of a network may be of any bytes: with anything unusual in it, it is written in numbers.
fn bytes(n: &str) -> String { if n.chars().all(|c| c.is_ascii_alphanumeric() || " -_.".contains(c)) && !n.starts_with(' ') && !n.ends_with(' ') { n.into() } else { n.bytes().map(|b| format!("{b};")).collect() } }

pub fn gone(p: &Path) { if p.is_dir() && !p.is_symlink() { let _ = fs::remove_dir_all(p); } else { let _ = fs::remove_file(p); } }
pub fn put(p: &Path, t: &str, mode: u32) -> Res<()> { use std::os::unix::fs::{OpenOptionsExt, PermissionsExt}; if let Some(d) = p.parent() { let _ = fs::create_dir_all(d); } use std::io::Write; fs::File::options().write(true).create(true).truncate(true).mode(mode).open(p).and_then(|mut f| f.write_all(t.as_bytes())).map_err(bad("writing"))?; let _ = fs::set_permissions(p, fs::Permissions::from_mode(mode)); Ok(()) }
pub fn sync() { unsafe { libc::sync(); } }
pub fn names(p: &Path) -> Vec<String> { let mut v: Vec<String> = fs::read_dir(p).into_iter().flatten().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect(); v.sort(); v }
/// One thing instead of another; nothing is copied, and it can be done again after a power cut.
pub fn change(from: &Path, to: &Path, aside: &Path) -> Res<()> { if from.symlink_metadata().is_err() { return Ok(()); } if to.symlink_metadata().is_ok() && aside.symlink_metadata().is_err() { if let Some(d) = aside.parent() { let _ = fs::create_dir_all(d); } fs::rename(to, aside).map_err(bad("putting aside"))?; } if to.symlink_metadata().is_ok() { gone(to); } if let Some(d) = to.parent() { let _ = fs::create_dir_all(d); } fs::rename(from, to).map_err(bad("moving"))  }

/// What is said meanwhile, in the language of the computer.
fn word(r: &Path, n: usize) -> &'static str {
    const W: [(&str, [&str; 2]); 13] = [("pl", ["Instalowanie uaktualnienia. Potrwa to kilka minut.", "Przywracanie poprzedniej wersji…"]), ("tr", ["Güncelleme yükleniyor. Bu birkaç dakika sürer.", "Önceki sürüm geri yükleniyor…"]), ("ru", ["Установка обновления. Это займёт несколько минут.", "Восстановление предыдущей версии…"]), ("uk", ["Установлення оновлення. Це триватиме кілька хвилин.", "Відновлення попередньої версії…"]), ("ja", ["アップデートをインストールしています。数分かかります。", "以前のバージョンに戻しています…"]), ("ko", ["업데이트를 설치하는 중입니다. 몇 분이 걸립니다.", "이전 버전으로 되돌리는 중…"]), ("zh", ["正在安装更新。这需要几分钟。", "正在恢复上一个版本…"]), ("it", ["Installazione dell'aggiornamento. Ci vorrà qualche minuto.", "Ripristino della versione precedente…"]), ("es", ["Instalando la actualización. Tardará unos minutos.", "Restaurando la versión anterior…"]), ("fr", ["Installation de la mise à jour. Cela prendra quelques minutes.", "Restauration de la version précédente…"]), ("de", ["Das Update wird installiert. Das dauert einige Minuten.", "Die vorherige Version wird wiederhergestellt…"]), ("pt", ["Instalando a atualização. Isso levará alguns minutos.", "Restaurando a versão anterior…"]), ("en", ["Installing the update. This takes a few minutes.", "Restoring the previous version…"])];
    let l = text(r.join("etc/locale.conf")); let l = l.lines().find_map(|l| l.strip_prefix("LANG=")).unwrap_or("en").trim_matches('"').get(..2).unwrap_or("en").to_string(); W.iter().find(|w| w.0 == l).unwrap_or(&W[12]).1[n]
}
/// What an update has laid down in /.astra-next becomes the system; what was
/// there lies in /.astra-old, from where it can come back (the file "back" in it).
pub fn moves(root: &str) -> i32 {
    let r = Path::new(root);
    // (Linux starts: what is there has to be Debian. What waits for FreeTNU is not for us.)
    if crate::base::due(r, crate::base::DEBIAN) {
        splash::tell("calm"); if let Err(e) = mount("", root, "", libc::MS_REMOUNT as _, "") { say(&format!("the disk cannot be written: {e}")); return 1; } let r_ = (|| { if crate::base::next(r) == Some(crate::base::FREETNU) { crate::base::turn(r)?; } if crate::base::of(r) == Some(crate::base::DEBIAN) { Ok(()) } else { crate::base::turn(r) } })();
        return match r_ { Ok(()) => { say("the system is Debian again"); splash::tell("at 30"); 0 } Err(e) => { say(&format!("the base: {e}")); splash::tell("text astraOS on Debian is no longer on this computer. Restart and choose astraOS on FreeTNU."); 1 } };
    }
    if crate::base::next(r) == Some(crate::base::FREETNU) { return 0; }
    let (next, new, old) = (r.join(".astra-next"), r.join(".astra-new"), r.join(".astra-old")); let back = old.join("back").exists(); let iso = names(&next).into_iter().map(|n| next.join(n)).find(|p| p.extension().is_some_and(|e| e == "iso")); let file = iso.clone().unwrap_or(next.join("root.sqfs")); if !file.exists() && !next.join("whole").exists() && !back { return 0; }
    splash::tell("calm"); if let Err(e) = mount("", root, "", libc::MS_REMOUNT as _, "") { say(&format!("the disk cannot be written: {e}")); return 1; }
    if back { splash::tell(&format!("text {}", word(r, 1))); return match undo(r) { Ok(()) => { sync(); say("the previous version is back"); unsafe { libc::reboot(libc::RB_AUTOBOOT); } 0 } Err(e) => { say(&e); 1 } }; }
    splash::tell(&format!("text {}", word(r, 0)));
    let r_ = (|| -> Res<()> {
        if !next.join("whole").exists() {
            let at = "/run/astra/next"; let disc = "/run/astra/disc"; if iso.is_some() { over(&file, disc, "iso9660")?; over(&Path::new(disc).join(FILE), at, "squashfs")?; } else { over(&file, at, "squashfs")?; } gone(&old); lay(Path::new(at), r, &mut |k| splash::tell(&(5 + (k * 81.0) as u32).to_string()))?; umount(at, true); umount(disc, true); sync(); put(&next.join("whole"), "", 0o644)?; let _ = fs::remove_file(&file); sync();
        }
        splash::tell("92"); exchange(r)?;
        gone(&new); gone(&next); let _ = fs::write(r.join("var/lib/astra/moved"), text("/proc/uptime")); sync(); Ok(())
    })();
    match r_ { Ok(()) => { splash::tell("text"); splash::tell("at 30"); 0 }
        // (what is not whole yet is thrown away, and the computer starts what it had)
        Err(e) => { say(&format!("the update: {e}")); let _ = fs::write(r.join("var/log/astra-update-failed"), &e); if !next.join("whole").exists() { gone(&new); gone(&next); sync(); crate::boot::before(r); } unsafe { libc::sync(); libc::reboot(libc::RB_AUTOBOOT); } 1 } }
}
/// A tree of its own first: until it is whole nothing of the old system is touched.
/// `from` is the new system, `r` where the old one is; it comes to lie in /.astra-new.
pub fn lay(from: &Path, r: &Path, tell: &mut dyn FnMut(f64)) -> Res<()> {
    let new = r.join(".astra-new"); gone(&new); let all = tree::size(from).max(1); let mut last = 0; let mut step = |n: u64| { let p = (n * 200 / all).min(200); if p != last { last = p; tell(p as f64 / 200.0); } }; tree::Copy::new(&mut step, &|_: &Path| false).all(from, &new).map_err(|e| { let read = e.to_string().starts_with(&*from.to_string_lossy()); bad(if read { UNREAD } else { "The disk could not be written" })(e) })?; settle(r, &new)
}
/// The system of Debian out of the image of a disc, for a computer on which there is only FreeTNU. It comes to lie in /.astra-new.
pub fn disc(file: &Path, r: &Path, tell: &mut dyn FnMut(f64)) -> Res<()> {
    let (d, at) = ("/run/astra/disc", "/run/astra/next"); let r_ = over(file, d, "iso9660").and_then(|_| over(&Path::new(d).join(FILE), at, "squashfs")).and_then(|_| lay(Path::new(at), r, tell)); umount(at, true); umount(d, true); r_
}
/// The trees change places, by their names; nothing is copied, and after a power cut it goes on.
pub fn exchange(r: &Path) -> Res<()> { change_all(r, &r.join(".astra-old")) }
/// The same, and what was there comes to lie in `old`.
pub fn change_all(r: &Path, old: &Path) -> Res<()> {
    let new = r.join(".astra-new");
    for n in names(&new) { if NOT.contains(&n.as_str()) { if r.join(&n).symlink_metadata().is_err() { fs::rename(new.join(&n), r.join(&n)).map_err(bad("moving"))?; } continue; } change(&new.join(&n), &r.join(&n), &old.join(&n))?; }
    change(&new.join("boot"), &r.join("boot"), &old.join("boot"))?;
    for k in KEPT { let (a, b) = (old.join("var").join(k), r.join("var").join(k)); if a.symlink_metadata().is_ok() { gone(&b); if let Some(d) = b.parent() { let _ = fs::create_dir_all(d); } fs::rename(&a, &b).map_err(bad("keeping"))?; } } for n in names(&old) { if !NOT.contains(&n.as_str()) || r.join(&n).symlink_metadata().is_ok() { continue; } let _ = fs::rename(old.join(&n), r.join(&n)); }
    // what lay at the top of the old system and has no place in the new one
    for n in names(r) { if n == ".snapshots" { let _ = fs::rename(r.join(&n), old.join(&n)); continue; } if ["bin", "sbin", "lib", "lib64", "etc", "usr", "var", "System", "boot"].contains(&n.as_str()) || NOT.contains(&n.as_str()) || n.starts_with(".astra") || r.join(&n).is_symlink() { continue; } if ["apps", "libexec", "rescue"].contains(&n.as_str()) { let _ = fs::rename(r.join(&n), old.join(&n)); } } gone(&new);
    if !old.join("info").exists() { let v = text(old.join("etc/os-release")); let v = v.lines().find_map(|l| l.strip_prefix("VERSION_ID=")).unwrap_or("").trim_matches('"').to_string(); put(&old.join("info"), &format!("version={v}\n"), 0o644)?; } sync(); Ok(())
}
/// What it was, in case somebody wants it back: all of the system that an update
/// may change, in /.astra-old. The files of /usr are the same ones under a second
/// name (packages put new files in place of old ones, they do not write into them).
pub fn remember(r: &Path, version: &str) -> Res<()> {
    let old = r.join(".astra-old"); let half = r.join(".astra-half"); gone(&half); fs::create_dir_all(&half).map_err(bad("remembering"))?; for n in ["usr", "System"] { twin(&r.join(n), &half.join(n)).map_err(bad("remembering"))?; }
    let not = |p: &Path| { let p = p.to_string_lossy(); KEPT.iter().any(|k| p == *k) || ["cache", "tmp", "log", "lib/astra", "lib/systemd/coredump", "tpkg", "astra-update"].contains(&&*p) }; let no = |_: &Path| false; for (n, f) in [("etc", &no as &dyn Fn(&Path) -> bool), ("boot", &|p: &Path| p == Path::new("efi")), ("var", &not)] { tree::Copy::new(&mut |_| {}, f).all(&r.join(n), &half.join(n)).map_err(bad("remembering"))?; } for (n, m) in [("cache", 0o755), ("log", 0o755), ("tmp", 0o1777)] { use std::os::unix::fs::PermissionsExt; let d = half.join("var").join(n); fs::create_dir_all(&d).and_then(|_| fs::set_permissions(&d, fs::Permissions::from_mode(m))).map_err(bad("remembering"))?; }
    put(&half.join("info"), &format!("version={version}\n"), 0o644)?; sync(); gone(&old); fs::rename(&half, &old).map_err(bad("remembering"))
}
fn twin(a: &Path, b: &Path) -> std::io::Result<()> { use std::os::unix::fs::{MetadataExt, PermissionsExt}; let m = a.symlink_metadata()?; fs::create_dir(b)?; for f in fs::read_dir(a)?.flatten() { let t = f.file_type()?; if t.is_dir() { twin(&f.path(), &b.join(f.file_name()))?; } else { fs::hard_link(f.path(), b.join(f.file_name()))?; } } std::os::unix::fs::lchown(b, Some(m.uid()), Some(m.gid()))?; fs::set_permissions(b, fs::Permissions::from_mode(m.mode() & 0o7777)) }
/// The new tree gets what is the person's: accounts, networks, settings.
pub fn settle(r: &Path, new: &Path) -> Res<()> {
    let (a, b) = (r.join("etc"), new.join("etc")); let t = |d: &Path, n: &str| fs::read(d.join(n)).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let shell = |s: &str| new.join(s.trim_start_matches('/')).symlink_metadata().is_ok(); let [p, s, g] = people([&t(&a, "passwd"), &t(&a, "shadow"), &t(&a, "group")], [&t(&b, "passwd"), &t(&b, "shadow"), &t(&b, "group")], &shell); put(&b.join("passwd"), &p, 0o644)?; put(&b.join("group"), &g, 0o644)?; let own = b.join("shadow").metadata().map(|m| { use std::os::unix::fs::MetadataExt; m.gid() }).unwrap_or(42); put(&b.join("shadow"), &s, 0o640)?; let q = c(&b.join("shadow").to_string_lossy()); unsafe { libc::chown(q.as_ptr(), 0, own); } for f in ["gshadow", "passwd-", "shadow-", "group-"] { gone(&b.join(f)); }
    for n in STAYS { let (x, y) = (a.join(n), b.join(n)); let Ok(m) = x.symlink_metadata() else { continue }; if m.is_dir() { let no = |_: &Path| false; tree::Copy::new(&mut |_| {}, &no).all(&x, &y).map_err(bad("your settings"))?; } else { gone(&y); if let Some(d) = y.parent() { let _ = fs::create_dir_all(d); } if m.is_symlink() { let _ = std::os::unix::fs::symlink(fs::read_link(&x).map_err(bad(n))?, &y); } else { fs::copy(&x, &y).map_err(bad(n))?; } } }
    // (what was written for the other system, and would only disturb here)
    for n in ["sudoers.d/wheel", "sudoers.d/freetnu"] { gone(&b.join(n)); } for (n, t) in networks(&t(&a, "wlan.conf"), &t(&a, "network.conf")) { put(&b.join("NetworkManager/system-connections").join(n), &t, 0o600)?; }
    // programs of the system that somebody had added: their names, so that they are fetched for the new one
    let list = |t: &str| -> Vec<String> { t.lines().filter_map(|l| l.strip_prefix("packages=")).flat_map(str::split_whitespace).map(String::from).collect() }; let base = list(&text(r.join("usr/share/freetnu/profiles/astra.profile"))); let mut had = added(&r.join("var/tpkg/installed"), &base.iter().map(|s| s.as_str()).collect::<Vec<_>>());
    // (those of Debian are called otherwise with FreeTNU; what was still waiting to be fetched waits there too)
    let free = crate::base::of(new) == Some(crate::base::FREETNU); if crate::base::of(r) == Some(crate::base::DEBIAN) && free { had.extend(crate::twins::asked(&t(&r.join("var/lib/dpkg"), "status"), &t(&r.join("var/lib/apt"), "extended_states"))); }
    had.extend(text(r.join("var/lib/astra-had")).lines().map(String::from)); let there = list(&text(new.join("usr/share/freetnu/profiles/astra.profile"))); let there: Vec<&str> = there.iter().map(|s| s.as_str()).collect(); let had = if crate::base::of(r).is_some() && crate::base::of(new).is_some() { crate::twins::all(&had, free, &there) } else { had };
    if !had.is_empty() { put(&new.join("var/lib/astra-had"), &(had.join("\n") + "\n"), 0o644)?; } Ok(())
}
/// What is installed there and neither one of `base` nor needed by one of them or by another
/// program. What is only left over from an older version (a library, a driver) is nobody's wish.
pub fn added(at: &Path, base: &[&str]) -> Vec<String> {
    use std::collections::{HashMap, HashSet}; let all = names(at); let says = |n: &str, k: &str| -> Vec<String> { text(at.join(n).join("manifest")).lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").split([',', '|']).filter_map(|d| d.split_whitespace().next()).map(String::from).collect() };
    let mut who: HashMap<String, String> = HashMap::new(); for n in &all { for p in says(n, "Provides:") { who.entry(p).or_insert(n.clone()); } } for n in &all { who.insert(n.clone(), n.clone()); }
    let needs: HashMap<&String, Vec<&String>> = all.iter().map(|n| (n, says(n, "Depends:").iter().filter_map(|d| who.get(d)).filter(|d| *d != n).collect())).collect();
    let mut in_: HashSet<&String> = HashSet::new(); let mut l: Vec<&String> = base.iter().filter_map(|b| who.get(*b)).collect(); while let Some(n) = l.pop() { if in_.insert(n) { l.extend(&needs[n]); } } let used: HashSet<&String> = needs.values().flatten().copied().collect();
    all.iter().filter(|n| !in_.contains(n) && !used.contains(n) && !at.join(n).join("auto").exists() && !n.starts_with("lib") && !n.starts_with("mesa") && !n.starts_with("ffmpeg-") && !["-libs", "-firmware", "-common"].iter().any(|e| n.ends_with(e)) && *n != "protontnu").cloned().collect()
}
/// The way back: the old tree takes its places again.
pub fn undo(r: &Path) -> Res<()> {
    let old = r.join(".astra-old"); let _ = fs::remove_file(old.join("back")); for k in KEPT { let (a, b) = (r.join("var").join(k), old.join("var").join(k)); if a.symlink_metadata().is_ok() && old.join("var").is_dir() { gone(&b); if let Some(d) = b.parent() { let _ = fs::create_dir_all(d); } let _ = fs::rename(&a, &b); } }
    // (what an update of Linux to Linux has not remembered, because it changes nothing in it)
    if old.join("usr/bin/dpkg").exists() { for k in ["tpkg", "astra-update", "cache", "log"] { let (a, b) = (r.join("var").join(k), old.join("var").join(k)); if a.symlink_metadata().is_ok() { gone(&b); let _ = fs::rename(&a, &b); } } }
    for n in names(&old).iter().filter(|n| *n != "info") { change(&old.join(n), &r.join(n), &r.join(".astra-away").join(n))?; } gone(&old); gone(&r.join(".astra-away")); if r.join("sbin/bootd").exists() && crate::base::of(r) != Some(crate::base::FREETNU) { crate::boot::before(r); Ok(()) } else { crate::boot::lay(r) }
}
pub fn here() -> bool { mounts().iter().any(|m| m.1 == "/" && m.2 == "overlay") }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn people_come_along() {
        let old = ["root:x:0:0:root:/root:/bin/tsh\nmessagebus:x:81:81::/:/bin/false\nada:x:1000:1000:Ada Rossi:/home/ada:/bin/tsh\nbob:x:1001:1001::/home/bob:/bin/bash\n", "root:!:1:0:99999:7:::\nada:$6$aa$bb:20000:0:99999:7:::\nbob:$6$cc$dd:20000:0:99999:7:::\n", "root:x:0:\nwheel:x:10:bob\naudio:x:29:ada,bob\nada:x:1000:\nbob:x:1001:\nfriends:x:1005:ada\n"];
        let new = ["root:x:0:0:root:/root:/bin/bash\nmessagebus:x:990:990::/nonexistent:/usr/sbin/nologin\n", "root:!:1:0:99999:7:::\nmessagebus:!:1::::::\n", "root:x:0:\naudio:x:29:\nvideo:x:44:\nwheel:x:980:\nrender:x:991:\n"]; let [p, s, g] = people(old, new, &|s| s != "/bin/tsh");
        assert_eq!(p, "root:x:0:0:root:/root:/bin/bash\nmessagebus:x:990:990::/nonexistent:/usr/sbin/nologin\nada:x:1000:1000:Ada Rossi:/home/ada:/bin/bash\nbob:x:1001:1001::/home/bob:/bin/bash\n"); assert!(s.contains("ada:$6$aa$bb:") && s.contains("messagebus:!:")); assert!(g.contains("audio:x:29:ada,bob\n") && g.contains("render:x:991:ada,bob\n") && g.contains("wheel:x:980:ada,bob\n") && g.contains("friends:x:1005:ada\n") && g.contains("ada:x:1000:\n"));
    }
    #[test] fn only_what_somebody_wanted() {
        let d = std::env::temp_dir().join(format!("astra-added-{}", std::process::id())); let _ = fs::remove_dir_all(&d); for (n, t) in [("curl", "Package: curl\nDepends: musl, libcurl\n"), ("libcurl", "Depends: zlib >= 1.2\n"), ("musl", "Provides: libc.so\n"), ("zlib", "Depends: libc.so\n"), ("dash-binsh", "Depends: dash\nProvides: /bin/sh\n"), ("dash", ""), ("jq", "Depends: musl, oniguruma\n"), ("oniguruma", ""), ("libold", ""), ("htop", ""), ("protontnu", ""), ("helper", "")] { fs::create_dir_all(d.join(n)).unwrap(); fs::write(d.join(n).join("manifest"), t).unwrap(); } fs::write(d.join("helper/auto"), "").unwrap();
        assert_eq!(added(&d, &["curl", "/bin/sh"]), ["htop", "jq"]); let _ = fs::remove_dir_all(&d);
    }
    #[test] fn networks_come_along() {
        let v = networks("# saved\nnetwork\tCasa\tcorrect horse\nnetwork\tBar è\t\nnetwork\tCasa\tother\nnetwork\tUni\teap:\tidentity=ada@uni.it\tpassword=a&b\tmethod=PEAP\n", "static em0 192.0.2.10/24 192.0.2.1\ndns 192.0.2.53\n"); assert_eq!(v.len(), 4); assert!(v[0].1.contains("ssid=Casa\n") && v[0].1.contains("psk=correct horse\n")); assert!(v[1].1.contains("ssid=66;97;114;32;195;168;\n") && !v[1].1.contains("psk")); assert!(v[2].1.contains("identity=ada@uni.it\n") && v[2].1.contains("password=a&b\n") && v[2].1.contains("eap=peap;")); assert!(v[3].1.contains("address1=192.0.2.10/24,192.0.2.1\ndns=192.0.2.53;\n"));
        assert!(networks("autoconnect off\nnetwork a b\n", "")[0].1.contains("autoconnect=false"));
    }
    #[test] fn one_instead_of_the_other() { let d = std::env::temp_dir().join(format!("astra-change-{}", std::process::id())); let _ = fs::remove_dir_all(&d); fs::create_dir_all(d.join("new")).unwrap(); fs::create_dir_all(d.join("old")).unwrap(); fs::write(d.join("new/x"), "2").unwrap(); fs::write(d.join("x"), "1").unwrap(); for _ in 0..2 { change(&d.join("new/x"), &d.join("x"), &d.join("old/x")).unwrap(); assert_eq!((text(d.join("x")), text(d.join("old/x"))), ("2".into(), "1".into())); } let _ = fs::remove_dir_all(&d); }
}
