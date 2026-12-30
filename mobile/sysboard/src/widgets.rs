//! The widgets of the phone, cards of one family: a dark matt ground with a breath of the colour of its app, one thing said
//! large, and the rest small. Weather and calendar say what they say on the desktop, in the same dress as the others.
//! All of them are drawn in the measure of the desktop (164 points for a square) and brought to the size of their place.
use crate::host::{Sky, Sys};
use crate::pic::*;
use gfx::{hex, rect, white, Align, Color, Paint, Path, Rec, Rect, Style, Xf};
use std::f32::consts::{FRAC_PI_2, TAU};
use tongue::t;

pub const Z: f32 = 164.0; const RAD: f32 = 28.0;
/// What there is: kind, name, the app it belongs to, how many cells it takes.
pub const ALL: &[(&str, &str, &str, (u8, u8))] = &[
    ("weather", "Weather", "weather", (2, 2)), ("day", "Calendar", "calendar", (2, 2)), ("clock", "Clock", "clock", (2, 2)), ("battery", "Battery", "settings", (2, 2)),
    ("storage", "Storage", "files", (2, 2)), ("system", "System", "settings", (2, 2)), ("voice", "Voice Memos", "voice", (2, 2)), ("notes", "Notes", "notes", (2, 2)),
    ("play", "Music", "music", (2, 2)), ("music", "Music", "music", (4, 2)), ("hours", "Weather", "weather", (4, 2)), ("calendar", "Calendar", "calendar", (4, 4)),
];
fn of(kind: &str) -> Option<&'static (&'static str, &'static str, &'static str, (u8, u8))> { ALL.iter().find(|w| w.0 == kind) }
pub fn name(kind: &str) -> String { of(kind).map_or(String::new(), |w| t(w.1)) }
pub fn app(kind: &str) -> &str { of(kind).map_or(kind, |w| w.2) }
pub fn cells(kind: &str) -> (u8, u8) { of(kind).map_or((2, 2), |w| w.3) }

pub fn draw(c: &mut Rec, kind: &str, r: Rect, s: &Sys, _dark: bool) {
    let (cw, _) = cells(kind); let k = r.w / if cw > 2 { Z * 2.0 + 14.0 } else { Z };
    c.with(|c| { c.shift(r.x, r.y); c.zoom(k, 0.0, 0.0); let r = rect(0.0, 0.0, r.w / k, r.h / k);
        match kind { "weather" => weather(c, r, &s.sky), "hours" => hours(c, r, &s.sky), "day" => day(c, r, s), "calendar" => month(c, r, s), "clock" => clock(c, r, s), "battery" => battery(c, r, s), "storage" => storage(c, r, s), "system" => system(c, r, s), "voice" => voice(c, r), "music" => music(c, r, s, true), "play" => music(c, r, s, false), _ => notes(c, r) }
    });
}

// ---- what every card has in the same place: the ground, the line on top, one thing said large, a line under it, and a
// foot of one height with a small drawing. The colour is all that tells one from the other.
const RED: u32 = 0xff453a;
/// The ground: nearly black, with a breath of the colour of the app from one corner.
fn card(c: &mut Rec, r: Rect, col: u32) { c.fill(r, RAD, Paint::down(hex(0x26252e), hex(0x15141a))); c.with(|c| { c.clip_round(r, [RAD; 4]); let k = hex(col); let z = r.w.min(r.h) * 1.9; c.fill(rect(r.right() - z * 0.62, r.y - z * 0.5, z, z), 0.0, Paint::Radial((0.5, 0.5), 0.5, vec![(0.0, k.fade(0.42)), (0.55, k.fade(0.13)), (1.0, k.fade(0.0))])); }); c.ring(r, RAD, 1.0, Paint::down(white(0.14), white(0.03))); }
/// The small line on top: the sign of the app and what it is about.
fn head(c: &mut Rec, sym: &str, s: &str, col: u32, w: f32) { c.symbol(sym, rect(14.0, 14.0, 16.0, 16.0), hex(col)); word(c, s, 13.5, 500, Align::Start, rect(35.0, 13.0, w - 49.0, 18.0), white(0.78)); }
fn hero(c: &mut Rec, s: &str, unit: &str, col: u32) { let w = big(c, s, 52.0, 600, 13.0, 39.0, white(1.0)); if !unit.is_empty() { word(c, unit, 21.0, 600, Align::Start, rect(16.0 + w, 60.5, 44.0, 27.0), hex(col)); } }
fn under(c: &mut Rec, s: &str, w: f32) { word(c, s, 12.5, 500, Align::Start, rect(14.0, 97.0, w - 28.0, 17.0), white(0.62)); }
/// The foot: 27 points high, 14 from every edge.
fn foot(r: Rect) -> Rect { rect(14.0, r.h - 41.0, r.w - 28.0, 27.0) }
fn big(c: &mut Rec, s: &str, z: f32, w: u16, x: f32, y: f32, col: Color) -> f32 { let t = gfx::text(s, &Style { track: -0.01, lead: 0.92, ..Style::new(z, w) }, &gfx::Lay::default()); c.text(&t, x, y, col); t.w }

// ---- the weather
/// The colour that the sky gives to its card.
fn sky(k: &Sky) -> u32 { if !k.known { return 0x6f7f99; } match (k.code, k.day) { (0..=2, true) => 0x2f9bff, (0..=2, false) => 0x6a5cff, (95..=99, _) => 0x8a6bff, (_, true) => 0x6fa3cf, _ => 0x5c74b8 } }
pub fn sky_word(code: u8) -> String { t(match code { 0 => "Clear sky", 1 => "Mostly clear", 2 => "Partly cloudy", 45 | 48 => "Fog", 51..=57 => "Drizzle", 61..=67 => "Rain", 71..=77 | 85 | 86 => "Snow", 80..=82 => "Showers", 95..=99 => "Thunderstorm", _ => "Cloudy" }) }
/// The sun is yellow, what hides it is white.
fn sky_icon(c: &mut Rec, code: u8, day: bool, r: Rect) {
    let sun = hex(0xffd84a); let z = r.h; match code { 0 if day => c.symbol("sun.fill", r, sun), 1 | 2 => { let q = rect(r.right() - z * 0.74, r.y, z * 0.74, z * 0.74); c.symbol(if day { "sun.fill" } else { "moon.fill" }, q, if day { sun } else { hex(0xe4e0ff) }); c.symbol("cloud.fill", rect(r.right() - z * 1.15, r.bottom() - z * 0.82, z * 0.82, z * 0.82), white(1.0)); }
        k => c.symbol(match k { 0 => "moon-stars.fill", 45 | 48 => "cloud-fog.fill", 51..=67 | 80..=82 => "cloud-rain.fill", 71..=77 | 85 | 86 => "cloud-snow.fill", 95..=99 => "cloud-lightning.fill", _ => "cloud.fill" }, r, white(1.0)) }
}
fn city(k: &Sky) -> String { if k.city.is_empty() { t("Weather") } else { k.city.clone() } }
/// From the coldest to the warmest of the day, and where it is now.
fn span(c: &mut Rec, q: Rect, k: &Sky) {
    let l = rect(q.x, q.y - 2.0, q.w, 11.0); c.fill(l, 5.5, Paint::Linear((0.0, 0.0), (1.0, 0.0), vec![(0.0, hex(0x4aa8ff)), (0.5, hex(0x5fe0c0)), (1.0, hex(0xffc84a))])); let at = ((k.temp - k.lo) as f32 / (k.hi - k.lo).max(1) as f32).clamp(0.0, 1.0); let z = 17.0; c.fill(rect(l.x + (l.w - z) * at, l.cy() - z / 2.0, z, z), z / 2.0, hex(0x1b1a21)); c.fill(rect(l.x + (l.w - z) * at + 3.0, l.cy() - z / 2.0 + 3.0, z - 6.0, z - 6.0), z / 2.0 - 3.0, white(1.0));
    word(c, &format!("{}°", k.lo), 11.5, 600, Align::Start, rect(q.x, q.bottom() - 13.0, 40.0, 16.0), white(0.6)); word(c, &format!("{}°", k.hi), 11.5, 600, Align::End, rect(q.right() - 40.0, q.bottom() - 13.0, 40.0, 16.0), white(0.6));
}
fn weather(c: &mut Rec, r: Rect, k: &Sky) {
    card(c, r, sky(k)); head(c, "map-pin.fill", &city(k), 0x7cc4ff, r.w - 22.0); sky_icon(c, k.code, k.day, rect(r.w - 38.0, 12.0, 24.0, 24.0)); hero(c, &if k.known { format!("{}°", k.temp) } else { "–".into() }, "", 0); under(c, &if k.known { sky_word(k.code) } else { t("Not available yet") }, r.w); if k.known { span(c, foot(r), k); }
}
fn hours(c: &mut Rec, r: Rect, k: &Sky) {
    card(c, r, sky(k)); head(c, "map-pin.fill", &city(k), 0x7cc4ff, r.w * 0.6); sky_icon(c, k.code, k.day, rect(r.w - 38.0, 12.0, 24.0, 24.0)); hero(c, &if k.known { format!("{}°", k.temp) } else { "–".into() }, "", 0);
    word(c, &if k.known { sky_word(k.code) } else { t("Not available yet") }, 13.5, 500, Align::End, rect(r.w * 0.4, 46.0, r.w * 0.6 - 14.0, 18.0), white(0.92)); if k.known { word(c, &format!("{}° / {}°", k.lo, k.hi), 12.5, 500, Align::End, rect(r.w * 0.4, 65.0, r.w * 0.6 - 14.0, 17.0), white(0.62)); }
    let n = k.hours.len().min(6); let cw = (r.w - 28.0) / 6.0; for (i, (h, d, q, day)) in k.hours.iter().take(n).enumerate() { let x = 14.0 + i as f32 * cw; word(c, &format!("{h:02}"), 11.5, 500, Align::Center, rect(x, r.h - 67.0, cw, 16.0), white(0.6)); sky_icon(c, *q, *day, rect(x + cw / 2.0 - 9.0, r.h - 49.0, 18.0, 18.0)); word(c, &format!("{d}°"), 12.5, 600, Align::Center, rect(x, r.h - 29.0, cw, 17.0), white(1.0)); }
}

// ---- the calendar
/// The day, what comes next, and the week it is in.
fn day(c: &mut Rec, r: Rect, s: &Sys) {
    card(c, r, RED); head(c, "calendar-blank.fill", &cap(&s.weekday), 0xff6b5e, r.w); hero(c, &s.day.to_string(), "", 0); under(c, &match &s.next { None => t("No Events"), Some((n, at)) => format!("{at} · {n}") }, r.w);
    let q = foot(r); let g = 4.0; let z = (q.w - g * 6.0) / 7.0; let now = (s.month.0 + s.day - 1 + 6) % 7; for i in 0..7u32 { let l = rect(q.x + i as f32 * (z + g), q.y, z, q.h); if i == now { c.fill(l, z / 2.0, Paint::down(hex(0xff6b5e), hex(0xff2d3c))); } else { c.fill(l, z / 2.0, white(0.1)); } word(c, &tongue::letter_day(((i + 1) % 7) as usize), 10.5, 700, Align::Center, rect(l.x - 3.0, l.cy() - 7.5, l.w + 6.0, 15.0), white(if i == now { 1.0 } else { 0.5 })); }
}
fn month(c: &mut Rec, r: Rect, s: &Sys) {
    card(c, r, RED); let ink = white(1.0); let low = white(0.55); c.symbol("calendar-blank.fill", rect(18.0, 18.0, 18.0, 18.0), hex(0xff6b5e)); word(c, &s.title, 16.0, 600, Align::Start, rect(43.0, 16.0, r.w - 60.0, 22.0), ink); let i = r.inset(18.0); let cw = i.w / 7.0; let top = i.y + 34.0; for (k, d) in [1u32, 2, 3, 4, 5, 6, 0].iter().enumerate() { word(c, &tongue::letter_day(*d as usize), 12.0, 600, Align::Center, rect(i.x + k as f32 * cw, top, cw, 17.0), white(0.5)); }
    let first = (s.month.0 + 6) % 7; let rows = ((first + s.month.1 + 6) / 7).max(5) as f32; let ch = (i.bottom() - top - 24.0) / rows; for d in 0..s.month.1 { let k = d + first; let q = rect(i.x + (k % 7) as f32 * cw, top + 24.0 + (k / 7) as f32 * ch, cw, ch); let now = d + 1 == s.day; if now { let z = ch.min(cw).min(36.0); c.fill(q.mid(z, z), z / 2.0, Paint::down(hex(0xff6b5e), hex(0xff2d3c))); } word(c, &(d + 1).to_string(), 14.5, if now { 700 } else { 500 }, Align::Center, rect(q.x, q.cy() - 10.0, q.w, 20.0), if now { ink } else if k % 7 > 4 { low } else { white(0.95) }); }
}

// ---- the phone itself, and the other apps
pub fn long(min: u32) -> String { if min >= 60 { if min % 60 < 5 || min > 600 { format!("{} h", (min + 30) / 60) } else { format!("{} h {} min", min / 60, min % 60) } } else { format!("{min} min") } }
fn battery(c: &mut Rec, r: Rect, s: &Sys) {
    let low = s.battery < 0.2 && !s.charging; let (a, b) = if low { (0xff6b5e, 0xff2d55) } else if s.saver { (0xffe066, 0xffa62b) } else { (0x7df29a, 0x1fc8a0) }; card(c, r, b); head(c, if s.charging { "lightning.fill" } else { "battery-high.fill" }, &t("Battery"), a, r.w); hero(c, &format!("{:.0}", s.battery * 100.0), "%", a);
    if s.left > 0 { under(c, &format!("{} {}", long(s.left), t(if s.charging { "to full" } else { "left" })), r.w); }
    // ten drops, and the last one as full as it is
    let n = 10; let g = 4.0; let z = (r.w - 28.0 - g * (n - 1) as f32) / n as f32; for i in 0..n { let q = rect(14.0 + i as f32 * (z + g), r.h - 41.0, z, 27.0); c.fill(q, z / 2.0, white(0.1)); let k = (s.battery * n as f32 - i as f32).clamp(0.0, 1.0); if k > 0.05 { let h = (q.h * k).max(z); let m = i as f32 / n as f32; c.fill(rect(q.x, q.bottom() - h, z, h), z / 2.0, hex(a).mix(hex(b), m)); } }
}
fn storage(c: &mut Rec, r: Rect, s: &Sys) {
    card(c, r, 0x3f7bff); head(c, "hard-drives.fill", &t("Storage"), 0x7ea6ff, r.w); let [all, apps, media, rest] = s.store; let free = (all - apps - media - rest).max(0.0); hero(c, &format!("{free:.0}"), "GB", 0x7ea6ff); under(c, &tongue::tf("free of {}", &format!("{all:.0} GB")), r.w);
    // one bar on its side for each kind, as wide as it is much
    let v = [(apps, 0x5b8cff), (media, 0xff4fa0), (rest, 0xffb340), (free, 0x3a3945)]; let g = 3.0; let room = r.w - 28.0 - 3.0 * g; let sum: f32 = v.iter().map(|x| x.0).sum::<f32>().max(1.0); let mut x = 14.0; for (k, col) in v { let z = (room * k / sum).max(7.0); let z = z.min(r.w - 14.0 - x); c.fill(rect(x, r.h - 43.0, z, 11.0), 5.5, hex(col)); x += z + g; } let mut x = 14.0; for (n, col) in [("Apps", 0x5b8cff), ("Photos", 0xff4fa0)] { c.fill(rect(x, r.h - 21.5, 6.0, 6.0), 3.0, hex(col)); let n = t(n); let z = word_w(&n, 11.5); word(c, &n, 11.5, 600, Align::Start, rect(x + 10.0, r.h - 27.0, z + 6.0, 16.0), white(0.6)); x += z + 22.0; }
}
/// How much of the memory is in use and how warm it is: two bows around one number.
fn system(c: &mut Rec, r: Rect, s: &Sys) {
    let warm = ((s.heat - 20.0) / 28.0).clamp(0.03, 1.0); card(c, r, 0x9a5bff); let q = r.inset(16.0); let bow = |c: &mut Rec, m: f32, w: f32, k: f32, a: u32, b: u32| { let z = q.inset(m); let from = FRAC_PI_2 + 0.72; let all = TAU - 1.44; let one = |k: f32| { let mut p = Path::new(); p.arc(z.cx(), z.cy(), z.w / 2.0 - w / 2.0, from, from + all * k); p }; c.stroke(&one(1.0), w, white(0.09)); if k > 0.01 { c.stroke(&one(k.min(1.0)), w, Paint::Linear((0.0, 1.0), (1.0, 0.0), vec![(0.0, hex(a)), (1.0, hex(b))])); } };
    bow(c, 0.0, 9.0, s.memory, 0x7a3cff, 0xff4fa0); bow(c, 14.0, 6.0, warm, 0x2bd4c4, if warm > 0.75 { 0xff5a3c } else { 0xb8f56a }); let n = format!("{:.0}%", s.memory * 100.0); let w = gfx::text(&n, &Style { track: -0.01, lead: 0.92, ..Style::new(30.0, 600) }, &gfx::Lay::default()).w; big(c, &n, 30.0, 600, r.cx() - w / 2.0, r.cy() - 21.0, white(1.0)); word(c, &t("Memory"), 11.5, 500, Align::Center, rect(0.0, r.cy() + 8.0, r.w, 16.0), white(0.6)); word(c, &format!("{:.0}°", s.heat), 13.0, 600, Align::Center, rect(0.0, r.h - 31.0, r.w, 17.0), white(0.85));
}
fn clock(c: &mut Rec, r: Rect, s: &Sys) {
    card(c, r, 0xff0084); let (x, y) = (r.cx(), r.cy()); let p = |a: f32, l: f32| (x + a.sin() * l, y - a.cos() * l); let line = |c: &mut Rec, a: f32, from: f32, to: f32, w: f32, col: Color| { let (a1, b1) = p(a, from); let (a2, b2) = p(a, to); let mut q = Path::new(); q.go(a1, b1).line(a2, b2); c.stroke(&q, w, col); };
    // the marks follow the edge of the card, not a circle
    let edge = |a: f32| { let (sx, cx) = (a.sin().abs(), a.cos().abs()); let n = 5.0f32; 68.0 / (sx.powf(n) + cx.powf(n)).powf(1.0 / n) }; for i in 0..60 { let a = i as f32 / 60.0 * TAU; let e = edge(a); if i % 15 == 0 { continue; } let five = i % 5 == 0; line(c, a, e - if five { 9.0 } else { 4.0 }, e, if five { 2.4 } else { 1.1 }, white(if five { 0.85 } else { 0.26 })); }
    for (i, n) in ["12", "3", "6", "9"].iter().enumerate() { let (a, b) = p(i as f32 * FRAC_PI_2, 60.0); word(c, n, 17.0, 600, Align::Center, rect(a - 20.0, b - 11.5, 40.0, 23.0), white(1.0)); }
    let m = s.time[1] as f32 / 60.0 * TAU; let h = ((s.time[0] % 12) as f32 + s.time[1] as f32 / 60.0) / 12.0 * TAU; line(c, h, 0.0, 12.0, 3.0, white(1.0)); line(c, h, 12.0, 33.0, 7.0, white(1.0)); line(c, m, 0.0, 12.0, 3.0, white(1.0)); line(c, m, 12.0, 52.0, 6.0, hex(0xff2f98)); c.fill(rect(x - 5.0, y - 5.0, 10.0, 10.0), 5.0, white(1.0)); c.fill(rect(x - 2.2, y - 2.2, 4.4, 4.4), 2.2, hex(0x1a1920));
}
fn voice(c: &mut Rec, r: Rect) {
    card(c, r, 0xff453a); head(c, "waveform.bold", &t("Voice Memos"), 0xff6b5e, r.w); let n = 25; let g = (r.w - 28.0) / n as f32; for i in 0..n { let k = i as f32 / n as f32; let h = 6.0 + 30.0 * ((k * 9.0).sin() * (k * 23.0 + 1.0).cos()).abs() * (k * std::f32::consts::PI).sin(); let on = i < n / 2; c.fill(rect(14.0 + i as f32 * g + g / 2.0 - 1.4, 64.0 - h / 2.0, 2.8, h), 1.4, if on { hex(0xff6b5e) } else { white(0.2) }); }
    let q = rect(r.cx() - 26.0, r.h - 66.0, 52.0, 52.0); c.ring(q, 26.0, 2.5, white(0.9)); c.fill(q.inset(5.0), 21.0, Paint::down(hex(0xff6b5e), hex(0xff2d3c)));
}
fn music(c: &mut Rec, r: Rect, s: &Sys, wide: bool) {
    card(c, r, 0xff2f68); let Some((a, b, on, at, of)) = &s.music else { c.symbol("music-notes.fill", rect(r.cx() - 18.0, r.cy() - 32.0, 36.0, 36.0), hex(0xff5c8a)); word(c, &t("Not playing"), 14.0, 500, Align::Center, rect(0.0, r.cy() + 12.0, r.w, 20.0), white(0.62)); return };
    let z = if wide { 74.0 } else { 58.0 }; let q = rect(14.0, 14.0, z, z); c.fill(q, z * 0.24, Paint::slant(hex(0xff8a5c), hex(0xd6249f))); c.symbol("music-note.fill", q.mid(z * 0.48, z * 0.48), white(1.0)); let k = (at / of.max(1.0)).clamp(0.0, 1.0);
    let bar = |c: &mut Rec, l: Rect| { c.fill(l, l.h / 2.0, white(0.14)); c.fill(rect(l.x, l.y, (l.w * k).max(l.h), l.h), l.h / 2.0, Paint::slant(hex(0xff8a5c), hex(0xff2f98))); };
    if wide { let x = q.right() + 14.0; word(c, a, 17.0, 600, Align::Start, rect(x, 27.0, r.w - x - 14.0, 24.0), white(1.0)); word(c, b, 13.5, 500, Align::Start, rect(x, 51.0, r.w - x - 14.0, 20.0), white(0.6)); bar(c, rect(16.0, 101.0, r.w - 32.0, 5.0)); for (i, n) in ["skip-back.fill", if *on { "pause.fill" } else { "play.fill" }, "skip-forward.fill"].iter().enumerate() { let z = if i == 1 { 32.0 } else { 23.0 }; c.symbol(n, rect(r.cx() + (i as f32 - 1.0) * 76.0 - z / 2.0, r.h - 34.0 - z / 2.0, z, z), white(1.0)); } }
    else { let b2 = rect(r.w - 14.0 - 44.0, 21.0, 44.0, 44.0); c.fill(b2, 22.0, white(0.12)); c.symbol(if *on { "pause.fill" } else { "play.fill" }, b2.mid(20.0, 20.0), white(1.0)); word(c, a, 15.5, 600, Align::Start, rect(14.0, 88.0, r.w - 28.0, 21.0), white(1.0)); word(c, b, 12.5, 500, Align::Start, rect(14.0, 109.0, r.w - 28.0, 18.0), white(0.6)); bar(c, rect(14.0, r.h - 21.0, r.w - 28.0, 5.0)); }
}
fn notes(c: &mut Rec, r: Rect) { card(c, r, 0xffb42e); head(c, "note-pencil.fill", &t("Notes"), 0xffc84d, r.w); words(c, &t("Nothing written yet"), 17.0, 600, Align::Start, rect(14.0, 42.0, r.w - 28.0, 60.0), 2, white(0.95)); for i in 0..3 { c.fill(rect(14.0, r.h - 50.0 + i as f32 * 14.0, (r.w - 28.0) * [1.0, 0.84, 0.46][i], 3.0), 1.5, white(0.1)); } c.fill(rect(14.0, r.h - 50.0, 26.0, 3.0), 1.5, hex(0xffc84d)); }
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
    #[test] fn every_widget_says_whose_it_is() { for (k, n, a, (w, h)) in ALL { assert!(!n.is_empty() && crate::apps::ours().iter().any(|x| x.id == *a), "{k}"); assert!(*w >= 2 && *h >= 2); } }
    #[test] fn time_is_said_short() { assert_eq!(long(45), "45 min"); assert_eq!(long(60), "1 h"); assert_eq!(long(95), "1 h 35 min"); assert_eq!(long(28 * 60), "28 h"); }
    #[test] fn water_stays_in_its_glass() { let q = rect(0.0, 0.0, 100.0, 100.0); for l in [0.0, 0.1, 0.5, 1.0] { let b = water(q, l, 1.3, 6.0).bounds(); assert!(b.x >= -0.1 && b.right() <= 100.1 && b.y >= -0.1 && b.bottom() <= 100.1); } }
}
