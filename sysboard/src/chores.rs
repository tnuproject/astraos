//! Small things the desktop does by itself, some time after it has started:
//! it looks for updates, and tells once about a driver that is worth having.
use crate::{board::Board, lang::{t, tf}};
use serde_json::{json, Value};

const FIRST: f64 = 40.0;
const AGAIN: f64 = 6.0 * 3600.0;
/// What the buttons of our own notes do.
pub const UPDATE: u32 = 0x7a01;
pub const DRIVER: u32 = 0x7a02;
pub const READY: u32 = 0x7a03;
pub const FAULT: u32 = 0x7a04;
pub const KEEP: u32 = 0x7a05;
pub const BACK: u32 = 0x7a06;
pub const KERNEL: u32 = 0x7a07;
/// (and this, and more: the announcements)
pub const WORD: u32 = 0x7b00;
#[derive(Default)]
pub struct Chores { next: f64, /// when to ask for the drivers that are being fetched
    pub drivers: f64, /// when to ask (again) whether FreeTNU stays
    kernel: f64, asked: f64, told: String, /// what was told of a change of the base
    pub base: String }

/// Is there a graphics card that NVIDIA's own driver is for (since the GTX 750)?
fn card() -> bool { std::fs::read_dir("/sys/bus/pci/devices").into_iter().flatten().flatten().any(|e| { let g = |k: &str| std::fs::read_to_string(e.path().join(k)).unwrap_or_default(); g("class").starts_with("0x03") && g("vendor").trim() == "0x10de" && u32::from_str_radix(g("device").trim().trim_start_matches("0x"), 16).is_ok_and(|d| d >= 0x1340) }) }
impl Board {
    pub fn chores(&mut self) {
        if self.host.demo || self.setup.is_some() || !self.conf.done || std::path::Path::new("/run/astra-live").exists() { return; } if self.chores.next == 0.0 { self.chores.next = self.now + FIRST; self.chores.drivers = self.now + FIRST; let tx = self.host.tx.clone(); self.host.job(move || { if let Ok(v) = crate::host::root("sleep.word", Value::Null) { if v.is_string() { let _ = tx.send((0, 30, Ok(v))); crate::wake(); } } let r = crate::host::root("kernel", Value::Null); let _ = tx.send((0, 34, r)); crate::wake(); }); } self.drivers_watch(); self.kernel_asks(); if self.now < self.chores.next { return; } self.chores.next = self.now + AGAIN;
        if self.conf.updates_wait > 0.0 && !self.updates_wait() { self.conf.updates_wait = 0.0; self.conf.save(); }
        if self.conf.updates_auto && !self.updates_wait() { let tx = self.host.tx.clone(); self.host.job(move || { let r = crate::host::root("update.look", Value::Null); let _ = tx.send((0, 10, r)); crate::wake(); }); }
        if cfg!(target_arch = "x86_64") && !self.conf.told.iter().any(|x| x == "nvidia") && card() && !std::path::Path::new("/var/lib/astra/nvidia-driver").exists() { self.conf.told.push("nvidia".into()); self.conf.save(); self.offer("graphics-card.fill", &t("This computer has an NVIDIA graphics card"), &t("Install the NVIDIA driver for better gaming performance."), &t("Show"), DRIVER); }
    }
    /// FreeTNU runs on trial and has every part (crates/init/src/other.rs). Whether the picture is as it was only a person
    /// can say, after a minute with it; without an answer Linux comes back.
    fn kernel_asks(&mut self) {
        if self.now < self.chores.kernel.max(60.0) || self.lock.on { return; } self.chores.kernel = self.now + 2.0; let old = self.notes.list.iter().find(|e| e.app == "astra" && e.n.id == KEEP).map(|e| e.id);
        if !std::path::Path::new("/run/astra/asks").exists() { if let Some(i) = old { self.notes.close(i); self.stale = true; } return; }
        // (it stays until it is answered; put away, it comes back after five minutes)
        if old.is_some_and(|i| self.notes.toasts.iter().any(|t| t.id == i && t.pane.shown)) || self.chores.asked > 0.0 && self.now < self.chores.asked + 300.0 { return; } self.chores.asked = self.now; let b = |t: String, on: bool, act: u32| ui::Item { title: t, on, act, ..Default::default() };
        self.add_note(None, "astra", wire::Note { id: KEEP, title: t("Does everything look right?"), text: t("This computer now runs on FreeTNU, astraOS' own kernel. Keep it if picture, sound and apps are as before."), symbol: "cpu.fill".into(), buttons: vec![b(t("Back to Debian"), false, BACK), b(t("Keep"), true, KEEP)], tap: KERNEL, ..Default::default() });
        let (id, th, w) = (self.notes.list[0].id, self.theme, self.w); self.notes.sticky(id, th, w);
    }
    /// FreeTNU was chosen (in the setup, whose notes end with it) and is tried with the next start: that is offered.
    pub fn core_waits(&mut self, v: &Value) { if v["runs"] == "linux" && v["want"] == "freetnu" && v["state"] == "asked" { self.offer("cpu.fill", &t("Restart to use FreeTNU"), &t("It is tried first. If it does not start, Debian comes back by itself."), &t("Restart"), READY); } }
    fn kernel_said(&mut self, stays: bool) { let tx = self.host.tx.clone(); self.host.job(move || { let r = crate::host::root(if stays { "kernel.keep" } else { "kernel.back" }, Value::Null); let _ = tx.send((0, if stays { 31 } else { 32 }, r)); crate::wake(); }); }
    /// It did not wake up the last time (astrad/src/sleep.rs).
    pub fn sleep_said(&mut self, v: Value) { self.notify_own("moon.fill", &t("This computer did not wake up"), &t(if v == "none" { "From now on only its screen turns off instead of sleeping." } else { "From now on it sleeps in another way." })); }
    /// Has somebody said that updates have to wait?
    fn updates_wait(&self) -> bool { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).is_ok_and(|n| n.as_secs_f64() < self.conf.updates_wait) }
    pub fn offer(&mut self, symbol: &str, title: &str, text: &str, yes: &str, act: u32) { let b = |t: &str, on: bool, act: u32| ui::Item { title: t.into(), on, act, ..Default::default() }; self.add_note(None, "astra", wire::Note { id: act, title: title.into(), text: text.into(), symbol: symbol.into(), buttons: vec![b(&t("Later"), false, 1), b(yes, true, act)], tap: act, ..Default::default() }); }
    /// What the server of the updates has said.
    pub fn update_is(&mut self, v: Value) { let new = v["version"].as_str().unwrap_or("").to_string(); if self.updates_wait() || new.is_empty() || v["error"].is_string() || v["ready"].is_string() || self.chores.told == new { return; }
        // (it may have been installed meanwhile)
        if std::fs::read_to_string("/etc/os-release").is_ok_and(|t| t.lines().any(|l| l.strip_prefix("VERSION_ID=").is_some_and(|v| v.trim_matches('"') == new))) { self.chores.told = new; return; } self.chores.told = new.clone(); self.offer("arrows-clockwise.fill", &tf("astraOS {} is ready", &new), &t("This takes a few minutes. You can keep working."), &t("Show"), UPDATE); }
    /// A button of one of our own notes. true: that was one of these.
    pub fn chore_do(&mut self, a: u32) -> bool { match a { UPDATE => self.start_with("settings", "page:update"), DRIVER => self.start_with("market", "pack:nvidia"), READY => { self.special("ask_power", &"restart".into()); } FAULT => self.start_with("settings", "page:drivers"), KEEP => self.kernel_said(true), BACK => self.kernel_said(false), KERNEL => self.start_with("settings", "page:kernel"), a if a > WORD && (a - WORD) as usize <= self.link.ways.len() => { let u = self.link.ways[(a - WORD) as usize - 1].clone(); if !u.is_empty() { self.start_with("browser", &u); } } _ => return false } true }
    #[allow(dead_code)] pub fn chore_test(&mut self) { self.update_is(json!({ "version": "27.1" })); }
}
