//! What the user has chosen. One file, `~/.config/astra/settings.json`.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Shade { Light, #[default] Dark, Auto }
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Conf {
    pub shade: Shade, pub accent: String, /// own, dark, clear or tint
    pub icons: String, /// pictures that somebody gave to apps; "glass" or "blur"; the letters of everything ("": as it was made)
    pub app_icons: std::collections::BTreeMap<String, String>, pub glass: String, pub letters: String, pub wallpaper: String, pub solid: bool, pub calm: bool, pub speed: f32, /// how soft everything is: ASTRA Bubble Motion
    pub bubbles: f32, pub scale: f32,
    pub dock: Vec<String>, pub dock_size: f32, pub dock_zoom: f32, pub dock_hide: bool, /// it makes room only for a window that would lie on it; numbers of what is new on the icons
    /// where the dock is: "bottom", "left" or "right"
    pub dock_side: String, pub dock_smart: bool, /// one app at a time, the others small at the side
    pub aside: bool, pub badges: bool, /// the bar at the top goes away too; it is glass or clear
    pub bar_hide: bool, pub bar_look: String, /// how a window goes into the dock: flow or zoom
    pub dock_way: String, /// apps that open by themselves after signing in
    pub login: Vec<String>, pub widgets: Vec<String>, pub bar_percent: bool,
    pub lang: String, pub region: String, pub zone: String, pub keys: String, /// all keyboards that were chosen; `keys` is the one that writes now
    pub layouts: Vec<String>, pub h24: bool, pub city: String, pub place: [f64; 2],
    /// the resolution ("2560x1440@120"); nothing: the best that the screen has, whichever is connected
    pub mode: String, /// several screens: nothing is one large desktop, "mirror", "outer" or "inner"; which is the first; where each of the others lies (left, right, above, below) and what it is set to
    pub screens: String, pub screen_main: String, pub screen_lay: std::collections::BTreeMap<String, String>, pub screen_modes: std::collections::BTreeMap<String, String>, /// the colours of each screen that somebody changed
    pub screen_tint: std::collections::BTreeMap<String, Tint>,
    /// more light on a screen that has HDR, and how bright the white of windows is there
    pub hdr: bool, pub hdr_white: f32, pub focus: bool, pub night: bool, pub night_warm: f32, pub sound_ui: bool, pub natural: bool, pub tap_click: bool, pub right_corner: bool, pub mouse_speed: f32, pub mouse_flat: bool, /// a program of others ends when its last window is closed
    pub close_ends: bool, /// how the pointer looks: a style of ours or "theme:NAME", and a colour of one's own
    pub cursor: String, pub cursor_color: String, /// the screen goes dark after so many seconds, and the computer sleeps (0: never)
    pub screen_battery: u32, pub screen_plugged: u32, pub sleep_battery: u32, pub sleep_plugged: u32, /// the password, so many seconds after that (-1: never)
    /// a finger on the reader unlocks as well
    pub finger: bool,
    pub lock_wait: i32, /// sleep, screen or none
    pub lid_battery: String, pub lid_plugged: String, /// ask, sleep, screen or off
    pub power_key: String, /// flow, photos or nothing
    pub saver: String, pub saver_after: u32,
    pub miria: bool, pub miria_model: String, pub miria_voice: bool, pub miria_web: bool, pub dictation: bool, pub search: String, /// websites may ask the browser where the computer is (nothing of ours does)
    pub location: bool,
    /// who sees this computer in PetalDrop: always, open (while the app is) or never
    pub petal: String, /// the own phone may be the mouse of this computer without asking each time
    pub hand: bool, /// what is copied here can be pasted on the other devices, and the other way
    pub clip_share: bool, pub developer: bool, pub updates_auto: bool, /// no word about updates until then (seconds since 1970)
    pub updates_wait: f64, pub done: bool, /// the picture of the astraID that the account has (its sum)
    pub face: String, /// what was said once and need not be said again
    pub told: Vec<String>, pub quiet_apps: Vec<String>, pub launched: Vec<String>, pub corners: [String; 4], /// emoji and signs used lately
    pub signs: Vec<String>, /// what lies on the desktop is shown; its order (none, name, kind, date, size); in piles by its kind
    /// widgets that were put somewhere by hand: how far from the left and from the bar; files on the desktop without rows
    pub widget_at: std::collections::BTreeMap<String, [f32; 2]>, pub desk_free: bool,
    pub desk_icons: bool, pub desk_sort: String, pub desk_piles: bool, /// which app opens a kind of file, where the user has chosen another
    pub openers: std::collections::BTreeMap<String, String>, /// the screen comes closer with Super and the wheel; how large the pointer is; it grows while it is shaken
    pub zoom: bool, pub pointer: f32, pub shake: bool, /// other colours (gray, red, green, blue, invert, strong) and how much of them
    pub filter: String, pub filter_how: f32, /// Shift, Ctrl, Alt and Super one after the other; messages light up the screen
    pub sticky: bool, pub flash: bool, /// louder than what the sound card calls full: up to 150 %
    pub loud: bool, /// how long each app is in front is counted; minutes a day for some
    pub usage: bool, pub limits: std::collections::BTreeMap<String, u32>, /// what is written out while one writes; two spaces are a full stop; capital letters
    /// the voice too, when the screen is recorded
    pub film_mic: bool, pub swaps: Vec<(String, String)>, pub dots: bool, pub caps: bool,
    /// the letters of the clock on the lock (`gfx::CLOCKS`), and how heavy each of them is
    pub lock_font: String, pub lock_weights: std::collections::BTreeMap<String, u16>,
    /// "Do not disturb" by the clock: from and to (minutes of the day), on which days; it was turned on so, or it ends then
    pub quiet_plan: bool, pub quiet_from: u32, pub quiet_to: u32, pub quiet_days: [bool; 7], pub quiet_auto: bool, pub quiet_until: f64, /// these may disturb even then
    pub loud_apps: Vec<String>,
}
impl Default for Conf {
    fn default() -> Conf {
        let s = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        Conf { shade: Shade::Dark, accent: "#ff0084".into(), icons: "own".into(), app_icons: Default::default(), glass: "glass".into(), letters: String::new(), wallpaper: "wallpaper".into(), solid: false, calm: false, speed: 1.0, bubbles: 1.0, scale: 0.0,
            dock: s(&["files", "browser", "mail", "mechat", "photos", "music", "calendar", "notes", "weather", "market", "settings"]), dock_size: 56.0, dock_zoom: 0.55, dock_hide: false, dock_side: "bottom".into(), dock_smart: false, aside: false, badges: true, bar_hide: false, bar_look: "glass".into(), dock_way: "flow".into(), login: vec![], widgets: s(&["weather-small", "calendar"]), bar_percent: false,
            lang: "en".into(), region: "US".into(), zone: "America/New_York".into(), keys: "us".into(), layouts: vec![], h24: false, city: "New York".into(), place: [40.71, -74.01],
            mode: String::new(), screens: String::new(), screen_main: String::new(), screen_lay: Default::default(), screen_modes: Default::default(), screen_tint: Default::default(), hdr: false, hdr_white: crate::hdr::WHITE, focus: false, night: false, night_warm: 0.5, sound_ui: true, natural: true, tap_click: true, right_corner: true, mouse_speed: 0.5, mouse_flat: false, close_ends: true, cursor: String::new(), cursor_color: String::new(), screen_battery: 300, screen_plugged: 600, sleep_battery: 900, sleep_plugged: 0, finger: true, lock_wait: 0, lid_battery: "sleep".into(), lid_plugged: "sleep".into(), power_key: "ask".into(), saver: "flow".into(), saver_after: 300,
            miria: true, miria_model: "medium".into(), miria_voice: true, miria_web: true, location: true, dictation: true, search: "https://www.google.com/search?q=".into(),
            petal: "always".into(), hand: false, clip_share: false, developer: false, updates_auto: true, updates_wait: 0.0, done: false, face: String::new(), told: vec![], quiet_apps: vec![], launched: vec![], corners: Default::default(), signs: vec![], widget_at: Default::default(), desk_free: false, desk_icons: true, desk_sort: "none".into(), desk_piles: false, openers: Default::default(),
            zoom: true, pointer: 1.0, shake: true, filter: String::new(), filter_how: 1.0, sticky: false, flash: false, loud: false, usage: true, limits: Default::default(),
            lock_font: "Poppins".into(), lock_weights: Default::default(), film_mic: false, swaps: [("(c)", "©"), ("(r)", "®"), ("(tm)", "™"), ("...", "…"), ("->", "→")].map(|(a, b)| (a.into(), b.into())).to_vec(), dots: true, caps: false, quiet_plan: false, quiet_from: 22 * 60, quiet_to: 7 * 60, quiet_days: [true; 7], quiet_auto: false, quiet_until: 0.0, loud_apps: vec![], }
    }
}
pub fn home() -> PathBuf { std::env::var_os("HOME").map_or("/tmp".into(), PathBuf::from) }
/// Where the user keeps pictures.
pub fn pictures() -> PathBuf { std::fs::read_to_string(home().join(".config/user-dirs.dirs")).ok().and_then(|t| t.lines().find_map(|l| l.trim().strip_prefix("XDG_PICTURES_DIR=").map(|v| v.trim_matches('"').replace("$HOME", &home().to_string_lossy())))).map_or_else(|| home().join("Pictures"), PathBuf::from) }
pub fn videos() -> PathBuf { std::fs::read_to_string(home().join(".config/user-dirs.dirs")).ok().and_then(|t| t.lines().find_map(|l| l.trim().strip_prefix("XDG_VIDEOS_DIR=").map(|v| v.trim_matches('"').replace("$HOME", &home().to_string_lossy())))).map_or_else(|| home().join("Videos"), PathBuf::from) }
pub fn dir() -> PathBuf { std::env::var_os("ASTRA_CONFIG").map(PathBuf::from).unwrap_or_else(|| home().join(".config/astra")) }
impl Conf {
    /// The letters of the large clock, and how heavy they are.
    pub fn clock(&self) -> (&str, u16) { let f = gfx::CLOCKS.iter().find(|c| c.0 == self.lock_font).unwrap_or(&gfx::CLOCKS[0]); (f.0, self.lock_weights.get(f.0).copied().unwrap_or(700).clamp(f.2, f.3)) }
    /// The month is written before the day.
    pub fn us(&self) -> bool { matches!(self.region.as_str(), "US" | "PH") }
    pub fn way(&self) { tongue::way(self.h24, self.us()); }
    /// The settings of the person. What a broken file still says is kept, line by
    /// line; if it says nothing, those of the last start are taken. Whoever has
    /// a file has been here before, and is never sent through the setup again.
    pub fn load() -> Conf {
        let (f, last) = (dir().join("settings.json"), dir().join(".settings.last")); let Ok(b) = std::fs::read(&f) else { return std::fs::read(&last).ok().and_then(|b| Conf::read(&b)).unwrap_or_default() };
        if let Some(c) = Conf::read(&b) { if std::fs::read(&last).ok().as_ref() != Some(&b) { home::files::soon(last, b); } return c; }
        crate::log("the settings cannot be read: those of the last start are taken"); let mut c = std::fs::read(&last).ok().and_then(|b| Conf::read(&b)).unwrap_or_default(); c.done = true; c.save(); c
    }
    fn read(b: &[u8]) -> Option<Conf> { let mut c = Conf::read_(b)?; c.from_before(b); Some(c) }
    /// Until 27.2 one time was for the screen and the lock, and it slept on the battery alone.
    fn from_before(&mut self, b: &[u8]) { let Ok(o) = serde_json::from_slice::<serde_json::Value>(b) else { return }; if o.get("screen_battery").is_some() { return; } self.petal = if o["petal"] == "never" { "own" } else { "always" }.into(); if let Some(n) = o["lock_after"].as_u64() { self.screen_battery = n as u32; self.screen_plugged = n as u32; } if let Some(n) = o["sleep_after"].as_u64() { self.sleep_battery = n as u32; } }
    fn read_(b: &[u8]) -> Option<Conf> { if let Ok(c) = serde_json::from_slice(b) { return Some(c); } let serde_json::Value::Object(o) = serde_json::from_slice(b).ok()? else { return None }; let mut c = Conf::default(); for (k, v) in o { c.set(&k, v); } Some(c) }
    pub fn save(&self) { home::files::soon(dir().join("settings.json"), serde_json::to_vec_pretty(self).unwrap()); }
    pub fn loudest(&self) -> f32 { if self.loud { 1.5 } else { 1.0 } }
    pub fn boards(&self) -> Vec<String> { let mut v = self.layouts.clone(); if !v.contains(&self.keys) { v.insert(0, self.keys.clone()); } v }
    /// The keyboards fit together: only such as there are, the one that writes among them, and one with Latin letters.
    pub fn sort_boards(&mut self) {
        let there = |k: &String| crate::places::KEYS.iter().any(|x| x.0 == k); if !there(&self.keys) { self.keys = "us".into(); } let mut v: Vec<String> = vec![]; for k in &self.layouts { if there(k) && !v.contains(k) { v.push(k.clone()); } }
        if !v.contains(&self.keys) { if v.is_empty() { v.push(self.keys.clone()); } else { self.keys = v[0].clone(); } } if !v.iter().any(|k| crate::places::alone(k)) { v.push("us".into()); } self.layouts = v;
    }
    pub fn get(&self, k: &str) -> serde_json::Value { serde_json::to_value(self).ok().and_then(|v| v.get(k).cloned()).unwrap_or_default() }
    pub fn set(&mut self, k: &str, v: serde_json::Value) -> bool { let Ok(mut o) = serde_json::to_value(&*self) else { return false }; if o.get(k).is_none() { return false; } o[k] = v; match serde_json::from_value(o) { Ok(c) => { *self = c; true } Err(_) => false } }
}
/// The colours of a screen (tint.rs): strength, contrast and gamma around 1, warmth from -1 to 1, "full" or "limited", and bits for each colour (0: as the driver likes).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)] #[serde(default)] pub struct Tint { pub colour: f32, pub contrast: f32, pub gamma: f32, pub warm: f32, pub range: String, pub bits: u32 }
impl Default for Tint { fn default() -> Tint { Tint { colour: 1.0, contrast: 1.0, gamma: 1.0, warm: 0.0, range: String::new(), bits: 0 } } }
impl Tint { /// Nobody may make the screen so dark or strange that it cannot be put back.
    pub fn sane(&self) -> Tint { let k = |v: f32, a: f32, b: f32, d: f32| if v.is_finite() { v.clamp(a, b) } else { d }; Tint { colour: k(self.colour, 0.0, 2.0, 1.0), contrast: k(self.contrast, 0.6, 1.5, 1.0), gamma: k(self.gamma, 0.6, 1.6, 1.0), warm: k(self.warm, -1.0, 1.0, 0.0), range: self.range.clone(), bits: self.bits } } }
#[cfg(test)]
mod tests {
    use super::Conf;
    #[test] fn a_broken_file_keeps_what_it_can() {
        let c = Conf::read(br#"{"corners":["a","b","c","d"],"corners":["notes","","",""],"done":true,"dock_size":"large","shade":"light","new_word":1}"#).unwrap(); assert!(c.done); assert_eq!(c.get("shade"), "light"); assert_eq!(c.corners[0], "notes"); assert_eq!(c.dock_size, Conf::default().dock_size);
        let c = Conf::read(br#"{"done":true,"lock_after":120,"sleep_after":3600}"#).unwrap(); assert_eq!((c.screen_battery, c.screen_plugged, c.sleep_battery, c.sleep_plugged), (120, 120, 3600, 0)); let mut d = c.clone(); d.screen_battery = 60; assert_eq!(Conf::read(&serde_json::to_vec(&d).unwrap()).unwrap().screen_battery, 60);
        assert!(Conf::read(b"").is_none() && Conf::read(br#"{"done": tr"#).is_none() && Conf::read(b"[1]").is_none());
    }
}
