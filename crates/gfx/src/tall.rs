//! The digits of a large clock. They can be pulled taller, and their strokes stay as thick as they were: only where a digit
//! stands upright does it grow, its bars and the tops of its bowls keep their shape. And they can be made of glass: with the
//! light on their edges, and what shines through their lower side.
use crate::path::{Mask, Path, Seg};
use std::sync::{Arc, Mutex, OnceLock};

/// The pictures of it, in dots of the screen, counted from the left edge and the top of the digits.
pub struct Tall { pub id: u64, /// how large it is, in points
    pub w: f32, pub h: f32, pub scale: f32, pub body: Arc<Mask>, /// light that lies on the edges; what collects inside of them; the shadow (it is a quarter as fine)
    pub lit: Arc<Mask>, pub deep: Arc<Mask>, pub shade: Arc<Mask> }

/// How much of the height each row takes: 1 where all strokes stand upright, 0 in bars.
fn grows(m: &Mask, h: usize, stem: f32) -> Vec<f32> {
    let mut f = vec![1.0f32; h]; for (y, f) in f.iter_mut().enumerate() {
        let r = y as i32 - m.y; if r < 0 || r >= m.h { continue; } let row = &m.a[(r * m.w) as usize..][..m.w as usize]; let mut n = 0u32; let mut most = 0u32; for v in row { if *v > 127 { n += 1; most = most.max(n); } else { n = 0; } }
        let t = ((most as f32 / stem - 1.3) / 1.1).clamp(0.0, 1.0); *f = 1.0 - t * t * (3.0 - 2.0 * t);
    }
    // (a bar keeps a little around it, and there are no kinks)
    let (k, e) = ((h as f32 * 0.018).ceil() as usize, (h as f32 * 0.055).ceil() as usize); let low: Vec<f32> = (0..h).map(|y| f[y.saturating_sub(e)..(y + e + 1).min(h)].iter().fold(1.0f32, |a, b| a.min(*b))).collect();
    let mut o = low; for _ in 0..2 { o = (0..h).map(|y| { let s = &o[y.saturating_sub(k)..(y + k + 1).min(h)]; s.iter().sum::<f32>() / s.len() as f32 }).collect(); } for v in &mut o { *v += 0.0015; } o
}
fn stretch(p: &Path, m: &Mask, h: f32, more: f32, stem: f32) -> Path {
    let n = h.ceil().max(2.0) as usize; let g = grows(m, n, stem); let all: f32 = g.iter().sum(); let mut at = Vec::with_capacity(n + 1); let mut s = 0.0; at.push(0.0); for v in &g { s += v / all * more; at.push(s); }
    let to = |y: f32| { let c = y.clamp(0.0, n as f32); let i = (c as usize).min(n - 1); y + at[i] + (at[i + 1] - at[i]) * (c - i as f32) };
    let mut o = Path::new(); for (l, _) in p.flat() { for (i, a) in l.iter().enumerate() { if i == 0 { o.0.push(Seg::M(a.0, to(a.1))); continue; } let b = l[i - 1]; let k = ((a.1 - b.1).abs() / 1.5).ceil().clamp(1.0, 2000.0) as usize; for j in 1..=k { let t = j as f32 / k as f32; o.0.push(Seg::L(b.0 + (a.0 - b.0) * t, to(b.1 + (a.1 - b.1) * t))); } } o.0.push(Seg::Z); } o
}
/// A double dot: its dots stay round and go apart.
fn dots(p: &Path, h: f32, more: f32) -> Path { let mut o = Path::new(); for (l, _) in p.flat() { let (a, b) = l.iter().fold((f32::MAX, f32::MIN), |q, v| (q.0.min(v.1), q.1.max(v.1))); let c = (a + b) / 2.0; let d = more / 2.0 + (c - h / 2.0) * more / h * 0.5; for (i, v) in l.iter().enumerate() { o.0.push(if i == 0 { Seg::M(v.0, v.1 + d) } else { Seg::L(v.0, v.1 + d) }); } o.0.push(Seg::Z); } o }

/// Blurred by boxes, `r` dots to each side, twice each way.
fn soft(a: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    if r == 0 { return a.to_vec(); } let q = 1.0 / (2 * r + 1) as f32; let mut a = a.to_vec(); let mut o = vec![0f32; a.len()];
    for _ in 0..2 {
        for y in 0..h { let (s, d) = (&a[y * w..][..w], &mut o[y * w..][..w]); let mut t: f32 = s[..r.min(w)].iter().sum(); for x in 0..w { if x + r < w { t += s[x + r]; } d[x] = t * q; if x >= r { t -= s[x - r]; } } }
        let mut t = vec![0f32; w]; for y in 0..r.min(h) { for (t, v) in t.iter_mut().zip(&o[y * w..][..w]) { *t += v; } }
        for y in 0..h { if y + r < h { for (t, v) in t.iter_mut().zip(&o[(y + r) * w..][..w]) { *t += v; } } for (d, t) in a[y * w..][..w].iter_mut().zip(&t) { *d = t * q; } if y >= r { for (t, v) in t.iter_mut().zip(&o[(y - r) * w..][..w]) { *t -= v; } } }
    }
    a
}
/// The light on the edges of `m` and what collects inside of them.
fn light(m: &Mask, k: f32) -> (Mask, Mask) {
    let pad = (7.0 * k).ceil() as i32; let (w, h) = ((m.w + 2 * pad) as usize, (m.h + 2 * pad) as usize); let mut a = vec![0f32; w * h]; for y in 0..m.h as usize { for x in 0..m.w as usize { a[(y + pad as usize) * w + x + pad as usize] = m.a[y * m.w as usize + x] as f32 / 255.0; } }
    let (r1, r2) = ((0.55 * k).round().max(1.0) as usize, (2.6 * k).round().max(2.0) as usize); let (s, b) = (soft(&a, w, h, r1), soft(&a, w, h, r2)); let (q1, q2) = ((2 * r1 + 1) as f32 * 0.9, (2 * r2 + 1) as f32 * 0.9);
    let (mut lit, mut deep) = (vec![0u8; m.a.len()], vec![0u8; m.a.len()]); let way = |v: &[f32], i: usize| ((v[i + 1] - v[i - 1]) * 0.5, (v[i + w] - v[i - w]) * 0.5);
    for y in 0..m.h as usize { for x in 0..m.w as usize { let n = y * m.w as usize + x; let c = m.a[n] as f32; if c < 1.0 { continue; } let i = (y + pad as usize) * w + x + pad as usize;
        // (from above and the left; a little comes back from below and the right, and a trace goes all around)
        let (gx, gy) = way(&s, i); let d = (gx * 0.5 + gy * 0.866) * q1; let all = gx.hypot(gy) * q1; lit[n] = (c * (d.max(0.0) * 1.0 + (-d).max(0.0) * 0.62 + all * 0.20).min(1.0)) as u8;
        let (gx, gy) = way(&b, i); let d = (gx * 0.5 + gy * 0.866) * q2; deep[n] = (c * ((-d).max(0.0) * 0.95 + (gx.hypot(gy) * q2) * 0.28).min(1.0)) as u8; } }
    (Mask { a: lit, ..m.clone() }, Mask { a: deep, ..m.clone() })
}
/// All of them on one sheet.
fn one(l: &[&Mask], grow: i32) -> Mask { let r = l.iter().filter(|m| m.w > 0).map(|m| m.rect()).reduce(|a, b| a.or(&b)).unwrap_or_default().grow(grow); let (w, h) = (r.w(), r.h()); let mut a = vec![0u8; (w * h).max(0) as usize]; for m in l { for y in 0..m.h { let to = ((m.y - r.y0 + y) * w + m.x - r.x0) as usize; for (d, s) in a[to..][..m.w as usize].iter_mut().zip(&m.a[(y * m.w) as usize..][..m.w as usize]) { *d = (*d).max(*s); } } } Mask { x: r.x0, y: r.y0, w, h, a } }

/// How wide that is.
pub fn wide(s: &str, face: u8, weight: u16, z: f32) -> f32 { let (_, l) = crate::text::outlines(s, face, weight, z); l.iter().map(|p| p.0.bounds()).filter(|b| b.w > 0.0).fold(0.0, |a, b| a.max(b.right())) }
/// The time `s` in letters that can be chosen (`clock_face`), `z` points large, `tall` times as high as they are drawn in the font.
pub fn tall(s: &str, face: u8, weight: u16, z: f32, tall: f32, scale: f32) -> Arc<Tall> {
    type Key = (String, u8, u16, u32, u32, u32); static C: OnceLock<Mutex<Vec<(Key, Arc<Tall>)>>> = OnceLock::new();
    let key = (s.to_string(), face, weight, z.to_bits(), tall.to_bits(), scale.to_bits()); if let Some(t) = C.get_or_init(Default::default).lock().unwrap().iter().find(|t| t.0 == key) { return t.1.clone(); }
    let px = z * scale; let (cap, list) = crate::text::outlines(s, face, weight, px); let zero = crate::text::outlines("0", face, weight, px).1; let stem = zero.first().map_or(px * 0.1, |g| { let m = g.0.fill(); let y = ((cap / 2.0) as i32 - m.y).clamp(0, (m.h - 1).max(0)); let row = m.a.get((y * m.w) as usize..).map_or(&[][..], |r| &r[..m.w as usize]); row.iter().position(|v| *v > 127).map_or(px * 0.1, |a| row[a..].iter().take_while(|v| **v > 127).count() as f32) }).max(1.0);
    let more = cap * (tall - 1.0).max(0.0); let made: Vec<(Mask, Mask, Mask)> = std::thread::scope(|t| { let h: Vec<_> = list.iter().map(|(p, colon)| t.spawn(move || { let p = if more < 0.5 { p.clone() } else if *colon { dots(p, cap, more) } else { stretch(p, &p.fill(), cap, more, stem) }; let m = p.fill(); if m.w == 0 { return (m.clone(), m.clone(), m); } let (a, b) = light(&m, scale); (m, a, b) })).collect(); h.into_iter().filter_map(|h| h.join().ok()).collect() });
    let pick = |n: usize| made.iter().map(|m| match n { 0 => &m.0, 1 => &m.1, _ => &m.2 }).collect::<Vec<_>>(); let body = one(&pick(0), 0); let (lit, deep) = (one(&pick(1), 0), one(&pick(2), 0));
    // (the shadow has no edges: it is worked out small)
    let f = ((scale * 2.0) as i32).max(1); let pad = 12; let (w, h) = (body.w / f + 1 + 2 * pad, body.h / f + 1 + 2 * pad); let mut a = vec![0f32; (w * h) as usize]; for y in 0..body.h { for x in 0..body.w { a[((y / f + pad) * w + x / f + pad) as usize] += body.a[(y * body.w + x) as usize] as f32; } } let q = 1.0 / (f * f) as f32; for v in &mut a { *v *= q; } let a = soft(&a, w as usize, h as usize, 3);
    let shade = Mask { x: body.x / f - pad, y: body.y / f - pad, w, h, a: a.iter().map(|v| v.clamp(0.0, 255.0) as u8).collect() };
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1); let id = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let t = Arc::new(Tall { id, w: (body.x + body.w) as f32 / scale, h: (cap + more) / scale, scale, body: Arc::new(body), lit: Arc::new(lit), deep: Arc::new(deep), shade: Arc::new(shade) });
    let mut c = C.get_or_init(Default::default).lock().unwrap(); if c.len() > 15 { c.remove(0); } c.push((key, t.clone())); t
}
impl Tall { /// how much smaller the shadow was made
    pub fn part(&self) -> f32 { ((self.scale * 2.0) as i32).max(1) as f32 } }

#[cfg(test)] mod tests {
    use super::*;
    /// The widest stroke in the middle of a digit, and the height of its bar at the top.
    fn strokes(t: &Tall) -> (usize, usize) { let m = &t.body; let run = |v: &mut dyn Iterator<Item = u8>| { let (mut n, mut best) = (0, 0); for a in v { if a > 127 { n += 1; best = best.max(n); } else { n = 0; } } best }; let y = m.h / 2; (run(&mut (0..m.w / 2).map(|x| m.a[(y * m.w + x) as usize])), (0..m.h / 2).map(|y| m.a[(y * m.w + m.w / 2) as usize]).skip_while(|a| *a < 128).take_while(|a| *a > 127).count()) }
    #[test] fn a_digit_grows_and_its_strokes_do_not() {
        for f in 1..=crate::CLOCKS.len() as u8 { let a = tall("0", f, 600, 96.0, 1.0, 1.0); let b = tall("0", f, 600, 96.0, 2.4, 1.0); let (sa, sb) = (strokes(&a), strokes(&b)); assert!((b.h / a.h - 2.4).abs() < 0.02, "{f}: {} {}", a.h, b.h); assert!((b.body.h as f32 / a.body.h as f32) > 2.2, "{f}"); assert!((a.w - b.w).abs() <= 1.0, "{f}"); assert!(sa.0.abs_diff(sb.0) <= 2, "{f}: {sa:?} {sb:?}"); assert!(sa.1.abs_diff(sb.1) <= 3, "{f}: {sa:?} {sb:?}"); }
    }
    /// (how long it takes, on a screen as fine as that of a large phone)
    #[test] #[ignore] fn how_fast() { for i in 0..12 { let t = std::time::Instant::now(); let m = tall("23:45", 1, 600, 96.0, 2.0 + i as f32 * 0.05, 3.75); eprintln!("{}x{} {:?}", m.body.w, m.body.h, t.elapsed()); } }
    #[test] fn the_dots_stay_round() { let a = tall(":", 1, 600, 96.0, 1.0, 1.0); let b = tall(":", 1, 600, 96.0, 2.4, 1.0); let first = |t: &Tall| { let m = &t.body; (0..m.h).skip_while(|y| m.a[(y * m.w + m.w / 2) as usize] < 128).take_while(|y| m.a[(y * m.w + m.w / 2) as usize] > 127).count() }; assert!(first(&a).abs_diff(first(&b)) <= 1); assert!(b.body.h > a.body.h); }
}
