//! Search: apps, files, settings, sums, the web. Opened with the Super key.
use crate::board::*;
use crate::lang::{t, tf};
use crate::pane::{Acts, Pane};
pub use wits::{convert, number, plain, score, sum};
use gfx::{black, rect};
use std::sync::Mutex;
use sysanim::Spring;
use ui::*; use ui::kit::pane::{tile};

#[derive(Clone, Debug, PartialEq)]
pub enum S { Text(String), Mode(u8), Run(usize), Point(usize), /// the panel of signs: open it, another group, take one
    Signs(u8), Group(u8), Sign(usize), /// begin to write with the voice
    Dictate }
#[derive(Clone, Debug, PartialEq)]
pub enum Pic { Icon(String), Sym(&'static str, u32) }
#[derive(Clone, Debug, PartialEq)]
pub struct Hit { pub pic: Pic, pub title: String, pub sub: String, pub msg: Msg, pub kind: &'static str, pub big: bool }
pub struct Spot { pub pane: Pane, pub text: String, pub mode: u8, pub group: u8, pub at: usize, pub hits: Vec<Hit>, seen: usize }
static FILES: Mutex<(usize, Vec<(String, String)>)> = Mutex::new((0, vec![]));
const W: f32 = 640.0;

/// The pages of Settings: id, name, symbol, colour, words. Those of the first
/// level are read from the app itself, so that none is forgotten.
type Page = (&'static str, &'static str, &'static str, u32, &'static str);
fn pages() -> &'static Vec<Page> {
    static P: std::sync::OnceLock<Vec<Page>> = std::sync::OnceLock::new(); P.get_or_init(|| {
        const APP: &str = include_str!("../../apps/settings/src/main.lyra"); let get = |l: &'static str, k: &str| -> Option<&'static str> { let r = l.split_once(&format!("{k}: \""))?.1; r.split_once('"').map(|x| x.0) };
        // (its colours are told once, by name)
        let hue = |n: &str| -> Option<u32> { let l = APP.split_once("let hue = [")?.1; let l = l.split_once(']')?.0; l.split(',').find_map(|x| { let (k, c) = x.split_once(':')?; (k.trim() == n).then(|| u32::from_str_radix(c.trim().trim_start_matches('#'), 16).ok())? }) };
        let mut v: Vec<Page> = APP.lines().skip_while(|l| !l.starts_with("let PAGES")).skip(1).take_while(|l| !l.starts_with(']')).filter_map(|l| { let id = get(l, "id")?; Some((id, get(l, "name")?, get(l, "symbol")?, hue(get(l, "color")?)?, get(l, "words").unwrap_or(""))) }).collect();
        v.extend([("update", "Updates", "arrows-clockwise.bold", hue("green").unwrap_or(0x868c99), "update software version"), ("about", "About this computer", "info.fill", hue("grey").unwrap_or(0x868c99), "info version memory processor"), ("storage", "Storage", "hard-drives.fill", hue("grey").unwrap_or(0x868c99), "disk space"), ("drivers", "Drivers", "circuitry.fill", hue("indigo").unwrap_or(0x868c99), "driver nvidia graphics printer hardware wifi card"), ("language", "Language & Region", "globe.fill", hue("blue").unwrap_or(0x868c99), "language region format"), ("time", "Date & Time", "clock.fill", hue("orange").unwrap_or(0x868c99), "time zone hour"), ("developer", "Developer options", "code.bold", hue("ink").unwrap_or(0x868c99), "developer terminal linux root"), ("openers", "Default apps", "app-window.fill", hue("blue").unwrap_or(0x868c99), "default open with"), ("users", "Users", "users.fill", hue("blue").unwrap_or(0x868c99), "users account"), ("widgets", "Widgets", "squares-four.fill", hue("orange").unwrap_or(0x868c99), "weather calendar clock"), ("active", "Activation", "seal-check.fill", hue("green").unwrap_or(0x868c99), "licence activation")]); v })
}
/// The best word of several; one letter more at the end ("updates") does not matter.
fn among(q: &str, words: &str) -> Option<i32> { words.split(' ').filter_map(|w| score(q, w).or_else(|| (w.len() > 3 && plain(q).strip_suffix(['s', 'e', 'i', 'o', 'a']) == Some(&plain(w))).then_some(850))).max() }

impl Spot {
    pub fn new(t: Theme) -> Spot { Spot { pane: Pane::new(t).grow(0.9, 0.5, 0.1).spring(Spring::new(0.38, 0.68)), text: String::new(), mode: 0, group: 1, at: 0, hits: vec![], seen: 0 } }
    pub fn start(&mut self) { self.text.clear(); self.mode = 0; self.at = 0; self.hits.clear(); self.pane.show(true); std::thread::spawn(index); }
    pub fn hide(&mut self) { self.pane.show(false); }
    pub fn tick(&mut self, dt: f32) -> bool { self.pane.tick(dt) }
}
/// The names of the user's files; folders that begin with a point are not
/// looked into.
fn index() { let h = crate::conf::home(); let mut v = vec![]; let mut q = vec![(h, 0)]; while let Some((d, n)) = q.pop() { for e in std::fs::read_dir(&d).into_iter().flatten().flatten() { let name = e.file_name().to_string_lossy().into_owned(); if name.starts_with('.') || name == "node_modules" || name == "target" || n == 1 && name.ends_with(".desktop") && d.ends_with("Applications") { continue; } let p = e.path(); let dir = e.file_type().is_ok_and(|t| t.is_dir()); if dir && n < 7 && !name.ends_with(".apkg") { q.push((p.clone(), n + 1)); } v.push((name.to_lowercase(), p.display().to_string())); if v.len() > 60000 { q.clear(); break; } } } let mut g = FILES.lock().unwrap(); g.0 += 1; g.1 = v; crate::wake(); }

impl Board {
    fn actions(&self) -> Vec<(&'static str, u32, String, &'static str, Msg)> {
        let s = |p: &str| Msg::Settings(p.into()); let d = self.theme.dark; vec![
            ("moon-stars.fill", 0x5b5bd6, t(if d { "Turn on light mode" } else { "Turn on dark mode" }), "dark light mode theme night", Msg::Dark(!d)), ("moon.fill", 0x6e5bff, t(if self.conf.focus { "Turn off Focus" } else { "Turn on Focus" }), "focus do not disturb silence quiet", Msg::Focus(!self.conf.focus)), ("sun-horizon.fill", 0xff9f0a, t("Night Light"), "night shift warm evening", Msg::Night(!self.conf.night)), ("smiley.fill", 0xffb020, t("Emoji & Signs"), "emoji smileys symbols characters", Msg::Spot(S::Signs(1))), ("microphone.fill", 0xff2d55, t("Dictation"), "dictate voice write speak", Msg::Spot(S::Dictate)), ("camera.fill", 0x32ade6, t("Take a screenshot"), "screenshot capture picture screen", Msg::Shot(crate::shot::C::All)), ("selection.fill", 0x32ade6, t("Capture part of the screen"), "crop area capture screenshot", Msg::Shot(crate::shot::C::Area)), ("lock-simple.fill", 0x8e8e93, t("Lock"), "lock screen", Msg::Lock), ("moon.fill", 0x8e8e93, t("Sleep"), "sleep suspend standby", Msg::Power("sleep")), ("arrow-clockwise.bold", 0xff9500, t("Restart"), "restart reboot", Msg::Conf("ask_power".into(), "restart".into())), ("power.bold", 0xff3b30, t("Shut Down"), "shutdown off power", Msg::Conf("ask_power".into(), "off".into())), ("trash.fill", 0xff3b30, t("Empty Trash…"), "empty trash bin", Msg::Conf("empty_trash".into(), 0.into()))
        ].into_iter().chain(pages().iter().map(|p| (p.2, p.3, t(p.1), p.4, s(p.0)))).collect()
    }
    fn hits(&self, q: &str, mode: u8) -> Vec<Hit> {
        let mut v: Vec<Hit> = vec![]; let q = q.trim();
        if mode == 4 { return self.clips.iter().filter(|c| q.is_empty() || plain(c).contains(&plain(q))).take(12).map(|c| (c, crate::goods::files(c))).map(|(c, f)| Hit { pic: Pic::Sym(if f.is_empty() { "clipboard-text.fill" } else { "file.fill" }, 0xffb020), title: if let Some(f) = f.first() { f.rsplit('/').next().unwrap_or("").into() } else { c.lines().next().unwrap_or("").trim().chars().take(90).collect() }, sub: if f.is_empty() { tf("{} letters", &c.chars().count().to_string()) } else if f.len() > 1 { tf("{} items", &f.len().to_string()) } else { String::new() }, msg: Msg::Conf("copy".into(), c.clone().into()), kind: "Clipboard", big: false }).collect(); }
        if q.is_empty() { if mode == 1 { return self.apps.all.iter().filter(|a| !a.hidden).map(|a| Hit { pic: Pic::Icon(a.icon.clone()), title: a.name.clone(), sub: t(&crate::pad::category(&a.cat)), msg: Msg::Open(a.id.clone()), kind: "Apps", big: false }).collect(); } if mode == 3 { return self.actions().into_iter().map(|a| Hit { pic: Pic::Sym(a.0, a.1), title: a.2, sub: String::new(), msg: a.4, kind: "Actions", big: false }).collect(); } return self.conf.launched.iter().filter_map(|id| self.apps.get(id)).take(5).map(|a| Hit { pic: Pic::Icon(a.icon.clone()), title: a.name.clone(), sub: String::new(), msg: Msg::Open(a.id.clone()), kind: "Recent", big: false }).collect(); }
        if mode == 0 { if let Some(r) = sum(q).map(number).or_else(|| convert(q)) { v.push(Hit { pic: Pic::Icon("calculator".into()), title: r.clone(), sub: q.into(), msg: Msg::Conf("copy".into(), r.replace('\u{202f}', "").into()), kind: "Result", big: true }); } }
        // (whatever fits better comes first: the apps, or what can be done)
        let mut best = [i32::MIN; 2]; let mut parts: [Vec<Hit>; 2] = [vec![], vec![]];
        if mode < 2 { let mut a: Vec<(i32, Hit)> = self.apps.all.iter().filter(|a| !a.hidden).filter_map(|a| { let s = score(q, &a.name).or_else(|| among(q, &a.words).map(|s| s - 300)).or_else(|| score(q, &a.id).map(|s| s - 200))?; let used = self.conf.launched.iter().position(|x| *x == a.id).map_or(0, |i| 40 - i.min(20) as i32); Some((s + used, Hit { pic: Pic::Icon(a.icon.clone()), title: a.name.clone(), sub: t("App"), msg: Msg::Open(a.id.clone()), kind: "Apps", big: false })) }).collect(); a.sort_by_key(|x| -x.0); best[0] = a.first().map_or(i32::MIN, |x| x.0); parts[0].extend(a.into_iter().take(if mode == 1 { 20 } else { 4 }).map(|x| x.1)); }
        if mode == 0 || mode == 3 { let mut a: Vec<(i32, Hit)> = self.actions().into_iter().filter_map(|a| { let s = score(q, &a.2).or_else(|| among(q, a.3).max(among(q, &t(a.3))).map(|s| s - 250)).filter(|s| *s > 120)?; Some((s, Hit { pic: Pic::Sym(a.0, a.1), title: a.2, sub: t(if matches!(a.4, Msg::Settings(_)) { "Settings" } else { "Action" }), msg: a.4, kind: "Actions", big: false })) }).collect(); a.sort_by_key(|x| -x.0); best[1] = a.first().map_or(i32::MIN, |x| x.0); parts[1].extend(a.into_iter().take(if mode == 3 { 40 } else { 4 }).map(|x| x.1)); } if best[1] > best[0] { parts.swap(0, 1); } v.extend(parts.into_iter().flatten());
        if mode == 0 || mode == 2 { let g = FILES.lock().unwrap(); let home = crate::conf::home().display().to_string(); let p = plain(q); let mut a: Vec<(i32, &(String, String))> = g.1.iter().filter(|f| p.len() > 1 && f.0.contains(&p)).filter_map(|f| Some((score(q, &f.0)? - f.1.matches('/').count() as i32 * 3, f))).collect(); a.sort_by_key(|x| -x.0); for (_, (_, f)) in a.into_iter().take(if mode == 2 { 14 } else { 4 }) { let (d, n) = f.rsplit_once('/').unwrap_or(("", f)); v.push(Hit { pic: Pic::Icon(self.file_icon(f)), title: n.into(), sub: d.replacen(&home, "~", 1), msg: Msg::OpenFile(f.clone()), kind: "Files", big: false }); } }
        if mode == 0 { if self.conf.miria { v.push(Hit { pic: Pic::Icon("miria".into()), title: tf("Ask Miria: “{}”", q), sub: String::new(), msg: Msg::Ask(q.into()), kind: "More", big: false }); } let e: String = q.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect(); let site = q.contains('.') && !q.contains(' ') && q.rsplit('.').next().is_some_and(|t| (2..=6).contains(&t.len()) && t.chars().all(|c| c.is_ascii_alphabetic())); let h = Hit { pic: Pic::Sym(if site { "globe.fill" } else { "magnifying-glass.bold" }, 0x0a84ff), title: if site { tf("Open {}", q) } else { tf("Search the web for “{}”", q) }, sub: String::new(), msg: Msg::Url(if site { format!("https://{q}") } else { format!("{}{e}", self.conf.search) }), kind: "More", big: false }; // (“notes.txt” is a file here before it is an address)
        let mine = v.iter().any(|x| x.kind == "Files" && plain(&x.title).starts_with(&plain(q))); if site && !mine { v.insert(0, h); } else { v.push(h); } } v
    }
    pub fn spot_tick(&mut self) { if self.spot.pane.shown { let n = FILES.lock().unwrap().0; if n != self.spot.seen { self.spot.seen = n; self.stale = true; } } }
    pub fn spot_do(&mut self, s: S) { match s { S::Text(s) => { self.spot.text = s; self.spot.at = 0; } S::Mode(m) => { self.spot.mode = if self.spot.mode == m { 0 } else { m }; self.spot.at = 0; } S::Point(i) => self.spot.at = i, S::Signs(g) => self.signs_open(g), S::Dictate => { self.spot.hide(); self.dictate(true); } S::Group(g) => { self.spot.group = g; self.spot.text.clear(); self.spot.at = 0; } S::Sign(i) => { self.spot.at = i; self.sign_take(i, self.spot.group != crate::signs::COPIED); } S::Run(i) => { if let Some(h) = self.spot.hits.get(i).cloned() { self.spot.hide(); self.stale = true; self.handle(h.msg); } } } }
    pub fn spot_key(&mut self, k: &Key) {
        if self.spot.mode == 5 { return self.signs_key(k); }
        let n = self.spot.hits.len(); match k.name.as_str() { "escape" => { if self.spot.text.is_empty() && self.spot.mode == 0 { self.spot.hide(); } else { self.spot.text.clear(); self.spot.mode = 0; self.spot.at = 0; } } "down" => self.spot.at = (self.spot.at + 1).min(n.saturating_sub(1)), "up" => self.spot.at = self.spot.at.saturating_sub(1), "enter" | "return" => { let i = self.spot.at; self.spot_do(S::Run(i)); } "tab" => { let m = (self.spot.mode + 1) % 5; self.spot.mode = m; self.spot.at = 0; } _ => { self.spot.pane.ui.key(k); } } self.stale = true;
    }
    pub fn spot_view(&mut self) {
        if self.spot.mode == 5 { return self.signs_view(); }
        let hits = self.hits(&self.spot.text, self.spot.mode); if self.spot.pane.shown { self.spot.hits = hits; } let sp = &self.spot; let mut a = Acts::default(); let m = sp.mode;
        let mut f = field(sp.text.clone(), t(match m { 1 => "Search apps", 2 => "Search files", 3 => "Search actions", 4 => "Search the clipboard", _ => "Search" }), a.text(|s| Msg::Spot(S::Text(s)))).fill_w().focus().key("q"); if let Kind::Field { bare, size, weight, .. } = &mut f.kind { *bare = true; *size = 23.0; *weight = 500; }
        let glass = |v: View| v.glass(Glass::Panel).border(1.0, Tone::Line).shadow(44.0, 18.0, black(0.42)); let bar = glass(row().gap(13.0).h(62.0).fill_w().pad2(20.0, 0.0).round(31.0)).key("bar").add(symbol("magnifying-glass.bold", 23.0).col(Tone::Text2)).add(f);
        let mut top = row().gap(10.0).fill_w().add(bar); for (i, s, n) in [(1u8, "squares-four", "Apps"), (2, "folder", "Files"), (3, "lightning", "Actions"), (4, "clipboard-text", "Clipboard")] { let on = m == i; top = top.add(glass(pile().size(62.0, 62.0).round(31.0)).key(("mode", i)).press(0.88).light().tap(a.on(Msg::Spot(S::Mode(i)))).tip(t(n)).add(if on { pile().size(50.0, 50.0).round(25.0).bg(Tone::Accent).trans(Trans::Zoom) } else { space(0.0) }).add(symbol(if on { format!("{s}.fill") } else { s.into() }, 24.0).col(if on { Tone::OnAccent } else { Tone::Text }))); }
        let mut c = column().gap(12.0).align(Side::Fill).fill_w().add(top); if !sp.hits.is_empty() {
            let mut l = column().gap(1.0).align(Side::Fill).fill_w().pad(9.0); let mut kind = ""; for (i, h) in sp.hits.iter().enumerate() { if h.kind != kind { kind = h.kind; if kind != "Result" { l = l.add(text(t(kind), 11.5).weight(600).col(Tone::Text3).pad4(11.0, if i == 0 { 3.0 } else { 9.0 }, 0.0, 3.0).key(("k", kind))); } } let on = i == sp.at; let ink = if on { Tone::OnAccent } else { Tone::Text }; let sub: Col = if on { Col::T(Tone::OnAccent, 0.75) } else { Tone::Text2.into() }; let z = if h.big { 46.0 } else { 30.0 };
                let mut r = row().gap(12.0).fill_w().pad2(10.0, if h.big { 10.0 } else { 6.0 }).round(14.0).key(("h", h.kind, &h.title, &h.sub)).tap(a.on(Msg::Spot(S::Run(i)))).enter(Trans::Up).exit(Trans::Fade).add(match &h.pic { Pic::Icon(n) => app_icon(n, z), Pic::Sym(s, c) => tile(s, gfx::hex(*c), z) }); if h.big { r = r.add(column().gap(0.0).fill_w().add(text(h.title.clone(), 25.0).weight(600).col(ink).lines(1)).add(text(h.sub.clone(), 12.5).col(sub).lines(1))).add(text(t("Copy"), 12.0).weight(500).col(sub)); } else { r = r.add(text(h.title.clone(), 14.5).weight(500).col(ink).lines(1).fill_w()).add(text(h.sub.clone(), 12.0).col(sub).lines(1).max_w(220.0)); }
                if on { r = r.bg(Tone::Accent); } else { r = r.hover(Tone::Hover); } r.m.sel = on; l = l.add(r); }
            c = c.add(glass(scroll(l).fill_w().hug_h().max_h((self.h * 0.52).max(200.0)).round(26.0)).clip().key("list").trans(Trans::Zoom)); }
        let r = rect(((self.w - W) / 2.0).round(), (self.h * 0.17).round(), W, self.h * 0.75); self.spot.pane.view(r, |o| { *o = a; column().fill().align(Side::Fill).add(c) });
    }
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn pages_of_settings() { let p = pages(); assert!(p.len() >= 27, "{}", p.len()); let app = include_str!("../../apps/settings/src/main.lyra"); let inside = app.lines().find(|l| l.starts_with("let INSIDE")).unwrap(); for x in &p[p.len() - 11..] { assert!(inside.contains(&format!("{}: ", x.0)), "{}", x.0); } for x in p { assert!(gfx::symbol::exists(x.2), "{}", x.2); } assert!(among("updates", &p.iter().find(|x| x.0 == "update").unwrap().4).is_some()); }
}
