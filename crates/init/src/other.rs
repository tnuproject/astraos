//! The kernel of FreeTNU beside that of Linux. Programs, settings and files are
//! the same with both: only what the boot loader starts is another.
//!
//! Every computer starts with Linux, and FreeTNU is an experiment for those who
//! choose it, in the first setup or in Settings (`chosen`; 27.2 tried it by
//! itself). Updates keep to what was chosen. Nobody is to lose anything by it:
//! who chooses is told what it has no driver for (`suits`), and then it is on trial: the boot loader starts it once, and by itself Linux
//! again after that. If it does not get as far as a person who works at the
//! screen, or if something is missing that was there with Linux (`kinds`), it
//! stays with Linux, and Settings says why. Only when all is well does the
//! computer start with FreeTNU from then on. And then too each start of it is
//! asked for by the one before, once somebody was at the screen: after one that
//! got stuck Linux comes by itself, and after three of them it stays. Who wants
//! the one or the other can say so in Settings; Linux can always be started.
use crate::{say, text};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

/// What our package brings: kernel, version, devices.
pub const HOME: &str = "System/Library/Astra/freetnu";
/// What is remembered, below /var/lib/astra.
const KEEPS: &str = "var/lib/astra/kernel";
/// Its name in the boot loader, and how that calls it when a program asks for it.
pub const NAME: &str = "astraOS on FreeTNU";
const ID: &str = "astraOS-on-FreeTNU";
const VARS: &str = "/sys/firmware/efi/efivars";
const LOADER: &str = "4a67b082-0a4c-41cf-b6c7-440b29bb8c4f";
/// Somebody was there and saw the screen (astrad/src/card.rs).
pub const SEEN: &str = "/run/astra/seen";
/// FreeTNU is on trial and every part is there: whether pictures and sound are as they were only a person can say
/// (sysboard/src/chores.rs asks). And: somebody has said so.
pub const ASKS: &str = "/run/astra/asks";
const KEPT: &str = "/run/astra/kept";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Word { New, Asked, Tries, Again, Good, Bad }
impl Word {
    const ALL: [(Word, &str); 6] = [(Word::New, "new"), (Word::Asked, "asked"), (Word::Tries, "tries"), (Word::Again, "again"), (Word::Good, "good"), (Word::Bad, "bad")];
    fn name(self) -> &'static str { Self::ALL.iter().find(|w| w.0 == self).unwrap().1 }
}
/// What is known of the kernel `id`: of another one nothing is known.
pub fn state(root: &Path, id: &str) -> (Word, String) {
    let t = text(root.join(KEEPS).join("state")); let mut l = t.lines(); let (w, k) = l.next().unwrap_or("").split_once(' ').unwrap_or(("", ""));
    if k != id { return (Word::New, String::new()); } (Word::ALL.iter().find(|x| x.1 == w).map_or(Word::New, |x| x.0), l.next().unwrap_or("").to_string())
}
fn put(root: &Path, id: &str, w: Word, why: &str) {
    let d = root.join(KEEPS); let _ = fs::create_dir_all(&d); let n = d.join("state.new"); if fs::write(&n, format!("{} {id}\n{why}\n", w.name())).is_ok() { let _ = fs::rename(n, d.join("state")); } unsafe { libc::sync(); }
    say(&format!("FreeTNU {id}: {}{}{why}", w.name(), if why.is_empty() { "" } else { ": " }));
}
/// Which kernel of FreeTNU this system has (none: on a processor that it is not for).
pub fn id(root: &Path) -> Option<String> { let t = text(crate::base::home(root).join("version")); (cfg!(target_arch = "x86_64") && !t.is_empty() && crate::base::home(root).join("kernel").exists()).then_some(t) }
/// Is it the one that runs?
pub fn runs() -> bool { text("/proc/sys/kernel/osrelease").ends_with("-freetnu") }
pub fn wish(root: &Path) -> String { text(root.join(KEEPS).join("want")) }
/// Has somebody asked for FreeTNU?
fn chosen(root: &Path) -> bool { wish(root) == "freetnu" }

/// What the boot loader starts by itself, as long as nobody chooses: FreeTNU only where it cannot be told each time.
pub fn first(root: &Path) -> bool { let Some(k) = id(root) else { return false }; !tellable() && !waits(root) && chosen(root) && state(root, &k).0 == Word::Good }
/// Something is to be done by the small first system, which belongs to Linux.
fn waits(root: &Path) -> bool { root.join(".astra-old/back").exists() && crate::base::of(root) != Some(crate::base::FREETNU) || root.join(".astra-next").exists() && crate::base::next(root) != Some(crate::base::FREETNU) }
/// The next start shows the choice: this computer's firmware cannot be told to start something once.
const MENU: &str = "menu";
pub fn by_menu(root: &Path) -> bool { id(root).is_some_and(|k| state(root, &k) == (Word::Asked, MENU.to_string())) }
/// The entry of the boot loader.
pub fn entry(root: &str, more: &str) -> String { format!("\n/{NAME}\n    protocol: limine\n    path: boot():/boot/astra/freetnu\n    module_path: boot():/boot/astra/start.splash\n    cmdline: root=PARTUUID={root} init=/sbin/init parts=/{HOME} net=down quiet splash vt=off panic=30 {}\n", more.trim()) }
/// The settings of the boot loader with a choice that can be seen for some seconds: for computers whose
/// firmware cannot be told to start something once.
pub fn shown(c: &str) -> String {
    // (without the picture, which would lie under the words; the words in grey and white)
    let grey = ";aaaaaa".repeat(7); let white = ";ffffff".repeat(7); let mut o = String::new();
    for l in c.lines() { let k = l.split(':').next().unwrap_or(""); match k { "timeout" => o.push_str("timeout: 5\ndefault_entry: 2"), "wallpaper" | "wallpaper_style" => continue, "interface_branding" => o.push_str("interface_branding: astraOS"), "term_foreground" => o.push_str("term_foreground: aaaaaa"), "term_foreground_bright" => o.push_str("term_foreground_bright: ffffff"), "term_palette" => o.push_str(&format!("term_palette: 000000{grey}")), "term_palette_bright" => o.push_str(&format!("term_palette_bright: 000000{white}")), _ => o.push_str(l) } o.push('\n'); }
    o
}

// ------------------------------------------------------------------ the boot loader

fn var(name: &str) -> Option<Vec<u8>> { fs::read(format!("{VARS}/{name}-{LOADER}")).ok().filter(|b| b.len() > 4).map(|b| b[4..].to_vec()) }
/// Can the boot loader be told to start something once?
fn tellable() -> bool { var("LoaderFeatures").and_then(|b| Some(u64::from_le_bytes(b.get(..8)?.try_into().ok()?))).is_some_and(|f| f & 8 != 0) }
/// The next start, and only that, is with FreeTNU. False: this computer's loader cannot be told.
fn once() -> bool {
    if !tellable() { return false; }
    let p = format!("{VARS}/LoaderEntryOneShot-{LOADER}"); forget(); let mut b = 7u32.to_le_bytes().to_vec(); b.extend(ID.encode_utf16().chain([0]).flat_map(|c| c.to_le_bytes()));
    match fs::write(&p, &b) { Ok(()) => fs::read(&p).is_ok_and(|r| r == b), Err(e) => { say(&format!("the boot loader cannot be told anything: {e}")); false } }
}
fn forget() {
    use std::os::fd::AsRawFd; let p = format!("{VARS}/LoaderEntryOneShot-{LOADER}"); let Ok(f) = fs::File::open(&p) else { return };
    // (Linux guards the variables it does not know against being removed: FS_IOC_SETFLAGS)
    let none: libc::c_long = 0; unsafe { libc::ioctl(f.as_raw_fd(), 0x4008_6602 as _, &none); } drop(f); let _ = fs::remove_file(p);
}

fn told() -> bool { Path::new(&format!("{VARS}/LoaderEntryOneShot-{LOADER}")).exists() }
/// How many starts of it were asked for since the last that went well.
const ASKED: &str = "asked";
const MOST: u32 = 3;
fn asked(root: &Path) -> u32 { text(root.join(KEEPS).join(ASKED)).parse().unwrap_or(0) }
fn count(root: &Path, n: u32) { let _ = fs::write(root.join(KEEPS).join(ASKED), format!("{n}\n")); }
/// It is known to be good: the next start is with it again.
fn again(root: &Path) { if tellable() && !told() && once() { count(root, asked(root) + 1); } }

// ------------------------------------------------------------------ does it suit this computer?

fn list(t: &str) -> (HashSet<&str>, HashSet<&str>) { let of = |b: &str| t.lines().filter_map(|l| { let mut w = l.split(' '); (w.next()? == b).then(|| w.next())? }).collect(); (of("pci"), of("usb")) }
/// One part of the computer: where it hangs, its number, its kind, and who drives it with Linux.
#[derive(Clone, Debug, PartialEq)] pub struct Part { pub usb: bool, pub id: String, pub class: u32, pub driver: String }
pub fn parts() -> Vec<Part> {
    let dirs = |d: &str| fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).collect::<Vec<_>>(); let hex = |p: std::path::PathBuf| text(p).trim_start_matches("0x").to_lowercase(); let who = |p: &Path| fs::read_link(p.join("driver")).ok().and_then(|l| Some(l.file_name()?.to_string_lossy().into_owned())).unwrap_or_default();
    let mut v: Vec<Part> = dirs("/sys/bus/pci/devices").iter().map(|p| Part { usb: false, id: format!("{}:{}", hex(p.join("vendor")), hex(p.join("device"))), class: u32::from_str_radix(&hex(p.join("class")), 16).unwrap_or(0) >> 8, driver: who(p) }).collect();
    for p in dirs("/sys/bus/usb/devices") { let n = p.file_name().unwrap_or_default().to_string_lossy().into_owned(); let Some((dev, _)) = n.split_once(':') else { continue }; let d = p.with_file_name(dev); v.push(Part { usb: true, id: format!("{}:{}", hex(d.join("idVendor")), hex(d.join("idProduct"))), class: u32::from_str_radix(&hex(p.join("bInterfaceClass")), 16).unwrap_or(0), driver: who(&p) }); } v
}
/// The first part that FreeTNU cannot do anything with, and what for it is. What Linux does not drive either does not count.
pub fn lacks(parts: &[Part], devices: &str) -> Option<(&'static str, String)> {
    let (pci, usb) = list(devices); parts.iter().filter(|p| !p.driver.is_empty()).find_map(|p| {
        let have = if p.usb { &usb } else { &pci }.contains(p.id.as_str()); let own = p.id.starts_with("1af4:"); let no = |k: &'static str| (!have && !own).then(|| (k, format!("{} {}", p.driver, p.id)));
        if p.usb { return match p.driver.as_str() { "hub" | "usb" | "usbfs" | "usbhid" | "usb-storage" | "uas" | "btusb" | "snd-usb-audio" | "uvcvideo" | "usblp" | "xpad" | "cdc_ether" | "cdc_ncm" | "cdc_subset" | "rndis_host" | "cdc_acm" | "cdc_mbim" | "qmi_wwan" | "cdc_wdm" => None, _ if p.class == 0xe0 || p.class == 8 || p.class == 3 || p.class == 1 || p.class == 14 => None, _ => no("usb") }; }
        match (p.class >> 8, p.class & 255) {
            // (those of AMD and NVIDIA have not been seen at work on a real card: who wants can try)
            (3, _) if p.id.starts_with("1002:") || p.id.starts_with("10de:") => Some(("graphics", format!("{} {}", p.driver, p.id))), (3, _) => no("graphics"),
            (2, 0x80) => no("wifi"), (2, _) => no("network"), (0x0d, _) => no("modem"), (4, 3) => None, (4, 1) => no("sound"), (4, _) => no("camera"),
            (1, 1 | 6 | 8) => None, (1, 4) if ["ahci", "vmd"].contains(&p.driver.as_str()) => None, (1, _) => no("disk"), _ => None,
        }
    })
}
/// Files that lie on something FreeTNU only reads, or not at all.
fn files(fstab: &str) -> Option<String> { fstab.lines().map(|l| l.split_whitespace().collect::<Vec<_>>()).find(|f| f.len() > 3 && !f[0].starts_with('#') && !f[3].split(',').any(|o| o == "noauto" || o == "ro") && !matches!(f[2], "ext4" | "ext3" | "ext2" | "vfat" | "msdos" | "exfat" | "tmpfs" | "swap" | "none" | "proc" | "auto" | "fuse" | "iso9660")).map(|f| format!("{} {}", f[1], f[2])) }
/// Modules that do not come with Linux: NVIDIA's own driver, those of VirtualBox and the like.
fn foreign(modules: &str) -> Option<String> { modules.lines().find(|l| l.rsplit_once(" (").is_some_and(|x| x.1.contains('O'))).map(|l| l.split(' ').next().unwrap_or("").to_string()) }
/// Why this computer stays with Linux: a word for people (Settings has it in their language), and what exactly.
pub fn suits(root: &Path) -> Result<(), (&'static str, String)> {
    if let Some(m) = foreign(&fs::read_to_string("/proc/modules").unwrap_or_default()) { return Err((if m.starts_with("nvidia") { "nvidia" } else { "module" }, m)); }
    let ram = text("/proc/meminfo").lines().find_map(|l| l.strip_prefix("MemTotal:")?.trim().split(' ').next()?.parse::<u64>().ok()).unwrap_or(0) >> 10; /* (the desktop takes 0.5 GB and the browser with a page 1.3 GB in all; there is no swap) */ if ram < 3000 { return Err(("memory", format!("{ram} MB"))); }
    if let Some(f) = files(&fs::read_to_string(root.join("etc/fstab")).unwrap_or_default()) { return Err(("files", f)); }
    if let Some(d) = crate::mounts().iter().find(|m| m.0.starts_with("/dev/mapper/") || m.0.starts_with("/dev/dm-") || m.0.starts_with("/dev/md")) { return Err(("files", d.1.clone())); }
    for (p, w) in [("var/lib/waydroid/images", "Waydroid"), ("var/lib/lxc", "LXC")] { if fs::read_dir(root.join(p)).is_ok_and(|mut d| d.next().is_some()) { return Err(("module", w.into())); } }
    if let Some(l) = lacks(&parts(), &fs::read_to_string(crate::base::home(root).join("devices")).unwrap_or_default()) { return Err(l); }
    // (a loader that cannot be told to start something once starts FreeTNU again after it got stuck: only for who wants that)
    if !tellable() { return Err(("loader", String::new())); } Ok(())
}

// ------------------------------------------------------------------ what works

/// What of the computer can be used at the moment, and how many there are of each.
pub fn kinds() -> BTreeMap<String, u32> {
    let names = |d: &str| fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect::<Vec<_>>(); let mut m = BTreeMap::new(); let mut add = |k: &str, n: usize| { if n > 0 { m.insert(k.to_string(), n as u32); } };
    add("graphics", names("/dev/dri").iter().filter(|n| n.starts_with("renderD")).count()); let nets: Vec<String> = names("/sys/class/net").into_iter().filter(|n| Path::new(&format!("/sys/class/net/{n}/device")).exists()).collect(); let wifi = |n: &String| ["wireless", "phy80211"].iter().any(|w| Path::new(&format!("/sys/class/net/{n}/{w}")).exists());
    add("wifi", nets.iter().filter(|n| wifi(n)).count()); add("network", nets.iter().filter(|n| !wifi(n)).count()); add("sound", names("/dev/snd").iter().filter(|n| n.starts_with("pcm") && n.ends_with('p')).count()); add("microphone", names("/dev/snd").iter().filter(|n| n.starts_with("pcm") && n.ends_with('c')).count());
    add("bluetooth", names("/sys/class/bluetooth").iter().filter(|n| n.starts_with("hci") && !n.contains(':')).count() + Path::new("/run/tnu-btd.ready").exists() as usize); add("battery", names("/sys/class/power_supply").iter().filter(|n| text(format!("/sys/class/power_supply/{n}/type")) == "Battery" && text(format!("/sys/class/power_supply/{n}/scope")) != "Device").count()); add("brightness", names("/sys/class/backlight").len());
    add("camera", names("/dev").iter().filter(|n| n.starts_with("video")).count()); add("touch", fs::read_to_string("/proc/bus/input/devices").unwrap_or_default().lines().filter(|l| l.strip_prefix("B: ABS=").is_some_and(|b| u64::from_str_radix(b.split_whitespace().next().unwrap_or("0"), 16).is_ok_and(|h| b.split_whitespace().count() > 0 && h >> 32 != 0))).count());
    add("disk", names("/sys/block").iter().filter(|n| ["sd", "nvme", "vd", "mmcblk"].iter().any(|k| n.starts_with(k))).count()); m
}
fn write(m: &BTreeMap<String, u32>) -> String { m.iter().map(|(k, n)| format!("{k} {n}\n")).collect() }
fn read(t: &str) -> BTreeMap<String, u32> { t.lines().filter_map(|l| { let (k, n) = l.split_once(' ')?; Some((k.to_string(), n.parse().ok()?)) }).collect() }
/// What was there with Linux and is not now. (How many there are may differ: sound has other numbers of channels.)
fn missing(before: &BTreeMap<String, u32>, now: &BTreeMap<String, u32>) -> Vec<String> { before.keys().filter(|k| !now.contains_key(*k)).cloned().collect() }

// ------------------------------------------------------------------ the trial

/// At the very start, as soon as the disk can be written.
pub fn begun() {
    let root = Path::new("/"); let Some(k) = id(root) else { return }; let (w, _) = state(root, &k);
    // (where there is only FreeTNU, a new version of it is not on trial against Linux: base::stuck looks after it)
    if runs() { if w != Word::Good { put(root, &k, if crate::base::only(root) { Word::Good } else { Word::Tries }, ""); } return; }
    match w {
        // (the loader has done what it was told, and here is Linux all the same: it got stuck before it could say anything)
        Word::Asked if !told() => put(root, &k, Word::Bad, "start"), Word::Tries => put(root, &k, Word::Bad, "stop"),
        // (it was good, and Linux runs: it got stuck, or somebody has chosen Linux in the loader, for this once)
        Word::Good if !told() && asked(root) >= MOST => put(root, &k, Word::Bad, "stop"),
        _ => {}
    }
}
/// The kernel was good, and has just got another system around it: that is on trial like the first.
pub fn anew(root: &Path) { if let Some(k) = id(root).filter(|k| state(root, k).0 == Word::Good) { put(root, &k, Word::Tries, ""); count(root, 0); } }
/// The system ends, and nobody has said whether it is good: one more time, and then no more.
pub fn ended() { let root = Path::new("/"); if let Some(k) = id(root).filter(|_| runs()) { let w = state(root, &k).0;
    // (somebody has just said that all is well, and switches off before that was written down)
    let w = if w == Word::Tries && Path::new(KEPT).exists() { put(root, &k, Word::Good, ""); Word::Good } else { w };
    // (somebody has said before that it is good, and it ends as it should: that is enough, also where no app was opened)
    if w == Word::Good && chosen(root) && !waits(root) { count(root, 0); again(root); }
    if w == Word::Tries { let n = asked(root) + 1; count(root, n); if n < 2 { put(root, &k, Word::Again, ""); } else { put(root, &k, Word::Bad, "quiet"); } } } }
/// Once all is up. With Linux: what there is, and whether FreeTNU is to be tried. With FreeTNU: whether it stays.
pub fn watch() -> i32 {
    let root = Path::new("/"); let Some(k) = id(root) else { return 0 }; if Path::new("/run/astra-live").exists() { return 0; }
    if !runs() { let n = ask(root, &k); away(root); crate::base::tidy(root); return n; }
    let there = || { while !Path::new(SEEN).exists() { std::thread::sleep(Duration::from_secs(2)); if Path::new("/run/astra-ends").exists() { return false; } } true };
    match state(root, &k).0 { Word::Good => { if !there() { return 0; } crate::base::stands(root); crate::base::tidy(root); if chosen(root) && !waits(root) { count(root, 0); again(root); } return 0; } Word::Tries => {} _ => return 0 } crate::boot::kernel();
    // (a card for Wi-Fi may need a while until its firmware is there)
    let t = Instant::now(); let had = read(&text(root.join(KEEPS).join("had"))); let mut lost; loop { lost = missing(&had, &kinds()); if lost.is_empty() || t.elapsed().as_secs() > 45 { break; } std::thread::sleep(Duration::from_secs(3)); }
    if !lost.is_empty() { put(root, &k, Word::Bad, &lost.join(" ")); return 0; }
    let _ = fs::write(ASKS, ""); while !Path::new(KEPT).exists() { std::thread::sleep(Duration::from_secs(1)); if Path::new("/run/astra-ends").exists() || state(root, &k).0 != Word::Tries { return 0; } }
    let _ = fs::remove_file(ASKS); put(root, &k, Word::Good, ""); count(root, 0); crate::base::tidy(root); if crate::base::full(root).as_deref() == Some("remove") && crate::base::of(root) == Some(crate::base::FREETNU) { match crate::base::alone(root) { Ok(()) => return 0, Err(e) => say(&format!("the base: {e}")) } } if chosen(root) && !waits(root) { again(root); } crate::boot::kernel()
}
/// Back on Debian for good, and the system of FreeTNU is not to be kept: it goes as soon as somebody has the desktop before them.
fn away(root: &Path) { use crate::base::*; if chosen(root) || of(root) != Some(DEBIAN) || full(root).as_deref() != Some("remove") || next(root).is_some() { return; } while !Path::new(SEEN).exists() { std::thread::sleep(Duration::from_secs(2)); if Path::new("/run/astra-ends").exists() { return; } } if !chosen(root) { crate::base::forget(root); let _ = set_full(root, None); let _ = crate::boot::kernel(); } }
/// With Linux, on a system that is up: remembers what works, and has FreeTNU started the next time if it may be.
pub fn ask(root: &Path, k: &str) -> i32 {
    let (w, _) = state(root, k); let d = root.join(KEEPS); let _ = fs::create_dir_all(&d); let _ = fs::write(d.join("had"), write(&kinds())); let fit = suits(root); let _ = fs::write(d.join("suits"), match &fit { Ok(()) => "yes\n".into(), Err((a, b)) => format!("{a}\n{b}\n") });
    if waits(root) || !matches!(w, Word::New | Word::Again | Word::Good) || !chosen(root) { return 0; }
    if w == Word::Good { again(root); return 0; } tries(root, k)
}
/// An update has brought another kernel while FreeTNU runs: that is on trial like the first.
pub fn renewed(root: &Path, k: &str) -> i32 { if !waits(root) && chosen(root) && matches!(state(root, k).0, Word::New | Word::Again) { tries(root, k) } else { 0 } }
/// The small first system, which belongs to Linux, has something to do at the next start.
pub fn stands_back(root: &Path) { if (waits(root) || !chosen(root)) && told() { forget(); if let Some(k) = id(root).filter(|k| state(root, k).0 == Word::Asked) { put(root, &k, Word::New, ""); } } }
fn tries(root: &Path, k: &str) -> i32 {
    if once() { put(root, k, Word::Asked, ""); return 0; }
    // (no such loader: the choice is shown for some seconds, until it is known that it works)
    put(root, k, Word::Asked, MENU); match crate::boot::lay(root) { Ok(()) => 0, Err(e) => { say(&e); put(root, k, Word::New, ""); 1 } }
}
/// What somebody has chosen in the first setup or in Settings: linux or freetnu. (auto: what 27.2 called it when nobody had.)
pub fn want(what: &str) -> i32 {
    let root = Path::new("/"); let Some(k) = id(root) else { eprintln!("there is only one kernel here"); return 1 }; let d = root.join(KEEPS); let _ = fs::create_dir_all(&d); let r = match what { "linux" | "freetnu" => fs::write(d.join("want"), format!("{what}\n")), "auto" => { let _ = fs::remove_file(d.join("want")); Ok(()) } _ => { eprintln!("linux or freetnu"); return 2 } };
    if let Err(e) = r { eprintln!("{e}"); return 1; } count(root, 0); if what == "freetnu" && runs() && state(root, &k).0 == Word::Tries { return said(true); } if what != "freetnu" { forget(); if state(root, &k).0 == Word::Asked { put(root, &k, Word::New, ""); } } else if state(root, &k).0 == Word::Good { again(root); } else if !runs() { put(root, &k, Word::New, ""); ask(root, &k); } crate::boot::kernel()
}
/// Somebody has looked, with FreeTNU on trial: it stays, or Linux comes back.
pub fn said(stays: bool) -> i32 {
    let root = Path::new("/"); let Some(k) = id(root) else { return 1 }; if stays { return if runs() && fs::write(KEPT, "").is_ok() { 0 } else { 1 }; }
    put(root, &k, Word::Bad, "asked"); let _ = fs::write(root.join(KEEPS).join("want"), "linux\n"); let _ = fs::remove_file(ASKS); forget(); crate::boot::kernel()
}
/// For Settings: lines of `key value`.
pub fn tell() -> String { let root = Path::new("/"); let Some(k) = id(root) else { return "runs linux\n".into() }; let (w, why) = state(root, &k); let s = text(root.join(KEEPS).join("suits")).replace('\n', " "); format!("runs {}\nversion {k}\nstate {}\nwhy {why}\nwant {}\nsuits {s}\nasks {}\n", if runs() { "freetnu" } else { "linux" }, w.name(), if chosen(root) { "freetnu" } else { "linux" }, if Path::new(ASKS).exists() { "yes" } else { "" }) }

#[cfg(test)]
mod tests {
    use super::*;
    fn p(usb: bool, id: &str, class: u32, driver: &str) -> Part { Part { usb, id: id.into(), class, driver: driver.into() } }
    const D: &str = "pci 8086:15fa if_em\npci 8086:46a6 i915\npci 8086:51f0 iwlwifi\nusb 0bda:8153 if_ure\n";
    #[test] fn a_computer_it_knows() { let v = [p(false, "8086:46a6", 0x300, "i915"), p(false, "8086:15fa", 0x200, "e1000e"), p(false, "8086:51f0", 0x280, "iwlwifi"), p(false, "144d:a80a", 0x108, "nvme"), p(false, "8086:51c8", 0x403, "snd_hda_intel"), p(false, "8086:51a3", 0xc05, "i801_smbus"), p(true, "8087:0033", 0xe0, "btusb"), p(true, "0bda:8153", 0xff, "r8152")]; assert_eq!(lacks(&v, D), None); }
    #[test] fn parts_it_does_not_know() {
        assert_eq!(lacks(&[p(false, "14c3:7999", 0x280, "mt7999e")], D), Some(("wifi", "mt7999e 14c3:7999".into()))); assert_eq!(lacks(&[p(false, "14c3:7999", 0x280, "")], D), None); assert_eq!(lacks(&[p(false, "1002:73df", 0x300, "amdgpu")], "pci 1002:73df amdgpu\n").unwrap().0, "graphics");
        assert_eq!(lacks(&[p(true, "1234:5678", 0xff, "dvb_usb")], D).unwrap().0, "usb"); assert_eq!(lacks(&[p(false, "1000:0072", 0x107, "mpt3sas")], D).unwrap().0, "disk"); assert_eq!(lacks(&[p(false, "1af4:1041", 0x200, "virtio-pci")], D), None);
    }
    #[test] fn modules_of_others() { assert_eq!(foreign("nvidia_drm 1 2 - Live 0x0 (OE)\n").as_deref(), Some("nvidia_drm")); assert_eq!(foreign("ext4 1 1 - Live 0x0\nvboxdrv 1 0 - Live 0x0 (O)\n").as_deref(), Some("vboxdrv")); assert_eq!(foreign("x 1 1 - Live 0x0 (E)\n"), None); }
    #[test] fn where_files_lie() { assert_eq!(files("PARTUUID=a / ext4 defaults 0 1\nUUID=b /boot/efi vfat noauto 0 2\n"), None); assert_eq!(files("UUID=b /data btrfs defaults 0 2\n").as_deref(), Some("/data btrfs")); assert_eq!(files("# UUID=b /data btrfs defaults 0 2\nUUID=c /w ntfs3 ro 0 0\n"), None); }
    #[test] fn what_is_remembered() {
        let r = std::env::temp_dir().join(format!("astra-other-{}", std::process::id())); let _ = fs::remove_dir_all(&r); assert_eq!(state(&r, "1").0, Word::New); put(&r, "1", Word::Bad, "wifi sound"); assert_eq!(state(&r, "1"), (Word::Bad, "wifi sound".into())); assert_eq!(state(&r, "2").0, Word::New);
        let a = read("sound 2\nwifi 1\n"); assert_eq!(missing(&a, &read("sound 1\n")), ["wifi"]); assert!(missing(&a, &read(&write(&a))).is_empty()); let _ = fs::remove_dir_all(&r);
    }
    #[test] fn a_choice_for_some_seconds() { let c = shown("timeout: 0\ninterface_branding:\nterm_foreground: 000000\n"); assert!(c.starts_with("timeout: 5\ndefault_entry: 2\ninterface_branding: astraOS\nterm_foreground: aaaaaa")); }
}
