//! The widgets of the phone, all of them in the dress of those of the desktop (sysboard/src/widgets.rs): a plain ground
//! or one in the colour of the app, its name, one thing said large, and at the foot a few words beside something round. Weather and
//! calendar are the ones of the desktop, to the point. They are drawn in its measure (164 points for a square) and brought
//! to the size of their place.
use crate::host::{Sky, Sys};
use crate::pic::*;
use gfx::{hex, rect, white, Align, Color, Paint, Path, Rec, Rect, Style, Xf};
use std::f32::consts::{FRAC_PI_2, TAU};
use tongue::t;

pub const Z: f32 = 164.0; const RAD: f32 = 28.0;
/// What there is: kind, name, the app it belongs to, how many cells it takes.
pub const ALL: &[(&str, &str, &str, (u8, u8))] = &[
    ("weather", "Weather", "weather", (2, 2)), ("day", "Calendar", "calendar", (2, 2)), ("clock", "Clock", "clock", (2, 2)), ("battery", "Battery", "settings", (2, 2)),
    ("storage", "Storage", "files", (2, 2)), ("system", "System", "settings", (2, 2)), ("voice", "Voice Memos", "voice", (2, 2)), ("notes", "Notes", "notes", (2, 2)), ("steps", "Steps", "steps", (2, 2)),
    ("play", "Music", "music", (2, 2)), ("music", "Music", "music", (4, 2)), ("hours", "Weather", "weather", (4, 2)), ("calendar", "Calendar", "calendar", (4, 4)),
];
fn of(kind: &str) -> Option<&'static (&'static str, &'static str, &'static str, (u8, u8))> { ALL.iter().find(|w| w.0 == kind) }
pub fn name(kind: &str) -> String { of(kind).map_or(String::new(), |w| t(w.1)) }
pub fn app(kind: &str) -> &str { of(kind).map_or(kind, |w| w.2) }
pub fn cells(kind: &str) -> (u8, u8) { of(kind).map_or((2, 2), |w| w.3) }

pub fn draw(c: &mut Rec, kind: &str, r: Rect, s: &Sys, dark: bool) {
    let (cw, _) = cells(kind); let k = r.w / if cw > 2 { Z * 2.0 + 14.0 } else { Z };
    c.with(|c| { c.shift(r.x, r.y); c.zoom(k, 0.0, 0.0); let r = rect(0.0, 0.0, r.w / k, r.h / k);
        match kind { "weather" => weather(c, r, &s.sky), "hours" => hours(c, r, &s.sky), "day" => day(c, r, s, dark), "calendar" => month(c, r, s, dark), "clock" => clock(c, r, s, dark), "battery" => battery(c, r, s), "storage" => storage(c, r, s, dark), "system" => system(c, r, s), "steps" => steps(c, r, s, dark), "voice" => voice(c, r, dark), "music" => music(c, r, s, true), "play" => music(c, r, s, false), _ => notes(c, r) }
    });
}

// ---- the dress of the desktop: a plain ground, the name in the colour of the app, one thing said large, and at the foot a few
// words beside something round. Every card has them in the same places and the same letters.
const PAD: f32 = 12.5;
/// Ground, ink, and the ink of what is less important.
fn card(c: &mut Rec, r: Rect, dark: bool) -> (Color, Color) {
    let (a, b, ink, low) = if dark { (hex(0x212121), hex(0x101010), white(1.0), hex(0xcfcfcf)) } else { (white(1.0), hex(0xededf0), hex(0x111111), hex(0x5c5c60)) }; c.fill(r, RAD, Paint::down(a, b)); c.ring(r, RAD, 1.0, Paint::down(white(if dark { 0.12 } else { 0.9 }), white(0.04))); (ink, low)
}
/// Not all of them stand on the plain ground: some have the colour of their app, as the weather has the one of the sky.
fn tinted(c: &mut Rec, r: Rect, a: u32, b: u32) -> (Color, Color) { c.fill(r, RAD, Paint::down(hex(a), hex(b))); c.ring(r, RAD, 1.0, Paint::down(white(0.2), white(0.05))); (white(1.0), white(0.82)) }
fn title(c: &mut Rec, s: &str, w: f32, col: impl Into<Color>) { word(c, s, 15.5, 500, Align::Start, rect(PAD, 11.0, w, 21.0), col.into()); }
fn big(c: &mut Rec, s: &str, z: f32, w: u16, x: f32, y: f32, col: Color) -> f32 { let t = gfx::text(s, &Style { track: -0.01, lead: 0.92, ..Style::new(z, w) }, &gfx::Lay::default()); c.text(&t, x, y, col); t.w }
/// The large thing, and what it is counted in.
fn hero(c: &mut Rec, s: &str, unit: &str, ink: Color, low: Color) { let w = big(c, s, 50.0, 500, PAD, 32.0, ink); if !unit.is_empty() { word(c, unit, 20.0, 500, Align::Start, rect(PAD + w + 5.0, 53.0, 60.0, 25.0), low); } }
/// Where the round thing is.
fn spot(r: Rect) -> Rect { rect(r.w - 45.5, r.h - 43.5, 33.0, 33.0) }
/// The words beside it: one thing on two lines, or a name and what belongs to it.
fn foot(c: &mut Rec, r: Rect, a: &str, b: &str, ink: Color, low: Color) {
    let q = spot(r); let w = r.w - 66.0; if b.is_empty() { let x = gfx::text(a, &Style::new(14.0, 400), &gfx::Lay { width: w, align: Align::Start, lines: 2 }); c.text(&x, PAD, q.cy() - x.h / 2.0, low); } else { word(c, a, 13.5, 500, Align::Start, rect(PAD, q.cy() - 18.0, w, 18.0), ink); word(c, b, 12.0, 400, Align::Start, rect(PAD, q.cy() + 1.0, w, 16.0), low); }
}
/// The round button, with a dark sign on it as on the desktop.
fn knob(c: &mut Rec, r: Rect, col: u32, sym: &str) { knob2(c, r, col, 0x1a0505, sym); }
fn knob2(c: &mut Rec, r: Rect, col: u32, sign: u32, sym: &str) { let q = spot(r); c.fill(q, 16.5, hex(col)); c.symbol(sym, q.mid(18.0, 18.0), hex(sign)); }
/// Or a ring that says how much, in the same place.
fn gauge(c: &mut Rec, r: Rect, k: f32, col: Color, sym: &str, ink: Color) {
    let q = spot(r); let bow = |k: f32| { let mut p = Path::new(); p.arc(q.cx(), q.cy(), q.w / 2.0 - 2.25, -FRAC_PI_2, -FRAC_PI_2 + TAU * k); p }; c.stroke(&bow(0.9999), 4.5, ink.fade(if col == ink { 0.28 } else { 0.13 })); if k > 0.01 { c.stroke(&bow(k.min(0.9999)), 4.5, col); } if !sym.is_empty() { c.symbol(sym, q.mid(14.0, 14.0), ink); }
}

// ---- the sky, as on the desktop
fn colors(k: &Sky) -> (Color, Color) { if !k.known { return (hex(0x44506a), hex(0x6f7f99)); } match (k.code, k.day) { (0..=2, true) => (hex(0x2f8bf0), hex(0x7cc4ff)), (0..=2, false) => (hex(0x141a44), hex(0x4a3f8f)), (95..=99, _) => (hex(0x2a2d44), hex(0x5d5a86)), (_, true) => (hex(0x5a7699), hex(0x9db4c9)), _ => (hex(0x1d2438), hex(0x49546e)) } }
pub fn sky_word(code: u8) -> String { t(match code { 0 => "Clear sky", 1 => "Mostly clear", 2 => "Partly cloudy", 45 | 48 => "Fog", 51..=57 => "Drizzle", 61..=67 => "Rain", 71..=77 | 85 | 86 => "Snow", 80..=82 => "Showers", 95..=99 => "Thunderstorm", _ => "Cloudy" }) }
/// The sun is yellow, what hides it is white.
fn sky_icon(c: &mut Rec, code: u8, day: bool, r: Rect) {
    let sun = hex(0xffd84a); let z = r.h; match code { 0 if day => c.symbol("sun.fill", r, sun), 1 | 2 => { let q = rect(r.right() - z * 0.74, r.y, z * 0.74, z * 0.74); c.symbol(if day { "sun.fill" } else { "moon.fill" }, q, if day { sun } else { hex(0xe4e0ff) }); c.symbol("cloud.fill", rect(r.right() - z * 1.15, r.bottom() - z * 0.82, z * 0.82, z * 0.82), white(1.0)); }
        k => c.symbol(match k { 0 => "moon-stars.fill", 45 | 48 => "cloud-fog.fill", 51..=67 | 80..=82 => "cloud-rain.fill", 71..=77 | 85 | 86 => "cloud-snow.fill", 95..=99 => "cloud-lightning.fill", _ => "cloud.fill" }, r, white(1.0)) }
}
fn ground(c: &mut Rec, r: Rect, k: &Sky) { let (a, b) = colors(k); c.fill(r, RAD, Paint::down(a, b)); c.ring(r, RAD, 1.0, Paint::down(white(0.2), white(0.05))); title(c, &if k.city.is_empty() { t("Weather") } else { k.city.clone() }, r.w - 60.0, white(1.0)); hero(c, &if k.known { format!("{}°", k.temp) } else { "–".into() }, "", white(1.0), white(1.0)); sky_icon(c, k.code, k.day, rect(r.w - 36.5, 11.0, 24.0, 24.0)); }
fn weather(c: &mut Rec, r: Rect, k: &Sky) {
    ground(c, r, k); let w = r.w - 25.0; let low = white(0.78); if k.known { word(c, &sky_word(k.code), 14.5, 400, Align::Start, rect(PAD, r.h - 50.0, w, 19.0), low); word(c, &format!("{}° / {}°", k.lo, k.hi), 14.5, 400, Align::Start, rect(PAD, r.h - 31.0, w, 19.0), low); } else { word(c, &t("Not available yet"), 14.5, 400, Align::Start, rect(PAD, r.h - 31.0, w, 19.0), low); }
}
fn hours(c: &mut Rec, r: Rect, k: &Sky) {
    ground(c, r, k); let w = r.w - 25.0; let low = white(0.78); word(c, &if k.known { sky_word(k.code) } else { t("Not available yet") }, 14.5, 400, Align::End, rect(PAD, 40.0, w, 19.0), low); if k.known { word(c, &format!("{}° / {}°", k.lo, k.hi), 14.5, 400, Align::End, rect(PAD, 59.0, w, 19.0), low); }
    let n = k.hours.len().min(6); let cw = w / 6.0; for (i, (h, d, q, day)) in k.hours.iter().take(n).enumerate() { let x = PAD + i as f32 * cw; word(c, &format!("{h:02}"), 12.0, 400, Align::Center, rect(x, r.h - 69.0, cw, 16.0), low); sky_icon(c, *q, *day, rect(x + cw / 2.0 - 9.5, r.h - 50.0, 19.0, 19.0)); word(c, &format!("{d}°"), 13.5, 500, Align::Center, rect(x, r.h - 29.0, cw, 18.0), white(1.0)); }
}

// ---- the calendar, as on the desktop
const RED: u32 = 0xff0000;
/// The red of the letters: a little brighter on black, so that it can be read.
fn red(dark: bool) -> Color { hex(if dark { 0xff3b30 } else { 0xd21212 }) }
fn day(c: &mut Rec, r: Rect, s: &Sys, dark: bool) {
    let (ink, low) = card(c, r, dark); title(c, &cap(&s.weekday), r.w - 25.0, red(dark)); hero(c, &s.day.to_string(), "", ink, low); match &s.next { None => foot(c, r, &t("No Events"), "", ink, low), Some((n, at)) => foot(c, r, n, at, ink, low) } knob(c, r, RED, "plus.bold");
}
fn month(c: &mut Rec, r: Rect, s: &Sys, dark: bool) {
    let (ink, low) = card(c, r, dark); title(c, &s.title, r.w - 25.0, red(dark)); let i = rect(PAD, 40.0, r.w - 25.0, r.h - 50.0); let cw = i.w / 7.0; for (k, d) in [1u32, 2, 3, 4, 5, 6, 0].iter().enumerate() { word(c, &tongue::letter_day(*d as usize), 12.0, 500, Align::Center, rect(i.x + k as f32 * cw, i.y, cw, 17.0), low.fade(0.6)); }
    let first = (s.month.0 + 6) % 7; let rows = ((first + s.month.1 + 6) / 7).max(5) as f32; let ch = (i.h - 24.0) / rows; for d in 0..s.month.1 { let k = d + first; let q = rect(i.x + (k % 7) as f32 * cw, i.y + 24.0 + (k / 7) as f32 * ch, cw, ch); let now = d + 1 == s.day; if now { let z = ch.min(cw).min(36.0); c.fill(q.mid(z, z), z / 2.0, hex(RED)); } word(c, &(d + 1).to_string(), 15.0, 500, Align::Center, rect(q.x, q.cy() - 10.5, q.w, 21.0), if now { white(1.0) } else if k % 7 > 4 { low.fade(0.6) } else { ink }); }
}

// ---- the phone itself, and the other apps
pub fn long(min: u32) -> String { if min >= 60 { if min % 60 < 5 || min > 600 { format!("{} h", (min + 30) / 60) } else { format!("{} h {} min", min / 60, min % 60) } } else { format!("{min} min") } }
fn battery(c: &mut Rec, r: Rect, s: &Sys) {
    let (a, b) = if s.battery < 0.2 && !s.charging { (0xd9201a, 0xff6a5e) } else if s.saver { (0xe08600, 0xffb52e) } else { (0x15913f, 0x43c86b) }; let (ink, low) = tinted(c, r, a, b); let col = ink; title(c, &t("Battery"), r.w - 25.0, ink); hero(c, &format!("{:.0}", s.battery * 100.0), "%", ink, low);
    let left = if s.left > 0 { long(s.left) } else { String::new() }; if left.is_empty() { foot(c, r, &t(if s.charging { "Charging" } else { "On battery" }), "", ink, low); } else { foot(c, r, &left, &t(if s.charging { "to full" } else { "left" }), ink, low); } gauge(c, r, s.battery, col, if s.charging { "lightning.fill" } else { "" }, ink);
}
fn storage(c: &mut Rec, r: Rect, s: &Sys, dark: bool) {
    let col = hex(0x2f8bf0); let (ink, low) = card(c, r, dark); let [all, apps, media, rest] = s.store; let used = apps + media + rest; title(c, &t("Storage"), r.w - 25.0, col); hero(c, &format!("{:.0}", (all - used).max(0.0)), "GB", ink, low); foot(c, r, &tongue::tf("free of {}", &format!("{all:.0}\u{a0}GB")), "", ink, low); gauge(c, r, used / all.max(1.0), col, "", ink);
}
/// How much one has walked today.
fn steps(c: &mut Rec, r: Rect, s: &Sys, dark: bool) {
    let col = hex(0xff0084); let (ink, low) = card(c, r, dark); let [n, goal] = [s.steps[0], s.steps[1].max(1)]; let n_ = thousands(n); title(c, &t("Steps"), r.w - 25.0, col); big(c, &n_, if n_.len() > 6 { 37.0 } else if n_.len() > 5 { 42.0 } else { 50.0 }, 500, PAD, if n_.len() > 5 { 37.0 } else { 32.0 }, ink);
    foot(c, r, &t(if n >= goal { "Goal reached" } else { "Today" }), &if n >= goal { String::new() } else { tongue::tf("of {}", &thousands(goal)) }, ink, low); gauge(c, r, n as f32 / goal as f32, col, "sneaker-move.fill", ink);
}
pub fn thousands(n: u32) -> String { if n < 1000 { n.to_string() } else { format!("{} {:03}", n / 1000, n % 1000) } }
/// How much of the memory is in use, and how warm it is.
fn system(c: &mut Rec, r: Rect, s: &Sys) {
    let (ink, low) = tinted(c, r, 0x5a2bd0, 0xa274ff); let col = ink; title(c, &t("System"), r.w - 25.0, col); hero(c, &format!("{:.0}", s.memory * 100.0), "%", ink, low); foot(c, r, &t("Memory"), &format!("{:.0}°", s.heat), ink, low); gauge(c, r, s.memory, col, "", ink);
}
/// The face of the desktop.
fn clock(c: &mut Rec, r: Rect, s: &Sys, dark: bool) {
    let (ink, _) = card(c, r, dark); let (x, y) = (r.cx(), r.cy()); let line = |c: &mut Rec, a: f32, from: f32, to: f32, w: f32, col: Color| { let mut q = Path::new(); q.go(x + a.sin() * from, y - a.cos() * from).line(x + a.sin() * to, y - a.cos() * to); c.stroke(&q, w, col); }; c.fill(r.inset(12.0), r.w / 2.0 - 12.0, if dark { hex(0x050505) } else { hex(0xf6f5f8) });
    for i in 0..12 { let big = i % 3 == 0; line(c, i as f32 * TAU / 12.0, 52.0, 62.0, if big { 3.0 } else { 1.6 }, if big { ink } else { ink.fade(0.38) }); } let m = s.time[1] as f32 / 60.0 * TAU; let h = ((s.time[0] % 12) as f32 + s.time[1] as f32 / 60.0) / 12.0 * TAU; line(c, h, 0.0, 32.0, 5.0, ink); line(c, m, 0.0, 50.0, 3.5, ink); c.fill(rect(x - 5.0, y - 5.0, 10.0, 10.0), 5.0, hex(0xff0084));
}
fn voice(c: &mut Rec, r: Rect, dark: bool) {
    let col = red(dark); let (ink, low) = card(c, r, dark); title(c, &t("Voice Memos"), r.w - 25.0, col); let n = 26; let g = (r.w - 25.0) / n as f32; for i in 0..n { let k = i as f32 / n as f32; let h = 5.0 + 34.0 * ((k * 9.0).sin() * (k * 23.0 + 1.0).cos()).abs() * (k * std::f32::consts::PI).sin(); c.fill(rect(PAD + i as f32 * g + g / 2.0 - 1.4, 64.0 - h / 2.0, 2.8, h), 1.4, if i < n / 2 { ink } else { ink.fade(0.25) }); } foot(c, r, &t("New recording"), "", ink, low); knob(c, r, RED, "microphone.fill");
}
fn cover(c: &mut Rec, q: Rect) { c.fill(q, q.w * 0.22, Paint::slant(hex(0xff8a5c), hex(0xd6249f))); c.symbol("music-note.fill", q.mid(q.w * 0.5, q.w * 0.5), white(1.0)); }
fn music(c: &mut Rec, r: Rect, s: &Sys, wide: bool) {
    const PINK: u32 = 0xe0245e; let (ink, low) = tinted(c, r, 0xd81b60, 0xff7a6b); title(c, &t("Music"), r.w - 70.0, ink); let z = if wide { 60.0 } else { 34.0 }; cover(c, rect(r.w - PAD - z, PAD, z, z)); let Some((a, b, on, at, of)) = &s.music else { words(c, &t("Not playing"), 22.0, 500, Align::Start, rect(PAD, 40.0, r.w - 40.0 - z, 56.0), 2, ink); knob2(c, r, 0xffffff, PINK, "play.fill"); return };
    knob2(c, r, 0xffffff, PINK, if *on { "pause.fill" } else { "play.fill" }); words(c, a, 22.0, 500, Align::Start, rect(PAD, if wide { 37.0 } else { 50.0 }, r.w - if wide { 40.0 + z } else { 25.0 }, 56.0), if wide { 1 } else { 2 }, ink); if !wide { foot(c, r, b, "", ink, low); return; }
    word(c, b, 14.0, 400, Align::Start, rect(PAD, 66.0, r.w - 40.0 - z, 19.0), low); let q = spot(r); let k = (at / of.max(1.0)).clamp(0.0, 1.0); let time = |s: f32| format!("{}:{:02}", s as u32 / 60, s as u32 % 60); let l = rect(PAD, q.cy() - 13.0, r.w - 172.0, 5.0); c.fill(l, 2.5, ink.fade(0.3)); c.fill(rect(l.x, l.y, (l.w * k).max(5.0), 5.0), 2.5, ink); word(c, &time(*at), 12.0, 400, Align::Start, rect(l.x, q.cy() + 1.0, 60.0, 16.0), low); word(c, &time(*of), 12.0, 400, Align::End, rect(l.right() - 60.0, q.cy() + 1.0, 60.0, 16.0), low);
    for (i, n) in ["skip-back.fill", "skip-forward.fill"].iter().enumerate() { c.symbol(n, rect(q.x - 88.0 + i as f32 * 42.0, q.cy() - 11.0, 22.0, 22.0), ink); }
}
/// Yellow paper, with dark ink.
fn notes(c: &mut Rec, r: Rect) { tinted(c, r, 0xffb800, 0xffdb66); let (ink, low) = (hex(0x241a00), hex(0x5a4300)); title(c, &t("Notes"), r.w - 25.0, ink); words(c, &t("Nothing written yet"), 19.0, 500, Align::Start, rect(PAD, 39.0, r.w - 25.0, 60.0), 2, ink); foot(c, r, &t("New note"), "", ink, low); knob2(c, r, 0x241a00, 0xffc62e, "plus.bold"); }
pub fn cap(s: &str) -> String { crate::home::cap(s) }

/// Water in a box, up to this level, with a wave that runs. (The glass it stands in cuts it off: `clip_round`.)
pub fn water(q: Rect, level: f32, now: f32, high: f32) -> Path {
    let mut p = Path::new(); let top = q.bottom() - q.h * level.clamp(0.0, 1.0); let n = 48; let at = |i: usize| { let k = i as f32 / n as f32; (q.x + q.w * k, (top + high * (k * TAU * 1.15 + now * 3.1).sin() + high * 0.5 * (k * TAU * 2.3 - now * 2.2).sin()).clamp(q.y, q.bottom())) };
    let (a, b) = at(0); p.go(a, b); for i in 1..=n { let (a, b) = at(i); p.line(a, b); } p.line(q.right(), q.bottom()); p.line(q.x, q.bottom()); p.close(); p
}
pub fn put(c: &mut Rec, p: &Path, k: impl Into<Paint>) { c.path(p, &Xf::ONE, k); }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn every_widget_says_whose_it_is() { for (k, n, a, (w, h)) in ALL { assert!(!n.is_empty() && (crate::apps::ours().iter().any(|x| x.id == *a) || ["voice", "steps"].contains(a)), "{k}"); assert!(*w >= 2 && *h >= 2); } }
    #[test] fn time_is_said_short() { assert_eq!(long(45), "45 min"); assert_eq!(long(60), "1 h"); assert_eq!(long(95), "1 h 35 min"); assert_eq!(long(28 * 60), "28 h"); }
    #[test] fn water_stays_in_its_glass() { let q = rect(0.0, 0.0, 100.0, 100.0); for l in [0.0, 0.1, 0.5, 1.0] { let b = water(q, l, 1.3, 6.0).bounds(); assert!(b.x >= -0.1 && b.right() <= 100.1 && b.y >= -0.1 && b.bottom() <= 100.1); } }
}
