//! The first program. It must never end: whatever goes wrong in here is said in
//! the kernel's log and passed over.
use ground::unit::{self, Again, Kind, Unit};
use ground::{c, mount, mounted, mounts, say, splash, text, umount};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

const DOOR: &str = "/run/astra-init";
const PATH: &str = "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";
pub const PICTURE: &str = "/System/Library/Astra/boot";
static ENDS: AtomicBool = AtomicBool::new(false);
fn hold<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
fn sleep(ms: u64) { std::thread::sleep(Duration::from_millis(ms)); }

// ------------------------------------------------------------------ programs that run

/// Those somebody waits for, and how they ended.
#[derive(Default)] struct Kids { ours: HashSet<i32>, over: HashMap<i32, i32> }
fn kids() -> &'static (Mutex<Kids>, Condvar) { static K: OnceLock<(Mutex<Kids>, Condvar)> = OnceLock::new(); K.get_or_init(Default::default) }
fn spawn(mut c: Command) -> std::io::Result<i32> {
    unsafe { c.pre_exec(|| { let mut s: libc::sigset_t = std::mem::zeroed(); libc::sigemptyset(&mut s); libc::sigprocmask(libc::SIG_SETMASK, &s, std::ptr::null_mut()); for n in 1..32 { libc::signal(n, libc::SIG_DFL); } libc::setsid(); Ok(()) }); }
    let mut k = hold(&kids().0); let p = c.spawn()?.id() as i32; k.ours.insert(p); Ok(p)
}
/// How it ended (0: well); none when it takes longer.
fn wait(pid: i32, most: Option<Duration>) -> Option<i32> {
    let t = Instant::now(); let (m, cv) = kids(); let mut k = hold(m); loop { if let Some(s) = k.over.remove(&pid) { k.ours.remove(&pid); return Some(s); } let left = match most { Some(d) => match d.checked_sub(t.elapsed()) { Some(l) if !l.is_zero() => l, _ => return None }, None => Duration::from_secs(3600) }; k = cv.wait_timeout(k, left).unwrap_or_else(|e| e.into_inner()).0; }
}
fn reap() { loop { let mut s = 0; let mut k = hold(&kids().0); let p = unsafe { libc::waitpid(-1, &mut s, libc::WNOHANG) }; if p <= 0 { return; } if k.ours.contains(&p) { k.over.insert(p, if libc::WIFEXITED(s) { libc::WEXITSTATUS(s) } else { 128 + libc::WTERMSIG(s) }); } drop(k); kids().1.notify_all(); } }
/// One program after the other, while the ground is prepared.
fn run(l: &[&str], secs: u64) -> bool {
    let mut c = Command::new(l[0]); c.args(&l[1..]).env("PATH", PATH).env("LC_ALL", "C").stdin(Stdio::null()).stdout(Stdio::null()).stderr(log("start")); match spawn(c) { Ok(p) => match wait(p, Some(Duration::from_secs(secs))) { Some(0) => true, Some(n) => { say(&format!("{}: ended with {n}", l.join(" "))); false } None => { say(&format!("{}: still not done after {secs} s", l[0])); false } }, Err(e) => { say(&format!("{}: {e}", l[0])); false } }
}
fn log(name: &str) -> Stdio { let d = if Path::new("/var/log/astra").is_dir() { "/var/log/astra" } else { "/run" }; let p = format!("{d}/{}.log", name.replace('/', "-")); if std::fs::metadata(&p).is_ok_and(|m| m.len() > 1 << 20) { let _ = std::fs::rename(&p, format!("{p}.1")); } std::fs::File::options().create(true).append(true).open(p).map_or(Stdio::null(), Stdio::from) }

// ------------------------------------------------------------------ the ground

fn write(p: &str, s: &str) -> bool { std::fs::File::options().write(true).open(p).and_then(|mut f| f.write_all(s.as_bytes())).is_ok() }
fn places() {
    let l: [(&str, &str, &str, libc::c_ulong, &str); 11] = [("proc", "/proc", "proc", 14, ""), ("sysfs", "/sys", "sysfs", 14, ""), ("devtmpfs", "/dev", "devtmpfs", 2, "mode=0755"), ("devpts", "/dev/pts", "devpts", 10, "gid=5,mode=620,ptmxmode=666"), ("tmpfs", "/dev/shm", "tmpfs", 6, "mode=1777"), ("tmpfs", "/run", "tmpfs", 6, "mode=0755,size=25%"),
        ("cgroup2", "/sys/fs/cgroup", "cgroup2", 14, "nsdelegate,memory_recursiveprot"), ("efivarfs", "/sys/firmware/efi/efivars", "efivarfs", 14, ""), ("fusectl", "/sys/fs/fuse/connections", "fusectl", 14, ""), ("securityfs", "/sys/kernel/security", "securityfs", 14, ""), ("tmpfs", "/tmp", "tmpfs", 6, "mode=1777,size=50%")];
    for (w, at, k, f, o) in l { if mounted(at) || k == "efivarfs" && !Path::new("/sys/firmware/efi").exists() { continue; } if let Err(e) = mount(w, at, k, f, o) { if k != "fusectl" && k != "securityfs" { say(&format!("{at}: {e}")); } } }
    for (d, m) in [("/run/lock", 0o1777), ("/run/user", 0o755), ("/run/astra", 0o755), ("/run/dbus", 0o755)] { use std::os::unix::fs::PermissionsExt; let _ = std::fs::create_dir_all(d); let _ = std::fs::set_permissions(d, std::fs::Permissions::from_mode(m)); }
}
/// The number of this computer, once and for all.
fn number() { let t = text("/etc/machine-id"); if t.len() == 32 { return; } let mut b = [0u8; 16]; if std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).is_ok() { b[6] = b[6] & 15 | 64; b[8] = b[8] & 63 | 128; let _ = std::fs::write("/etc/machine-id", b.iter().map(|x| format!("{x:02x}")).collect::<String>() + "\n"); } }
/// Memory that is not needed at the moment is packed, instead of a slow disk.
fn swap() {
    if ground::other::runs() { return; } run(&["modprobe", "zram", "num_devices=1"], 10); let ram = text("/proc/meminfo").lines().find_map(|l| l.strip_prefix("MemTotal:")?.trim().split(' ').next()?.parse::<u64>().ok()).unwrap_or(0) * 1024; if ram == 0 || !Path::new("/sys/block/zram0").exists() { return; }
    write("/sys/block/zram0/comp_algorithm", "zstd"); if write("/sys/block/zram0/disksize", &(ram / if ram < 9 << 30 { 1 } else { 2 }).min(8 << 30).to_string()) && run(&["mkswap", "/dev/zram0"], 10) { run(&["swapon", "-p", "100", "/dev/zram0"], 10); }
}
/// Whether the drivers of the graphics card may be used: one after whose first
/// start nobody has done anything at the screen is left out the next time (astrad/src/card.rs).
fn graphics(d: &Path, k: &str) -> bool {
    let is = |f: &str| text(d.join(f)) == k; let put = |f: &str, t: &str| { let _ = std::fs::create_dir_all(d); let _ = std::fs::write(d.join(f), format!("{t}\n")); }; let no = |f: &str| { let _ = std::fs::remove_file(d.join(f)); }; if is("good") { return true; } if is("bad") { return false; }
    let n: u32 = text(d.join("tries")).strip_prefix(k).and_then(|t| t.trim().parse().ok()).unwrap_or(0); if is("again") { no("again"); } else if is("trying") { no("trying"); put(if n > 1 { "bad" } else { "again" }, k); return false; }
    put("trying", k); put("tries", &format!("{k} {}", n + 1)); true
}
const CARDS: &str = "i915 xe amdgpu radeon nouveau nvidia nvidia_drm nvidia_modeset";
fn preparing() {
    places(); splash::tell("32"); let h = text("/etc/hostname"); if !h.is_empty() { write("/proc/sys/kernel/hostname", &h); } let live = Path::new("/run/astra-live").exists();
    if !live { if let Some(o) = text("/etc/fstab").lines().map(|l| l.split_whitespace().map(String::from).collect::<Vec<_>>()).find(|f| f.len() > 3 && f[1] == "/") { run(&["mount", "-o", &format!("remount,rw,{}", o[3]), "/"], 30); } else { run(&["mount", "-o", "remount,rw", "/"], 30); } run(&["mount", "-a", "-t", "nosmbfs,nocifs,nonfs,nonfs4"], 60); }
    if !h.is_empty() && !live { let o = std::fs::read_to_string("/etc/hosts").unwrap_or_default(); if let Some(n) = hosts(&o, &h) { let _ = std::fs::write("/etc/hosts", n); } }
    let _ = std::fs::create_dir_all("/var/log/astra"); number(); if text("/etc/adjtime").lines().nth(2) == Some("LOCAL") { run(&["hwclock", "--systz"], 5); } if let Ok(b) = std::fs::read("/var/lib/astra/seed") { let _ = std::fs::write("/dev/urandom", b); } seed(); splash::tell("36");
    // the numbers of the log are the kernel's again: what is written there from here on is ours to read
    if !live && ground::told("astra.graphics").as_deref() != Some("basic") { let k = text("/proc/sys/kernel/osrelease"); if !graphics(Path::new("/var/lib/gfx"), &k) { say("graphics: nobody has seen a picture with the driver of the card; this start goes without it"); cards_off(); } } else if ground::told("astra.graphics").as_deref() == Some("basic") { cards_off(); }
    if !live { ground::other::begun(); ground::about::write(Path::new("/"), &ground::about::Base::now(Path::new("/"))); ground::nets::free(Path::new("/")); } if ground::other::runs() { its_drivers(); }
    nodes(&text(format!("/lib/modules/{}/modules.devname", text("/proc/sys/kernel/osrelease").trim())), Path::new("/dev"));
    // (FreeTNU makes the files in /dev itself, with their rights)
    if Path::new("/usr/lib/systemd/systemd-udevd").exists() { let _ = std::fs::create_dir_all("/run/udev"); run(&["/usr/lib/systemd/systemd-udevd", "--daemon"], 20); run(&["udevadm", "trigger", "--type=subsystems", "--action=add"], 20); run(&["udevadm", "trigger", "--type=devices", "--action=add"], 20); } else { ground::links::make(); } splash::tell("42");
    for d in ["/usr/lib/modules-load.d", "/etc/modules-load.d"] { for f in std::fs::read_dir(d).into_iter().flatten().flatten() { modules(&text(f.path())); } } modules(&text("/etc/modules")); calls();
    std::thread::spawn(|| { run(&["sysctl", "--system", "-q"], 20); swap(); }); up("lo"); run(&["systemd-tmpfiles", "--create", "--remove", "--boot", "--exclude-prefix=/dev"], 40); splash::tell("48");
}
/// This computer knows its own name; what else is written there stays.
fn hosts(t: &str, name: &str) -> Option<String> {
    let of = |l: &str| l.split('#').next().unwrap_or("").split_whitespace().map(String::from).collect::<Vec<_>>(); if t.lines().any(|l| of(l).iter().skip(1).any(|n| n == name)) { return None; }
    let mut o: Vec<String> = t.lines().filter(|l| of(l).first().is_none_or(|a| a != "127.0.1.1")).map(|l| if of(l) == ["127.0.0.1", "localhost", "freetnu"] { "127.0.0.1\tlocalhost".into() } else { l.to_string() }).collect(); let at = o.iter().position(|l| of(l).first().is_some_and(|a| a == "127.0.0.1")).map_or(0, |i| i + 1); o.insert(at, format!("127.0.1.1\t{name}")); Some(o.join("\n") + "\n")
}
#[cfg(test)] #[test] fn the_own_name() {
    assert_eq!(hosts("127.0.0.1\tlocalhost freetnu\n::1\tlocalhost\n", "ada-astra").unwrap(), "127.0.0.1\tlocalhost\n127.0.1.1\tada-astra\n::1\tlocalhost\n");
    assert_eq!(hosts("# mine\n127.0.0.1 localhost\n127.0.1.1 astra\n192.168.1.4 nas\n", "desk").unwrap(), "# mine\n127.0.0.1 localhost\n127.0.1.1\tdesk\n192.168.1.4 nas\n"); assert_eq!(hosts("127.0.1.1 desk\n", "desk"), None);
}
/// With FreeTNU the drivers of batteries, lids, graphics and wireless cards are told to begin: each time with a mark
/// on the disk before, so that one that stops the computer does so once. (rootfs/etc/bootd/scripts of FreeTNU.)
fn its_drivers() {
    let k = text("/proc/sys/kernel/osrelease"); let d = Path::new("/var/lib/astra/kernel"); let _ = std::fs::create_dir_all(d); let basic = Path::new("/run/astra-graphics-basic").exists();
    // (it starts the drivers of AMD's cards only where that is written; who has got as far as this wants it)
    let choice = Path::new("/etc/gfx.conf"); if !choice.exists() { let _ = std::fs::write(choice, "# which graphics drivers FreeTNU's kernel starts besides those it is sure of (made by astraOS)\namdgpu=on\nradeon=on\n"); }
    for (n, to, what) in [("acpi", "/sys/firmware/acpi/aml", "1\n"), ("graphics", "/proc/sys/kernel/kmod_load", "@gfx\n"), ("wireless", "/proc/sys/kernel/kmod_load", "@wlan\n")] {
        if n == "graphics" && basic || !Path::new(to).exists() { continue; } let m = d.join(format!("starts-{n}")); if text(&m) == k { say(&format!("{n}: the start before this one stopped here; the driver stays off")); if n == "graphics" { let _ = std::fs::write("/run/astra-graphics-basic", ""); } continue; }
        if std::fs::write(&m, format!("{k}\n")).is_err() { continue; } unsafe { libc::sync(); } write(to, what); let _ = std::fs::remove_file(&m); unsafe { libc::sync(); }
    }
}
fn cards_off() { let _ = std::fs::create_dir_all("/run/modprobe.d"); let _ = std::fs::write("/run/modprobe.d/astra-graphics.conf", CARDS.split(' ').map(|m| format!("blacklist {m}\ninstall {m} /bin/false\n")).collect::<String>()); let _ = std::fs::write("/run/astra-graphics-basic", ""); }
/// Files in /dev for drivers that are not loaded yet: who opens one gets its driver from the kernel. Bluetooth mice
/// come through uhid, controllers through uinput, a VPN through net/tun. (udev gives them their rights as it starts.)
fn nodes(t: &str, dev: &Path) { for (at, c, major, minor) in devnames(t) { let p = dev.join(at); if p.exists() { continue; } if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); } let Ok(n) = std::ffi::CString::new(p.as_os_str().as_encoded_bytes()) else { continue }; unsafe { libc::mknod(n.as_ptr(), if c { libc::S_IFCHR } else { libc::S_IFBLK } | 0o600, libc::makedev(major as _, minor as _)); } } }
fn devnames(t: &str) -> Vec<(String, bool, u32, u32)> { t.lines().filter(|l| !l.starts_with('#')).filter_map(|l| { let mut w = l.split_whitespace(); let (_, at, n) = (w.next()?, w.next()?, w.next()?); if at.starts_with('/') || at.split('/').any(|x| x == "..") { return None; } let c = match n.as_bytes()[0] { b'c' => true, b'b' => false, _ => return None }; let (a, b) = n[1..].split_once(':')?; Some((at.into(), c, a.parse().ok()?, b.parse().ok()?)) }).collect() }
/// Services that the bus starts when somebody asks for them, but that leave the starting to systemd (Exec=/bin/false):
/// the same in a folder that the bus reads first, with the program that the service names. What we start ourselves, as
/// that for Bluetooth, is left as it is.
const CALLS: &str = "/usr/share/dbus-1/system-services"; const CALLS_OURS: &str = "/usr/local/share/dbus-1/system-services"; const MADE: &str = "# made by astra-init at every start\n";
fn calls() {
    let own = Path::new(CALLS_OURS); for f in std::fs::read_dir(own).into_iter().flatten().flatten() { if text(f.path()).starts_with(MADE.trim_end()) { let _ = std::fs::remove_file(f.path()); } }
    let runs: Vec<String> = unit::all().iter().flat_map(|u| u.run.iter().filter_map(|r| r.split_whitespace().next()).map(String::from).collect::<Vec<_>>()).collect();
    for f in std::fs::read_dir(CALLS).into_iter().flatten().flatten() { let to = own.join(f.file_name()); if to.exists() { continue; } let Some((t, u)) = call(&text(f.path()), &|n| unit::find(n)) else { continue }; if u.run[0].split_whitespace().next().is_some_and(|p| runs.iter().any(|r| r == p)) { continue; } for (at, d) in &u.makes { let _ = std::fs::create_dir_all(format!("{at}/{d}")); } let _ = std::fs::create_dir_all(own); let _ = std::fs::write(to, t); }
}
fn call(t: &str, find: &dyn Fn(&str) -> Option<unit::Unit>) -> Option<(String, unit::Unit)> {
    let of = |k: &str| t.lines().find_map(|l| l.trim().strip_prefix(k)?.trim_start().strip_prefix('=')).map(|v| v.trim().to_string()); if !["/bin/false", "/usr/bin/false"].contains(&of("Exec")?.as_str()) { return None; }
    let u = find(of("SystemdService")?.trim_end_matches(".service"))?; if u.ours || u.masked || u.run.len() != 1 { return None; } let run = u.run[0].trim_start_matches(['-', '@', ':', '+', '!']); if !run.starts_with('/') || run.contains(['$', '%']) { return None; }
    let who = if u.user.is_empty() { "root" } else { &u.user }; Some((format!("{MADE}[D-BUS Service]\nName={}\nExec={run}\nUser={who}\n", of("Name")?), u))
}
#[cfg(test)] #[test] fn what_systemd_would_start() {
    let bus = "#  a licence\n[D-BUS Service]\nName=net.hadess.PowerProfiles\nExec=/bin/false\nUser=root\nSystemdService=power-profiles-daemon.service\n"; let unit = |n: &str| (n == "power-profiles-daemon").then(|| unit::Unit::read(n, "[Service]\nType=dbus\nExecStart=/usr/libexec/power-profiles-daemon\nStateDirectory=power-profiles-daemon\n"));
    let (t, u) = call(bus, &unit).unwrap(); assert_eq!(t, format!("{MADE}[D-BUS Service]\nName=net.hadess.PowerProfiles\nExec=/usr/libexec/power-profiles-daemon\nUser=root\n")); assert_eq!(u.makes, [("/var/lib", "power-profiles-daemon".to_string())]);
    assert!(call(&bus.replace("/bin/false", "/usr/libexec/upowerd"), &unit).is_none()); assert!(call(&bus.replace("power-profiles-daemon.service", "gone.service"), &unit).is_none()); assert!(call(bus, &|n| unit(n).map(|u| unit::Unit { ours: true, ..u })).is_none());
}
#[cfg(test)] #[test] fn names_in_dev() { assert_eq!(devnames("# Device nodes\nuhid uhid c10:239\ntun net/tun c10:200\nloop loop0 b7:0\nbad ../x c1:1\nhalf\n"), [("uhid".to_string(), true, 10, 239), ("net/tun".into(), true, 10, 200), ("loop0".into(), false, 7, 0)]); }
fn modules(t: &str) { if ground::other::runs() { return; } for l in t.lines().map(|l| l.trim()).filter(|l| !l.is_empty() && !l.starts_with(['#', ';'])) { let mut a = vec!["modprobe", "-b"]; a.extend(l.split_whitespace()); run(&a, 20); } }
fn seed() { let mut b = [0u8; 512]; if std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).is_ok() { let _ = std::fs::create_dir_all("/var/lib/astra"); let _ = std::fs::write("/var/lib/astra/seed", b); use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions("/var/lib/astra/seed", std::fs::Permissions::from_mode(0o600)); } }
fn up(n: &str) { unsafe { let s = libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0); if s < 0 { return; } let mut r = [0u8; 40]; r[..n.len()].copy_from_slice(n.as_bytes()); r[16..18].copy_from_slice(&((libc::IFF_UP | libc::IFF_RUNNING) as i16).to_ne_bytes()); libc::ioctl(s, 0x8914 as _, r.as_ptr()); libc::close(s); } }
/// What programs tell the system log.
fn listen() {
    let _ = std::fs::remove_file("/dev/log"); let Ok(d) = std::os::unix::net::UnixDatagram::bind("/dev/log") else { return }; use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions("/dev/log", std::fs::Permissions::from_mode(0o666)); let mut b = [0u8; 8192]; let p = "/var/log/messages"; let mut f = None; let mut n = 0u64;
    while let Ok(k) = d.recv(&mut b) { let t = String::from_utf8_lossy(&b[..k]); let t = t.trim_end_matches(['\n', '\0']); let t = t.strip_prefix('<').and_then(|r| r.split_once('>')).map_or(t, |x| x.1); if f.is_none() || n > 2 << 20 { if n > 2 << 20 { let _ = std::fs::rename(p, format!("{p}.1")); } f = { use std::os::unix::fs::OpenOptionsExt; std::fs::File::options().create(true).append(true).mode(0o640).open(p).ok() }; n = f.as_ref().and_then(|f| f.metadata().ok()).map_or(0, |m| m.len()); } if let Some(f) = &mut f { let l = format!("{t}\n"); n += l.len() as u64; let _ = f.write_all(l.as_bytes()); } }
}

// ------------------------------------------------------------------ services

#[derive(Clone, Copy, Debug, PartialEq)] enum Is { Waits, Runs, Done, Failed, Off }
#[derive(Clone, Debug)] struct State { is: Is, pid: i32, wanted: bool, turn: u32, what: String, ours: bool, since: Instant }
fn all() -> &'static (Mutex<BTreeMap<String, State>>, Condvar) { static A: OnceLock<(Mutex<BTreeMap<String, State>>, Condvar)> = OnceLock::new(); A.get_or_init(Default::default) }
fn set(n: &str, f: impl FnOnce(&mut State)) { let mut a = hold(&all().0); if let Some(s) = a.get_mut(n) { f(s); s.since = Instant::now(); } drop(a); all().1.notify_all(); }
fn state(n: &str) -> Option<State> { hold(&all().0).get(n).cloned() }
fn person(n: &str) -> Option<(u32, u32, String)> { text("/etc/passwd").lines().find_map(|l| { let f: Vec<&str> = l.split(':').collect(); (f.len() > 6 && f[0] == n).then(|| Some((f[2].parse().ok()?, f[3].parse().ok()?, f[5].to_string())))? }) }
fn group(n: &str) -> Option<u32> { text("/etc/group").lines().find_map(|l| { let f: Vec<&str> = l.split(':').collect(); (f.len() > 2 && f[0] == n).then(|| f[2].parse().ok())? }) }
fn groups(n: &str, own: u32) -> Vec<u32> { let mut v = vec![own]; v.extend(text("/etc/group").lines().filter_map(|l| { let f: Vec<&str> = l.split(':').collect(); (f.len() > 3 && f[3].split(',').any(|u| u == n)).then(|| f[2].parse::<u32>().ok())? })); v.dedup(); v }
fn own(p: &str, uid: u32, gid: u32) { let p = c(p); unsafe { libc::chown(p.as_ptr(), uid, gid); } }
/// A line of a unit as a program to start; and whether it may fail.
fn command(u: &Unit, l: &str) -> Option<(Command, bool)> {
    let may = l.chars().take_while(|c| "-@+!:|".contains(*c)).any(|c| c == '-'); let l = l.trim_start_matches(['-', '@', '+', '!', ':', '|']); let mut env: Vec<(String, String)> = vec![("PATH".into(), PATH.into()), ("LANG".into(), "C.UTF-8".into())];
    for f in &u.env_files { let t = text(f.trim_start_matches('-')); env.extend(t.lines().filter(|l| !l.trim_start().starts_with('#')).filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim().trim_start_matches("export ").to_string(), v.trim().trim_matches(['"', '\'']).to_string()))); } env.extend(u.env.iter().cloned());
    let who = if u.user.is_empty() || u.user == "root" { None } else { Some(person(&u.user).or_else(|| { say(&format!("{}: there is no user {}", u.name, u.user)); None })?) }; if let Some(w) = &who { env.push(("HOME".into(), w.2.clone())); env.push(("USER".into(), u.user.clone())); } for (at, n) in &u.makes { if *at == "/run" { env.push(("RUNTIME_DIRECTORY".into(), format!("{at}/{n}"))); } if *at == "/var/lib" { env.push(("STATE_DIRECTORY".into(), format!("{at}/{n}"))); } }
    let w = unit::words_of(u, l, &env); let mut k = Command::new(w.first()?); k.args(&w[1..]).env_clear().envs(env).stdin(Stdio::null()).stdout(log(&u.name)).stderr(log(&u.name)).current_dir(if Path::new(&u.dir).is_dir() && !u.dir.is_empty() { u.dir.as_str() } else { "/" });
    let (gid, gs) = match &who { Some(w) => { let g = group(&u.group).unwrap_or(w.1); (g, groups(&u.user, g)) } None => (group(&u.group).unwrap_or(0), vec![]) }; let uid = who.map_or(0, |w| w.0); let um = u.umask.unwrap_or(0o022); let alone = u.alone; unsafe { k.pre_exec(move || { libc::umask(um as _); if alone && libc::unshare(libc::CLONE_NEWNS) == 0 { let n = std::ptr::null(); libc::mount(c"none".as_ptr(), c"/".as_ptr(), n, libc::MS_REC | libc::MS_SLAVE, n.cast()); libc::mount(c"sysfs".as_ptr(), c"/sys".as_ptr(), c"sysfs".as_ptr(), libc::MS_RDONLY | libc::MS_NOSUID | libc::MS_NODEV | libc::MS_NOEXEC, n.cast()); } if uid != 0 || gid != 0 { if libc::setgroups(gs.len() as _, gs.as_ptr()) != 0 || libc::setgid(gid) != 0 || libc::setuid(uid) != 0 { return Err(std::io::Error::last_os_error()); } } Ok(()) }); } Some((k, may))
}
fn each(u: &Unit, l: &[String], secs: u64) -> bool { l.iter().all(|l| { let Some((k, may)) = command(u, l) else { return false }; match spawn(k) { Ok(p) => { let r = wait(p, Some(Duration::from_secs(secs))); if r.is_none() { unsafe { libc::kill(-p, libc::SIGKILL); } } r == Some(0) || may } Err(e) => { say(&format!("{}: {l}: {e}", u.name)); may } } }) }
/// Looks after one service, until somebody stops it.
fn keep(u: Unit, turn: u32, first: bool) {
    let n = u.name.as_str(); let t = Instant::now(); let mine = || state(n).is_some_and(|s| s.turn == turn && s.wanted) && !ENDS.load(SeqCst);
    if first { let (m, cv) = all(); let mut a = hold(m); while t.elapsed().as_secs() < 25 && u.after.iter().any(|x| x != n && a.get(x).is_some_and(|s| s.is == Is::Waits && s.wanted)) { a = cv.wait_timeout(a, Duration::from_millis(500)).unwrap_or_else(|e| e.into_inner()).0; } drop(a); if u.late > 0 { let t = Instant::now(); while t.elapsed().as_secs() < 90 && !Path::new("/run/astra-desktop").exists() { sleep(300); } sleep(u.late * 1000); } }
    if !mine() { return; } if !u.there() { return set(n, |s| s.is = Is::Off); }
    for (at, d) in &u.makes { let p = format!("{at}/{d}"); let _ = std::fs::create_dir_all(&p); if let Some(w) = person(&u.user) { own(&p, w.0, group(&u.group).unwrap_or(w.1)); } }
    let mut falls: Vec<Instant> = vec![]; loop {
        if !each(&u, &u.before, 90) { say(&format!("{n}: what comes before it failed")); return set(n, |s| s.is = Is::Failed); }
        if u.kind == Kind::Once { let ok = each(&u, &u.run, 180); each(&u, &u.after_run, 60); return set(n, |s| s.is = if ok { Is::Done } else { Is::Failed }); }
        let Some((k, _)) = u.run.first().and_then(|l| command(&u, l)) else { return set(n, |s| s.is = Is::Failed) }; let pid = match spawn(k) { Ok(p) => p, Err(e) => { say(&format!("{n}: {e}")); return set(n, |s| s.is = Is::Failed); } }; set(n, |s| s.pid = pid);
        let mut code = None; if u.kind == Kind::Forks { code = wait(pid, Some(Duration::from_secs(90))); if code == Some(0) { let p = text(&u.pid).parse().unwrap_or(0); each(&u, &u.after_run, 60); set(n, |s| { s.pid = p; s.is = Is::Runs; }); while mine() && p > 0 && unsafe { libc::kill(p, 0) } == 0 { sleep(1000); } if p == 0 { return; } } }
        else { let t = Instant::now(); while !u.ready.is_empty() && !Path::new(&u.ready).exists() && t.elapsed().as_secs() < 12 { if let Some(s) = wait(pid, Some(Duration::from_millis(15))) { code = Some(s); break; } } if code.is_none() { each(&u, &u.after_run, 60); set(n, |s| s.is = Is::Runs); code = wait(pid, None); } }
        if !mine() { return; } let ok = code == Some(0); say(&format!("{n} ended ({})", code.unwrap_or(-1))); if u.again == Again::Never || u.again == Again::Fail && ok { return set(n, |s| { s.is = if ok { Is::Done } else { Is::Failed }; s.pid = 0; }); }
        let now = Instant::now(); falls.retain(|f| now.duration_since(*f).as_secs() < 60); falls.push(now); sleep(match falls.len() { 1 => 200, 2..=5 => 1000, _ => 15_000 }); if !mine() { return; }
    }
}
fn start(u: Unit, first: bool) { static N: AtomicU32 = AtomicU32::new(1); let t = N.fetch_add(1, SeqCst); hold(&all().0).insert(u.name.clone(), State { is: Is::Waits, pid: 0, wanted: true, turn: t, what: u.what.clone(), ours: u.ours, since: Instant::now() }); let n = u.name.clone(); if std::thread::Builder::new().stack_size(256 << 10).spawn(move || keep(u, t, first)).is_err() { set(&n, |s| s.is = Is::Failed); } }
/// Ends it; true when it is gone.
fn stop(n: &str) -> bool {
    let Some(s) = state(n) else { return true }; set(n, |s| s.wanted = false); let u = unit::find(n); if let Some(u) = &u { if !u.end.is_empty() && s.is != Is::Off && s.is != Is::Waits { each(u, &u.end, 8); } }
    let p = if s.pid > 0 { s.pid } else { 0 }; if p > 0 { let there = || unsafe { libc::kill(p, 0) } == 0; unsafe { libc::kill(p, libc::SIGTERM); libc::kill(p, libc::SIGCONT); } let t = Instant::now(); while there() && t.elapsed().as_secs() < 8 { sleep(20); } unsafe { libc::kill(-p, libc::SIGKILL); if there() { libc::kill(p, libc::SIGKILL); } } } set(n, |s| { s.is = Is::Off; s.pid = 0; }); true
}
fn services() {
    let l: Vec<Unit> = unit::all().into_iter().filter(|u| !u.masked).collect(); { let mut a = hold(&all().0); for u in &l { a.insert(u.name.clone(), State { is: Is::Waits, pid: 0, wanted: true, turn: 0, what: u.what.clone(), ours: u.ours, since: Instant::now() }); } }
    let near: Vec<String> = l.iter().filter(|u| u.late == 0).map(|u| u.name.clone()).collect(); for u in l { start(u, true); }
    let t = Instant::now(); while t.elapsed().as_secs() < 60 { let done = { let a = hold(&all().0); near.iter().filter(|n| a.get(*n).is_none_or(|s| s.is != Is::Waits)).count() }; splash::tell(&(50 + 44 * done / near.len().max(1)).to_string()); if done == near.len() { break; } sleep(60); }
}
/// Packages came or went: what they switched on is started, what is gone ends, and
/// what runs from a file that is no longer there starts anew (never one of ours).
fn changed() {
    let l = unit::all(); let have: Vec<(String, State)> = hold(&all().0).iter().map(|(k, v)| (k.clone(), v.clone())).collect(); for (n, s) in &have { if s.ours { continue; } if !l.iter().any(|u| u.name == *n) { stop(n); hold(&all().0).remove(n); } else if s.pid > 0 && std::fs::read_link(format!("/proc/{}/exe", s.pid)).is_ok_and(|p| p.to_string_lossy().ends_with(" (deleted)")) { stop(n); if let Some(u) = l.iter().find(|u| u.name == *n) { start(u.clone(), false); } } }
    for mut u in l { if u.masked { continue; } if match have.iter().find(|h| h.0 == u.name) { None => true, Some((_, s)) => s.ours && s.is == Is::Off && s.wanted && u.there() } { u.late = 0; start(u, false); } }
}

// ------------------------------------------------------------------ the end

#[derive(Clone, Copy, PartialEq, Debug)] enum End { Off, Again, Halt }
fn end(how: End) {
    if ENDS.swap(true, SeqCst) { return; } say(&format!("the system ends ({how:?})")); let _ = std::fs::write("/run/astra-ends", ""); let l: Vec<String> = hold(&all().0).iter().filter(|(_, s)| !matches!(s.is, Is::Off | Is::Failed)).map(|(n, _)| n.clone()).collect();
    // those with a way of their own to end are asked first; the desktop ends with all others
    let t: Vec<_> = l.into_iter().filter(|n| n != "dbus" && unit::find(n).is_some_and(|u| !u.end.is_empty() || !u.ours)).map(|n| std::thread::spawn(move || stop(&n))).collect(); let b = Instant::now(); while t.iter().any(|t| !t.is_finished()) && b.elapsed().as_secs() < 10 { sleep(20); }
    let others = || std::fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|e| e.file_name().to_str()?.parse::<i32>().ok()).filter(|p| *p > 1 && std::fs::read(format!("/proc/{p}/cmdline")).is_ok_and(|b| !b.is_empty())).count(); unsafe { libc::kill(-1, libc::SIGTERM); libc::kill(-1, libc::SIGCONT); } let b = Instant::now(); while others() > 0 && b.elapsed().as_millis() < 5000 { sleep(25); }
    last_picture(PICTURE); unsafe { libc::kill(-1, libc::SIGKILL); } let b = Instant::now(); while others() > 0 && b.elapsed().as_millis() < 1500 { sleep(20); }
    if !Path::new("/run/astra-live").exists() { seed(); ground::other::ended(); } run(&["hwclock", "--systohc"], 4); unsafe { libc::sync(); } for l in text("/proc/swaps").lines().skip(1) { if let Some(d) = l.split_whitespace().next() { let d = c(d); unsafe { libc::swapoff(d.as_ptr()); } } }
    for lazy in [false, true] { for m in mounts().iter().rev() { if ["/", "/proc", "/sys", "/dev", "/run"].contains(&m.1.as_str()) || ["/proc/", "/sys/", "/dev/"].iter().any(|p| m.1.starts_with(p)) { continue; } umount(&m.1, lazy); } } for _ in 0..20 { if mount("", "/", "", libc::MS_REMOUNT | libc::MS_RDONLY, "").is_ok() { break; } sleep(50); } unsafe { libc::sync(); }
    unsafe { libc::reboot(match how { End::Off => libc::RB_POWER_OFF, End::Again => libc::RB_AUTOBOOT, End::Halt => libc::RB_HALT_SYSTEM }); } say("the computer does not turn itself off");
}
pub fn last_picture(folder: &str) { std::mem::forget(splash::quiet()); if let Some(a) = std::fs::read(format!("{folder}/start.splash")).ok().and_then(|b| splash::Art::read(&b)) { splash::Show::new(a, Default::default()).last(); } }

// ------------------------------------------------------------------ those who ask

fn peer(s: &UnixStream) -> u32 { use std::os::fd::AsRawFd; let mut c = libc::ucred { pid: 0, uid: u32::MAX, gid: 0 }; let mut n = std::mem::size_of::<libc::ucred>() as libc::socklen_t; unsafe { libc::getsockopt(s.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, &mut c as *mut _ as _, &mut n); } c.uid }
fn door() {
    let _ = std::fs::remove_file(DOOR); let Ok(l) = UnixListener::bind(DOOR) else { return say("nobody can ask the first program for anything") }; use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(DOOR, std::fs::Permissions::from_mode(0o666));
    for s in l.incoming().flatten() { std::thread::spawn(move || { let mut s = s; let root = peer(&s) == 0; let mut l = String::new(); let _ = s.set_read_timeout(Some(Duration::from_secs(5))); if BufReader::new(&s).take(4096).read_line(&mut l).is_err() { return; } let t = answer(l.trim(), root); let _ = s.write_all(t.as_bytes()); }); }
}
/// "ok ...", "no WHY", or lines.
fn answer(l: &str, root: bool) -> String {
    let (w, n) = l.split_once(' ').unwrap_or((l, "")); let n = n.trim().trim_end_matches(".service");
    match w {
        "list" => return hold(&all().0).iter().map(|(n, s)| format!("{n}\t{:?}\t{}\t{}\t{}\n", s.is, s.pid, s.since.elapsed().as_secs(), s.what)).collect(), "state" => return state(n).map_or("none".into(), |s| format!("{:?}\t{}\t{}\t{}", s.is, s.pid, s.since.elapsed().as_secs(), s.what)), _ => {}
    }
    if !root { return "no only an administrator may do that\n".into(); }
    match w {
        "poweroff" | "reboot" | "halt" => { let h = match w { "poweroff" => End::Off, "reboot" => End::Again, _ => End::Halt }; std::thread::spawn(move || end(h)); "ok\n".into() }
        "start" => { if state(n).is_some_and(|s| s.is == Is::Runs || s.is == Is::Waits && s.wanted) { return "ok\n".into(); } let Some(mut u) = unit::find(n).or_else(|| unit::all().into_iter().find(|u| u.name == n)) else { return format!("no there is no service {n}\n") }; u.late = 0; start(u, false); settled(n) }
        // (a device came for which somebody wants a service: a printer, a dongle)
        "want" => { for n in n.split_whitespace().map(|n| n.trim_end_matches(".service")).filter(|n| !n.contains('/') && !unit::left(n)) { if state(n).is_some_and(|s| matches!(s.is, Is::Runs | Is::Waits) && s.wanted) { continue; } if let Some(mut u) = unit::find(n) { u.late = 0; u.again = unit::Again::Never; start(u, false); } } "ok\n".into() }
        "stop" => { stop(n); "ok\n".into() } "restart" => { let Some(mut u) = unit::find(n).or_else(|| unit::all().into_iter().find(|u| u.name == n)) else { return format!("no there is no service {n}\n") }; stop(n); u.late = 0; start(u, false); settled(n) }
        "changed" => { changed(); "ok\n".into() } _ => "no what?\n".into(),
    }
}
/// What the rules of devices ask for: at once, or as soon as there is somebody to ask.
pub fn want(w: &[&str]) -> i32 { let l = w.join(" "); if tell(&format!("want {l}")).is_err() { if let Ok(mut f) = std::fs::File::options().create(true).append(true).open("/run/astra-wants") { let _ = writeln!(f, "{l}"); } } 0 }
fn settled(n: &str) -> String { let t = Instant::now(); while t.elapsed().as_secs() < 95 { match state(n).map(|s| s.is) { Some(Is::Waits) => sleep(20), Some(Is::Failed) => return format!("no {n} did not start: /var/log/astra/{n}.log\n"), Some(Is::Off) => return format!("no {n} has nothing to do here\n"), _ => return "ok\n".into() } } format!("no {n} takes very long\n") }
fn tell(l: &str) -> Result<String, String> { let mut s = UnixStream::connect(DOOR).map_err(|e| e.to_string())?; writeln!(s, "{l}").map_err(|e| e.to_string())?; let mut t = String::new(); s.read_to_string(&mut t).map_err(|e| e.to_string())?; match t.strip_prefix("no ") { Some(e) => Err(e.trim().into()), None => Ok(t) } }

/// What the commands do that Debian's programs and people know.
pub fn ask(me: &str, a: &[&str]) -> i32 {
    let go = |l: &str| match tell(l) { Ok(_) => 0, Err(e) => { eprintln!("{me}: {e}"); 1 } }; let has = |k: &str| a.contains(&k);
    match me {
        "runlevel" => { println!("N 2"); 0 } "poweroff" | "halt" | "reboot" => { if has("-f") || has("--force") { unsafe { libc::sync(); libc::reboot(match me { "poweroff" => libc::RB_POWER_OFF, "reboot" => libc::RB_AUTOBOOT, _ => libc::RB_HALT_SYSTEM }); } return 1; } go(me) }
        "shutdown" => { if has("-c") { return 0; } go(if has("-r") { "reboot" } else if has("-H") { "halt" } else { "poweroff" }) }
        "init" | "telinit" => match a.first() { Some(&"0") => go("poweroff"), Some(&"6") => go("reboot"), _ => 0 },
        "service" => match a { [n, w, ..] => ask("systemctl", &[w, n]), ["--status-all"] => ask("systemctl", &["list-units"]), _ => { eprintln!("service NAME start|stop|restart|status"); 2 } },
        _ => {
            if has("--user") { return 1; } let w: Vec<&str> = a.iter().filter(|x| !x.starts_with('-')).copied().collect(); let quiet = has("-q") || has("--quiet"); let names = |w: &[&str]| -> Vec<String> { w.iter().map(|n| n.trim_end_matches(".service").to_string()).collect() }; let link = |n: &str| format!("/etc/systemd/system/multi-user.target.wants/{n}.service"); let each = |f: &dyn Fn(&str) -> i32| names(&w[1..]).iter().map(|n| f(n)).max().unwrap_or(0);
            match w.first().copied().unwrap_or("status") {
                x @ ("start" | "stop" | "restart") => each(&|n| go(&format!("{x} {n}"))), "try-restart" | "reload" | "force-reload" | "reload-or-restart" | "condrestart" => each(&|n| go(&format!("restart {n}"))),
                "is-active" => { let s = names(&w[1..]).first().and_then(|n| tell(&format!("state {n}")).ok()).unwrap_or_default(); let on = s.starts_with("Runs") || s.starts_with("Done"); if !quiet { println!("{}", if on { "active" } else if s.starts_with("Failed") { "failed" } else { "inactive" }); } if on { 0 } else { 3 } }
                "is-enabled" => { let on = names(&w[1..]).first().is_some_and(|n| Path::new(&link(n)).symlink_metadata().is_ok() || Path::new(unit::OURS).join(format!("{n}.service")).exists()); if !quiet { println!("{}", if on { "enabled" } else { "disabled" }); } !on as i32 }
                "enable" | "reenable" => each(&|n| { let Some(p) = ["/etc/systemd/system", "/usr/local/lib/systemd/system", "/usr/lib/systemd/system"].iter().map(|d| format!("{d}/{n}.service")).find(|p| Path::new(p).exists()) else { if unit::find(n).is_some() { return 0; } eprintln!("{me}: there is no service {n}"); return 1; }; let l = link(n); let _ = std::fs::create_dir_all(Path::new(&l).parent().unwrap()); let _ = std::fs::remove_file(&l); if let Err(e) = std::os::unix::fs::symlink(p, l) { eprintln!("{me}: {e}"); return 1; } if has("--now") { go(&format!("start {n}")) } else { 0 } }),
                "disable" => each(&|n| { let _ = std::fs::remove_file(link(n)); if has("--now") { go(&format!("stop {n}")) } else { 0 } }), "daemon-reload" | "daemon-reexec" | "reset-failed" | "preset" | "mask" | "unmask" => 0, "changed" => go("changed"), "is-system-running" => { println!("running"); 0 }
                x @ ("poweroff" | "reboot" | "halt") => go(x), x @ ("suspend" | "hibernate") => Command::new("loginctl").arg(x).status().map_or(1, |s| s.code().unwrap_or(1)),
                "status" if w.len() > 1 => { let mut r = 0; for n in names(&w[1..]) { match tell(&format!("state {n}")) { Ok(t) if t != "none" => { let f: Vec<&str> = t.split('\t').collect(); let on = matches!(f[0], "Runs" | "Done"); println!("{n} - {}\n     Active: {} for {} s{}", f.get(3).unwrap_or(&""), match f[0] { "Runs" => "active (running)", "Done" => "active (exited)", "Failed" => "failed", _ => "inactive" }, f.get(2).unwrap_or(&""), match f.get(1) { Some(p) if *p != "0" => format!("\n   Main PID: {p}"), _ => String::new() }); let l = text(format!("/var/log/astra/{n}.log")); let l: Vec<&str> = l.lines().collect(); for x in &l[l.len().saturating_sub(10)..] { println!("  {x}"); } if !on { r = 3; } } _ => { eprintln!("{me}: {n} is not known"); r = 4; } } } r }
                "status" | "list-units" | "list" => match tell("list") { Ok(t) => { for l in t.lines() { let f: Vec<&str> = l.split('\t').collect(); if f.len() > 4 { println!("{:<28} {:<7} {:>7}  {}", f[0], f[1].to_lowercase(), if f[2] == "0" { "" } else { f[2] }, f[4]); } } 0 } Err(e) => { eprintln!("{me}: {e}"); 1 } },
                x => { eprintln!("{me}: “{x}” is not possible here"); 1 }
            }
        }
    }
}

// ------------------------------------------------------------------

/// FreeTNU starts, and its own system waits for it: that takes the place of Debian's, and its first program goes on.
fn becomes() {
    places(); let r = Path::new("/"); if !ground::other::runs() { return; } let w = || mount("", "/", "", libc::MS_REMOUNT as _, "");
    // (the version before was chosen in the boot loader, because the new one does not get this far)
    if text("/proc/cmdline").split_whitespace().any(|a| a == "astra=before") && r.join(".astra-old/usr").exists() && w().is_ok() { let _ = std::fs::write(r.join(".astra-old/back"), ""); }
    if ground::base::only(r) && r.join(".astra-old/usr").exists() && w().is_ok() && ground::base::stuck(r) { say("the new version does not get up: the one before comes back"); let _ = std::fs::write(r.join(".astra-old/back"), ""); }
    if !ground::base::due(r, ground::base::FREETNU) { return; } if let Err(e) = w() { return say(&format!("the disk cannot be written: {e}")); }
    let asks = ground::base::asks(r); match ground::base::turn(r) { Ok(()) => { if asks { ground::other::anew(r); } say("the system is that of FreeTNU") } Err(e) => return say(&format!("the base: {e}")) } use std::os::unix::process::CommandExt; say(&format!("the new first program does not start: {}", Command::new("/System/Core/astra-init").arg0("/sbin/init").exec()));
}
pub fn run_as_one() {
    let all = unsafe { let mut s: libc::sigset_t = std::mem::zeroed(); libc::sigfillset(&mut s); for n in [libc::SIGSEGV, libc::SIGBUS, libc::SIGILL, libc::SIGFPE, libc::SIGABRT] { libc::sigdelset(&mut s, n); } libc::sigprocmask(libc::SIG_SETMASK, &s, std::ptr::null_mut()); libc::reboot(libc::RB_DISABLE_CAD); s };
    std::env::set_var("PATH", PATH); becomes(); std::panic::set_hook(Box::new(|i| say(&format!("a fault in the first program: {i}"))));
    std::thread::spawn(|| { let _ = std::panic::catch_unwind(preparing); std::thread::spawn(door); std::thread::spawn(listen); services(); let l = text("/run/astra-wants").lines().map(|l| format!("want {l}")).collect::<Vec<_>>(); for l in l { answer(&l, true); } });
    loop { let mut i: libc::siginfo_t = unsafe { std::mem::zeroed() }; let t = libc::timespec { tv_sec: 5, tv_nsec: 0 }; let n = unsafe { libc::sigtimedwait(&all, &mut i, &t) }; match n { libc::SIGINT | libc::SIGTERM => { std::thread::spawn(|| end(End::Again)); } libc::SIGUSR2 | libc::SIGPWR => { std::thread::spawn(|| end(End::Off)); } libc::SIGUSR1 => { std::thread::spawn(|| end(End::Halt)); } _ => {} } reap(); }
}
pub fn first() -> ! { loop { let _ = std::panic::catch_unwind(run_as_one); sleep(1000); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn a_driver_nobody_saw_is_left_out() {
        let d = std::env::temp_dir().join(format!("astra-gfx-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); let k = "7.3.8"; assert!(graphics(&d, k)); assert_eq!(text(d.join("trying")), k); assert!(!graphics(&d, k)); assert_eq!(text(d.join("again")), k); assert!(graphics(&d, k)); assert!(!graphics(&d, k)); assert_eq!(text(d.join("bad")), k); assert!(!graphics(&d, k)); assert!(graphics(&d, "7.4")); std::fs::write(d.join("good"), "7.4\n").unwrap(); assert!(graphics(&d, "7.4") && graphics(&d, "7.4")); let _ = std::fs::remove_dir_all(&d);
    }
}
