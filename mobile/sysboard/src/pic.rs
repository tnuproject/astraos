//! Small things that are drawn in many places.
use gfx::{assets, hex, rect, white, Align, Color, Lay, Look, Rec, Rect, Style};

/// Words in a box: `y` is their upper edge, and they stay on one line.
pub fn word(c: &mut Rec, s: &str, size: f32, weight: u16, a: Align, r: Rect, col: Color) -> f32 { words(c, s, size, weight, a, r, 1, col) }
/// The same on several lines; how high they are comes back.
pub fn words(c: &mut Rec, s: &str, size: f32, weight: u16, a: Align, r: Rect, lines: u16, col: Color) -> f32 { let t = gfx::text(s, &Style::new(size, weight), &Lay { width: r.w, align: a, lines }); c.text(&t, r.x, r.y, col); t.h }
/// An icon of an app: as it is, or a plain tile with its first letter while (or because) there is no picture.
pub fn icon(c: &mut Rec, name: &str, title: &str, r: Rect) {
    if let Some(i) = assets::picture(name) { c.image(&i, None, r, 0.0, None); return; }
    c.fill(r, r.w * 0.24, hex(0x6e6e73)); let l = title.chars().next().unwrap_or('?').to_uppercase().to_string(); let z = r.w * 0.5; word(c, &l, z, 600, Align::Center, rect(r.x, r.cy() - z * 0.7, r.w, z), white(1.0));
}
/// The colour of an icon at its edge.
pub fn edge(i: &std::sync::Arc<gfx::Image>) -> Color {
    thread_local! { static SEEN: std::cell::RefCell<std::collections::HashMap<u64, Color>> = Default::default(); }
    SEEN.with(|s| *s.borrow_mut().entry(i.tag()).or_insert_with(|| { let l = i.level(0.1); let (w, h) = (l.w as usize, l.h as usize); let p = l.px(); let c = p[(h / 14).max(1).min(h - 1) * w + w / 2]; let a = (c >> 24).max(1) as f32; let g = |s: u32| (((c >> s & 255) as f32 * 255.0 / a).min(255.0) as u32) << s; hex((g(16) | g(8) | g(0)) & 0xffffff) }))
}
/// What colour an icon has on the whole, deep enough for white words: the strong ones count most.
pub fn hue(i: &std::sync::Arc<gfx::Image>) -> Color {
    thread_local! { static SEEN: std::cell::RefCell<std::collections::HashMap<u64, Color>> = Default::default(); }
    SEEN.with(|s| *s.borrow_mut().entry(i.tag()).or_insert_with(|| { let g = gfx::plate::glow(i); let p = g.px(); let mut o = [0.0f32; 3]; for p in p { for (k, s) in [16, 8, 0].iter().enumerate() { o[k] += (p >> s & 255) as f32 / 255.0; } } let n = p.len().max(1) as f32; let c = o.map(|v| v / n); let l = 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]; let k = if l > 0.30 { 0.30 / l } else { 1.0 }; Color([c[0] * k, c[1] * k, c[2] * k, 1.0]) }))
}
/// Glass as the panels of the desktop have it, with its bright rim.
/// The glass that everything here is made of.
pub fn look(dark: bool) -> Look { Look { blur: 26.0, sat: 1.7, gain: 1.0, tint: if dark { hex(0x1a1a20).with_a(0.42) } else { white(0.55) } } }
pub fn glass(c: &mut Rec, r: Rect, rad: f32, dark: bool) { c.glass(r, [rad; 4], look(dark)); c.ring(r, rad, 1.0, white(if dark { 0.10 } else { 0.5 })); }
/// Everything behind is blurred: `k` says how much of it is seen.
pub fn veil(c: &mut Rec, r: Rect, k: f32, dark: f32) { if k < 0.004 { return; } let k = k.min(1.0); /* (the light behind glass is taken small: a faint blur would show its dots, so it comes in over the sharp picture) */ c.with(|c| { c.fade(ramp(k, 0.0, 0.2)); c.glass(r, [0.0; 4], Look { blur: 3.0 + 35.0 * k.powf(1.25), sat: 1.0 + 0.25 * k, gain: 1.0, tint: gfx::black(dark * k) }); }); }
pub fn ramp(x: f32, a: f32, b: f32) -> f32 { ((x - a) / (b - a)).clamp(0.0, 1.0) }
pub fn soft(x: f32) -> f32 { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) }
pub fn mix(a: f32, b: f32, k: f32) -> f32 { a + (b - a) * k }
/// Pulled beyond its end: the further, the harder.
pub fn tough(d: f32, room: f32) -> f32 { d.signum() * room * (1.0 - 1.0 / (d.abs() * 0.55 / room + 1.0)) }
/// How wide a word is.
/// How high words are at this width.
pub fn words_h(s: &str, size: f32, w: f32, lines: u16) -> f32 { gfx::text(s, &Style::new(size, 400), &Lay { width: w, align: Align::Start, lines }).h }
pub fn word_w(s: &str, size: f32) -> f32 { gfx::text(s, &Style::new(size, 500), &Lay::default()).w }
