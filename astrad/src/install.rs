//! Puts astraOS on a disk, from the stick it was started from: on an empty
//! one, or anew over the one that is there, whose people and files stay.
use crate::{disk, log};
use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{atomic::{AtomicU32, Ordering::SeqCst}, mpsc, Arc};
use std::time::Duration;

pub type Res<T> = Result<T, String>;
type Say<'a> = &'a mut dyn FnMut(Value);
pub const WORK: &str = "/run/astra-install";
/// How the system starts from a disk: made with the image.
pub const BOOT: &str = "/System/Library/Astra/boot";
const LIMINE: &str = "/usr/share/limine";
/// What the firmware of this kind of computer starts from \EFI\BOOT.
pub const EFI: &str = if cfg!(target_arch = "aarch64") { "BOOTAA64.EFI" } else { "BOOTX64.EFI" };
/// The least a disk must have for the system and a life in it.
pub const LEAST: u64 = 20_000_000_000;
/// The name of the part of the disk, also for the one who looks for it.
pub const NAME: &str = "astraOS";
/// Programs people had added, to be fetched again once there is a network.
const AGAIN: &str = "var/lib/astra/again";

fn text(p: impl AsRef<Path>) -> String { fs::read_to_string(p).unwrap_or_default().trim().to_string() }
pub fn e<T: std::fmt::Display>(what: &str) -> impl Fn(T) -> String + '_ { move |x| { log(&format!("install: {what}: {x}")); format!("{what} ({x})") } }
pub fn sh(p: &str, a: &[&str]) -> Res<String> {
    let o = Command::new(p).args(a).env("LC_ALL", "C").stdin(Stdio::null()).output().map_err(e("A program for the installation is missing"))?;
    if o.status.success() { return Ok(String::from_utf8_lossy(&o.stdout).trim().into()); }
    let t = [o.stderr, o.stdout].iter().map(|b| String::from_utf8_lossy(b).trim().to_string()).find(|t| !t.is_empty()).unwrap_or_default(); log(&format!("install: {p} {a:?}: {t}")); Err(t.lines().last().unwrap_or(p).to_string())
}
pub fn put(p: &str, b: &[u8]) -> Res<()> { if let Some(d) = Path::new(p).parent() { fs::create_dir_all(d).map_err(e("The disk could not be written"))?; } fs::write(p, b).map_err(e("The disk could not be written")) }
/// Something is done while the other end tells how far it is, from 0 to 1.
fn wait<T: Send + 'static>(what: impl FnOnce(&mut dyn FnMut(f64)) -> T + Send + 'static, mut tell: impl FnMut(f64)) -> Res<T> {
    let far = Arc::new(AtomicU32::new(0)); let f = far.clone(); let (tx, rx) = mpsc::channel(); std::thread::spawn(move || { let _ = tx.send(what(&mut |k| f.store((k * 1e6) as u32, SeqCst))); });
    loop { match rx.recv_timeout(Duration::from_millis(400)) { Ok(v) => return Ok(v), Err(mpsc::RecvTimeoutError::Timeout) => tell(far.load(SeqCst) as f64 / 1e6), Err(_) => return Err("The installation stopped unexpectedly".into()) } }
}
/// The system on the stick, as it was made: what happened since it was started is not in there.
fn stick() -> Res<&'static Path> { let p = Path::new(ground::early::ROOT); if p.join("System/Core/astra-init").exists() { Ok(p) } else { Err("The installation drive is incomplete".into()) } }

/// What was mounted is let go again, whatever happens.
pub struct Held(Vec<String>);
impl Held {
    pub fn new() -> Held { Held(vec![]) }
    pub fn mount(&mut self, dev: &str, at: &str, a: &[&str]) -> Res<()> { fs::create_dir_all(at).map_err(e("No room for the work"))?; let mut v = a.to_vec(); v.extend([dev, at]); sh("mount", &v)?; self.0.push(at.into()); Ok(()) }
    pub fn free(&mut self) -> Res<()> { let mut bad = Ok(()); while let Some(m) = self.0.pop() { if let Err(x) = sh("umount", &[&m]) { bad = Err(x); } } bad }
}
impl Drop for Held { fn drop(&mut self) { let _ = self.free(); } }

/// The systems of ours that are on the disks: where, which one, and whose.
pub fn found() -> Vec<Value> {
    let mut v = vec![];
    for d in disk::all() {
        let Some(l) = d["parts"].as_array() else { continue }; if d["ro"] == true { continue; } if !l.iter().any(|p| p["role"] == "efi") { continue; }
        for p in l.iter().filter(|p| p["fs"] == "ext4" && (p["gpt"] == NAME || d["table"] == "mbr" && p["label"] == NAME)) {
            let Some(dev) = p["dev"].as_str() else { continue }; let at = format!("{WORK}/look"); let mut h = Held(vec![]); if h.mount(dev, &at, &["-t", "ext4", "-o", "ro"]).is_err() { continue; }
            let os = ["etc/os-release", "usr/lib/os-release"].iter().map(|f| text(format!("{at}/{f}"))).find(|t| !t.is_empty()).unwrap_or_default(); let get = |k: &str| os.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").trim_matches('"').to_string(); if get("ID=") != "astraos" { continue; }
            // our startup partition: another system on the same disk has its own
            let id = text(format!("{at}/etc/fstab")).lines().find(|l| l.split_whitespace().nth(1) == Some("/boot/efi")).and_then(|l| l.strip_prefix("PARTUUID=")).and_then(|l| l.split_whitespace().next()).map(String::from); let Some(boot) = l.iter().filter(|p| p["role"] == "efi").find(|p| match &id { Some(i) => p["id"].as_str().is_some_and(|x| x.eq_ignore_ascii_case(i)), None => p["gpt"] == "ESP" }) else { continue };
            let who: Value = serde_json::from_str(&text(format!("{at}/etc/astra/people.json"))).unwrap_or_default(); let who: Vec<Value> = who["all"].as_array().into_iter().flatten().map(|p| json!({ "name": p["name"], "user": p["user"], "face": p["face"] })).collect();
            v.push(json!({ "disk": d["dev"], "model": d["model"], "size": d["size"], "out": d["out"], "part": dev, "boot": boot["dev"], "version": get("VERSION_ID="), "people": who }));
        }
    } v
}

pub fn run(w: &Value, say: Say) -> Res<Value> {
    if !crate::device::live() { return Err("astraOS is installed already".into()); }
    let keep = w["keep"] == true; let dev = w["disk"].as_str().unwrap_or("").to_string(); log(&format!("install: {dev}{}", if keep { ", its people stay" } else { "" }));
    // (a name like sda goes from one disk to another when something is unplugged: the number has to be the one that was shown)
    if let Some(n) = w["serial"].as_str() { if disk::all().iter().find(|d| d["dev"] == dev.as_str()).is_none_or(|d| d["serial"] != n || w["size"].is_u64() && d["size"] != w["size"]) { return Err("The disks have changed. Go back and choose the disk again.".into()); } }
    let r = if keep { over(w["part"].as_str().unwrap_or(""), say) } else if w["way"].is_object() { next_to(&dev, &w["way"], say) } else { new(&dev, say) }; let _ = fs::remove_dir_all(format!("{WORK}/over"));
    match &r { Ok(_) => log("install: done"), Err(x) => log(&format!("install: {x}")) } r
}
fn step(say: Say, t: &str, k: f64) { say(json!({ "text": t, "part": k })); }

/// A whole disk for the system. Nothing of what was on it stays.
fn new(dev: &str, say: Say) -> Res<Value> {
    let d = disk::all().into_iter().find(|d| d["dev"] == dev).ok_or("This disk is no longer there")?; if d["ro"] == true { return Err("This disk can only be read".into()); } if d["system"] == true || d["stick"] == true { return Err("astraOS runs from this disk now: choose another one".into()); }
    let (size, ss) = (d["size"].as_u64().unwrap_or(0), d["block"].as_u64().unwrap_or(512)); if size < LEAST { return Err("This disk is too small: astraOS needs at least 20 GB".into()); }
    files()?; step(say, "Preparing the disk", 0.01); disk::free(&d)?;
    let f = File::options().read(true).write(true).open(dev).map_err(e("This disk cannot be opened"))?;
    let l = disks::write(&f, size, ss, &[(disks::MIB, disks::BIOS, "BIOS boot"), (1024 * disks::MIB, disks::EFI, "ESP"), (0, disks::LINUX, NAME)]).map_err(e("The disk could not be written"))?; disk::again(&f, dev, 3)?;
    let note = fill(dev, &f, &l[1], &l[2], Some(dev), say)?; step(say, "Done", 1.0); Ok(json!({ "disk": dev, "part": disk::node(dev, 3), "start": note }))
}

/// Part of a disk for the system: `way` is where nothing is ({at, size}), what
/// a part gives away ({part, bytes}), or a part whose content is not needed any
/// more ({onto}). Everything else on the disk stays as it is.
fn next_to(dev: &str, way: &Value, say: Say) -> Res<Value> {
    let get = || disk::all().into_iter().find(|d| d["dev"] == dev).ok_or("This disk is no longer there"); let d = get()?; if d["ro"] == true { return Err("This disk can only be read".into()); } if d["system"] == true || d["stick"] == true { return Err("astraOS runs from this disk now: choose another one".into()); }
    if !uefi() { return Err("This computer was started without UEFI. Choose the USB drive in UEFI mode in the startup menu of the computer.".into()); } files()?; for f in ["startup.efi", "art"] { if !Path::new(&format!("{BOOT}/{f}")).exists() { return Err(format!("This USB drive is incomplete. Create a new one. ({f})")); } }
    step(say, "Preparing the disk", 0.01); disk::free(&d)?; let ss = d["block"].as_u64().unwrap_or(512); let f = File::options().read(true).write(true).open(dev).map_err(e("This disk cannot be opened"))?; let find = |k: &str| d["parts"].as_array().into_iter().flatten().find(|p| p["dev"] == way[k] && p["num"] != 0).cloned().ok_or("This partition is no longer there"); let n = |v: &Value| v.as_u64().unwrap_or(0) / disks::MIB * disks::MIB; let small = || "There is not enough room: astraOS needs at least 20 GB".to_string();
    let (at, size) = if way["onto"].is_string() {
        let p = find("onto")?; let start = n(&p["start"]); if p["size"].as_u64().unwrap_or(0) < LEAST { return Err(small()); } if disks::slots(&f, ss) < 1 { return Err("This disk has too many partitions".into()); } disks::remove(&f, ss, p["num"].as_u64().unwrap_or(0) as u32).map_err(e("The disk could not be written"))?; disks::rooms(&f, ss).into_iter().find(|r| r.0 < start + 2 * disks::MIB && r.0 + r.1 > start).ok_or("There is no room for it")?
    } else if way["part"].is_string() {
        let p = find("part")?; let (was, give) = (p["size"].as_u64().unwrap_or(0), n(&way["bytes"])); if give < LEAST || give >= was { return Err(small()); } let keep = (was - give) / disks::MIB * disks::MIB; step(say, "Making room", 0.02); disk::size(&d, &p, keep, &mut |k| step(say, "Making room", 0.02 + k * 0.1))?;
        let end = p["start"].as_u64().unwrap_or(0) + keep; disks::rooms(&f, ss).into_iter().find(|r| r.0 >= end && r.0 < end + disks::MIB * 2).ok_or("There is no room for it")?
    } else { (n(&way["at"]), n(&way["size"])) };
    if size < LEAST { return Err(small()); } let bad = e("The disk could not be written"); let b = disks::add(&f, ss, at, 1024 * disks::MIB, disks::EFI, "ESP").map_err(&bad)?; let undo = |f: &File, l: &[u32]| for n in l { let _ = disks::remove(f, ss, *n); };
    let r = match disks::add(&f, ss, at + 1024 * disks::MIB, size - 1024 * disks::MIB, disks::LINUX, NAME) { Ok(r) => r, Err(x) => { undo(&f, &[b.num]); return Err(bad(x)); } };
    let done = disk::again(&f, dev, r.num).and_then(|_| disk::again(&f, dev, b.num)).and_then(|_| fill(dev, &f, &b, &r, None, say));
    // (what did not come about is taken away again: the room is there for the next try)
    let note = match done { Ok(v) => v, Err(x) => { undo(&f, &[b.num, r.num]); let _ = disk::again(&f, dev, 0); return Err(x); } }; step(say, "Done", 1.0); Ok(json!({ "disk": dev, "part": disk::node(dev, r.num), "start": note }))
}

/// Two empty parts become our startup partition and the system. `whole`: the
/// disk, when all of it is ours.
fn fill(dev: &str, f: &File, b: &disks::Part, r: &disks::Part, whole: Option<&str>, say: Say) -> Res<Value> {
    let (boot, root) = (disk::node(dev, b.num), disk::node(dev, r.num)); let from = stick()?; step(say, "Copying astraOS", 0.03);
    disk::format(&root, "ext4", NAME, (0, 0))?; let mut h = Held(vec![]); let at = format!("{WORK}/root"); h.mount(&root, &at, &["-t", "ext4"]).map_err(e("The new system cannot be opened"))?; let to = at.clone();
    wait(move |tell| { let all = ground::tree::size(from).max(1); ground::tree::Copy::new(&mut |n| tell(n as f64 / all as f64), &|_| false).all(from, Path::new(&to)) }, |k| step(say, "Copying astraOS", 0.04 + 0.8 * k.min(1.0)))?.map_err(|x| { let t = x.to_string(); e(if t.contains(ground::early::ROOT) || x.raw_os_error() == Some(libc::EIO) && crate::device::live() { "The USB drive could not be read completely" } else { "The system could not be copied to the disk" })(t) })?;
    // what an installed system has otherwise than the one on the stick
    let _ = fs::create_dir_all(format!("{at}/boot/efi")); put(&format!("{at}/etc/machine-id"), format!("{}\n", number()?).as_bytes())?; put(&format!("{at}/etc/fstab"), fstab(&r.uuid.to_lowercase(), &b.uuid.to_lowercase()).as_bytes())?; if crate::start::windows() { put(&format!("{at}/etc/adjtime"), b"0.0 0 0.0\n0\nLOCAL\n")?; } settings(&at);
    step(say, "Making it start", 0.86); disk::format(&boot, "fat", "ESP", (0, 0))?; start(&boot, &at, &mut h)?; if let Some(d) = whole { bios(d)?; }
    step(say, "Looking at it once more", 0.94); unsafe { libc::sync(); } same(&at)?; h.free().map_err(e("The disk could not be closed"))?; unsafe { libc::sync(); } f.sync_all().map_err(e("The disk could not be written"))?; Ok(entered(dev, b.num))
}
/// The networks that somebody has entered while the system ran from the stick are known to the installed one too.
fn settings(at: &str) { let (a, b) = ("/etc/NetworkManager/system-connections", format!("{at}/etc/NetworkManager/system-connections")); let _ = fs::create_dir_all(&b); for f in fs::read_dir(a).into_iter().flatten().flatten() { let to = format!("{b}/{}", f.file_name().to_string_lossy()); if !Path::new(&to).exists() { let _ = sh("cp", &["-a", &f.path().to_string_lossy(), &to]); } } }
/// The system is whole by now: if only the choice at the start cannot be made, that is said, and no more.
fn entered(dev: &str, num: u32) -> Value { crate::start::enter(dev, num, crate::start::WAIT).unwrap_or_else(|x| { log(&format!("install: the choice at the start: {x}")); json!({ "systems": [], "listed": false }) }) }

/// The system anew, the people and what is theirs as before.
fn over(part: &str, say: Say) -> Res<Value> {
    let k = found().into_iter().find(|k| k["part"] == part).ok_or("There is no astraOS on this disk any more")?; let dev = k["disk"].as_str().unwrap_or("").to_string(); files()?; step(say, "Looking at the disk", 0.01);
    let d = disk::all().into_iter().find(|d| d["dev"] == dev.as_str()).ok_or("This disk is no longer there")?; disk::free(&d)?; let _ = sh("fsck.ext4", &["-p", part]);
    let id = d["parts"].as_array().into_iter().flatten().find(|p| p["dev"] == part).and_then(|p| p["num"].as_u64()).and_then(|n| { let f = File::open(&dev).ok()?; disks::table(&f, d["block"].as_u64().unwrap_or(512)).parts.into_iter().find(|p| p.num as u64 == n) }).map(|p| p.uuid.to_lowercase()).filter(|u| !u.is_empty()).ok_or("The partition layout of this disk is not supported")?;
    let mut h = Held(vec![]); let at = format!("{WORK}/root"); h.mount(part, &at, &["-t", "ext4"])?; let r = Path::new(&at); let from = stick()?;
    // (an earlier try that was cut off is brought to its end first: from there on only names were changed)
    if r.join(".astra-new/usr").exists() && r.join(".astra-old").exists() { let _ = ground::early::exchange(r); } for n in [".astra-new", ".astra-old", ".astra-next", ".astra-half", ".astra-away", ".astra-other", ".astra-aside", ".astra-gone"] { let _ = fs::remove_dir_all(r.join(n)); }
    let all = ground::tree::size(from); let need = all / 10 * 11 + (512 << 20); let free = crate::update::free(&at); if free < need { return Err(format!("Not enough room: {} GB more must be free on this disk", (need - free) / 1_000_000_000 + 1)); }
    // what they had added, by name
    let mut again: Vec<String> = crate::apt::added(&text(r.join("var/lib/dpkg/status")), &text(r.join("var/lib/apt/extended_states")), &text(from.join("var/lib/dpkg/status"))); again.extend(text(r.join(AGAIN)).lines().map(String::from)); again.sort(); again.dedup(); let was = text(r.join("var/lib/astra/nvidia-driver"));
    step(say, "Copying astraOS", 0.04); let to = at.clone(); wait(move |tell| ground::early::lay(from, Path::new(&to), tell), |k| step(say, "Copying astraOS", 0.04 + 0.72 * k.min(1.0)))??;
    // from here on it goes quickly: names are changed, nothing is copied
    step(say, "Keeping what is yours", 0.78); unsafe { libc::sync(); } ground::early::exchange(r)?; settings(&at); let _ = fs::remove_file(r.join("var/lib/astra/nvidia-driver")); // (the stick brings Debian: what was chosen and found out about FreeTNU begins anew)
    let _ = fs::remove_dir_all(r.join("var/lib/astra/kernel")); let _ = fs::remove_file(r.join("var/lib/astra/base.json")); if !was.is_empty() { again.push(crate::drivers::NVIDIA.into()); } if again.is_empty() { let _ = fs::remove_file(r.join(AGAIN)); } else { put(&format!("{at}/{AGAIN}"), (again.join("\n") + "\n").as_bytes())?; }
    let _ = fs::create_dir_all(format!("{at}/boot/efi")); let t = text(r.join("etc/fstab")); let l = d["parts"].as_array().cloned().unwrap_or_default(); let boot = k["boot"].as_str().unwrap_or("").to_string(); if !t.contains(" /boot/efi ") { let b = l.iter().find(|p| p["dev"] == boot.as_str()).and_then(|p| p["id"].as_str()).unwrap_or("").to_lowercase(); put(&format!("{at}/etc/fstab"), fstab(&id, &b).as_bytes())?; }
    let _ = fs::remove_dir_all(r.join(".astra-old")); step(say, "Making it start", 0.88); if start(&boot, &at, &mut h).is_err() { while h.0.len() > 1 { let m = h.0.pop().unwrap_or_default(); let _ = sh("umount", &[&m]); } disk::format(&boot, "fat", "ESP", (0, 0))?; start(&boot, &at, &mut h)?; } if l.iter().any(|p| p["role"] == "bios") { bios(&dev)?; }
    step(say, "Looking at it once more", 0.94); unsafe { libc::sync(); } same(&at)?; h.free().map_err(e("The disk could not be closed"))?; unsafe { libc::sync(); } let num = l.iter().find(|p| p["dev"] == boot.as_str()).and_then(|p| p["num"].as_u64()).unwrap_or(0) as u32; let note = entered(&dev, num); step(say, "Done", 1.0); Ok(json!({ "disk": dev, "part": part, "start": note }))
}
fn number() -> Res<String> { let mut b = [0u8; 16]; File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).map_err(e("No random numbers"))?; Ok(hex(&b)) }
fn hex(b: &[u8]) -> String { b.iter().map(|c| format!("{c:02x}")).collect() }
/// (by their numbers: another system on this disk may have parts of the same name)
fn fstab(root: &str, boot: &str) -> String { format!("PARTUUID={root} / ext4 defaults 0 1\nPARTUUID={boot} /boot/efi vfat noauto 0 2\n") }
/// Everything that makes it start is there, before anything is written. (The
/// build of the image asks for the same: image/build.py, NEEDED_FILES.)
fn files() -> Res<()> {
    let there = |f: &str| { let mut b = [0u8; 64]; let ok = File::open(f).and_then(|mut x| x.read(&mut b)).is_ok_and(|n| n > 0); if !ok { log(&format!("install: {f} is missing")); } ok };
    stick()?; let mut gone: Vec<String> = [format!("{BOOT}/limine.conf"), format!("{LIMINE}/{EFI}")].into_iter().filter(|f| !there(f)).collect();
    // for computers from before UEFI only
    gone.extend([format!("{LIMINE}/limine-bios.sys"), format!("{LIMINE}/limine")].into_iter().filter(|f| !there(f) && !uefi()));
    // (pictures: it starts without them too)
    for f in ["start.png"] { there(&format!("{BOOT}/{f}")); }
    if gone.is_empty() { Ok(()) } else { Err(format!("This USB drive is incomplete. Create a new one. ({})", gone.iter().map(|f| f.rsplit('/').next().unwrap_or(f)).collect::<Vec<_>>().join(", "))) }
}
/// Was this computer started by UEFI?
pub fn uefi() -> bool { Path::new("/sys/firmware/efi").exists() }
/// The small part of the disk from which the computer starts; the system it starts lies at `root`.
fn start(boot: &str, root: &str, h: &mut Held) -> Res<()> {
    let at = format!("{WORK}/boot"); h.mount(boot, &at, &["-t", "vfat"])?;
    let copy = |from: &str, to: &str| -> Res<()> { let b = fs::read(from).map_err(e("The installation drive is incomplete"))?; let to = format!("{at}/{to}"); put(&to, &b)?; if fs::read(&to).ok().as_ref() != Some(&b) { return Err("The disk could not be written".into()); } Ok(()) };
    // (what a version with the other kernel has left there takes the room of this one)
    for f in ["boot/freetnu", "boot/freetnu.old", "boot/start.splash", "boot/limine/before.conf"] { let _ = fs::remove_file(format!("{at}/{f}")); } let _ = fs::remove_dir_all(format!("{at}/boot/astra"));
    for (from, to) in [(format!("{BOOT}/start.png"), "boot/limine/start.png"), (format!("{LIMINE}/limine-bios.sys"), "boot/limine/limine-bios.sys")] { if Path::new(&from).exists() { copy(&from, to)?; } } copy(&format!("{LIMINE}/{EFI}"), &format!("EFI/BOOT/{EFI}"))?; if cfg!(target_arch = "x86_64") && Path::new(&format!("{LIMINE}/BOOTIA32.EFI")).exists() { copy(&format!("{LIMINE}/BOOTIA32.EFI"), "EFI/BOOT/BOOTIA32.EFI")?; }
    ground::boot::onto(Path::new(&at), Path::new(root)).map_err(e("The disk could not be written"))?; let m = h.0.pop().unwrap_or_default(); sh("umount", &[&m]).map(|_| ())
}
/// For computers from before UEFI.
fn bios(dev: &str) -> Res<()> { if cfg!(target_arch = "aarch64") { return Ok(()); } let r = sh(&format!("{LIMINE}/limine"), &["bios-install", dev]).map(|_| ()).map_err(e("The start of the disk could not be written")); if r.is_err() && uefi() { return Ok(()); } r }

/// Some of what matters most is read back and compared.
fn same(at: &str) -> Res<()> { let from = stick()?; for f in ["System/Core/astra-init", "System/Core/sysboard", "System/Core/astrad", "usr/bin/dash", "usr/lib/os-release"] { let a = fs::read(from.join(f)).map_err(e("The installation drive is incomplete"))?; if fs::read(format!("{at}/{f}")).ok().as_ref() != Some(&a) { log(&format!("install: {f} is different")); return Err("The written data could not be verified. The disk may be damaged.".into()); } } Ok(()) }

/// The programs somebody had added to a version with the other kernel (crates/init/src/early.rs wrote down their
/// names): those the Market knows come by themselves, and of the others the ones that Debian has under the same name.
fn had() {
    let f = "/var/lib/astra-had"; let t = text(f); if t.is_empty() { return; } let list = format!("/{AGAIN}"); let mut l: Vec<String> = text(&list).lines().map(String::from).collect(); for n in t.lines().map(str::trim).filter(|n| !n.is_empty()) { if !l.iter().any(|x| x == n) { l.push(n.into()); } }
    if put(&list, (l.join("\n") + "\n").as_bytes()).is_ok() { let _ = fs::rename(f, "/var/lib/astra/had"); }
}
/// Flathub is known to Flatpak for everybody, also where its list came along from an older system: it takes what is in
/// /etc/flatpak/remotes.d, once, when an administrator starts it. Whoever removes it there does not get it again.
fn shop() { if !text("/var/lib/flatpak/repo/config").contains("xa.applied-remotes") { std::thread::spawn(|| { let _ = Command::new("flatpak").args(["remotes", "--system"]).env("LC_ALL", "C").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status(); }); } }
/// After installing anew, and after the first version with Linux, what people had added comes back by itself.
pub fn later() {
    if crate::device::live() { return; } shop(); had(); let list = format!("/{AGAIN}"); if !Path::new(&list).exists() { return; }
    std::thread::spawn(move || { let mut wait = 30; loop {
        std::thread::sleep(Duration::from_secs(wait)); wait = (wait * 2).min(1800); if crate::apt::update().is_err() { continue; } let mut left = vec![];
        for n in text(&list).lines().filter(|n| !n.is_empty()) { let r = if crate::work::market(n) { if crate::drivers::have(n) { continue; } crate::work::fetch(n, &mut |_| {}).map(|_| ()) } else if crate::apt::knows(n) { let _one = crate::work::PACKS.lock().unwrap_or_else(|e| e.into_inner()); crate::apt::install(&[n], &mut |_| {}) } else { crate::apt::tpkg(n) }; if let Err(x) = r { log(&format!("packages: {n}: {x}")); left.push(n.to_string()); } }
        if left.is_empty() { let _ = fs::remove_file(&list); return; } let _ = fs::write(&list, left.join("\n") + "\n"); if wait == 1800 { return; }
    } });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn by_their_numbers() { assert!(fstab("aa-1", "bb-2").lines().any(|l| l == "PARTUUID=bb-2 /boot/efi vfat noauto 0 2")); }
}
