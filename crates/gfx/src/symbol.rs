//! The symbols of the system: line drawings that take the colour of the text
//! next to them. "heart" is drawn with lines, "heart.fill" is filled,
//! "heart.bold" has thicker lines.
use crate::path::{Mask, Path, Xf};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

fn table() -> &'static HashMap<(&'static str, u8), &'static str> {
    static T: OnceLock<HashMap<(&'static str, u8), &'static str>> = OnceLock::new();
    T.get_or_init(|| {
        let mut m = HashMap::new();
        for f in ["symbols.txt", "symbols-astra.txt"] {
            let Some(t) = crate::assets::read(f).and_then(|b| std::str::from_utf8(b).ok()) else { continue };
            for l in t.lines() { let mut p = l.splitn(3, '\t'); if let (Some(n), Some(k), Some(d)) = (p.next(), p.next(), p.next()) { m.insert((n, k.as_bytes().first().copied().unwrap_or(b'r')), d); } }
        }
        m
    })
}
fn find(name: &str) -> Option<&'static str> {
    let (n, k) = match name.rsplit_once('.') { Some((n, "fill")) => (n, b'f'), Some((n, "bold")) => (n, b'b'), _ => (name, b'r') };
    let t = table(); t.get(&(n, k)).or_else(|| t.get(&(n, b'r'))).copied()
}
pub fn exists(name: &str) -> bool { find(name).is_some() }
pub fn names() -> Vec<&'static str> { let mut v: Vec<_> = table().keys().filter(|k| k.1 == b'r').map(|k| k.0).collect(); v.sort(); v }
/// Its outline in a square of 256.
pub fn path(name: &str) -> Option<Path> { find(name).map(Path::svg) }

type Made = (f32, Arc<Mask>, u64);
/// The sizes symbols are made in: half pixels.
pub fn fit(px: f32) -> f32 { ((px * 2.0).round() / 2.0).max(1.0) }
/// The symbol `px` pixels high, moved by half pixels: side of its square,
/// coverage, and a number that is the same for the same picture.
pub fn mask(name: &str, px: f32, half: (u8, u8)) -> Option<Made> {
    static C: OnceLock<Mutex<HashMap<(usize, u32), Made>>> = OnceLock::new();
    let d = find(name)?; let q = fit(px);
    let key = (d.as_ptr() as usize, (q * 2.0) as u32 * 4 + half.0 as u32 * 2 + half.1 as u32);
    let mut g = C.get_or_init(Default::default).lock().unwrap();
    if let Some(m) = g.get(&key) { return Some(m.clone()); }
    if g.len() > 3000 { g.clear(); }
    let m = (q, Arc::new(Path::svg(d).map(&Xf::new(q / 256.0, half.0 as f32 / 2.0, half.1 as f32 / 2.0)).fill()), crate::image::new_id());
    g.insert(key, m.clone()); Some(m)
}
/// A plate of `w` times `h` dots with round corners, and a word (and a symbol behind it) cut out of it: what lies behind is seen
/// through the letters. `px`: how large they are.
pub fn hollow(word: &str, sign: &str, px: f32, w: i32, h: i32, rad: f32) -> (Arc<Mask>, u64) {
    type Key = (String, String, u32, i32, i32, u32); static C: OnceLock<Mutex<HashMap<Key, (Arc<Mask>, u64)>>> = OnceLock::new();
    let key = (word.to_string(), sign.to_string(), px.to_bits(), w, h, rad.to_bits()); let mut g = C.get_or_init(Default::default).lock().unwrap(); if let Some(m) = g.get(&key) { return m.clone(); } if g.len() > 200 { g.clear(); }
    let (fw, fh, r) = (w as f32, h as f32, rad.min(h as f32 / 2.0).min(w as f32 / 2.0)); let q = std::f32::consts::FRAC_PI_2; let mut p = Path::new(); p.arc(fw - r, r, r, -q, 0.0).arc(fw - r, fh - r, r, 0.0, q).arc(r, fh - r, r, q, 2.0 * q).arc(r, r, r, 2.0 * q, 3.0 * q).close(); let m = p.fill(); let mut a = vec![0u8; (w.max(0) * h.max(0)) as usize];
    let each = |m: &Mask, f: &mut dyn FnMut(usize, u8)| for y in 0..m.h { for x in 0..m.w { let (u, v) = (m.x + x, m.y + y); if u >= 0 && v >= 0 && u < w && v < h { f((v * w + u) as usize, m.a[(y * m.w + x) as usize]); } } }; each(&m, &mut |i, k| a[i] = k);
    let (cap, l) = crate::text::outlines(word, 1, 700, px); let wide = l.iter().map(|p| p.0.bounds()).filter(|b| b.w > 0.0).fold(0.0, |m: f32, b| m.max(b.right())); let sz = cap * 1.06; let more = if sign.is_empty() { 0.0 } else { sz * 0.8 }; let x = (fw - wide - more) / 2.0; let y = (fh - cap) / 2.0;
    // (the top and the foot of the digits lie on whole dots, so they are sharp)
    let y = y.round(); let mut cut: Vec<Path> = l.iter().map(|p| p.0.map(&Xf::new(1.0, x, y))).collect(); if let Some(s) = path(sign).filter(|_| !sign.is_empty()) { cut.push(s.map(&Xf::new(sz / 256.0, x + wide - sz * 0.06, (fh - sz) / 2.0))); } for p in &cut { each(&p.fill(), &mut |i, k| a[i] = (a[i] as u32 * (255 - k as u32) / 255) as u8); }
    let m = (Arc::new(Mask { x: 0, y: 0, w, h, a }), crate::image::new_id()); g.insert(key, m.clone()); m
}
