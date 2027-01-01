//! The drivers: the page of the first start on which they are chosen, and a word
//! about them later, when what was chosen is there.
use crate::board::*;
use crate::lang::{t, tf};
use crate::pane::Acts;
use crate::setup::S;
use serde_json::{json, Value};
use ui::*;

/// The driver of the card itself, instead of a package.
pub const CARD: &str = "card:";
const AGAIN: f64 = 30.0;

/// What is offered for a part, as it is remembered: the name of a package or of a driver.
fn offer(p: &Value) -> Option<String> { let c = &p["can"]; c["pack"].as_str().map(String::from).or_else(|| c["card"].as_str().map(|n| format!("{CARD}{n}"))) }
fn sign(k: &str) -> &'static str { match k { "graphics" => "graphics-card.fill", "wifi" => "wifi-high.bold", "ethernet" => "network.bold", "sound" => "speaker-high.fill", _ => "cpu.fill" } }
fn state(k: &str) -> &'static str { match k { "good" => "Works", "basic" => "Works, without 3D acceleration", "idle" => "Not in use: the screen belongs to the other graphics card", "failed" => "The driver did not start", _ => "There is no driver for it yet" } }
/// (the number and its unit stay on one line)
fn size(n: f64) -> String { crate::control::size(n).replace(' ', "\u{a0}") }
/// What a driver is, what it costs, and what one agrees to.
fn about(c: &Value) -> String {
    let what = if c["best"] == true { t("NVIDIA's own driver, for games and 3D. By turning it on you accept the NVIDIA Software License.") } else { t("The last start showed no picture, so this driver was left out. Turn it on to try it once more. If the screen stays dark, turn the computer off and on again.") };
    match c["size"].as_f64() { Some(n) if n > 0.0 => format!("{what} {}", tf("Download: {}", &size(n))), _ => what }
}
/// While trying things out (ASTRA_DEMO_DRIVERS: what astrad would say).
pub fn demo_root(d: &str) -> Option<Value> { match d { "drivers" => Some(demo()), "drivers.state" => Some(demo()["work"].clone()), "kernel" => Some(serde_json::json!({ "runs": "linux", "version": "1.0.0", "state": "asked", "why": "", "want": "linux", "suits": "yes", "base": "debian", "other": "none", "next": "none", "full": "no" })), "base.state" => Some(std::env::var("ASTRA_BASE").ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)), "base.look" => Some(serde_json::json!({ "to": "freetnu", "here": false, "version": "27.3", "size": 640_000_000, "need": 3_900_000_000u64, "free": 90_000_000_000u64, "lost": ["krita", "gparted"] })), _ => None } }
pub fn demo() -> Value {
    std::env::var("ASTRA_DEMO_DRIVERS").ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| json!({ "parts": [{ "kind": "graphics", "name": "Intel Graphics (Tiger Lake)", "id": "8086:9a49", "state": "good" }, { "kind": "graphics", "name": "NVIDIA GeForce RTX 3050", "id": "10de:25a2", "state": "idle", "can": { "pack": "nvidia-driver", "on": false, "best": true, "size": 521000000 } }, { "kind": "wifi", "name": "Intel Wi-Fi", "id": "8086:a0f0", "state": "good" }, { "kind": "ethernet", "name": "Realtek Ethernet", "id": "10ec:8168", "state": "good" }, { "kind": "sound", "name": "Intel Audio", "id": "8086:a0c8", "state": "good" }],
        "more": [{ "pack": "printing", "name": "Printers and Scanners", "about": "Finds printers and scanners on USB and in the network and sets them up.", "size": 36000000, "on": false }], "work": { "left": [], "failed": {}, "done": [] } }))
}

impl Board {
    pub fn drivers_ask(&self) { let tx = self.host.tx.clone(); let demo = self.host.demo; self.host.job(move || { let r = if demo { Ok(self::demo()) } else { crate::host::root("drivers", Value::Null) }; let _ = tx.send((0, 26, r)); crate::wake(); }); }
    pub fn drivers_say(&mut self, r: Result<Value, String>) {
        let Some(s) = &mut self.setup else { return }; let v = r.unwrap_or_default(); s.pick = v["parts"].as_array().into_iter().flatten().filter(|p| p["can"]["on"] == true).filter_map(offer).chain(v["more"].as_array().into_iter().flatten().filter(|p| p["on"] == true).filter_map(|p| p["pack"].as_str().map(String::from))).collect(); s.drv = Some(v); self.stale = true;
    }
    /// The page: first what can be chosen, then what is there anyway.
    pub fn drivers_page(&self, a: &mut Acts) -> View {
        let Some(s) = &self.setup else { return space(0.0) }; let Some(v) = &s.drv else { return column().gap(14.0).align(Side::Center).spread(Spread::Center).fill().add(ring(None, 40.0)).add(text(t("Looking at the parts of this computer…"), 14.0).col(Tone::Text2)) };
        let all = |k: &str| v[k].as_array().cloned().unwrap_or_default(); let mut pick = |id: String| { let on = s.pick.contains(&id); toggle(on, a.on(Msg::Set(S::Driver(id, !on)))) }; let title = |x: &str| text(t(x), 12.5).weight(600).col(Tone::Text2).pad4(12.0, 0.0, 0.0, 0.0); let str = |v: &Value| v.as_str().unwrap_or("").to_string();
        let one = |sym: &'static str, name: String, sub: String, badge_: bool, right: View| row().gap(12.0).pad2(13.0, 9.0).min_h(46.0).fill_w().add(symbol(sym, 21.0).col(Tone::Text2)).add(column().gap(2.0).fill_w().add(row().gap(8.0).add(text(name, 13.5).weight(500).lines(1)).kids(badge_.then(|| badge(&t("Recommended"))))).add(text(sub, 12.0).lead(1.35).col(Tone::Text2).fill_w())).add(right);
        let mut can: Vec<View> = all("parts").iter().filter_map(|p| { let id = offer(p)?; Some(one("graphics-card.fill", str(&p["name"]), about(&p["can"]), p["can"]["best"] == true, pick(id))) }).collect();
        can.extend(all("more").iter().map(|p| one("printer.fill", t(&str(&p["name"])), format!("{} {}", t(&str(&p["about"])), tf("Download: {}", &size(p["size"].as_f64().unwrap_or(0.0)))), false, pick(str(&p["pack"])))));
        let there: Vec<View> = all("parts").iter().map(|p| { let k = p["state"].as_str().unwrap_or(""); one(sign(p["kind"].as_str().unwrap_or("")), str(&p["name"]), t(state(k)), false, match k { "good" => symbol("check-circle.fill", 19.0).col(gfx::hex(0x30d158)), "basic" | "idle" => symbol("minus-circle.fill", 19.0).col(Tone::Text3), _ => symbol("warning-circle.fill", 19.0).col(Tone::Orange) }) }).collect();
        let mut c = column().gap(8.0).align(Side::Fill).fill_w(); if !can.is_empty() { c = c.add(title("Choose what to install")).add(group(can)).add(text(t("Downloads continue while you finish the setup. Graphics drivers start after a restart."), 12.0).col(Tone::Text2).pad4(12.0, 0.0, 12.0, 8.0)); }
        if !there.is_empty() { c = c.add(title("Found in this computer")).add(group(there)); } scroll(c).fill()
    }
    /// What was chosen goes to astrad, which fetches it in the background.
    pub fn drivers_go(&mut self) {
        let Some(s) = &mut self.setup else { return }; let Some(v) = &mut s.drv else { return }; let w = wanted(v, &s.pick); if !w.is_null() { v["sent"] = true.into(); }
        // (it has been offered here: not again as a note)
        if v["parts"].as_array().is_some_and(|l| l.iter().any(|p| p["can"]["best"] == true)) && !self.conf.told.iter().any(|x| x == "nvidia") { self.conf.told.push("nvidia".into()); }
        if self.host.demo || w.is_null() { return; } self.host.job(move || { let _ = crate::host::root("drivers.want", w); });
    }
    /// From time to time while something is fetched: how is it?
    pub fn drivers_watch(&mut self) { if self.now < self.chores.drivers { return; } self.chores.drivers = f64::MAX; let tx = self.host.tx.clone(); self.host.job(move || { let r = crate::host::root("drivers.state", Value::Null); let _ = tx.send((0, 27, r)); crate::wake(); }); }
    pub fn drivers_are(&mut self, v: Value) {
        self.base_is(&v["base"]);
        let n = |k: &str| v[k].as_array().map_or(0, |l| l.len()); if n("left") > 0 { self.chores.drivers = self.now + AGAIN; return; } let bad = v["failed"].as_object().is_some_and(|o| !o.is_empty()); let fresh = v["restart"] == true; if n("done") == 0 && !bad && !fresh { return; }
        if fresh { self.offer("graphics-card.fill", &t("The driver is ready"), &t("Restart the computer to use it."), &t("Restart"), crate::chores::READY); } else if n("done") > 0 { self.notify_own("check-circle.fill", &t("What you chose is installed"), &t("Printers and scanners set themselves up when you connect them.")); }
        if bad { self.offer("warning-circle.fill", &t("Not everything could be installed"), &t("Check the internet connection and try again in Settings › General › Drivers."), &t("Show"), crate::chores::FAULT); } if !self.host.demo { self.host.job(|| { let _ = crate::host::root("drivers.seen", Value::Null); }); }
    }
}
impl Board {
    /// The other base is being fetched (astrad/src/base.rs): told once, when it is ready or cannot be had.
    fn base_is(&mut self, b: &Value) {
        let s = b["state"].as_str().unwrap_or(""); if s == "waits" { self.chores.drivers = self.now + AGAIN; } if s.is_empty() || s == "waits" || self.chores.base == s { return; } self.chores.base = s.into(); let n = if b["to"] == "freetnu" { "FreeTNU" } else { "Debian" };
        if s == "ready" { self.offer("stack.fill", &tf("{} is ready", n), &t("Restart the computer to change to it. Your files, apps and settings stay."), &t("Restart"), crate::chores::READY); } else { self.offer("warning-circle.fill", &tf("{} could not be downloaded", n), &t("Check the internet connection and try again in Settings › General › Base System."), &t("Show"), crate::chores::KERNEL); }
    }
}
/// What has to be done for these to be there: nothing where all is as it was.
fn wanted(v: &Value, pick: &[String]) -> Value {
    let has = |x: &Value| pick.iter().any(|p| Some(p.as_str()) == x.as_str()); let l = |k: &str| v[k].as_array().into_iter().flatten();
    let packs: Vec<Value> = l("parts").map(|p| &p["can"]).chain(l("more")).filter(|c| c["on"] != true && has(&c["pack"])).map(|c| c["pack"].clone()).collect();
    let card = l("parts").map(|p| &p["can"]).find(|c| c["card"].is_string()).and_then(|c| { let on = pick.iter().any(|p| p.strip_prefix(CARD) == c["card"].as_str()); (v["sent"] == true || Some(on) != c["on"].as_bool()).then_some(on) });
    // (whoever goes back and changes their mind: the new list replaces the old one)
    if packs.is_empty() && card.is_none() && v["work"]["left"].as_array().is_none_or(|l| l.is_empty()) && v["sent"] != true { return Value::Null; } json!({ "packs": packs, "card": card })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn only_what_changes_is_asked_for() {
        let v = demo(); assert_eq!(wanted(&v, &[]), Value::Null); assert_eq!(wanted(&v, &["nvidia-driver".into(), "printing".into()]), json!({ "packs": ["nvidia-driver", "printing"], "card": null }));
        let v = json!({ "parts": [{ "can": { "card": "amdgpu", "on": false } }], "more": [{ "pack": "printing", "on": true }] }); assert_eq!(wanted(&v, &["printing".into()]), Value::Null); assert_eq!(wanted(&v, &["card:amdgpu".into(), "printing".into()]), json!({ "packs": [], "card": true }));
        // back again, and everything off
        let mut v = v; v["sent"] = true.into(); assert_eq!(wanted(&v, &[]), json!({ "packs": [], "card": false }));
    }
}
